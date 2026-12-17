//! Basic tests of M4-2 Task 1: the `types` contract that ships with the install gives integer types
//! their meaning (wrapping arithmetic, signed comparison and division, implicit widening,
//! narrowing and layer diagnostics) and leaves untyped code alone.
//! Environment variables are given only to the child process.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Root of the repository (`crates/uncle` is two levels up).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps the directories of two tests that pick the same label apart.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m42t-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("contracts/ must exist at the repo root")
}

/// The install directory is the repo's `contracts/`; the user directory is an empty temporary directory.
fn uncle() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"));
    c.env("UNCLE_CONTRACTS_DIR", contracts_dir()).env("ERKIN_HOME", temp_dir("home"));
    c
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Copies project `tests/m42/basic/<name>` (except cache/target) to a temporary directory.
fn copy_project(name: &str) -> PathBuf {
    fn rec(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let name = e.file_name();
            if name == "cache" || name == "target" {
                continue;
            }
            let (f, t) = (e.path(), to.join(&name));
            if f.is_dir() { rec(&f, &t) } else { std::fs::copy(&f, &t).map(|_| ()).unwrap() }
        }
    }
    let to = temp_dir(name).join(name);
    rec(&root().join("tests/m42/basic").join(name), &to);
    to
}

/// Copies project `type`, writes `source` to its entry; if `list` is given it replaces the list in config.
fn typed_project(source: &str, list: Option<&str>) -> PathBuf {
    let dir = copy_project("type");
    std::fs::write(dir.join("src/type.erkin"), source).unwrap();
    if let Some(l) = list {
        let path = dir.join("src/config.erkin");
        let cfg = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, cfg.replace("contracts = [types]", &format!("contracts = {l}"))).unwrap();
    }
    dir
}

fn command(sub: &str, dir: &Path) -> Output {
    uncle().arg(sub).arg(dir).output().unwrap()
}

/// Runs `source` with `contracts = [types]` and returns the exit code.
fn run_source(source: &str) -> i32 {
    let o = command("run", &typed_project(source, None));
    assert!(o.stderr.is_empty(), "there must be no diagnostic: {}", out(&o));
    o.status.code().unwrap_or_else(|| panic!("no exit code: {}", out(&o)))
}

