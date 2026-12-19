//! M5 Task 3: `uncle` with multi-file projects. Each test builds a real project in a temporary directory
//! (`src/config.erkin`, the entry file and the other `src/*.erkin` files) and
//! runs the `uncle` binary.
//!
//! Diagnostic positions were counted by hand from the source: the `FnDef` position is the `fn` word, the call position
//! is the start of the function name, the position of a `use` name is the start of the name.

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
    let d = std::env::temp_dir().join(format!("uncle-m5k-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("contracts/ must exist at the repo root")
}

/// The install directory is the repo's `contracts/`; the user directory is an empty temporary directory.
fn uncle(sub: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts_dir())
        .env("ERKIN_HOME", home)
        .arg(sub)
        .arg(dir)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Builds project `p`: `files` (name relative to `src/`, content) and config.
fn project(tag: &str, layer: &str, contracts_list: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    std::fs::create_dir_all(dir.join("src/contracts")).unwrap();
    let config = format!("layer = {layer}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = {contracts_list}\n");
    std::fs::write(dir.join("src/config.erkin"), config).unwrap();
    for (name, content) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

/// Runs the project; if there is a compile diagnostic it fails with its message.
fn run_exit(dir: &Path) -> i32 {
    let o = uncle("run", dir);
    assert!(o.status.code() != Some(2) || o.stderr.is_empty(), "compile diagnostic: {}", out(&o));
    o.status.code().expect("must not die by a signal")
}

/// The build must give a diagnostic: exit 2, empty stdout, no output file written.
fn expect_diag(dir: &Path) -> String {
    let o = uncle("compile", dir);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
    assert!(!dir.join("target/p").exists(), "no output must be written on a diagnostic");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// The diagnostic code and the exact `--> <dir>/src/<path>` position.
fn at_position(err: &str, code: &str, dir: &Path, place: &str) {
    assert!(err.starts_with(&format!("error[{code}]")), "{code} was expected: {err}");
    let want = format!("  --> {}/src/{place}\n", dir.display());
    assert!(err.contains(&want), "the position `{want}` was expected: {err}");
}

#[test]
fn two_files_pub_call() {
    let dir = project(
        "pub",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "@metal\n\npub fn twice(x) {\n    return x * 2\n}\n"),
            ("src/p.erkin", "@metal\nuse a\n\nfn main() {\n    return twice(21)\n}\n"),
        ],
    );
    assert_eq!(run_exit(&dir), 42, "the pub function of a must be called");
    let o = uncle("check", &dir);
    assert_eq!(o.status.code(), Some(0), "check must pass: {}", out(&o));
}

#[test]
fn same_private_name_in_two_files() {
    // The same private fn and static in two files; each file sees its own: 30 + 12.
    let a = "static s[8]\n\npub fn a_deger() {\n    store64(s, 30)\n    return helper() + load64(s)\n}\n\nfn helper() {\n    return 0\n}\n";
    let b = "static s[8]\n\npub fn b_deger() {\n    store64(s, 2)\n    return helper() + load64(s)\n}\n\nfn helper() {\n    return 10\n}\n";
    let p = "use a, b\n\nfn main() {\n    return a_deger() + b_deger()\n}\n";
    let dir = project("private", "metal", "[]", &[("src/a.erkin", a), ("src/b.erkin", b), ("src/p.erkin", p)]);
    assert_eq!(run_exit(&dir), 42, "each file must see its own private name");
}

#[test]
fn use_cycle_is_allowed() {
    // a uses b and b uses a; recursion across files: f(3) = g(2)+1 = f(1)+2 = g(0)+3 = 3.
    let a = "use b\n\npub fn f(n) {\n    if n == 0 {\n        return 0\n    }\n    return g(n - 1) + 1\n}\n";
    let b = "use a\n\npub fn g(n) {\n    if n == 0 {\n        return 0\n    }\n    return f(n - 1) + 1\n}\n";
    let p = "use a\n\nfn main() {\n    return f(3)\n}\n";
    let dir = project("cycle", "metal", "[]", &[("src/a.erkin", a), ("src/b.erkin", b), ("src/p.erkin", p)]);
    assert_eq!(run_exit(&dir), 3);
}

#[test]
fn not_used_e0058() {
    let dir = project(
        "e58",
        "metal",
        "[]",
        &[("src/a.erkin", "pub fn f() {\n    return 1\n}\n"), ("src/p.erkin", "fn main() {\n    return f()\n}\n")],
    );
    let err = expect_diag(&dir);
    at_position(&err, "E0058", &dir, "p.erkin:2:12");
    assert!(err.contains("add `use a`"), "a hint was expected: {err}");
}

#[test]
fn private_name_e0059() {
    let dir = project(
        "e59",
        "metal",
        "[]",
        &[("src/a.erkin", "fn hidden() {\n    let r = hidden()\n    return r\n}\n"), ("src/p.erkin", "use a\n\nfn main() {\n    return hidden()\n}\n")],
    );
    let err = expect_diag(&dir);
    at_position(&err, "E0059", &dir, "p.erkin:4:12");
    assert!(err.contains("`hidden` is private to the file `a`"), "{err}");
}

#[test]
fn private_static_e0059() {
    let dir = project(
        "e59s",
        "metal",
        "[]",
        &[("src/a.erkin", "static table[8]\n"), ("src/p.erkin", "use a\n\nfn main() {\n    return load8(table)\n}\n")],
    );
    let err = expect_diag(&dir);
    at_position(&err, "E0059", &dir, "p.erkin:4:18");
}

#[test]
fn pub_clash_e0060() {
    let dir = project(
        "e60",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn shared() {\n    return 1\n}\n"),
            // Since step 4.5 two `pub` names clash only when one file `use`s the other (design §1.6).
            ("src/b.erkin", "use a\n\npub fn shared() {\n    return 2\n}\n"),
            ("src/p.erkin", "fn main() {\n    return 0\n}\n"),
        ],
    );
    let err = expect_diag(&dir);
    // The order is deterministic: entry 0, then a, b by name; the second definition is reported, the first is in the message.
    at_position(&err, "E0060", &dir, "b.erkin:3:5");
    assert!(err.contains("src/a.erkin:1:5"), "the other position was expected: {err}");
}

