//! Stage 1, task 2: a small library written in Erkin (`lib/{text,io,args,rand,time}.erkin`).
//!
//! Each test sets up a temporary project, **copies** the `lib/*.erkin` files into the project's `src/` directory
//! (M5's multi-file mechanism; the directory `use` and the `lib` lookup tier are developed
//! in parallel in task 1) and runs the test program on both targets (`x86_64-linux-elf` and `vm`).
//! The exit code, stdout and stderr of both targets must be the same and must meet the expectation.
//!
//! The expected values were computed by hand and the reasoning is written in the comment next to them; they were not
//! copied from the code's output.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

mod common;

/// Repository root (`crates/uncle` is two levels up).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
        // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b1lib-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// The library does not come with uncle: it is in `erkin-contracts` and uncle finds it in the user tier
/// (`$ERKIN_HOME/lib`, `ERKIN_HOME` = `packages/erkin-contracts`) bulur.
/// Checks that the five tested modules are in place and returns the directory that will be `ERKIN_HOME`.
fn library_dir() -> PathBuf {
    let home = common::packages();
    let lib = home.join("lib");
        // As the library grows (B2: buf, list, map, mem) it is not the count but the presence of the five
        // modules this test exercises that is checked.
    for m in ["text", "io", "args", "rand", "time"] {
                assert!(lib.join(format!("{m}.erkin")).is_file(), "lib/{m}.erkin not found");
    }
    home
}

/// The `<temporary>/p` project: `src/p.erkin` = `main`, the library comes through `use` from the `lib` tier,
/// `contracts = [types, while, for]`, layer `sys`.
fn project(tag: &str, main: &str) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types, while, for]\n";
    std::fs::write(p.join("src/config.erkin"), cfg).unwrap();
    p
}

/// `uncle run p with target:<target> [and args:"…"]`, in the project's parent directory; stdin is `input`.
fn run_on(p: &Path, target_name: &str, args: Option<&str>, input: &[u8]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    let mut a: Vec<String> = vec!["run".into(), "p".into(), "with".into(), format!("target:{target_name}")];
    if let Some(x) = args {
        a.push("and".into());
        a.push(format!("args:{x}"));
    }
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", library_dir())
        .env_remove("UNCLE_LIB_DIR")
        .args(&a)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
        // Write the long input on a separate thread: so that it does not deadlock even if the program finishes without reading.
    let mut stdin = c.stdin.take().unwrap();
    let data = input.to_vec();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&data);
    });
    let o = c.wait_with_output().unwrap();
    writer.join().unwrap();
    o
}

/// Runs the program on both targets; both must give the same result, exit 0 and an empty stderr.
/// Returns stdout.
fn both_targets(p: &Path, args: Option<&str>, input: &[u8]) -> String {
    let m = run_on(p, "x86_64-linux-elf", args, input);
    let v = run_on(p, "vm", args, input);
        assert_eq!(m.status.code(), Some(0), "the machine code must exit with 0: {}", out(&m));
        assert!(m.stderr.is_empty(), "stderr must be empty in machine code: {}", out(&m));
        assert_eq!(v.status.code(), Some(0), "the vm must exit with 0: {}", out(&v));
        assert!(v.stderr.is_empty(), "stderr must be empty in the vm: {}", out(&v));
        assert_eq!(m.stdout, v.stdout, "machine code and the vm gave different stdout:\n{}\n---\n{}", out(&m), out(&v));
    String::from_utf8_lossy(&m.stdout).into_owned()
}

fn run_ok(tag: &str, main: &str) -> String {
    both_targets(&project(tag, main), None, b"")
}

// ---------------------------------------------------------------- text

