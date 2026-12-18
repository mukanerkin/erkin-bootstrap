//! M5 end-to-end suite: multi-file projects and the first `static` with an initial value
//! (`docs/superpowers/specs/m5-thomas-hazirlik.md` §1, exit criterion).
//!
//! The projects live under `tests/m5/<project>/`; each test copies the project (except cache/target) to a temporary
//! directory and runs `uncle` there:
//! - `three_files`: `use`, `pub`, private `fn`/`static` with the same name, `@metal` + `@sys`, another file's
//!   `pub struct`.
//! - `sha256_split`: `tests/m43/sha256` split into three files; the K table has an initial value.
//! - `visibility/<case>/`: a separate small project for each diagnostic code.
//! - `test_use`: `tests/digest_test.erkin` tests the `pub` functions with `use digest`.
//! - `type_layer`: layer per file; `cases/system.erkin` is an `@sys` file with untyped parameters.
//!
//! Diagnostic positions were counted by hand from the source and are written in the comment of each case's entry file.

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
    let d = std::env::temp_dir().join(format!("uncle-m5-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("contracts/ must exist at the repo root")
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// The install directory is the repo's `contracts/`; the user directory is an empty temporary directory.
fn command(sub: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts_dir())
        .env("ERKIN_HOME", home)
        .arg(sub)
        .arg(dir)
        .output()
        .unwrap()
}

/// Copies the project `tests/m5/<path>` (except cache/target) to a temporary directory. The name of the copy
/// is the last part of the path (the entry file is `src/<name>.erkin`).
fn copy_project(path: &str) -> PathBuf {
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
    let name = Path::new(path).file_name().unwrap().to_str().unwrap().to_string();
    let to = temp_dir(&name).join(&name);
    rec(&root().join("tests/m5").join(path), &to);
    to
}

/// `uncle run`: the exit must be `expected` and stderr must stay empty. Returns stdout.
fn runs(dir: &Path, expected: i32, reason: &str) -> String {
    let o = command("run", dir);
    assert!(o.stderr.is_empty(), "there must be no diagnostic ({reason}): {}", out(&o));
    assert_eq!(o.status.code(), Some(expected), "{reason}: {}", out(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// `uncle compile` must give a diagnostic: exit 2, empty stdout, no output file written. Returns stderr.
fn expect_diag(dir: &Path) -> String {
    let o = command("compile", dir);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
    assert!(!dir.join("target").exists(), "no output must be written on a diagnostic");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Diagnostic of the `visibility/<case>` project: the code and the full `--> <copy>/src/<place>` line.
fn visibility_case(case: &str, code: &str, place: &str) -> String {
    let dir = copy_project(&format!("visibility/{case}"));
    let err = expect_diag(&dir);
    assert!(err.starts_with(&format!("error[{code}]")), "{case}: {code} was expected: {err}");
    let want = format!("  --> {}/src/{place}\n", dir.display());
    assert!(err.contains(&want), "{case}: the position `{want}` was expected: {err}");
    err
}

// ───────────────────────── Exit criterion 1: three files ─────────────────────────

#[test]
fn three_files_exit_correctly() {
    // point_value() = helper(20) = 21 (@metal), calc_value(&n) = 7*2 + 3 + 4 = 21 (@sys),
    // the entry's helper(0) = 0: 42. The result changes if the three `helper`s and the two `counter`s get mixed up.
    runs(&copy_project("three_files"), 42, "the three-file project must exit with 42");
}

#[test]
fn three_files_check_passes() {
    let o = command("check", &copy_project("three_files"));
    assert_eq!(o.status.code(), Some(0), "check must pass: {}", out(&o));
    assert!(String::from_utf8_lossy(&o.stdout).starts_with("ok: three_files"), "{}", out(&o));
}

// ───────────────────────── Exit criterion 2: split SHA-256 ─────────────────────────

#[test]
fn sha256_split_three_digests() {
    // The digests in FIPS 180-4 Annex B; the same three lines as `tests/m43/sha256`.
    let s = runs(&copy_project("sha256_split"), 0, "sha256_split must exit with 0");
    assert_eq!(
        s,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n\
         e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\n\
         248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1\n",
        "the split SHA-256 must print the same three digests"
    );
}

#[test]
fn sha256_split_same_output_as_m43() {
    let m43 = root().join("tests/m43/sha256");
    let tmp = temp_dir("m43sha").join("sha256");
    std::fs::create_dir_all(tmp.join("src")).unwrap();
    for f in ["config.erkin", "sha256.erkin"] {
        std::fs::copy(m43.join("src").join(f), tmp.join("src").join(f)).unwrap();
    }
    let a = runs(&tmp, 0, "m43 sha256");
    let b = runs(&copy_project("sha256_split"), 0, "sha256_split");
    assert_eq!(a, b, "the split program must give the same output as the single-file M4 program");
}

/// Entry address and program headers from the ELF64 header: (p_type, p_flags, p_vaddr, p_filesz, p_memsz).
fn elf(bytes: &[u8]) -> (u64, Vec<(u32, u32, u64, u64, u64)>) {
    let u16_ = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let u32_ = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let u64_ = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let (phoff, phentsize, phnum) = (u64_(0x20) as usize, u16_(0x36), u16_(0x38));
    let ph = (0..phnum)
        .map(|i| {
            let b = phoff + i * phentsize;
            (u32_(b), u32_(b + 4), u64_(b + 0x10), u64_(b + 0x20), u64_(b + 0x28))
        })
        .collect();
    (u64_(0x18), ph)
}

#[test]
fn sha256_split_k_in_data_segment() {
    // The K table (64 × 4 = 256 bytes) is in an RW segment loaded from the file: PF_R|PF_W = 6,
    // no PF_X (W^X). With the compact ELF the entry follows the program headers: 64 + 56 × phnum
    // (it used to be a fixed 0x120, with a page-aligned data segment).
    let dir = copy_project("sha256_split");
    let o = command("compile", &dir);
    assert_eq!(o.status.code(), Some(0), "must compile: {}", out(&o));
    let binary = std::fs::read(dir.join("target/sha256_split")).unwrap();
    let (entry, ph) = elf(&binary);
    assert_eq!(entry, 0x400000 + 64 + 56 * ph.len() as u64, "the entry address must follow the program headers");
    let data: Vec<_> = ph.iter().filter(|p| p.0 == 1 && p.1 == 6 && p.3 > 0).collect();
    assert_eq!(data.len(), 1, "there must be a single RW segment that takes room in the file: {ph:x?}");
    assert_eq!(data[0].3, 256, "the data segment must be the 256 bytes of the K table: {ph:x?}");
    for p in &ph {
        assert!(p.1 & 3 != 3, "no segment may be both writable and executable: {ph:x?}");
    }
    // K[0] = 0x428a2f98 little endian, the first four bytes of the segment.
    let ofs = binary.windows(4).position(|w| w == [0x98, 0x2f, 0x8a, 0x42]).expect("K[0] must be in the binary");
    // Compact layout: the segment starts at its file offset (8-aligned), its address is on a fresh page
    // with the same offset within the page.
    assert_eq!(ofs % 8, 0, "K[0] must be at the 8-aligned start of the data segment");
    assert_eq!(ofs as u64 % 0x1000, (data[0].2 - 0x400000) % 0x1000, "the file offset must be congruent to the segment address mod 0x1000");
}

// ───────────────────────── Exit criterion 3: visibility diagnostics ─────────────────────────

#[test]
fn visibility_e0055_use_place() {
    visibility_case("e0055", "E0055", "e0055.erkin:5:1");
}

#[test]
fn visibility_e0056_missing_file() {
    let e = visibility_case("e0056", "E0056", "e0056.erkin:2:5");
    assert!(e.contains("src/missing.erkin"), "the searched path must be in the message: {e}");
}

#[test]
fn visibility_e0057_use_self() {
    visibility_case("e0057", "E0057", "e0057.erkin:2:5");
}

#[test]
fn visibility_e0058_not_used() {
    let e = visibility_case("e0058", "E0058", "e0058.erkin:5:12");
    assert!(e.contains("add `use b`"), "a hint was expected: {e}");
}

#[test]
fn visibility_e0059_private_name() {
    let e = visibility_case("e0059", "E0059", "e0059.erkin:6:12");
    assert!(e.contains("`hidden` is private to the file `b`"), "the message must name the name and the file: {e}");
}

#[test]
fn visibility_e0060_two_pub_two_positions() {
    let e = visibility_case("e0060", "E0060", "b.erkin:2:5");
    assert!(e.contains("src/a.erkin:1:5"), "the position of the other definition must be in the message: {e}");
}

#[test]
fn visibility_e0061_ambiguous() {
    let e = visibility_case("e0061", "E0061", "e0061.erkin:5:1");
    assert!(e.contains("`shared` is ambiguous") && e.contains("`b`"), "the message must name the name and the file: {e}");
}

#[test]
fn visibility_e0062_main_in_other_file() {
    let e = visibility_case("e0062", "E0062", "b.erkin:2:1");
    assert!(e.contains("src/e0062.erkin"), "the entry file must be in the message: {e}");
}

#[test]
fn visibility_e0062_pub_main() {
    visibility_case("e0062_pub", "E0062", "e0062_pub.erkin:4:8");
}

#[test]
fn visibility_e0063_unrecognised_file() {
    // A diagnostic without a position: the path is in the message.
    let dir = copy_project("visibility/e0063");
    let e = expect_diag(&dir);
    assert!(e.starts_with("error[E0063]"), "E0063 was expected: {e}");
    assert!(e.contains("`src/notes.txt`"), "the file path must be in the message: {e}");
}

#[test]
fn visibility_e0064_initial_value_byte() {
    let e = visibility_case("e0064", "E0064", "e0064.erkin:4:19");
    assert!(e.contains("256"), "the overflowing value must be in the message: {e}");
}

#[test]
fn visibility_struct_not_used() {
    // The `pub struct` of a file that was not `use`d: a diagnostic of the `types` contract, at the position of the type name.
    let e = visibility_case("struct_use", "E0045", "struct_use.erkin:5:12");
    assert!(e.contains("types") && e.contains("`Point`"), "the message must name the contract and the struct: {e}");
    assert!(e.contains("add `use point`"), "a hint was expected: {e}");
}

// ───────────────────────── Exit criterion 4: `uncle test` and `use` ─────────────────────────

#[test]
fn test_use_passes() {
    let o = command("test", &copy_project("test_use"));
    assert_eq!(o.status.code(), Some(0), "uncle test must pass: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("ok   digest_test") && s.contains("1/1 passed"), "the test result: {s}");
}

#[test]
fn test_use_entry_main_is_not_compiled() {
    // The project's own entry runs too: square(3) = 9.
    runs(&copy_project("test_use"), 9, "the entry must return square(3)");
}

// ───────────────────────── Layer per file ─────────────────────────

#[test]
fn type_layer_metal_file_accepts_untyped() {
    // double(5) = 10 (@metal, untyped), add_three(10) = 13 (@sys).
    runs(&copy_project("type_layer"), 13, "an @metal file must accept an untyped parameter");
}

#[test]
fn type_layer_sys_file_rejects_untyped() {
    let dir = copy_project("type_layer");
    std::fs::copy(dir.join("cases/system.erkin"), dir.join("src/system.erkin")).unwrap();
    let e = expect_diag(&dir);
    assert!(e.starts_with("error[E0045]") && e.contains("types"), "a `types` diagnostic was expected: {e}");
    assert!(e.contains("the type of parameter `x` must be written"), "the message must name the parameter: {e}");
    let want = format!("  --> {}/src/system.erkin:4:18\n", dir.display());
    assert!(e.contains(&want), "the diagnostic must be in the `@sys` file (`{want}`): {e}");
}

/// Copy of `test_use`: `src/record.erkin` (`pub struct Record`), `digest` `use`s it; the test
/// files are written under `tests/` (the project's own test is deleted).
fn test_use_with(tests: &[(&str, &str)], digest_extra: &str) -> PathBuf {
    let dir = copy_project("test_use");
    std::fs::write(dir.join("src/record.erkin"), "@sys\n\npub struct Record {\n    n: u64\n}\n").unwrap();
    let digest = std::fs::read_to_string(dir.join("src/digest.erkin")).unwrap().replacen("@sys\n", "@sys\nuse record\n", 1);
    std::fs::write(dir.join("src/digest.erkin"), digest + digest_extra).unwrap();
    std::fs::remove_file(dir.join("tests/digest_test.erkin")).unwrap();
    for (name, content) in tests {
        std::fs::write(dir.join("tests").join(name), content).unwrap();
    }
    dir
}

#[test]
fn test_file_unused_struct_module_name() {
    // The test file `use`s `digest`, not `record`; its reference to `Record` is a diagnostic. The hint
    // is the module name the user would write; the internal key of the test file (`tests/<name>`) does not leak.
    let test = "// expected-exit: 0\n@sys\nuse digest\n\nfn main() -> u64 {\n    let k: Record\n    return k.n\n}\n";
    let dir = test_use_with(&[("struct_test.erkin", test)], "");
    let o = command("test", &dir);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("struct `Record` is `pub` in `src/record.erkin`; add `use record`"), "the hint with the module name: {e}");
    assert!(!e.contains("use tests") && !e.contains('$'), "the internal key must not leak into the message: {e}");
    let want = format!("  --> {}/tests/struct_test.erkin:6:12\n", dir.display());
    assert!(e.contains(&want), "the position must be in the test file (`{want}`): {e}");
}

#[test]
fn src_file_cannot_see_test_struct() {
    // A `src` file refers to a `pub struct` of a test file: a test file cannot be `use`d,
    // so no hint is given.
    let test = "// expected-exit: 0\n@sys\nuse digest\n\npub struct Hidden {\n    n: u64\n}\n\nfn main() -> u64 {\n    return 0\n}\n";
    let dir = test_use_with(&[("reverse_test.erkin", test)], "\npub fn read_n(p: *Hidden) -> u64 {\n    return p.n\n}\n");
    let o = command("test", &dir);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("struct `Hidden` is `pub` in `tests/reverse_test.erkin` but this file cannot see it") || e.contains("this file cannot see it"), "{e}");
    assert!(!e.contains("`use "), "no `use` hint must be given for a test file: {e}");
    let want = format!("  --> {}/src/digest.erkin:18:19\n", dir.display());
    assert!(e.contains(&want), "the position must be `src/digest.erkin` (`{want}`): {e}");
}
