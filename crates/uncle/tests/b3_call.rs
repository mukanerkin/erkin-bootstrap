//! Stage 3, task 1: the core's indirect call (`docs/superpowers/specs/b3-identity.md` §2.1).
//!
//! - `&f` on a function name is the function's address; `call(p, a0..an)` calls through an address.
//! - Every program runs on both targets with the same result; the VM alone diagnoses a call to a
//!   non-function address (E0076) and a wrong argument count (E0077).
//! - `call` is a reserved built-in name (E0008); a function name cannot be assigned (E0036).
//! Expected values are worked out by hand next to each test.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b3call-{}-{}-{}", std::process::id(), n, tag));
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
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n".to_string();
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

/// `uncle run` on the vm must give a diagnostic: exit 2, empty stdout. Returns stderr.
fn vm_diagnosed(dir: &Path, code: &str) -> String {
    let o = uncle(&["run", dir.to_str().unwrap(), "with", "target:vm"]);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(err.starts_with(&format!("error[{code}]")), "{code} was expected: {err}");
    err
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

#[test]
fn addr_of_function_and_call() {
    // add(2, 3) = 5.
    let d = project("add", &[("src/p.erkin", "@metal\nfn add(a, b) {\n    return a + b\n}\n\nfn main() {\n    let p = &add\n    return call(p, 2, 3)\n}\n")]);
    assert_eq!(both_targets(&d), 5);
}

#[test]
fn call_with_no_arguments_and_nested_in_expression() {
    // seven() = 7; 1 + call(&seven) * 2 = 15; the arguments of an outer call survive an inner indirect call.
    let src = "@metal\nfn seven() {\n    return 7\n}\n\nfn sub(a, b) {\n    return a - b\n}\n\nfn main() {\n    let r = sub(20, call(&seven))\n    return r + 1 + call(&seven) * 2 - 13 + 0 * call(&sub, 1, 1)\n}\n";
    // sub(20, 7) = 13; 13 + 1 + 14 - 13 + 0 = 15.
    let d = project("nested", &[("src/p.erkin", src)]);
    assert_eq!(both_targets(&d), 15);
}

#[test]
fn call_through_static_table() {
    // table[i] holds &f_i; dispatch by index: inc(10) = 11, dbl(10) = 20, 11 + 20 = 31.
    let src = "@metal\nstatic table[16]\n\nfn inc(x) {\n    return x + 1\n}\n\nfn dbl(x) {\n    return x * 2\n}\n\nfn dispatch(i, x) {\n    return call(load64(table + i * 8), x)\n}\n\nfn main() {\n    store64(table, &inc)\n    store64(table + 8, &dbl)\n    return dispatch(0, 10) + dispatch(1, 10)\n}\n";
    let d = project("table", &[("src/p.erkin", src)]);
    assert_eq!(both_targets(&d), 31);
}

#[test]
fn addr_of_pub_fn_other_file() {
    // a.erkin: pub fn twice(x) = x * 2; twice(21) = 42 through its address.
    let d = project("other", &[
        ("src/p.erkin", "@metal\nuse a\n\nfn main() {\n    return call(&twice, 21)\n}\n"),
        ("src/a.erkin", "@metal\npub fn twice(x) {\n    return x * 2\n}\n"),
    ]);
    assert_eq!(both_targets(&d), 42);
}

#[test]
fn call_is_reserved_e0008() {
    let d = project("reserved", &[("src/p.erkin", "@metal\nfn call() {\n    return 0\n}\n\nfn main() {\n    return 0\n}\n")]);
    diagnosed(&d, "E0008");
}

#[test]
fn assign_to_fn_addr_e0036() {
    let d = project("assign", &[("src/p.erkin", "@metal\nfn f() {\n    return 0\n}\n\nfn main() {\n    f = 1\n    return 0\n}\n")]);
    let err = diagnosed(&d, "E0036");
    assert!(err.contains("`f`") && err.contains("function"), "the message must name the function: {err}");
}

#[test]
fn call_without_target_is_arity_error() {
    let d = project("noargs", &[("src/p.erkin", "@metal\nfn main() {\n    return call()\n}\n")]);
    diagnosed(&d, "E0009");
}

#[test]
fn vm_call_bad_address_e0076() {
    let d = project("bad", &[("src/p.erkin", "@metal\nfn main() {\n    return call(12345)\n}\n")]);
    let err = vm_diagnosed(&d, "E0076");
    assert!(err.contains("12345") || err.contains("0x3039"), "the message must show the address: {err}");
}

#[test]
fn vm_call_wrong_arity_e0077() {
    let d = project("arity", &[("src/p.erkin", "@metal\nstatic t[8]\n\nfn add(a, b) {\n    return a + b\n}\n\nfn main() {\n    // The address goes through memory, so the type system cannot see the arity: only the vm can.\n    store64(t, &add)\n    return call(load64(t), 1)\n}\n")]);
    let err = vm_diagnosed(&d, "E0077");
    assert!(err.contains("add") && err.contains('1') && err.contains('2'), "the message must name the function and both counts: {err}");
}
