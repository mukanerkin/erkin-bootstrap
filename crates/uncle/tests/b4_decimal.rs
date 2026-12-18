//! Stage 4, task 4: `lib/decimal` — exact fixed-point money (design `b4-decimals.md` §2.3).
//!
//! `Dec` is an `i64` count of 1/10 000 units. Every program prints text and runs on both targets (native code and the
//! `vm`), which must agree byte for byte. Expected values are never taken from uncle's output: they come from Python's
//! `decimal` module with exact arithmetic (`getcontext().prec = 80`) and `ROUND_HALF_UP`, which is half away from zero
//! for `Decimal` (so -0.00005 -> -0.0001). The generating script is `b4_decimal_gen.py` (next to this file; `python3 b4_decimal_gen.py`): for each row it computes
//!   q(D(a) * D(b)), q(D(a) / D(b)), q(D(a), places)   with   q(x, p) = x.quantize(Decimal(1).scaleb(-p), ROUND_HALF_UP)
//! and marks the row OVERFLOW when the result lies outside [-922337203685477.5808, 922337203685477.5807]. A result
//! that rounds to zero is printed "0.0000": a `Dec` has no negative zero.
//! Cases with a hand calculation say so next to them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b4dec-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn project(tag: &str, main: &str) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/p.erkin"), main).unwrap();
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types, while, for]\n";
    std::fs::write(dir.join("src/config.erkin"), cfg).unwrap();
    dir
}

fn uncle_with_home(home: &Path, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", home)
        .env_remove("UNCLE_LIB_DIR")
        .args(args)
        .output()
        .unwrap()
}

fn uncle(args: &[&str]) -> Output {
    uncle_with_home(&common::packages(), args)
}

/// Runs on both targets: no diagnostic, exit 0, the same stdout. Returns stdout as text.
fn run_both(dir: &Path) -> String {
    let d = dir.to_str().unwrap();
    let mk = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
    assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&mk), out(&vm));
    assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "both targets must give the same result");
    assert_eq!(mk.status.code(), Some(0), "exit code: {}", out(&mk));
    String::from_utf8(mk.stdout).unwrap()
}

/// Runs on both targets and expects the program to stop: exit 134, nothing on stdout, exactly `stderr` on stderr.
fn run_stops(dir: &Path, stderr: &str) {
    let d = dir.to_str().unwrap();
    for target in ["x86_64-linux-elf", "vm"] {
        let o = uncle(&["run", d, "with", &format!("target:{target}")]);
        assert_eq!(o.status.code(), Some(134), "{target}: exit code 134 expected: {}", out(&o));
        assert!(o.stdout.is_empty(), "{target}: nothing may be printed before the stop: {}", out(&o));
        assert_eq!(String::from_utf8_lossy(&o.stderr), stderr, "{target}: stderr");
    }
}

const MAIN_PRELUDE: &str = r#"@sys
use text, io, decimal

// Parses `s` (a program bug if it is malformed).
fn d(s: *u8) -> i64 {
    let v: i64 = 0
    let e: u64 = dec_parse(s, str_len(s), &v)
    if e != 0 {
        print("parse error ")
        print_u64(e)
        newline()
    }
    return v
}

fn show(v: i64, places: u64) -> u64 {
    let b: [u8; 40]
    dec_to_str(v, places, &b)
    print(&b)
    newline()
    return 0
}
"#;

/// A program: the prelude, then `main` with `body`.
fn prog(body: &str) -> String {
    format!("{MAIN_PRELUDE}\nfn main() -> u64 {{\n{body}\n    return 0\n}}\n")
}

fn run_body(tag: &str, body: &str) -> String {
    run_both(&project(tag, &prog(body)))
}

fn stops_body(tag: &str, body: &str, stderr: &str) {
    run_stops(&project(tag, &prog(body)), stderr);
}

const MAX: &str = "922337203685477.5807";
const MIN: &str = "-922337203685477.5808";


#[test]
fn parse_and_print() {
    let body = r#"
    print_i64(d("12.5"))
    newline()
    show(d("12.5"), 4)
    show(d("12.5"), 2)
    show(d("12.5"), 0)
    show(d("-0.0001"), 4)
    show(d("-0.0001"), 3)
    show(d("0"), 4)
    show(d("007.10"), 4)
    show(d("-3"), 2)
    show(d("0.5"), 1)
    print_i64(d("-0.0001"))
    newline()
    print_i64(d("922337203685477.5807"))
    newline()
    print_i64(d("-922337203685477.5808"))
    newline()
    show(d("922337203685477.5807"), 4)
    show(d("-922337203685477.5808"), 4)
"#;
    // 12.5 * 10000 = 125000; 7.10 -> 71000; the i64 limits are 9223372036854775807 = 922337203685477.5807 * 10^4.
    let want = "125000\n12.5000\n12.50\n13\n-0.0001\n0.000\n0.0000\n7.1000\n-3.00\n0.5\n-1\n9223372036854775807\n-9223372036854775808\n922337203685477.5807\n-922337203685477.5808\n";
    assert_eq!(run_body("parse_print", body), want);
}

