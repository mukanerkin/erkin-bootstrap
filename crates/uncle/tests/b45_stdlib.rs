//! Step 4.5, task 3: the standard library ships inside `uncle` (design `b45-core-consolidation.md` §1.4).
//!
//! Every test runs with `ERKIN_HOME`, `HOME` and `UNCLE_LIB_DIR` pointing at empty directories unless it says
//! otherwise, so a library found here can only have come from the project or from the binary itself.
//! Search order of `use name`: `src/name.erkin`, then the user's `$ERKIN_HOME/lib` (`~/.erkin/lib`), then
//! the embedded standard library.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b45std-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A project named `p` (layer `sys`, no `contracts` line) whose `src/p.erkin` is `main` plus `files`.
fn project(tag: &str, main: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\n";
    let mut all = vec![("src/config.erkin", cfg), ("src/p.erkin", main)];
    all.extend_from_slice(files);
    for (name, content) in all {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

/// uncle with every library tier empty; `home` is the user's `ERKIN_HOME` (an empty directory when `None`).
fn uncle_with(home: Option<&Path>, args: &[&str]) -> Output {
    let home = home.map(Path::to_path_buf).unwrap_or_else(|| temp_dir("empty-home"));
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", temp_dir("empty-contracts"))
        .env("UNCLE_PROFILES_DIR", temp_dir("empty-profiles"))
        .env("UNCLE_LIB_DIR", temp_dir("empty-lib"))
        .env("ERKIN_HOME", home)
        .env("HOME", temp_dir("empty-userhome"))
        .args(args)
        .output()
        .unwrap()
}

fn uncle(args: &[&str]) -> Output {
    uncle_with(None, args)
}

/// Both targets agree; returns the native run.
fn both(dir: &Path, home: Option<&Path>) -> Output {
    let d = dir.to_str().unwrap();
    let native = uncle_with(home, &["run", d]);
    let vm = uncle_with(home, &["run", d, "with", "target:vm"]);
    assert!(native.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&native), out(&vm));
    assert_eq!((native.status.code(), &native.stdout), (vm.status.code(), &vm.stdout), "both targets must agree");
    native
}

fn build(dir: &Path, home: Option<&Path>) -> Vec<u8> {
    let to = dir.join("out");
    let o = uncle_with(home, &["compile", dir.to_str().unwrap(), &format!("to:{}", to.display()), "as:prog"]);
    assert!(o.status.success() && o.stderr.is_empty(), "compile failed:\n{}", out(&o));
    std::fs::read(to.join("prog")).unwrap()
}

const ANSWER_MAIN: &str = "@sys\nuse math\n\nfn main() -> u64 {\n    return answer()\n}\n";

fn answer_lib(n: u64) -> String {
    format!("@sys\n\npub fn answer() -> u64 {{\n    return {n}\n}}\n")
}

#[test]
fn use_math_without_files() {
    // 49.0 is 0x4048800000000000; its square root 7.0 is converted by hand: exit code is the integer part.
    let main = "@sys\nuse math\n\nfn main() -> u64 {\n    let x: f64 = sqrt(49.0)\n    if x == 7.0 {\n        return 7\n    }\n    return 1\n}\n";
    let d = project("nofiles", main, &[]);
    assert!(!d.join("src/math.erkin").exists(), "the project must have no library file");
    let o = both(&d, None);
    assert_eq!(o.status.code(), Some(7), "sqrt(49.0) must be 7.0 from the embedded math: {}", out(&o));
}

#[test]
fn project_file_shadows_stdlib() {
    let d = project("shadow", ANSWER_MAIN, &[("src/math.erkin", &answer_lib(42))]);
    let o = both(&d, None);
    assert_eq!(o.status.code(), Some(42), "src/math.erkin must win over the embedded math: {}", out(&o));
}

#[test]
fn user_lib_dir_before_embedded() {
    let home = temp_dir("userhome");
    std::fs::create_dir_all(home.join("lib")).unwrap();
    std::fs::write(home.join("lib/math.erkin"), answer_lib(43)).unwrap();
    let d = project("userlib", ANSWER_MAIN, &[]);
    let o = both(&d, Some(&home));
    assert_eq!(o.status.code(), Some(43), "$ERKIN_HOME/lib/math.erkin must win over the embedded math: {}", out(&o));
    // The project still beats the user's directory.
    let d = project("userlib2", ANSWER_MAIN, &[("src/math.erkin", &answer_lib(42))]);
    assert_eq!(both(&d, Some(&home)).status.code(), Some(42));
}

#[test]
fn missing_lib_lists_three_places() {
    let home = temp_dir("missing-home");
    let d = project("missing", "@sys\nuse nosuchlib\n\nfn main() -> u64 {\n    return 0\n}\n", &[]);
    let o = uncle_with(Some(&home), &["compile", d.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(err.starts_with("error[E0056]"), "{err}");
    assert!(err.contains("`src/nosuchlib.erkin`"), "the project place: {err}");
    assert!(err.contains(&format!("`{}/lib/nosuchlib.erkin`", home.display())), "the user's place: {err}");
    assert!(err.contains("embedded standard library"), "the embedded place: {err}");
}

#[test]
fn every_submodule_library_is_embedded() {
    // Every file of `erkin-contracts/lib` is found by `use` with no library file anywhere, so none was forgotten
    // in the embedded table. (Byte equality of each embedded copy is a unit test in `stdlib.rs`.)
    let lib = common::packages().join("lib");
    let mut names: Vec<String> = std::fs::read_dir(&lib)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter_map(|f| f.strip_suffix(".erkin").map(str::to_string))
        .collect();
    names.sort();
    assert!(names.len() >= 10, "the submodule must hold the standard library: {names:?}");
    for name in names {
        let main = format!("@sys\nuse {name}\n\nfn main() -> u64 {{\n    return 0\n}}\n");
        let d = project(&format!("every-{name}"), &main, &[]);
        let o = uncle(&["check", d.to_str().unwrap()]);
        let text = out(&o);
        assert!(!text.contains("E0056"), "`use {name}` must resolve with no library files: {text}");
        assert!(text.contains(&format!("module {name} → <stdlib>/{name}.erkin")), "`check` must show the embedded file: {text}");
    }
}

#[test]
fn unused_stdlib_costs_nothing() {
    let plain = "@sys\n\nfn main() -> u64 {\n    return 3\n}\n";
    let with_use = "@sys\nuse math, text, io\n\nfn main() -> u64 {\n    return 3\n}\n";
    // A program with no `use`: the same bytes whether or not any library exists on disk.
    let a = build(&project("cost-a", plain, &[]), None);
    let b = build(&project("cost-b", plain, &[]), Some(&common::packages()));
    assert_eq!(a, b, "a program with no `use` must be byte-identical");
    // `use` of libraries it never calls into: still the same bytes (dead-code elimination, design §1.4).
    let c = build(&project("cost-c", with_use, &[]), None);
    assert_eq!(a, c, "unused embedded libraries must cost nothing");
}
