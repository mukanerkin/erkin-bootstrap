//! Step 4.5, task 5: qualified names `math.sqrt(x)` (design `b45-core-consolidation.md` §1.6).
//!
//! `lib.name` works for every exported function, constant, static and type of a used library; a program written
//! with qualified names compiles to the very same bytes as the bare-name form. Programs that run do so on both
//! targets, which must agree.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b45qual-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A project named `p` (`src/p.erkin` is `main`) with the other `files`; layer `sys`, no contracts.
fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    let mut all = vec![("src/config.erkin", "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n")];
    all.extend_from_slice(files);
    for (name, content) in all {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

fn uncle(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", temp_dir("empty-contracts"))
        .env("UNCLE_PROFILES_DIR", temp_dir("empty-profiles"))
        .env("ERKIN_HOME", common::packages())
        .env_remove("UNCLE_LIB_DIR")
        .args(args)
        .output()
        .unwrap()
}

/// Both targets: same exit code and stdout, no diagnostic. Returns the native run.
fn both(dir: &Path) -> Output {
    let d = dir.to_str().unwrap();
    let native = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
    assert!(native.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&native), out(&vm));
    assert_eq!((native.status.code(), &native.stdout), (vm.status.code(), &vm.stdout), "both targets must agree");
    native
}

/// The build must fail: exit 2, empty stdout, no output file, stderr starts with `code`. Returns stderr.
fn diagnosed(dir: &Path, code: &str) -> String {
    let o = uncle(&["compile", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
    assert!(!dir.join("target/p").exists(), "no output may be written on a diagnostic");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(err.starts_with(&format!("error[{code}]")), "{code} was expected: {err}");
    err
}

fn words(o: &Output) -> Vec<u64> {
    assert_eq!(o.stdout.len() % 8, 0, "stdout must be whole words");
    o.stdout.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect()
}

/// `p.erkin`: `use_line`, `emit`, `extra` top-level code, and `main` with `body`.
fn prog(use_line: &str, extra: &str, body: &str) -> String {
    format!(
        "@sys\n{use_line}\nstatic buf[8]\n\nfn emit(v: word) -> u64 {{\n    store64(buf, v)\n    syscall(1, 1, buf, 8)\n    return 0\n}}\n\n{extra}\nfn main() -> u64 {{\n{body}\n    return 0\n}}\n"
    )
}

fn built(dir: &Path) -> Vec<u8> {
    let to = dir.join("out");
    let o = uncle(&["compile", dir.to_str().unwrap(), &format!("to:{}", to.display()), "as:prog"]);
    assert!(o.status.success() && o.stderr.is_empty(), "compile failed:\n{}", out(&o));
    std::fs::read(to.join("prog")).unwrap()
}

#[test]
fn qualified_call_works() {
    let d = project("call", &[("src/p.erkin", &prog("use math", "", "    let x: f64 = 16.0\n    emit(math.sqrt(x))\n    emit(sqrt(x))"))]);
    assert_eq!(words(&both(&d)), vec![0x4010_0000_0000_0000, 0x4010_0000_0000_0000], "both forms are valid under `use math`");
}

#[test]
fn bare_and_qualified_same_bytes() {
    let bare = prog("use math", "", "    let x: f64 = 16.0\n    emit(sqrt(x))\n    emit(sin(0.0))");
    let qual = prog("use math", "", "    let x: f64 = 16.0\n    emit(math.sqrt(x))\n    emit(math.sin(0.0))");
    let a = project("same_bare", &[("src/p.erkin", &bare)]);
    let b = project("same_qual", &[("src/p.erkin", &qual)]);
    assert_eq!(built(&a), built(&b), "the qualified form must compile to the same bytes");
    // The vm target cannot `compile`; both forms must at least run alike there.
    assert_eq!(both(&a).stdout, both(&b).stdout);
}

#[test]
fn selective_use_allows_listed_qualified() {
    let d = project("sel_ok", &[("src/p.erkin", &prog("use math { sqrt }", "", "    emit(math.sqrt(16.0))\n    emit(sqrt(16.0))"))]);
    assert_eq!(words(&both(&d)), vec![0x4010_0000_0000_0000, 0x4010_0000_0000_0000]);
    // `sin` is not listed: the unknown-name diagnostic, naming the library, also in the qualified form.
    let d = project("sel_bad", &[("src/p.erkin", &prog("use math { sqrt }", "", "    emit(math.sin(0.0))"))]);
    let err = diagnosed(&d, "E0058");
    assert!(err.contains("`sin`") && err.contains("`math`") && err.contains("hint"), "{err}");
    assert!(err.contains("p.erkin:"), "the position must be in the user's file: {err}");
}

#[test]
fn unknown_and_private_qualified_names() {
    let d = project("unknown", &[("src/p.erkin", &prog("use math", "", "    emit(math.no_such_fn(1))"))]);
    let err = diagnosed(&d, "E0085");
    assert!(err.contains("`no_such_fn`") && err.contains("`math`"), "{err}");
    let lib = "@sys\n\nfn helper() -> u64 {\n    return 1\n}\n\npub fn api() -> u64 {\n    return helper()\n}\n";
    let d = project("private", &[("src/p.erkin", &prog("use tiny", "", "    emit(tiny.helper())")), ("src/tiny.erkin", lib)]);
    let err = diagnosed(&d, "E0059");
    assert!(err.contains("`helper`") && err.contains("`tiny`"), "{err}");
}

#[test]
fn qualified_const_and_type() {
    let lib = "@sys\n\npub const LIMIT = 41\n\npub static counter: u64 = 7\n\npub struct Point {\n    x: u64,\n    y: u64,\n}\n\npub fn sum(p: *Point) -> u64 {\n    return p.x + p.y\n}\n";
    let body = "    let p: geom.Point\n    p.x = 3\n    p.y = 4\n    emit(geom.sum(&p))\n    emit(geom.LIMIT + 1)\n    emit(geom.counter)\n    let q: *geom.Point = &p\n    emit(q.y)";
    let d = project("const_type", &[("src/p.erkin", &prog("use geom", "", body)), ("src/geom.erkin", lib)]);
    assert_eq!(words(&both(&d)), vec![7, 42, 7, 4]);
    // The same program with bare names has the same bytes.
    let bare = "    let p: Point\n    p.x = 3\n    p.y = 4\n    emit(sum(&p))\n    emit(LIMIT + 1)\n    emit(counter)\n    let q: *Point = &p\n    emit(q.y)";
    let b = project("const_type_bare", &[("src/p.erkin", &prog("use geom", "", bare)), ("src/geom.erkin", lib)]);
    assert_eq!(built(&d), built(&b));
    // A type the library does not export.
    let d = project("type_unknown", &[("src/p.erkin", &prog("use geom", "", "    let p: geom.Nope")), ("src/geom.erkin", lib)]);
    let err = diagnosed(&d, "E0085");
    assert!(err.contains("`Nope`") && err.contains("`geom`"), "{err}");
}

#[test]
fn qualified_assignment_and_address() {
    let lib = "@sys\n\npub static total: u64 = 0\n\npub fn one() -> u64 {\n    return 1\n}\n";
    let body = "    lib.total = 5\n    lib.total = lib.total + 2\n    emit(lib.total)\n    let f: fn() -> u64 = &lib.one\n    emit(f())";
    let d = project("assign", &[("src/p.erkin", &prog("use lib", "", body)), ("src/lib.erkin", lib)]);
    assert_eq!(words(&both(&d)), vec![7, 1]);
}

fn two_libs() -> Vec<(&'static str, &'static str)> {
    vec![
        ("src/a.erkin", "@sys\n\npub fn f() -> u64 {\n    return 10\n}\n"),
        ("src/b.erkin", "@sys\n\npub fn f() -> u64 {\n    return 20\n}\n"),
    ]
}

#[test]
fn ambiguous_bare_name_is_diagnostic() {
    let mut files = two_libs();
    let qualified = prog("use a, b", "", "    emit(a.f())\n    emit(b.f())");
    files.push(("src/p.erkin", &qualified));
    assert_eq!(words(&both(&project("amb_ok", &files))), vec![10, 20], "the qualified forms work");
    let mut files = two_libs();
    let bare = prog("use a, b", "", "    emit(f())");
    files.push(("src/p.erkin", &bare));
    let err = diagnosed(&project("amb_bare", &files), "E0086");
    assert!(err.contains("`f`") && err.contains("`a`") && err.contains("`b`"), "both libraries must be named: {err}");
    assert!(err.contains("a.f") && err.contains("b.f"), "the qualified forms must be suggested: {err}");
    // Using only one of them leaves the bare name unambiguous (the other file is in the project but not `use`d).
    let mut files = two_libs();
    let one = prog("use a { f }", "", "    emit(f())\n    emit(a.f())");
    files.push(("src/p.erkin", &one));
    assert_eq!(words(&both(&project("amb_one", &files))), vec![10, 10]);
    // `use a { f }, b` lists `f` for `a` only, but `b` is used whole, so `b.f` is also visible bare: still ambiguous.
    let mut files = two_libs();
    let sel = prog("use a { f }, b", "", "    emit(f())");
    files.push(("src/p.erkin", &sel));
    diagnosed(&project("amb_sel", &files), "E0086");
    // A library that `use`s the other and defines the same `pub` name is still E0060.
    let d = project("amb_use", &[("src/a.erkin", "@sys\nuse b\n\npub fn f() -> u64 {\n    return 1\n}\n"), ("src/b.erkin", "@sys\n\npub fn f() -> u64 {\n    return 2\n}\n"), ("src/p.erkin", &prog("", "", ""))]);
    diagnosed(&d, "E0060");
}

#[test]
fn local_named_like_library_is_diagnostic() {
    let cases = [
        ("local", "    let math: u64 = 1\n    emit(math)", ""),
        ("param", "    emit(g(1))", "fn g(math: u64) -> u64 {\n    return math\n}\n"),
        ("func", "    emit(math())", "fn math() -> u64 {\n    return 1\n}\n"),
        ("stat", "    emit(1)", "static math: u64 = 1\n"),
    ];
    for (tag, body, extra) in cases {
        let d = project(&format!("coll_{tag}"), &[("src/p.erkin", &prog("use math", extra, body))]);
        let err = diagnosed(&d, "E0087");
        assert!(err.contains("`math`") && err.contains("p.erkin:"), "{tag}: {err}");
    }
    // Without `use math` the name is free.
    let d = project("coll_free", &[("src/p.erkin", &prog("", "", "    let math: u64 = 1\n    emit(math)"))]);
    assert_eq!(words(&both(&d)), vec![1]);
}

#[test]
fn field_access_unchanged() {
    let extra = "struct P {\n    x: u64,\n    y: u64,\n}\n\n";
    let body = "    let p: P\n    p.x = 5\n    p.y = 6\n    emit(p.x + p.y)\n    emit(math.sqrt(4.0))";
    let d = project("field", &[("src/p.erkin", &prog("use math", extra, body))]);
    assert_eq!(words(&both(&d)), vec![11, 0x4000_0000_0000_0000]);
}

#[test]
fn dot_call_on_a_non_library_is_still_not_in_the_core() {
    let d = project("method", &[("src/p.erkin", &prog("", "", "    let q: u64 = 1\n    emit(q.f(1))"))]);
    diagnosed(&d, "E0006");
    // `math.f(..)` without `use math` is the same diagnostic.
    let d = project("method_nouse", &[("src/p.erkin", &prog("", "", "    emit(math.sqrt(1.0))"))]);
    diagnosed(&d, "E0006");
}