#[test]
fn parse_errors_and_codes() {
    // Codes: 0 ok; 1 no digits (empty, "-", "-5" is fine); 2 malformed (a character that is not a digit, `+`, a point
    // without digits on either side, a second point); 3 more than 4 decimals; 4 out of range. `out` is untouched on error.
    let cases: &[(&str, u64)] = &[
        ("1,5", 2), ("1.23456", 3), ("1.2345", 0), ("", 1), ("-", 1), ("1.", 2), (".5", 2), ("-.5", 2), ("1.2.3", 2),
        ("+5", 2), ("1e3", 2), (" 1", 2), ("1 ", 2), ("--1", 2), ("abc", 2), ("0x10", 2),
        ("922337203685477.5808", 4), ("-922337203685477.5809", 4), ("922337203685478", 4), ("9223372036854775807", 4),
        ("99999999999999999999999", 4), ("99999999999999999999999.99999", 3), ("99999999999999999999x", 2),
        ("-922337203685477.5808", 0), ("922337203685477.5807", 0), ("0.0000", 0), ("-0", 0), ("00000000000000000000000001", 0),
    ];
    let mut body = String::new();
    for (k, (s, _)) in cases.iter().enumerate() {
        body += &format!("    let v{k}: i64 = 777\n    let e{k}: u64 = dec_parse(\"{s}\", str_len(\"{s}\"), &v{k})\n    print_u64(e{k})\n    print(\" \")\n    print_i64(v{k})\n    newline()\n");
    }
    let got = run_body("parse_codes", &body);
    for (line, (s, code)) in got.lines().zip(cases) {
        let (c, v) = line.split_once(' ').unwrap();
        assert_eq!(c, code.to_string(), "code for {s:?}");
        if *code != 0 {
            assert_eq!(v, "777", "`out` must stay untouched for {s:?}");
        }
    }
    assert_eq!(got.lines().count(), cases.len());
    // the length argument is honoured: only the first n bytes are read
    let body = r#"
    let v: i64 = 0
    let e: u64 = dec_parse("12.5abc", 4, &v)
    print_u64(e)
    newline()
    print_i64(v)
    newline()
    let e2: u64 = dec_parse("12.5abc", 5, &v)
    print_u64(e2)
    newline()
"#;
    assert_eq!(run_body("parse_len", body), "0\n125000\n2\n");
}

#[test]
fn add_sub_exact() {
    // 0.1 + 0.2 == 0.3 exactly (in binary floating point it is 0.30000000000000004).
    let body = r#"
    show(dec_add(d("0.1"), d("0.2")), 4)
    print_i64(dec_cmp(dec_add(d("0.1"), d("0.2")), d("0.3")))
    newline()
    show(dec_sub(d("0.3"), d("0.1")), 4)
    show(dec_add(d("-5.25"), d("2.75")), 4)
    show(dec_add(d("-5.25"), d("-2.75")), 4)
    show(dec_sub(d("-5.25"), d("-2.75")), 4)
    show(dec_sub(d("2.75"), d("5.25")), 4)
    show(dec_sub(d("0.0001"), d("0.0001")), 4)
    show(dec_add(d("922337203685477.5806"), d("0.0001")), 4)
    show(dec_sub(d("-922337203685477.5807"), d("0.0001")), 4)
    show(dec_add(d("922337203685477.5807"), d("-922337203685477.5808")), 4)
    show(dec_sub(d("-1"), d("922337203685476.5808")), 4)
"#;
    // by hand: 0.1+0.2 = 1000+2000 = 3000 = 0.3000; -5.25+2.75 = -2.50; -5.25-2.75 = -8.00; -5.25+2.75 = -2.50;
    // 2.75-5.25 = -2.50; MAX-1 + 1 = MAX; MIN+1 - 1 = MIN; MAX + MIN = -1 = -0.0001; -1 - 922337203685476.5808 = MIN
    let want = "0.3000\n0\n0.2000\n-2.5000\n-8.0000\n-2.5000\n-2.5000\n0.0000\n922337203685477.5807\n-922337203685477.5808\n-0.0001\n-922337203685477.5808\n";
    assert_eq!(run_body("add_sub", body), want);
}

