//! Stage 2, task 3: containers — `lib/{buf,list,map}.erkin` (erkin-contracts).
//!
//! Containers talk to memory only through `mem_alloc` and `mem_grow`. While the real `lib/mem` (task 2)
//! does not exist yet, the tests run with a fake allocator in the project's own `src/mem.erkin`: a bump allocator
//! over a large `static` buffer, `mem_grow` = new space + copy. Under the directory `use` rule
//! the project file overrides the library one, so the containers' `use mem` finds this file. The fake
//! `mem_free` does nothing (B3: `memmodel` names it).
//!
//! Every program runs on both targets (`x86_64-linux-elf` and `vm`); the exit code, stdout and stderr must be the same
//! and must meet the expectation. The expected values were computed by hand (the reasoning stands next to them);
//! they were not copied from the code's output.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b2kap-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Fake memory: a bump allocator over a zeroed 32 MiB `static` buffer (8-aligned). On overflow it
/// halts with 134, naming itself. `mem_grow` always allocates new space and copies the old one (the old one is abandoned).
const FAKE_MEM: &str = r#"@metal
use io, text

const FAKE_SIZE = 33554432

static fake: [u8; FAKE_SIZE]
static fake_top: u64

pub fn mem_alloc(n: u64) -> *u8 {
    let rounded: u64 = (n + 7) & ~7
    if fake_top + rounded > FAKE_SIZE {
        eprint("fake mem: buffer full\n")
        syscall(231, 134)
    }
    let p: *u8 = &fake[fake_top]
    fake_top = fake_top + rounded
    return p
}

pub fn mem_grow(p: *u8, old_n: u64, new_n: u64) -> *u8 {
    let q: *u8 = mem_alloc(new_n)
    if p != 0 {
        mem_copy(q, p, old_n)
    }
    return q
}

// B3: the containers go through `memmodel`, which refers to `mem_free`; the fake never frees.
pub fn mem_free(p: *u8) -> u64 {
    return 0
}
"#;

/// The `<temporary>/p` project: `src/p.erkin` = `main`, `src/mem.erkin` = fake memory; the containers
/// come from `$ERKIN_HOME/lib` (`packages/erkin-contracts/lib`).
fn project(tag: &str, main: &str) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    std::fs::write(p.join("src/mem.erkin"), FAKE_MEM).unwrap();
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n";
    std::fs::write(p.join("src/config.erkin"), cfg).unwrap();
    p
}

