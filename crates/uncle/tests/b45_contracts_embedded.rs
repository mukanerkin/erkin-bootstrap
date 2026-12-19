//! Step 4.5, task 7: the official optional contracts (`erkin-contracts/contracts`: `dbc`, `region`, `alloc`) ship
//! inside `uncle` (design `b45-core-consolidation.md` §1.8), so `profile = aerospace`, `profile = web` and
//! `memory = region` work on a fresh machine.
//!
//! Every test runs with `ERKIN_HOME`, `HOME`, `UNCLE_CONTRACTS_DIR`, `UNCLE_PROFILES_DIR` and `UNCLE_LIB_DIR`
//! pointing at empty directories, so a contract found here can only have come from the project or the binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b45ctr-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A project named `p` with the given `config.erkin` and `src/p.erkin`, plus `files`.
fn project(tag: &str, cfg: &str, main: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    let mut all = vec![("src/config.erkin", cfg), ("src/p.erkin", main)];
    all.extend_from_slice(files);
    for (name, content) in all {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

/// uncle with every contract, profile and library tier empty.
fn uncle(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", temp_dir("empty-contracts"))
        .env("UNCLE_PROFILES_DIR", temp_dir("empty-profiles"))
        .env("UNCLE_LIB_DIR", temp_dir("empty-lib"))
        .env("ERKIN_HOME", temp_dir("empty-home"))
        .env("HOME", temp_dir("empty-userhome"))
        .args(args)
        .output()
        .unwrap()
}

/// Both targets agree; returns the native run.
fn both(dir: &Path) -> Output {
    let d = dir.to_str().unwrap();
    let native = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
    assert_eq!(
        (native.status.code(), &native.stdout, &native.stderr),
        (vm.status.code(), &vm.stdout, &vm.stderr),
        "both targets must agree:\n{}\n{}",
        out(&native),
        out(&vm)
    );
    native
}

fn build(dir: &Path) -> Vec<u8> {
    let to = dir.join("out");
    let o = uncle(&["compile", dir.to_str().unwrap(), &format!("to:{}", to.display()), "as:prog"]);
    assert!(o.status.success() && o.stderr.is_empty(), "compile failed:\n{}", out(&o));
    std::fs::read(to.join("prog")).unwrap()
}

const DBC_MAIN: &str = "@sys\nuse io\n\nfn half(n: u64) -> u64 {\n    pre n % 2 == 0\n    return n / 2\n}\n\nfn main() -> u64 {\n    print_u64(half(8))\n    print(\"\\n\")\n    return half(7)\n}\n";

#[test]
fn profile_aerospace_with_no_install() {
    let dir = project("aero", "layer = sys\ntarget = x86_64-linux-elf\nprofile = aerospace\n", DBC_MAIN, &[]);
    let o = both(&dir);
    assert_eq!(o.status.code(), Some(134), "the pre violation must stop the program: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "4\n");
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        "contract violation: pre failed in half at src/p.erkin:5: n % 2 == 0\n"
    );
}

const HEAP_MAIN: &str = "@sys\nuse io, mem\n\nfn main() -> u64 {\n    region {\n        let p: *u8 = mem_alloc(16)\n        p[0] = 7 as u8\n        print_u64(p[0] as u64)\n        print(\"\\n\")\n    }\n    return 0\n}\n";

#[test]
fn profile_web_with_no_install() {
    let dir = project("web", "layer = sys\ntarget = x86_64-linux-elf\nprofile = web\n", HEAP_MAIN, &[]);
    let o = both(&dir);
    assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned()), (Some(0), "7\n".to_string()), "{}", out(&o));
}

#[test]
fn memory_region_with_no_install() {
    let dir = project("region", "layer = sys\ntarget = x86_64-linux-elf\nmemory = region\n", HEAP_MAIN, &[]);
    let o = both(&dir);
    assert_eq!((o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned()), (Some(0), "7\n".to_string()), "{}", out(&o));
}

#[test]
fn project_contract_shadows_embedded() {
    // A project `dbc` without the `pre` keyword: `pre` is then an unknown word, so the embedded one was not used.
    let own = "contract dbc {\n    keywords [ensure_never_used]\n    lower {\n        return 0\n    }\n}\n";
    let dir = project("shadow", "layer = sys\ntarget = x86_64-linux-elf\ncontracts = [dbc]\n", DBC_MAIN, &[("src/contracts/dbc.erkin", own)]);
    let o = uncle(&["check", dir.to_str().unwrap()]);
    let text = out(&o);
    assert!(text.contains("src/contracts/dbc.erkin"), "the project's own dbc must be the one loaded:\n{text}");
}

#[test]
fn e0046_lists_embedded() {
    let dir = project("missing", "layer = sys\ntarget = x86_64-linux-elf\ncontracts = [nosuch]\n", "@sys\n\nfn main() -> u64 {\n    return 0\n}\n", &[]);
    let o = uncle(&["check", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2));
    let text = out(&o);
    assert!(text.contains("E0046") && text.contains("<embedded>/contracts/nosuch.erkin"), "E0046 must list the embedded tier:\n{text}");
}

#[test]
fn check_shows_embedded_origin() {
    let dir = project("origin", "layer = sys\ntarget = x86_64-linux-elf\ncontracts = [dbc]\n", DBC_MAIN, &[]);
    let o = uncle(&["check", dir.to_str().unwrap()]);
    let text = out(&o);
    assert!(o.status.success() && text.contains("<embedded>/contracts/dbc.erkin"), "uncle check must show where dbc came from:\n{text}");
}
