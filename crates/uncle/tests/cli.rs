//! End-to-end behaviour tests of the uncle binary.

use std::process::Command;

fn uncle(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_uncle")).args(args).output().unwrap()
}

#[test]
fn help_exits_zero_and_lists_commands() {
    let o = uncle(&["help"]);
    assert!(o.status.success(), "help must exit successfully");
    let out = String::from_utf8(o.stdout).unwrap();
    for k in ["new", "compile", "run", "test", "help"] {
        assert!(out.contains(k), "the help text must contain `{k}`");
    }
}

#[test]
fn unknown_command_exits_two() {
    let o = uncle(&["frobnicate"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty(), "stdout must stay empty on error");
    assert!(String::from_utf8(o.stderr).unwrap().contains("frobnicate"));
}

/// Builds a unique temporary directory from the process id and a label.
fn temp_dir(tag: &str) -> std::path::PathBuf {
    // The counter keeps the directories apart even if two tests pick the same label
    // (in parallel tests one used to delete the other's directory:
    // `check_error_has_position` and the `compile` test both used "c-error").
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-test-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn uncle_in(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_uncle")).args(args).current_dir(dir).output().unwrap()
}

#[test]
fn new_creates_project_skeleton() {
    let tmp = temp_dir("new-iskelet");
    let o = uncle_in(&tmp, &["new", "p"]);
    assert!(o.status.success(), "new must exit successfully: {}", String::from_utf8_lossy(&o.stderr));
    for path in ["src/p.erkin", "src/config.erkin", "tests/hello.erkin"] {
        assert!(tmp.join("p").join(path).is_file(), "file `{path}` must be created");
    }
    assert!(tmp.join("p/src/contracts").is_dir(), "the src/contracts/ directory must be created");
    let cfg = std::fs::read_to_string(tmp.join("p/src/config.erkin")).unwrap();
    for row in ["layer = metal", "target = x86_64-linux-elf", "profile = none", "contracts = []"] {
        assert!(cfg.contains(row), "config must contain `{row}`");
    }
    assert!(erkin_core::config::parse_config(&cfg).is_ok(), "the generated config must be valid for parse_config");
    let prog = std::fs::read_to_string(tmp.join("p/src/p.erkin")).unwrap();
    assert!(prog.contains("@metal") && prog.contains("len(\"hello, world\\n\")"), "must be a hello world program");
    let test = std::fs::read_to_string(tmp.join("p/tests/hello.erkin")).unwrap();
    assert!(test.starts_with("// expected-exit: 0\n// expected-stdout: hello, world\\n\n"), "the test headers must be present");
}

#[test]
fn new_does_not_overwrite_existing_dir() {
    let tmp = temp_dir("new-ezmez");
    assert!(uncle_in(&tmp, &["new", "p"]).status.success());
    let path = tmp.join("p/src/p.erkin");
    std::fs::write(&path, "my file").unwrap();
    let o = uncle_in(&tmp, &["new", "p"]);
    assert_eq!(o.status.code(), Some(2), "exit must be 2 on an existing directory");
    assert!(o.stdout.is_empty(), "stdout must stay empty on error");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "my file", "the existing file must not be overwritten");
}

#[test]
fn new_rejects_invalid_name() {
    let tmp = temp_dir("new-invalid");
    for name in ["Hello World", "", "a/b", "A"] {
        let o = uncle_in(&tmp, &["new", name]);
        assert_eq!(o.status.code(), Some(2), "the name `{name}` must be rejected");
    }
    assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0, "nothing must be created with a rejected name");
}