#[test]
fn text_str_len_eq_cmp() {
        // Each check prints one letter: `1` if true, `0` if false. Ends with ` ` + a number.
    let s = run_ok(
        "str",
        r#"@sys
use io, text

fn b(c: u64) -> u64 {
    if c {
        return print("1")
    }
    return print("0")
}

fn main() -> u64 {
    print_u64(str_len(""))
    print(" ")
    print_u64(str_len("abc"))
    print(" ")
    print_u64(str_len("é"))
    print(" ")
    b(str_eq("abc", "abc"))
    b(str_eq("abc", "abd") == 0)
    b(str_eq("ab", "abc") == 0)
    b(str_eq("", ""))
    b(str_cmp("ab", "abc") < 0)
    b(str_cmp("abc", "ab") > 0)
    b(str_cmp("abc", "abc") == 0)
    b(str_cmp("a", "b") < 0)
        // The 0xFF byte is compared unsigned: "\xff" > "a" (255 > 97).
    let high: [u8; 2]
    high[0] = 255
    b(str_cmp(&high, "a") > 0)
    newline()
    return 0
}
"#,
    );
    // "" → 0; "abc" → 3; "é" is two bytes in UTF-8 (C3 A9) → 2.
        assert_eq!(s, "0 3 2 111111111\n", "str_len/str_eq/str_cmp results");
}

#[test]
fn text_mem_copy_set_eq() {
    let s = run_ok(
        "mem",
        r#"@sys
use io, text

fn main() -> u64 {
    let a: [u8; 8]
    let b: [u8; 8]
        // mem_set: 5 bytes of 'x' (120); returns n.
    print_u64(mem_set(&a, 120, 5))
    print(" ")
    print(&a)
    print(" ")
        // mem_copy: "abc" → b; returns n.
    print_u64(mem_copy(&b, "abcdef", 3))
    print(" ")
    print(&b)
    print(" ")
    print_u64(mem_eq(&b, "abz", 2))
    print_u64(mem_eq(&b, "abz", 3))
    print_u64(mem_eq(&b, "zzz", 0))
        // mem_set with 0 bytes: touches nothing.
    mem_set(&a, 65, 0)
    print(" ")
    print(&a)
    newline()
    return 0
}
"#,
    );
        // mem_eq: the first 2 bytes "ab" = "ab" → 1; 3 bytes "abc" ≠ "abz" → 0; 0 bytes are always equal → 1.
        assert_eq!(s, "5 xxxxx 3 abc 101 xxxxx\n", "mem_set/mem_copy/mem_eq results");
}

#[test]
fn text_u64_to_dec_limits() {
    let s = run_ok(
        "u64dec",
        r#"@sys
use io, text

fn show(v: u64) -> u64 {
    let buf: [u8; 21]
    let n: u64 = u64_to_dec(v, &buf)
    print(&buf)
    print(" ")
    print_u64(n)
    newline()
    return 0
}

fn main() -> u64 {
    show(0)
    show(7)
    show(10)
    show(1234567890)
    show(0xFFFFFFFFFFFFFFFF)
    return 0
}
"#,
    );
        // u64::MAX = 2^64 - 1 = 18446744073709551615 (20 digits).
    assert_eq!(
        s,
        "0 1\n7 1\n10 2\n1234567890 10\n18446744073709551615 20\n",
                "u64_to_dec boundary values and lengths"
    );
}

#[test]
fn text_i64_to_dec_limits() {
    let s = run_ok(
        "i64dec",
        r#"@sys
use io, text

fn show(v: i64) -> u64 {
    let buf: [u8; 21]
    let n: u64 = i64_to_dec(v, &buf)
    print(&buf)
    print(" ")
    print_u64(n)
    newline()
    return 0
}

fn main() -> u64 {
    show(0)
    show(-1)
    show(42)
    show(9223372036854775807)
    show(-9223372036854775808)
    return 0
}
"#,
    );
    // i64::MAX = 2^63 - 1 = 9223372036854775807; i64::MIN = -2^63 (20 bytes with the minus).
    assert_eq!(
        s,
        "0 1\n-1 2\n42 2\n9223372036854775807 19\n-9223372036854775808 20\n",
                "i64_to_dec boundary values and lengths"
    );
}

