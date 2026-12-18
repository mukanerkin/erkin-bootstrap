//! Stage 1, task 1: directory modules and library lookup ("like in CI4").
//!
//! A `use a/b/c` path is resolved against the project's `src/` root; if it is not in the project,
//! `$ERKIN_HOME/lib` and then `$UNCLE_LIB_DIR` are searched. Each test sets up a real project in a
//! temporary directory and, when needed, temporary `lib` directories; the repository's `lib/` is not touched.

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
    let d = std::env::temp_dir().join(format!("uncle-b1m-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Writes files under `root_dir` (name relative to `root_dir`, content).
fn write_files(root_dir: &Path, files: &[(&str, &str)]) {
    for (name, content) in files {
        let path = root_dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

/// A project named `p`: config (layer `sys`, no contracts) and the files under `src/`.
fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    write_files(&dir, &[("src/config.erkin", "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n")]);
    write_files(&dir, files);
    dir
}

/// Library tiers: `erkin_home` (`ERKIN_HOME`, with `lib/` under it) and `lib_dir` (`UNCLE_LIB_DIR`).
/// Unspecified ones are empty temporary directories, so the machine's real libraries do not interfere.
struct Env {
    erkin_home: PathBuf,
    lib_dir: PathBuf,
}

impl Env {
    fn empty() -> Env {
        Env { erkin_home: temp_dir("home"), lib_dir: temp_dir("lib") }
    }
}

fn uncle(env: &Env, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", &env.erkin_home)
        .env("UNCLE_LIB_DIR", &env.lib_dir)
        .args(args)
        .output()
        .unwrap()
}

/// Runs the project on both targets; there must be no build diagnostic, and the exit code and stdout of
/// both targets must be the same. Returns the exit code and stdout of the machine code.
fn both_targets(env: &Env, dir: &Path) -> (i32, String) {
    let d = dir.to_str().unwrap();
    let mk = uncle(env, &["run", d]);
    let vm = uncle(env, &["run", d, "with", "target:vm"]);
        assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&mk), out(&vm));
        assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "both targets must give the same result");
    (mk.status.code().unwrap(), String::from_utf8_lossy(&mk.stdout).into_owned())
}