#[test]
fn new_rejects_non_identifier_name() {
    // B1: the project name is the module name of the entry file; `uncle new` does not create
    // a project that would not pass its own `check` (an inconsistency left from M5).
    let tmp = temp_dir("new-tanimlayici");
    for (name, suggestion) in [("example-hello", Some("example_hello")), ("1abc", None), ("a-", Some("a_"))] {
        let o = uncle_in(&tmp, &["new", name]);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "`{name}` must be rejected: {err}");
        assert!(o.stdout.is_empty(), "`{name}`: stdout must be empty");
        assert!(err.starts_with("error[E0032]"), "`{name}`: E0032 was expected: {err}");
        match suggestion {
            Some(o) => assert!(err.contains(&format!("`{o}`")), "`{name}`: suggestion `{o}` was expected: {err}"),
            None => assert!(!err.contains("suggestion"), "`{name}`: no suggestion was expected: {err}"),
        }
    }
    assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0, "nothing must be created with a rejected name");
    assert!(uncle_in(&tmp, &["new", "example_hello"]).status.success(), "a name with an underscore must be accepted");
}

// ---- Task 10: uncle compile ----

/// Creates project `p` in a temporary directory and returns (tmp, project path).
fn new_project(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let tmp = temp_dir(tag);
    let o = uncle_in(&tmp, &["new", "p"]);
    assert!(o.status.success(), "new failed: {}", String::from_utf8_lossy(&o.stderr));
    let p = tmp.join("p");
    (tmp, p)
}

#[test]
fn new_then_compile_then_run() {
    let (tmp, p) = new_project("c-run");
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert!(o.status.success(), "compile failed: {}", String::from_utf8_lossy(&o.stderr));
    let o = Command::new(p.join("target/p")).output().unwrap();
    assert_eq!(o.stdout, "hello, world\n".as_bytes(), "the binary must print the expected text");
    assert_eq!(o.status.code(), Some(0));
}

#[test]
fn compile_with_dot() {
    let (_tmp, p) = new_project("c-nokta");
    let o = uncle_in(&p, &["compile", "."]);
    assert!(o.status.success(), "compile . failed: {}", String::from_utf8_lossy(&o.stderr));
    assert!(p.join("target/p").is_file(), "target/p must be created");
}

#[test]
fn trailing_slash() {
    let (tmp, p) = new_project("c-egik");
    let o = uncle_in(&tmp, &["compile", "p/"]);
    assert!(o.status.success(), "compile p/ failed: {}", String::from_utf8_lossy(&o.stderr));
    assert!(p.join("target/p").is_file(), "the name must be `p`");
}

#[test]
fn to_and_as() {
    let (tmp, _p) = new_project("c-toas");
    let out = tmp.join("out");
    let o = uncle_in(&tmp, &["compile", "p", &format!("to:{}", out.to_str().unwrap()), "as:z"]);
    assert!(o.status.success(), "failed: {}", String::from_utf8_lossy(&o.stderr));
    assert!(out.join("z").is_file(), "<out>/z must be created");
}

#[test]
fn no_output_on_faulty_source() {
    let (tmp, p) = new_project("c-error");
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n    let m = \"acik\n    return 0\n}\n").unwrap();
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert_eq!(o.status.code(), Some(2), "exit code must be 2");
    assert!(o.stdout.is_empty(), "stdout must be empty");
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(err.contains("E0002"), "E0002 was expected: {err}");
    assert!(err.contains("p/src/p.erkin:3:"), "line:column was expected: {err}");
    assert!(!p.join("target/p").exists(), "no output file must be created on error");
    assert!(!p.join("target/.p.tmp").exists(), "no temporary file must remain");
}

#[test]
fn faulty_source_keeps_old_output() {
    let (tmp, p) = new_project("c-old");
    assert!(uncle_in(&tmp, &["compile", "p"]).status.success());
    let old = std::fs::read(p.join("target/p")).unwrap();
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n").unwrap();
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert_eq!(o.status.code(), Some(2), "exit code must be 2");
    assert_eq!(std::fs::read(p.join("target/p")).unwrap(), old, "the old output must stay the same");
}

