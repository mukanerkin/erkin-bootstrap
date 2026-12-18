//! Stage 0, Task 2: the named command form (`to:`, `as:`, `with k:v and k:v`, `args:"…"`),
//! program arguments and the `args`/`stdin`/`target` headers of `uncle test`.
//! Each test builds a real project in a temporary directory and runs the uncle binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps the directories of two tests that pick the same label apart.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b0-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Project `<temp>/p`: `src/p.erkin` = `main`, config layer `layer`, contracts `contracts`.
fn make_project(tag: &str, layer: &str, contracts: &str, main: &str) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::create_dir_all(p.join("tests")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    let cfg = format!("layer = {layer}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [{contracts}]\n");
    std::fs::write(p.join("src/config.erkin"), cfg).unwrap();
    p
}

/// Runs uncle in the parent directory of the project; source `p`. Contracts are the repo's `contracts/`.
fn uncle(p: &Path, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", temp_dir("home"))
        .args(args)
        .output()
        .unwrap()
}

/// Diagnostic: exit 2, empty stdout. Returns stderr.
fn expect_diag(o: &Output, why: &str) -> String {
    assert_eq!(o.status.code(), Some(2), "{why}: expected exit 2: {}", out(o));
    assert!(o.stdout.is_empty(), "{why}: stdout must be empty on a diagnostic: {}", out(o));
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Returns argc if argc is 3 and `argv(1) = "a"`, `argv(2) = "bc"`; otherwise a code of 100+.
const ARGV_PROG: &str = "\
@metal
fn main() {
    if argc() != 3 {
        return 100
    }
    let a = argv(1)
    if load8(a) != 97 {
        return 101
    }
    if load8(a + 1) != 0 {
        return 102
    }
    let b = argv(2)
    if load8(b) != 98 {
        return 103
    }
    if load8(b + 1) != 99 {
        return 104
    }
    if load8(b + 2) != 0 {
        return 105
    }
    return argc()
}
";

const ARGC_PROG: &str = "@metal\nfn main() {\n    return argc()\n}\n";

#[test]
fn run_passes_arguments() {
    let p = make_project("run-args", "sys", "", ARGV_PROG);
    let o = uncle(&p, &["run", "p", "with", "args:a, bc"]);
    assert_eq!(o.status.code(), Some(3), "argc must be 3 and argv correct: {}", out(&o));
    // Together with the other items, with `and` and a trailing comma as separators.
    let o = uncle(&p, &["run", "p", "as:q", "with", "layer:sys,", "args:a,bc", "and", "target:x86_64-linux-elf"]);
    assert_eq!(o.status.code(), Some(3), "must pass with the separators too: {}", out(&o));
    assert!(p.join("cache/q").is_file(), "`as:q` must write cache/q");
}

/// Returns 2 if argc is 2 and `argv(1) = "x y"`: blanks inside an item are kept, the edges are trimmed.
const BLANKS_PROG: &str = "\
@metal
fn main() {
    if argc() != 2 {
        return 100
    }
    let a = argv(1)
    if load8(a) != 120 {
        return 101
    }
    if load8(a + 1) != 32 {
        return 102
    }
    if load8(a + 2) != 121 {
        return 103
    }
    if load8(a + 3) != 0 {
        return 104
    }
    return argc()
}
";

/// Prints every argument (starting from `argv(1)`) followed by `|`; returns argc.
const ECHO_PROG: &str = "\
@metal
fn main() {
    let ayrac = \"|\"
    let i: word = 1
    let p: word = 0
    label dis
    if i == argc() {
        goto son
    }
    p = argv(i)
    label ic
    if load8(p) == 0 {
        goto bitti
    }
    syscall(1, 1, p, 1)
    p = p + 1
    goto ic
    label bitti
    syscall(1, 1, ayrac, 1)
    i = i + 1
    goto dis
    label son
    return argc()
}
";

#[test]
fn run_group_stays_unchanged() {
    let p = make_project("run-group", "sys", "", ECHO_PROG);
    let o = uncle(&p, &["run", "p", "with", "args:title:{{Hello, world}}, repeat:5, {{ two }}"]);
    assert_eq!(o.status.code(), Some(4), "three items must pass: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "title:Hello, world|repeat:5| two |", "commas and blanks inside a group must be kept");
    for (bad, why) in [("args:a, {{b", "unclosed"), ("args:a}}", "unmatched")] {
        let err = expect_diag(&uncle(&p, &["run", "p", "with", bad]), bad);
        assert!(err.contains(why), "{bad}: `{why}` was expected: {err}");
    }
    let err = expect_diag(&uncle(&p, &["run", "p", "with", "contracts:{{while"]), "unclosed contract group");
    assert!(err.starts_with("error[E0021]"), "E0021 expected for the contract list: {err}");
}

#[test]
fn test_args_group() {
    let p = make_project("t-group", "sys", "", ARGC_PROG);
    write_test_file(&p, "group", &format!("// args: title:{{{{Hello, world}}}}, repeat:5\n// expected-exit: 3\n// expected-stdout: title:Hello, world|repeat:5|\n{ECHO_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(0), "a group must work in the header too: {}", out(&o));
    write_test_file(&p, "group", &format!("// args: {{{{a\n// expected-exit: 2\n{ECHO_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    let s = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(1), "an unclosed group must fail the test: {}", out(&o));
    assert!(s.contains("FAIL group") && s.contains("`args`") && s.contains("unclosed"), "{s}");
}

#[test]
fn run_blank_inside_item_is_kept() {
    let p = make_project("run-blanks", "sys", "", BLANKS_PROG);
    let o = uncle(&p, &["run", "p", "with", "args:  x y  "]);
    assert_eq!(o.status.code(), Some(2), "a single item with blanks inside must pass: {}", out(&o));
}

#[test]
fn run_empty_item_is_rejected() {
    let p = make_project("run-empty-item", "sys", "", ARGC_PROG);
    for bad in ["args:a,,b", "args:a, "] {
        let err = expect_diag(&uncle(&p, &["run", "p", "with", bad]), bad);
        assert!(err.contains("empty item"), "{bad}: {err}");
    }
    assert!(!p.join("cache").exists(), "must not compile");
}

#[test]
fn run_empty_argument_list() {
    let p = make_project("run-empty", "sys", "", ARGC_PROG);
    assert_eq!(uncle(&p, &["run", "p", "with", "args:"]).status.code(), Some(1), "empty args must give argc 1");
    assert_eq!(uncle(&p, &["run", "p"]).status.code(), Some(1), "no arguments must give argc 1");
}

#[test]
fn compile_args_is_rejected() {
    let p = make_project("compile-args", "sys", "", ARGC_PROG);
    for cmd in ["compile", "check"] {
        let err = expect_diag(&uncle(&p, &[cmd, "p", "with", "args:a"]), cmd);
        assert!(err.contains("`args`"), "{cmd}: the error must mention `args`: {err}");
    }
    assert!(!p.join("target").exists(), "no output must be written");
}

#[test]
fn old_form_gives_hint() {
    let p = make_project("old", "sys", "", ARGC_PROG);
    let err = expect_diag(&uncle(&p, &["compile", "p", "to", "out"]), "old `to`");
    assert!(err.contains("`to:out`"), "the hint must show the new form: {err}");
    let err = expect_diag(&uncle(&p, &["compile", "p", "with", "-layer:sys"]), "old `with`");
    assert!(err.contains("`layer:sys`"), "the hint must show the new form: {err}");
    assert!(!p.join("target").exists() && !p.parent().unwrap().join("out").exists(), "no output must be written");
}

#[test]
fn to_and_as_work_in_new_form() {
    let p = make_project("to-as", "sys", "", ARGC_PROG);
    let o = uncle(&p, &["compile", "p", "to:out_dir", "as:z"]);
    assert!(o.status.success(), "the build must succeed: {}", out(&o));
    assert!(p.parent().unwrap().join("out_dir/z").is_file(), "out_dir/z must be written");
}

#[test]
fn with_values_are_checked() {
    let p = make_project("with-value", "sys", "", ARGC_PROG);
    // `target:vm` is a valid value (B0 Task 3; E0070 for `compile`, see `b0.rs`).
    // B2: `profile` accepts any identifier; a value that is not an identifier stays E0021.
    for (item, why) in [("target:arm", "arm"), ("profile:1x", "profile"), ("layer:xyz", "layer")] {
        let err = expect_diag(&uncle(&p, &["compile", "p", "with", item]), why);
        assert!(err.starts_with("error[E0021]"), "{why}: E0021 expected: {err}");
        let (k, v) = item.split_once(':').unwrap();
        assert!(err.contains(&format!("`{k}`")) && err.contains(&format!("`{v}`")), "{why}: key and value in the message: {err}");
        assert!(!err.contains("-->"), "{why}: a command-line error must have no position: {err}");
    }
    // B2: a profile that is not found is E0075, without a position since it comes from the command line.
    let err = expect_diag(&uncle(&p, &["compile", "p", "with", "profile:rocket"]), "no such profile");
    assert!(err.starts_with("error[E0075]") && err.contains("`rocket`"), "a profile that is not found must be E0075: {err}");
    assert!(!err.contains("-->"), "a profile from the command line must have no position: {err}");
    // It cannot slip through with a config comment or a line end.
    for item in ["target:x86_64-linux-elf//x", "profile:none\nlayer = app"] {
        let err = expect_diag(&uncle(&p, &["compile", "p", "with", item]), item);
        assert!(err.starts_with("error[E0021]"), "{item:?}: E0021 expected: {err}");
    }
    assert!(!p.join("target").exists(), "no output must be written");
    let o = uncle(&p, &["check", "p", "with", "target:x86_64-linux-elf", "and", "profile:none"]);
    assert_eq!(o.status.code(), Some(0), "valid values must be accepted: {}", out(&o));
}

#[test]
fn with_layer_overrides_config() {
    let p = make_project("with-layer", "metal", "", "@sys\nfn main() -> u64 {\n    return 4\n}\n");
    let err = expect_diag(&uncle(&p, &["run", "p"]), "metal config");
    assert!(err.contains("E0011"), "a @sys file under a metal config must be rejected: {err}");
    assert_eq!(uncle(&p, &["run", "p", "with", "layer:sys"]).status.code(), Some(4), "must run with layer:sys");
}

/// A project contract that is `while` under another word (a copy of `contracts/while.erkin`), so the `contracts` list can
/// be tested with a contract that is not part of the core.
fn loop_contract(word: &str) -> String {
    let src = std::fs::read_to_string(root().join("contracts/while.erkin")).unwrap();
    src.replace("contract while", &format!("contract {word}")).replace("keywords [while]", &format!("keywords [{word}]"))
}

const LOOP_PROG: &str = "@metal\nfn main() {\n    let i = 0\n    loopa i < 5 {\n        i = i + 1\n    }\n    return i\n}\n";

#[test]
fn contracts_are_overridden() {
    let p = make_project("contracts", "metal", "loopa", LOOP_PROG);
    std::fs::create_dir_all(p.join("src/contracts")).unwrap();
    std::fs::write(p.join("src/contracts/loopa.erkin"), loop_contract("loopa")).unwrap();
    std::fs::write(p.join("src/contracts/loopb.erkin"), loop_contract("loopb")).unwrap();
    assert_eq!(uncle(&p, &["run", "p"]).status.code(), Some(5), "must run with loopa in config");
    let err = expect_diag(&uncle(&p, &["run", "p", "with", "contracts:"]), "empty contract list");
    assert!(err.contains("E0006"), "`loopa` without a contract must be E0006: {err}");
    // A multi-part list replaces the one in config.
    let o = uncle(&p, &["run", "p", "with", "contracts:loopb, loopa"]);
    assert_eq!(o.status.code(), Some(5), "must run with `contracts:\"loopb, loopa\"`: {}", out(&o));
    // A contract from the command that is not found does not point at the config file.
    let err = expect_diag(&uncle(&p, &["run", "p", "with", "contracts:missing"]), "contract not found");
    assert!(err.contains("E0046") && err.contains("`missing`"), "E0046 and the name were expected: {err}");
    assert!(!err.contains("-->"), "the position of a contract from the command must not point at config: {err}");
    // A core feature named on the command line is the core-feature diagnostic, again without a config position.
    let err = expect_diag(&uncle(&p, &["run", "p", "with", "contracts:while"]), "core feature on the command line");
    assert!(err.starts_with("error[E0082]") && !err.contains("-->"), "E0082 without a position was expected: {err}");
    for bad in ["contracts:loopa,,loopb", "contracts:loopa, ", "contracts:loopa loopb"] {
        let err = expect_diag(&uncle(&p, &["run", "p", "with", bad]), bad);
        assert!(err.starts_with("error[E0021]"), "{bad}: must be E0021: {err}");
    }
}

// ---- uncle test headers ----

/// Writes `p/tests/<name>.erkin`.
fn write_test_file(p: &Path, name: &str, content: &str) {
    std::fs::write(p.join("tests").join(format!("{name}.erkin")), content).unwrap();
}

const CAT_PROG: &str = "\
@metal
static buf[64]

fn main() {
    label again
    let n = syscall(0, 0, buf, 64)
    if slt(n, 1) {
        goto done
    }
    syscall(1, 1, buf, n)
    goto again
    label done
    return 0
}
";

#[test]
fn test_args_header() {
    let p = make_project("t-args", "sys", "", ARGC_PROG);
    write_test_file(&p, "args", &format!("// args: a, bc\n// expected-exit: 3\n{ARGV_PROG}"));
    write_test_file(&p, "blanks", &format!("// args:  x y \n// expected-exit: 2\n{BLANKS_PROG}"));
    write_test_file(&p, "empty", &format!("// expected-exit: 1\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(0), "the tests must pass: {}", out(&o));
    assert!(String::from_utf8_lossy(&o.stdout).contains("3/3 passed"), "{}", out(&o));
    write_test_file(&p, "empty_item", &format!("// args: a,,b\n// expected-exit: 4\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "an empty item must fail the test: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("FAIL empty_item") && s.contains("`args`") && s.contains("empty item"), "{s}");
}

#[test]
fn test_stdin_header() {
    let p = make_project("t-stdin-header", "sys", "", ARGC_PROG);
    write_test_file(&p, "cat", &format!("// stdin: abc\\n\\tx\n// expected-exit: 0\n// expected-stdout: abc\\n\\tx\n{CAT_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(0), "stdin must be copied to stdout: {}", out(&o));
    // A wrong expectation must fail: the input really goes to stdin.
    write_test_file(&p, "cat", &format!("// stdin: abd\n// expected-exit: 0\n// expected-stdout: abc\n{CAT_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "a different stdout must fail: {}", out(&o));
}

#[test]
fn test_stdin_empty_without_header() {
    let p = make_project("t-stdin", "sys", "", ARGC_PROG);
    // read(0, …) must return 0 at once (end of file); stdin is not inherited from uncle's.
    let prog = "@metal\nstatic buf[8]\n\nfn main() {\n    return syscall(0, 0, buf, 8)\n}\n";
    write_test_file(&p, "stdin", &format!("// expected-exit: 0\n// expected-stdout: \n{prog}"));
    let o = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .args(["test", "p"])
        .stdin(std::process::Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(0), "stdin must be empty: {}", out(&o));
}

#[test]
fn test_target_header() {
    let p = make_project("t-target", "sys", "", ARGC_PROG);
    write_test_file(&p, "elf", &format!("// target: x86_64-linux-elf\n// expected-exit: 1\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(0), "the x86_64-linux-elf target must run: {}", out(&o));
    write_test_file(&p, "arm", &format!("// target: arm\n// expected-exit: 1\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "an unknown target must fail: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("FAIL arm") && s.contains("`target`") && s.contains("`arm`"), "the message must mention the header: {s}");
}

#[test]
fn test_target_vm_runs() {
    let p = make_project("t-vm", "sys", "", ARGC_PROG);
    write_test_file(&p, "elf", &format!("// expected-exit: 1\n{ARGC_PROG}"));
    write_test_file(&p, "in_vm", &format!("// target: vm\n// expected-exit: 1\n{ARGC_PROG}"));
    let o = uncle(&p, &["test", "p"]);
    let s = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "the `target: vm` test must run: {}", out(&o));
    assert!(s.contains("ok   in_vm (vm)") && s.contains("2/2 passed"), "the vm test must run and pass: {s}");
    assert!(!p.join("cache/tests/in_vm").exists(), "a vm test must not write a binary");
}

#[test]
fn test_duplicate_header() {
    let p = make_project("t-twice", "sys", "", ARGC_PROG);
    for (name, header) in [("stdin", "stdin"), ("args", "args"), ("target", "target"), ("exit", "expected-exit"), ("stdout", "expected-stdout")] {
        let extra = if header == "expected-exit" { String::new() } else { "// expected-exit: 1\n".to_string() };
        let value = if header == "target" { "x86_64-linux-elf" } else { "1" };
        write_test_file(&p, name, &format!("// {header}: {value}\n// {header}: {value}\n{extra}{ARGC_PROG}"));
    }
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "a duplicate header must fail: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    for (name, header) in [("stdin", "stdin"), ("args", "args"), ("target", "target"), ("exit", "expected-exit"), ("stdout", "expected-stdout")] {
        assert!(s.contains(&format!("FAIL {name}: `// {header}:` header given twice")), "{name}: the message must mention the header: {s}");
    }
    assert!(s.contains("0/5 passed"), "{s}");
}

#[test]
fn test_old_header_name_is_rejected() {
    // Old (Turkish) header spellings are not silently ignored: the test fails, the report names the old and the new name.
    // The old names below are reference data: they must stay Turkish, as users of the old form wrote them.
    let p = make_project("t-old", "sys", "", ARGC_PROG);
    let old = [
        ("exit", "beklenen-cikis", "expected-exit"),
        ("stdout", "beklenen-stdout", "expected-stdout"),
        ("args", "argumanlar", "args"),
        ("stdin", "girdi", "stdin"),
        ("target", "hedef", "target"),
    ];
    for (name, header, _) in old {
        let extra = if header == "beklenen-cikis" { String::new() } else { "// expected-exit: 1\n".to_string() };
        write_test_file(&p, name, &format!("// {header}: 1\n{extra}{ARGC_PROG}"));
    }
    let o = uncle(&p, &["test", "p"]);
    assert_eq!(o.status.code(), Some(1), "an old header must fail the test: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    for (name, header, new_name) in old {
        assert!(
            s.contains(&format!("FAIL {name}: `// {header}:` is the old header name; write `// {new_name}:`")),
            "{name}: the old and the new name must be mentioned: {s}"
        );
    }
    assert!(s.contains("0/5 passed"), "{s}");
}