/// The build must give a diagnostic: exit 2, empty stdout, no output file written. Returns stderr.
fn diagnosed(env: &Env, dir: &Path, code: &str) -> String {
    let o = uncle(env, &["compile", dir.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
        assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
        assert!(!dir.join("target/p").exists(), "no output may be written on a diagnostic");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(err.starts_with(&format!("error[{code}]")), "{code} was expected: {err}");
    err
}

/// The output of `uncle check` (must succeed).
fn check(env: &Env, dir: &Path) -> String {
    let o = uncle(env, &["check", dir.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(0), "check must pass: {}", out(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

const ENTRY_HELPER: &str = "@metal\nuse helper\n\nfn main() {\n    return helper()\n}\n";

fn helper(n: u64) -> String {
    format!("@metal\npub fn helper() {{\n    return {n}\n}}\n")
}

#[test]
fn subdirectory_project() {
    let dir = project(
        "subdir",
        &[
            ("src/p.erkin", "@metal\nuse third_party/foo/bar, tools\n\nfn main() {\n    return bar_hello() + tool()\n}\n"),
            ("src/third_party/foo/bar.erkin", "@metal\npub fn bar_hello() {\n    syscall(1, 1, \"bar\\n\", 4)\n    return hidden()\n}\n\nfn hidden() {\n    return 40\n}\n"),
                        // The `use` of a file in a subdirectory is also relative to the `src/` root.
            ("src/tools.erkin", "@metal\nuse third_party/foo/baz\n\npub fn tool() {\n    return baz_hello()\n}\n"),
                        ("src/third_party/foo/baz.erkin", "@metal\n// A private function with the same name does not clash in another file.\nfn hidden() {\n    return 2\n}\n\npub fn baz_hello() {\n    return hidden()\n}\n"),
        ],
    );
    assert_eq!(both_targets(&Env::empty(), &dir), (42, "bar\n".to_string()));
}

#[test]
fn subdirectory_file_error_path() {
    let dir = project(
        "suberr",
        &[("src/p.erkin", "@metal\nuse a/b\n\nfn main() {\n    return f()\n}\n"), ("src/a/b.erkin", "@metal\npub fn f() {\n    return (1\n}\n")],
    );
    let err = diagnosed(&Env::empty(), &dir, "E0005");
        assert!(err.contains(&format!("  --> {}/src/a/b.erkin:3:", dir.display())), "the path of the file in the subdirectory was expected: {err}");
}

#[test]
fn subdirectory_private_name_is_hidden() {
        // The name of a subdirectory file that is not `use`d: the diagnostic shows the module path and the user's name.
    let dir = project(
        "subhidden",
        &[("src/p.erkin", "@metal\nfn main() {\n    return f()\n}\n"), ("src/a/b.erkin", "@metal\npub fn f() {\n    return 1\n}\n")],
    );
    let err = diagnosed(&Env::empty(), &dir, "E0058");
        assert!(err.contains("use a/b"), "the hint must show the path: {err}");
        assert!(!err.contains('$'), "the internal prefix must not show: {err}");
}

#[test]
fn lib_tier() {
    let env = Env::empty();
    write_files(&env.lib_dir, &[("helper.erkin", &helper(7))]);
    let dir = project("libtier", &[("src/p.erkin", ENTRY_HELPER)]);
    assert_eq!(both_targets(&env, &dir).0, 7);
    let c = check(&env, &dir);
        assert!(c.contains(&format!("module helper → {}/helper.erkin\n", env.lib_dir.display())), "check must show the external module: {c}");
}

#[test]
fn lib_subdirectory() {
    let env = Env::empty();
    write_files(&env.lib_dir, &[("net/http.erkin", "@metal\npub fn http() {\n    return 9\n}\n")]);
    let dir = project("libsub", &[("src/p.erkin", "@metal\nuse net/http\n\nfn main() {\n    return http()\n}\n")]);
    assert_eq!(both_targets(&env, &dir).0, 9);
}

#[test]
fn project_overrides_lib() {
    let env = Env::empty();
    write_files(&env.lib_dir, &[("helper.erkin", &helper(7))]);
    write_files(&env.erkin_home, &[("lib/helper.erkin", &helper(8))]);
    let dir = project("override", &[("src/p.erkin", ENTRY_HELPER), ("src/helper.erkin", &helper(3))]);
        assert_eq!(both_targets(&env, &dir).0, 3, "the file in the project must win");
    let c = check(&env, &dir);
        assert!(c.contains("module helper → src/helper.erkin\n"), "check must show the chosen project file: {c}");
}

#[test]
fn erkin_home_lib_first() {
    let env = Env::empty();
    write_files(&env.lib_dir, &[("helper.erkin", &helper(7))]);
    write_files(&env.erkin_home, &[("lib/helper.erkin", &helper(8))]);
    let dir = project("home", &[("src/p.erkin", ENTRY_HELPER)]);
        assert_eq!(both_targets(&env, &dir).0, 8, "ERKIN_HOME/lib must come before UNCLE_LIB_DIR");
    let c = check(&env, &dir);
    assert!(c.contains(&format!("module helper → {}/lib/helper.erkin\n", env.erkin_home.display())), "{c}");
}

#[test]
fn user_directory_when_no_home() {
    // `ERKIN_HOME` yoksa `~/.erkin/lib`.
    let home = temp_dir("homedir");
    write_files(&home, &[(".erkin/lib/helper.erkin", &helper(5))]);
    let lib = temp_dir("lib");
    let dir = project("homedir", &[("src/p.erkin", ENTRY_HELPER)]);
    let o = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", std::fs::canonicalize(root().join("contracts")).unwrap())
        .env_remove("ERKIN_HOME")
        .env("HOME", &home)
        .env("UNCLE_LIB_DIR", &lib)
        .args(["run", dir.to_str().unwrap()])
        .output()
        .unwrap();
        assert_eq!(o.status.code(), Some(5), "~/.erkin/lib must be used: {}", out(&o));
}

#[test]
fn missing_module_e0056() {
    let env = Env::empty();
    let dir = project("e56", &[("src/p.erkin", "@metal\nuse missing/here\n\nfn main() {\n    return 0\n}\n")]);
    let err = diagnosed(&env, &dir, "E0056");
        assert!(err.contains(&format!("  --> {}/src/p.erkin:2:5", dir.display())), "the position must be the `use` item: {err}");
    for searched in [
        "src/missing/here.erkin".to_string(),
        format!("{}/lib/missing/here.erkin", env.erkin_home.display()),
        format!("{}/missing/here.erkin", env.lib_dir.display()),
    ] {
                assert!(err.contains(&searched), "the searched path `{searched}` must be in the message: {err}");
    }
}

#[test]
fn unused_lib_is_not_compiled() {
    let env = Env::empty();
    write_files(&env.lib_dir, &[("helper.erkin", &helper(7)), ("broken.erkin", "fn ( {\n"), ("notes.txt", "not\n")]);
    let dir = project("unused", &[("src/p.erkin", ENTRY_HELPER)]);
    assert_eq!(both_targets(&env, &dir).0, 7);
    let c = check(&env, &dir);
        assert!(!c.contains("broken"), "an unused file must not be mentioned: {c}");
}

#[test]
fn lib_file_use() {
    let env = Env::empty();
    write_files(&env.lib_dir, &[("a.erkin", "@metal\nuse b\n\npub fn a() {\n    return b() + 1\n}\n"), ("b.erkin", "@metal\npub fn b() {\n    return 10\n}\n")]);
    let dir = project("libuse", &[("src/p.erkin", "@metal\nuse a\n\nfn main() {\n    return a()\n}\n")]);
    assert_eq!(both_targets(&env, &dir).0, 11);
    let c = check(&env, &dir);
        assert!(c.contains("module a → ") && c.contains("module b → "), "the transitive external module must be shown too: {c}");
}

#[test]
fn lib_file_use_finds_project() {
        // A library file's `use` is resolved in the same order: the project first.
    let env = Env::empty();
    write_files(&env.lib_dir, &[("a.erkin", "@metal\nuse b\n\npub fn a() {\n    return b() + 1\n}\n"), ("b.erkin", "@metal\npub fn b() {\n    return 10\n}\n")]);
    let dir = project(
        "libuseproject",
        &[("src/p.erkin", "@metal\nuse a\n\nfn main() {\n    return a()\n}\n"), ("src/b.erkin", "@metal\npub fn b() {\n    return 20\n}\n")],
    );
    assert_eq!(both_targets(&env, &dir).0, 21);
}

#[test]
fn lib_error_absolute_path() {
    let env = Env::empty();
    write_files(&env.lib_dir, &[("helper.erkin", "@metal\npub fn helper() {\n    return missing\n}\n")]);
    let dir = project("liberror", &[("src/p.erkin", ENTRY_HELPER)]);
    let err = diagnosed(&env, &dir, "E0007");
        assert!(err.contains(&format!("  --> {}/helper.erkin:3:12", env.lib_dir.display())), "the absolute path of the library file was expected: {err}");
}

#[test]
fn lib_main_e0062() {
    let env = Env::empty();
    write_files(&env.lib_dir, &[("helper.erkin", "@metal\npub fn helper() {\n    return 1\n}\n\nfn main() {\n    return 2\n}\n")]);
    let dir = project("libmain", &[("src/p.erkin", ENTRY_HELPER)]);
    let err = diagnosed(&env, &dir, "E0062");
    assert!(err.contains(&format!("{}/helper.erkin:6:1", env.lib_dir.display())), "{err}");
}

#[test]
fn unrecognized_file_is_still_e0063() {
    let entry = ("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n");
    let dir = project("e63t", &[entry, ("src/a/notes.txt", "not\n")]);
    let err = diagnosed(&Env::empty(), &dir, "E0063");
    assert!(err.contains("`src/a/notes.txt`"), "{err}");

    let dir = project("e63d", &[entry, ("src/sub-dir/x.erkin", "\n")]);
    let err = diagnosed(&Env::empty(), &dir, "E0063");
    assert!(err.contains("`src/sub-dir`"), "{err}");

    let dir = project("e63a", &[entry, ("src/a/bad-name.erkin", "\n")]);
    let err = diagnosed(&Env::empty(), &dir, "E0063");
    assert!(err.contains("`src/a/bad-name.erkin`"), "{err}");

        // `contracts/` is reserved only at the `src/` root; a `config.erkin` in a subdirectory is an ordinary module.
    let dir = project("e63ok", &[entry, ("src/a/config.erkin", "@metal\npub fn c() {\n    return 1\n}\n")]);
    assert_eq!(both_targets(&Env::empty(), &dir).0, 0);
}

#[test]
fn subdirectory_files_are_checked() {
        // Every file inside the project is checked even if it is not `use`d, subdirectories included (M5 rule).
    let dir = project("subcheck", &[("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n"), ("src/a/b/c.erkin", "fn ( {\n")]);
    let err = diagnosed(&Env::empty(), &dir, "E0005");
    assert!(err.contains("/src/a/b/c.erkin:1:"), "{err}");
}

#[test]
fn test_file_uses_lib() {
    let env = Env::empty();
    write_files(&env.lib_dir, &[("helper.erkin", &helper(4))]);
    let dir = project(
        "testlib",
        &[
            ("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n"),
            ("tests/t.erkin", "// expected-exit: 4\n@metal\nuse helper\n\nfn main() {\n    return helper()\n}\n"),
        ],
    );
    let o = uncle(&env, &["test", dir.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(0), "uncle test must find the lib: {}", out(&o));
    assert!(out(&o).contains("(x86_64-linux-elf, vm)"), "{}", out(&o));
}
