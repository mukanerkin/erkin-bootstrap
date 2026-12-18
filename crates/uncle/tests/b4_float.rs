//! Stage 4, task 1: float literals and the `f*` built-ins of the core (`docs/superpowers/specs/b4-decimals.md` §2.1).
//!
//! A binary64 number is an untyped 64-bit word holding its IEEE bit pattern. Every program here prints
//! 8-byte little-endian words to stdout and runs on both targets (native SSE2 and the `vm`), which must
//! agree byte for byte, NaNs included. Expected bit patterns come from the IEEE 754 tables / an independent
//! calculation (Python `struct`), never from the output of uncle itself.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b4float-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn project_with(tag: &str, contracts: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    let cfg = format!("layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [{contracts}]\n");
    let mut all = vec![("src/config.erkin".to_string(), cfg)];
    all.extend(files.iter().map(|(a, b)| (a.to_string(), b.to_string())));
    for (name, content) in all {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

/// A project named `p` (layer `sys`, no contracts) with the given files under `src/`.
fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    project_with(tag, "", files)
}

fn uncle(args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", temp_dir("home"))
        .env("UNCLE_LIB_DIR", temp_dir("lib"))
        .args(args)
        .output()
        .unwrap()
}

/// `main` body that prints each expression as one 8-byte little-endian word.
fn printing(exprs: &[&str]) -> String {
    let mut s = String::from("@metal\nstatic buf[8]\n\nfn emit(v: word) -> u64 {\n    store64(buf, v)\n    syscall(1, 1, buf, 8)\n    return 0\n}\n\n// A raw 64-bit pattern as a `word`: the builtins here are tested on bits, not on typed numbers.\nfn w(x: word) -> word {\n    return x\n}\n\nfn main() -> u64 {\n");
    for e in exprs {
        s.push_str(&format!("    emit({e})\n"));
    }
    s.push_str("    return 0\n}\n");
    s
}

/// Runs on both targets: no diagnostic, same exit code and stdout. Returns the printed words.
fn words_both_targets(dir: &Path) -> Vec<u64> {
    let d = dir.to_str().unwrap();
    let mk = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
    assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&mk), out(&vm));
    assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "both targets must give the same result");
    assert_eq!(mk.status.code(), Some(0), "exit code: {}", out(&mk));
    assert_eq!(mk.stdout.len() % 8, 0, "stdout must be whole words");
    mk.stdout.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect()
}

/// Prints the expressions and checks every printed word against the expected bits.
fn check(tag: &str, cases: &[(&str, u64)]) {
    let exprs: Vec<&str> = cases.iter().map(|c| c.0).collect();
    let d = project(tag, &[("src/p.erkin", &printing(&exprs))]);
    let got = words_both_targets(&d);
    assert_eq!(got.len(), cases.len(), "one word per expression");
    for ((e, want), g) in cases.iter().zip(&got) {
        assert_eq!(g, want, "`{e}`: got {g:#018x}, want {want:#018x}");
    }
}

