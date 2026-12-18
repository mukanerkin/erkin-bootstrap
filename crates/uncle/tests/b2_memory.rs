//! Stage 2, task 2: `region`, `alloc`, `lib/mem` and the `web` / `aerospace` profiles (erkin-contracts).
//!
//! Every program runs on both targets (`x86_64-linux-elf` and `vm`); exit code, stdout and stderr must be
//! identical. The official packages come from the submodule (`ERKIN_HOME`), including `profiles/`.
//! Expected values are worked out by hand next to each test, not copied from the output.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b2mem-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// The config of a test project: `selection` is `profile = web` or `profile = none` plus `contracts = [..]`.
fn config(selection: &str) -> String {
    format!("layer = sys\ntarget = x86_64-linux-elf\n{selection}\n")
}

const REGION: &str = "profile = none\ncontracts = [region, types, while, for]";
const ALLOC: &str = "profile = none\ncontracts = [alloc, types, while, for]";
const REGION_ALLOC: &str = "profile = none\ncontracts = [region, alloc, types, while, for]";

/// The project `<temporary>/p` with the given config selection and `src/p.erkin`.
fn project(tag: &str, selection: &str, main: &str) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    std::fs::write(p.join("src/config.erkin"), config(selection)).unwrap();
    p
}

fn uncle(p: &Path, args: &[&str]) -> Output {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let contracts = std::fs::canonicalize(root.join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", common::packages())
        .env_remove("UNCLE_LIB_DIR")
        .env_remove("UNCLE_PROFILES_DIR")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

fn run_on(p: &Path, target_name: &str) -> Output {
    uncle(p, &["run", "p", "with", &format!("target:{target_name}")])
}

/// Runs on both targets; the exit codes, stdout and stderr must be the same.
fn both_targets(tag: &str, selection: &str, main: &str) -> Output {
    let p = project(tag, selection, main);
    let m = run_on(&p, "x86_64-linux-elf");
    let v = run_on(&p, "vm");
    assert_eq!(m.status.code(), v.status.code(), "machine code and vm have different exit codes:\n{}\n---\n{}", out(&m), out(&v));
    assert_eq!(m.stdout, v.stdout, "machine code and vm have different stdout:\n{}\n---\n{}", out(&m), out(&v));
    assert_eq!(m.stderr, v.stderr, "machine code and vm have different stderr:\n{}\n---\n{}", out(&m), out(&v));
    m
}

/// A successful program: exit 0, stderr empty; returns stdout.
fn run_ok(tag: &str, selection: &str, main: &str) -> String {
    let o = both_targets(tag, selection, main);
    assert_eq!(o.status.code(), Some(0), "the program must exit with 0: {}", out(&o));
    assert!(o.stderr.is_empty(), "stderr must be empty: {}", out(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// A program that must halt with 134, with the expected stdout and stderr.
fn halts(tag: &str, selection: &str, main: &str, stdout: &str, stderr: &str) {
    let o = both_targets(tag, selection, main);
    assert_eq!(o.status.code(), Some(134), "the program must halt with 134: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), stdout, "stdout before halting");
    assert_eq!(String::from_utf8_lossy(&o.stderr), stderr, "the error message must be written to stderr, naming the function");
}

/// The build must give a diagnostic: exit 2, empty stdout. Returns stderr.
fn diagnosed(tag: &str, selection: &str, main: &str, code: &str) -> String {
    let p = project(tag, selection, main);
    let o = uncle(&p, &["compile", "p"]);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
    assert!(!p.join("target/p").exists(), "no output may be written on a diagnostic");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(err.starts_with(&format!("error[{code}]")), "{code} was expected: {err}");
    err
}

#[test]
fn region_basic() {
    // 1 MiB (bigger than a chunk) inside a region: zeroed, writable at both ends. 7 + 9 + 0 = 16.
    let s = run_ok(
        "basic",
        REGION,
        r#"@sys
use io, mem

fn main() -> u64 {
    region {
        let p: *u8 = mem_alloc(1048576)
        p[0] = 7
        p[1048575] = 9
        print_u64(p[0] + p[1048575] + p[524288])
    }
    return 0
}
"#,
    );
    assert_eq!(s, "16");
}

#[test]
fn region_return_closes() {
    // `f` returns from inside nested `if`s of a region. If `return` did not close the region, 3000
    // calls of 1 MiB would pass the vm's 1 GiB mapping limit (and exhaust a real machine's address
    // space); on both targets the loop finishes and prints 7. Natively the kernel hands the freed range
    // out again, so two consecutive calls see the same address (the no-leak measure; the vm's
    // bump-style mapping does not reuse addresses, so that part runs on machine code only).
    let f = r#"@sys
use io, mem

fn f(k: u64) -> u64 {
    region {
        let p: *u8 = mem_alloc(1048576)
        p[0] = 1
        if k > 0 {
            if k > 1 {
                return p as u64
            }
            return p as u64
        }
    }
    return 0
}
"#;
    let s = run_ok("return", REGION, &format!("{f}\nfn main() -> u64 {{\n    for i in 0..3000 {{\n        f(2)\n    }}\n    print_u64(7)\n    return 0\n}}\n"));
    assert_eq!(s, "7");
    let p = project("return-addr", REGION, &format!("{f}\nfn main() -> u64 {{\n    let a: u64 = f(2)\n    let b: u64 = f(1)\n    print_u64(a == b)\n    return 0\n}}\n"));
    let o = run_on(&p, "x86_64-linux-elf");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "1", "the second region must reuse the first one's address: {}", out(&o));
}

#[test]
fn region_nested() {
    // The inner regions open and close inside the outer one; the outer one stays valid and keeps
    // allocating after them. Block `p` holds 5, `r` holds 6: sum 11, then two true flags.
    let s = run_ok(
        "nested",
        REGION,
        r#"@sys
use io, mem

fn main() -> u64 {
    region {
        let p: *u8 = mem_alloc(16)
        p[0] = 5
        let inner1: u64 = 0
        let inner2: u64 = 0
        region {
            let q: *u8 = mem_alloc(16)
            q[0] = 9
            inner1 = q as u64
        }
        region {
            let q2: *u8 = mem_alloc(16)
            inner2 = q2 as u64
        }
        let r: *u8 = mem_alloc(16)
        r[0] = 6
        print_u64(p[0] + r[0])
        print_u64((p as u64) != (r as u64))
        print_u64((inner1 != 0) && (inner2 != 0))
    }
    return 0
}
"#,
    );
    assert_eq!(s, "1111");
    // The inner region's memory goes away at its close: natively the next inner region maps the same address.
    let p = project("nested-addr", REGION, "@sys\nuse io, mem\n\nfn main() -> u64 {\n    let a: u64 = 0\n    let b: u64 = 0\n    region {\n        region {\n            a = mem_alloc(16) as u64\n        }\n        region {\n            b = mem_alloc(16) as u64\n        }\n    }\n    print_u64(a == b)\n    return 0\n}\n");
    let o = run_on(&p, "x86_64-linux-elf");
    assert_eq!(String::from_utf8_lossy(&o.stdout), "1", "{}", out(&o));
}

#[test]
fn region_close_not_innermost_halts() {
    // Closing the outer region while the inner one is open halts by name.
    halts(
        "close-order",
        REGION,
        r#"@sys
use io, mem

fn main() -> u64 {
    let a: u64 = mem_region_open()
    let b: u64 = mem_region_open()
    print_u64(1)
    mem_region_close(a)
    print_u64(2)
    return 0
}
"#,
        "1",
        "mem_region_close: this region is not the innermost one; close the inner region first\n",
    );
}

#[test]
fn region_break_outward_e0045() {
    for (tag, jump) in [("break", "break"), ("continue", "continue")] {
        let src = format!(
            "@sys\nuse mem\n\nfn main() -> u64 {{\n    let i: u64 = 0\n    while i < 3 {{\n        i = i + 1\n        region {{\n            {jump}\n        }}\n    }}\n    return 0\n}}\n"
        );
        let err = diagnosed(&format!("e45-{tag}"), REGION, &src, "E0045");
        assert!(err.contains("region") && err.contains(jump), "the message must name the region and `{jump}`: {err}");
    }
    // A `break` of a loop that is inside the region is fine.
    let s = run_ok(
        "break-inside",
        REGION,
        "@sys\nuse io, mem\n\nfn main() -> u64 {\n    region {\n        let i: u64 = 0\n        while i < 10 {\n            if i == 4 {\n                break\n            }\n            i = i + 1\n        }\n        print_u64(i)\n    }\n    return 0\n}\n",
    );
    assert_eq!(s, "4");
}

#[test]
fn region_goto_out_e0045() {
    let src = "@sys\nuse mem\n\nfn main() -> u64 {\n    region {\n        goto out\n    }\n    label out\n    return 0\n}\n";
    let err = diagnosed("e45-goto", REGION, src, "E0045");
    assert!(err.contains("region") && err.contains("goto"), "the message must name the region and `goto`: {err}");
}

#[test]
fn region_outside_alloc_halts() {
    halts(
        "outside",
        REGION,
        r#"@sys
use io, mem

fn main() -> u64 {
    print_u64(1)
    let p: *u8 = mem_alloc(8)
    print_u64(2)
    return 0
}
"#,
        "1",
        "mem_alloc: no memory model here: allocate inside a `region`, or add the `alloc` contract\n",
    );
}

#[test]
fn alloc_free_reuse() {
    // A freed block comes back for the next request of the same class, zeroed again. A big block
    // (200 000 bytes, its own mapping) can be allocated and freed too. Output: same address 1,
    // zeroed 0.
    let s = run_ok(
        "reuse",
        ALLOC,
        r#"@sys
use io, mem

fn main() -> u64 {
    let p: *u8 = mem_alloc(40)
    p[0] = 255
    p[39] = 255
    let a: u64 = p as u64
    mem_free(p)
    let q: *u8 = mem_alloc(40)
    print_u64((q as u64) == a)
    print_u64(q[0] + q[39])
    let big: *u8 = mem_alloc(200000)
    big[199999] = 3
    print_u64(big[199999])
    mem_free(big)
    mem_free(q)
    return 0
}
"#,
    );
    assert_eq!(s, "103");
}

#[test]
fn alloc_double_free_halts() {
    halts(
        "double-free",
        ALLOC,
        r#"@sys
use io, mem

fn main() -> u64 {
    let p: *u8 = mem_alloc(8)
    mem_free(p)
    print_u64(1)
    mem_free(p)
    print_u64(2)
    return 0
}
"#,
        "1",
        "mem_free: double free\n",
    );
}

#[test]
fn free_region_memory_halts() {
    halts(
        "free-region",
        REGION_ALLOC,
        r#"@sys
use io, mem

fn main() -> u64 {
    region {
        let p: *u8 = mem_alloc(8)
        print_u64(1)
        mem_free(p)
    }
    return 0
}
"#,
        "1",
        "mem_free: this memory belongs to a region; it is released when the region closes\n",
    );
}

#[test]
fn mem_grow_two_models() {
    // Region: the old content is copied to new space (new address). Manual: the old block is given
    // back, so the next request of its size gets it. Sums: 1+2+...+8 = 36 for both.
    let body = |open: &str, close: &str| {
        format!(
            r#"@sys
use io, mem

fn main() -> u64 {{
    {open}
        let p: *u8 = mem_alloc(8)
        for i in 0..8 {{
            p[i] = (i + 1) as u8
        }}
        let q: *u8 = mem_grow(p, 8, 200)
        let s: u64 = 0
        for i in 0..8 {{
            s = s + q[i]
        }}
        print_u64(s)
        print_u64((q as u64) != (p as u64))
        print_u64(q[100])
        let again: *u8 = mem_alloc(8)
        print_u64((again as u64) == (p as u64))
        let z: *u8 = mem_grow(0, 0, 16)
        print_u64(z[0])
    {close}
    return 0
}}
"#
        )
    };
    // Output: sum, "new address", q[100], "again == old address", z[0].
    // In a region the old block stays put: "36" "1" "0" "0" "0".
    assert_eq!(run_ok("grow-region", REGION, &body("region {", "}")), "36100" .to_owned() + "0");
    // Manual: the grow freed `p`'s block, so the next request of its size gets it: "36" "1" "0" "1" "0".
    assert_eq!(run_ok("grow-manual", ALLOC, &body("if 1 == 1 {", "}")), "36101".to_owned() + "0");
}

#[test]
fn profile_web_works() {
    // `profile = web`: region, the loop contracts and the types come from the profile. A buffer and a
    // list live in the region; "hello, world" and 10+20+30 = 60.
    let s = run_ok(
        "web",
        "profile = web",
        r#"@sys
use io, buf, list, mem

fn main() -> u64 {
    region {
        let b: *Buf = buf_new()
        buf_append(b, "hello, ", 7)
        buf_append(b, "world", 5)
        print(buf_text(b))
        let l: *List = list_new()
        list_push(l, 10)
        list_push(l, 20)
        list_push(l, 30)
        let s: u64 = 0
        for i in 0..list_len(l) {
            s = s + list_get(l, i)
        }
        print_u64(s)
    }
    return 0
}
"#,
    );
    assert_eq!(s, "hello, world60");
}

#[test]
fn profile_aerospace_rejects() {
    // `aerospace` forbids `heap`; `region` provides it: E0074 naming the profile and the contract.
    let err = diagnosed(
        "aero",
        "profile = aerospace\ncontracts = [region]",
        "@sys\nfn main() -> u64 {\n    return 0\n}\n",
        "E0074",
    );
    assert!(err.contains("aerospace") && err.contains("region") && err.contains("heap"), "the message must name profile, contract and capability: {err}");
    // Without the heap contract the profile builds and runs.
    let s = run_ok("aero-ok", "profile = aerospace", "@sys\nuse io\n\nfn main() -> u64 {\n    print_u64(42)\n    return 0\n}\n");
    assert_eq!(s, "42");
}

#[test]
fn vm_memory_error_e0067() {
    // A pointer kept past the region's close: the vm `munmap`ped the chunk, so reading it is E0067.
    let p = project(
        "stale",
        REGION,
        r#"@sys
use io, mem

fn leak() -> u64 {
    region {
        let p: *u8 = mem_alloc(8)
        p[0] = 1
        return p as u64
    }
    return 0
}

fn main() -> u64 {
    let q: *u8 = leak() as *u8
    print_u64(q[0])
    return 0
}
"#,
    );
    let o = run_on(&p, "vm");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(err.starts_with("error[E0067]"), "E0067 was expected on the vm: {}", out(&o));
    assert!(err.contains("invalid memory access") && err.contains("1-byte read"), "the message must describe the access: {err}");
}

// ---------------------------------------------------------------- containers on the real memory

#[test]
fn containers_with_real_mem() {
    // Task 3's containers on the real `lib/mem` (no fake allocator) under `profile = web`. Expected,
    // by hand: the list holds 0, 3, 6, … 297 (100 items, so it doubled from 8 to 128): the sum is
    // 3 * (0 + … + 99) = 3 * 4950 = 14850. The buffer holds "ab" repeated 100 times: 200 bytes.
    // The map takes keys "k0".."k49" with value 10 * i; k7 reads 70, the length is 50, and the first
    // key in insertion order is "k0". A second region does the same and returns the map length,
    // proving that a closed region's memory can be taken again.
    let s = run_ok(
        "real-containers",
        "profile = web",
        r#"@sys
use io, text, mem, buf, list, map

fn fill() -> u64 {
    region {
        let l: *List = list_new()
        let b: *Buf = buf_new()
        let m: *Map = map_new()
        let key: [u8; 8]
        for i in 0..100 {
            list_push(l, i * 3)
            buf_append(b, "ab", 2)
        }
        let sum: u64 = 0
        for i in 0..list_len(l) {
            sum = sum + list_get(l, i)
        }
        for i in 0..50 {
            key[0] = 'k'
            let n: u64 = u64_to_dec(i, &key[1])
            map_set(m, &key, i * 10)
        }
        print_u64(sum)
        print(" ")
        print_u64(buf_len(b))
        print(" ")
        print_u64(map_get(m, "k7"))
        print(" ")
        print_u64(map_len(m))
        print(" ")
        print(map_key_at(m, 0))
        print("\n")
        return map_len(m)
    }
    return 0
}

fn main() -> u64 {
    let a: u64 = fill()
    let b: u64 = fill()
    print_u64(a + b)
    print("\n")
    return 0
}
"#,
    );
    assert_eq!(s, "14850 200 70 50 k0\n14850 200 70 50 k0\n100\n");
}

#[test]
fn containers_without_memory_model() {
    // No `region`, no `alloc`: the containers have no memory to take. The first `list_new` reaches
    // `mem_alloc`, which stops by name instead of returning garbage.
    halts(
        "no-model",
        "profile = none\ncontracts = [types, while, for]",
        r#"@sys
use io, list

fn main() -> u64 {
    print_u64(1)
    let l: *List = list_new()
    print_u64(2)
    return 0
}
"#,
        "1",
        "mem_alloc: no memory model here: allocate inside a `region`, or add the `alloc` contract\n",
    );
}
