//! M4-1 end-to-end tests: the `program` hook is wired to uncle, the `let name[N]` buffer,
//! diagnostics for type annotations without a contract, bad program hooks and byte identity.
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
    let d = std::env::temp_dir().join(format!("uncle-m4-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("contracts/ must exist at the repo root")
}

/// The install directory is the repo's `contracts/`; the user directory is an empty temporary directory.
fn uncle(home: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"));
    c.env("UNCLE_CONTRACTS_DIR", contracts_dir()).env("ERKIN_HOME", home);
    c
}

fn project_dir(name: &str) -> PathBuf {
    root().join("tests/m4").join(name)
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Copies the project directory (except cache/target) to a temporary directory.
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
    rec(&project_dir(name), &to);
    to
}

fn command(sub: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    uncle(&home).arg(sub).arg(dir).output().unwrap()
}

fn run(name: &str) -> Output {
    // Runs on a copy: `cache/` is not shared between parallel tests.
    command("run", &copy_project(name))
}

/// Copies project `name`; `list` replaces `contracts = []` in config and the entry becomes `source`.
fn modify(name: &str, list: &str, source: &str) -> PathBuf {
    let dir = copy_project(name);
    let cfg_path = dir.join("src/config.erkin");
    let cfg = std::fs::read_to_string(&cfg_path).unwrap();
    std::fs::write(&cfg_path, cfg.replace("contracts = []", &format!("contracts = {list}"))).unwrap();
    std::fs::write(dir.join(format!("src/{name}.erkin")), source).unwrap();
    dir
}

/// A diagnostic is expected: exit 2, empty stdout, no output file written; returns stderr.
fn expect_diag(o: &Output, dir: &Path) -> String {
    assert_eq!(o.status.code(), Some(2), "the diagnostic exit code must be 2: {}", out(o));
    assert!(o.stdout.is_empty(), "stdout must be empty: {}", out(o));
    assert!(!dir.join("target").exists(), "no output must be written on a diagnostic");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

#[test]
fn division_contract_does_udiv_urem() {
    let o = run("division");
    assert_eq!(o.status.code(), Some(16), "100 / 7 + 100 % 7 = 14 + 2 = 16 expected: {}", out(&o));
}

#[test]
fn division_without_contract_e0006_with_hint() {
    let dir = copy_project("division");
    let cfg = std::fs::read_to_string(dir.join("src/config.erkin")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), cfg.replace("[div]", "[]")).unwrap();
    let e = expect_diag(&command("compile", &dir), &dir);
    assert!(e.contains("E0006") && e.contains("`/`") && e.contains("types"), "E0006 for `/` and a `types` hint: {e}");
    assert!(e.contains("division.erkin:5:12"), "the position must be the division expression (left operand): {e}");
}

#[test]
fn constant_declaration_forty_two() {
    let o = run("constant");
    assert_eq!(o.status.code(), Some(42), "with `constant X = 42` main must return X: {}", out(&o));
}

#[test]
fn layer_is_the_layer_of_the_file() {
    let o = run("layer");
    assert_eq!(o.status.code(), Some(1), "file @sys: layer() must be 1 (even if config is app): {}", out(&o));
}

#[test]
fn layer_falls_back_to_config() {
    let dir = copy_project("layer");
    std::fs::write(dir.join("src/layer.erkin"), "fn main() {\n    return current_layer()\n}\n").unwrap();
    let o = command("run", &dir);
    assert_eq!(o.status.code(), Some(2), "without a layer line the one in config (app = 2) must be used: {}", out(&o));
    assert!(o.stderr.is_empty(), "there must be no diagnostic: {}", out(&o));
}

#[test]
fn buffer_is_zero_on_every_entry() {
    let o = run("buffer");
    assert_eq!(o.status.code(), Some(42), "each of the two calls must give 21 (buffer zeroed, aligned to 8): {}", out(&o));
}

/// The `unsigned` project with `contracts = []`; the entry becomes `source`, `check` runs.
fn unsigned_check(list: &str, source: &str) -> String {
    let dir = modify("unsigned", list, source);
    expect_diag(&command("check", &dir), &dir)
}

#[test]
fn unsigned_type_annotation_e0052() {
    let e = unsigned_check("[]", "@metal\nfn main() {\n    let x: u32 = 1\n    return x\n}\n");
    assert!(e.contains("E0052") && e.contains("types"), "E0052 and a `types` hint: {e}");
    assert!(e.contains("unsigned.erkin:3:"), "the position must be the `let` line: {e}");
}

#[test]
fn unsigned_division_e0006() {
    let e = unsigned_check("[]", "@metal\nfn main() {\n    let a = 6\n    let b = 3\n    return a / b\n}\n");
    assert!(e.contains("E0006") && e.contains("`/`") && e.contains("types"), "E0006, the operator and a hint: {e}");
    assert!(e.contains("unsigned.erkin:5:12"), "the position must be the division expression: {e}");
}

#[test]
fn unsigned_field_access_e0053() {
    let e = unsigned_check("[]", "@metal\nfn main() {\n    let h = 0\n    return h.f\n}\n");
    assert!(e.contains("E0053") && e.contains("field access") && e.contains("types"), "E0053, the form name and a hint: {e}");
    assert!(e.contains("unsigned.erkin:4:"), "the position must be the `h.f` line: {e}");
}

#[test]
fn unsigned_unhandled_declaration_e0054() {
    let e = unsigned_check("[no_constant]", "@metal\nconstant X = 1\nfn main() {\n    return 0\n}\n");
    assert!(e.contains("E0054") && e.contains("`constant`") && e.contains("`no_constant`"), "E0054, the word and the contract: {e}");
    assert!(e.contains("unsigned.erkin:2:1"), "the position must be the declaration word: {e}");
}

fn bad(contract: &str, source: &str) -> String {
    let dir = modify("bad_program", &format!("[{contract}]"), source);
    expect_diag(&command("check", &dir), &dir)
}

#[test]
fn bad_program_infinite_loop_e0042() {
    let e = bad("infinite_program", "@metal\nfn main() {\n    return 0\n}\n");
    assert!(e.contains("E0042") && e.contains("infinite_program") && e.contains("200000000"), "E0042, the contract and the program limit: {e}");
}

#[test]
fn bad_program_statement_instead_of_expression_e0050() {
    let e = bad("expr_stmt", "@metal\nfn main() {\n    return 7\n}\n");
    assert!(e.contains("E0050") && e.contains("expr_stmt") && e.contains("replace"), "E0050, the contract and the function: {e}");
    assert!(e.contains("bad_program.erkin:3:12"), "the position must be the expression meant to be replaced: {e}");
}

#[test]
fn bad_program_is_in_expansion_e0045() {
    let e = bad("expand_is", "@metal\nfn main() {\n    probe 1 {\n        let z = 0\n    }\n    return 0\n}\n");
    assert!(e.contains("E0045") && e.contains("expand_is") && e.contains("meta.is") && e.contains("program"), "E0045, the contract and the function: {e}");
}

#[test]
fn error_position_in_code_built_by_program_hook() {
    // The `current_layer` contract replaces only the `current_layer()` call; the undefined `missing` stays on the user's line.
    let dir = copy_project("layer");
    std::fs::write(dir.join("src/layer.erkin"), "@sys\nfn main() {\n    let a = current_layer()\n    return missing\n}\n").unwrap();
    let e = expect_diag(&command("check", &dir), &dir);
    assert!(e.contains("E0007") && e.contains("layer.erkin:4:12"), "the undefined name at its own position: {e}");
}

/// Writes the binary to an executable temporary file; returns the path.
fn write_binary(b: &[u8]) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let path = temp_dir("binary").join("p");
    std::fs::write(&path, b).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
fn byte_identical_m4() {
    let source = "@metal\nstatic counter[8]\nfn fib(n) {\n    let a = 0\n    let b = 1\n    let t[16]\n    label top\n    if n == 0 {\n        return a\n    }\n    store64(t, a + b)\n    a = b\n    b = load64(t)\n    n = n - 1\n    goto top\n}\nfn main() {\n    store64(counter, fib(10))\n    return load64(counter)\n}\n";
    // A hook that replaces every node with itself but changes nothing.
    let contract = "@metal\ncontract same {\n    program(p) {\n        walk(p)\n        return 0\n    }\n    fn walk(h) {\n        let n = meta.child_count(h)\n        let i = 0\n        label top\n        if i < n {\n            let c = meta.child(h, i)\n            walk(c)\n            meta.replace(c, c)\n            i = i + 1\n            goto top\n        }\n        return 0\n    }\n}\n";
    let mut binaries = Vec::new();
    for list in ["[]", "[same]"] {
        let dir = temp_dir("bytes").join("p");
        std::fs::create_dir_all(dir.join("src/contracts")).unwrap();
        std::fs::write(dir.join("src/config.erkin"), format!("layer = metal\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = {list}\n")).unwrap();
        std::fs::write(dir.join("src/contracts/same.erkin"), contract).unwrap();
        std::fs::write(dir.join("src/p.erkin"), source).unwrap();
        let o = command("compile", &dir);
        assert!(o.status.success(), "must compile with `{list}`: {}", out(&o));
        binaries.push(std::fs::read(dir.join("target/p")).unwrap());
    }
    assert_eq!(binaries[0], binaries[1], "a program hook that changes nothing must not change the binary");
    let o = Command::new(write_binary(&binaries[1])).output().unwrap();
    assert_eq!(o.status.code(), Some(55), "the binary with the hook must give fib(10) = 55");
}
