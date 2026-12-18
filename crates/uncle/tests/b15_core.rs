//! Stage 1.5, task 1: the core's writing conveniences end to end
//! (`docs/superpowers/specs/b15-syntax-conveniences.md` §3, §4).
//!
//! - A character constant is an integer literal: `'A'` and `65` produce the same binary.
//! - Multi-line list: the initial values of a `static` are split across lines, a trailing comma is allowed.
//! - `const`: replaced by its value before the hooks; a program written with `const` produces
//!   the **byte-for-byte identical** binary as one written with the literal. Visibility follows the M5 rules.
//! - `break`/`continue` without a contract is E0073.
//!
//! Each test sets up a real project in a temporary directory. The expected values were computed
//! by hand from the source (the ASCII table and the arithmetic in the comments).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Repository root (`crates/uncle` is two levels up).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
        // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b15c-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A project named `p`: config (layer `sys`, the given contracts) and the files under `src/`.
fn project(tag: &str, contracts_list: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    let cfg = format!("layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [{contracts_list}]\n");
    let mut all = vec![("src/config.erkin".to_string(), cfg)];
    all.extend(files.iter().map(|(a, b)| (a.to_string(), b.to_string())));
    for (name, content) in all {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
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

/// Runs on both targets; there must be no diagnostic and both targets must give the same result. Returns the exit code.
fn both_targets(dir: &Path) -> i32 {
    let d = dir.to_str().unwrap();
    let mk = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
        assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&mk), out(&vm));
        assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "both targets must give the same result");
    mk.status.code().unwrap()
}