#[test]
fn ambiguous_name_e0061() {
    let dir = project(
        "e61",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn shared() {\n    return 1\n}\n"),
            ("src/p.erkin", "use a\n\nfn shared() {\n    return 2\n}\n\nfn main() {\n    return shared()\n}\n"),
        ],
    );
    let err = expect_diag(&dir);
    at_position(&err, "E0061", &dir, "p.erkin:3:1");
    assert!(err.contains("`a`"), "{err}");
}

#[test]
fn missing_file_e0056() {
    let dir = project("e56", "metal", "[]", &[("src/p.erkin", "use a, missing\n\nfn main() {\n    return 0\n}\n"), ("src/a.erkin", "\n")]);
    let err = expect_diag(&dir);
    at_position(&err, "E0056", &dir, "p.erkin:1:8");
    assert!(err.contains("src/missing.erkin"), "the searched path was expected: {err}");
}

#[test]
fn use_self_e0057() {
    let dir = project("e57", "metal", "[]", &[("src/p.erkin", "use p\n\nfn main() {\n    return 0\n}\n")]);
    let err = expect_diag(&dir);
    at_position(&err, "E0057", &dir, "p.erkin:1:5");
}

#[test]
fn main_in_other_file_e0062() {
    let dir = project(
        "e62",
        "metal",
        "[]",
        &[("src/a.erkin", "\nfn main() {\n    return 1\n}\n"), ("src/p.erkin", "fn main() {\n    return 0\n}\n")],
    );
    let err = expect_diag(&dir);
    at_position(&err, "E0062", &dir, "a.erkin:2:1");

    let dir = project("e62p", "metal", "[]", &[("src/p.erkin", "pub fn main() {\n    return 0\n}\n")]);
    let err = expect_diag(&dir);
    // The parser rejects it, the position is the `main` name (Task 1).
    at_position(&err, "E0062", &dir, "p.erkin:1:8");
}

#[test]
fn main_not_visible_from_other_file() {
    // The entry file can be `use`d but its `main` is not exposed to other files.
    let dir = project(
        "e62g",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "use p\n\npub fn f() {\n    return main()\n}\n"),
            ("src/p.erkin", "fn main() {\n    return 0\n}\n"),
        ],
    );
    let err = expect_diag(&dir);
    at_position(&err, "E0059", &dir, "a.erkin:4:12");
}

