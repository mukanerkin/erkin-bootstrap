//! Step 4.5, task 1: dead-code elimination (design `b45-core-consolidation.md` §1.1).
//!
//! The output holds only what is reachable from the entry: functions called directly, functions whose address is taken
//! (`&f`), and the statics and strings that reachable code mentions. Every check here is on the bytes of the file
//! (a unique constant or string of the dropped item is searched for in the output), never on trust. Each "absent"
//! check has a control: the same kind of item that *is* used is present, so the search itself is known to work.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b45dce-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A project named `p` (layer `sys`, contracts `[types, while, for]`) whose `src/p.erkin` is `main`.
fn project(tag: &str, main: &str) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/p.erkin"), main).unwrap();
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types, while, for]\n";
    std::fs::write(dir.join("src/config.erkin"), cfg).unwrap();
    dir
}

fn uncle(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", std::fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts")).unwrap())
        .env("ERKIN_HOME", common::packages())
        .env_remove("UNCLE_LIB_DIR")
        .args(args)
        .output()
        .unwrap()
}

/// Compiles the project natively and returns the bytes of the produced file.
fn build(dir: &Path) -> Vec<u8> {
    let to = dir.join("out");
    let o = uncle(&["compile", dir.to_str().unwrap(), &format!("to:{}", to.display()), "as:prog"]);
    assert!(o.status.success() && o.stderr.is_empty(), "compile failed:\n{}", out(&o));
    std::fs::read(to.join("prog")).unwrap()
}

