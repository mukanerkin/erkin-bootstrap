//! M4-3 blind test suite: the struct, array and pointer rules of the `types` contract, derived only from the contract
//! (`docs/superpowers/plans/m4-3/00-shared.md`, "Type rules" and "Diagnostics").
//! Written without seeing the contract; next to every expected value stands its hand-made calculation.
//!
//! The layout is the same as the M4-2 suite (`m42.rs`):
//! - `tests/m43/<project>/`: programs with many checks. `cases/<name>.erkin` is copied over the project's
//!   entry and run; if the program returns 0 every check holds, if it returns n the n-th check failed.
//!   Offsets and sizes are computed by hand in every case file.
//! - Inline sources: single-value and diagnostic tests run in a temporary `p` project
//!   (position checks look at `p.erkin:line:column`, with an exact match).
//!
//! Diagnostic positions come from the core's node positions (measured with E0053 without a contract):
//! the `field`, `index` and `cast` nodes sit at the start of the base (the left expression), a binary node at the start of the left operand,
//! a `param` node at the parameter's name, a top-level declaration at the `struct` word (column 1).
//!
//! Finishing-criterion projects: `sha256` (FIPS 180-4; "abc", the empty string and a 56-byte
//! input that spills into two blocks) and `index_header` (reading from a buffer through `*IndexHeader`).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Repository root (`crates/uncle` is two levels up).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
        // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m43-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
        std::fs::canonicalize(root().join("contracts")).expect("contracts/ must exist at the repository root")
}

/// The install directory is the repository's `contracts/`; the user directory is an empty temporary directory.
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

/// Copies the `tests/m43/<name>` project (without cache/target) into a temporary directory.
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
    rec(&root().join("tests/m43").join(name), &to);
    to
}

/// Copies the project and puts the `cases/<case>.erkin` file in place of the entry.
fn case(project: &str, name: &str) -> PathBuf {
    let dir = copy_project(project);
    let source = std::fs::read_to_string(dir.join(format!("cases/{name}.erkin"))).unwrap();
    std::fs::write(dir.join(format!("src/{project}.erkin")), source).unwrap();
    dir
}

/// Sets the `contracts = [...]` line of the copy's config to `list`.
fn set_list(dir: &Path, list: &str) {
    let path = dir.join("src/config.erkin");
    let cfg = std::fs::read_to_string(&path).unwrap();
    let new_project: Vec<String> = cfg
        .lines()
        .map(|l| if l.starts_with("contracts") { format!("contracts = {list}") } else { l.to_string() })
        .collect();
    std::fs::write(&path, new_project.join("\n") + "\n").unwrap();
}

/// Temporary `p` project: config layer `layer`, contracts `list`, entry `source`.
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

