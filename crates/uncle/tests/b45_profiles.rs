//! Step 4.5, task 6: profiles as bundles, part 1 (design `b45-core-consolidation.md` §1.7).
//!
//! A profile may carry `target`, `layer`, `memory` and an (empty) `rules` list besides `contracts` and `forbid`.
//! Precedence: `with` > `config.erkin` > profile; `forbid` cannot be overridden. The official profiles are embedded
//! in `uncle`, searched after the project, the user's and the install tiers.
//!
//! Every test runs with `ERKIN_HOME`, `HOME` and `UNCLE_PROFILES_DIR` pointing at directories of its own, so a
//! profile found here came from the project, from the test's own tiers or from the binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b45prof-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// An `ERKIN_HOME` that holds the official optional contracts (`region`, `alloc`, `dbc`) but no `profiles/`, so
/// an official profile can only come from the binary.
fn home_with_contracts() -> PathBuf {
    let home = temp_dir("home");
    std::fs::create_dir_all(home.join("contracts")).unwrap();
    for name in ["region", "alloc", "dbc"] {
        std::fs::copy(common::packages().join(format!("contracts/{name}.erkin")), home.join(format!("contracts/{name}.erkin"))).unwrap();
    }
    home
}

fn uncle(home: &Path, args: &[&str]) -> Output {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", std::fs::canonicalize(root.join("contracts")).unwrap())
        .env("ERKIN_HOME", home)
        .env("HOME", temp_dir("userhome"))
        .env("UNCLE_LIB_DIR", temp_dir("lib"))
        .env("UNCLE_PROFILES_DIR", temp_dir("prof"))
        .args(args)
        .output()
        .unwrap()
}

/// A program that needs layer `sys` (a typed signature).
const SYS_MAIN: &str = "@sys\nfn main() -> u64 {\n    return 7\n}\n";
/// A program that uses a `region` block (needs the `region` contract and `use mem`).
const REGION_MAIN: &str = "@sys\nuse io, mem\n\nfn main() -> u64 {\n    region {\n        let p: *u8 = mem_alloc(16)\n        p[0] = 5\n        print_u64(p[0])\n    }\n    return 0\n}\n";
/// A program that needs nothing.
const PLAIN_MAIN: &str = "@metal\nfn main() {\n    return 7\n}\n";

/// A project `p`: config lines, project profiles (`name`, text) and the main program.
fn project(tag: &str, config: &str, profiles: &[(&str, &str)], main: &str) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    std::fs::create_dir_all(dir.join("src/profiles")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), config).unwrap();
    std::fs::write(dir.join("src/p.erkin"), main).unwrap();
    for (name, text) in profiles {
        std::fs::write(dir.join(format!("src/profiles/{name}.erkin")), text).unwrap();
    }
    dir
}

