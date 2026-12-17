//! Stage 1.5 task 2: the `match` and `enum` contracts (design b15-syntax-conveniences §4).
//!
//! Every passing program runs on both targets (`x86_64-linux-elf` and `vm`) and must give the same exit
//! code. Programs report success with 0; any other value is the number of the check that failed.
//! Diagnostic tests verify the position (`file:line:column`, columns counted by hand) with `uncle check`
//! and the pieces of the message.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

/// Repository root (`crates/uncle` is two levels up).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
        // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b15k-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The installed contracts (`while`, `for`, `types`) are the repository's `contracts/`; `match`, `enum` and
/// the library come from the user tier: `ERKIN_HOME` = `packages/erkin-contracts`.
fn uncle(args: &[&str]) -> Output {
        let contracts = std::fs::canonicalize(root().join("contracts")).expect("contracts/ must exist at the repository root");
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env_remove("UNCLE_LIB_DIR")
        .env("ERKIN_HOME", common::packages())
        .args(args)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Temporary `p` project. `files`: names relative to `src/` and their content; the first must be the entry file `p.erkin`.
fn project(layer: &str, contracts_list: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir("p").join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    let config = format!("layer = {layer}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [{contracts_list}]\n");
    std::fs::write(dir.join("src/config.erkin"), config).unwrap();
    for (name, content) in files {
        std::fs::write(dir.join("src").join(name), content).unwrap();
    }
    dir
}

/// The program must exit with 0 on both targets without a diagnostic.
fn passes_dir(dir: &Path, reason: &str) {
    let d = dir.to_str().unwrap();
    for target_name in ["target:x86_64-linux-elf", "target:vm"] {
        let o = uncle(&["run", d, "with", target_name]);
                assert!(o.stderr.is_empty(), "there must be no diagnostic ({reason}, {target_name}): {}", out(&o));
                assert_eq!(o.status.code(), Some(0), "{reason} ({target_name}): the exit code is the number of the failed check: {}", out(&o));
    }
}

/// A single-file `@metal` program with `[while, for, match, enum]` must exit with 0 on both targets.
fn passes(source: &str, reason: &str) {
    passes_dir(&project("metal", "while, for, match, enum", &[("p.erkin", source)]), reason);
}

/// Contract diagnostic: exit 2, empty stdout, no output; the code, position and pieces of the message.
fn rejected_dir(dir: &Path, code: &str, position: &str, parts: &[&str]) -> String {
    let o = uncle(&["check", dir.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(2), "the diagnostic exit code must be 2: {}", out(&o));
        assert!(o.stdout.is_empty(), "stdout must be empty: {}", out(&o));
        assert!(!dir.join("target").exists(), "no output may be written on a diagnostic");
    let e = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(e.starts_with(&format!("error[{code}]")), "{code} was expected: {e}");
        assert!(e.contains(&format!("{position}\n")), "the position must be {position}: {e}");
    for p in parts {
                assert!(e.contains(p), "the message must contain `{p}`: {e}");
    }
    e
}

fn rejected(source: &str, position: &str, parts: &[&str]) -> String {
    let dir = project("metal", "while, for, match, enum", &[("p.erkin", source)]);
    rejected_dir(&dir, "E0045", &format!("p.erkin:{position}"), parts)
}

// ---- match ----

#[test]
fn match_basic() {
        // The expression is a call with side effects: every `match` must call it once.
    passes(
        "@metal
static counter[8]

fn f(x) {
    store64(counter, load64(counter) + 1)
    return x
}

fn classify(x) {
    let r = 0
    match f(x) {
        1, 2 => { r = 10 }
        3 => {
            r = 20
        }
        _ => { r = 30 }
    }
    return r
}

fn main() {
    if classify(1) != 10 { return 1 }
    if classify(2) != 10 { return 2 }
    if classify(3) != 20 { return 3 }
    if classify(7) != 30 { return 4 }
    if classify(0) != 30 { return 5 }
    if load64(counter) != 5 { return 6 }
    return 0
}
",
                "the first matching arm must run, the expression must be evaluated once",
    );
}

#[test]
fn match_without_default() {
    passes(
        "@metal
fn classify(x) {
    let r = 5
    match x {
        1 => { r = 10 }
        2 => { r = 20 }
    }
    return r
}

fn main() {
    if classify(1) != 10 { return 1 }
    if classify(2) != 20 { return 2 }
    if classify(3) != 5 { return 3 }
        // Two matches in the same function: the generated names must not clash.
    let k = 0
    match 2 { 2 => { k = k + 1 } }
    match 3 { 3 => { k = k + 1 } }
    if k != 2 { return 4 }
    return 0
}
",
                "when nothing matches no arm may run",
    );
}

#[test]
fn match_negative_pattern() {
    passes(
        "@metal
fn sign(x) {
    match x {
        -1 => { return 1 }
        0 => { return 2 }
        1 => { return 3 }
        _ => { return 4 }
    }
    return 9
}

fn main() {
    if sign(0 - 1) != 1 { return 1 }
    if sign(0) != 2 { return 2 }
    if sign(1) != 3 { return 3 }
    if sign(0 - 2) != 4 { return 4 }
    return 0
}
",
                "the -1 pattern must match minus one",
    );
}

#[test]
fn match_inside_match_and_loop() {
        // Another match and a while inside arms: labels must not clash, there must be no fall-through.
    passes(
        "@metal
fn g(a, b) {
    let r = 0
    match a {
        1 => {
            match b {
                1 => { r = 11 }
                _ => { r = 19 }
            }
        }
        2 => {
            let i = 0
            while i < b {
                r = r + 2
                i = i + 1
            }
        }
    }
    return r
}

fn main() {
    if g(1, 1) != 11 { return 1 }
    if g(1, 5) != 19 { return 2 }
    if g(2, 3) != 6 { return 3 }
    if g(3, 3) != 0 { return 4 }
    return 0
}
",
                "nested match and loop",
    );
}

#[test]
fn match_errors() {
        // Positions: the faulty pattern or the `_` itself.
    rejected(
        "@metal
fn main() {
    match 1 {
        1 => { return 0 }
        2, 1 => { return 1 }
    }
    return 0
}
",
        "5:12",
                &["`match`", "the same pattern"],
    );
    rejected(
        "@metal
fn main() {
    match 1 {
        -3, -3 => { return 1 }
    }
    return 0
}
",
        "4:13",
                &["the same pattern"],
    );
    rejected(
        "@metal
fn main() {
    match 1 {
        _ => { return 0 }
        2 => { return 1 }
    }
    return 0
}
",
        "5:9",
        &["`_`", "come last"],
    );
    rejected(
        "@metal
fn main() {
    match 1 {
        1, _ => { return 1 }
    }
    return 0
}
",
        "4:12",
                &["`_`", "on its own"],
    );
    rejected(
        "@metal
fn main() {
    match 1 {
    }
    return 0
}
",
        "3:5",
                &["is empty"],
    );
    rejected(
        "@metal
fn main() {
    let y = 2
    match 1 {
        y => { return 1 }
    }
    return 0
}
",
        "5:9",
        &["must be constant"],
    );
    rejected(
        "@metal
fn main() {
    match 1 {
        1 + 1 => { return 1 }
    }
    return 0
}
",
        "4:9",
        &["must be constant"],
    );
}

// ---- enum ----

#[test]
fn enum_values() {
    passes(
        "@metal
enum R { A, B, C = 5, D }

enum Color {
    Red
    Green = 10,
    Blue,
}

fn main() {
    if R.A != 0 { return 1 }
    if R.B != 1 { return 2 }
    if R.C != 5 { return 3 }
    if R.D != 6 { return 4 }
    if Color.Red != 0 { return 5 }
    if Color.Green != 10 { return 6 }
    if Color.Blue != 11 { return 7 }
    return 0
}
",
                "enum values must start at 0, `= N` must continue the next from N+1",
    );
}

#[test]
fn enum_with_match() {
    passes(
        "@metal
enum R { A, B, C = 5, D }

fn label_of(r) {
    match r {
        R.A => { return 1 }
        R.B, R.D => { return 2 }
        R.C => { return 3 }
    }
    return 0
}

fn main() {
    if label_of(R.A) != 1 { return 1 }
    if label_of(R.B) != 2 { return 2 }
    if label_of(R.C) != 3 { return 3 }
    if label_of(6) != 2 { return 4 }
    if label_of(4) != 0 { return 5 }
    return 0
}
",
                "enum values must be patterns",
    );
}

#[test]
fn enum_with_match_reverse_order() {
        // Even if `match` is listed before `enum`, `R.A` patterns must work.
    let dir = project(
        "metal",
        "while, match, enum",
        &[(
            "p.erkin",
            "@metal
enum R { A, B }

fn main() {
    match R.B {
        R.A => { return 1 }
        R.B => { return 0 }
    }
    return 2
}
",
        )],
    );
        passes_dir(&dir, "[match, enum] order");
}

#[test]
fn enum_multi_file() {
    let a = "@metal
pub enum Tone { Do, Re = 7, Mi }
enum Hidden { X = 40 }

pub fn hidden_x() {
    return Hidden.X
}
";
    let dir = project(
        "metal",
        "while, for, match, enum",
        &[
            (
                "p.erkin",
                "@metal
use a

enum Hidden { X = 3 }

fn main() {
    if Tone.Do != 0 { return 1 }
    if Tone.Re != 7 { return 2 }
    if Tone.Mi != 8 { return 3 }
        // Enums private to a file do not clash.
    if Hidden.X != 3 { return 4 }
    if hidden_x() != 40 { return 5 }
    return 0
}
",
            ),
            ("a.erkin", a),
        ],
    );
        passes_dir(&dir, "a pub enum must be visible with use, private enums must not clash");

        // A private enum from another file.
    let dir = project(
        "metal",
        "while, for, match, enum",
        &[
            (
                "p.erkin",
                "@metal
use a

fn main() {
    return Hidden.X
}
",
            ),
            ("a.erkin", a),
        ],
    );
        rejected_dir(&dir, "E0045", "p.erkin:5:12", &["`Hidden`", "src/a.erkin", "private", "pub enum"]);

        // The pub enum of a file that is not `use`d.
    let dir = project(
        "metal",
        "while, for, match, enum",
        &[
            (
                "p.erkin",
                "@metal
use b

fn main() {
    return Tone.Re
}
",
            ),
            ("a.erkin", a),
            ("b.erkin", "@metal\npub fn empty() {\n    return 0\n}\n"),
        ],
    );
    rejected_dir(&dir, "E0045", "p.erkin:5:12", &["`Tone`", "src/a.erkin", "use a"]);

        // The same pub enum name in two files.
    let dir = project(
        "metal",
        "while, for, match, enum",
        &[
            ("p.erkin", "@metal\nuse a\n\npub enum Tone { Si }\n\nfn main() {\n    return 0\n}\n"),
            ("a.erkin", a),
        ],
    );
    rejected_dir(&dir, "E0045", "src/a.erkin:2:5", &["`Tone`", "src/p.erkin", "pub enum", "unique"]);
}

#[test]
fn enum_errors() {
    rejected(
        "@metal
enum R { A, B }

fn main() {
    return R.C
}
",
        "5:12",
                &["`R`", "`C`", "no member"],
    );
    rejected(
        "@metal
enum R { A, B, A }

fn main() {
    return 0
}
",
        "2:16",
        &["`A`", "twice"],
    );
    rejected(
        "@metal
enum R { A = 2, B = 1, C }

fn main() {
    return 0
}
",
        "2:24",
        &["`C`", "`A`", "2"],
    );
    rejected(
        "@metal
enum R { A = 1 + 1 }

fn main() {
    return 0
}
",
        "2:14",
                &["integer"],
    );
    rejected(
        "@metal
enum R { }

fn main() {
    return 0
}
",
        "2:1",
                &["is empty"],
    );
    rejected(
        "@metal
enum R { A }
enum R { B }

fn main() {
    return 0
}
",
        "3:1",
        &["`R`", "twice"],
    );
}

#[test]
fn enum_types_order() {
    let source = "@sys
enum R { A, B = 5 }

struct Point {
    x: u32,
    y: u32,
}

fn main() -> u64 {
    let n: Point
    n.x = R.B
    n.y = 2
    let r: u32 = R.A
    match n.x {
        R.A => { return 1 }
        R.B => { return r as u64 }
    }
    return 3
}
";
        // [enum, types] works.
        passes_dir(&project("sys", "while, for, enum, match, types", &[("p.erkin", source)]), "[enum, types] order");
        // [types, enum]: not a silently wrong value but an understandable diagnostic.
    let dir = project("sys", "while, for, match, types, enum", &[("p.erkin", source)]);
        rejected_dir(&dir, "E0045", "p.erkin:2:1", &["`types` contract", "the `enum` contract must be listed before `types`: contracts = [enum, types]"]);
}

// ---- character constants and `const` patterns (with task 1) ----

#[test]
fn match_character_and_const_pattern() {
    passes(
        "@metal
const PLUS = '+'
const MINUS_ONE = -1

fn operation(c) {
    match c {
        PLUS => { return 1 }
        '-', '\\n' => { return 2 }
        MINUS_ONE => { return 3 }
        _ => { return 4 }
    }
    return 9
}

fn main() {
    if operation(43) != 1 { return 1 }
    if operation(45) != 2 { return 2 }
    if operation(10) != 2 { return 3 }
    if operation(0 - 1) != 3 { return 4 }
    if operation('a') != 4 { return 5 }
    return 0
}
",
                "a character constant and a const must be patterns",
    );
        // Since `const` is a literal it clashes with a character constant of the same value.
    rejected(
        "@metal
const PLUS = '+'

fn main() {
    match 1 {
        PLUS => { return 1 }
        43 => { return 2 }
    }
    return 0
}
",
        "7:9",
                &["the same pattern"],
    );
}

// ---- break / continue ----

#[test]
fn while_break() {
    passes(
        "@metal
fn main() {
    let i = 0
    while 1 {
        if i == 7 { break }
        i = i + 1
    }
    if i != 7 { return 1 }
        // A loop whose condition never holds does not run break.
    while 0 { break }
    return 0
}
",
                "break must leave the loop",
    );
}

#[test]
fn while_continue() {
    passes(
        "@metal
fn main() {
    let i = 0
    let t = 0
    while i < 10 {
        i = i + 1
        if (i & 1) == 0 { continue }
        t = t + i
    }
    // 1 + 3 + 5 + 7 + 9
    if t != 25 { return 1 }
    return 0
}
",
                "continue must return to the condition",
    );
}

#[test]
fn for_continue_increments_counter() {
    passes(
        "@metal
fn main() {
    let t = 0
    for i in 0..5 {
        if i == 2 { continue }
        t = t + i
    }
    if t != 8 { return 1 }
    let n = 0
    for j in 0..100 {
        if j == 4 { break }
        n = n + 1
    }
    if n != 4 { return 2 }
    return 0
}
",
                "in `for`, continue must increment the counter, break must leave",
    );
}

#[test]
fn nested_break() {
    passes(
        "@metal
fn main() {
    let outer = 0
    let inner = 0
    for i in 0..3 {
        let j = 0
        while 1 {
            if j == 2 { break }
            j = j + 1
            inner = inner + 1
        }
        if i == 1 { continue }
        outer = outer + 1
    }
    if inner != 6 { return 1 }
    if outer != 2 { return 2 }
    return 0
}
",
                "the inner loop's break must leave only the inner loop",
    );
}

#[test]
fn break_inside_match() {
    passes(
        "@metal
fn main() {
    let i = 0
    let t = 0
    while 1 {
        i = i + 1
        match i {
            2 => { continue }
            5 => { break }
            _ => { t = t + i }
        }
    }
    // 1 + 3 + 4
    if t != 8 { return 1 }
    if i != 5 { return 2 }
    return 0
}
",
                "break/continue in a match arm must bind to the outer loop",
    );
}

/// The `while`/`for` contracts from before B1.5 (without bind_jumps); byte identity is measured against these.
const OLD_WHILE: &str = r#"@metal

// `while <condition> { <body> }` — the default form (no parse is written): form = [condition, body].
contract while {
    keywords [while]

        // top: evaluate the condition; if zero jump to the end; body; jump back to the top.
    lower(form) {
        let cond = meta.list_get(form, 0)
        let body = meta.list_get(form, 1)
        let top = meta.new_label()
        let end = meta.new_label()
        let b = meta.block()
        meta.block_push(b, meta.label(top))
        meta.block_push(b, meta.if_not_goto(cond, end))
        meta.block_push(b, body)
        meta.block_push(b, meta.goto(top))
        meta.block_push(b, meta.label(end))
        return b
    }
}
"#;
const OLD_FOR: &str = r#"@metal

// `for i in a..b { <body> }` — a inclusive, b exclusive. `b` is evaluated once at the start
// of the loop and held in a generated variable.
contract for {
    keywords [for]

    parse(cur) {
        let i = meta.parse_ident(cur)
        meta.expect_word(cur, "in")
        let from = meta.parse_expr(cur)
        meta.expect_symbol(cur, "..")
        let to = meta.parse_expr(cur)
        let body = meta.parse_block(cur)
        let f = meta.list()
        meta.list_push(f, i)
        meta.list_push(f, from)
        meta.list_push(f, to)
        meta.list_push(f, body)
        return f
    }

    lower(form) {
        let i = meta.list_get(form, 0)
        let from = meta.list_get(form, 1)
        let to = meta.list_get(form, 2)
        let body = meta.list_get(form, 3)
        let end = meta.new_name()
        let top = meta.new_label()
        let done = meta.new_label()
        let b = meta.block()
                // A second `for i` in the same function: the name is already declared, generate an assignment.
        if meta.declared(i) {
            meta.block_push(b, meta.assign(i, from))
        } else {
            meta.block_push(b, meta.let(i, from))
        }
        meta.block_push(b, meta.let(end, to))
        meta.block_push(b, meta.label(top))
        meta.block_push(b, meta.if_not_goto(meta.binary("<", meta.name(i), meta.name(end)), done))
        meta.block_push(b, body)
        meta.block_push(b, meta.assign(i, meta.binary("+", meta.name(i), meta.int(1))))
        meta.block_push(b, meta.goto(top))
        meta.block_push(b, meta.label(done))
        return b
    }
}
"#;

fn copy_dir(source: &Path, target_name: &Path) {
    std::fs::create_dir_all(target_name).unwrap();
    for g in std::fs::read_dir(source).unwrap() {
        let g = g.unwrap();
        let path = g.path();
        if path.is_dir() {
            copy_dir(&path, &target_name.join(g.file_name()));
        } else {
            std::fs::copy(&path, target_name.join(g.file_name())).unwrap();
        }
    }
}

/// Builds the project against the given install contracts directory, returns the binary.
fn build(project: &Path, contracts_list: &Path) -> Vec<u8> {
    let name = project.file_name().unwrap().to_str().unwrap().to_string();
    let dir = temp_dir("bytes").join(&name);
    copy_dir(project, &dir);
    let o = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts_list)
        .env_remove("UNCLE_LIB_DIR")
        .env("ERKIN_HOME", common::packages())
        .arg("compile")
        .arg(&dir)
        .output()
        .unwrap();
        assert!(o.status.success(), "{name} must build: {}", out(&o));
    std::fs::read(dir.join("target").join(&name)).unwrap()
}

#[test]
fn loop_without_break_is_byte_identical() {
    let new = std::fs::canonicalize(root().join("contracts")).unwrap();
        let old = temp_dir("old-contracts");
    copy_dir(&new, &old);
    std::fs::write(old.join("while.erkin"), OLD_WHILE).unwrap();
    std::fs::write(old.join("for.erkin"), OLD_FOR).unwrap();
    for p in ["tests/m3/loop", "tests/m3/two_for", "tests/m3/extend", "tests/m3/with_uses", "tests/m43/sha256"] {
        let project = root().join(p);
                assert_eq!(build(&project, &old), build(&project, &new), "{p}: the binary of a loop without break must not change");
    }
}
