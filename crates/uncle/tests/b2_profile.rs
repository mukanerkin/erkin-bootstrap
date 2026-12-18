//! Stage 2, task 1: profiles (`profile`, `forbid`, `provides`), `libs` in a contract header, and
//! `meta.before_returns`.
//!
//! Each test sets up a real project in a temporary directory; the profiles, contracts and library
//! modules are also in temporary directories (`erkin-contracts` is not touched). The install tiers
//! (`UNCLE_PROFILES_DIR`, `UNCLE_LIB_DIR`, `ERKIN_HOME`) are separate empty directories in every test so that
//! the machine's real profiles and libraries do not interfere.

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
    let d = std::env::temp_dir().join(format!("uncle-b2p-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Writes files under `base_dir` (name relative to `base_dir`, content).
fn write_files(base_dir: &Path, files: &[(&str, &str)]) {
    for (name, content) in files {
        let path = base_dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
}

/// `while` under another word (a copy of `contracts/while.erkin`): the profile tests need contracts that are not
/// part of the core (a profile may not name `while` any more), and a loop is easy to observe.
fn loop_contract(word: &str) -> String {
    let src = std::fs::read_to_string(root().join("contracts/while.erkin")).unwrap();
    src.replace("contract while", &format!("contract {word}")).replace("keywords [while]", &format!("keywords [{word}]"))
}

/// A project named `p`: the given config and the files under `src/` (and the loop contracts `loopa`, `loopb`).
fn project(tag: &str, config: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    write_files(&dir, &[("src/config.erkin", config)]);
    write_files(&dir, &[("src/contracts/loopa.erkin", &loop_contract("loopa")), ("src/contracts/loopb.erkin", &loop_contract("loopb"))]);
    write_files(&dir, files);
    dir
}

/// Install and user tiers: all empty temporary directories.
struct Env {
    erkin_home: PathBuf,
    lib_dir: PathBuf,
    profiles_dir: PathBuf,
}

impl Env {
    fn empty() -> Env {
        Env { erkin_home: temp_dir("home"), lib_dir: temp_dir("lib"), profiles_dir: temp_dir("prof") }
    }
}

fn uncle(env: &Env, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", &env.erkin_home)
        .env("UNCLE_LIB_DIR", &env.lib_dir)
        .env("UNCLE_PROFILES_DIR", &env.profiles_dir)
        .args(args)
        .output()
        .unwrap()
}

/// Runs the project on both targets; there must be no diagnostic and both targets must give the same result.
fn both_targets(env: &Env, dir: &Path, extra: &[&str]) -> (i32, String) {
    let d = dir.to_str().unwrap();
    let mut a = vec!["run", d];
    a.extend_from_slice(extra);
    let mk = uncle(env, &a);
    let mut b = vec!["run", d];
    b.extend_from_slice(extra);
    if b.contains(&"with") {
        b.extend_from_slice(&["and", "target:vm"]);
    } else {
        b.extend_from_slice(&["with", "target:vm"]);
    }
    let vm = uncle(env, &b);
        assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&mk), out(&vm));
        assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "both targets must give the same result");
    (mk.status.code().unwrap(), String::from_utf8_lossy(&mk.stdout).into_owned())
}

