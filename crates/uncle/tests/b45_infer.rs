//! Step 4.5, task 4: written types are obeyed, missing ones are inferred (design `b45-core-consolidation.md` §1.5).
//!
//! `@metal`: everything unannotated is `word` (raw, unchecked); written types are checked. `@sys` and above: local
//! variables and function results are inferred, parameters stay written, `word` may be written to opt a name out of
//! width checks. Programs that run do so on both targets, which must agree.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b45infer-{}-{}-{}", std::process::id(), n, tag));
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


/// FNV-1a 64 of the file. The expected digests were measured on the binary of commit `d52511b` (before types were
/// always on), building the same program with `contracts = []`.
fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3))
}

fn built(dir: &Path) -> Vec<u8> {
    let to = dir.join("out");
    let o = uncle(&["compile", dir.to_str().unwrap(), &format!("to:{}", to.display()), "as:prog"]);
    assert!(o.status.success() && o.stderr.is_empty(), "compile failed:\n{}", out(&o));
    std::fs::read(to.join("prog")).unwrap()
}

/// The preamble of every program: `emit(v)` prints one 8-byte word.
const EMIT: &str = "static buf[16]\n\nfn emit(v: word) -> u64 {\n    store64(buf, v)\n    syscall(1, 1, buf, 8)\n    return 0\n}\n\n";

/// The same helper with no type written anywhere: the program the pre-4.5 compiler accepted.
const EMIT_UNTYPED: &str = "static buf[16]\n\nfn emit(v) {\n    store64(buf, v)\n    syscall(1, 1, buf, 8)\n    return 0\n}\n\n";

fn metal(rest: &str) -> String {
    format!("@metal\n{EMIT_UNTYPED}{rest}")
}

fn sys(rest: &str) -> String {
    format!("@sys\n{EMIT}{rest}")
}

/// The build must fail with E0045 and the message must contain every one of `needles`.
fn rejected(tag: &str, layer: &str, src: &str, needles: &[&str]) -> String {
    let d = project(tag, layer, "[]", src);
    let err = diagnosed(&d, "E0045");
    for n in needles {
        assert!(err.contains(n), "the message must contain `{n}`: {err}");
    }
    err
}

// ---- @metal: unannotated is word ----

/// Mixes widths the way untyped code does: a byte, a signed syscall result, a shift of a byte, a literal used as
/// a counter that later receives a signed value.
const METAL_MIXED: &str = "fn main() {\n    store8(buf, 0xFF)\n    let a = load8(buf)\n    let pid = syscall(1, 1, buf, 0)\n    let x = 0\n    x = pid\n    let y = a << 12\n    let z = 0 - 1\n    emit(y)\n    emit(z)\n    emit(x == pid)\n    return 0\n}\n";

#[test]
fn metal_untyped_is_word() {
    let d = project("metal_word", "metal", "[]", &metal(METAL_MIXED));
    let o = both(&d);
    // 0xFF << 12 is not truncated to a byte; 0 - 1 is all ones; x took pid unchanged.
    assert_eq!(words(&o), vec![0xFF000, u64::MAX, 1]);
    // Byte-identical to what the pre-4.5 compiler produced for the same text (measured on `d52511b`).
    let bytes = built(&project("metal_word_bin", "metal", "[]", &metal(METAL_MIXED)));
    assert_eq!((bytes.len(), fnv(&bytes)), METAL_MIXED_DIGEST, "the unannotated @metal binary must not change");
}

// Re-measured in Step 4.6 task 1 (the operand cache changed the machine code on purpose); before: (624, 0x413203e93a9a84aa).
const METAL_MIXED_DIGEST: (usize, u64) = (400, 16103478354635119172); // Step 4.6 task 2 (register arguments); was (403, 7575320646075600751)

#[test]
fn metal_annotated_is_checked() {
    // A written type is obeyed in @metal: the literal range, and narrowing between written types.
    rejected("metal_lit", "metal", &metal("fn main() {\n    let x: u8 = 300\n    return x\n}\n"), &["300", "u8"]);
    rejected(
        "metal_narrow",
        "metal",
        &metal("fn main() {\n    let a: u32 = 5\n    let b: u8 = a\n    return b\n}\n"),
        &["u32", "u8", "as u8"],
    );
    // Unannotated values go into a written type (truncated), as before.
    let d = project("metal_trunc", "metal", "[]", &metal("fn main() {\n    let w = 0x1FF\n    let b: u8 = w\n    emit(b)\n    return 0\n}\n"));
    assert_eq!(words(&both(&d)), vec![0xFF]);
}

// ---- @sys: results ----