fn run(dir: &Path, vm: bool) -> Output {
    let d = dir.to_str().unwrap();
    if vm {
        uncle(&["run", d, "with", "target:vm"])
    } else {
        uncle(&["run", d])
    }
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// `mov rax, imm64` carries a constant as its 8 little-endian bytes.
const DEAD_CONST: u64 = 0x1BAD_C0DE_5EED_F00D;
const LIVE_CONST: u64 = 0x0DDB_A11C_AFE5_1DE5;

#[test]
fn unused_function_absent() {
    let src = format!(
        "@sys\nfn dead() -> u64 {{\n    return {DEAD_CONST}\n}}\nfn live() -> u64 {{\n    return {LIVE_CONST}\n}}\n\
         fn main() -> u64 {{\n    live()\n    return 0\n}}\n"
    );
    let bytes = build(&project("unused_fn", &src));
    assert!(contains(&bytes, &LIVE_CONST.to_le_bytes()), "control: the constant of the called function must be in the file");
    assert!(!contains(&bytes, &DEAD_CONST.to_le_bytes()), "the constant of the unused function must not be in the file");
}

#[test]
fn function_called_only_by_a_dead_function_is_dropped() {
    let src = format!(
        "@sys\nfn deeper() -> u64 {{\n    return {DEAD_CONST}\n}}\nfn dead() -> u64 {{\n    return deeper()\n}}\n\
         fn main() -> u64 {{\n    return 0\n}}\n"
    );
    let bytes = build(&project("dead_chain", &src));
    assert!(!contains(&bytes, &DEAD_CONST.to_le_bytes()), "a callee reachable only from dead code must be dropped too");
}

#[test]
fn unused_static_and_string_absent() {
    let src = "@sys\nstatic live_t[8] = [0x4C, 0x49, 0x56, 0x45, 0x2D, 0x54, 0x41, 0x42]\n\
               static dead_t[8] = [0x44, 0x45, 0x41, 0x44, 0x2D, 0x54, 0x41, 0x42]\n\
               static dead_bss[4096]\n\
               fn dead() -> u64 {\n    store64(dead_bss, 1)\n    let s = \"DEAD-STRING-XYZ\"\n    return load64(dead_t) + load64(dead_bss)\n}\n\
               fn main() -> u64 {\n    let s = \"LIVE-STRING-XYZ\"\n    syscall(1, 1, s, len(\"LIVE-STRING-XYZ\"))\n    syscall(1, 1, live_t, 8)\n    return 0\n}\n";
    let dir = project("unused_data", src);
    let bytes = build(&dir);
    assert!(contains(&bytes, b"LIVE-STRING-XYZ"), "control: the used string must be present");
    assert!(contains(&bytes, b"LIVE-TAB"), "control: the used initialised static must be present");
    assert!(!contains(&bytes, b"DEAD-STRING-XYZ"), "the string of an unused function must be absent");
    assert!(!contains(&bytes, b"DEAD-TAB"), "the initialised static of an unused function must be absent");
    // Segments: text, rodata, data. The dead function's 4096-byte BSS buffer would have added a BSS segment (e_phnum = 4).
    assert_eq!(u16::from_le_bytes([bytes[56], bytes[57]]), 3, "no BSS segment may remain for the dead buffer");
    let o = run(&dir, false);
    assert_eq!(o.stdout, b"LIVE-STRING-XYZLIVE-TAB", "the program must still print what it prints");
}

#[test]
fn fn_reached_only_by_addr_kept() {
    let src = format!(
        "@sys\nstatic table[16]\nfn viaaddr(x: u64) -> u64 {{\n    return x + {LIVE_CONST}\n}}\nfn other(x: u64) -> u64 {{\n    return x + {DEAD_CONST}\n}}\n\
         fn main() -> u64 {{\n    store64(table, &viaaddr)\n    let p = load64(table)\n    let r = call(p, 5)\n    if r == {LIVE_CONST} + 5 {{\n        return 0\n    }}\n    return 1\n}}\n"
    );
    let dir = project("addr_kept", &src);
    let bytes = build(&dir);
    assert!(contains(&bytes, &LIVE_CONST.to_le_bytes()), "a function whose address is taken must be kept");
    assert!(!contains(&bytes, &DEAD_CONST.to_le_bytes()), "an uncalled function whose address is not taken must be dropped");
    for vm in [false, true] {
        let o = run(&dir, vm);
        assert_eq!(o.status.code(), Some(0), "the indirect call must reach the kept function (vm={vm}): {}", out(&o));
    }
}

#[test]
fn math_sqrt_under_1kb() {
    let src = "@sys\nuse math\nfn main() -> u64 {\n    let x: f64 = 2.0\n    let y: f64 = sqrt(x)\n    let w: word = y\n    return (w & 255) as u64\n}\n";
    let dir = project("sqrt", src);
    let bytes = build(&dir);
    assert!(bytes.len() < 1024, "use math + one sqrt must be under 1024 bytes, got {}", bytes.len());
    // sqrt(2.0) = 0x3FF6A09E667F3BCD, low byte 0xCD = 205.
    for vm in [false, true] {
        assert_eq!(run(&dir, vm).status.code(), Some(205), "the result must still be right (vm={vm})");
    }
}

#[test]
fn vm_same_output() {
    let src = format!(
        "@sys\nfn dead() -> u64 {{\n    let s = \"DEAD\"\n    syscall(1, 1, s, 4)\n    return {DEAD_CONST}\n}}\n\
         fn live(x: u64) -> u64 {{\n    return x * 3\n}}\n\
         fn main() -> u64 {{\n    let s = \"hello\\n\"\n    syscall(1, 1, s, len(\"hello\\n\"))\n    return live(14)\n}}\n"
    );
    let dir = project("vm_same", &src);
    let (a, b) = (run(&dir, false), run(&dir, true));
    assert_eq!((a.status.code(), &a.stdout), (Some(42), &b"hello\n".to_vec()), "native: {}", out(&a));
    assert_eq!((b.status.code(), &b.stdout), (a.status.code(), &a.stdout), "both targets must agree: {}", out(&b));
}

#[test]
fn no_dead_code_binary_identical() {
    let live = "fn live(x: u64) -> u64 {\n    return x + 1\n}\n\
                fn main() -> u64 {\n    let s = \"hi\\n\"\n    syscall(1, 1, s, len(\"hi\\n\"))\n    return live(6)\n}\n";
    let dead = "fn dead(a: u64) -> u64 {\n    let s = \"never printed\"\n    return a + 99\n}\n";
    let plain = build(&project("ident_plain", &format!("@sys\n{live}")));
    // The dead function sits in front of the live ones, so every later index shifts before pruning.
    let with_dead = build(&project("ident_dead", &format!("@sys\n{dead}{live}")));
    assert_eq!(plain, with_dead, "a program with an extra dead function must be byte-identical to the one without it");
    assert!(!contains(&with_dead, b"never printed"), "the dead string must be absent");
}

#[test]
fn argv_only_in_dead_code_does_not_cost_the_args_slot() {
    let src = "@sys\nfn dead() -> u64 {\n    return argc()\n}\nfn main() -> u64 {\n    return 0\n}\n";
    let plain = build(&project("args_plain", "@sys\nfn main() -> u64 {\n    return 0\n}\n"));
    let bytes = build(&project("args_dead", src));
    assert_eq!(bytes, plain, "argc() in dead code must not make `_start` save rsp");
}