#[test]
fn with_layer_overrides() {
    let (tmp, p) = new_project("c-layer");
    std::fs::write(p.join("src/p.erkin"), "@sys\nfn main() -> u64 {\n    return 0\n}\n").unwrap();
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert_eq!(o.status.code(), Some(2), "a @sys file under a metal config must be rejected");
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0011"));
    let o = uncle_in(&tmp, &["compile", "p", "with", "layer:sys"]);
    assert!(o.status.success(), "must succeed with layer:sys: {}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn with_unknown_key_and_invalid_value_are_rejected() {
    let (tmp, p) = new_project("c-withbilinmez");
    let o = uncle_in(&tmp, &["compile", "p", "with", "os:linux"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty(), "stdout must stay empty on error");
    assert!(String::from_utf8_lossy(&o.stderr).contains("`os`"), "the unknown key must be named");
    let o = uncle_in(&tmp, &["compile", "p", "with", "layer:os"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0021"), "E0021 was expected");
    assert!(!p.join("target/p").exists(), "no output must be written");
}

#[test]
fn missing_entry_file_e0031() {
    let (tmp, p) = new_project("c-entry");
    std::fs::remove_file(p.join("src/p.erkin")).unwrap();
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0031"));
}

// ---- Task 11: uncle run ----

#[test]
fn run_stdout_and_exit() {
    let (tmp, p) = new_project("r-stdout");
    let o = uncle_in(&tmp, &["run", "p"]);
    assert_eq!(o.stdout, "hello, world\n".as_bytes(), "the program output must be passed through");
    assert_eq!(o.status.code(), Some(0));
    assert!(p.join("cache/p").is_file(), "cache/p must be created");
    assert!(!p.join("target").exists(), "run must not create target/");
}

#[test]
fn run_carries_exit_code() {
    let (tmp, p) = new_project("r-code");
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n    return 7\n}\n").unwrap();
    assert_eq!(uncle_in(&tmp, &["run", "p"]).status.code(), Some(7), "uncle's exit must be the program's");
}

#[test]
fn run_does_not_execute_on_error() {
    let (tmp, p) = new_project("r-error");
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n").unwrap();
    let o = uncle_in(&tmp, &["run", "p"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty(), "stdout must be empty");
    assert!(!p.join("cache/p").exists(), "no output must be written");
}

#[test]
fn run_takes_no_to() {
    let (tmp, _p) = new_project("r-to");
    let o = uncle_in(&tmp, &["run", "p", "to:x"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0021"));
}

#[test]
fn check_clean_project() {
    let (tmp, p) = new_project("c-temiz");
    let o = uncle_in(&tmp, &["check", "p"]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "ok: p");
    assert!(!p.join("target").exists(), "target must not be written");
    assert!(!p.join("cache").exists(), "cache must not be written");
}

#[test]
fn check_error_has_position() {
    let (tmp, p) = new_project("chk-error");
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n    goto missing\n}\n").unwrap();
    let o = uncle_in(&tmp, &["check", "p"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty(), "stdout must be empty");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("E0035"), "E0035 was expected: {err}");
    assert!(err.contains(":3:"), "line:column was expected: {err}");
    assert!(!p.join("target").exists() && !p.join("cache").exists());
}

#[test]
fn check_rejects_to() {
    let (tmp, p) = new_project("c-to");
    for extra in ["to:x", "as:x"] {
        let o = uncle_in(&tmp, &["check", "p", extra]);
        assert_eq!(o.status.code(), Some(2));
        assert!(o.stdout.is_empty());
        assert!(String::from_utf8_lossy(&o.stderr).contains("produces no output"));
    }
    assert!(!p.join("target").exists() && !tmp.join("x").exists());
}

#[test]
fn check_with_layer_works() {
    let (tmp, p) = new_project("c-with");
    std::fs::write(p.join("src/p.erkin"), "@sys\nfn main() -> u64 {\n    return 0\n}\n").unwrap();
    assert_eq!(uncle_in(&tmp, &["check", "p"]).status.code(), Some(2));
    assert_eq!(uncle_in(&tmp, &["check", "p", "with", "layer:sys"]).status.code(), Some(0));
}

#[test]
fn help_mentions_check() {
    let o = uncle(&["help"]);
    assert!(String::from_utf8_lossy(&o.stdout).contains("uncle check"));
}
