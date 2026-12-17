//! Basic tests of M4-3 task 1: the `types` contract gives meaning to structs (C layout), arrays,
//! pointers, `e.f`/`e[i]` access (including automatic pointers), typed `static`s and
//! valueless `let`; it rejects an unknown field and pointer arithmetic in `@app`.
//! Environment variables are given only to the child process.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Repository root (`crates/uncle` is two levels up).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
        // The counter keeps the directories of two tests that pick the same tag apart.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m43t-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
        std::fs::canonicalize(root().join("contracts")).expect("contracts/ must exist at the repository root")
}

/// The install directory is the repository's `contracts/`; the user directory is an empty temporary directory.
fn uncle() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"));
    c.env("UNCLE_CONTRACTS_DIR", contracts_dir()).env("ERKIN_HOME", temp_dir("home"));
    c
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Copies the `tests/m43/basic/<name>` project (without cache/target) into a temporary directory.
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
    rec(&root().join("tests/m43/basic").join(name), &to);
    to
}

/// Copies the `types_project` project and writes `source` as its entry; if `list` is given it replaces the list in the config.
fn types_project(source: &str, list: Option<&str>) -> PathBuf {
    let dir = copy_project("type");
    std::fs::write(dir.join("src/type.erkin"), source).unwrap();
    if let Some(l) = list {
        let path = dir.join("src/config.erkin");
        let cfg = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, cfg.replace("contracts = [types]", &format!("contracts = {l}"))).unwrap();
    }
    dir
}

fn command(alt: &str, dir: &Path) -> Output {
    uncle().arg(alt).arg(dir).output().unwrap()
}

/// Runs `source` with `contracts = [types]` and returns the exit code.
fn run_exit(source: &str) -> i32 {
    let o = command("run", &types_project(source, None));
        assert!(o.stderr.is_empty(), "there must be no diagnostic: {}", out(&o));
        o.status.code().unwrap_or_else(|| panic!("no exit code: {}", out(&o)))
}