#[test]
fn unrecognised_file_e0063() {
    let entry = ("src/p.erkin", "fn main() {\n    return 0\n}\n");
    let dir = project("e63t", "metal", "[]", &[entry, ("src/notes.txt", "not\n")]);
    let err = expect_diag(&dir);
    assert!(err.starts_with("error[E0063]") && err.contains("notes.txt"), "{err}");

    // B1: a subdirectory is free; a directory whose name is not an identifier is still E0063.
    let dir = project("e63d", "metal", "[]", &[entry, ("src/sub-dizin/x.erkin", "\n")]);
    let err = expect_diag(&dir);
    assert!(err.starts_with("error[E0063]") && err.contains("`src/sub-dizin`"), "{err}");

    let dir = project("e63a", "metal", "[]", &[entry, ("src/bad-name.erkin", "\n")]);
    let err = expect_diag(&dir);
    assert!(err.starts_with("error[E0063]") && err.contains("bad-name.erkin"), "{err}");

    // `src/contracts/` and `config.erkin` are recognised; so is an `.erkin` file.
    let dir = project("e63ok", "metal", "[]", &[entry, ("src/contracts/mine.erkin", "\n")]);
    assert_eq!(run_exit(&dir), 0);
}

#[test]
fn diagnostic_in_the_right_file() {
    let entry = ("src/p.erkin", "use b\n\nfn main() {\n    return f()\n}\n");
    // A syntax error in b.
    let dir = project("yol1", "metal", "[]", &[entry, ("src/b.erkin", "pub fn f() {\n    return )\n}\n")]);
    let err = expect_diag(&dir);
    at_position(&err, "E0005", &dir, "b.erkin:2:12");

    // A lowering error (undefined name) in b.
    let dir = project("yol2", "metal", "[]", &[entry, ("src/b.erkin", "pub fn f() {\n    return missing\n}\n")]);
    let err = expect_diag(&dir);
    at_position(&err, "E0007", &dir, "b.erkin:2:12");

    // A `program` hook (types) diagnostic in b.
    let entry_typed = ("src/p.erkin", "use b\n\nfn main() -> u64 {\n    return f()\n}\n");
    let b = ("src/b.erkin", "pub fn f() -> u64 {\n    let x: yokturu = 1\n    return x\n}\n");
    let dir = project("yol3", "sys", "[]", &[entry_typed, b]);
    let err = expect_diag(&dir);
    assert!(err.contains(&format!("  --> {}/src/b.erkin:2:", dir.display())), "the path must be b: {err}");

    // A contract expansion diagnostic in b (the `while` condition is missing).
    let dir = project("yol4", "metal", "[]", &[entry, ("src/b.erkin", "pub fn f() {\n    while {\n    }\n    return 0\n}\n")]);
    let err = expect_diag(&dir);
    assert!(err.contains(&format!("  --> {}/src/b.erkin:2:", dir.display())), "the path must be b: {err}");
}

#[test]
fn internal_prefix_not_visible() {
    // A private name is renamed internally; the user sees their own name in the diagnostic.
    let dir = project(
        "onek",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn f() {\n    return helper(1, 2)\n}\n\nfn helper(x) {\n    return x\n}\n"),
            ("src/p.erkin", "use a\n\nfn main() {\n    return f()\n}\n"),
        ],
    );
    let err = expect_diag(&dir);
    at_position(&err, "E0009", &dir, "a.erkin:2:12");
    assert!(err.contains("`helper`") && !err.contains('$'), "the internal prefix must not show: {err}");

    // In the diagnostic of the `program` hook (types) too.
    let dir = project(
        "onek2",
        "sys",
        "[]",
        &[
            ("src/a.erkin", "pub fn f() -> u64 {\n    return hidden()\n}\n\nfn hidden() {\n    let r = hidden()\n    return r\n}\n"),
            ("src/p.erkin", "use a\n\nfn main() -> u64 {\n    return f()\n}\n"),
        ],
    );
    let err = expect_diag(&dir);
    assert!(err.contains("`hidden`") && !err.contains('$'), "the internal prefix must not show: {err}");
    // (an inferred result that cannot be known: the call to itself before the first `return`, 6:13)
    assert!(err.contains(&format!("  --> {}/src/a.erkin:6:13", dir.display())), "{err}");
}

#[test]
fn local_name_does_not_shadow_other_files_pub_name() {
    // b does not `use` a; its local `f` does not clash with a's pub `f`.
    let dir = project(
        "local",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn f() {\n    return 40\n}\n"),
            ("src/b.erkin", "pub fn g() {\n    let f = 2\n    return f\n}\n"),
            ("src/p.erkin", "use a, b\n\nfn main() {\n    return f() + g()\n}\n"),
        ],
    );
    assert_eq!(run_exit(&dir), 42);
}