/// The build must give a diagnostic: exit 2, empty stdout, no output written. Returns stderr.
fn diagnosed(dir: &Path, code: &str) -> String {
    let o = uncle(&["compile", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
    assert!(!dir.join("target/p").exists(), "no output may be written on a diagnostic");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(err.starts_with(&format!("error[{code}]")), "{code} was expected: {err}");
    err
}

const NAN: u64 = 0xFFF8_0000_0000_0000;
const INF: u64 = 0x7FF0_0000_0000_0000;

#[test]
fn float_literal_bits() {
    check(
        "lit",
        &[
            ("1.5", 0x3FF8_0000_0000_0000),
            ("0.1", 0x3FB9_9999_9999_999A),
            ("6.02e23", 0x44DF_DE9F_10A8_D361),
            ("1.0e-3", 0x3F50_624D_D2F1_A9FC),
            ("0.25", 0x3FD0_0000_0000_0000),
            ("1.0E300", 0x7E37_E43C_8800_759C),
            ("2.5e+0", 0x4004_0000_0000_0000),
            ("0.0", 0),
        ],
    );
}

#[test]
fn float_literal_as_const_value() {
    let src = "@metal\nconst HALF = 0.5\nstatic buf[8]\n\nfn main() {\n    store64(buf, HALF)\n    syscall(1, 1, buf, 8)\n    return 0\n}\n";
    let d = project("const", &[("src/p.erkin", src)]);
    assert_eq!(words_both_targets(&d), vec![0x3FE0_0000_0000_0000]);
}

#[test]
fn float_literal_malformed_e0080() {
    for lit in ["1.", ".5", "1e5", "1.e5", "1e999", "1.0e999", "1.5e", "1.5e+", "1.5x", "2.5.5"] {
        let d = project("bad", &[("src/p.erkin", &format!("@metal\nfn main() {{\n    return {lit}\n}}\n"))]);
        let err = diagnosed(&d, "E0080");
        assert!(err.contains("float literal"), "the message must say it is about a float literal (`{lit}`): {err}");
    }
}

#[test]
fn float_literal_not_here_e0081() {
    // `raw` bytes.
    let d = project("raw", &[("src/p.erkin", "@metal\nfn main() {\n    raw [1.5]\n    return 0\n}\n")]);
    diagnosed(&d, "E0081");
    // A byte `static` initializer.
    let d = project("static", &[("src/p.erkin", "@metal\nstatic t[8] = [1.5]\nfn main() {\n    return 0\n}\n")]);
    diagnosed(&d, "E0081");
}

#[test]
fn float_literal_as_match_pattern_e0081() {
    // `match` is a core feature: it reads the float node (`meta.kind` = 34) and reports E0081 through
    // `meta.error`, so uncle shows it as E0045 with the code at the start of the message (like `dbc`'s E0078).
    let src = "@metal\nfn main() {\n    match 1 {\n        1.5 => { return 1 }\n        _ => { return 0 }\n    }\n}\n";
    let dir = project_with("match", "", &[("src/p.erkin", src)]);
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env_remove("UNCLE_LIB_DIR")
        .env("ERKIN_HOME", common::packages())
        .args(["check", dir.to_str().unwrap()])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty: {}", out(&o));
    assert!(err.contains("E0081: ") && err.contains("p.erkin:4:9"), "E0081 at the pattern (4:9) was expected: {err}");
}

#[test]
fn arith_both_targets() {
    check(
        "arith",
        &[
            ("fadd(0.1, 0.2)", 0x3FD3_3333_3333_3334),
            ("fsub(1.5, 0.25)", 0x3FF4_0000_0000_0000),
            ("fmul(1.5, 4.0)", 0x4018_0000_0000_0000),
            ("fdiv(1.0, 4.0)", 0x3FD0_0000_0000_0000),
            ("fdiv(1.0, 0.0)", INF),
            ("fdiv(fsub(0.0, 1.0), 0.0)", 0xFFF0_0000_0000_0000),
            ("fsqrt(2.0)", 0x3FF6_A09E_667F_3BCD),
            ("fsqrt(w(0x8000000000000000))", 0x8000_0000_0000_0000),
        ],
    );
}

#[test]
fn compare_and_nan() {
    check(
        "cmp",
        &[
            ("flt(1.0, 2.0)", 1),
            ("flt(2.0, 1.0)", 0),
            ("flt(1.0, 1.0)", 0),
            ("fle(1.0, 1.0)", 1),
            ("fle(2.0, 1.0)", 0),
            ("feq(1.5, 1.5)", 1),
            ("feq(1.5, 2.5)", 0),
            ("feq(0.0, w(0x8000000000000000))", 1),
            ("flt(fdiv(0.0, 0.0), 1.0)", 0),
            ("flt(1.0, fdiv(0.0, 0.0))", 0),
            ("fle(fdiv(0.0, 0.0), 1.0)", 0),
            ("fle(1.0, fdiv(0.0, 0.0))", 0),
            ("feq(fdiv(0.0, 0.0), fdiv(0.0, 0.0))", 0),
            ("flt(fsub(0.0, 1.0), 0.0)", 1),
            ("fle(fsub(0.0, 1.0), 0.0)", 1),
            ("flt(1.0, w(0x7FF0000000000000))", 1),
            ("flt(w(0x7FF0000000000000), 1.0)", 0),
        ],
    );
}

#[test]
fn nan_bits_identical() {
    check(
        "nan",
        &[
            // Non-NaN inputs, NaN result: the x86 default NaN.
            ("fdiv(0.0, 0.0)", NAN),
            ("fsub(w(0x7FF0000000000000), w(0x7FF0000000000000))", NAN),
            ("fmul(0.0, w(0x7FF0000000000000))", NAN),
            ("fsqrt(fsub(0.0, 1.0))", NAN),
            // A NaN input: the first NaN operand, quieted (bit 51 set), payload and sign kept.
            ("fadd(w(0x7FF0000000000001), 1.0)", 0x7FF8_0000_0000_0001),
            ("fadd(1.0, w(0x7FF0000000000007))", 0x7FF8_0000_0000_0007),
            ("fadd(w(0x7FF8000000000001), w(0x7FF8000000000002))", 0x7FF8_0000_0000_0001),
            ("fadd(w(0x7FF8000000000002), w(0x7FF0000000000001))", 0x7FF8_0000_0000_0002),
            ("fadd(w(0x7FF0000000000003), w(0x7FF8000000000002))", 0x7FF8_0000_0000_0003),
            ("fsub(1.0, w(0xFFF0000000000001))", 0xFFF8_0000_0000_0001),
            ("fmul(w(0xFFF8000000000005), 2.0)", 0xFFF8_0000_0000_0005),
            ("fdiv(w(0x7FF0000000000009), w(0x7FF8000000000004))", 0x7FF8_0000_0000_0009),
            ("fsqrt(w(0x7FF0000000000001))", 0x7FF8_0000_0000_0001),
            ("fsqrt(w(0xFFF8000000000006))", 0xFFF8_0000_0000_0006),
        ],
    );
}

#[test]
fn itof_ftoi() {
    let neg = |v: i64| v as u64;
    check(
        "conv",
        &[
            ("itof(w(-3))", 0xC008_0000_0000_0000),
            ("itof(0)", 0),
            ("itof(1)", 0x3FF0_0000_0000_0000),
            // 2^53 + 1 is a tie between 2^53 and 2^53 + 2: round to even gives 2^53.
            ("itof(9007199254740993)", 0x4340_0000_0000_0000),
            // 2^53 + 3 is a tie between 2^53 + 2 and 2^53 + 4: even mantissa is 2^53 + 4.
            ("itof(9007199254740995)", 0x4340_0000_0000_0002),
            ("itof(w(0x7FFFFFFFFFFFFFFF))", 0x43E0_0000_0000_0000),
            ("itof(w(0x8000000000000000))", 0xC3E0_0000_0000_0000),
            ("ftoi(fsub(0.0, 2.7))", neg(-2)),
            ("ftoi(2.7)", 2),
            ("ftoi(0.9)", 0),
            ("ftoi(fsub(0.0, 0.9))", 0),
            ("ftoi(fdiv(0.0, 0.0))", 0x8000_0000_0000_0000),
            ("ftoi(1.0e300)", 0x8000_0000_0000_0000),
            ("ftoi(fdiv(1.0, 0.0))", 0x8000_0000_0000_0000),
            ("ftoi(w(0xC3E0000000000000))", 0x8000_0000_0000_0000),
            ("ftoi(w(0x43E0000000000000))", 0x8000_0000_0000_0000),
            ("ftoi(w(0x43DFFFFFFFFFFFFF))", 0x7FFF_FFFF_FFFF_FC00),
            ("ftoi(w(0x7FF0000000000001))", 0x8000_0000_0000_0000),
        ],
    );
}

#[test]
fn builtins_reserved_e0008() {
    for name in ["fadd", "fsub", "fmul", "fdiv", "fsqrt", "flt", "fle", "feq", "itof", "ftoi"] {
        let d = project("reserved", &[("src/p.erkin", &format!("@metal\nfn {name}() {{\n    return 0\n}}\n\nfn main() {{\n    return 0\n}}\n"))]);
        diagnosed(&d, "E0008");
    }
}

#[test]
fn builtin_arity_e0009() {
    for src in ["fadd(1.0)", "fsqrt(1.0, 2.0)", "itof()", "feq(1.0, 2.0, 3.0)"] {
        let d = project("arity", &[("src/p.erkin", &format!("@metal\nfn main() {{\n    return {src}\n}}\n"))]);
        diagnosed(&d, "E0009");
    }
}