#[test]
fn cmp_orders() {
    let body = r#"
    print_i64(dec_cmp(d("1"), d("2")))
    newline()
    print_i64(dec_cmp(d("2"), d("1")))
    newline()
    print_i64(dec_cmp(d("2"), d("2.0000")))
    newline()
    print_i64(dec_cmp(d("-2"), d("-1")))
    newline()
    print_i64(dec_cmp(d("-1"), d("0.0001")))
    newline()
    print_i64(dec_cmp(d("922337203685477.5807"), d("-922337203685477.5808")))
    newline()
    print_i64(dec_cmp(d("-922337203685477.5808"), d("922337203685477.5807")))
    newline()
"#;
    assert_eq!(run_body("cmp", body), "-1\n1\n0\n-1\n-1\n1\n-1\n");
}

#[test]
fn mul_div_round_half_away() {
    // the three named cases of the plan: 2.50 * 0.18 = 0.45; 1.005 rounded to 2 places = 1.01; -1.005 -> -1.01; 10 / 3 = 3.3333
    let body = r#"
    show(dec_mul(d("2.50"), d("0.18")), 2)
    show(dec_round(d("1.005"), 2), 2)
    show(dec_round(d("-1.005"), 2), 2)
    show(dec_div(d("10"), d("3")), 4)
"#;
    assert_eq!(run_body("named", body), "0.45\n1.01\n-1.01\n3.3333\n");
}

fn table_body(func: &str, rows: &[(&str, &str, &str)]) -> (String, String) {
    let mut body = String::new();
    let mut want = String::new();
    for (a, b, r) in rows {
        if *r == "OVERFLOW" {
            continue;
        }
        body += &format!("    show({func}(d(\"{a}\"), d(\"{b}\")), 4)\n");
        want += &format!("{r}\n");
    }
    (body, want)
}

fn stops_row(func: &str, op: &str, a: &str, b: &str) {
    let msg = format!("decimal error: {op} overflow\n");
    stops_body(&format!("ovf_{op}"), &format!("    show({func}(d(\"{a}\"), d(\"{b}\")), 4)"), &msg);
}


// (a, b, a*b), see b4_decimal_gen.py
const MUL: &[(&str, &str, &str)] = &[
    ("2.50", "0.18", "0.4500"),
    ("1.005", "1", "1.0050"),
    ("0.0001", "0.5", "0.0001"),
    ("-0.0001", "0.5", "-0.0001"),
    ("0.0003", "0.5", "0.0002"),
    ("-2.50", "0.18", "-0.4500"),
    ("-2.50", "-0.18", "0.4500"),
    ("2.50", "-0.18", "-0.4500"),
    ("123456.7891", "0.0001", "12.3457"),
    ("99999999.9999", "99999.9999", "9999999989990.0000"),
    ("0.3333", "3", "0.9999"),
    ("-0.3333", "3", "-0.9999"),
    ("0", "-5", "0.0000"),
    ("1000000", "1000000", "1000000000000.0000"),
    ("30000000000", "30000000", "OVERFLOW"),
    ("922337203685477.5807", "1", "922337203685477.5807"),
    ("-922337203685477.5808", "1", "-922337203685477.5808"),
    ("0.0001", "0.0001", "0.0000"),
];

// (a, b, a/b), see b4_decimal_gen.py
const DIV: &[(&str, &str, &str)] = &[
    ("10", "3", "3.3333"),
    ("-10", "3", "-3.3333"),
    ("10", "-3", "-3.3333"),
    ("-10", "-3", "3.3333"),
    ("2", "3", "0.6667"),
    ("-2", "3", "-0.6667"),
    ("1", "8", "0.1250"),
    ("0.0001", "2", "0.0001"),
    ("-0.0001", "2", "-0.0001"),
    ("0.0003", "2", "0.0002"),
    ("0.0001", "3", "0.0000"),
    ("100", "0.0001", "1000000.0000"),
    ("922337203685477.5807", "1", "922337203685477.5807"),
    ("-922337203685477.5808", "1", "-922337203685477.5808"),
    ("1", "0.0003", "3333.3333"),
    ("0", "7", "0.0000"),
    ("5", "0.5", "10.0000"),
    ("922337203685477", "0.0001", "OVERFLOW"),
];