#[test]
fn text_u64_to_base() {
    let s = run_ok(
        "base",
        r#"@sys
use io, text

fn show(v: u64, base: u64) -> u64 {
    let buf: [u8; 65]
    let n: u64 = u64_to_base(v, base, &buf)
    print(&buf)
    print(" ")
    print_u64(n)
    newline()
    return 0
}

fn main() -> u64 {
    show(255, 16)
    show(5, 2)
    show(0, 2)
    show(0xDEADBEEF, 16)
    show(8, 8)
    show(35, 3)
    show(0xFFFFFFFFFFFFFFFF, 2)
    return 0
}
"#,
    );
    // 255 = 0xff; 5 = 101b; 0 → "0"; 8 = 10 (taban 8); 35 = 1·27 + 0·9 + 2·3 + 2 = "1022" (taban 3);
        // u64::MAX in binary is 64 `1`s.
    let birler = "1".repeat(64);
    assert_eq!(
        s,
        format!("ff 2\n101 3\n0 1\ndeadbeef 8\n10 2\n1022 4\n{birler} 64\n"),
                "u64_to_base results"
    );
}

#[test]
fn text_dec_to_u64() {
    let s = run_ok(
        "decu64",
        r#"@sys
use io, text

fn try_it(s: *u8) -> u64 {
    let v: u64 = 77
    let ok: u64 = dec_to_u64(s, str_len(s), &v)
    print_u64(ok)
    print(":")
    if ok {
        print_u64(v)
    }
    newline()
    return 0
}

fn main() -> u64 {
    try_it("123")
    try_it("0")
    try_it("007")
    try_it("18446744073709551615")
    try_it("18446744073709551616")
    try_it("99999999999999999999")
    try_it("12a")
    try_it("")
    try_it("-1")
        // A length n truncates the string: the first two bytes of the string "123" → 12.
    let v: u64 = 0
    print_u64(dec_to_u64("123", 2, &v))
    print(":")
    print_u64(v)
    newline()
    return 0
}
"#,
    );
        // u64::MAX is valid; one more (…616) and twenty 9s overflow; a letter, the empty string and a minus are invalid.
    assert_eq!(
        s,
        "1:123\n1:0\n1:7\n1:18446744073709551615\n0:\n0:\n0:\n0:\n0:\n1:12\n",
                "dec_to_u64 results"
    );
}

#[test]
fn text_dec_to_i64() {
    let s = run_ok(
        "deci64",
        r#"@sys
use io, text

fn try_it(s: *u8) -> u64 {
    let v: i64 = 77
    let ok: u64 = dec_to_i64(s, str_len(s), &v)
    print_u64(ok)
    print(":")
    if ok {
        print_i64(v)
    }
    newline()
    return 0
}

fn main() -> u64 {
    try_it("-42")
    try_it("42")
    try_it("-0")
    try_it("9223372036854775807")
    try_it("9223372036854775808")
    try_it("-9223372036854775808")
    try_it("-9223372036854775809")
    try_it("-")
    try_it("")
    try_it("--1")
    try_it("+1")
    return 0
}
"#,
    );
        // The i64 range is [-2^63, 2^63 - 1]: 9223372036854775808 is valid only with a minus.
        // A lone '-' (no digits), a double minus and '+' are invalid.
    assert_eq!(
        s,
        "1:-42\n1:42\n1:0\n1:9223372036854775807\n0:\n1:-9223372036854775808\n0:\n0:\n0:\n0:\n0:\n",
                "dec_to_i64 results"
    );
}

#[test]
fn text_fixed_to_dec() {
    let s = run_ok(
        "fixed",
        r#"@sys
use io, text

fn show(v: i64, d: u64) -> u64 {
    let buf: [u8; 48]
    let n: u64 = fixed_to_dec(v, d, &buf)
    print(&buf)
    print(" ")
    print_u64(n)
    newline()
    return 0
}

fn main() -> u64 {
    show(45000, 2)
    show(-5, 2)
    show(7, 0)
    show(0, 2)
    show(123, 1)
    show(-123456, 3)
    show(5, 4)
    show(-9223372036854775808, 2)
    return 0
}
"#,
    );
        // 45000/100 = 450.00; -5/100 = -0.05; no point with 0 digits; 0 → 0.00; 123/10 = 12.3;
    // -123456/1000 = -123.456; 5/10000 = 0.0005; i64::MIN/100 = -92233720368547758.08.
    assert_eq!(
        s,
        "450.00 6\n-0.05 5\n7 1\n0.00 4\n12.3 4\n-123.456 8\n0.0005 6\n-92233720368547758.08 21\n",
                "fixed_to_dec results"
    );
}

