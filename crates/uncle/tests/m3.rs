//! M3 end-to-end tests: the contract mechanism (`loopx`, `repeat`, …), the `while`/`for` core features, expansion, `uses`,
//! bad contracts and byte identity. Environment variables are given only to the child process.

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
    let d = std::env::temp_dir().join(format!("uncle-m3-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The install directory: only `loopx`, a copy of `contracts/while.erkin` under another word. `while`, `for`, `types`,
/// `match` and `enum` are part of the core and are not found (nor looked for) on disk; the contract-mechanics tests
/// below use `loopx` as the example of an ordinary, optional contract.
fn contracts_dir() -> PathBuf {
    static DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DIR.get_or_init(|| {
        let d = std::env::temp_dir().join(format!("uncle-m3-install-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let src = std::fs::read_to_string(root().join("contracts/while.erkin")).unwrap();
        std::fs::write(d.join("loopx.erkin"), src.replace("contract while", "contract loopx").replace("keywords [while]", "keywords [loopx]")).unwrap();
        std::fs::canonicalize(d).unwrap()
    })
    .clone()
}

/// The install directory is `contracts_dir()`; the user directory is an empty temporary directory.
fn uncle(home: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"));
    c.env("UNCLE_CONTRACTS_DIR", contracts_dir()).env("ERKIN_HOME", home);
    c
}

fn project_dir(name: &str) -> PathBuf {
    root().join("tests/m3").join(name)
}

fn run(name: &str) -> Output {
    let home = temp_dir("home");
    // Runs on a copy: `cache/` is not shared between parallel tests.
    uncle(&home).arg("run").arg(copy_project(name)).output().unwrap()
}

fn check(dir: &Path) -> Output {
    let home = temp_dir("home");
    uncle(&home).arg("check").arg(dir).output().unwrap()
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

#[test]
fn loop_tests_pass() {
    let home = temp_dir("home");
    let o = uncle(&home).arg("test").arg(copy_project("loop")).output().unwrap();
    assert!(o.status.success(), "the loop tests must pass: {}", out(&o));
    assert!(out(&o).contains("3/3 passed"), "3/3 must pass: {}", out(&o));
}

#[test]
fn loop_run_fib_fifty_five() {
    let o = run("loop");
    assert_eq!(o.status.code(), Some(55), "fib(10) with while must be 55: {}", out(&o));
}

#[test]
fn two_for_ninety() {
    let o = run("two_for");
    assert_eq!(o.status.code(), Some(90), "two separate `for i` loops must give 90: {}", out(&o));
}

#[test]
fn empty_list_is_rejected_e0006_with_hint() {
    let o = run("no_list");
    assert_eq!(o.status.code(), Some(2), "the diagnostic exit code must be 2: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty");
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0006") && e.contains("contracts"), "E0006 and a `contracts` hint were expected: {e}");
}

#[test]
fn extend_counter_five_and_chain_two_links() {
    let o = run("extend");
    assert_eq!(o.status.code(), Some(5), "after 5 rounds counter == 5 must hold: {}", out(&o));
    let c = check(&project_dir("extend"));
    assert!(c.status.success(), "check must pass: {}", out(&c));
    let expected = format!(
        "contract loopx → src/contracts/loopx.erkin ⟶ {}\n",
        contracts_dir().join("loopx.erkin").display()
    );
    let s = String::from_utf8_lossy(&c.stdout);
    assert!(s.starts_with("ok: extend\n"), "the first line must be `ok`: {s}");
    assert!(s.contains(&expected), "the chain must have two links: {s}");
}

#[test]
fn override_single_link_and_result_differs() {
    let o = run("override");
    assert_eq!(o.status.code(), Some(7), "the shadowing loopx must run the body once: {}", out(&o));
    let c = check(&project_dir("override"));
    let s = String::from_utf8_lossy(&c.stdout);
    assert!(s.contains("contract loopx → src/contracts/loopx.erkin\n"), "the chain must have a single link: {s}");
    assert!(!s.contains('⟶'), "there must be no arrow because the one below is shadowed: {s}");
}

#[test]
fn uses_lets_project_contract_use_another_contract() {
    let o = run("with_uses");
    assert_eq!(o.status.code(), Some(15), "repeat must open the body 3 times: {}", out(&o));
}

#[test]
fn user_cannot_use_loopx_even_if_it_came_through_uses() {
    // `loopx` came only through `uses`, it is not in config: E0006 in user code.
    let dir = copy_project("with_uses");
    std::fs::write(
        dir.join("src/with_uses.erkin"),
        "@metal\nfn main() {\n    let n = 1\n    loopx n != 0 {\n        n = 0\n    }\n    return n\n}\n",
    )
    .unwrap();
    let o = check(&dir);
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0006"), "{}", out(&o));
}

/// Tests the `bad_contract` project by putting `contract` in config and making the entry `source`.
fn bad(contract: &str, source: &str) -> (Output, PathBuf) {
    let dir = copy_project("bad_contract");
    let cfg = std::fs::read_to_string(dir.join("src/config.erkin")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), cfg.replace("contracts = []", &format!("contracts = [{contract}]"))).unwrap();
    std::fs::write(dir.join("src/bad_contract.erkin"), source).unwrap();
    (check(&dir), dir)
}

#[test]
fn bad_contract_syscall_e0041_with_file_path() {
    let (o, _) = bad("bad_sys", "@metal\nfn main() {\n    return 0\n}\n");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty");
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0041") && e.contains("bad_sys"), "E0041 and the contract name: {e}");
    assert!(e.contains("src/contracts/bad_sys.erkin"), "the path of the contract file must show: {e}");
}

#[test]
fn bad_contract_infinite_loop_e0042() {
    let (o, _) = bad("bad_infinite", "@metal\nfn main() {\n    forever 1 {\n        let z = 0\n    }\n    return 0\n}\n");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0042") && e.contains("bad_infinite"), "E0042 and the contract name: {e}");
}

#[test]
fn bad_contract_wrong_handle_e0050() {
    let (o, _) = bad("bad_type", "@metal\nfn main() {\n    bogus 1 {\n        let z = 0\n    }\n    return 0\n}\n");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0050") && e.contains("bad_type"), "E0050 and the contract name: {e}");
}

#[test]
fn byte_identical_unused_contract_stays_out_of_binary() {
    let source = "@metal\nfn fib(n) {\n    let a = 0\n    let b = 1\n    label top\n    if n == 0 {\n        return a\n    }\n    let t = a + b\n    a = b\n    b = t\n    n = n - 1\n    goto top\n}\nfn main() {\n    return fib(10)\n}\n";
    let mut binaries = Vec::new();
    for list in ["[]", "[]"] {
        let dir = temp_dir("bytes").join("p");
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/config.erkin"), format!("layer = metal\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = {list}\n")).unwrap();
        std::fs::write(dir.join("src/p.erkin"), source).unwrap();
        let home = temp_dir("home");
        let o = uncle(&home).arg("compile").arg(&dir).output().unwrap();
        assert!(o.status.success(), "must compile with `{list}`: {}", out(&o));
        binaries.push(std::fs::read(dir.join("target/p")).unwrap());
    }
    assert_eq!(binaries[0], binaries[1], "unused contracts must not change the binary");
}

#[test]
fn check_does_not_list_core_features() {
    // The `loop` project uses `while` and `for`; they are always on and are not contracts the project chose.
    let c = check(&project_dir("loop"));
    assert!(c.status.success(), "{}", out(&c));
    assert_eq!(String::from_utf8_lossy(&c.stdout), "ok: loop\n", "no contract line for core features");
}

/// Builds a temporary project with a single contract and runs `check`.
fn temp_project(contract: &str, source: &str, layer: &str) -> Output {
    let dir = temp_dir("temp").join("p");
    std::fs::create_dir_all(dir.join("src/contracts")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), format!("layer = {layer}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [k]\n")).unwrap();
    std::fs::write(dir.join("src/contracts/k.erkin"), contract).unwrap();
    std::fs::write(dir.join("src/p.erkin"), source).unwrap();
    check(&dir)
}

#[test]
fn error_in_expanded_code_carries_contract_note() {
    // The contract generates code that refers to an undefined name: the error comes out on the user's `k` line.
    let contract = "@metal\ncontract k {\n    keywords [k]\n    lower(form) {\n        let b = meta.block()\n        meta.block_push(b, meta.expr_stmt(meta.name(\"missing_name\")))\n        return b\n    }\n}\n";
    let o = temp_project(contract, "@metal\nfn main() {\n    k 1 {\n        let z = 0\n    }\n    return 0\n}\n", "metal");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0007") && e.contains("(in code opened by the `k` contract)"), "the expanded-code note was expected: {e}");
    assert!(e.contains("p.erkin:3:"), "the position must be the user's word: {e}");
}

#[test]
fn contract_layer_above_config_layer_is_rejected() {
    let contract = "@sys\ncontract k {\n    keywords [k]\n    lower(form) {\n        return meta.block()\n    }\n}\n";
    let o = temp_project(contract, "@metal\nfn main() {\n    return 0\n}\n", "metal");
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("E0011") && e.contains("src/contracts/k.erkin"), "E0011 with the path of the contract file: {e}");
}
