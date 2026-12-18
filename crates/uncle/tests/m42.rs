//! M4-2 blind test suite: the integer rules of the `types` contract, derived only from the specification
//! (`docs/superpowers/plans/m4-2/00-shared.md`, "Type rules" and "Diagnostics").
//! Written without seeing the contract; next to each expected value stands the hand-made calculation.
//!
//! There are two layouts:
//! - `tests/m42/<project>/`: programs with many checks. `cases/<name>.erkin` is copied to the project's entry
//!   and run; if the program returns 0 all checks hold, if it returns n the n-th check failed.
//! - Inline sources: single-value and diagnostic tests run in a temporary project `p`
//!   (position checks look at `p.erkin:line:column`).
//!
//! Diagnostic positions come from the node positions of the core: a binary node is the start of the left operand,
//! a unary `-` is the sign itself, a `param` node is the position of the function (the `fn` word).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Root of the repository (`crates/uncle` is two levels up).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps the directories of two tests that pick the same label apart.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m42-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("contracts/ must exist at the repo root")
}

/// The install directory is the repo's `contracts/`; the user directory is an empty temporary directory.
fn uncle(home: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"));
    c.env("UNCLE_CONTRACTS_DIR", contracts_dir()).env("ERKIN_HOME", home);
    c
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn command(sub: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    uncle(&home).arg(sub).arg(dir).output().unwrap()
}

/// Copies project `tests/m42/<name>` (except cache/target) to a temporary directory.
fn copy_project(name: &str) -> PathBuf {
    fn rec(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let name = e.file_name();
            if name == "cache" || name == "target" {
                continue;
            }
            let (f, t) = (e.path(), to.join(&name));
            if f.is_dir() { rec(&f, &t) } else { std::fs::copy(&f, &t).map(|_| ()).unwrap() }
        }
    }
    let to = temp_dir(name).join(name);
    rec(&root().join("tests/m42").join(name), &to);
    to
}

/// Copies the project and puts `cases/<case>.erkin` in place of the entry.
fn case(project: &str, name: &str) -> PathBuf {
    let dir = copy_project(project);
    let source = std::fs::read_to_string(dir.join(format!("cases/{name}.erkin"))).unwrap();
    std::fs::write(dir.join(format!("src/{project}.erkin")), source).unwrap();
    dir
}

/// Makes the `contracts = [...]` line of the copy's config `list`.
fn set_list(dir: &Path, list: &str) {
    let cfg_path = dir.join("src/config.erkin");
    let cfg = std::fs::read_to_string(&cfg_path).unwrap();
    let new_project: Vec<String> = cfg
        .lines()
        .map(|l| if l.starts_with("contracts") { format!("contracts = {list}") } else { l.to_string() })
        .collect();
    std::fs::write(&cfg_path, new_project.join("\n") + "\n").unwrap();
}

/// Temporary project `p`: config layer `layer`, contracts `list`, entry `source`.
fn new_project(layer: &str, list: &str, source: &str) -> PathBuf {
    let dir = temp_dir("p").join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("src/config.erkin"),
        format!("layer = {layer}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = {list}\n"),
    )
    .unwrap();
    std::fs::write(dir.join("src/p.erkin"), source).unwrap();
    dir
}

/// `uncle run`: the exit must be `expected` and stderr must stay empty (the exit code of a diagnostic is 2 too;
/// without the stderr check a test expecting 2 would pass by accident on a diagnostic).
fn runs(dir: &Path, expected: i32, reason: &str) {
    let o = command("run", dir);
    assert!(o.stderr.is_empty(), "there must be no diagnostic ({reason}): {}", out(&o));
    assert_eq!(o.status.code(), Some(expected), "{reason}: {}", out(&o));
}

/// Runs an inline source with `types`.
fn typed_runs(layer: &str, source: &str, expected: i32, reason: &str) {
    runs(&new_project(layer, "[types]", source), expected, reason);
}

/// A case with many checks: it must return 0; any other value is the number of the check that failed.
fn case_passes(project: &str, name: &str) {
    let o = command("run", &case(project, name));
    assert!(o.stderr.is_empty(), "{project}/{name}: there must be no diagnostic: {}", out(&o));
    assert_eq!(o.status.code(), Some(0), "{project}/{name}: the exit code is the number of the failed check: {}", out(&o));
}