/// The binary produced by `uncle compile`.
fn binary(dir: &Path) -> Vec<u8> {
    let o = uncle(&["compile", dir.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(0), "the build must pass: {}", out(&o));
        std::fs::read(dir.join("target/p")).expect("the binary must have been written")
}

/// Two projects must produce the same binary.
fn same_binary(a: &Path, b: &Path, reason: &str) {
    let (x, y) = (binary(a), binary(b));
        assert!(x == y, "{reason}: the binaries must be byte-for-byte identical ({} / {} bytes)", x.len(), y.len());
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

/// The `--> <project>/src/<place>` line of the diagnostic.
fn at_position(dir: &Path, err: &str, place: &str) {
    let want = format!("  --> {}/src/{place}\n", dir.display());
        assert!(err.contains(&want), "position `{want}` was expected: {err}");
}

// ───────────────────────── character constant ─────────────────────────

#[test]
fn char_constant_same_as_literal() {
    // 'A' = 65, '\n' = 10: 65 + 10 = 75.
    let a = project("chr-a", "", &[("src/p.erkin", "@metal\nfn main() {\n    return 'A' + '\\n'\n}\n")]);
    let b = project("chr-b", "", &[("src/p.erkin", "@metal\nfn main() {\n    return 65 + 10\n}\n")]);
    assert_eq!(both_targets(&a), 75);
        same_binary(&a, &b, "character constant is the same as the literal");
}

#[test]
fn char_constant_types_literal() {
    // The `types` literal rule: 'a' is a u8 literal (97).
    let a = project("chr-t", "", &[("src/p.erkin", "@metal\nfn main() -> u64 {\n    let c: u8 = 'a'\n    return c as u64\n}\n")]);
    let b = project("chr-t2", "", &[("src/p.erkin", "@metal\nfn main() -> u64 {\n    let c: u8 = 97\n    return c as u64\n}\n")]);
    assert_eq!(both_targets(&a), 97);
        same_binary(&a, &b, "u8 character constant is the same as the literal");
}

#[test]
fn char_constant_error_in_place() {
    let dir = project("chr-h", "", &[("src/p.erkin", "@metal\nfn main() {\n    return 'é'\n}\n")]);
    let err = diagnosed(&dir, "E0071");
    at_position(&dir, &err, "p.erkin:3:12");
}

// ───────────────────────── multi-line list ─────────────────────────

#[test]
fn multiline_static_list() {
    // t = [1, 2, 3, 4]: t[0] + t[3] * 10 = 41; u = "ab": u[1] = 98. Total 139.
    let src = "@metal\nstatic t[4] = [\n    1,\n    2, // second\n    3,\n    4,\n]\nstatic u[2] = [\n    'a', 'b',\n]\n\nfn main() {\n    return load8(t) + load8(t + 3) * 10 + load8(u + 1)\n}\n";
    let a = project("list-a", "", &[("src/p.erkin", src)]);
    let b = project("list-b", "", &[("src/p.erkin", "@metal\nstatic t[4] = [1, 2, 3, 4]\nstatic u[2] = [97, 98]\n\nfn main() {\n    return load8(t) + load8(t + 3) * 10 + load8(u + 1)\n}\n")]);
    assert_eq!(both_targets(&a), 139);
        same_binary(&a, &b, "a multi-line list is the same as a single-line one");
}

// ───────────────────────── const ─────────────────────────

#[test]
fn const_in_expression_same_as_literal() {
    // W = 64, N = -1, C = 'A' = 65: 64 + (-1) + 65 - 64 = 64.
    let a = project("const-a", "", &[("src/p.erkin", "@metal\nconst W = 64\nconst N = -1\npub const C = 'A'\nconst UNUSED = 9\n\nfn main() {\n    return W + N + C - W\n}\n")]);
    let b = project("const-b", "", &[("src/p.erkin", "@metal\nfn main() {\n    return 64 + -1 + 65 - 64\n}\n")]);
    assert_eq!(both_targets(&a), 64);
        same_binary(&a, &b, "const is the same as the literal");
}

#[test]
fn const_size() {
    // N = 16: `static b[N]`, `let t[N]`, `static a: [u8; N]`, `let z: [u8; N]` all 16 bytes.
    // b[15] = 3, a[15] = 4, t[15] = 5, z[15] = 6: 18.
    let a = project("size-a", "", &[("src/p.erkin", "@metal\nconst N = 16\nconst LAST = 15\nstatic b[N]\nstatic a: [u8; N]\n\nfn main() -> u64 {\n    let t[N]\n    let z: [u8; N]\n    store8(b + LAST, 3)\n    a[LAST] = 4\n    store8(t + LAST, 5)\n    z[LAST] = 6\n    return load8(b + LAST) + a[LAST] as u64 + load8(t + LAST) + z[LAST] as u64\n}\n")]);
    let b = project("size-b", "", &[("src/p.erkin", "@metal\nstatic b[16]\nstatic a: [u8; 16]\n\nfn main() -> u64 {\n    let t[16]\n    let z: [u8; 16]\n    store8(b + 15, 3)\n    a[15] = 4\n    store8(t + 15, 5)\n    z[15] = 6\n    return load8(b + 15) + a[15] as u64 + load8(t + 15) + z[15] as u64\n}\n")]);
    assert_eq!(both_targets(&a), 18);
        same_binary(&a, &b, "const sizes are the same as literal sizes");
}

#[test]
fn const_chain_and_cycle() {
    let a = project("chain", "", &[("src/p.erkin", "@metal\nconst B = A\nconst A = 5\n\nfn main() {\n    return B\n}\n")]);
        assert_eq!(both_targets(&a), 5, "a chain is resolved regardless of order");
    let d = project("cycle", "", &[("src/p.erkin", "@metal\nconst A = B\nconst B = A\n\nfn main() {\n    return A\n}\n")]);
    let err = diagnosed(&d, "E0072");
    at_position(&d, &err, "p.erkin:2:7");
    let d = project("self", "", &[("src/p.erkin", "@metal\nconst A = A\n\nfn main() {\n    return A\n}\n")]);
    diagnosed(&d, "E0072");
    let d = project("unknown", "", &[("src/p.erkin", "@metal\nconst A = main\n\nfn main() {\n    return A\n}\n")]);
    let err = diagnosed(&d, "E0072");
    at_position(&d, &err, "p.erkin:2:11");
}

#[test]
fn const_value_rule() {
    let d = project("rule", "", &[("src/p.erkin", "@metal\nconst X = 1 + 2\n\nfn main() {\n    return X\n}\n")]);
    let err = diagnosed(&d, "E0072");
    at_position(&d, &err, "p.erkin:2:7");
    let d = project("inner", "", &[("src/p.erkin", "@metal\nfn main() {\n    const X = 1\n    return X\n}\n")]);
    let err = diagnosed(&d, "E0072");
    at_position(&d, &err, "p.erkin:3:5");
    let d = project("negsize", "", &[("src/p.erkin", "@metal\nconst N = -4\nstatic b[N]\n\nfn main() {\n    return 0\n}\n")]);
    let err = diagnosed(&d, "E0039");
    at_position(&d, &err, "p.erkin:3:10");
    let d = project("namesize", "", &[("src/p.erkin", "@metal\nstatic b[x]\n\nfn main() {\n    return 0\n}\n")]);
    let err = diagnosed(&d, "E0039");
    // With `types` always on the unknown size name is read by the type system first; the static is still named.
    assert!(err.contains("static b"), "the static must be named: {err}");
}

#[test]
fn const_assignment_and_address() {
    let d = project("assign", "", &[("src/p.erkin", "@metal\nconst W = 64\n\nfn main() {\n    W = 3\n    return W\n}\n")]);
    let err = diagnosed(&d, "E0036");
        assert!(err.contains("const") && err.contains("`W`"), "the message must mention const: {err}");
    at_position(&d, &err, "p.erkin:5:5");
    let d = project("address", "", &[("src/p.erkin", "@metal\nconst W = 64\n\nfn main() {\n    return &W\n}\n")]);
    let err = diagnosed(&d, "E0036");
    at_position(&d, &err, "p.erkin:5:12");
    let d = project("shadow", "", &[("src/p.erkin", "@metal\nconst W = 64\n\nfn main() {\n    let W = 1\n    return W\n}\n")]);
    let err = diagnosed(&d, "E0008");
    at_position(&d, &err, "p.erkin:5:5");
    let d = project("clash", "", &[("src/p.erkin", "@metal\nconst main = 1\n\nfn main() {\n    return 0\n}\n")]);
    diagnosed(&d, "E0008");
}

#[test]
fn const_multi_file() {
        // a.erkin: pub K = 7 and private L = 1; entry: private L = 2, `static b[K]`.
        // a_value() = K + L = 8; entry: K + L + a_value() = 7 + 2 + 8 = 17.
    let a = "@metal\npub const K = 7\nconst L = 1\n\npub fn a_value() {\n    return K + L\n}\n";
    let dir = project("multi", "", &[
        ("src/p.erkin", "@metal\nuse a\nconst L = 2\nstatic b[K]\n\nfn main() {\n    store8(b + K - 1, 0)\n    return K + L + a_value()\n}\n"),
        ("src/a.erkin", a),
    ]);
    assert_eq!(both_targets(&dir), 17);
        // A private const from another file: E0059.
    let d = project("private", "", &[
        ("src/p.erkin", "@metal\nuse a\n\nfn main() {\n    return M\n}\n"),
        ("src/a.erkin", "@metal\nconst M = 1\npub const K = 7\n"),
    ]);
    let err = diagnosed(&d, "E0059");
    at_position(&d, &err, "p.erkin:5:12");
        // The pub const of a file that is not `use`d: E0058.
    let d = project("nouse", "", &[
        ("src/p.erkin", "@metal\nfn main() {\n    return K\n}\n"),
        ("src/a.erkin", "@metal\npub const K = 7\n"),
    ]);
    diagnosed(&d, "E0058");
        // The same pub const in two files: E0060.
    let d = project("twopub", "", &[
        ("src/p.erkin", "@metal\nuse a\npub const K = 1\n\nfn main() {\n    return K\n}\n"),
        ("src/a.erkin", "@metal\npub const K = 7\n"),
    ]);
    diagnosed(&d, "E0060");
        // A pub const chains to another file's const.
    let d = project("chain2", "", &[
        ("src/p.erkin", "@metal\nuse a\nconst Y = K\n\nfn main() {\n    return Y\n}\n"),
        ("src/a.erkin", "@metal\npub const K = 7\n"),
    ]);
    assert_eq!(both_targets(&d), 7);
}

// ───────────────────────── break / continue ─────────────────────────

#[test]
fn break_outside_loop_e0073() {
    let d = project("brk", "", &[("src/p.erkin", "@metal\nfn main() {\n    if 1 {\n        break\n    }\n    return 0\n}\n")]);
    let err = diagnosed(&d, "E0073");
        assert!(err.contains("while"), "the hint must mention `while`: {err}");
    at_position(&d, &err, "p.erkin:4:9");
}