/// Compiles; returns the binary or the diagnostic text (stderr) after checking the "no silence" rules.
fn compile(home: &Path, dir: &Path, with: &[&str]) -> Result<Vec<u8>, String> {
    let to = temp_dir("bin");
    let to_arg = format!("to:{}", to.display());
    let mut a = vec!["compile", dir.to_str().unwrap(), to_arg.as_str()];
    if !with.is_empty() {
        a.push("with");
        a.extend_from_slice(with);
    }
    let o = uncle(home, &a);
    if o.status.code() == Some(0) {
        return Ok(std::fs::read(to.join("p")).unwrap());
    }
    assert_eq!(o.status.code(), Some(2), "exit 2 expected: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
    assert!(!to.join("p").exists(), "no output may be written on a diagnostic");
    Err(String::from_utf8_lossy(&o.stderr).into_owned())
}

fn ok(r: Result<Vec<u8>, String>) -> Vec<u8> {
    r.unwrap_or_else(|e| panic!("the build must pass: {e}"))
}

fn fails(r: Result<Vec<u8>, String>, code: &str) -> String {
    let e = r.expect_err("a diagnostic was expected");
    assert!(e.starts_with(&format!("error[{code}]")), "{code} was expected: {e}");
    e
}

fn cfg(lines: &str) -> String {
    format!("profile = p1\n{lines}")
}

#[test]
fn profile_sets_target() {
    // `target vm` has no compile output (E0070): the build only gets that far when the profile's target was used.
    let h = temp_dir("h");
    let d = project("t", &cfg("layer = sys\n"), &[("p1", "profile p1 { target vm }")], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0070");
    // `run` executes it on the VM.
    let o = uncle(&h, &["run", d.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(7), "the program must run on the VM and exit 7: {}", out(&o));
    // A profile with the machine target compiles.
    let d = project("t2", &cfg("layer = sys\n"), &[("p1", "profile p1 { target x86_64-linux-elf }")], SYS_MAIN);
    ok(compile(&h, &d, &[]));
}

#[test]
fn profile_sets_layer() {
    let h = temp_dir("h");
    // No `layer` line: the default is `metal`, so a `@sys` file is E0011 without the profile's layer.
    let d = project("l", &cfg(""), &[("p1", "profile p1 { }")], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0011");
    let d = project("l2", &cfg(""), &[("p1", "profile p1 { layer sys }")], SYS_MAIN);
    ok(compile(&h, &d, &[]));
}

#[test]
fn profile_sets_memory() {
    // `memory region` is the same as listing the `region` contract: the same bytes.
    let h = home_with_contracts();
    let via_contract = project("m", "layer = sys\nprofile = none\ncontracts = [region]\n", &[], REGION_MAIN);
    let via_profile = project("m2", &cfg("layer = sys\n"), &[("p1", "profile p1 { memory region }")], REGION_MAIN);
    assert_eq!(ok(compile(&h, &via_profile, &[])), ok(compile(&h, &via_contract, &[])), "memory region = contracts [region]");
    // `alloc` too.
    let via_contract = project("m3", "layer = sys\nprofile = none\ncontracts = [alloc]\n", &[], SYS_MAIN);
    let via_profile = project("m4", &cfg("layer = sys\n"), &[("p1", "profile p1 { memory alloc }")], SYS_MAIN);
    assert_eq!(ok(compile(&h, &via_profile, &[])), ok(compile(&h, &via_contract, &[])), "memory alloc = contracts [alloc]");
    // Not a memory model: a named diagnostic.
    let d = project("m5", &cfg("layer = sys\n"), &[("p1", "profile p1 { memory heap }")], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0075");
}

#[test]
fn config_overrides_profile_target_layer_memory() {
    let h = home_with_contracts();
    // target: the profile says vm, the config says the machine.
    let d = project("o1", &cfg("layer = sys\ntarget = x86_64-linux-elf\n"), &[("p1", "profile p1 { target vm }")], SYS_MAIN);
    ok(compile(&h, &d, &[]));
    // layer: the profile says sys, the config says metal → E0011 for the `@sys` file.
    let d = project("o2", &cfg("layer = metal\n"), &[("p1", "profile p1 { layer sys }")], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0011");
    // memory: the profile says alloc, the config says region: the binary equals the region one.
    let region = project("o3", "layer = sys\nprofile = none\ncontracts = [region]\n", &[], REGION_MAIN);
    let d = project("o4", &cfg("layer = sys\nmemory = region\n"), &[("p1", "profile p1 { memory alloc }")], REGION_MAIN);
    assert_eq!(ok(compile(&h, &d, &[])), ok(compile(&h, &region, &[])), "config memory wins over the profile's");
}

#[test]
fn with_overrides_both() {
    let h = home_with_contracts();
    // target: profile vm, config vm, `with` the machine.
    let d = project("w1", &cfg("layer = sys\ntarget = vm\n"), &[("p1", "profile p1 { target vm }")], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0070");
    ok(compile(&h, &d, &["target:x86_64-linux-elf"]));
    // layer: profile metal, config metal, `with` sys.
    let d = project("w2", &cfg("layer = metal\n"), &[("p1", "profile p1 { layer metal }")], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0011");
    ok(compile(&h, &d, &["layer:sys"]));
    // memory: profile alloc, config alloc, `with` region.
    let region = project("w3", "layer = sys\nprofile = none\ncontracts = [region]\n", &[], REGION_MAIN);
    let d = project("w4", &cfg("layer = sys\nmemory = alloc\n"), &[("p1", "profile p1 { memory alloc }")], REGION_MAIN);
    assert_eq!(ok(compile(&h, &d, &["memory:region"])), ok(compile(&h, &region, &[])), "`with memory:` wins over both");
}

#[test]
fn forbid_cannot_be_overridden() {
    let h = home_with_contracts();
    let prof = [("p1", "profile p1 { forbid [heap] }")];
    // From the config's `contracts`, from the config's `memory`, and from the command line.
    let d = project("f1", &cfg("layer = sys\ncontracts = [region]\n"), &prof, SYS_MAIN);
    let e = fails(compile(&h, &d, &[]), "E0074");
    assert!(e.contains("p1") && e.contains("region") && e.contains("heap"), "profile, contract and capability must be named: {e}");
    let d = project("f2", &cfg("layer = sys\nmemory = region\n"), &prof, SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0074");
    let d = project("f3", &cfg("layer = sys\n"), &prof, SYS_MAIN);
    fails(compile(&h, &d, &["memory:alloc"]), "E0074");
    fails(compile(&h, &d, &["contracts:region"]), "E0074");
    // The profile's own `memory` against its own `forbid`.
    let d = project("f4", &cfg("layer = sys\n"), &[("p1", "profile p1 { memory region  forbid [heap] }")], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0074");
}

#[test]
fn rules_empty_ok_nonempty_diagnosed() {
    let h = temp_dir("h");
    let d = project("r1", &cfg("layer = sys\n"), &[("p1", "profile p1 { rules [] }")], SYS_MAIN);
    ok(compile(&h, &d, &[]));
    let d = project("r2", &cfg("layer = sys\n"), &[("p1", "profile p1 { rules [no_recursion] }")], SYS_MAIN);
    let e = fails(compile(&h, &d, &[]), "E0088");
    assert!(e.contains("no_recursion"), "the rule must be named: {e}");
}

#[test]
fn unknown_profile_key_is_e0075() {
    let h = temp_dir("h");
    for key in ["args [a]", "inherits web", "target", "layer bogus", "target nowhere"] {
        let d = project("k", &cfg("layer = sys\n"), &[("p1", &format!("profile p1 {{ {key} }}"))], SYS_MAIN);
        fails(compile(&h, &d, &[]), "E0075");
    }
    // A key written twice.
    let d = project("k2", &cfg("layer = sys\n"), &[("p1", "profile p1 { layer sys  layer sys }")], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0075");
}

#[test]
fn official_profiles_embedded() {
    // No profile file anywhere: `aerospace` comes from the binary; it brings `dbc` and forbids `heap`.
    let h = home_with_contracts();
    let d = project("e1", "layer = sys\nprofile = aerospace\n", &[], SYS_MAIN);
    ok(compile(&h, &d, &[]));
    let o = uncle(&h, &["check", d.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    let shown = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(shown.contains("profile aerospace → <embedded>"), "`uncle check` must say the profile is embedded: {shown}");
    // Its prohibition is in force.
    let d = project("e2", "layer = sys\nprofile = aerospace\ncontracts = [region]\n", &[], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0074");
    // `web` brings `region`.
    let d = project("e3", "layer = sys\nprofile = web\n", &[], REGION_MAIN);
    ok(compile(&h, &d, &[]));
    // An unknown name still lists the paths searched (E0075).
    let d = project("e4", "layer = sys\nprofile = nowhere\n", &[], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0075");
}

#[test]
fn project_profile_shadows_embedded() {
    let h = temp_dir("h");
    // The project's `aerospace` needs no contracts and sets the VM target; the embedded one would need `dbc`.
    let d = project("s", "layer = sys\nprofile = aerospace\n", &[("aerospace", "profile aerospace { target vm }")], SYS_MAIN);
    fails(compile(&h, &d, &[]), "E0070");
    let o = uncle(&h, &["check", d.to_str().unwrap()]);
    let shown = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(shown.contains("profile aerospace → src/profiles/aerospace.erkin"), "the project file must be the one selected: {shown}");
}

#[test]
fn _plain_main_is_used() {
    // Keeps `PLAIN_MAIN` honest: it compiles with no profile at all.
    let h = temp_dir("h");
    let d = project("pl", "profile = none\n", &[], PLAIN_MAIN);
    ok(compile(&h, &d, &[]));
}