/// `uncle run p with target:<target>`, in the project's parent directory, stdin empty.
fn run_on(p: &Path, target_name: &str) -> Output {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let contracts = std::fs::canonicalize(root.join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", common::packages())
        .env_remove("UNCLE_LIB_DIR")
        .args(["run", "p", "with", &format!("target:{target_name}")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

/// Runs on both targets; the exit codes, stdout and stderr must be the same. Returns the machine code's result.
fn both_targets(tag: &str, main: &str) -> Output {
    let p = project(tag, main);
    let m = run_on(&p, "x86_64-linux-elf");
    let v = run_on(&p, "vm");
    assert_eq!(m.status.code(), v.status.code(), "machine code and vm have different exit codes:\n{}\n---\n{}", out(&m), out(&v));
    assert_eq!(m.stdout, v.stdout, "machine code and vm have different stdout:\n{}\n---\n{}", out(&m), out(&v));
    assert_eq!(m.stderr, v.stderr, "machine code and vm have different stderr:\n{}\n---\n{}", out(&m), out(&v));
    m
}

/// A successful program: exit 0, stderr empty; returns stdout.
fn run_ok(tag: &str, main: &str) -> String {
    let o = both_targets(tag, main);
    assert_eq!(o.status.code(), Some(0), "the program must exit with 0: {}", out(&o));
    assert!(o.stderr.is_empty(), "stderr must be empty: {}", out(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// A program that must halt: exit 134, with the expected stdout and stderr.
fn halts(tag: &str, main: &str, stdout: &str, stderr: &str) {
    let o = both_targets(tag, main);
    assert_eq!(o.status.code(), Some(134), "the program must halt with 134: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), stdout, "stdout before halting");
    assert_eq!(String::from_utf8_lossy(&o.stderr), stderr, "the error message must be written to stderr, naming the function");
}

// ---------------------------------------------------------------- buf

#[test]
fn buf_basic() {
    let s = run_ok(
        "buf",
        r#"@metal
use io, text, buf

fn main() -> u64 {
    let b: *Buf = buf_new()
    print_u64(buf_len(b))
    print("[")
    print(buf_text(b))
    print("] ")
    print_u64(buf_append(b, "hello", 5))
    print(" ")
    print_u64(buf_push(b, ' '))
    print(" ")
    print_u64(buf_append(b, "naïve", len("naïve")))
    print(" ")
    print(buf_text(b))
    print(" ")
    print_u64(buf_clear(b))
    print_u64(buf_len(b))
    print("[")
    print(buf_text(b))
    print("] ")
    // 10 000 bytes, one by one: it grows by doubling, the content and the trailing NUL are kept.
    for i in 0..10000 {
        buf_push(b, ('a' + i % 26) as u8)
    }
    let t: *u8 = buf_text(b)
    let ok: u64 = 1
    for i in 0..10000 {
        if t[i] != 'a' + i % 26 {
            ok = 0
        }
    }
    if t[10000] != 0 {
        ok = 0
    }
    print_u64(ok)
    print(" ")
    print_u64(buf_len(b))
    print(" ")
    print(t + 9997)
    // A big chunk at once: 10 000 + 5000 bytes.
    let chunk: [u8; 5000]
    mem_set(&chunk, 'z', 5000)
    print(" ")
    print_u64(buf_append(b, &chunk, 5000))
    t = buf_text(b)
    print(" ")
    print_u64(str_len(t))
    print(" ")
    print(t + 14998)
    newline()
    return 0
}
"#,
    );
    // Empty buffer: length 0, text "" (with NUL). The appending functions return the new length:
    // "hello" 5, ' ' 6, "naïve" (ï is two bytes → 6) 12. buf_clear returns 0, length 0.
    // 10 000 bytes: byte i is 'a' + i mod 26; 9997 mod 26 = 13 → "nop" (the last three bytes).
    // After appending 5000 'z' it is 15 000; the last two bytes are "zz", str_len up to the NUL is 15 000.
    assert_eq!(s, "0[] 5 6 12 hello naïve 00[] 1 10000 nop 15000 15000 zz\n", "buf results");
}

// ---------------------------------------------------------------- list

#[test]
fn list_basic() {
    let s = run_ok(
        "list",
        r#"@metal
use io, list

fn main() -> u64 {
    let l: *List = list_new()
    print_u64(list_len(l))
    print(" ")
    print_u64(list_push(l, 7))
    print(" ")
    print_u64(list_pop(l))
    print(" ")
    for i in 0..100000 {
        list_push(l, i * 3)
    }
    print_u64(list_len(l))
    let ok: u64 = 1
    for i in 0..100000 {
        if list_get(l, i) != i * 3 {
            ok = 0
        }
    }
    print(" ")
    print_u64(ok)
    print(" ")
    print_u64(list_set(l, 5, 77))
    print_u64(list_get(l, 5))
    print(" ")
    print_u64(list_get(l, 6))
    print(" ")
    print_u64(list_pop(l))
    print(" ")
    print_u64(list_len(l))
    print(" ")
    print_u64(list_get(l, 99998))
    newline()
    return 0
}
"#,
    );
    // Empty list 0; list_push returns the new length (1); list_pop returns the last item (7).
    // 100 000 items i·3; list_set returns 0, then get gives 77; the neighbour 6·3 = 18 is not damaged.
    // pop gives the last item 99 999·3 = 299 997, length 99 999, last item 99 998·3 = 299 994.
    assert_eq!(s, "0 1 7 100000 1 077 18 299997 99999 299994\n", "list results");
}

#[test]
fn list_out_of_bounds_halts() {
    let head = "@metal\nuse io, list\n\nfn main() -> u64 {\n    let l: *List = list_new()\n    list_push(l, 1)\n    list_push(l, 2)\n    list_push(l, 3)\n    print(\"before\\n\")\n";
    // An index equal to the length is out of bounds (0..2 are valid).
    halts(
        "get",
        &format!("{head}    list_get(l, 3)\n    print(\"after\\n\")\n    return 0\n}}\n"),
        "before\n",
        "list_get: index 3 out of bounds (length 3)\n",
    );
    halts(
        "set",
        &format!("{head}    list_set(l, 10, 5)\n    print(\"after\\n\")\n    return 0\n}}\n"),
        "before\n",
        "list_set: index 10 out of bounds (length 3)\n",
    );
    halts(
        "pop",
        &format!("{head}    list_pop(l)\n    list_pop(l)\n    list_pop(l)\n    list_pop(l)\n    print(\"after\\n\")\n    return 0\n}}\n"),
        "before\n",
        "list_pop: list is empty\n",
    );
}

// ---------------------------------------------------------------- map

#[test]
fn map_basic() {
    let s = run_ok(
        "map",
        r#"@metal
use io, text, map

fn main() -> u64 {
    let m: *Map = map_new()
    print_u64(map_len(m))
    print_u64(map_get(m, "none"))
    print_u64(map_has(m, "none"))
    print(" ")
    print_u64(map_set(m, "apple", 5))
    print_u64(map_set(m, "pear", 7))
    print_u64(map_len(m))
    print_u64(map_get(m, "apple"))
    print_u64(map_get(m, "pear"))
    print_u64(map_has(m, "pear"))
    print(" ")
    // Overwriting: not a new key (0), the length does not change.
    print_u64(map_set(m, "apple", 9))
    print_u64(map_len(m))
    print_u64(map_get(m, "apple"))
    print(" ")
    print_u64(map_del(m, "apple"))
    print_u64(map_del(m, "apple"))
    print_u64(map_len(m))
    print_u64(map_has(m, "apple"))
    print_u64(map_get(m, "apple"))
    print(" ")
    // The key is copied: the dictionary is not affected even if the caller's buffer changes later.
    let k: [u8; 8]
    mem_copy(&k, "cherry", 7)
    map_set(m, &k, 3)
    mem_copy(&k, "zzzzzz", 7)
    print_u64(map_get(m, "cherry"))
    print_u64(map_has(m, &k))
    print(map_key_at(m, 1))
    print(" ")
    // The empty key is a valid key; a prefix is a separate key.
    map_set(m, "", 4)
    map_set(m, "cher", 6)
    print_u64(map_get(m, ""))
    print_u64(map_get(m, "cher"))
    print_u64(map_get(m, "cherry"))
    print_u64(map_len(m))
    print("[")
    print(map_key_at(m, 2))
    print("]")
    newline()
    return 0
}
"#,
    );
    // Empty: len 0, get 0, has 0. set returns 1 for a new key; len 2, apple 5, pear 7, has 1.
    // Overwriting returns 0; len 2, apple 9. del returns 1 for an existing key, 0 for a missing one; len 1, has 0, get 0.
        // "cherry" was copied: get 3, "zzzzzz" is absent (0); insertion order pear, cherry → key_at(1) "cherry".
        // "" 4, "cher" 6, "cherry" 3; len 4 (pear, cherry, "", cher); key_at(2) is the empty key.
    assert_eq!(s, "000 112571 029 10100 30cherry 4634[]\n", "map results");
}

#[test]
fn map_growth_order() {
    let s = run_ok(
        "sira",
        r#"@metal
use io, text, map

fn key_for(kb: *u8, i: u64) -> *u8 {
    kb[0] = 'k'
    u64_to_dec(i, kb + 1)
    return kb
}

fn main() -> u64 {
    let m: *Map = map_new()
    let kb: [u8; 24]
    for i in 0..10000 {
        map_set(m, key_for(&kb, i), i)
    }
    print_u64(map_len(m))
    // Delete the multiples of 3: 0, 3, …, 9999 → 3334 keys.
    for i in 0..10000 {
        if i % 3 == 0 {
            map_del(m, key_for(&kb, i))
        }
    }
    print(" ")
    print_u64(map_len(m))
    // Iteration is in insertion order and skips the deleted: 1, 2, 4, 5, 7, …
    let ok: u64 = 1
    let j: u64 = 0
    for i in 0..map_len(m) {
        j = j + 1
        if j % 3 == 0 {
            j = j + 1
        }
        if str_eq(map_key_at(m, i), key_for(&kb, j)) == 0 {
            ok = 0
        }
        if map_get(m, map_key_at(m, i)) != j {
            ok = 0
        }
    }
    print(" ")
    print_u64(ok)
    // Overwriting does not change the order; a key deleted and re-added goes to the end.
    map_set(m, "k1", 55)
    map_set(m, "k0", 66)
    print(" ")
    print(map_key_at(m, 0))
    print(" ")
    print_u64(map_get(m, "k1"))
    print(" ")
    print(map_key_at(m, map_len(m) - 1))
    print(" ")
    print_u64(map_len(m))
    // Every deleted key is absent, every remaining key is present.
    let ok2: u64 = 1
    for i in 1..10000 {
        if map_has(m, key_for(&kb, i)) != (i % 3 != 0) {
            ok2 = 0
        }
    }
    print(" ")
    print_u64(ok2)
    newline()
    return 0
}
"#,
    );
    // 10 000 keys; after deleting the multiples of 3 (3334 of them in 0..9999) 6666 remain.
    // k1 is overwritten (55), the head of the order is still k1; k0 had been deleted, when re-added it goes to the end,
    // length 6667. The remaining keys are exactly those not divisible by 3.
    assert_eq!(s, "10000 6666 1 k1 55 k0 6667 1\n", "map growth and order results");
}

#[test]
fn map_delete_then_lookup() {
    let s = run_ok(
        "mezar",
        r#"@metal
use io, text, map

fn key_for(kb: *u8, c: u8, i: u64) -> *u8 {
    kb[0] = c
    u64_to_dec(i, kb + 1)
    return kb
}

fn main() -> u64 {
    // Fixed key: so the collision layout is the same in every run.
    map_seed_for_test(1, 2)
    let m: *Map = map_new()
    let kb: [u8; 24]
    // Colliding chains in a small table: 6 keys, delete some in between, the rest must be found.
    for i in 0..6 {
        map_set(m, key_for(&kb, 'a', i), i + 100)
    }
    map_del(m, "a1")
    map_del(m, "a3")
    let ok: u64 = 1
    for i in 0..6 {
        let expected: u64 = i + 100
        if i == 1 || i == 3 {
            expected = 0
        }
        if map_get(m, key_for(&kb, 'a', i)) != expected {
            ok = 0
        }
    }
    print_u64(ok)
    // Tombstones accumulate: add-delete 5000 times. Even if the table fills with tombstones the lookup ends and the old
    // keys are found.
    for r in 0..5000 {
        map_set(m, key_for(&kb, 'x', r), r)
        map_del(m, key_for(&kb, 'x', r))
    }
    print(" ")
    print_u64(map_len(m))
    let ok2: u64 = 1
    for i in 0..6 {
        let present: u64 = 1
        if i == 1 || i == 3 {
            present = 0
        }
        if map_has(m, key_for(&kb, 'a', i)) != present {
            ok2 = 0
        }
    }
    for r in 0..5000 {
        if map_has(m, key_for(&kb, 'x', r)) {
            ok2 = 0
        }
    }
    print(" ")
    print_u64(ok2)
    // The deleted one is re-added; the order is a0 a2 a4 a5 a3.
    map_set(m, "a3", 9)
    print(" ")
    for i in 0..map_len(m) {
        print(map_key_at(m, i))
    }
    print(" ")
    print_u64(map_get(m, "a3"))
    newline()
    return 0
}
"#,
    );
    // a1, a3 were deleted: get 0; the others are i + 100. After 5000 add-deletes the length is 4 (a0 a2 a4 a5),
    // no x key remains. When a3 is re-added it goes to the end.
    assert_eq!(s, "1 4 1 a0a2a4a5a3 9\n", "lookup results after deletion");
}

#[test]
fn map_u64_key() {
    let s = run_ok(
        "u64",
        r#"@metal
use io, map

fn main() -> u64 {
    let m: *Map = map_new()
    for i in 0..1000 {
        map_set_u64(m, i * 7, i)
    }
    print_u64(map_len(m))
    let ok: u64 = 1
    for i in 0..1000 {
        if map_get_u64(m, i * 7) != i {
            ok = 0
        }
        if map_has_u64(m, i * 7 + 1) {
            ok = 0
        }
    }
    print(" ")
    print_u64(ok)
    print(" ")
    // 0 is a valid numeric key; the text "0" is a separate key from it.
    print_u64(map_has_u64(m, 0))
    print_u64(map_has(m, "0"))
    map_set(m, "0", 42)
    print_u64(map_get_u64(m, 0))
    print(" ")
    print_u64(map_get(m, "0"))
    print(" ")
    print_u64(map_del_u64(m, 7))
    print_u64(map_del_u64(m, 7))
    print_u64(map_has_u64(m, 7))
    print(" ")
    print_u64(map_len(m))
    // For an entry with a numeric key map_key_at returns the number itself (read with `as u64`).
    print(" ")
    print_u64(map_key_at(m, 1) as u64)
    print(" ")
    print_u64(map_set_u64(m, 0xFFFFFFFFFFFFFFFF, 3))
    print_u64(map_get_u64(m, 0xFFFFFFFFFFFFFFFF))
    newline()
    return 0
}
"#,
    );
    // 1000 numeric keys (0, 7, …, 6993); none is i·7 + 1. 0 is present (1), the text "0" is absent (0);
    // writing 42 to the text "0" does not change the number 0 (its value is 0 = i). del 7: 1 then 0, has 0.
    // Length 1000 − 1 + 1 ("0") = 1000. Order: 0, 7 was deleted → 1. live entry 14.
    // u64::MAX is a new key (1), its value 3.
    assert_eq!(s, "1000 1 100 42 100 1000 14 13\n", "numeric key results");
}

#[test]
fn siphash_vectors() {
    // SOURCE: the expected digests were computed outside this test, once with Python (2026-12-13; the "hello" digest on 2026-12-18 with the same procedure, which first reproduced all the other vectors below).
    // The implementation is the SipHash-c-d definition of the SipHash paper (Aumasson & Bernstein, "SipHash: a fast short-input PRF",
    // 2012, §2); the same code with c=2, d=4 gave the paper's Appendix A vector
    // (key 00..0f, message 00..0e → a129ca6149be45e5) and the reference repository's vectors.h
    // vectors_sip64[0] (empty message → 726fdb47dd0e0e31), then with c=1, d=3:
    //
    //   M = 2**64 - 1; rotl(x, b) = ((x << b) | (x >> (64 - b))) & M
    //   round: v0+=v1; v1=rotl(v1,13)^v0; v0=rotl(v0,32); v2+=v3; v3=rotl(v3,16)^v2;
    //        v0+=v3; v3=rotl(v3,21)^v0; v2+=v1; v1=rotl(v1,17)^v2; v2=rotl(v2,32)
    //   v = [k0^0x736f6d6570736575, k1^0x646f72616e646f6d, k0^0x6c7967656e657261, k1^0x7465646279746573]
    //   for each 8-byte little-endian m: v3^=m; c rounds; v0^=m
    //   last: remaining bytes + zeros + (n & 0xff) in the top byte: v3^=b; c rounds; v0^=b
    //   v2 ^= 0xff; d rounds; digest = v0^v1^v2^v3
    //
    // Key k0 = 0x0706050403020100, k1 = 0x0f0e0d0c0b0a0908 (bytes 00..0f, little-endian).
    let s = run_ok(
        "sip",
        r#"@metal
use io, text, map

const K0 = 0x0706050403020100
const K1 = 0x0f0e0d0c0b0a0908

fn hex(v: u64) -> u64 {
    let b: [u8; 65]
    u64_to_base(v, 16, &b)
    print(&b)
    return print(" ")
}

fn main() -> u64 {
    let message: [u8; 64]
    for i in 0..64 {
        message[i] = i as u8
    }
    hex(siphash13(K0, K1, &message, 0))
    hex(siphash13(K0, K1, &message, 1))
    hex(siphash13(K0, K1, &message, 7))
    hex(siphash13(K0, K1, &message, 8))
    hex(siphash13(K0, K1, &message, 15))
    hex(siphash13(K0, K1, &message, 16))
    hex(siphash13(K0, K1, &message, 63))
    hex(siphash13(K0, K1, "abc", 3))
    hex(siphash13(K0, K1, "hello", 5))
    newline()
    return 0
}
"#,
    );
    assert_eq!(
        s,
        "abac0158050fc4dc c9f49bf37d57ca93 d3927d989bb11140 369095118d299a8e d320d86d2a519956 \
         cc4fdd1a7d908b66 9d199062b7bbb3a8 6fce24e8af8146eb b6be2b8cd61385b7 \n",
        "SipHash-1-3 digests (for bytes(range(n)) with n = 0, 1, 7, 8, 15, 16, 63; \"abc\"; \"hello\")"
    );
}