/// The build must give a diagnostic: exit 2, empty stdout, no output written. Returns stderr.
fn diagnosed(env: &Env, dir: &Path, extra: &[&str], code: &str) -> String {
    let mut a = vec!["compile", dir.to_str().unwrap()];
    a.extend_from_slice(extra);
    let o = uncle(env, &a);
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

/// Builds and reads the binary.
fn binary(env: &Env, dir: &Path, extra: &[&str]) -> Vec<u8> {
    let out_dir = temp_dir("binary");
    let to = format!("to:{}", out_dir.display());
    let mut a = vec!["compile", dir.to_str().unwrap(), to.as_str()];
    a.extend_from_slice(extra);
    let o = uncle(env, &a);
        assert_eq!(o.status.code(), Some(0), "the build must pass: {}", out(&o));
    std::fs::read(out_dir.join("p")).unwrap()
}

fn config(profile: &str, contracts_list: &str) -> String {
    format!("layer = sys\ntarget = x86_64-linux-elf\nprofile = {profile}\ncontracts = [{contracts_list}]\n")
}

/// The sum of 0..5 with `while`: 10.
const WHILE_MAIN: &str = "@metal\nfn main() {\n    let i = 0\n    let t = 0\n    loopa i < 5 {\n        t = t + i\n        i = i + 1\n    }\n    return t\n}\n";

/// `for` and `while` together: for 0..4 the count 4, plus the sum 3 of 0..3 → 4 + 3 = 7.
const FOR_WHILE_MAIN: &str = "@metal\nfn main() {\n    let t = 0\n    let i = 0\n    loopb i < 4 {\n        t = t + 1\n        i = i + 1\n    }\n    let j = 0\n    loopa j < 3 {\n        t = t + 1\n        j = j + 1\n    }\n    return t\n}\n";

/// A contract that provides `heap`: `keywords [word]`, the statement lowers to an empty block.
fn heap_contract(name: &str, word: &str) -> String {
    format!("@metal\ncontract {name} {{\n    keywords [{word}]\n    provides [heap]\n    lower(form) {{\n        return meta.block()\n    }}\n}}\n")
}

#[test]
fn profile_none_unchanged() {
        // `profile = none`, no profile line at all, `with profile:none` and an empty profile: all
        // produce the same binary (the profile mechanism adds nothing).
    let o = Env::empty();
    for (tag, main, contract) in [("w", WHILE_MAIN, "loopa"), ("fw", FOR_WHILE_MAIN, "loopa, loopb")] {
        let a = project(&format!("none-{tag}"), &config("none", contract), &[("src/p.erkin", main)]);
        let b = project(&format!("absent-{tag}"), &format!("layer = sys\ncontracts = [{contract}]\n"), &[("src/p.erkin", main)]);
        let c = project(
            &format!("empty-{tag}"),
            &config("empty", contract),
            &[("src/p.erkin", main), ("src/profiles/empty.erkin", "profile empty {\n}\n")],
        );
        let ia = binary(&o, &a, &[]);
                assert_eq!(ia, binary(&o, &b, &[]), "the binary must be the same without a profile line ({tag})");
                assert_eq!(ia, binary(&o, &a, &["with", "profile:none"]), "`with profile:none` must not change the binary ({tag})");
                assert_eq!(ia, binary(&o, &c, &[]), "an empty profile must not change the binary ({tag})");
    }
}

#[test]
fn profile_brings_contract() {
    let o = Env::empty();
    let dir = project(
        "brings",
        &config("p", ""),
        &[("src/p.erkin", WHILE_MAIN), ("src/profiles/p.erkin", "// a comment is free\nprofile p {\n    contracts [\n        loopa,\n    ]\n}\n")],
    );
    assert_eq!(both_targets(&o, &dir, &[]), (10, String::new()));
    let c = check(&o, &dir);
        assert!(c.contains("contract loopa"), "the contract coming from the profile must be listed: {c}");
}

#[test]
fn profile_config_merge() {
    let o = Env::empty();
    // Profil `while`, config `for`: both at once.
    let dir = project("merge", &config("p", "loopb"), &[("src/p.erkin", FOR_WHILE_MAIN), ("src/profiles/p.erkin", "profile p {\n    contracts [loopa]\n}\n")]);
    assert_eq!(both_targets(&o, &dir, &[]), (7, String::new()));
    let c = check(&o, &dir);
    let contract_lines: Vec<&str> = c.lines().filter(|l| l.starts_with("contract ")).collect();
        assert_eq!(contract_lines.len(), 2, "two contracts must be listed: {c}");
        assert!(contract_lines[0].starts_with("contract loopa"), "the profile must come first: {c}");
        // The same contract in the profile and in the config: once.
    let dir = project("twice", &config("p", "loopa, loopb"), &[("src/p.erkin", FOR_WHILE_MAIN), ("src/profiles/p.erkin", "profile p {\n    contracts [loopa, loopb]\n}\n")]);
    assert_eq!(both_targets(&o, &dir, &[]), (7, String::new()));
    let c = check(&o, &dir);
        assert_eq!(c.lines().filter(|l| l.starts_with("contract ")).count(), 2, "every contract must be listed once: {c}");
}

#[test]
fn with_profile_overrides() {
    let o = Env::empty();
    let dir = project(
        "with",
        &config("none", ""),
        &[("src/p.erkin", WHILE_MAIN), ("src/profiles/q.erkin", "profile q {\n    contracts [loopa]\n}\n"), ("src/profiles/empty.erkin", "profile empty {\n}\n")],
    );
    // Profilsiz `while` bilinmez; `with profile:q` onu brings.
    let o2 = uncle(&o, &["compile", dir.to_str().unwrap()]);
        assert_eq!(o2.status.code(), Some(2), "`while` must not compile without a profile: {}", out(&o2));
    assert_eq!(both_targets(&o, &dir, &["with", "profile:q"]), (10, String::new()));
    // Config'teki profili de ezer.
    let dir = project("with2", &config("empty", ""), &[("src/p.erkin", WHILE_MAIN), ("src/profiles/q.erkin", "profile q {\n    contracts [loopa]\n}\n"), ("src/profiles/empty.erkin", "profile empty {\n}\n")]);
    assert_eq!(both_targets(&o, &dir, &["with", "profile:q"]), (10, String::new()));
}

#[test]
fn profile_search_order() {
    let o = Env::empty();
    let prof = "profile p {\n    contracts [loopa]\n}\n";
    let dir = project("search", &config("p", ""), &[("src/p.erkin", WHILE_MAIN), ("src/profiles/p.erkin", prof)]);
    write_files(&o.erkin_home, &[("profiles/p.erkin", prof)]);
    write_files(&o.profiles_dir, &[("p.erkin", prof)]);
        // The project first; the path is relative to the root.
    let c = check(&o, &dir);
        assert!(c.contains("profile p → src/profiles/p.erkin"), "the project profile must be chosen: {c}");
    let profile_line = c.lines().position(|l| l.starts_with("profile ")).unwrap();
    let contract_line = c.lines().position(|l| l.starts_with("contract ")).unwrap();
        assert!(profile_line < contract_line, "the profile line must come before the contract lines: {c}");
    // Sonra ERKIN_HOME.
    std::fs::remove_file(dir.join("src/profiles/p.erkin")).unwrap();
    let c = check(&o, &dir);
    let home_path = o.erkin_home.join("profiles/p.erkin");
        assert!(c.contains(&format!("profile p → {}", home_path.display())), "the ERKIN_HOME profile must be chosen: {c}");
    // Sonra kurulum (UNCLE_PROFILES_DIR).
    std::fs::remove_file(&home_path).unwrap();
    let c = check(&o, &dir);
    let install_path = o.profiles_dir.join("p.erkin");
        assert!(c.contains(&format!("profile p → {}", install_path.display())), "the install profile must be chosen: {c}");
    assert_eq!(both_targets(&o, &dir, &[]), (10, String::new()));
        // With `profile = none` no profile line is printed.
    let dir = project("search-none", &config("none", "loopa"), &[("src/p.erkin", WHILE_MAIN)]);
    let c = check(&o, &dir);
        assert!(!c.contains("profile "), "`none` must not print a profile line: {c}");
}

#[test]
fn profile_not_found_e0075() {
    let o = Env::empty();
    let dir = project("notfound", &config("missing", ""), &[("src/p.erkin", WHILE_MAIN)]);
    let e = diagnosed(&o, &dir, &[], "E0075");
        assert!(e.contains("`missing`"), "the profile name must be in the message: {e}");
        assert!(e.contains("src/profiles/missing.erkin"), "the project path must be in the message: {e}");
        assert!(e.contains(&o.erkin_home.join("profiles/missing.erkin").display().to_string()), "the ERKIN_HOME path must be in the message: {e}");
        assert!(e.contains(&o.profiles_dir.join("missing.erkin").display().to_string()), "the install path must be in the message: {e}");
        assert!(e.contains("config.erkin:3:"), "the position must be the profile value in the config: {e}");
        // A profile given with `with` gets the same diagnostic.
    let dir = project("notfound-with", &config("none", ""), &[("src/p.erkin", WHILE_MAIN)]);
    let e = diagnosed(&o, &dir, &["with", "profile:missing"], "E0075");
        assert!(e.contains("`missing`"), "the profile name must be in the message: {e}");
}

#[test]
fn profile_syntax_e0075() {
    let o = Env::empty();
    let bad = [
        ("unknown-key", "profile p {\n    contracts [loopa]\n    exclude [loopb]\n}\n", "exclude"),
        ("name-differs", "profile q {\n    contracts [loopa]\n}\n", "`q`"),
        ("two-blocks", "profile p {\n}\nprofile p {\n}\n", "profile"),
        ("not-a-list", "profile p {\n    contracts loopa\n}\n", "["),
        ("unclosed", "profile p {\n    contracts [loopa]\n", "}"),
        ("repeated", "profile p {\n    contracts [loopa, loopa]\n}\n", "loopa"),
    ];
    for (tag, src, part) in bad {
        let dir = project(tag, &config("p", ""), &[("src/p.erkin", WHILE_MAIN), ("src/profiles/p.erkin", src)]);
        let e = diagnosed(&o, &dir, &[], "E0075");
                assert!(e.contains(part), "{tag}: the message must contain `{part}`: {e}");
                assert!(e.contains("profiles/p.erkin"), "{tag}: the diagnostic must show the profile file: {e}");
    }
        // If a contract in the profile is not found, the diagnostic shows the profile file.
    let dir = project("contract-yok", &config("p", ""), &[("src/p.erkin", WHILE_MAIN), ("src/profiles/p.erkin", "profile p {\n    contracts [nosuch]\n}\n")]);
    let e = diagnosed(&o, &dir, &[], "E0046");
        assert!(e.contains("profiles/p.erkin:2:"), "the position must be in the profile file: {e}");
}

#[test]
fn forbid_direct_e0074() {
    let o = Env::empty();
    let prof = "profile aircraft {\n    contracts [k]\n    forbid [heap]\n}\n";
    let dir = project(
        "forbid",
        &config("aircraft", ""),
        &[("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n"), ("src/profiles/aircraft.erkin", prof), ("src/contracts/k.erkin", &heap_contract("k", "hk"))],
    );
    let e = diagnosed(&o, &dir, &[], "E0074");
    for part in ["`aircraft`", "`k`", "`heap`"] {
                assert!(e.contains(part), "the message must contain {part}: {e}");
    }
        // A contract coming from the config is caught too; the position is the profile value in the config.
    let dir = project(
        "forbid-config",
        &config("aircraft", "k"),
        &[("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n"), ("src/profiles/aircraft.erkin", "profile aircraft {\n    forbid [heap]\n}\n"), ("src/contracts/k.erkin", &heap_contract("k", "hk"))],
    );
    let e = diagnosed(&o, &dir, &[], "E0074");
        assert!(e.contains("`k`") && e.contains("`heap`") && e.contains("`aircraft`"), "three names in the message: {e}");
        assert!(e.contains("config.erkin:3:"), "the position must be the profile value: {e}");
        // A contract coming from `with` is caught too.
    let dir = project(
        "forbid-with",
        &config("aircraft", ""),
        &[("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n"), ("src/profiles/aircraft.erkin", "profile aircraft {\n    forbid [heap]\n}\n"), ("src/contracts/k.erkin", &heap_contract("k", "hk"))],
    );
    diagnosed(&o, &dir, &["with", "contracts:k"], "E0074");
        // A capability that is not forbidden passes.
    let dir = project(
        "forbid-other",
        &config("aircraft", "k"),
        &[("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n"), ("src/profiles/aircraft.erkin", "profile aircraft {\n    forbid [net]\n}\n"), ("src/contracts/k.erkin", &heap_contract("k", "hk"))],
    );
    assert_eq!(both_targets(&o, &dir, &[]), (0, String::new()));
}

#[test]
fn forbid_uses_chain_e0074() {
    let o = Env::empty();
    let k2 = "@metal\ncontract k2 {\n    keywords [hk2]\n    uses [k]\n    lower(form) {\n        return meta.block()\n    }\n}\n";
    let dir = project(
        "uses-chain",
        &config("aircraft", "k2"),
        &[
            ("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n"),
            ("src/profiles/aircraft.erkin", "profile aircraft {\n    forbid [heap]\n}\n"),
            ("src/contracts/k.erkin", &heap_contract("k", "hk")),
            ("src/contracts/k2.erkin", k2),
        ],
    );
    let e = diagnosed(&o, &dir, &[], "E0074");
        assert!(e.contains("`k`") && e.contains("`heap`") && e.contains("`aircraft`"), "the contract in the chain must be caught: {e}");
}

#[test]
fn provides_inherited() {
    let o = Env::empty();
        // `k3 extends k`: even if it does not write its own `provides` it provides `heap`.
    let k3 = "@metal\ncontract k3 extends k {\n    lower(form) {\n        return base.lower(form)\n    }\n}\n";
    let dir = project(
        "inherit",
        &config("aircraft", "k3"),
        &[
            ("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n"),
            ("src/profiles/aircraft.erkin", "profile aircraft {\n    forbid [heap]\n}\n"),
            ("src/contracts/k.erkin", &heap_contract("k", "hk")),
            ("src/contracts/k3.erkin", k3),
        ],
    );
    let e = diagnosed(&o, &dir, &[], "E0074");
        assert!(e.contains("`k3`") && e.contains("`heap`"), "the inherited capability must be caught: {e}");
        // Addition: `k4 extends k` writes its own `provides [net]`; both at once.
    let k4 = "@metal\ncontract k4 extends k {\n    provides [net]\n    lower(form) {\n        return base.lower(form)\n    }\n}\n";
    for forbidden in ["heap", "net"] {
        let dir = project(
            &format!("inherit-{forbidden}"),
            &config("aircraft", "k4"),
            &[
                ("src/p.erkin", "@metal\nfn main() {\n    return 0\n}\n"),
                ("src/profiles/aircraft.erkin", &format!("profile aircraft {{\n    forbid [{forbidden}]\n}}\n")),
                ("src/contracts/k.erkin", &heap_contract("k", "hk")),
                ("src/contracts/k4.erkin", k4),
            ],
        );
        let e = diagnosed(&o, &dir, &[], "E0074");
                assert!(e.contains(&format!("`{forbidden}`")), "{forbidden} must be caught: {e}");
    }
}

/// A contract with `libs [m]`: the statement `make <expression> { }` becomes `return mem_x()`.
const LIBS_CONTRACT: &str = "@metal\ncontract make {\n    keywords [make]\n    libs [m]\n    lower(form) {\n        let b = meta.block()\n        meta.block_push(b, meta.return(meta.call(\"mem_x\", meta.list())))\n        return b\n    }\n}\n";

/// Library module: `pub fn mem_x` depends on a private helper.
const M_MODULE: &str = "@metal\npub fn mem_x() {\n    return inner() + 1\n}\n\nfn inner() {\n    return 6\n}\n";

#[test]
fn libs_visible_in_opened_code() {
    let o = Env::empty();
    write_files(&o.lib_dir, &[("m.erkin", M_MODULE)]);
    let dir = project(
        "libs",
        &config("none", "make"),
        &[("src/p.erkin", "@metal\nfn main() {\n    make 0 {\n    }\n}\n"), ("src/contracts/make.erkin", LIBS_CONTRACT)],
    );
    assert_eq!(both_targets(&o, &dir, &[]), (7, String::new()));
    let c = check(&o, &dir);
        assert!(c.contains(&format!("module m → {}", o.lib_dir.join("m.erkin").display())), "the libs module must be listed: {c}");
        // A module in the project's `src/` comes before the library one (directory `use` lookup).
    let dir = project(
        "libs-project",
        &config("none", "make"),
        &[
            ("src/p.erkin", "@metal\nfn main() {\n    make 0 {\n    }\n}\n"),
            ("src/contracts/make.erkin", LIBS_CONTRACT),
            ("src/m.erkin", "@metal\npub fn mem_x() {\n    return 9\n}\n"),
        ],
    );
    assert_eq!(both_targets(&o, &dir, &[]), (9, String::new()));
        // A `libs` module that is not found gives E0056 at the contract file's position.
    let empty = Env::empty();
    let dir = project("libs-missing", &config("none", "make"), &[("src/p.erkin", "@metal\nfn main() {\n    make 0 {\n    }\n}\n"), ("src/contracts/make.erkin", LIBS_CONTRACT)]);
    let e = diagnosed(&empty, &dir, &[], "E0056");
        assert!(e.contains("contracts/make.erkin:4:"), "the diagnostic must show the contract's `libs` line: {e}");
}

#[test]
fn libs_invisible_to_user() {
    let o = Env::empty();
    write_files(&o.lib_dir, &[("m.erkin", M_MODULE)]);
    let dir = project(
        "libs-hidden",
        &config("none", "make"),
        &[("src/p.erkin", "@metal\nfn main() {\n    return mem_x()\n}\n"), ("src/contracts/make.erkin", LIBS_CONTRACT)],
    );
    let e = diagnosed(&o, &dir, &[], "E0058");
        assert!(e.contains("`mem_x`") && e.contains("use m"), "the hint must be `use m`: {e}");
        // When `use m` is written it becomes visible.
    let dir = project(
        "libs-use",
        &config("none", "make"),
        &[("src/p.erkin", "@metal\nuse m\n\nfn main() {\n    return mem_x()\n}\n"), ("src/contracts/make.erkin", LIBS_CONTRACT)],
    );
    assert_eq!(both_targets(&o, &dir, &[]), (7, String::new()));
}

/// `guard <expression> { block }`: `trace()` is called before every `return` in the block.
const GUARD_CONTRACT: &str = "@metal\ncontract guard {\n    keywords [guard]\n    lower(form) {\n        let body = meta.list_get(form, 1)\n        meta.before_returns(body, meta.expr_stmt(meta.call(\"trace\", meta.list())))\n        return body\n    }\n}\n";

#[test]
fn before_returns_unit() {
    let o = Env::empty();
    let main = "@metal\nfn trace() {\n    syscall(1, 1, \"R\\n\", 2)\n    return 0\n}\n\nfn g(v) {\n    syscall(1, 1, \"G\\n\", 2)\n    return v\n}\n\nfn f(c) {\n    guard 0 {\n        if c == 1 {\n            return g(1)\n        } else {\n            if c == 2 {\n                return 3\n            }\n        }\n        return 2\n    }\n}\n\nfn main() {\n    return f(1) * 100 + f(2) * 10 + f(0)\n}\n";
    let dir = project("before", &config("none", "guard"), &[("src/p.erkin", main), ("src/contracts/guard.erkin", GUARD_CONTRACT)]);
        // The value is computed before `trace`: `G` then `R`.
    assert_eq!(both_targets(&o, &dir, &[]), (132, "G\nR\nR\nR\n".to_string()));
}

#[test]
fn before_returns_does_not_enter_inner_fn() {
    let o = Env::empty();
        // Program hook: when called on the root node it does not enter inner `fn`s; when called on
        // `main`'s own node it enters its body.
    let root_node = "@metal\ncontract root_node {\n    program(p) {\n        meta.before_returns(p, meta.expr_stmt(meta.call(\"trace\", meta.list())))\n        return 0\n    }\n}\n";
    let entry_hook = "@metal\ncontract entry_hook {\n    uses [while]\n    program(p) {\n        let n = meta.child_count(p)\n        let i = 0\n        while i < n {\n            let c = meta.child(p, i)\n            if meta.is(c, \"fn\") {\n                if meta.name_eq(c, \"main\") {\n                    meta.before_returns(c, meta.expr_stmt(meta.call(\"trace\", meta.list())))\n                }\n            }\n            i = i + 1\n        }\n        return 0\n    }\n}\n";
    let main = "@metal\nfn trace() {\n    syscall(1, 1, \"R\\n\", 2)\n    return 0\n}\n\nfn main() {\n    return 5\n}\n";
    let dir = project("inner-fn", &config("none", "root_node"), &[("src/p.erkin", main), ("src/contracts/root_node.erkin", root_node)]);
        assert_eq!(both_targets(&o, &dir, &[]), (5, String::new()), "the root node must not enter inner fns");
    let dir = project("fn-node", &config("none", "entry_hook"), &[("src/p.erkin", main), ("src/contracts/entry_hook.erkin", entry_hook)]);
        assert_eq!(both_targets(&o, &dir, &[]), (5, "R\n".to_string()), "the fn node must enter the body");
}