/// A diagnostic is expected: exit 2, empty stdout, no output file written; returns stderr.
fn expect_diag(o: &Output, dir: &Path) -> String {
    assert_eq!(o.status.code(), Some(2), "the diagnostic exit code must be 2: {}", out(o));
    assert!(o.stdout.is_empty(), "stdout must be empty: {}", out(o));
    assert!(!dir.join("target").exists(), "no output must be written on a diagnostic");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// `check` with `types`: the contract's own diagnostic (E0045, `types` in the message) is expected. The position
/// must be `p.erkin:<position>` and the message must contain all of `parts`.
fn rejects(layer: &str, source: &str, position: &str, parts: &[&str]) -> String {
    let dir = new_project(layer, "[types]", source);
    let e = expect_diag(&command("check", &dir), &dir);
    assert!(e.contains("E0045") && e.contains("types"), "the E0045 diagnostic of the `types` contract: {e}");
    // The position matches exactly: when looking for "2:1", "2:18" is not accepted.
    assert!(e.contains(&format!("p.erkin:{position}\n")), "the position must be {position}: {e}");
    for p in parts {
        assert!(e.contains(p), "the message must contain `{p}`: {e}");
    }
    e
}

// ───────────────────────── Sarma ─────────────────────────

#[test]
fn wrap_project_entry() {
    // x: u8 = 0 − 1 → 255; y: i8 = 127 + 1 → −128 is verified, 255 is returned.
    runs(&copy_project("wrap"), 255, "u8 0 − 1 = 255 must hold (1 if the i8 check fails)");
}

#[test]
fn wrap_u8() {
    case_passes("wrap", "u8");
}

#[test]
fn wrap_u16() {
    case_passes("wrap", "u16");
}

#[test]
fn wrap_u32() {
    case_passes("wrap", "u32");
}

#[test]
fn wrap_i8() {
    case_passes("wrap", "i8");
}

#[test]
fn wrap_i16() {
    case_passes("wrap", "i16");
}

#[test]
fn wrap_i32() {
    case_passes("wrap", "i32");
}

#[test]
fn wrap_64_bit_untouched() {
    case_passes("wrap", "wide");
}

#[test]
fn wrap_in_assignment_canonical() {
    // Focus of the review 1: `x = x - 1` is 255 in u8, `y = y + 1` is −128 in i8 (as u8 → 0x80 = 128).
    let source = "@metal\nfn main() {\n    let x: u8 = 0\n    x = x - 1\n    let y: i8 = 127\n    y = y + 1\n    if x != 255 { return 1 }\n    return y as u8\n}\n";
    typed_runs("metal", source, 128, "y = 127 + 1 → −128; as u8 → 128");
}

// ───────────────────────── Signed ─────────────────────────

#[test]
fn signed_project_entry() {
    // `a > b` is false (−1 > 1), −7 / 2 = −3 → as u8 = 0xFD = 253.
    runs(&copy_project("signed"), 253, "−7 / 2 = −3; as u8 → 253");
}

#[test]
fn signed_comparison_i8() {
    case_passes("signed", "cmp_i8");
}

#[test]
fn signed_comparison_i32() {
    case_passes("signed", "cmp_i32");
}

#[test]
fn signed_comparison_i64() {
    case_passes("signed", "cmp_i64");
}

#[test]
fn signed_division_i8() {
    case_passes("signed", "div_i8");
}

#[test]
fn signed_division_i32() {
    case_passes("signed", "div_i32");
}

#[test]
fn signed_division_i64() {
    case_passes("signed", "div_i64");
}

#[test]
fn unsigned_division_udiv() {
    case_passes("signed", "div_unsigned");
}

#[test]
fn signed_right_shift_sar() {
    case_passes("signed", "shift_right");
}

#[test]
fn signed_minus_seven_divided_by_two() {
    // Focus of the review 2: −7 / 2 = −3 (0xFD = 253), −7 % 2 = −1 (0xFF = 255); 253 + 255 = 508 → & 255 = 252.
    let source = "@metal\nfn main() {\n    let a: i32 = -7\n    let q = a / 2\n    let r = a % 2\n    return (q as u8) + (r as u8)\n}\n";
    typed_runs("metal", source, 252, "(−3 as u8) + (−1 as u8) = 253 + 255 = 508 → u8'de 252");
}

// ───────────────────────── Shift mask ─────────────────────────

#[test]
fn shift_mask_u32_thirty_three() {
    // 33 & 31 = 1 → 1 << 1 = 2 (maskesiz olsa 1 << 33 = 2^33 → & 0xFFFFFFFF = 0).
    typed_runs("metal", "@metal\nfn main() {\n    let x: u32 = 1\n    return x << 33\n}\n", 2, "u32 1 << 33 → 2");
}

#[test]
fn shift_mask_u32_thirty_two() {
    // 32 & 31 = 0 → 1 (maskesiz olsa 2^32 → & 0xFFFFFFFF = 0).
    typed_runs("metal", "@metal\nfn main() {\n    let x: u32 = 1\n    return x << 32\n}\n", 1, "u32 1 << 32 → 1");
}

#[test]
fn shift_mask_u8_nine() {
    // 9 & 7 = 1 → 2 (maskesiz olsa 0x200 → & 0xFF = 0).
    typed_runs("metal", "@metal\nfn main() {\n    let y: u8 = 1\n    return y << 9\n}\n", 2, "u8 1 << 9 → 2");
}

#[test]
fn shift_mask_u16_seventeen() {
    // 17 & 15 = 1 → 2 (maskesiz olsa 0x20000 → & 0xFFFF = 0).
    typed_runs("metal", "@metal\nfn main() {\n    let y: u16 = 1\n    return y << 17\n}\n", 2, "u16 1 << 17 → 2");
}

#[test]
fn shift_mask_right_u8() {
    // 9 & 7 = 1 → 128 >> 1 = 64 (maskesiz olsa 128 >> 9 = 0).
    typed_runs("metal", "@metal\nfn main() {\n    let y: u8 = 128\n    return y >> 9\n}\n", 64, "u8 128 >> 9 → 64");
}

#[test]
fn shift_mask_right_i8() {
    // 9 & 7 = 1 → sar(−128, 1) = −64 → as u8 = 0xC0 = 192 (maskesiz olsa sar(−128, 9) = −1 → 255).
    typed_runs("metal", "@metal\nfn main() {\n    let y: i8 = -128\n    return (y >> 9) as u8\n}\n", 192, "i8 −128 >> 9 → −64 → 192");
}

#[test]
fn shift_u64_core_mask() {
    // No mask is written for u64; the core masks by 64: 65 & 63 = 1 → 2.
    typed_runs("metal", "@metal\nfn main() {\n    let y: u64 = 1\n    return y << 65\n}\n", 2, "u64 1 << 65 → 2");
}

// ───────────────────────── as ─────────────────────────

#[test]
fn as_table() {
    runs(&copy_project("conversion"), 0, "the `as` table: the exit code is the number of the failed row");
}

#[test]
fn as_in_sys_word_conversion() {
    // There is no layer limit for `as`: in @sys word 300 → u8 = 300 & 0xFF = 44; u8 → u64 is implicit.
    let source = "@sys\nfn main() -> u64 {\n    let w: word = 300\n    return w as u8\n}\n";
    typed_runs("sys", source, 44, "word 300 as u8 → 44");
}

#[test]
fn as_upper_stacked_from_left() {
    // `-x as u32` = `(-x) as u32`: x: i8 = 1 → −1 → as u32 = 0xFFFFFFFF; >> 24 → 255.
    let source = "@metal\nfn main() {\n    let x: i8 = 1\n    let y = -x as u32\n    return y >> 24\n}\n";
    typed_runs("metal", source, 255, "(−1 as u32) >> 24 = 255");
}

// ───────────────────────── Implicit conversion: the allowed ones ─────────────────────────

#[test]
fn implicit_unsigned_widening() {
    // u8 → u32: 200 + 200 = 400 does not overflow in u32 (it would be 144 if it stayed u8); 400 >> 4 = 25.
    let source = "@metal\nfn main() {\n    let a: u8 = 200\n    let b: u32 = a\n    let c: u32 = b + b\n    return c >> 4\n}\n";
    typed_runs("metal", source, 25, "u8 → u32; 400 >> 4 = 25");
}

#[test]
fn implicit_signed_widening() {
    // i8 → i64: −5 · 100 = −500 stays in i64; sar(−500, 8) = −2 → as u8 = 254 (if it stayed i8, −500 → 12, 12 >> 8 = 0).
    let source = "@metal\nfn main() {\n    let a: i8 = -5\n    let b: i64 = a\n    let c: i64 = b * 100\n    return (c >> 8) as u8\n}\n";
    typed_runs("metal", source, 254, "i8 → i64; (−500 >> 8) as u8 = 254");
}

#[test]
fn implicit_from_unsigned_wide_to_signed() {
    // u8 → i16: 255 is 255 in i16; 255 − 256 = −1 → as u8 = 255. Then the sign check: −1 < 0.
    let source = "@metal\nfn main() {\n    let a: u8 = 255\n    let b: i16 = a\n    let c: i16 = b - 256\n    if c >= 0 { return 1 }\n    return c as u8\n}\n";
    typed_runs("metal", source, 255, "u8 → i16; 255 − 256 = −1 → 255");
}

#[test]
fn implicit_every_type_to_word() {
    // i8 → word: −1 is canonically all ones; word >> logical: 0xFF…FF >> 56 = 255.
    let source = "@metal\nfn main() {\n    let a: i8 = -1\n    let w: word = a\n    return w >> 56\n}\n";
    typed_runs("metal", source, 255, "i8 → word; >> 56 = 255");
}

#[test]
fn implicit_in_metal_word_typed() {
    // In @metal word → u8 is implicit: 7 (a value that fits; the meaning of one that does not is not in the specification).
    let source = "@metal\nfn main() {\n    let w: word = 7\n    let u: u8 = w\n    return u\n}\n";
    typed_runs("metal", source, 7, "@metal word → u8 = 7");
}

#[test]
fn implicit_binary_wide_to_type_promoted() {
    // u8 + u32 → u32: 255 + 1 = 256 does not wrap; 256 >> 8 = 1 (0 if they combined in u8).
    let source = "@metal\nfn main() {\n    let a: u8 = 255\n    let b: u32 = 1\n    let c = a + b\n    return c >> 8\n}\n";
    typed_runs("metal", source, 1, "u8 + u32 = u32 256; >> 8 = 1");
}

#[test]
fn implicit_binary_signed_wide() {
    // i8 + i32 → i32: −128 + −1 = −129; sar(−129, 8) = −1 → as u8 = 255 (i8'de sarsa 127 >> 8 = 0).
    let source = "@metal\nfn main() {\n    let a: i8 = -128\n    let b: i32 = -1\n    let c = a + b\n    return (c >> 8) as u8\n}\n";
    typed_runs("metal", source, 255, "i8 + i32 = i32 −129; (>> 8) as u8 = 255");
}

#[test]
fn implicit_binary_unsigned_signed() {
    // u8 + i16 → i16: 200 + (−300) = −100 → as u8 = 156.
    let source = "@metal\nfn main() {\n    let a: u8 = 200\n    let b: i16 = -300\n    let c = a + b\n    return c as u8\n}\n";
    typed_runs("metal", source, 156, "u8 + i16 = i16 −100; as u8 = 156");
}

#[test]
fn implicit_in_metal_word_other_to_type_adapts() {
    // @metal'de word + u8 → u8: 255 + 1 = 256 → & 0xFF = 0; 0 >> 8 = 0 (word kalsa 256 >> 8 = 1).
    let source = "@metal\nfn main() {\n    let w: word = 255\n    let b: u8 = 1\n    let c = w + b\n    return (c >> 8) + 3\n}\n";
    typed_runs("metal", source, 3, "@metal word + u8 = u8 0; 0 + 3 = 3");
}

#[test]
fn implicit_untyped_let_of_expression_type() {
    // `let b = a` → u8; b + 100 = 300 → & 0xFF = 44.
    let source = "@metal\nfn main() {\n    let a: u8 = 200\n    let b = a\n    let c = b + 100\n    return c\n}\n";
    typed_runs("metal", source, 44, "an untyped let takes u8; 300 → 44");
}

// ───────────────────────── Implicit conversion: the rejected ones ─────────────────────────

#[test]
fn implicit_rejected_narrowing() {
    // u32 → u8 loses a value: a diagnostic, the position is the value expression `a` (4:17).
    rejects("metal", "@metal\nfn main() {\n    let a: u32 = 1\n    let b: u8 = a\n    return b\n}\n", "4:17", &["u32", "u8", "as"]);
}

#[test]
fn implicit_rejected_sign_change() {
    // i8 → u16: there is no implicit way from signed to unsigned (rule 2 gives only uN → iM). Position 4:18.
    rejects("metal", "@metal\nfn main() {\n    let a: i8 = 1\n    let b: u16 = a\n    return b\n}\n", "4:18", &["i8", "u16", "as"]);
}

#[test]
fn implicit_rejected_u32_i32() {
    // u32 → i32: from unsigned to signed of the same width does not fit (not M > N). Position 4:18.
    rejects("metal", "@metal\nfn main() {\n    let a: u32 = 1\n    let b: i32 = a\n    return b\n}\n", "4:18", &["u32", "i32", "as"]);
}

#[test]
fn implicit_rejected_in_sys_word_u64() {
    // Rule 4: word → T only in @metal; a diagnostic in @sys. Position 4:18.
    rejects("sys", "@sys\nfn main() -> u64 {\n    let w: word = 5\n    let u: u64 = w\n    return u\n}\n", "4:18", &["word", "u64", "as"]);
}

#[test]
fn implicit_rejected_assignment() {
    // `b = a` (u32 → u8) is checked in an assignment too; the position is the value `a` (5:9).
    rejects("metal", "@metal\nfn main() {\n    let a: u32 = 1\n    let b: u8 = 0\n    b = a\n    return b\n}\n", "5:9", &["u32", "u8", "as"]);
}

#[test]
fn implicit_rejected_binary_cannot_combine() {
    // u32 + i32: there is no implicit conversion either way; the position of the binary node = the left operand `a` (5:13).
    rejects("metal", "@metal\nfn main() {\n    let a: u32 = 1\n    let b: i32 = 2\n    let c = a + b\n    return c\n}\n", "5:13", &["u32", "i32"]);
}

#[test]
fn implicit_rejected_comparison_cannot_combine() {
    // `==` combines both sides: u8 and i8 cannot combine; the position is the left operand `a` (5:8).
    rejects("metal", "@metal\nfn main() {\n    let a: u8 = 1\n    let b: i8 = 1\n    if a == b { return 1 }\n    return 0\n}\n", "5:8", &["u8", "i8"]);
}

// ───────────────────────── Literal ─────────────────────────

#[test]
fn literal_u8_upper_bound() {
    // 255 fits u8.
    typed_runs("metal", "@metal\nfn main() {\n    let x: u8 = 255\n    return x\n}\n", 255, "u8 = 255");
}

#[test]
fn literal_u8_256_rejected() {
    // 256 > 255: the diagnostic is at the literal (3:17).
    rejects("metal", "@metal\nfn main() {\n    let x: u8 = 256\n    return x\n}\n", "3:17", &["256", "u8"]);
}

#[test]
fn literal_i8_lower_bound() {
    // `-128` is evaluated together with the unary `-`: it fits i8; as u8 → 0x80 = 128.
    typed_runs("metal", "@metal\nfn main() {\n    let y: i8 = -128\n    return y as u8\n}\n", 128, "i8 = −128; as u8 → 128");
}

#[test]
fn literal_i8_minus_129_rejected() {
    // −129 < −128: the diagnostic is at the start of the `-literal`, that is at the `-` sign (3:17).
    rejects("metal", "@metal\nfn main() {\n    let y: i8 = -129\n    return y\n}\n", "3:17", &["-129", "i8"]);
}

#[test]
fn literal_i8_128_rejected() {
    // 128 > 127: a diagnostic (3:17).
    rejects("metal", "@metal\nfn main() {\n    let y: i8 = 128\n    return y\n}\n", "3:17", &["128", "i8"]);
}

#[test]
fn literal_u8_minus_one_rejected() {
    // −1 does not fit an unsigned type: the diagnostic is at the `-` sign (3:17).
    rejects("metal", "@metal\nfn main() {\n    let z: u8 = -1\n    return z\n}\n", "3:17", &["-1", "u8"]);
}

#[test]
fn literal_hex_u32_works() {
    // 0xFFFFFFFF = 2^32 − 1 fits u32: (a >> 28) + (a & 15) = 15 + 15 = 30.
    let source = "@metal\nfn main() {\n    let a: u32 = 0xFFFFFFFF\n    return (a >> 28) + (a & 15)\n}\n";
    typed_runs("metal", source, 30, "0xFFFFFFFF u32: 15 + 15 = 30");
}

#[test]
fn literal_hex_i32_rejected() {
    // 0xFFFFFFFF = 4294967295 > 2^31 − 1: does not fit i32 (3:18). How the value is written (decimal/hex) is free.
    let e = rejects("metal", "@metal\nfn main() {\n    let b: i32 = 0xFFFFFFFF\n    return b\n}\n", "3:18", &["i32"]);
    assert!(
        e.contains("4294967295") || e.contains("0xFFFFFFFF") || e.contains("0xffffffff"),
        "the message must contain the literal value: {e}"
    );
}

#[test]
fn literal_i64_smallest() {
    // −9223372036854775808 = −2^63 fits i64 (even though 2^63 alone does not fit i64, the `-literal` is evaluated together);
    // −2^63 >> 56 (sar) = −128 → as u8 = 128.
    let source = "@metal\nfn main() {\n    let m: i64 = -9223372036854775808\n    return (m >> 56) as u8\n}\n";
    typed_runs("metal", source, 128, "−2^63 >> 56 = −128 → 128");
}

#[test]
fn literal_contextless_u64() {
    // A contextless literal is u64: `let a = 300` → u64, `let b: u8 = a` is a narrowing diagnostic (4:17).
    rejects("metal", "@metal\nfn main() {\n    let a = 300\n    let b: u8 = a\n    return b\n}\n", "4:17", &["u64", "u8", "as"]);
}

// ───────────────────────── Comparison result ─────────────────────────

#[test]
fn comparison_result_in_sys_as_needs_no() {
    // `a < 3` has the literal type: it fits a u64 return without `as`. f(2) + f(5) = 1 + 0 = 1.
    let source = "@sys\nfn f(a: u32) -> u64 {\n    return a < 3\n}\nfn main() -> u64 {\n    return f(2) + f(5)\n}\n";
    typed_runs("sys", source, 1, "f(2) = 1, f(5) = 0");
}

#[test]
fn logical_result_narrow_to_type_fits() {
    // The result of `&&` has the literal type: it fits a u8 return. g(5) = 1, g(−5) = 0 → u8 + u8 = 1.
    let source = "@sys\nfn g(a: i32) -> u8 {\n    return a > 0 && a < 10\n}\nfn main() -> u64 {\n    return g(5) + g(-5)\n}\n";
    typed_runs("sys", source, 1, "g(5) + g(−5) = 1 + 0");
}

// ───────────────────────── Builtins ─────────────────────────

#[test]
fn builtin_load8_u8() {
    // load8 → u8: x + 100 = 200 + 100 = 300 u8'de sarar → 44.
    let source = "@metal\nstatic b[8]\nfn main() {\n    store8(b, 200)\n    let x: u8 = load8(b)\n    let y: u8 = x + 100\n    return y\n}\n";
    typed_runs("metal", source, 44, "load8 u8: 300 → 44");
}

#[test]
fn builtin_load8_i8_rejected() {
    // u8 → i8 is not implicit (same width): a diagnostic at the value expression `load8(b)` (4:17).
    rejects("metal", "@metal\nstatic b[8]\nfn main() {\n    let y: i8 = load8(b)\n    return y\n}\n", "4:17", &["u8", "i8", "as"]);
}

#[test]
fn builtin_load16_u16() {
    // load16 → u16: widens to u32 (allowed); does not narrow to u8.
    let source = "@metal\nstatic b[8]\nfn main() {\n    store16(b, 0x1234)\n    let x: u32 = load16(b)\n    return x >> 8\n}\n";
    typed_runs("metal", source, 0x12, "load16 0x1234 >> 8 = 0x12 = 18");
    rejects("metal", "@metal\nstatic b[8]\nfn main() {\n    let y: u8 = load16(b)\n    return y\n}\n", "4:17", &["u16", "u8", "as"]);
}

#[test]
fn builtin_syscall_i64() {
    // syscall → i64: getpid (39) pozitif; `r > 0` → 1.
    let source = "@metal\nfn main() {\n    let r: i64 = syscall(39)\n    return r > 0\n}\n";
    typed_runs("metal", source, 1, "getpid > 0");
}

#[test]
fn builtin_syscall_u64_rejected() {
    // i64 → u64 is not implicit (sign change), in @metal too: a diagnostic (3:18).
    rejects("metal", "@metal\nfn main() {\n    let r: u64 = syscall(39)\n    return r\n}\n", "3:18", &["i64", "u64", "as"]);
}

#[test]
fn builtin_argc_u64() {
    // argc → u64: does not narrow to u8 (it would be valid in @metal if it were word): a diagnostic (3:17).
    rejects("metal", "@metal\nfn main() {\n    let n: u8 = argc()\n    return n\n}\n", "3:17", &["u64", "u8", "as"]);
}

#[test]
fn builtin_len_u64() {
    // len → u64: does not narrow to u32: a diagnostic (3:18).
    rejects("metal", "@metal\nfn main() {\n    let l: u32 = len(\"abc\")\n    return l\n}\n", "3:18", &["u64", "u32", "as"]);
}

#[test]
fn builtin_udiv_word() {
    // udiv → word: implicit to u8 in @metal (7 / 2 = 3); needs `as` to u64 in @sys.
    typed_runs("metal", "@metal\nfn main() {\n    let q: u8 = udiv(7, 2)\n    return q\n}\n", 3, "udiv(7, 2) = 3");
    rejects("sys", "@sys\nfn main() -> u64 {\n    let q: u64 = udiv(7, 2)\n    return q\n}\n", "3:18", &["word", "u64", "as"]);
}

#[test]
fn builtin_argv_word() {
    // argv → `*u8` (M4-3; it was word in M4-2): needs `as` to u64 in @sys (3:18).
    rejects("sys", "@sys\nfn main() -> u64 {\n    let a: u64 = argv(0)\n    return a\n}\n", "3:18", &["*u8", "u64", "as"]);
}

#[test]
fn builtin_address_word() {
    // `&x` → `*u64` (M4-3; it was word in M4-2): needs `as` to u64 in @sys (4:18).
    rejects("sys", "@sys\nfn main() -> u64 {\n    let x: u64 = 1\n    let p: u64 = &x\n    return p\n}\n", "4:18", &["*u64", "u64", "as"]);
}

#[test]
fn builtin_string_word() {
    // A string literal → `*u8` (M4-3; it was word in M4-2): needs `as` to u64 in @sys (3:18).
    rejects("sys", "@sys\nfn main() -> u64 {\n    let s: u64 = \"abc\"\n    return 0\n}\n", "3:18", &["*u8", "u64", "as"]);
}

#[test]
fn builtin_buffer_word() {
    // The type of the `let t[8]` buffer is word: needs `as` to u64 in @sys (4:18).
    rejects("sys", "@sys\nfn main() -> u64 {\n    let t[8]\n    let a: u64 = t\n    return a\n}\n", "4:18", &["word", "u64", "as"]);
}

#[test]
fn builtin_arguments_every_type_accepts() {
    // The value of store8 may be i8: −1 → low byte 0xFF; load8 widens with zero → 255.
    let source = "@sys\nstatic b[8]\nfn main() -> u64 {\n    let v: i8 = -1\n    store8(b, v)\n    return load8(b)\n}\n";
    typed_runs("sys", source, 255, "store8(i8 −1) → load8 = 255");
}

// ───────────────────────── Calls ─────────────────────────

#[test]
fn call_argument_rejected() {
    // A u32 argument does not narrow to a u8 parameter: the position is the argument `x` (7:14).
    let source = "@metal\nfn f(a: u8) {\n    return a\n}\nfn main() {\n    let x: u32 = 5\n    return f(x)\n}\n";
    rejects("metal", source, "7:14", &["u32", "u8", "as"]);
}

#[test]
fn call_argument_literal_does_not_fit() {
    // 256 does not fit a u8 parameter: a literal diagnostic, the position is the argument (6:14).
    let source = "@metal\nfn f(a: u8) {\n    return a\n}\nfn main() {\n    return f(256)\n}\n";
    rejects("metal", source, "6:14", &["256", "u8"]);
}

#[test]
fn call_argument_widens() {
    // u8 → u32 parametre: g(255) = 255 + 1 = 256 (u32'de sarmaz); 256 >> 8 = 1.
    let source = "@metal\nfn g(a: u32) -> u32 {\n    return a + 1\n}\nfn main() {\n    let x: u8 = 255\n    return g(x) >> 8\n}\n";
    typed_runs("metal", source, 1, "g(255) = 256; >> 8 = 1");
}

#[test]
fn call_return_rejected() {
    // A u32 value does not narrow to a u8 return: the position is the return expression `x` (4:12).
    let source = "@metal\nfn h() -> u8 {\n    let x: u32 = 300\n    return x\n}\nfn main() {\n    return h()\n}\n";
    rejects("metal", source, "4:12", &["u32", "u8", "as"]);
}

#[test]
fn call_return_type_is_used() {
    // k() returns u8: k() + k() = 400 wraps in u8 → 144.
    let source = "@metal\nfn k() -> u8 {\n    return 200\n}\nfn main() {\n    let a = k() + k()\n    return a\n}\n";
    typed_runs("metal", source, 144, "200 + 200 = 400 → & 0xFF = 144");
}

#[test]
fn call_untyped_metal_word_returns() {
    // An untyped @metal function returns word, word → i8 is implicit in @metal; a typed argument passes to a word parameter.
    // x = 5, z = w(−1) = −1 → x + z = 4.
    let source = "@metal\nfn w(a) {\n    return a\n}\nfn main() {\n    let x: i8 = w(5)\n    let y: i64 = -1\n    let z: i8 = w(y)\n    return x + z\n}\n";
    typed_runs("metal", source, 4, "5 + (−1) = 4");
}

#[test]
fn call_in_sys_word_return_rejected() {
    // In @sys word (the result of udiv) does not pass implicitly to a u64 return: the position is the return expression `udiv(a, 2)` (3:12).
    let source = "@sys\nfn f(a: u64) -> u64 {\n    return udiv(a, 2)\n}\nfn main() -> u64 {\n    return f(8)\n}\n";
    rejects("sys", source, "3:12", &["word", "u64", "as"]);
}

// ───────────────────────── Katman ─────────────────────────

const UNTYPED_SUM: &str = "fn sum(first, second) {\n    return first + second\n}\n";

#[test]
fn layer_untyped_function_in_metal_passes() {
    // @metal: untyped parameters and return are word; 2 + 3 = 5.
    let source = format!("@metal\n{UNTYPED_SUM}fn main() {{\n    return sum(2, 3)\n}}\n");
    typed_runs("metal", &source, 5, "sum(2, 3) = 5");
}

#[test]
fn layer_untyped_function_in_sys_rejected() {
    // The same function in @sys: a parameter or a return diagnostic (which comes first is not in the specification).
    // The contract checks the return first: the position is the function (2:1). The parameter position is now the name itself.
    let source = format!("@sys\n{UNTYPED_SUM}fn main() -> u64 {{\n    return sum(2, 3)\n}}\n");
    let e = rejects("sys", &source, "2:1", &[]);
    let param = (e.contains("first") || e.contains("second")) && e.contains("type");
    let ret = e.contains("sum") && e.contains("return");
    assert!(param || ret, "a parameter (name and \"type\") or a return (function name and \"return\") diagnostic: {e}");
}

#[test]
fn layer_in_sys_untyped_parameter() {
    // Only `second` is untyped: a parameter diagnostic, the position is the name of the parameter (2:16). By the PM decision
    // the `param` node carries its own position; the old "2:1" expectation matched "2:18" as a substring.
    let source = "@sys\nfn sum(a: u64, second) -> u64 {\n    return a\n}\nfn main() -> u64 {\n    return sum(2, 3)\n}\n";
    rejects("sys", source, "2:16", &["second", "type"]);
}

#[test]
fn layer_in_sys_untyped_return() {
    // The parameters are typed, the return is not written: a return diagnostic, the position is the function (2:1).
    let source = "@sys\nfn sum(a: u64, b: u64) {\n    return a + b\n}\nfn main() -> u64 {\n    sum(2, 3)\n    return 0\n}\n";
    rejects("sys", source, "2:1", &["sum", "return"]);
}

#[test]
fn layer_in_sys_main_return_required() {
    // Including `main`: in @sys `fn main()` has an untyped return → a diagnostic (2:1).
    rejects("sys", "@sys\nfn main() {\n    return 0\n}\n", "2:1", &["main", "return"]);
}

#[test]
fn layer_in_app_main_return_required() {
    // @app is like @sys: the return type is required (2:1).
    rejects("app", "@app\nfn main() {\n    return 0\n}\n", "2:1", &["main", "return"]);
}

#[test]
fn layer_in_script_parameter_required() {
    // @script too: an untyped parameter is a diagnostic. The position is the name of the parameter (2:6): by the PM decision
    // the `param` node carries its own position (M4-2, `FnDef.param_spans`).
    let source = "@script\nfn f(number) -> u64 {\n    return 1\n}\nfn main() -> u64 {\n    return f(1)\n}\n";
    rejects("script", source, "2:6", &["number", "type"]);
}

#[test]
fn layer_in_sys_typed_program_passes() {
    // In @sys everything is typed: 2 + 3 = 5.
    let source = "@sys\nfn sum(a: u64, b: u64) -> u64 {\n    return a + b\n}\nfn main() -> u64 {\n    return sum(2, 3)\n}\n";
    typed_runs("sys", source, 5, "@sys sum(2, 3) = 5");
}

#[test]
fn layer_file_line_decides() {
    // Even if config is `app` the file is `@metal`: an untyped main passes (meta.layer() is the file's layer). Returns 7.
    typed_runs("app", "@metal\nfn main() {\n    return 7\n}\n", 7, "an untyped main in an @metal file = 7");
}

// ───────────────────────── Unknown type name ─────────────────────────

#[test]
fn unknown_type_u33() {
    // `u33` is not in the type list: the position is the type annotation (3:12).
    rejects("metal", "@metal\nfn main() {\n    let x: u33 = 1\n    return x\n}\n", "3:12", &["u33"]);
}

#[test]
fn unknown_type_pointer() {
    // `*u8` is valid in M4-3; an unknown name inside the pointer is a diagnostic, the position is the name (3:13).
    rejects("metal", "@metal\nfn main() {\n    let p: *u33 = 0\n    return p\n}\n", "3:13", &["u33"]);
}

#[test]
fn unknown_type_array() {
    // `[u8; 4]` is valid in M4-3; an unknown name inside the array is a diagnostic, the position is the name (3:13).
    rejects("metal", "@metal\nfn main() {\n    let d: [u33; 4] = 0\n    return d\n}\n", "3:13", &["u33"]);
}

#[test]
fn unknown_type_in_parameter() {
    // The parameter type `u33`: the position is the type annotation (2:9).
    rejects("metal", "@metal\nfn f(a: u33) {\n    return a\n}\nfn main() {\n    return f(1)\n}\n", "2:9", &["u33"]);
}

#[test]
fn unknown_type_in_return() {
    // The return type `i128`: the position is the type annotation (2:11).
    rejects("metal", "@metal\nfn f() -> i128 {\n    return 1\n}\nfn main() {\n    return f()\n}\n", "2:11", &["i128"]);
}

// ───────────────────────── Adlar ─────────────────────────

#[test]
fn undefined_name_to_core_stays() {
    // An undefined name counts as word (implicit to u8 in @metal); the diagnostic is E0007 of the core, at its own position (3:17).
    let dir = new_project("metal", "[types]", "@metal\nfn main() {\n    let x: u8 = yok\n    return x\n}\n");
    let e = expect_diag(&command("check", &dir), &dir);
    assert!(e.contains("E0007") && e.contains("p.erkin:3:17"), "an undefined name is E0007, position 3:17: {e}");
}

// ───────────────────────── With loops ─────────────────────────

#[test]
fn typed_while_wraps() {
    // i: u8 starts at 250, wraps to 0 after 255; stops at 4: 250→…→255→0→…→4 = 10 steps.
    let source = "@metal\nfn main() {\n    let i: u8 = 250\n    let n: u64 = 0\n    while i != 4 {\n        i = i + 1\n        n = n + 1\n    }\n    return n\n}\n";
    runs(&new_project("metal", "[types, while, for]", source), 10, "u8 250 → 4 by wrapping is 10 steps");
}

#[test]
fn typed_for_generated_names() {
    // The `i` and `$` names generated by `for` are untyped lets: the literal type is u64; s: u64 += i → 0 + … + 9 = 45.
    let source = "@metal\nfn main() {\n    let s: u64 = 0\n    for i in 0..10 {\n        s = s + i\n    }\n    return s\n}\n";
    runs(&new_project("metal", "[types, while, for]", source), 45, "0 + … + 9 = 45");
}

// ───────────────────────── Byte identity ─────────────────────────

/// Compiles the project with `list`; returns the binary.
fn compile(dir: &Path, list: &str) -> Vec<u8> {
    set_list(dir, list);
    let o = command("compile", dir);
    assert!(o.status.success() && o.stderr.is_empty(), "must compile without a diagnostic with `{list}`: {}", out(&o));
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::read(dir.join("target").join(name)).unwrap()
}

/// Writes the binary to an executable temporary file and runs it. Under parallel load another
/// thread's fork can still hold the write handle (ETXTBSY), so the spawn is retried briefly.
fn run_binary(b: &[u8]) -> Output {
    use std::os::unix::fs::PermissionsExt;
    let path = temp_dir("binary").join("p");
    std::fs::write(&path, b).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut tries = 0;
    loop {
        match Command::new(&path).output() {
            Err(e) if e.raw_os_error() == Some(26) && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            r => return r.unwrap(),
        }
    }
}

#[test]
fn byte_identical_without_contract() {
    // An untyped program with label/goto loops and calls: `[]` and `[types, while, for]` give the same binary.
    let a = compile(&copy_project("byte_identical"), "[]");
    let b = compile(&copy_project("byte_identical"), "[types, while, for]");
    assert_eq!(a, b, "`types` must not change the binary of an untyped program");
    let o = run_binary(&b);
    assert_eq!(o.status.code(), Some(36), "35 + 7 − 7 + 21 − 21 + 1 = 36 expected");
}

#[test]
fn byte_identical_with_loops() {
    // while/for and a call: `[while, for]` and `[types, while, for]` give the same binary.
    let a = compile(&case("byte_identical", "loops"), "[while, for]");
    let b = compile(&case("byte_identical", "loops"), "[types, while, for]");
    assert_eq!(a, b, "`types` must not change the binary of untyped loops");
    let o = run_binary(&b);
    assert_eq!(o.status.code(), Some(65), "45 + 20 = 65 expected");
}

// ───────────────────────── Without contract ─────────────────────────

#[test]
fn without_contract_type_annotation_e0052() {
    // `contracts = []`: the M4-1 behaviour is kept; `-> u64` is E0052, the position is the type (2:14), a `types` hint.
    let dir = new_project("sys", "[]", "@sys\nfn main() -> u64 {\n    return 0\n}\n");
    let e = expect_diag(&command("check", &dir), &dir);
    assert!(e.contains("E0052") && e.contains("types"), "E0052 ve `types` ipucu: {e}");
    assert!(e.contains("p.erkin:2:14"), "the position must be the return type (2:14): {e}");
}

#[test]
fn without_contract_let_type_e0052() {
    // A typed `let` without a contract is E0052 (line 3).
    let dir = new_project("metal", "[]", "@metal\nfn main() {\n    let x: u8 = 1\n    return x\n}\n");
    let e = expect_diag(&command("check", &dir), &dir);
    assert!(e.contains("E0052") && e.contains("types") && e.contains("p.erkin:3:"), "E0052, the hint, line 3: {e}");
}

#[test]
fn without_contract_as_e0053() {
    // `as` without a contract is E0053 (line 3).
    let dir = new_project("metal", "[]", "@metal\nfn main() {\n    let x = 5 as u8\n    return x\n}\n");
    let e = expect_diag(&command("check", &dir), &dir);
    assert!(e.contains("E0053") && e.contains("as") && e.contains("p.erkin:3:"), "E0053 and line 3: {e}");
}