#[test]
fn layer_per_file() {
    let entry = ("src/p.erkin", "@metal\nuse a\n\nfn main() {\n    return f()\n}\n");
    let a = ("src/a.erkin", "@sys\n\npub fn f() -> u64 {\n    return 7\n}\n");
    let dir = project("layer1", "metal", "[]", &[entry, a]);
    let err = expect_diag(&dir);
    at_position(&err, "E0011", &dir, "a.erkin:1:1");

    let dir = project("layer2", "sys", "[]", &[entry, a]);
    assert_eq!(run_exit(&dir), 7, "config sys, files metal and sys: must compile");
}

#[test]
fn test_file_use() {
    let dir = project(
        "test",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn twice(x) {\n    return helper(x)\n}\n\nfn helper(x) {\n    return x * 2\n}\n"),
            ("src/p.erkin", "use a\n\npub fn one() {\n    return 1\n}\n\nfn main() {\n    return twice(5)\n}\n"),
            // A test file may carry the same name as a module in src; its own private `helper` does not clash with a's.
            ("tests/a.erkin", "// expected-exit: 43\nuse a, p\n\nfn main() {\n    return twice(21) + helper()\n}\n\nfn helper() {\n    return one() - 0\n}\n"),
            ("tests/b.erkin", "// expected-exit: 0\n\nfn main() {\n    return 0\n}\n"),
        ],
    );
    let o = uncle("test", &dir);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "the tests must pass: {s}");
    assert!(s.contains("ok   a") && s.contains("ok   b") && s.contains("2/2 passed"), "{s}");
}

#[test]
fn test_file_diagnostic_in_the_right_file() {
    let dir = project(
        "testyol",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn f() {\n    return missing\n}\n"),
            ("src/p.erkin", "fn main() {\n    return 0\n}\n"),
            ("tests/t.erkin", "// expected-exit: 0\nuse a\n\nfn main() {\n    return f()\n}\n"),
        ],
    );
    let o = uncle("test", &dir);
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    at_position(&err, "E0007", &dir, "a.erkin:2:12");
}

#[test]
fn static_with_initial_value_end_to_end() {
    let dir = project("init", "metal", "[]", &[("src/p.erkin", "static t[4] = [5, 6, 7, 8]\n\nfn main() {\n    return load8(t + 3)\n}\n")]);
    assert_eq!(run_exit(&dir), 8);
    // A private static with an initial value in another file.
    let dir = project(
        "init2",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "static t[4] = [1, 2, 3]\n\npub fn read_at(i) {\n    return load8(t + i)\n}\n"),
            ("src/p.erkin", "use a\n\nstatic t[2] = [40, 0]\n\nfn main() {\n    return load8(t) + read_at(1) + read_at(3)\n}\n"),
        ],
    );
    assert_eq!(run_exit(&dir), 42);
}

/// FNV-1a 64; for comparing the identity of binaries.
fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Copies project `tests/<path>` to a temporary directory and builds it; the (length, FNV-1a) pair of the binary.
fn compile_digest(path: &str) -> (usize, u64) {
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
    let to = temp_dir("bytes").join(&name);
    rec(&root().join("tests").join(path), &to);
    let o = uncle("compile", &to);
    assert_eq!(o.status.code(), Some(0), "{path} derlenmeli: {}", out(&o));
    let bytes = std::fs::read(to.join("target").join(&name)).unwrap();
    (bytes.len(), fnv(&bytes))
}

#[test]
fn single_file_byte_identical() {
    // The expected values were measured with the uncle from before M5 Task 3 (`main` 7967b7d): merging must
    // change nothing in a single-file project. The values were re-measured when the ELF writer became compact
    // (no zero padding up to page boundaries; sizes went from 4096/4096/4096/12350 to 400/642/1953/9801), because
    // that change legitimately alters every file's bytes; from then on they freeze the compact layout. Step 4.6 task 1 (operand cache, short encodings) changed the machine code
    // on purpose and they were re-measured again (before: 400 / 642 / 1953 / 9801 bytes).
    let expected: &[(&str, (usize, u64))] = &[
        ("m3/loop", (267, 9226544535727719895)) /* task 2: was 14162572962275808255 */,
        ("m4/buffer", (368, 12116238033826913959)),
        ("m42/basic/mixed", (1108, 14134494492322712894)) /* task 2: was (1090, 17030307007107712078) */,
        ("m43/sha256", (5271, 9899184915778842570)) /* task 2: was (5263, 15004511872305280281) */,
    ];
    for (path, want) in expected {
        assert_eq!(compile_digest(path), *want, "{path}: the binary must not change");
    }
}
