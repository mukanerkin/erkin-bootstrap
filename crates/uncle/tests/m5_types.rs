//! M5 Task 4: the typed `static` with an initial value of the `types` contract (design m5-thomas-hazirlik §3).
//! Single-file projects only; multiple files (layer per file, `pub struct`) are the job of Task 5.
//!
//! The expected bytes are computed by hand from the little-endian layout. Positions are
//! `p.erkin:line:column`, matched exactly; the columns were counted by hand on the source line.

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
    let d = std::env::temp_dir().join(format!("uncle-m5t-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The install directory is the repo's `contracts/`; the user directory is an empty temporary directory.
fn command(sub: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    let contracts = std::fs::canonicalize(root().join("contracts")).expect("contracts/ must exist at the repo root");
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", home)
        .arg(sub)
        .arg(dir)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Temporary project `p`: config layer `sys`, contract `types`, entry `source`.
fn new_project(source: &str) -> PathBuf {
    let dir = temp_dir("p").join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types]\n").unwrap();
    std::fs::write(dir.join("src/p.erkin"), source).unwrap();
    dir
}

/// `uncle run` must exit with 0 and give no diagnostic; any other value is the number of the check that failed.
fn passes(source: &str, reason: &str) {
    let o = command("run", &new_project(source));
    assert!(o.stderr.is_empty(), "there must be no diagnostic ({reason}): {}", out(&o));
    assert_eq!(o.status.code(), Some(0), "{reason}: the exit code is the number of the failed check: {}", out(&o));
}

/// The E0045 diagnostic of the `types` contract: exit 2, empty stdout, no output; the position and message parts.
fn rejects(source: &str, position: &str, parts: &[&str]) -> String {
    let dir = new_project(source);
    let o = command("check", &dir);
    assert_eq!(o.status.code(), Some(2), "the diagnostic exit code must be 2: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty: {}", out(&o));
    assert!(!dir.join("target").exists(), "no output must be written on a diagnostic");
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(e.contains("E0045") && e.contains("types"), "the E0045 diagnostic of the `types` contract: {e}");
    assert!(e.contains(&format!("p.erkin:{position}\n")), "the position must be {position}: {e}");
    for p in parts {
        assert!(e.contains(p), "the message must contain `{p}`: {e}");
    }
    e
}

#[test]
fn typed_initial_value_u32_array() {
    // 0x01020304 little endian: 04 03 02 01; 5: 05 00 00 00.
    passes(
        "@sys
static K: [u32; 2] = [0x01020304, 5]
fn main() -> u64 {
    if K[0] != 0x01020304 { return 1 }
    if K[1] != 5 { return 2 }
    let a: word = &K as word
    if load8(a) != 4 { return 3 }
    if load8(a + 3) != 1 { return 4 }
    if load32(a) != 0x01020304 { return 5 }
    if load32(a + 4) != 5 { return 6 }
    K[1] = 7
    if K[1] != 7 { return 7 }
    return 0
}
",
        "a typed array initial value must go down to little-endian bytes and be writable",
    );
}

#[test]
fn typed_initial_value_scalar() {
    // A scalar static holds the canonical 64-bit value in an 8-byte slot: -3 → 0xFFFF_FFFF_FFFF_FFFD.
    passes(
        "@sys
static s: u16 = 300
static n: i16 = -3
static w: word = 7
static z: u64 = 0xFFFFFFFFFFFFFFFF
static m: i64 = -9223372036854775808
static e: u32
fn main() -> u64 {
    if s != 300 { return 1 }
    if n != -3 { return 2 }
    if (n as word) >> 63 != 1 { return 3 }
    if w != 7 { return 4 }
    if z != 0xFFFFFFFFFFFFFFFF { return 5 }
    if (m as word) != 0x8000000000000000 { return 6 }
    if e != 0 { return 7 }
    s = s + 1
    if s != 301 { return 8 }
    let a: word = &s as word
    if load64(a) != 301 { return 9 }
    return 0
}
",
        "scalar initial values must be readable and assignable",
    );
}

#[test]
fn typed_initial_value_signed_array_and_missing_element() {
    // [i16; 3] = [-1, 2]: ff ff 02 00 00 00 (the missing element is zero).
    passes(
        "@sys
static t: [i16; 3] = [-1, 2]
static b: [u8; 4] = []
fn main() -> u64 {
    if t[0] != -1 { return 1 }
    if t[1] != 2 { return 2 }
    if t[2] != 0 { return 3 }
    let a: word = &t as word
    if load16(a) != 0xFFFF { return 4 }
    if load32(&b as word) != 0 { return 5 }
    return 0
}
",
        "signed elements are two's complement in their own width, missing elements are zero",
    );
}

#[test]
fn typed_initial_value_does_not_fit() {
    // "static b: u8 = 256": `256` is at column 16.
    rejects("@sys\nstatic b: u8 = 256\nfn main() -> u64 { return b }\n", "2:16", &["the literal `256`", "`u8`", "does not fit"]);
    // "static n: u8 = -1": `-` is at column 16.
    rejects("@sys\nstatic n: u8 = -1\nfn main() -> u64 { return n }\n", "2:16", &["the literal `-1`", "`u8`", "does not fit"]);
    // An array element: "static t: [i8; 2] = [1, 128]": `128` is at column 25.
    rejects("@sys\nstatic t: [i8; 2] = [1, 128]\nfn main() -> u64 { return 0 }\n", "2:25", &["the literal `128`", "`i8`", "does not fit"]);
}

#[test]
fn typed_initial_value_too_many_elements() {
    // "static t: [u8; 2] = [1, 2, 3]": the first extra element is `3`, at column 28.
    rejects("@sys\nstatic t: [u8; 2] = [1, 2, 3]\nfn main() -> u64 { return 0 }\n", "2:28", &["`t`", "3 items", "`[u8; 2]`"]);
}

#[test]
fn struct_initial_value_missing() {
    // "static g: S = 5": the initial value `5` is at column 15.
    rejects("@sys\nstruct S { a: u8 }\nstatic g: S = 5\nfn main() -> u64 { return 0 }\n", "3:15", &["`g`", "in M5"]);
    // A struct array too: "static h: [S; 2] = [1]": the list is at column 20.
    rejects("@sys\nstruct S { a: u8 }\nstatic h: [S; 2] = [1]\nfn main() -> u64 { return 0 }\n", "3:20", &["`h`", "in M5"]);
    // A string initial value: "static d: [u8; 4] = \"abc\"": the string is at column 21.
    rejects("@sys\nstatic d: [u8; 4] = \"abc\"\nfn main() -> u64 { return 0 }\n", "2:21", &["`d`", "string", "in M5"]);
}

#[test]
fn initial_value_form_wrong() {
    // A list for a scalar type: "static s: u32 = [1]", the list is at column 17.
    rejects("@sys\nstatic s: u32 = [1]\nfn main() -> u64 { return 0 }\n", "2:17", &["`s`", "list"]);
    // A scalar for an array: "static t: [u8; 2] = 5", `5` is at column 21.
    rejects("@sys\nstatic t: [u8; 2] = 5\nfn main() -> u64 { return 0 }\n", "2:21", &["`t`", "list"]);
    // A non-literal initial value: "static s: u32 = 1 + 2", the binary node is the start of the left operand (17).
    rejects("@sys\nstatic s: u32 = 1 + 2\nfn main() -> u64 { return 0 }\n", "2:17", &["`s`", "literal"]);
    // A name is not a literal either: "static t: [u64; 2] = [1, x]", `x` is at column 26.
    rejects("@sys\nstatic t: [u64; 2] = [1, x]\nfn main() -> u64 { return 0 }\n", "2:26", &["`t`", "literal"]);
}

// ───────────── Multiple files: a hand-merged program (merging is the job of Task 3) ─────────────
//
// Each source is parsed separately with `parse_with_file(src, expander, i)`; the items are added in order and
// `Program.files` is built by hand. Then the `program` hook of `types` runs. The private `fn`
// names in the files were already chosen to differ (renaming is in Task 3).

use erkin_core::config::ContractRef;
use erkin_meta::expand::{Expander, ExpanderFactory};
use erkin_meta::load::{load_contracts, SearchPaths};
use erkin_meta::program::run_program_hooks;
use erkin_syntax::ast::{FileInfo, Program};
use erkin_syntax::diag::Diagnostic;
use erkin_syntax::parser::parse_with_file;
use erkin_syntax::span::Span;

/// `sources[i]` becomes file `i` (module `m<i>`); the `@layer` line is the layer of the file. The config layer
/// given to the hooks is `layer` (0 metal … 3 script).
fn multi_file(sources: &[&str], layer: u64) -> Result<Program, Diagnostic> {
    let root_dir = temp_dir("multi");
    let paths = SearchPaths {
        project_src: root_dir.join("src"),
        user: None,
        install: Some(std::fs::canonicalize(root().join("contracts")).unwrap()),
    };
    let set = load_contracts(&[ContractRef::Name("types".into(), Span::new(1, 1))], &paths, &root_dir, &mut ExpanderFactory::default())
        .unwrap_or_else(|(p, d)| panic!("types must load: {}: {}", p.display(), d.message));
    let expander = Expander::new(&set, true).unwrap();
    let mut prog: Option<Program> = None;
    for (i, src) in sources.iter().enumerate() {
        let p = parse_with_file(src, &expander, i as u32).unwrap_or_else(|d| panic!("file {i} must parse: {}", d.message));
        let info = FileInfo { module: format!("m{i}"), path: format!("src/m{i}.erkin"), layer: p.layers.first().map(|(l, _)| l.clone()) };
        match &mut prog {
            None => {
                let mut p = p;
                p.files = vec![info];
                prog = Some(p);
            }
            Some(q) => {
                q.decls.extend(p.decls);
                q.statics.extend(p.statics);
                q.functions.extend(p.functions);
                q.uses.extend(p.uses);
                q.files.push(info);
            }
        }
    }
    run_program_hooks(&set, prog.unwrap(), layer)
}

/// A contract diagnostic: E0045, `line:column` in `file`, message parts.
fn multi_rejects(sources: &[&str], layer: u64, file: u32, position: (u32, u32), parts: &[&str]) {
    let e = multi_file(sources, layer).expect_err("a diagnostic was expected");
    assert_eq!(e.code, "E0045", "types diagnostic: {}", e.message);
    let sp = e.span.unwrap_or_else(|| panic!("there must be a position: {}", e.message));
    assert_eq!((sp.file, sp.line, sp.col), (file, position.0, position.1), "position: {}", e.message);
    for p in parts {
        assert!(e.message.contains(p), "the message must contain `{p}`: {}", e.message);
    }
    assert!(!e.message.contains('$'), "the internal prefix must not show: {}", e.message);
}

#[test]
fn multi_file_layer_per_file() {
    // An @metal file accepts an untyped parameter, an @sys file rejects it; config is sys (1).
    let metal = "@metal\nfn f(a) { return a }\n";
    let sys = "@sys\nfn g(b) -> u64 { return b }\n";
    multi_file(&[metal, "@metal\nfn g(b) { return b }\n"], 1).expect("two @metal files must accept an untyped parameter");
    // "fn g(b) -> u64": `b` is at column 6; the diagnostic is in file 1.
    multi_rejects(&[metal, sys], 1, 1, (2, 6), &["the type of parameter `b` must be written"]);
    // Reverse order: the @sys file is 0, the @metal file is 1 → the diagnostic is in file 0.
    multi_rejects(&["@sys\nfn h(b) -> u64 { return b }\n", metal], 1, 0, (2, 6), &["the type of parameter `b`"]);
    // A file without a layer takes the config layer: with config metal (0) an untyped parameter passes.
    multi_file(&["fn f(a) { return a }\n", "fn g(b) { return b }\n"], 0).expect("config metal: files without a layer take untyped parameters");
    multi_rejects(&["fn f(a) -> u64 { return a }\n", metal], 1, 0, (1, 6), &["the type of parameter `a`"]);
}

#[test]
fn multi_file_pub_struct_in_other_file() {
    let a = "@sys\npub struct Item { a: u8, b: u64 }\n";
    let entry = "@sys\nuse m1\nfn f(p: *Item) -> u64 { return p.b }\n";
    multi_file(&[entry, a], 1).expect("a pub struct must be usable in the file that `use`s it");
}

#[test]
fn multi_file_pub_struct_not_used() {
    // There is no `use m1`: the `pub struct` is invisible. "fn f(p: *Item) -> u64": `Item` is at column 10 (file 0).
    let a = "@sys\npub struct Item { a: u8, b: u64 }\n";
    let entry = "@sys\nfn f(p: *Item) -> u64 { return p.b }\n";
    multi_rejects(&[entry, a], 1, 0, (2, 10), &["struct `Item` is `pub` in `src/m1.erkin`; add `use m1`"]);
}

#[test]
fn multi_file_private_struct_in_other_file() {
    let a = "@sys\nstruct Item { a: u8 }\n";
    // "fn f(p: *Item) -> u64": `Item` is at column 10 (file 0).
    let entry = "@sys\nfn f(p: *Item) -> u64 { return 0 }\n";
    multi_rejects(&[entry, a], 1, 0, (2, 10), &["struct `Item` is private to `src/m1.erkin`", "`pub struct Item`"]);
}

#[test]
fn multi_file_same_private_struct_in_two_files() {
    // Two private structs with the same name do not clash; each file sees its own layout: in file 0 `b` is at offset 8,
    // in file 1 at 0.
    let d0 = "@sys\nstruct Item { a: u8, b: u64 }\nfn f(p: *Item) -> u64 { return p.b }\n";
    let d1 = "@sys\nstruct Item { b: u64 }\nfn g(p: *Item) -> u64 { return p.b }\n";
    let out = multi_file(&[d0, d1], 1).expect("a private struct with the same name in two files must not clash");
    let f = format!("{:?}", out.functions[0].body);
    let g = format!("{:?}", out.functions[1].body);
    assert!(f.contains("Int(8,"), "`b` must be at offset 8 in file 0: {f}");
    assert!(!g.contains("Int(8,"), "`b` must be at offset 0 in file 1: {g}");
    // Its own private struct comes before a `pub` struct of the same name in another file.
    let p1 = "@sys\npub struct Item { b: u64 }\n";
    let out = multi_file(&[d0, p1], 1).expect("its own private struct must come first");
    assert!(format!("{:?}", out.functions[0].body).contains("Int(8,"), "file 0 must see its own `Item`");
}

#[test]
fn multi_file_pub_struct_clash() {
    let d0 = "@sys\npub struct Item { a: u8 }\n";
    let d1 = "@sys\n\npub struct Item { b: u64 }\n";
    // The second declaration is file 1, line 3; the position is the start of the declaration, not the `struct` word.
    let e = multi_file(&[d0, d1], 1).expect_err("the same pub struct in two files must be a diagnostic");
    assert_eq!(e.code, "E0045", "{}", e.message);
    assert!(e.message.contains("`Item` is also defined as `pub struct` in `src/m0.erkin`"), "{}", e.message);
    assert_eq!(e.span.map(|s| (s.file, s.line)), Some((1, 3)), "position of the second declaration: {}", e.message);
}
