//! Behaviour tests of `uncle test` and of the end-to-end test project.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn uncle(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uncle")).args(args).output().unwrap()
}

fn temp_project(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("uncle-e2e-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_uncle")).args(["new", "p"]).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "new failed");
    d.join("p")
}

fn run_tests(p: &Path) -> Output {
    uncle(&["test", p.to_str().unwrap()])
}

#[test]
fn e2e_project_passes() {
    let root_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e");
    let o = run_tests(&root_dir);
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "the e2e project must pass: {out}{}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains("12/12 passed"), "the summary must be `12/12 passed`: {out}");
    // cache/ must not enter git; clean up the generated files.
    let _ = std::fs::remove_dir_all(root_dir.join("cache"));
}

#[test]
fn new_project_test_passes() {
    let p = temp_project("yeni");
    let o = run_tests(&p);
    assert_eq!(o.status.code(), Some(0), "the skeleton test must pass: {}", String::from_utf8_lossy(&o.stdout));
    assert!(String::from_utf8_lossy(&o.stdout).contains("ok   hello"));
}

#[test]
fn wrong_expectation_fails() {
    let p = temp_project("yanlis");
    std::fs::write(p.join("tests/hello.erkin"), "// expected-exit: 1\n\n@metal\nfn main() {\n    return 0\n}\n").unwrap();
    let o = run_tests(&p);
    assert_eq!(o.status.code(), Some(1), "the exit code must be 1");
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("FAIL hello"), "a FAIL line was expected: {out}");
    assert!(out.contains("0/1 passed"), "a summary was expected: {out}");
}

#[test]
fn wrong_stdout_fails() {
    let p = temp_project("stdout");
    std::fs::write(
        p.join("tests/hello.erkin"),
        "// expected-exit: 0\n// expected-stdout: baska\\n\n\n@metal\nfn main() {\n    return 0\n}\n",
    )
    .unwrap();
    let o = run_tests(&p);
    assert_eq!(o.status.code(), Some(1), "a stdout mismatch must count as a failure");
}

#[test]
fn expectation_header_required() {
    let p = temp_project("header");
    std::fs::write(p.join("tests/hello.erkin"), "@metal\nfn main() {\n    return 0\n}\n").unwrap();
    let o = run_tests(&p);
    assert_eq!(o.status.code(), Some(1), "a file without a header must count as a failure");
    assert!(String::from_utf8_lossy(&o.stdout).contains("expected-exit"), "neden belirtilmeli");
}

#[test]
fn compile_diagnostic_exits_two() {
    let p = temp_project("diagnostic");
    std::fs::write(p.join("tests/hello.erkin"), "// expected-exit: 0\n@metal\nfn main() {\n").unwrap();
    let o = run_tests(&p);
    assert_eq!(o.status.code(), Some(2), "exit must be 2 on a compile diagnostic");
    assert!(String::from_utf8_lossy(&o.stderr).contains("tests/hello.erkin:"), "the diagnostic must contain the file path");
}
