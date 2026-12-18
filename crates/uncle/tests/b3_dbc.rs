//! Stage 3, task 3: the `dbc` package (`pre`, `post`, `assert`, `invariant`) and the memory-model record
//! (`docs/superpowers/specs/b3-identity.md` §2.3, §2.4).
//!
//! Every program that runs gives the same exit code, stdout and stderr on `x86_64-linux-elf` and on `vm`.
//! Expected texts and line numbers are worked out by hand from the program text next to them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b3dbc-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

const DBC: &str = "profile = none\ncontracts = [dbc, types, while, for]";

/// The project `<temporary>/p` with `src/p.erkin` = `main` and the extra files.
fn project(tag: &str, selection: &str, main: &str, extra: &[(&str, &str)]) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    std::fs::write(p.join("src/config.erkin"), format!("layer = sys\ntarget = x86_64-linux-elf\n{selection}\n")).unwrap();
    for (name, body) in extra {
        std::fs::write(p.join("src").join(name), body).unwrap();
    }
    p
}

fn run_on(p: &Path, target_name: &str) -> Output {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let contracts = std::fs::canonicalize(root.join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", common::packages())
        .env_remove("UNCLE_LIB_DIR")
        .env_remove("UNCLE_PROFILES_DIR")
        .args(["run", "p", "with", &format!("target:{target_name}")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

/// Runs on both targets; exit code, stdout and stderr must be the same.
fn both_targets(tag: &str, selection: &str, main: &str, extra: &[(&str, &str)]) -> Output {
    let p = project(tag, selection, main, extra);
    let m = run_on(&p, "x86_64-linux-elf");
    let v = run_on(&p, "vm");
    assert_eq!(m.status.code(), v.status.code(), "machine code and vm have different exit codes:\n{}\n---\n{}", out(&m), out(&v));
    assert_eq!(m.stdout, v.stdout, "machine code and vm have different stdout:\n{}\n---\n{}", out(&m), out(&v));
    assert_eq!(m.stderr, v.stderr, "machine code and vm have different stderr:\n{}\n---\n{}", out(&m), out(&v));
    m
}

/// A program that must stop with a contract violation: exit 134, the given stdout, the given one stderr line.
fn violates(tag: &str, selection: &str, main: &str, stdout: &str, stderr: &str) {
    let o = both_targets(tag, selection, main, &[]);
    assert_eq!(o.status.code(), Some(134), "the program must stop with 134: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), stdout, "stdout before the violation");
    assert_eq!(String::from_utf8_lossy(&o.stderr), stderr, "the violation message");
}

#[test]
fn pre_holds_and_fails() {
    let src = r#"@sys
use io

fn half(n: u64) -> u64 {
    pre n % 2 == 0
    return n / 2
}

fn main() -> u64 {
    print_u64(half(8))
    print("\n")
    return half(7)
}
"#;
    violates("pre", DBC, src, "4\n", "contract violation: pre failed in half at src/p.erkin:5: n % 2 == 0\n");
}

#[test]
fn post_with_result() {
    let src = r#"@sys
use io

fn diff(a: u64, b: u64) -> u64 {
    post result > 0
    if a > b {
        return a - b
    }
    return b - a
}

fn main() -> u64 {
    print_u64(diff(5, 3))
    print("\n")
    return diff(4, 4)
}
"#;
    violates("post", DBC, src, "2\n", "contract violation: post failed in diff at src/p.erkin:5: result > 0\n");
}

#[test]
fn post_checked_on_every_return() {
    // The first return (n < 10) keeps the post; the second returns 100, which violates it.
    let src = r#"@sys
use io

fn clamp(n: u64) -> u64 {
    post result < 50
    if n < 10 {
        return n
    }
    return 100
}

fn main() -> u64 {
    print_u64(clamp(7))
    print("\n")
    return clamp(20)
}
"#;
    violates("post2", DBC, src, "7\n", "contract violation: post failed in clamp at src/p.erkin:5: result < 50\n");
}

#[test]
fn post_on_fall_through() {
    // `bump` has no result (`@metal`: no types); the post is checked when it falls off its end.
    // The counter is the first word of `cnt`; the third call makes it 3.
    let src = r#"@metal
use io

static cnt[8]

fn bump() {
    post load64(cnt) < 3
    store64(cnt, load64(cnt) + 1)
}

fn main() {
    bump()
    bump()
    print_u64(load64(cnt))
    print("\n")
    bump()
    print("not reached\n")
    return 0
}
"#;
    violates("fall", DBC, src, "2\n", "contract violation: post failed in bump at src/p.erkin:7: load64(cnt) < 3\n");
}

#[test]
fn assert_and_invariant() {
    // The invariant holds for i = 0 and 1 and fails on the third iteration (i = 2).
    let src = r#"@sys
use io

fn main() -> u64 {
    let i: u64 = 0
    assert i == 0
    while i < 10 {
        invariant i < 2
        print_u64(i)
        print("\n")
        i = i + 1
    }
    return 0
}
"#;
    violates("inv", DBC, src, "0\n1\n", "contract violation: invariant failed in main at src/p.erkin:8: i < 2\n");
    // A failing assert names `assert`.
    let src = "@sys\nuse io\n\nfn main() -> u64 {\n    let x: u64 = 3\n    assert x == 4\n    return 0\n}\n";
    violates("assert", DBC, src, "", "contract violation: assert failed in main at src/p.erkin:6: x == 4\n");
}

/// A build that must be refused: exit 2, empty stdout, the message names the code.
fn refused(tag: &str, selection: &str, main: &str, code: &str) {
    let p = project(tag, selection, main, &[]);
    for target in ["x86_64-linux-elf", "vm"] {
        let o = run_on(&p, target);
        assert_eq!(o.status.code(), Some(2), "the build must be refused: {}", out(&o));
        assert!(o.stdout.is_empty(), "stdout must be empty: {}", out(&o));
        assert!(String::from_utf8_lossy(&o.stderr).contains(code), "the message must name {code}: {}", out(&o));
    }
}

#[test]
fn pre_after_statement_e0078() {
    let src = "@sys\n\nfn f(n: u64) -> u64 {\n    let k: u64 = n + 1\n    pre n > 0\n    return k\n}\n\nfn main() -> u64 {\n    return f(1)\n}\n";
    refused("e78", DBC, src, "E0078");
    // `post` after another statement too.
    let src = "@sys\n\nfn f(n: u64) -> u64 {\n    let k: u64 = n + 1\n    post result > 0\n    return k\n}\n\nfn main() -> u64 {\n    return f(1)\n}\n";
    refused("e78b", DBC, src, "E0078");
}

#[test]
fn result_without_return_type_e0079() {
    let src = "@sys\n\nstatic c: u64\n\nfn f() {\n    post result == 0\n    c = 1\n}\n\nfn main() -> u64 {\n    f()\n    return 0\n}\n";
    refused("e79", DBC, src, "E0079");
    // A local named `result` clashes with `post … result`.
    let src = "@sys\n\nfn f(n: u64) -> u64 {\n    post result > 0\n    let result: u64 = n\n    return result\n}\n\nfn main() -> u64 {\n    return f(1)\n}\n";
    refused("e79b", DBC, src, "E0079");
}

#[test]
fn aerospace_has_dbc() {
    // `profile = aerospace` alone: `pre` works without listing `dbc`.
    let src = "@sys\nuse io\n\nfn f(n: u64) -> u64 {\n    pre n > 0\n    return n\n}\n\nfn main() -> u64 {\n    return f(0)\n}\n";
    violates("aero", "profile = aerospace", src, "", "contract violation: pre failed in f at src/p.erkin:5: n > 0\n");
}

#[test]
fn condition_text_drops_the_comment() {
    // The text of the condition is its source, without the trailing `//` comment.
    let src = "@sys\nuse io\n\nfn main() -> u64 {\n    let x: u64 = 3\n    assert x == 4   // x is four\n    return 0\n}\n";
    violates("cmt", DBC, src, "", "contract violation: assert failed in main at src/p.erkin:6: x == 4\n");
}

const REGION: &str = "profile = none\ncontracts = [region, types, while, for]";

#[test]
fn custom_mem_model_used_by_list() {
    // A user's own model counts its calls and takes memory from the region. `list_new` allocates twice
    // (header and 8 items); 20 pushes grow 8 → 16 → 32, two grows. Item 19 is 19 * 3 = 57.
    let src = r#"@sys
use mem, memmodel, io, list

static allocs: u64
static grows: u64

fn my_alloc(n: u64) -> *u8 {
    allocs = allocs + 1
    let rm: *MemModel = mem_region_model()
    return call(rm.alloc, n)
}

fn my_grow(p: *u8, old_n: u64, new_n: u64) -> *u8 {
    grows = grows + 1
    let rm: *MemModel = mem_region_model()
    return call(rm.grow, p, old_n, new_n)
}

fn my_free(p: *u8) -> u64 {
    return 0
}

fn main() -> u64 {
    region {
        let m: *MemModel = mem_alloc(24) as *MemModel
        m.alloc = &my_alloc
        m.grow = &my_grow
        m.free = &my_free
        mem_use_model(m)
        let l: *List = list_new()
        let i: u64 = 0
        while i < 20 {
            list_push(l, i * 3)
            i = i + 1
        }
        print_u64(allocs)
        print(" ")
        print_u64(grows)
        print(" ")
        print_u64(list_get(l, 19))
        print("\n")
    }
    return 0
}
"#;
    let o = both_targets("model", REGION, src, &[]);
    assert_eq!(o.status.code(), Some(0), "the program must exit with 0: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "2 2 57\n", "the user's model must see every allocation of the list");
    assert!(o.stderr.is_empty(), "stderr must be empty: {}", out(&o));
}

#[test]
fn containers_binaries_unchanged_when_default() {
    // With no model selected the containers behave as before: the same output as the plain `mem_alloc` days.
    let src = r#"@sys
use mem, io, list

fn main() -> u64 {
    region {
        let l: *List = list_new()
        let i: u64 = 0
        while i < 20 {
            list_push(l, i * 3)
            i = i + 1
        }
        print_u64(list_get(l, 19))
        print(" ")
        print_u64(list_len(l))
        print("\n")
    }
    return 0
}
"#;
    let o = both_targets("default", REGION, src, &[]);
    assert_eq!(o.status.code(), Some(0), "the program must exit with 0: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "57 20\n", "the default model must give the list's old behaviour");
}