// (a, places, round(a, places) printed to 4 places, a printed to `places` places), see b4_decimal_gen.py
const ROUND: &[(&str, u64, &str, &str)] = &[
    ("1.005", 2, "1.0100", "1.01"),
    ("-1.005", 2, "-1.0100", "-1.01"),
    ("1.0049", 2, "1.0000", "1.00"),
    ("-1.0049", 2, "-1.0000", "-1.00"),
    ("0.5", 0, "1.0000", "1"),
    ("-0.5", 0, "-1.0000", "-1"),
    ("0.4999", 0, "0.0000", "0"),
    ("-0.4999", 0, "0.0000", "0"),
    ("1.5", 0, "2.0000", "2"),
    ("2.5", 0, "3.0000", "3"),
    ("-2.5", 0, "-3.0000", "-3"),
    ("12.3456", 3, "12.3460", "12.346"),
    ("12.3455", 3, "12.3460", "12.346"),
    ("-12.3455", 3, "-12.3460", "-12.346"),
    ("12.3456", 4, "12.3456", "12.3456"),
    ("12.3456", 1, "12.3000", "12.3"),
    ("0.0050", 2, "0.0100", "0.01"),
    ("-0.0050", 2, "-0.0100", "-0.01"),
    ("0.0049", 2, "0.0000", "0.00"),
    ("-0.0049", 2, "0.0000", "0.00"),
    ("99.9999", 2, "100.0000", "100.00"),
    ("922337203685477.5807", 4, "922337203685477.5807", "922337203685477.5807"),
    ("922337203685477.4999", 0, "922337203685477.0000", "922337203685477"),
    ("-922337203685477.4999", 0, "-922337203685477.0000", "-922337203685477"),
    ("922337203685477.5", 0, "OVERFLOW", "922337203685478"),
    ("-922337203685477.5808", 0, "OVERFLOW", "-922337203685478"),
];

#[test]
fn mul_table() {
    let rows: Vec<(&str, &str, &str)> = MUL.to_vec();
    let (body, want) = table_body("dec_mul", &rows);
    assert_eq!(run_body("mul_table", &body), want);
}

#[test]
fn div_table() {
    let rows: Vec<(&str, &str, &str)> = DIV.to_vec();
    let (body, want) = table_body("dec_div", &rows);
    assert_eq!(run_body("div_table", &body), want);
}

#[test]
fn round_and_to_str_table() {
    let mut body = String::new();
    let mut want = String::new();
    for (a, p, rounded, printed) in ROUND {
        if *rounded != "OVERFLOW" {
            body += &format!("    show(dec_round(d(\"{a}\"), {p}), 4)\n");
            want += &format!("{rounded}\n");
        }
        body += &format!("    show(d(\"{a}\"), {p})\n");
        want += &format!("{printed}\n");
    }
    assert_eq!(run_body("round_table", &body), want);
}

#[test]
fn to_str_rounds_half_away_and_has_no_negative_zero() {
    // A Dec holds 4 places, so -0.00005 itself is not representable (dec_parse says code 3); its neighbours are.
    // -0.0050 at 2 places is a tie: -0.01. -0.0049 is below the tie: 0.00 (not "-0.00"). -0.0001 at 4 places is itself.
    // dec_mul(-0.0001, 0.5) is the exact tie -0.00005 and rounds away from zero to -0.0001.
    let body = r#"
    let v: i64 = 0
    print_u64(dec_parse("-0.00005", 8, &v))
    newline()
    show(d("-0.0050"), 2)
    show(d("-0.0049"), 2)
    show(d("-0.0001"), 4)
    show(d("-0.0001"), 0)
    show(dec_mul(d("-0.0001"), d("0.5")), 4)
    show(dec_mul(d("-0.0001"), d("0.5")), 2)
    show(dec_mul(d("0.0001"), d("-0.4999")), 4)
    show(d("922337203685477.5807"), 0)
    show(d("-922337203685477.5808"), 0)
    show(d("922337203685477.5807"), 3)
"#;
    // 922337203685477.5807 at 0 places = 922337203685478 (a printed string needs no Dec, so no overflow); at 3: ...5.581
    let want = "3\n-0.01\n0.00\n-0.0001\n0\n-0.0001\n0.00\n0.0000\n922337203685478\n-922337203685478\n922337203685477.581\n";
    assert_eq!(run_body("to_str_neg", body), want);
    // The byte count and the NUL.
    let body = r#"
    let b: [u8; 40]
    print_u64(dec_to_str(d("-12.5"), 2, &b))
    newline()
    print_u64(b[6])
    newline()
    print_u64(dec_to_str(d("0"), 0, &b))
    newline()
    print_u64(dec_to_str(d("922337203685477.5807"), 4, &b))
    newline()
"#;
    assert_eq!(run_body("to_str_len", body), "6\n0\n1\n20\n");
}