// ---------------------------------------------------------------- io

#[test]
fn io_print_and_number() {
    let s = run_ok(
        "print",
        r#"@sys
use io

fn main() -> u64 {
    // print returns the number of bytes it wrote.
    let n: u64 = print("hello")
    newline()
    print_u64(n)
    newline()
    print_n("abcdef", 3)
    newline()
    print_u64(0)
    print(" ")
    print_u64(18446744073709551615)
    newline()
    print_i64(-7)
    print(" ")
    print_i64(0)
    print(" ")
    print_i64(-9223372036854775808)
    newline()
    print("")
        // eprint goes to stderr; it must not show in stdout. (Since the test expects an empty stderr,
        // it is called here with an empty string: it returns 0.)
    print_u64(eprint(""))
    newline()
    return 0
}
"#,
    );
    assert_eq!(
        s,
        "hello\n5\nabc\n0 18446744073709551615\n-7 0 -9223372036854775808\n0\n",
                "output of print/print_n/print_u64/print_i64/newline"
    );
}

#[test]
fn io_eprint_goes_to_stderr() {
    let p = project(
        "eprint",
        r#"@sys
use io

fn main() -> u64 {
    eprint("warn")
    print("done")
    return 0
}
"#,
    );
    let m = run_on(&p, "x86_64-linux-elf", None, b"");
    let v = run_on(&p, "vm", None, b"");
    for (o, target_name) in [(&m, "makine kodu"), (&v, "vm")] {
                assert_eq!(o.status.code(), Some(0), "{target_name}: must exit with 0: {}", out(o));
                assert_eq!(o.stdout, b"done", "{target_name}: stdout must be only `done`");
                assert_eq!(o.stderr, b"warn", "{target_name}: stderr must be `warn`");
    }
}

#[test]
fn io_print_padded() {
    let s = run_ok(
        "padded",
        r#"@sys
use io

fn main() -> u64 {
    print("[")
    print_padded("ab", 5, 1)
    print("][")
    print_padded("ab", 5, 0)
    print("][")
    print_padded("abcdefg", 3, 1)
    print("][")
    print_padded("abc", 3, 0)
    print("][")
    print_padded("", 2, 1)
    print("]")
    newline()
    return 0
}
"#,
    );
        // A string longer than the width is not truncated; no padding at exactly the width; the empty string is two spaces.
        assert_eq!(s, "[   ab][ab   ][abcdefg][abc][  ]\n", "print_padded alignment");
}

/// Reads stdin line by line; prints each line as `<length>[<line>]`, and the return value at the end.
const LINE_PROG: &str = r#"@sys
use io

fn main() -> u64 {
    let r: LineReader
    line_init(&r, 0)
    let line: [u8; 100]
    let n: i64 = line_next(&r, &line, 100)
    while n >= 0 {
        print_i64(n)
        print("[")
        print(&line)
        print("]")
        newline()
        n = line_next(&r, &line, 100)
    }
    print_i64(n)
    newline()
        // Still -1 after EOF.
    print_i64(line_next(&r, &line, 100))
    newline()
    return 0
}
"#;

#[test]
fn io_line_reader() {
    let p = project("line", LINE_PROG);
        // A last line without a line end is also returned; an empty line has length 0.
    let s = both_targets(&p, None, b"a\n\nbcd");
        assert_eq!(s, "1[a]\n0[]\n3[bcd]\n-1\n-1\n", "lines: a, empty, bcd, then EOF");
    let s = both_targets(&p, None, b"");
        assert_eq!(s, "-1\n-1\n", "on empty input the first call is EOF");
    let s = both_targets(&p, None, b"x\n");
        assert_eq!(s, "1[x]\n-1\n-1\n", "input ending with a line end gives no extra empty line");
        // Input exceeding the buffer (4096) boundary: 3000 lines of "ab" (3 bytes each, 9000 in total).
    let input = "ab\n".repeat(3000);
    let s = both_targets(&p, None, input.as_bytes());
    let expected = format!("{}-1\n-1\n", "2[ab]\n".repeat(3000));
        assert_eq!(s, expected, "lines falling on the buffer boundary must not be split");
}