/// A diagnostic is expected: exit 2, empty stdout, no output file written; returns stderr.
fn expect_diag(source: &str) -> String {
    let dir = typed_project(source, None);
    let o = command("compile", &dir);
    assert_eq!(o.status.code(), Some(2), "the diagnostic exit code must be 2: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty: {}", out(&o));
    assert!(!dir.join("target").exists(), "no output must be written on a diagnostic");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn u8_wraps() {
    let k = run_source("@metal\nfn main() {\n    let x: u8 = 255\n    x = x + 1\n    return x\n}\n");
    assert_eq!(k, 0, "u8 255 + 1 must wrap to 0");
}

#[test]
fn u8_zero_minus_one() {
    let k = run_source("@metal\nfn main() {\n    let x: u8 = 0\n    x = x - 1\n    return x\n}\n");
    assert_eq!(k, 255, "u8 0 - 1 must wrap to 255");
}

#[test]
fn i8_wraps() {
    let k = run_source("@metal\nfn main() {\n    let y: i8 = 127\n    y = y + 1\n    return y as u8\n}\n");
    assert_eq!(k, 128, "i8 127 + 1 = -128, as u8 it is 128");
}

#[test]
fn u32_rotate() {
    let k = run_source(
        "@metal\nfn rotr(x: u32, n: u32) -> u32 {\n    return (x >> n) | (x << (32 - n))\n}\nfn main() {\n    let r = rotr(0x80000001 as u32, 1)\n    return r >> 24\n}\n",
    );
    assert_eq!(k, 0xC0, "rotr(0x80000001, 1) = 0xC0000000, the top byte must be 192");
}

#[test]
fn signed_comparison() {
    let k = run_source("@metal\nfn main() {\n    let a: i32 = -1\n    return a < 1\n}\n");
    assert_eq!(k, 1, "i32 -1 < 1 must be true (it would be 0 as unsigned)");
    let k = run_source("@metal\nfn main() {\n    let a: i32 = -1\n    return a > 1\n}\n");
    assert_eq!(k, 0, "i32 -1 > 1 must be false");
}

#[test]
fn signed_division() {
    let k = run_source("@metal\nfn main() {\n    let a: i32 = -7\n    return (a / 2) as u8\n}\n");
    assert_eq!(k, 253, "-7 / 2 = -3, as u8 it is 253");
    let k = run_source("@metal\nfn main() {\n    let a: i32 = -7\n    return (a % 2) as u8\n}\n");
    assert_eq!(k, 255, "-7 % 2 = -1, as u8 it is 255");
}

#[test]
fn implicit_widening() {
    let k = run_source("@metal\nfn main() {\n    let a: u8 = 200\n    let b: u32 = a\n    return b\n}\n");
    assert_eq!(k, 200, "the u8 → u32 implicit widening must keep the value");
}

#[test]
fn narrowing_diagnostic() {
    let e = expect_diag("@metal\nfn main() {\n    let a: u64 = 1\n    let b: u32 = a\n    return b\n}\n");
    assert!(e.contains("E0045") && e.contains("types"), "the E0045 of the types contract was expected: {e}");
    assert!(e.contains("u64") && e.contains("u32") && e.contains("as"), "the message must name the two types and `as`: {e}");
    assert!(e.contains("type.erkin:4:18"), "the position must be the value expression: {e}");
}

#[test]
fn sys_untyped_parameter() {
    let e = expect_diag("@sys\nfn f(a) -> u64 {\n    return 1\n}\nfn main() -> u64 {\n    return f(1)\n}\n");
    assert!(e.contains("E0045") && e.contains("types"), "the E0045 of the types contract was expected: {e}");
    assert!(e.contains("`a`") && e.contains("type"), "the message must name the parameter and the `type`: {e}");
    assert!(e.contains("type.erkin:2:6"), "the position must be the parameter: {e}");
}

#[test]
fn literal_does_not_fit_diagnostic() {
    let e = expect_diag("@metal\nfn main() {\n    let x: u8 = 256\n    return x\n}\n");
    assert!(e.contains("256") && e.contains("u8"), "the message must name the literal and the type: {e}");
    assert!(e.contains("type.erkin:3:17"), "the position must be the literal: {e}");
    assert_eq!(run_source("@metal\nfn main() {\n    let y: i8 = -128\n    return y as u8\n}\n"), 128, "i8 -128 must fit");
}

#[test]
fn mixed_project() {
    let o = command("run", &copy_project("mixed"));
    assert!(o.stderr.is_empty(), "there must be no diagnostic: {}", out(&o));
    // The expected value was computed separately with Python: a = 0xfa47197a, (−132 & 255) ^ 0xfa = 134.
    assert_eq!(o.status.code(), Some(134), "the mixed result must be 134: {}", out(&o));
}

#[test]
fn byte_identical_types() {
    let source = "@metal\nstatic counter[8]\nfn mul(a, b) {\n    return a * b + 3\n}\nfn main() {\n    let i = 0\n    let t[16]\n    label top\n    if i < 10 && i != 7 {\n        store64(t, load64(t) + mul(i, 2))\n        i = i + 1\n        goto top\n    }\n    store64(counter, load64(t) >> 1)\n    return load64(counter) - (0 - 1)\n}\n";
    let mut binaries = Vec::new();
    for list in ["[]", "[types]"] {
        let dir = typed_project(source, Some(list));
        let o = command("compile", &dir);
        assert!(o.status.success(), "must compile with `{list}`: {}", out(&o));
        binaries.push(std::fs::read(dir.join("target/type")).unwrap());
    }
    assert_eq!(binaries[0], binaries[1], "an untyped program must give the same binary with types");
}

#[test]
fn typed_static_works_in_m43() {
    // In M4-2 a "comes in M4-3" diagnostic was expected; in M4-3 the typed static works (static_buf + load/store).
    assert_eq!(run_source("@metal\nstatic counter: u64\nfn main() {\n    counter = 3\n    return counter\n}\n"), 3, "a typed static must be writable and readable");
}

#[test]
fn valueless_let_works_in_m43() {
    // In M4-2 a "comes in M4-3" diagnostic was expected; in M4-3 a typed let without a value starts at zero.
    assert_eq!(run_source("@metal\nfn main() {\n    let x: u32\n    x = 7\n    return x\n}\n"), 7, "a typed let without a value must be assignable");
}
