//! Stage 3, task 2: function types in the `types` contract (`docs/superpowers/specs/b3-identity.md` §2.2).
//!
//! - `fn(T1, ..) -> R` is a type; `&f` has f's signature type; `call(p, ..)` is checked like a direct call;
//!   `p(x)` is rewritten to `call(p, x)` when `p` is a local, parameter, field or element of function type.
//! - Every program runs on both targets with the same result. Expected values are worked out by hand.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b3fn-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A project named `p` (layer `sys`, no contracts) with the given files under `src/`.
fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types]\n".to_string();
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

/// Runs on both targets: no diagnostic, same exit code and stdout. Returns the exit code.
fn both_targets(dir: &Path) -> i32 {
    let d = dir.to_str().unwrap();
    let mk = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
    assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&mk), out(&vm));
    assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "both targets must give the same result");
    mk.status.code().unwrap()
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


const ADD: &str = "fn add(a: u64, b: u64) -> u64 {\n    return a + b\n}\n\n";

#[test]
fn fn_type_local_and_sugar() {
    // add(2, 3) = 5, through a local of type fn(u64, u64) -> u64.
    let src = format!("@sys\n{ADD}fn main() -> u64 {{\n    let p: fn(u64, u64) -> u64 = &add\n    return p(2, 3)\n}}\n");
    assert_eq!(both_targets(&project("local", &[("src/p.erkin", &src)])), 5);
}

#[test]
fn fn_type_param_and_untyped_let_and_no_result() {
    // apply(f, x) = f(x); inc(41) = 42; an untyped let takes &inc's type; `fn(u64)` has no written result.
    let src = "@metal\nfn inc(x: u64) -> u64 {\n    return x + 1\n}\n\nfn apply(f: fn(u64) -> u64, x: u64) -> u64 {\n    return f(x)\n}\n\nfn nop(x: u64) {\n    return 0\n}\n\nfn main() -> u64 {\n    let q = &inc\n    let n: fn(u64) = &nop\n    n(1)\n    return apply(q, 41)\n}\n";
    assert_eq!(both_targets(&project("param", &[("src/p.erkin", src)])), 42);
}

#[test]
fn fn_type_in_struct_field() {
    // s.f holds &dbl; call(s.f, 21) = 42. A field is called with `call`, never as a method.
    let src = "@sys\nstruct S {\n    f: fn(u64) -> u64,\n    k: u64\n}\n\nfn dbl(x: u64) -> u64 {\n    return x * 2\n}\n\nfn main() -> u64 {\n    let s: S\n    s.f = &dbl\n    s.k = 0\n    return call(s.f, 21) + s.k\n}\n";
    assert_eq!(both_targets(&project("field", &[("src/p.erkin", src)])), 42);
}

#[test]
fn fn_type_in_array_element() {
    // table[1] holds &dbl: call(table[1], 10) = 20 (an element is called with `call`, as a field).
    let src = "@sys\nfn inc(x: u64) -> u64 {\n    return x + 1\n}\n\nfn dbl(x: u64) -> u64 {\n    return x * 2\n}\n\nfn main() -> u64 {\n    let t: [fn(u64) -> u64; 2]\n    t[0] = &inc\n    t[1] = &dbl\n    return call(t[1], 10) + call(t[0], 0) - 1\n}\n";
    assert_eq!(both_targets(&project("elem", &[("src/p.erkin", src)])), 20);
}

#[test]
fn fn_type_wrong_arg_count() {
    let src = format!("@sys\n{ADD}fn main() -> u64 {{\n    let p: fn(u64, u64) -> u64 = &add\n    return p(1)\n}}\n");
    let err = diagnosed(&project("count", &[("src/p.erkin", &src)]), "E0045");
    assert!(err.contains("2") && err.contains("1"), "the message must give both counts: {err}");
}

#[test]
fn fn_type_wrong_arg_type() {
    // *u8 where u64 is expected.
    let src = format!("@sys\n{ADD}fn main() -> u64 {{\n    let p: fn(u64, u64) -> u64 = &add\n    return call(p, \"x\", 1)\n}}\n");
    let err = diagnosed(&project("argtype", &[("src/p.erkin", &src)]), "E0045");
    assert!(err.contains("*u8") && err.contains("u64"), "the message must name both types: {err}");
}

#[test]
fn fn_type_signature_mismatch() {
    // add takes two parameters; fn(u64) -> u64 does not match.
    let src = format!("@sys\n{ADD}fn main() -> u64 {{\n    let p: fn(u64) -> u64 = &add\n    return 0\n}}\n");
    let err = diagnosed(&project("sig", &[("src/p.erkin", &src)]), "E0045");
    assert!(err.contains("fn(u64, u64) -> u64") && err.contains("fn(u64) -> u64"), "the message must show both types: {err}");
}

#[test]
fn fn_type_without_types_e0052() {
    let src = "@sys\nfn main() {\n    let p: fn(u64)\n    return 0\n}\n";
    let dir = project("notypes", &[("src/p.erkin", src)]);
    std::fs::write(dir.join("src/config.erkin"), "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n").unwrap();
    let err = diagnosed(&dir, "E0052");
    assert!(err.contains("types"), "the types hint: {err}");
}