#[test]
fn io_line_reader_long_line() {
    let p = project("long", LINE_PROG);
        // A 5000-byte line does not fit max 100 → -2; the loop ends. The line after it is not reached
        // because the program stops at -2; the behavior of the second call is in the program below.
    let input = format!("{}\nend\n", "x".repeat(5000));
    let s = both_targets(&p, None, input.as_bytes());
        // After -2 the last call must have skipped the rest of the long line and reads "end" (3).
        assert_eq!(s, "-2\n3\n", "a long line gives -2, the next call the next line");
        // Exact boundary: 99 bytes (max-1) fit, 100 bytes do not.
    let input = format!("{}\n{}\n", "y".repeat(99), "z".repeat(100));
    let s = both_targets(&p, None, input.as_bytes());
        assert_eq!(s, format!("99[{}]\n-2\n-1\n", "y".repeat(99)), "99 bytes fit, 100 bytes give -2");
}

#[test]
fn io_file_open_read() {
    let p = project(
        "file",
        r#"@sys
use io

fn main() -> u64 {
    let fd: i64 = file_open_read("data.txt")
    if fd < 0 {
        print("acilamadi")
        return 1
    }
    let r: LineReader
    line_init(&r, fd as u64)
    let line: [u8; 64]
    while line_next(&r, &line, 64) >= 0 {
        print(&line)
        print("|")
    }
    print_u64(file_close(fd as u64))
    newline()
        // A file that does not exist: -ENOENT (-2).
    print_i64(file_open_read("no/such/file/here"))
    newline()
    return 0
}
"#,
    );
        // The program runs in the directory uncle runs in (the project's parent directory).
    std::fs::write(p.parent().unwrap().join("data.txt"), "one\ntwo\nthree").unwrap();
    let s = both_targets(&p, None, b"");
        assert_eq!(s, "one|two|three|0\n-2\n", "the file's lines must be read; a missing file gives -ENOENT");
}

// ---------------------------------------------------------------- args

/// A program that queries arguments. Prints `-` when absent.
const ARGS_PROG: &str = r#"@sys
use io, args

fn show(s: *u8) -> u64 {
    if s == 0 {
        return print("-")
    }
    print("<")
    print(s)
    return print(">")
}

fn main() -> u64 {
    show(arg("input"))
    show(arg("repeat"))
    show(arg("absent"))
    show(arg("inp"))
    print(" ")
    print_u64(arg_has("input"))
    print_u64(arg_has("absent"))
    print(" ")
    print_u64(arg_pos_count())
    print(" ")
    show(arg_pos(0))
    show(arg_pos(1))
    show(arg_pos(2))
    newline()
    return 0
}
"#;

#[test]
fn args_named_and_unnamed() {
    let p = project("args", ARGS_PROG);
    let s = both_targets(&p, Some("input:a.txt, repeat:5, b"), b"");
        assert_eq!(s, "<a.txt><5>-- 10 1 <b>--\n", "named and unnamed arguments");
    let s = both_targets(&p, None, b"");
        assert_eq!(s, "---- 00 0 ---\n", "with no arguments everything is absent");
        // Several unnamed arguments, among the named ones; a named argument with an empty value.
    let s = both_targets(&p, Some("x, input:, y, repeat:1:2"), b"");
        assert_eq!(s, "<><1:2>-- 10 2 <x><y>-\n", "an empty value and ':' in a value are preserved");
}

#[test]
fn args_same_prefix() {
    let p = project("prefix", ARGS_PROG);
        // With `inputx:1` present arg("input") is absent; with `in:2` present arg("inp") is absent (exact name match).
    let s = both_targets(&p, Some("inputx:1, in:2"), b"");
        assert_eq!(s, "---- 00 0 ---\n", "an argument with the same prefix but a different name must not match");
}