/// A diagnostic is expected: exit 2, empty stdout, no output file written; stderr is returned.
fn diagnose(source: &str) -> String {
    let dir = types_project(source, None);
    let o = command("compile", &dir);
        assert_eq!(o.status.code(), Some(2), "the diagnostic exit code must be 2: {}", out(&o));
        assert!(o.stdout.is_empty(), "stdout must be empty: {}", out(&o));
        assert!(!dir.join("target").exists(), "no output may be written on a diagnostic");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// A program with many checks: it must return 0; any other value is the number of the check that failed.
fn passes(source: &str, reason: &str) {
        assert_eq!(run_exit(source), 0, "{reason}: the exit code is the number of the failed check");
}

#[test]
fn struct_layout() {
        // a@0, b@4 (u32 alignment), c@8; size 12 (a multiple of alignment 4): the element stride in `[S; 2]` is 12.
    passes(
        "@metal
struct S { a: u8, b: u32, c: u16 }
static tab: [S; 2]
fn main() {
    let s: S
    s.a = 1
    s.b = 7
    s.c = 0xBEEF
    if load32(&s as word + 4) != 7 { return 1 }
    if load16(&s as word + 8) != 0xBEEF { return 2 }
    if load8(&s as word) != 1 { return 3 }
    if (&tab[1] as word) - (&tab[0] as word) != 12 { return 4 }
    tab[1].c = 5
    if load16(&tab as word + 20) != 5 { return 5 }
    return 0
}
",
                "C layout",
    );
}

#[test]
fn nested_struct_and_array() {
        // In: x@0, y@2 (3 bytes), size 6 (alignment 2). Out: a@0, i@2 (i.y@4), z@8, size 12.
    passes(
        "@metal
struct In {
    x: u16
    y: [u8; 3]
}
struct Out { a: u8, i: In, z: u32 }
fn main() {
    let o: Out
    o.i.y[2] = 9
    o.z = 0x01020304
    o.i.x = 0x1234
    if load8(&o as word + 6) != 9 { return 1 }
    if load32(&o as word + 8) != 0x01020304 { return 2 }
    if load16(&o as word + 2) != 0x1234 { return 3 }
    if o.i.y[2] != 9 { return 4 }
    if (&o.i.y as word) - (&o as word) != 4 { return 5 }
    return 0
}
",
                "nested struct and array offsets",
    );
}

#[test]
fn signed_field_read() {
    passes(
        "@metal
struct T { v: i8, w: i16 }
fn main() {
    let t: T
    t.v = -3
    t.w = -300
    if (t.v as i64) >= 0 { return 1 }
    if t.w as i64 != -300 { return 2 }
    if load8(&t as word) != 253 { return 3 }
    return 0
}
",
                "i8/i16 field reads sign-extend, writes store the low bytes",
    );
}

#[test]
fn pointer_with_field() {
    passes(
        "@metal
struct S { a: u8, b: u32 }
fn set(p: *S, v: u32) {
    p.b = v
    return 0
}
fn main() {
    let s: S
    let p: *S = &s
    p.b = 5
    if s.b != 5 { return 1 }
    set(&s, 9)
    if p.b != 9 { return 2 }
    if &p.b as word != &s.b as word { return 3 }
    return 0
}
",
                "field access through a pointer gives the same address as through the struct",
    );
}

#[test]
fn array_and_pointer_index() {
    passes(
        "@metal
fn main() {
    let a: [u32; 4]
    a[2] = 11
    let q: *u32 = &a
    if q[2] != 11 { return 1 }
    if (q + 2)[0] != 11 { return 2 }
    let pa: *[u32; 4] = &a
    if pa[2] != 11 { return 3 }
    q[3] = 0xFFFFFFFF
    if a[3] != 0xFFFFFFFF { return 4 }
    if load32(&a as word + 12) != 0xFFFFFFFF { return 5 }
    return 0
}
",
                "array, *T and *[T; N] indexing give the same element",
    );
}

#[test]
fn typed_static() {
    passes(
        "@metal
static say: u32
static tab: [u16; 8]
fn artir() {
    say = say + 1
    return 0
}
fn main() {
    artir()
    artir()
    tab[7] = 3
    if say != 2 { return 1 }
    if tab[7] != 3 { return 2 }
    if load16(&tab as word + 14) != 3 { return 3 }
    return 0
}
",
                "typed scalar static lowers to load/store, static array to static_buf",
    );
}

#[test]
fn valueless_scalar_let() {
        assert_eq!(run_exit("@metal\nfn main() {\n    let x: u32\n    return x\n}\n"), 0, "a valueless typed let must start at zero");
}

#[test]
fn string_u8_pointer() {
    let k = run_exit("@sys\nfn main() -> u64 {\n    let s: *u8 = \"ab\"\n    let a: *u8 = argv(0)\n    if a[0] == 0 {\n        return 1\n    }\n    return s[1] as u64\n}\n");
        assert_eq!(k, 98, "a string must be *u8, s[1] = 'b' = 98");
}

#[test]
fn unknown_field_diagnostic() {
    let e = diagnose("@metal\nstruct H { n: u32 }\nfn main() {\n    let h: H\n    return h.missing\n}\n");
        assert!(e.contains("E0045") && e.contains("types"), "E0045 of the types contract expected: {e}");
        assert!(e.contains("`missing`") && e.contains("`H`"), "the message must name the field and the struct: {e}");
        assert!(e.contains("type.erkin:5:12\n"), "the position must be the field node: {e}");
}

#[test]
fn app_pointer_arithmetic() {
    let e = diagnose("@app\nfn f(p: *u32) -> u32 {\n    return (p + 1)[0]\n}\nfn main() -> u64 {\n    return 0\n}\n");
        assert!(e.contains("E0045") && e.contains("types"), "E0045 of the types contract expected: {e}");
        assert!(e.contains("`@app`"), "the message must mention `@app`: {e}");
        assert!(e.contains("type.erkin:3:13\n"), "the position must be the binary node: {e}");
    let k = run_exit("@app\nfn f(p: *u32) -> u32 {\n    return p[1]\n}\nfn main() -> u64 {\n    let a: [u32; 2]\n    a[1] = 7\n    return f(&a) as u64\n}\n");
        assert_eq!(k, 7, "p[i] must be free in @app");
}

// ── Task 3: the four cases Task 2 called "not tested" ──

#[test]
fn scalar_static_address() {
        // `&s` (typed scalar static) → `*u32`; the name itself is the address, reads/writes see the same memory.
    let k = run_exit("@sys\nstatic s: u32\nfn main() -> u64 {\n    let p: *u32 = &s\n    p[0] = 41\n    s = s + 1\n    return p[0] as u64\n}\n");
        assert_eq!(k, 42, "a value written through &s must be read through s, and one written to s through p");
}

#[test]
fn struct_returning_function_diagnostic() {
    let e = diagnose("@sys\nstruct S { a: u8 }\nfn f() -> S {\n    return 0\n}\nfn main() -> u64 {\n    return 0\n}\n");
        assert!(e.contains("E0045") && e.contains("types"), "E0045 of the types contract expected: {e}");
        assert!(e.contains("`f`") && e.contains("`S`") && e.contains("pointer"), "the message must name the function, the type and suggest a pointer: {e}");
        assert!(e.contains("type.erkin:3:1\n"), "the position must be the function: {e}");
}

#[test]
fn struct_comparison_diagnostic() {
    let e = diagnose("@sys\nstruct S { a: u8 }\nfn main() -> u64 {\n    let h: S\n    if h == 0 {\n        return 1\n    }\n    return 0\n}\n");
        assert!(e.contains("`S`") && e.contains("pointer"), "the message must name the struct and suggest a pointer: {e}");
        assert!(e.contains("type.erkin:5:8\n"), "the position must be the binary node: {e}");
    let e = diagnose("@sys\nfn main() -> u64 {\n    let a: [u8; 4]\n    let x = a + 1\n    return 0\n}\n");
        assert!(e.contains("`[u8; 4]`"), "the message must name the array type as written: {e}");
        assert!(e.contains("type.erkin:4:13\n"), "the position must be the binary node: {e}");
}

#[test]
fn struct_to_word_parameter_diagnostic() {
        // An untyped (`word`) parameter cannot take a struct by value either: a pointer is suggested, the position is the argument.
    let e = diagnose("@metal\nstruct S { a: u8 }\nfn g(x) {\n    return x\n}\nfn main() {\n    let h: S\n    return g(h)\n}\n");
        assert!(e.contains("`S`") && e.contains("pointer"), "the message must name the struct and suggest a pointer: {e}");
        assert!(e.contains("type.erkin:8:14\n"), "the position must be the argument: {e}");
}