/// `uncle run`: the exit code must be `expected` and stderr must stay empty (a diagnostic's exit code is also 2;
/// without the stderr check a test expecting 2 would pass by accident on a diagnostic). Returns stdout.
fn runs_with(dir: &Path, expected: i32, reason: &str) -> String {
    let o = command("run", dir);
        assert!(o.stderr.is_empty(), "there must be no diagnostic ({reason}): {}", out(&o));
    assert_eq!(o.status.code(), Some(expected), "{reason}: {}", out(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// Runs the inline source with `types`.
fn typed_runs(layer: &str, source: &str, expected: i32, reason: &str) {
    runs_with(&new_project(layer, "[types]", source), expected, reason);
}

/// Case with many checks: must return 0; any other value is the number of the failed check.
fn case_passes(project: &str, name: &str) {
    let o = command("run", &case(project, name));
        assert!(o.stderr.is_empty(), "{project}/{name}: there must be no diagnostic: {}", out(&o));
        assert_eq!(o.status.code(), Some(0), "{project}/{name}: the exit code is the number of the failed check: {}", out(&o));
}

/// The project's own entry: must return 0 (many checks).
fn project_passes(project: &str) {
    let o = command("run", &copy_project(project));
        assert!(o.stderr.is_empty(), "{project}: there must be no diagnostic: {}", out(&o));
        assert_eq!(o.status.code(), Some(0), "{project}: the exit code is the number of the failed check: {}", out(&o));
}

/// A diagnostic is expected: exit 2, empty stdout, no output file written; stderr is returned.
fn diagnosed(o: &Output, dir: &Path) -> String {
        assert_eq!(o.status.code(), Some(2), "the diagnostic exit code must be 2: {}", out(o));
        assert!(o.stdout.is_empty(), "stdout must be empty: {}", out(o));
        assert!(!dir.join("target").exists(), "no output may be written on a diagnostic");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// `check` with `types`: the contract's own diagnostic (E0045, `types` in the message) is expected. The position
/// must be `p.erkin:<position>` and the message must contain every one of `parts`.
fn rejected(layer: &str, source: &str, position: &str, parts: &[&str]) -> String {
    let dir = new_project(layer, "[types]", source);
    let e = diagnosed(&command("check", &dir), &dir);
        assert!(e.contains("E0045") && e.contains("types"), "E0045 diagnostic of the `types` contract: {e}");
        // The position matches exactly: when looking for "2:1", "2:18" is not accepted.
        assert!(e.contains(&format!("p.erkin:{position}\n")), "the position must be {position}: {e}");
    for p in parts {
                assert!(e.contains(p), "the message must contain `{p}`: {e}");
    }
    e
}

// ───────────────────────── Finishing criterion: SHA-256 ─────────────────────────

/// Runs `tests/m43/sha256`; returns the lines of stdout. The program prints three digests in order.
fn sha256_lines() -> Vec<String> {
        let s = runs_with(&copy_project("sha256"), 0, "the sha256 program must exit with 0");
        assert!(s.ends_with('\n'), "every digest must end with a newline: {s:?}");
    s.lines().map(str::to_string).collect()
}

#[test]
fn sha256_abc_digest() {
        // FIPS 180-4 Annex B.1 / NIST example: SHA-256("abc"). The same with Python hashlib.
    let s = sha256_lines();
    assert_eq!(
        s.first().map(String::as_str),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
                "digest of \"abc\" (first line): {s:?}"
    );
}

#[test]
fn sha256_empty_string_digest() {
        // SHA-256(""): the padding is 0x80 + 63 zero bytes in a single block (length 0).
    let s = sha256_lines();
    assert_eq!(
        s.get(1).map(String::as_str),
        Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
                "digest of the empty string (second line): {s:?}"
    );
}

#[test]
fn sha256_two_block_digest() {
        // FIPS 180-4 Annex B.2: a 56-byte input; since 56 ≥ 56 the padding spills into a second block
        // (`top = 128`, `sp + 64`). The same with Python hashlib.
    let s = sha256_lines();
    assert_eq!(
        s.get(2).map(String::as_str),
        Some("248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"),
                "digest of the 56-byte input (third line): {s:?}"
    );
        assert_eq!(s.len(), 3, "exactly three lines: {s:?}");
}

// ───────────────────────── Finishing criterion: IndexHeader ─────────────────────────

#[test]
fn index_header_read_from_buffer() {
        // File { kind@0, header@4 (magic@4, version@8, count@12), digest@16, signature@24 }; the bytes are written by hand,
        // read through `*File`, `*IndexHeader` and `hs[1]`/`(hs + 1)` (step 12).
    project_passes("index_header");
}

#[test]
fn index_header_written_from_fields() {
        // Reverse direction: the fields are written, the bytes are read from hand-computed offsets; the padding stays zero.
    case_passes("index_header", "write");
}

// ───────────────────────── Layout ─────────────────────────

#[test]
fn layout_contract_s_example() {
        // S { a: u8, b: u32, c: u16 } → a@0, b@4, c@8, size 12 (second element in an array @12).
    project_passes("layout");
}

#[test]
fn layout_nested_struct() {
        // Outer { a: u8, inner: Inner { x: u8, y: u16 }, b: u8 } → inner@2, inner.y@4, b@6, size 8.
    case_passes("layout", "nested");
}

#[test]
fn layout_array_field() {
        // D { a: u8, v: [u16; 3], b: u32 } → v@2 (an array's alignment is its element's alignment), b@8, size 12.
    case_passes("layout", "array_field");
}

#[test]
fn layout_u64_padding_after_u8() {
        // P { a: u8, b: u64 } → b@8, size 16.
    case_passes("layout", "padding_u64");
}

#[test]
fn layout_size_rounds_to_alignment() {
    // { u32, u8 } → 8; { u64, u8 } → 16; { u16, u8 } → 4; { u8, u8, u8 } → 3; { u8, *u8 } → 16.
    case_passes("layout", "rounding");
}

#[test]
fn layout_forward_declaration_and_self_pointer() {
        // A { k: u8, b: B } defined before B → b@4; Node { value: u32, next: *Node } → size 16.
    case_passes("layout", "forward_decl");
}

// ───────────────────────── Access ─────────────────────────

#[test]
fn access_h_and_p_same_address() {
        // `h.b`/`p.b` and `p.c`/`h.c` read and write the same memory; c@8.
    project_passes("access");
}

#[test]
fn access_struct_field() {
    case_passes("access", "struct_field");
}

#[test]
fn access_pointer_field() {
        // fields written by `fn fill(p: *S, …)` are visible in the caller's local; 1 + 40 + 2 = 43.
    case_passes("access", "pointer_field");
}

#[test]
fn access_array_index() {
        // the address of a[i] is base + 4i: a[3] @12, a[7] @28; u8 and i32 indexes.
    case_passes("access", "array_index");
}

#[test]
fn access_pointer_index() {
    // `*u16` indeksi: p[2] @4, p[4] @8.
    case_passes("access", "pointer_index");
}

#[test]
fn access_array_pointer_index() {
        // indexing `*[u32; 4]` gives an element of type `u32`: pa[3] @12.
    case_passes("access", "array_pointer_index");
}

#[test]
fn access_chain() {
    // a.b[3].c @ 4 + 3·8 + 4 = 32; b[3].t @28; b[0].c @8.
    case_passes("access", "chain");
}

#[test]
fn access_address_of_field() {
    // `&h.b` = &h + 4, `&h.c` = &h + 8.
    case_passes("access", "addr_field");
}

#[test]
fn access_address_of_element() {
    // `&a[2]` = &a + 8 (`[u32; 5]`); r[1] = a[3].
    case_passes("access", "addr_element");
}

#[test]
fn access_static_struct_field() {
        // `static g: S`: g.b @4; a value written from another function is read.
    case_passes("access", "static_struct_field");
}

#[test]
fn access_result_returns_directly() {
        // A field read inside an expression: h.a + h.b = 2 + 40 = 42 (u8 + u32 → u32, @metal returns word).
    let source = "@metal\nstruct S { a: u8, b: u32 }\nfn main() {\n    let h: S\n    h.a = 2\n    h.b = 40\n    return h.a + h.b\n}\n";
    typed_runs("metal", source, 42, "2 + 40 = 42");
}

// ───────────────────────── Read/write width ─────────────────────────

#[test]
fn width_field_of_every_integer_type() {
        // T { u8@0 i8@1 u16@2 i16@4 u32@8 i32@12 u64@16 i64@24 }; raw bytes in two's complement:
    // −100 → 0x9C = 156, −30000 → 35536, −2·10^9 → 2294967296, −5 → 0xFF…FB.
    project_passes("width");
}

#[test]
fn width_signed_fields_negative() {
        // i8/i16/i32 field reads and i16 element reads sign-extend: `as word >> 63` = 1.
    case_passes("width", "signed_negative");
}

#[test]
fn width_write_leaves_neighbor_intact() {
        // in a struct filled with 0xFF every field write changes only its own bytes.
    case_passes("width", "neighbor_intact");
}

#[test]
fn width_i8_field_directly() {
        // h.b = −2 → as u8 = 0xFE = 254 (the low byte of the sign-extended −2).
    let source = "@metal\nstruct S { a: u8, b: i8 }\nfn main() {\n    let h: S\n    h.b = -2\n    return h.b as u8\n}\n";
    typed_runs("metal", source, 254, "i8 −2 as u8 = 254");
}

// ───────────────────────── Pointer ─────────────────────────

#[test]
fn pointer_scaling() {
    // *u32 + 1 → 4, + 3 → 12, − 2 → geri 8; *u8 + 3 → 3; *u64 + 1 → 8; *S + 1 → 12.
    project_passes("pointer");
}

#[test]
fn pointer_comparison() {
    case_passes("pointer", "comparison");
}

#[test]
fn pointer_conversions() {
        // 0 → *u32; *[u8; 4] → *u8 (let and argument); *u8 → word; `as` between pointer ↔ pointer/integer.
    case_passes("pointer", "conversions");
}

#[test]
fn pointer_to_word_implicit_in_metal() {
    case_passes("pointer", "metal_word");
}

#[test]
fn pointer_scaling_directly() {
        // in `[u32; 4]` the address p + 1 is 4 more than p: (q as word) − (p as word) = 4.
        // In @sys word → u64 return needs `as`.
    let source = "@sys\nfn main() -> u64 {\n    let a: [u32; 4]\n    let p: *u32 = &a\n    let q: *u32 = p + 1\n    return ((q as word) - (p as word)) as u64\n}\n";
    typed_runs("sys", source, 4, "*u32 + 1 → 4 bytes");
}

#[test]
fn pointer_u8_to_u32_mismatch_rejected() {
        // a `*u8` value does not pass implicitly to `*u32`: the position is the value `p` (4:19), the message names both types.
    let source = "@sys\nfn main() -> u64 {\n    let p: *u8 = \"abc\"\n    let q: *u32 = p\n    return 0\n}\n";
    rejected("sys", source, "4:19", &["*u8", "*u32"]);
}

#[test]
fn pointer_u32_to_u8_assignment_mismatch_rejected() {
        // The reverse direction in an assignment: `*u32` → `*u8`; the position is the value `q` (6:9).
    let source = "@sys\nfn main() -> u64 {\n    let a: [u32; 2]\n    let q: *u32 = &a\n    let p: *u8 = \"x\"\n    p = q\n    return 0\n}\n";
    rejected("sys", source, "6:9", &["*u32", "*u8"]);
}

#[test]
fn pointer_argument_mismatch_rejected() {
        // A string (`*u8`) argument to a `*u32` parameter: the position is the argument `"abc"` (6:14).
    let source = "@sys\nfn f(p: *u32) -> u64 {\n    return 0\n}\nfn main() -> u64 {\n    return f(\"abc\")\n}\n";
    rejected("sys", source, "6:14", &["*u8", "*u32"]);
}

#[test]
fn pointer_array_pointer_to_other_type_rejected() {
        // `*[u8; 4]` lowers only to `*u8`, not to `*u32`. The type name as written: `*[u8; 4]`. Position 5:19.
    let source = "@sys\nfn main() -> u64 {\n    let a: [u8; 4]\n    let pa: *[u8; 4] = &a\n    let q: *u32 = pa\n    return 0\n}\n";
    rejected("sys", source, "5:19", &["*[u8; 4]", "*u32"]);
}

#[test]
fn pointer_different_type_comparison_rejected() {
        // Comparison only between two pointers of the same type: the position is the binary node = the left `p` (6:8).
    let source = "@sys\nfn main() -> u64 {\n    let a: [u32; 2]\n    let q: *u32 = &a\n    let p: *u8 = \"x\"\n    if p == q { return 1 }\n    return 0\n}\n";
    rejected("sys", source, "6:8", &["*u8", "*u32"]);
}

#[test]
fn pointer_multiplication_rejected() {
        // Arithmetic other than `p + n`/`p - n` is a diagnostic: `p * 2`, the position is the binary node = `p` (4:13).
    let source = "@sys\nfn main() -> u64 {\n    let p: *u8 = \"abc\"\n    let q = p * 2\n    return 0\n}\n";
    rejected("sys", source, "4:13", &[]);
}

// ───────────────────────── static ─────────────────────────

#[test]
fn static_typed_scalar() {
        // `static s: u32`: 70000 + 1 = 70001 in another function; `static n: i16` = −3 sign-extends.
    project_passes("statics");
}

#[test]
fn static_u8_wraps() {
    // u8 static: 255 + 1 → 0.
    case_passes("statics", "u8_wrap");
}

#[test]
fn static_array_and_struct() {
    // tab[2] @4 (u16), Counter.total @8; 10 + 20 + 30 = 60.
    case_passes("statics", "array_and_struct");
}

#[test]
fn static_scalar_directly() {
    // `static s: u32` = 7; s + s = 14.
    let source = "@metal\nstatic s: u32\nfn main() {\n    s = 7\n    return s + s\n}\n";
    typed_runs("metal", source, 14, "7 + 7 = 14");
}

// ───────────────────────── Yer ─────────────────────────

#[test]
fn local_valueless_scalar_zero() {
    // `let x: u32` → 0; 0 + 5 = 5; `let y: i8` → 0 − 1 = −1.
    project_passes("zero_init");
}

#[test]
fn local_struct_and_array_zero_each_call() {
    case_passes("zero_init", "zero_each_call");
}

#[test]
fn local_zero_in_loop() {
    case_passes("zero_init", "zero_in_loop");
}

#[test]
fn local_valueless_scalar_directly() {
    // `let x: u64` → 0; x + 3 = 3.
    typed_runs("metal", "@metal\nfn main() {\n    let x: u64\n    return x + 3\n}\n", 3, "0 + 3 = 3");
}

// ───────────────────────── Katman ─────────────────────────

#[test]
fn layer_app_pointer_arithmetic_rejected() {
        // In @app `s + 1` is a diagnostic; the position is the binary node = the left `s` (4:18), the message mentions `@app`.
    let source = "@app\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    let t: *u8 = s + 1\n    return 0\n}\n";
    rejected("app", source, "4:18", &["@app"]);
}

#[test]
fn layer_script_pointer_minus_rejected() {
        // @script too: `s - 1` is a diagnostic (4:18). The message mentions the layer name.
    let source = "@script\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    let t: *u8 = s - 1\n    return 0\n}\n";
    rejected("script", source, "4:18", &["@"]);
}

#[test]
fn layer_app_integer_to_pointer_rejected() {
        // In @app `x as *u8` is a diagnostic; the position is the `cast` node = the start of the base `x` (4:18).
    let source = "@app\nfn main() -> u64 {\n    let x: u64 = 5\n    let p: *u8 = x as *u8\n    return 0\n}\n";
    rejected("app", source, "4:18", &["@app"]);
}

#[test]
fn layer_app_pointer_to_integer_rejected() {
        // In @app `s as u64` is also a diagnostic (pointer → integer); the position is `s` (4:18).
    let source = "@app\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    let n: u64 = s as u64\n    return n\n}\n";
    rejected("app", source, "4:18", &["@app"]);
}

#[test]
fn layer_app_index_passes() {
        // In @app `s[1]` is free: "abc"[1] = 'b' = 98 (u8 → u64 return is implicit).
    let source = "@app\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    return s[1]\n}\n";
    typed_runs("app", source, 98, "\"abc\"[1] = 98");
}

#[test]
fn layer_app_field_passes() {
    // @app'te `p.b` serbest: 40 + 2 = 42.
    let source = "@app\nstruct S { a: u8, b: u32 }\nfn main() -> u64 {\n    let h: S\n    let p: *S = &h\n    p.b = 40\n    h.a = 2\n    return p.b + h.a\n}\n";
    typed_runs("app", source, 42, "40 + 2 = 42");
}

#[test]
fn layer_sys_free() {
        // In @sys `s + 1` and `n as *u8` are free: (s + 1)[0] = 'b' = 98, r[0] = 'c' = 99; 98 + 99 = 197.
    let source = "@sys\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    let t: *u8 = s + 1\n    let n: u64 = (s as u64) + 2\n    let r: *u8 = n as *u8\n    return t[0] + r[0]\n}\n";
        typed_runs("sys", source, 197, "98 + 99 = 197 (u8 + u8 → u8 fits)");
}

// ───────────────────────── Diagnostics ─────────────────────────

#[test]
fn diagnostic_unknown_field() {
        // `h.zz`: S has no zz; the position is the `field` node = `h` (5:12); the message names the field and the struct.
    let source = "@metal\nstruct S { a: u8 }\nfn main() {\n    let h: S\n    return h.zz\n}\n";
    rejected("metal", source, "5:12", &["zz", "S"]);
}

#[test]
fn diagnostic_unknown_field_in_assignment() {
        // The assignment target `h.zz = 1` too: the position is `h` (5:5).
    let source = "@metal\nstruct S { a: u8 }\nfn main() {\n    let h: S\n    h.zz = 1\n    return 0\n}\n";
    rejected("metal", source, "5:5", &["zz", "S"]);
}

#[test]
fn diagnostic_unknown_field_through_pointer() {
        // Through `*IndexHeader`: the message names the struct as written, `IndexHeader` (6:12).
    let source = "@metal\nstruct IndexHeader { magic: u32 }\nfn main() {\n    let h: IndexHeader\n    let p: *IndexHeader = &h\n    return p.version\n}\n";
    rejected("metal", source, "6:12", &["version", "IndexHeader"]);
}

#[test]
fn diagnostic_field_access_on_integer() {
        // `x.a`, x: u32: the position is `x` (4:12), the message names the type.
    let source = "@metal\nfn main() {\n    let x: u32 = 1\n    return x.a\n}\n";
    rejected("metal", source, "4:12", &["u32"]);
}

#[test]
fn diagnostic_field_access_on_array() {
        // `d.a`, d: [u32; 64]: the type name as written, `[u32; 64]` (4:12).
    let source = "@metal\nfn main() {\n    let d: [u32; 64]\n    return d.a\n}\n";
    rejected("metal", source, "4:12", &["[u32; 64]"]);
}

#[test]
fn diagnostic_index_on_integer() {
        // `x[0]`, x: u32: the position is the `index` node = `x` (4:12), the message names the type.
    let source = "@metal\nfn main() {\n    let x: u32 = 1\n    return x[0]\n}\n";
    rejected("metal", source, "4:12", &["u32"]);
}

#[test]
fn diagnostic_index_on_struct() {
        // `h[0]`, h: Record: the position is `h` (5:12), the message names the struct.
    let source = "@metal\nstruct Record { a: u8 }\nfn main() {\n    let h: Record\n    return h[0]\n}\n";
    rejected("metal", source, "5:12", &["Record"]);
}

#[test]
fn diagnostic_same_field_twice() {
        // `repeated` twice: the position is the declaration (the `struct` word, 2:1), the message names the field.
    let source = "@metal\nstruct S {\n    repeated: u8,\n    repeated: u16\n}\nfn main() {\n    return 0\n}\n";
    rejected("metal", source, "2:1", &["repeated"]);
}

#[test]
fn diagnostic_empty_struct() {
        // `struct Empty {}`: the position is the declaration (2:1), the message names the struct.
    let source = "@metal\nstruct Empty {}\nfn main() {\n    return 0\n}\n";
    rejected("metal", source, "2:1", &["Empty"]);
}

#[test]
fn diagnostic_duplicate_struct_name() {
        // The second `struct Same`: the position is the second declaration (3:1), the message names it.
    let source = "@metal\nstruct Same { a: u8 }\nstruct Same { b: u16 }\nfn main() {\n    return 0\n}\n";
    rejected("metal", source, "3:1", &["Same"]);
}

#[test]
fn diagnostic_struct_containing_itself_by_value() {
        // `struct Itself { a: u8, k: Itself }`: the position is the declaration (2:1), the message names the struct.
    let source = "@metal\nstruct Itself { a: u8, k: Itself }\nfn main() {\n    return 0\n}\n";
    rejected("metal", source, "2:1", &["Itself"]);
}

#[test]
fn diagnostic_struct_containing_itself_in_array() {
        // A `[Ring; 2]` field also contains it by value: position 2:1.
    let source = "@metal\nstruct Ring { d: [Ring; 2] }\nfn main() {\n    return 0\n}\n";
    rejected("metal", source, "2:1", &["Ring"]);
}

#[test]
fn diagnostic_struct_copy_let() {
        // `let c = h`: a struct is not copied; the position is the value `h` (5:13), the message suggests a pointer.
    let source = "@metal\nstruct S { a: u8 }\nfn main() {\n    let h: S\n    let c = h\n    return 0\n}\n";
    rejected("metal", source, "5:13", &["pointer"]);
}

#[test]
fn diagnostic_array_assignment() {
        // `a = b` between two arrays: the position is the value `b` (5:9), the message suggests a pointer.
    let source = "@metal\nfn main() {\n    let a: [u8; 4]\n    let b: [u8; 4]\n    a = b\n    return 0\n}\n";
    rejected("metal", source, "5:9", &["pointer"]);
}

#[test]
fn diagnostic_struct_by_value_parameter() {
        // `fn f(s: S)`: the position is the parameter name `s` (3:6), the message suggests a pointer.
    let source = "@metal\nstruct S { a: u8 }\nfn f(s: S) {\n    return 0\n}\nfn main() {\n    return 0\n}\n";
    rejected("metal", source, "3:6", &["pointer"]);
}

#[test]
fn diagnostic_array_by_value_parameter() {
        // `fn f(d: [u8; 4])`: the position is the parameter name `d` (2:6).
    let source = "@metal\nfn f(d: [u8; 4]) {\n    return 0\n}\nfn main() {\n    return 0\n}\n";
    rejected("metal", source, "2:6", &["pointer"]);
}

// ───────────────────────── Strings and argv ─────────────────────────

#[test]
fn string_is_u8_pointer() {
    // Dize literali `*u8`: "abc"[2] = 'c' = 99.
    typed_runs("sys", "@sys\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    return s[2]\n}\n", 99, "\"abc\"[2] = 99");
}

#[test]
fn argv_is_u8_pointer() {
        // `argv(0) → *u8`: the first byte of the program path is not zero → 1.
    typed_runs("sys", "@sys\nfn main() -> u64 {\n    let a: *u8 = argv(0)\n    return a[0] != 0\n}\n", 1, "argv(0)[0] ≠ 0");
}

#[test]
fn string_to_word_implicit() {
        // `*u8 → word` is implicit in every layer: load8("abc" + 1) = 'b' = 98.
    typed_runs("sys", "@sys\nfn main() -> u64 {\n    let w: word = \"abc\"\n    return load8(w + 1)\n}\n", 98, "'b' = 98");
}

#[test]
fn string_old_load8_unbroken() {
        // The old usage `load8("A")` also passes in @sys: 65 (u8 → u64 return is implicit).
    typed_runs("sys", "@sys\nfn main() -> u64 {\n    return load8(\"A\")\n}\n", 65, "'A' = 65");
}

#[test]
fn string_old_usage_in_metal() {
        // Untyped @metal: load8("xyz") + len("xyz") = 120 + 3 = 123.
    typed_runs("metal", "@metal\nfn main() {\n    return load8(\"xyz\") + len(\"xyz\")\n}\n", 123, "120 + 3 = 123");
}

#[test]
fn string_to_u64_rejected() {
        // `*u8` → u64 is not implicit (only to word): the position is the value (3:18), the message names `*u8` and `u64`.
    rejected("sys", "@sys\nfn main() -> u64 {\n    let u: u64 = \"abc\"\n    return u\n}\n", "3:18", &["*u8", "u64"]);
}

#[test]
fn argv_to_u32_pointer_rejected() {
        // `argv(0)` is `*u8`; it does not pass implicitly to `*u32` (3:19).
    rejected("sys", "@sys\nfn main() -> u64 {\n    let q: *u32 = argv(0)\n    return 0\n}\n", "3:19", &["*u8", "*u32"]);
}

// ───────────────────────── Gerileme ─────────────────────────

/// Builds the project with `list`; returns the binary.
fn build(dir: &Path, list: &str) -> Vec<u8> {
    set_list(dir, list);
    let o = command("compile", dir);
        assert!(o.status.success() && o.stderr.is_empty(), "must build without diagnostics with `{list}`: {}", out(&o));
    let name = dir.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::read(dir.join("target").join(name)).unwrap()
}

/// Writes the binary to an executable temporary file; returns its path.
fn write_binary(b: &[u8]) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
        let path = temp_dir("binary").join("p");
    std::fs::write(&path, b).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

#[test]
fn regression_byte_identical_without_contract() {
        // The M4-2 byte-identity program: `[]` and `[types, while, for]` still give the same binary; exit 36.
    let a = build(&copy_project("regression"), "[]");
    let b = build(&copy_project("regression"), "[types, while, for]");
        assert_eq!(a, b, "`types` must not change the binary of an untyped program");
    let o = Command::new(write_binary(&b)).output().unwrap();
        assert_eq!(o.status.code(), Some(36), "35 + 7 − 7 + 21 − 21 + 1 must be 36");
}

#[test]
fn regression_unused_struct_leaves_binary_unchanged() {
        // The same program + an unused `struct`: the declaration is dropped, the binary equals the one without the declaration.
    let a = build(&copy_project("regression"), "[types, while, for]");
    let b = build(&case("regression", "with_struct_decl"), "[types, while, for]");
        assert_eq!(a, b, "an unused struct declaration must leave no trace in the binary");
}

#[test]
fn regression_m42_typed_program() {
        // The same as `tests/m42/wrap/cases/u8.erkin`: the u8 wrap checks still return 0.
    case_passes("regression", "typed_m42");
}

// ───────────────────────── Without a contract ─────────────────────────

#[test]
fn no_contract_struct_e0006() {
        // `contracts = []`: `struct` does not exist in the core; E0006, the position is the word (2:1).
    let dir = new_project("metal", "[]", "@metal\nstruct S { a: u8 }\nfn main() {\n    return 0\n}\n");
    let e = diagnosed(&command("check", &dir), &dir);
        assert!(e.contains("E0006") && e.contains("struct"), "E0006 and `struct`: {e}");
    assert!(e.contains("p.erkin:2:1\n"), "position 2:1: {e}");
}

#[test]
fn no_contract_field_e0053() {
        // `x.a` without a contract is E0053, the position is the base `x` (4:12), with a `types` hint.
    let dir = new_project("metal", "[]", "@metal\nfn main() {\n    let x = 1\n    return x.a\n}\n");
    let e = diagnosed(&command("check", &dir), &dir);
        assert!(e.contains("E0053") && e.contains("types"), "E0053 and the `types` hint: {e}");
    assert!(e.contains("p.erkin:4:12\n"), "position 4:12: {e}");
}

#[test]
fn no_contract_index_e0053() {
        // `x[0]` without a contract is E0053, the position is the base `x` (4:12).
    let dir = new_project("metal", "[]", "@metal\nfn main() {\n    let x = 1\n    return x[0]\n}\n");
    let e = diagnosed(&command("check", &dir), &dir);
    assert!(e.contains("E0053") && e.contains("p.erkin:4:12\n"), "E0053, position 4:12: {e}");
}