#[test]
fn sys_main_without_result_type() {
    let d = project("main_none", "sys", "[]", &sys("fn main() {\n    emit(41 + 1)\n}\n"));
    let o = both(&d);
    assert_eq!(words(&o), vec![42]);
    // A result inferred from a literal return: `u64`, the exit code is the value.
    let d = project("main_ret", "sys", "[]", &sys("fn main() {\n    return 7\n}\n"));
    assert_eq!(both(&d).status.code(), Some(7));
}

#[test]
fn sys_result_inferred_from_returns() {
    let src = sys(
        "fn add(a: u32, b: u32) {\n    return a + b\n}\n\nfn pick(n: u64) {\n    if n == 0 {\n        return 5\n    }\n    return n\n}\n\nfn main() {\n    let r = add(4000000000, 1000000000)\n    emit(r)\n    let wide: u64 = add(1, 2)\n    emit(wide)\n    emit(pick(0))\n    emit(pick(9))\n    return 0\n}\n",
    );
    // u32 wraps: 5 000 000 000 mod 2^32 = 705 032 704.
    let d = project("res_ok", "sys", "[]", &src);
    assert_eq!(words(&both(&d)), vec![705_032_704, 3, 5, 9]);
    // The inferred result type is the type callers see: u32 does not go into a u8.
    let bad = sys("fn add(a: u32, b: u32) {\n    return a + b\n}\n\nfn main() {\n    let small: u8 = add(1, 2)\n    return 0\n}\n");
    rejected("res_u32", "sys", &bad, &["u32", "u8"]);
    // Two returns that cannot be one type: both are named.
    let mixed = sys("fn f(a: u64, b: i64) {\n    if a == 0 {\n        return a\n    }\n    return b\n}\n\nfn main() {\n    return f(1, 2)\n}\n");
    rejected("res_mixed", "sys", &mixed, &["u64", "i64", "`-> "]);
    // A narrower return after a wider one widens (no value is lost).
    let widen = sys("fn g(a: u32, b: u64) {\n    if a == 0 {\n        return a\n    }\n    return b\n}\n\nfn main() {\n    let r: u64 = g(1, 1 << 40)\n    emit(r)\n    return 0\n}\n");
    assert_eq!(words(&both(&project("res_widen", "sys", "[]", &widen))), vec![1 << 40]);
    // A written result type is still obeyed.
    let written = sys("fn h(a: u32) -> u8 {\n    return a\n}\n\nfn main() {\n    return 0\n}\n");
    rejected("res_written", "sys", &written, &["u32", "u8"]);
}

#[test]
fn sys_result_of_recursion_needs_a_first_return() {
    // The first `return` is a literal: u64, and the recursive call sees it.
    let ok = sys("fn fact(n: u64) {\n    if n < 2 {\n        return 1\n    }\n    return n * fact(n - 1)\n}\n\nfn main() {\n    emit(fact(5))\n    return 0\n}\n");
    assert_eq!(words(&both(&project("rec_ok", "sys", "[]", &ok))), vec![120]);
    // A call to itself before any `return`: cannot be decided, an annotation is suggested.
    let bad = sys("fn loop_(n: u64) {\n    let r = loop_(n - 1)\n    return r\n}\n\nfn main() {\n    return 0\n}\n");
    rejected("rec_bad", "sys", &bad, &["loop_", "-> "]);
}

// ---- @sys: locals ----

#[test]
fn sys_local_inferred_from_use() {
    // `let i = 0` compared with a u64 is u64: `i - 1` wraps at 64 bits and the value does not go into a u32.
    let ok = sys("fn main() {\n    let n: u64 = 3\n    let i = 0\n    let sum = 0\n    while i < n {\n        sum = sum + i\n        i = i + 1\n    }\n    emit(sum)\n    emit(i - 4)\n    return 0\n}\n");
    assert_eq!(words(&both(&project("use_u64", "sys", "[]", &ok))), vec![3, u64::MAX]);
    let narrow = sys("fn main() {\n    let n: u64 = 3\n    let i = 0\n    if i < n {\n        let k: u32 = i\n    }\n    return 0\n}\n");
    rejected("use_u64_narrow", "sys", &narrow, &["u64", "u32"]);
    // Compared with a signed type it is that type (it used to be a "cannot be unified" error): i - 5 is negative.
    let signed = sys("fn main() {\n    let n: i32 = 0 - 3\n    let i = 0\n    while i > n {\n        i = i - 1\n    }\n    let k: i32 = i\n    emit(k)\n    return 0\n}\n");
    assert_eq!(words(&both(&project("use_i32", "sys", "[]", &signed))), vec![(-3i64) as u64]);
    // Assigned a signed value: the name is signed.
    let assigned = sys("fn main() {\n    let m: i64 = 0 - 9\n    let x = 0\n    x = m\n    emit(x)\n    let bad: u64 = x\n    return 0\n}\n");
    rejected("use_assign", "sys", &assigned, &["i64", "u64"]);
    // A literal compared with a narrow unsigned type keeps the old u64 (no change of meaning for old programs).
    let keep = sys("fn main() {\n    let b: u8 = 200\n    let s = 0\n    s = s + b\n    s = s + b\n    emit(s)\n    return 0\n}\n");
    assert_eq!(words(&both(&project("use_keeps_u64", "sys", "[]", &keep))), vec![400]);
    // A value that is not a literal takes its own type.
    let own = sys("fn main() {\n    let a: u16 = 65535\n    let b = a\n    b = b + 1\n    emit(b)\n    return 0\n}\n");
    assert_eq!(words(&both(&project("use_own", "sys", "[]", &own))), vec![0]);
}