// ---------------------------------------------------------------- rand

#[test]
fn rand_xorshift_known() {
    let s = run_ok(
        "rand",
        r#"@sys
use io, rand

fn main() -> u64 {
    let r: Rng
    rng_init(&r, 42)
    print_u64(rng_next(&r))
    newline()
    print_u64(rng_next(&r))
    newline()
    print_u64(rng_next(&r))
    newline()
        // Seed 0 would lock xorshift at zero; a fixed non-zero seed is used.
    rng_init(&r, 0)
    if r.s == 0 {
        print("zero")
        newline()
    }
    if rng_next(&r) == 0 {
        print("zero")
        newline()
    }
    return 0
}
"#,
    );
        // xorshift64* (Vigna): x ^= x >> 12; x ^= x << 25; x ^= x >> 27; output x * 0x2545F4914F6CDD1D.
        // The first step with seed 42 by hand:
    //   x >> 12 = 0 → x = 42
        //   x << 25 = 42 · 2^25 = 1409286144; no bit overlaps with 42 → x = 1409286186
        //   x >> 27 = ⌊1409286186 / 134217728⌋ = 10; the low 6 bits 101010 ^ 001010 = 100000
    //   → x = 1409286144 + 32 = 1409286176
        // The product and the next two steps were found with an independent big-integer calculation (Python, mod 2^64):
    //   durumlar 1409286176, 47299340976525346, 142435135655313518
        //   outputs are below.
    assert_eq!(
        s,
        "6255019084209693600\n14430073426741505498\n14575455857230217846\n",
                "the first three xorshift64* values after rng_init(42)"
    );
}

#[test]
fn rand_below_in_range() {
    let s = run_ok(
        "below",
        r#"@sys
use io, rand

fn main() -> u64 {
    let r: Rng
    rng_init(&r, rng_seed_os())
    let kotu: u64 = 0
    let gorulen: [u8; 10]
    for i in 0..1000 {
        let v: u64 = rng_below(&r, 10)
        if v >= 10 {
            kotu = kotu + 1
        } else {
            gorulen[v] = 1
        }
    }
    // n = 1: her zaman 0.
    for i in 0..100 {
        if rng_below(&r, 1) != 0 {
            kotu = kotu + 1
        }
    }
    let farkli: u64 = 0
    for i in 0..10 {
        farkli = farkli + gorulen[i]
    }
    print_u64(kotu)
    print(" ")
        // In 1000 draws all 10 values must be seen (the probability that one never appears ≈ 10 · 0.9^1000).
    print_u64(farkli)
    newline()
    return 0
}
"#,
    );
        assert_eq!(s, "0 10\n", "rng_below is always within [0, n) and covers all values");
}

// ---------------------------------------------------------------- time

#[test]
fn time_monotonic() {
    let s = run_ok(
        "time",
        r#"@sys
use io, time

fn main() -> u64 {
    let a: u64 = now_ns()
    let total: u64 = 0
    for i in 0..10000 {
        total = total + i
    }
    let b: u64 = now_ns()
    if b >= a {
        print("rising")
    }
    print(" ")
    if a > 0 {
        print("positive")
    }
    print(" ")
    // 2020-01-01 = 1577836800 sn; 2100-01-01 = 4102444800 sn.
    let w: u64 = wall_secs()
    if w > 1577836800 && w < 4102444800 {
        print("sane")
    }
    newline()
    return 0
}
"#,
    );
        assert_eq!(s, "rising positive sane\n", "the monotonic clock rises, the wall clock is in a sane range");
}

/// If the submodule is not cloned (git leaves the directory empty) the tests do not pass silently: the helper
/// fails with a named error that suggests `git submodule update --init`.
#[test]
#[should_panic(expected = "is not cloned; run `git submodule update --init` in the repo root")]
fn packages_not_cloned_fails_by_name() {
        let root_dir = temp_dir("empty-root");
    std::fs::create_dir_all(root_dir.join("packages/erkin-contracts")).unwrap();
    common::packages_in(&root_dir);
}
