//! Step 4.5, task 2: `while`, `for` (`break`/`continue`), `match`, `enum` and the type system are part of the core
//! (always on, no config), and selective `use math { sqrt, sin }` (design `b45-core-consolidation.md` §1.2, §1.3).
//!
//! `UNCLE_CONTRACTS_DIR` points at an empty directory in every test: the five features must come from uncle itself,
//! not from a search path. Programs that run do so on both targets, which must agree.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b45core-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A project named `p` whose `src/config.erkin` is `config` and whose other files are `files` (`src/p.erkin` is `main`).
fn project_with(tag: &str, config: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    let mut all = vec![("src/config.erkin", config)];
    all.extend_from_slice(files);
    for (name, content) in all {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

fn config(layer: &str, contracts: &str) -> String {
    format!("layer = {layer}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = {contracts}\n")
}

fn project(tag: &str, layer: &str, contracts: &str, main: &str) -> PathBuf {
    project_with(tag, &config(layer, contracts), &[("src/p.erkin", main)])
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

/// The build must fail: exit 2, empty stdout, no output file, and stderr starts with `code`. Returns stderr.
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

/// A typed `@sys` program: `emit(v)` prints one 8-byte word; `extra` is more top-level code; `body` is `main`.
fn prog(extra: &str, body: &str) -> String {
    format!(
        "@sys\nstatic buf[8]\n\nfn emit(v: word) -> u64 {{\n    store64(buf, v)\n    syscall(1, 1, buf, 8)\n    return 0\n}}\n\n{extra}\nfn main() -> u64 {{\n{body}\n    return 0\n}}\n"
    )
}

const CORE_NAMES: [&str; 5] = ["types", "while", "for", "match", "enum"];

/// All five features and a typed `f64` in a project whose `contracts` list is empty (or missing).
const EVERYDAY: &str = "enum Color { Red, Green = 10, Blue }\n";
const EVERYDAY_BODY: &str = "    let s: u64 = 0\n    for i in 0..6 {\n        if i == 2 {\n            continue\n        }\n        if i == 5 {\n            break\n        }\n        s = s + i\n    }\n    let k: u64 = 0\n    while k < 7 {\n        k = k + 3\n    }\n    match k {\n        9 => { s = s + Color.Blue }\n        _ => { s = 0 }\n    }\n    let x: f64 = 1.5\n    emit(s)\n    emit(x * 2.0)";

#[test]
fn no_config_needed() {
    // s = 0+1+3+4 = 8; k = 9 → s + Color.Blue (11) = 19; 1.5 * 2.0 = 3.0 = 0x4008000000000000.
    for contracts in ["[]", "[ ]"] {
        let d = project("no_config", "sys", contracts, &prog(EVERYDAY, EVERYDAY_BODY));
        let o = both(&d);
        assert_eq!(o.status.code(), Some(0), "exit code: {}", out(&o));
        assert_eq!(words(&o), vec![19, 0x4008_0000_0000_0000]);
    }
    // No `contracts` line at all.
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\n";
    let d = project_with("no_line", cfg, &[("src/p.erkin", &prog(EVERYDAY, EVERYDAY_BODY))]);
    assert_eq!(words(&both(&d)), vec![19, 0x4008_0000_0000_0000]);
}

#[test]
fn listing_core_feature_is_diagnostic() {
    for name in CORE_NAMES {
        // In config.
        let d = project(&format!("list_cfg_{name}"), "sys", &format!("[{name}]"), &prog("", ""));
        let err = diagnosed(&d, "E0082");
        assert!(err.contains(&format!("`{name}`")), "the message must name `{name}`: {err}");
        assert!(err.contains("core") && err.contains("4.5") && err.contains("remove"), "core, step 4.5 and removal must be said: {err}");
        assert!(err.contains("config.erkin:"), "the config file must be the location: {err}");
        // In a profile.
        let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = prof\ncontracts = []\n";
        let d = project_with(
            &format!("list_prof_{name}"),
            cfg,
            &[("src/p.erkin", &prog("", "")), ("src/profiles/prof.erkin", &format!("profile prof {{\n    contracts [{name}]\n}}\n"))],
        );
        let err = diagnosed(&d, "E0082");
        assert!(err.contains(&format!("`{name}`")) && err.contains("prof.erkin"), "the profile file must be the location: {err}");
    }
    // Among other entries, and from the command line.
    let d = project("list_mixed", "sys", "[types, while, for]", &prog("", ""));
    assert!(diagnosed(&d, "E0082").contains("`types`"), "the first listed core name is reported");
    let d = project("list_with", "sys", "[]", &prog("", ""));
    let o = uncle(&["compile", d.to_str().unwrap(), "with", "contracts:while"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty() && String::from_utf8_lossy(&o.stderr).starts_with("error[E0082]"), "{}", out(&o));
}

#[test]
fn user_contract_order_kept() {
    // `dbc` used to be listed before `types`; alone it must still see `post result` before `types` rewrites `result`.
    let src = "@sys\n\nfn f(n: u64) -> u64 {\n    post result > 0\n    let k: u64 = n + 1\n    return k\n}\n\nfn main() -> u64 {\n    return f(2)\n}\n";
    let d = project("order_dbc", "sys", "[dbc]", src);
    let o = both(&d);
    assert_eq!(o.status.code(), Some(3), "f(2) = 3 with the postcondition holding: {}", out(&o));
    // The postcondition really is checked: f(0) = 1 passes, a failing one is a runtime failure on both targets.
    let bad = "@sys\n\nfn f(n: u64) -> u64 {\n    post result > 5\n    let k: u64 = n + 1\n    return k\n}\n\nfn main() -> u64 {\n    return f(2)\n}\n";
    let d = project("order_dbc_bad", "sys", "[dbc]", bad);
    let native = uncle(&["run", d.to_str().unwrap()]);
    let vm = uncle(&["run", d.to_str().unwrap(), "with", "target:vm"]);
    assert_ne!(native.status.code(), Some(0), "a violated postcondition must fail: {}", out(&native));
    assert_eq!((native.status.code(), &native.stderr), (vm.status.code(), &vm.stderr), "both targets must fail the same way");
}

/// FNV-1a 64 of the file. The expected digests were measured on the binaries of the commit before this task
/// (`d52511b`), built with the then-required `contracts = [types, while, for]`; only the config text changed.
/// Step 4.6 task 1 changed the machine code on purpose (operand cache, short encodings): the pairs were re-measured.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
}

fn built(dir: &Path) -> Vec<u8> {
    let to = dir.join("out");
    let o = uncle(&["compile", dir.to_str().unwrap(), &format!("to:{}", to.display()), "as:prog"]);
    assert!(o.status.success() && o.stderr.is_empty(), "compile failed:\n{}", out(&o));
    std::fs::read(to.join("prog")).unwrap()
}

#[test]
fn untyped_metal_unchanged() {
    let metal = "@metal\n\nfn add(a, b) {\n    return a + b\n}\n\nfn main() {\n    let x = add(40, 2)\n    if x == 42 {\n        return 7\n    }\n    return 1\n}\n";
    let bytes = built(&project("metal_same", "metal", "[]", metal));
    assert_eq!((bytes.len(), fnv(&bytes)), (217, 7635467533792193863), "the unannotated @metal binary must not change (re-measured in Step 4.6 task 2: was 213 bytes, 13118389641963600528; task 1: was 292 bytes, 0x6324fbcec033b921)");
    // Typed code with `for`/`while`/`break`/`continue` as well.
    let typed = "@sys\n\nfn main() -> u64 {\n    let s: u64 = 0\n    for i in 0..5 {\n        if i == 3 {\n            continue\n        }\n        s = s + i\n    }\n    let k: u64 = 0\n    while k < 10 {\n        k = k + 3\n        if k > 8 {\n            break\n        }\n    }\n    return s + k\n}\n";
    let bytes = built(&project("typed_same", "sys", "[]", typed));
    assert_eq!((bytes.len(), fnv(&bytes)), (335, 3446843048360069394), "the typed binary must not change (re-measured in Step 4.6 task 1: was 585 bytes, 0x604b59ff15ae045b)");
}

#[test]
fn match_enum_reserved() {
    for word in ["match", "enum"] {
        let src = format!("@sys\n\nfn main() -> u64 {{\n    let {word}: u64 = 1\n    return {word}\n}}\n");
        let d = project(&format!("reserved_{word}"), "sys", "[]", &src);
        let o = uncle(&["compile", d.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(2), "`{word}` as a name must be rejected: {}", out(&o));
        assert!(o.stdout.is_empty());
        assert!(String::from_utf8_lossy(&o.stderr).contains(word), "the diagnostic must name `{word}`: {}", out(&o));
    }
    // `while` and `for` were reserved the same way already.
    for word in ["while", "for"] {
        let src = format!("@sys\n\nfn main() -> u64 {{\n    let {word}: u64 = 1\n    return {word}\n}}\n");
        let d = project(&format!("reserved_{word}"), "sys", "[]", &src);
        assert_eq!(uncle(&["compile", d.to_str().unwrap()]).status.code(), Some(2));
    }
}

/// `main` that emits `sqrt(16.0)` (and optionally more) with `use_line` as the `use` line of `p.erkin`.
fn use_prog(use_line: &str, body: &str) -> String {
    prog("", body).replacen("@sys\n", &format!("@sys\n{use_line}\n"), 1)
}

#[test]
fn selective_use_visible_names() {
    let src = use_prog("use math { sqrt }", "    let x: f64 = 16.0\n    emit(sqrt(x))");
    let d = project("sel_visible", "sys", "[]", &src);
    assert_eq!(words(&both(&d)), vec![0x4010_0000_0000_0000], "sqrt(16.0) = 4.0");
    // Two names, either order, trailing comma not required.
    let src = use_prog("use math { sin, sqrt }", "    emit(sqrt(16.0))\n    emit(sin(0.0))");
    let d = project("sel_two", "sys", "[]", &src);
    assert_eq!(words(&both(&d)), vec![0x4010_0000_0000_0000, 0]);
    // `sin` is not listed: the unknown-name diagnostic with a hint naming the library.
    let src = use_prog("use math { sqrt }", "    emit(sqrt(16.0))\n    emit(sin(0.0))");
    let d = project("sel_hidden", "sys", "[]", &src);
    let err = diagnosed(&d, "E0058");
    assert!(err.contains("`sin`") && err.contains("`math`"), "the name and the library must be named: {err}");
    assert!(err.contains("unknown") && err.contains("hint"), "an unknown-name diagnostic with a hint: {err}");
    assert!(err.contains("p.erkin:"), "the position must be in the user's file: {err}");
}

#[test]
fn selective_use_unknown_name_diagnostic() {
    let src = use_prog("use math { sqrt, no_such_fn }", "    emit(sqrt(16.0))");
    let d = project("sel_unknown", "sys", "[]", &src);
    let err = diagnosed(&d, "E0083");
    assert!(err.contains("`no_such_fn`") && err.contains("`math`"), "the name and the library must be named: {err}");
    assert!(!err.contains("`sqrt`"), "only the bad name is reported: {err}");
    // A name that exists but is not `pub` in the library is not exported either.
    let lib = "@sys\n\nfn helper() -> u64 {\n    return 1\n}\n\npub fn api() -> u64 {\n    return helper()\n}\n";
    let main = "@sys\nuse tiny { helper }\n\nfn main() -> u64 {\n    return 0\n}\n";
    let d = project_with("sel_private", &config("sys", "[]"), &[("src/p.erkin", main), ("src/tiny.erkin", lib)]);
    let err = diagnosed(&d, "E0083");
    assert!(err.contains("`helper`") && err.contains("`tiny`"), "{err}");
}

#[test]
fn selective_use_empty_list_diagnostic() {
    for line in ["use math { }", "use math {}"] {
        let d = project("sel_empty", "sys", "[]", &use_prog(line, "    emit(1)"));
        let err = diagnosed(&d, "E0084");
        assert!(err.contains("math") && err.contains("empty"), "{err}");
    }
}

#[test]
fn selective_use_mixed_line() {
    // `io` is used whole, `math` selectively, on one line.
    let body = "    print(\"ok\\n\")\n    let x: f64 = sqrt(16.0)\n    let y: f64 = sin(x)\n    return 4";
    let src = format!("@sys\nuse io, math {{ sqrt }}\n\nfn main() -> u64 {{\n{body}\n}}\n");
    // `sin` is not listed: the mixed line keeps the rule per library.
    let d = project("sel_mixed_bad", "sys", "[]", &src);
    let err = diagnosed(&d, "E0058");
    assert!(err.contains("`sin`") && err.contains("`math`"), "{err}");
    let src = format!("@sys\nuse io, math {{ sqrt, sin }}\n\nfn main() -> u64 {{\n{body}\n}}\n");
    let d = project("sel_mixed", "sys", "[]", &src);
    let o = both(&d);
    assert_eq!((o.status.code(), o.stdout.as_slice()), (Some(4), &b"ok\n"[..]), "{}", out(&o));
}

#[test]
fn core_features_with_user_contract_keywords() {
    // `dbc` owns `pre`, `post`, `assert` and `invariant`; the core features are read while those words are claimed by a
    // user contract loaded before them, and `enum`/`match`/`types` must still work next to it.
    let src = "@sys\nenum Mode { Idle, Run = 3 }\n\nfn f(n: u64) -> u64 {\n    pre n > 0\n    post result > 0\n    let s: u64 = 0\n    match n {\n        1 => { s = Mode.Run }\n        _ => { s = n }\n    }\n    return s\n}\n\nfn main() -> u64 {\n    return f(1)\n}\n";
    let d = project("dbc_enum_match", "sys", "[dbc]", src);
    let o = both(&d);
    assert_eq!(o.status.code(), Some(3), "{}", out(&o));
    // `uncle check` lists the project's contracts, not the core features.
    let c = uncle(&["check", d.to_str().unwrap()]);
    let text = String::from_utf8_lossy(&c.stdout).into_owned();
    assert!(text.contains("contract dbc") && !text.contains("contract while") && !text.contains("contract types"), "{text}");
}