#[test]
fn sys_local_undecidable_is_diagnostic() {
    // Used with a u64 and with an i32: no single type, both are named and an annotation is suggested.
    let both_ = sys("fn main() {\n    let a: u64 = 1\n    let b: i32 = 2\n    let i = 0\n    if i < a {\n        i = 1\n    }\n    if i < b {\n        i = 2\n    }\n    return 0\n}\n");
    rejected("undec_conflict", "sys", &both_, &["`i`", "u64", "i32", "let i: "]);
    // A negative literal with nothing to say what it is.
    let neg = sys("fn main() {\n    let x = -1\n    return 0\n}\n");
    rejected("undec_neg", "sys", &neg, &["`x`", "-1", "let x: "]);
    // The same name, written, is fine.
    let ok = sys("fn main() {\n    let x: i64 = -1\n    emit(x)\n    return 0\n}\n");
    assert_eq!(words(&both(&project("undec_ok", "sys", "[]", &ok))), vec![u64::MAX]);
}

#[test]
fn sys_params_still_required() {
    rejected("param", "sys", &sys("fn f(a) -> u64 {\n    return a\n}\n\nfn main() {\n    return 0\n}\n"), &["parameter `a`", "must be written"]);
    rejected("param_no_result", "sys", &sys("fn f(a) {\n    return 1\n}\n\nfn main() {\n    return 0\n}\n"), &["parameter `a`", "must be written"]);
    // A struct field without a type is a parse error of the declaration.
    let d = project("field", "sys", "[]", &sys("struct P {\n    x\n}\n\nfn main() {\n    return 0\n}\n"));
    let o = uncle(&["compile", d.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    assert!(o.stdout.is_empty());
}

#[test]
fn sys_explicit_word_opts_out() {
    // u32 + i64 is a width error; through a `word` name it is not.
    rejected("word_off", "sys", &sys("fn main() {\n    let a: u64 = 1\n    let b: i64 = 2\n    let r = a + b\n    return 0\n}\n"), &["u64", "i64"]);
    let ok = sys("fn main() {\n    let a: u64 = 4000000000\n    let b: i64 = 0 - 1\n    let w: word = 0\n    let r = w + a + b\n    emit(r)\n    return 0\n}\n");
    assert_eq!(words(&both(&project("word_on", "sys", "[]", &ok))), vec![3_999_999_999]);
    // word does not come back into a narrower name without `as` (it is @sys).
    rejected("word_back", "sys", &sys("fn main() {\n    let w: word = 5\n    let n: u8 = w\n    return 0\n}\n"), &["word", "u8", "as u8"]);
}

#[test]
fn sys_negative_first_return_hints_the_result_type() {
    // `return -1` first: the result type is inferred from a literal, so it is u64 and `-1` does not fit. The message
    // must say how to fix it (carried over from the Task 4 review).
    let src = sys("fn pick(n: u64) {\n    if n == 0 {\n        return -1\n    }\n    return 3\n}\n\nfn main() {\n    return pick(1)\n}\n");
    rejected("res_neg_hint", "sys", &src, &["`-1`", "does not fit", "u64", "write the result type, e.g. `-> i64`"]);
    // The same literal in an ordinary typed context keeps the plain message: no result-type hint there.
    let plain = sys("fn pick(n: u64) {\n    let x: u64 = -1\n    return 3\n}\n\nfn main() {\n    return pick(1)\n}\n");
    let err = diagnosed(&project("res_neg_plain", "sys", "[]", &plain), "E0045");
    assert!(err.contains("does not fit") && !err.contains("-> i64"), "no hint outside a first return: {err}");
}