#[test]
fn overflow_exits_134() {
    // add / sub at the i64 limits (raw counts: dec_add(MAX, 1) is dec_add(i64::MAX, 0.0001)).
    stops_body("raw_add", "    print_i64(dec_add(9223372036854775807, 1))", "decimal error: add overflow\n");
    stops_row("dec_add", "add", MAX, "0.0001");
    stops_row("dec_add", "add", MIN, "-0.0001");
    stops_row("dec_add", "add", MAX, MAX);
    stops_row("dec_sub", "sub", MIN, "0.0001");
    stops_row("dec_sub", "sub", MAX, "-0.0001");
    stops_row("dec_sub", "sub", "0", MIN);
    // mul near the range limit: 30 000 000 000 * 30 000 000 = 9e17 (> 9.2e14)
    stops_row("dec_mul", "mul", "30000000000", "30000000");
    stops_row("dec_mul", "mul", MIN, "-1");
    stops_row("dec_mul", "mul", MAX, "1.0001");
    stops_row("dec_mul", "mul", MIN, MIN);
    // div: quotient too large, and i64::MIN / -1 (= 922337203685477.5808, one past the maximum)
    stops_row("dec_div", "div", "922337203685477", "0.0001");
    stops_row("dec_div", "div", MIN, "-1");
    // rounding up can leave the range: 922337203685477.5 -> 922337203685478
    stops_body("round_ovf", "    show(dec_round(d(\"922337203685477.5\"), 0), 4)", "decimal error: round overflow\n");
    // an exact negative extreme is fine
    assert_eq!(run_body("mul_min_ok", "    show(dec_mul(d(\"-922337203685477.5808\"), d(\"1\")), 4)"), "-922337203685477.5808\n");
}

#[test]
fn div_by_zero_exits_134() {
    let msg = "decimal error: div division by zero\n";
    stops_body("div0", "    show(dec_div(d(\"1\"), d(\"0\")), 4)", msg);
    stops_body("div0_zero", "    show(dec_div(d(\"0\"), d(\"0\")), 4)", msg);
    stops_body("div0_neg", "    show(dec_div(d(\"-7.5\"), d(\"0.0000\")), 4)", msg);
}

#[test]
fn places_out_of_range_stops() {
    stops_body("places5", "    show(dec_round(d(\"1\"), 5), 4)", "decimal error: round places out of range\n");
    stops_body("places_str", "    show(d(\"1\"), 5)", "decimal error: to_str places out of range\n");
}

#[test]
fn no_floats_in_the_library() {
    let src = std::fs::read_to_string(common::packages().join("lib/decimal.erkin")).unwrap();
    for word in ["f64", "fadd", "fsub", "fmul", "fdiv", "fsqrt", "itof", "ftoi", "flt", "fle", "feq"] {
        assert!(!src.contains(word), "lib/decimal.erkin must not use floats: found `{word}`");
    }
}

#[test]
fn unused_decimal_changes_nothing() {
    // A program that does not `use` decimal compiles to the same bytes whether or not lib/decimal.erkin exists.
    let main = "@sys\nuse text, io\n\nfn main() -> u64 {\n    print(\"hello\")\n    newline()\n    return 0\n}\n";
    let full = common::packages();
    let home = temp_dir("lib_without");
    std::fs::create_dir_all(home.join("lib")).unwrap();
    for e in std::fs::read_dir(full.join("lib")).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_str().unwrap().to_string();
        if p.is_file() && name != "decimal.erkin" {
            std::fs::copy(&p, home.join("lib").join(&name)).unwrap();
        }
    }
    std::fs::create_dir_all(home.join("contracts")).unwrap();
    for e in std::fs::read_dir(full.join("contracts")).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            std::fs::copy(&p, home.join("contracts").join(p.file_name().unwrap())).unwrap();
        }
    }
    let mut bins = Vec::new();
    for (i, h) in [full.clone(), home.clone()].iter().enumerate() {
        let dir = project(&format!("unused{i}"), main);
        let o = uncle_with_home(h, &["compile", dir.to_str().unwrap(), "with", "target:x86_64-linux-elf"]);
        assert_eq!(o.status.code(), Some(0), "{}", out(&o));
        bins.push(std::fs::read(dir.join("target/p")).unwrap());
    }
    assert!(!bins[0].is_empty());
    assert_eq!(bins[0], bins[1], "decimal.erkin must not change a program that does not use it");
}
