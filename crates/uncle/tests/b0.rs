//! Stage 0, Task 3: `target = vm` integration and the cross sweep.
//!
//! - `uncle run … with target:vm` (or `target = vm` in config) runs the program on the meta-VM;
//!   `compile` gives E0070. `uncle test` runs every test on two targets.
//! - Faulty examples (`tests/b0/`): in the VM a diagnostic with code, file path, line and function name;
//!   in machine code a crash (128+signal).
//! - Cross sweep: every project under `tests/**` (and the `cases/` programs) runs on two targets;
//!   exit code, stdout and stderr must be the same. `tests/*.erkin` programs go through `uncle test` (the two
//!   targets are compared within it). Those that use `raw` and the deliberately faulty ones are in explicit lists; outside
//!   the lists no project can be skipped. `tests/books/` is left to the book
//!   runner (`books.rs`) by an explicit rule (`DELEGATED`).
//!
//! Each project is copied to a temporary directory and runs there (nothing is written to the repo's `cache/`; parallel
//! tests do not write the same binary).

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps the directories of two tests that pick the same label apart.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b0g3-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Copies the directory (except `cache/` and `target/`) somewhere temporary as `<temp>/<name>`.
fn copy_project(from: &Path) -> PathBuf {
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
    let name = from.file_name().unwrap().to_str().unwrap().to_string();
    let to = temp_dir(&name).join(&name);
    rec(from, &to);
    to
}

/// Runs uncle in the parent directory of the project (source = project name). Contracts are the repo's `contracts/`.
/// `ERKIN_HOME` is an empty directory next to the project: runs of the same copy on the two targets see the same
/// path (since B1 the E0056 message lists the `lib` paths searched).
fn uncle(p: &Path, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(p.parent().unwrap())
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", p.parent().unwrap().join("erkin-home"))
        .stdin(Stdio::null())
        .args(args)
        .output()
        .unwrap()
}

fn dir_name(p: &Path) -> &str {
    p.file_name().unwrap().to_str().unwrap()
}

/// Project `<temp>/p`: `src/p.erkin` = `main`, config layer `sys`, target `target`.
fn make_project(tag: &str, target: &str, contracts: &str, main: &str) -> PathBuf {
    let p = temp_dir(tag).join("p");
    std::fs::create_dir_all(p.join("src")).unwrap();
    std::fs::create_dir_all(p.join("tests")).unwrap();
    std::fs::write(p.join("src/p.erkin"), main).unwrap();
    let cfg = format!("layer = metal\ntarget = {target}\nprofile = none\ncontracts = [{contracts}]\n");
    std::fs::write(p.join("src/config.erkin"), cfg).unwrap();
    p
}

/// Diagnostic: exit 2, empty stdout. Returns stderr.
fn expect_diag(o: &Output, why: &str) -> String {
    assert_eq!(o.status.code(), Some(2), "{why}: expected exit 2: {}", out(o));
    assert!(o.stdout.is_empty(), "{why}: stdout must be empty on a diagnostic: {}", out(o));
    String::from_utf8_lossy(&o.stderr).into_owned()
}

// ---- the `vm` target with uncle run / compile / check ----

const HELLO: &str = "@metal\nfn main() {\n    syscall(1, 1, \"hello\\n\", 6)\n    return 7\n}\n";

#[test]
fn run_vm_cikis_kodu_ve_stdout() {
    let p = make_project("run-vm", "x86_64-linux-elf", "", HELLO);
    let o = uncle(&p, &["run", "p", "with", "target:vm"]);
    assert_eq!(o.status.code(), Some(7), "the return of main on the vm must be the exit code: {}", out(&o));
    assert_eq!(String::from_utf8_lossy(&o.stdout), "hello\n", "stdout on the vm must go to the real stdout");
    assert!(o.stderr.is_empty(), "there must be no diagnostic: {}", out(&o));
    assert!(!p.join("cache").exists(), "the vm target must not write a binary to cache/");
}

#[test]
fn run_vm_config_hedefi() {
    let p = make_project("run-vm-cfg", "vm", "", HELLO);
    let o = uncle(&p, &["run", "p"]);
    assert_eq!(o.status.code(), Some(7), "`target = vm` in config must run on the VM: {}", out(&o));
    assert!(!p.join("cache").exists(), "the vm target must not write a binary to cache/");
    // `with` overrides config: machine code is written to cache/.
    let o = uncle(&p, &["run", "p", "with", "target:x86_64-linux-elf"]);
    assert_eq!(o.status.code(), Some(7), "machine code must give the same code: {}", out(&o));
    assert!(p.join("cache/p").is_file(), "the machine-code target must write cache/p");
}

/// 3 if argc is 3, `argv(1) = "a"` and `argv(2) = "b c"`; otherwise a code of 100+.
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
    if load8(b + 1) != 32 {
        return 103
    }
    if load8(b + 3) != 0 {
        return 104
    }
    return argc()
}
";

#[test]
fn run_vm_argumanlari_gecer() {
    let p = make_project("run-vm-args", "x86_64-linux-elf", "", ARGV_PROG);
    for target in ["target:vm", "target:x86_64-linux-elf"] {
        let o = uncle(&p, &["run", "p", "with", target, "and", "args:a, b c"]);
        assert_eq!(o.status.code(), Some(3), "{target}: arguments must pass as argv: {}", out(&o));
    }
}

#[test]
fn compile_vm_e0070() {
    let p = make_project("compile-vm", "x86_64-linux-elf", "", HELLO);
    let err = expect_diag(&uncle(&p, &["compile", "p", "with", "target:vm"]), "with target:vm");
    assert!(err.starts_with("error[E0070]"), "expected E0070: {err}");
    assert!(!p.join("target").exists(), "no output must be written on E0070");
    let p = make_project("compile-vm-cfg", "vm", "", HELLO);
    let err = expect_diag(&uncle(&p, &["compile", "p"]), "config target = vm");
    assert!(err.starts_with("error[E0070]"), "E0070 was expected for the vm target in config too: {err}");
    assert!(!p.join("target").exists(), "no output must be written on E0070");
}

#[test]
fn check_vm_hedefini_kabul_eder() {
    let p = make_project("check-vm", "vm", "", HELLO);
    let o = uncle(&p, &["check", "p"]);
    assert_eq!(o.status.code(), Some(0), "check must accept the vm target: {}", out(&o));
}

#[test]
fn run_vm_raw_e0065() {
    let p = copy_project(&root().join("tests/b0/raw"));
    let err = expect_diag(&uncle(&p, &["run", "raw", "with", "target:vm"]), "raw");
    assert!(err.starts_with("error[E0065]"), "raw must give E0065 on the vm: {err}");
    assert!(err.contains(&format!("--> raw/src/raw.erkin:7:")), "the diagnostic must show the raw statement: {err}");
    let o = uncle(&p, &["run", "raw"]);
    assert_eq!(o.status.code(), Some(5), "raw must run in machine code: {}", out(&o));
}

#[test]
fn run_vm_derleme_teshisi_ayni() {
    let p = make_project("run-vm-diag", "x86_64-linux-elf", "", "@metal\nfn main() {\n    return missing\n}\n");
    let vm = expect_diag(&uncle(&p, &["run", "p", "with", "target:vm"]), "vm");
    let mk = expect_diag(&uncle(&p, &["run", "p"]), "machine");
    assert_eq!(vm, mk, "the compile diagnostic must be the same on both targets");
}

// ---- uncle test: two targets ----

fn write_test_file(p: &Path, name: &str, content: &str) {
    std::fs::write(p.join("tests").join(format!("{name}.erkin")), content).unwrap();
}

#[test]
fn test_iki_hedefte_kosar() {
    let p = make_project("t-iki", "x86_64-linux-elf", "", HELLO);
    write_test_file(&p, "m", &format!("// expected-exit: 7\n// expected-stdout: hello\\n\n{HELLO}"));
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "the test must pass on both targets: {s}");
    assert!(s.contains("ok   m (x86_64-linux-elf, vm)"), "the report must name both targets: {s}");
}

#[test]
fn test_hedef_vm_yalniz_vmde() {
    let p = make_project("t-vm", "x86_64-linux-elf", "", HELLO);
    write_test_file(&p, "v", &format!("// target: vm\n// expected-exit: 7\n{HELLO}"));
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "the `target: vm` test must run and pass: {s}");
    assert!(s.contains("ok   v (vm)"), "the report must name only vm: {s}");
    assert!(!s.contains("skipped"), "no test may be skipped: {s}");
    assert!(!p.join("cache/tests/v").exists(), "a vm test must not write a binary");
}

#[test]
fn test_hedef_makine_yalniz_makinede() {
    let p = make_project("t-elf", "x86_64-linux-elf", "", HELLO);
    let ham = "// target: x86_64-linux-elf\n// expected-exit: 5\n@metal\nfn main() {\n    raw [0x90] clobbers [rax]\n    return 5\n}\n";
    write_test_file(&p, "h", ham);
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "the raw test must run in machine code only: {s}");
    assert!(s.contains("ok   h (x86_64-linux-elf)"), "the report must name only machine code: {s}");
}

#[test]
fn test_vm_basarisizligi_hedefi_adlandirir() {
    let p = make_project("t-vm-diag", "x86_64-linux-elf", "", HELLO);
    // SIGFPE (136) in machine code; an E0068 diagnostic on the vm.
    let prog = "// expected-exit: 136\n@metal\nfn main() {\n    return udiv(1, argc() - 1)\n}\n";
    write_test_file(&p, "b", prog);
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(1), "a test with a diagnostic on the vm must remain failed: {s}");
    assert!(s.contains("FAIL b: failed (vm):") && s.contains("E0068"), "the report must mention the vm and the diagnostic: {s}");
    assert!(s.contains("machine code and vm differ:"), "the difference of the two targets must be reported separately: {s}");
    assert!(!s.contains("failed (x86_64-linux-elf)"), "machine code met the expectation: {s}");
    assert!(s.contains("0/1 passed"), "summary: {s}");
}

#[test]
fn test_iki_hedef_farkli_sonuc() {
    let p = make_project("t-fark", "x86_64-linux-elf", "", HELLO);
    // the address of a static differs on the two targets (machine 0x401000, vm 1<<32): a program
    // that prints the address gives different results on the two targets.
    let prog = "// expected-exit: 1\n@metal\nstatic t[8]\nfn main() {\n    return (t >> 12) & 255\n}\n";
    write_test_file(&p, "f", prog);
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(1), "a differing result must fail the test: {s}");
    assert!(s.contains("failed (vm): exit code 0, expected 1"), "the vm failure must be named: {s}");
    assert!(!s.contains("failed (x86_64-linux-elf)"), "machine code met the expectation: {s}");
    assert!(s.contains("machine code and vm differ: exit code 1 / 0"), "the difference must be reported: {s}");
}

#[test]
fn test_girdi_iki_hedefe_ayni_verilir() {
    let p = make_project("t-stdin", "x86_64-linux-elf", "", HELLO);
    let cat = "// stdin: abc\\nde\n// expected-exit: 0\n// expected-stdout: abc\\nde\n@metal\nstatic buf[4]\n\nfn main() {\n    label again\n    let n = syscall(0, 0, buf, 4)\n    if slt(n, 1) {\n        return 0\n    }\n    syscall(1, 1, buf, n)\n    goto again\n}\n";
    write_test_file(&p, "c", cat);
    let o = uncle(&p, &["test", "p"]);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "stdin must be read on both targets: {s}");
    assert!(s.contains("ok   c (x86_64-linux-elf, vm)"), "{s}");
}

// ---- Faulty examples (tests/b0) ----

/// (project, VM code, file of the error, line, function, exit in machine code).
const FAULTY: &[(&str, &str, &str, u32, &str, i32)] = &[
    ("out_of_bounds_read", "E0067", "out_of_bounds_read.erkin", 8, "read", 139),
    ("out_of_bounds_write", "E0067", "out_of_bounds_write.erkin", 8, "write", 139),
    ("dangling_frame", "E0067", "dangling_frame.erkin", 23, "main", 139),
    ("divide_by_zero", "E0068", "divide_by_zero.erkin", 7, "divide", 136),
    ("infinite_recursion", "E0069", "infinite_recursion.erkin", 7, "deep", 139),
    ("multi_file", "E0067", "array.erkin", 7, "element", 139),
    ("while_expansion", "E0067", "while_expansion.erkin", 9, "scan", 139),
];

/// Projects that use `raw`: E0065 on the VM (at load).
const RAW: &[&str] = &["tests/b0/raw"];

fn faulty_example(project: &str) {
    let &(_, code, file, line, func, machine) = FAULTY.iter().find(|h| h.0 == project).unwrap();
    let p = copy_project(&root().join("tests/b0").join(project));
    let err = expect_diag(&uncle(&p, &["run", project, "with", "target:vm"]), project);
    assert!(err.starts_with(&format!("error[{code}]: vm: ")), "{project}: expected {code}: {err}");
    assert!(err.contains(&format!("(in function `{func}`)")), "{project}: the function name must be `{func}`: {err}");
    let loc = format!("  --> {project}/src/{file}:{line}:");
    assert!(err.contains(&loc), "{project}: the location must be `{loc}`: {err}");
    assert!(!err.contains('$'), "{project}: the internal prefix must not show: {err}");
    assert!(!p.join("cache").exists(), "{project}: the vm target must not write to cache/");
    let o = uncle(&p, &["run", project]);
    assert_eq!(o.status.code(), Some(machine), "{project}: must crash in machine code: {}", out(&o));
    assert!(machine >= 128, "a crash must be 128+signal");
}

#[test]
fn faulty_out_of_bounds_read() {
    faulty_example("out_of_bounds_read");
}

#[test]
fn faulty_out_of_bounds_write() {
    faulty_example("out_of_bounds_write");
}

#[test]
fn faulty_dangling_frame() {
    faulty_example("dangling_frame");
}

#[test]
fn faulty_divide_by_zero() {
    faulty_example("divide_by_zero");
}

#[test]
fn faulty_infinite_recursion() {
    faulty_example("infinite_recursion");
}

#[test]
fn faulty_multi_file() {
    faulty_example("multi_file");
}

#[test]
fn faulty_while_expansion() {
    faulty_example("while_expansion");
}

// ---- Cross sweep ----

/// Section roots of the sweep; each runs as a separate (parallel) test.
const SECTIONS: &[&str] = &["tests/e2e", "tests/m3", "tests/m4", "tests/m42", "tests/m43", "tests/m5", "tests/b0"];

/// Directories covered not by this sweep but by their own runner: (directory, runner). The `tests/books/`
/// projects run on two targets in `books.rs` with examples that have expected output; the comparison of the two
/// targets is made there, stricter, with the expected stdout and exit code (B1).
const DELEGATED: &[(&str, &str)] = &[("tests/books", "crates/uncle/tests/books.rs")];

/// Projects under `dir` (directories holding `src/config.erkin`), relative to the repo root, sorted.
fn projects_under(dir: &Path, out: &mut Vec<PathBuf>) {
    if dir.join("src/config.erkin").is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    let mut alt: Vec<PathBuf> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
    alt.sort();
    for a in alt {
        projects_under(&a, out);
    }
}

fn relative(p: &Path) -> String {
    let repo = std::fs::canonicalize(root()).unwrap();
    let p = std::fs::canonicalize(p).unwrap();
    p.strip_prefix(&repo).unwrap().display().to_string()
}

/// Runs the project (or, with `case`, a case program in place of the entry) on two targets; exit
/// code, stdout and stderr must be the same. Returns the explanation if there is a difference.
fn both_targets(source: &Path, case: Option<&Path>) -> Option<String> {
    let p = copy_project(source);
    let name = dir_name(&p).to_string();
    if let Some(v) = case {
        // If a `src/` file with the case's name exists it is replaced (`type_layer/cases/system`),
        // otherwise the entry file is.
        let stem = v.file_name().unwrap();
        let target = if p.join("src").join(stem).is_file() { p.join("src").join(stem) } else { p.join(format!("src/{name}.erkin")) };
        std::fs::copy(v, target).unwrap();
    }
    // First vm: it is measured that it writes no binary (the sign that it really ran on the VM), then machine code.
    let vm = uncle(&p, &["run", &name, "with", "target:vm"]);
    assert!(!p.join("cache").exists(), "{}: the vm target must not write to cache/", p.display());
    let mk = uncle(&p, &["run", &name]);
    let who = match case {
        Some(v) => format!("{} + {}", relative(source), v.file_name().unwrap().to_str().unwrap()),
        None => relative(source),
    };
    if mk.status.code() != vm.status.code() || mk.stdout != vm.stdout || mk.stderr != vm.stderr {
        return Some(format!(
            "{who}: machine code and vm differ\n  machine: exit {:?}\n{}\n  vm: exit {:?}\n{}",
            mk.status.code(),
            out(&mk),
            vm.status.code(),
            out(&vm)
        ));
    }
    None
}

/// Sweeps all projects of a section. Those in the lists (`RAW`, `FAULTY`) are checked by their own
/// verifications, every remaining project by the two-target comparison; those with a `tests/` directory
/// also run `uncle test` (each test on two targets) and no test may be skipped.
fn tara(section: &str) {
    let mut list = Vec::new();
    projects_under(&root().join(section), &mut list);
    assert!(!list.is_empty(), "{section}: no project found");
    let mut diffs = Vec::new();
    let mut count = 0;
    for source in &list {
        let g = relative(source);
        if RAW.contains(&g.as_str()) {
            let p = copy_project(source);
            let err = expect_diag(&uncle(&p, &["run", dir_name(&p), "with", "target:vm"]), &g);
            assert!(err.starts_with("error[E0065]"), "{g}: a project that uses raw must give E0065 on the vm: {err}");
            count += 1;
            continue;
        }
        if let Some(h) = FAULTY.iter().find(|h| format!("tests/b0/{}", h.0) == g) {
            faulty_example(h.0);
            count += 1;
            continue;
        }
        if let Some(f) = both_targets(source, None) {
            diffs.push(f);
        }
        count += 1;
        let cases = source.join("cases");
        if cases.is_dir() {
            let mut vs: Vec<PathBuf> = std::fs::read_dir(&cases).unwrap().map(|e| e.unwrap().path()).collect();
            vs.sort();
            for v in vs {
                assert_eq!(v.extension().and_then(|x| x.to_str()), Some("erkin"), "{g}: unrecognised file under cases/: {}", v.display());
                if let Some(f) = both_targets(source, Some(&v)) {
                    diffs.push(f);
                }
                count += 1;
            }
        }
        if source.join("tests").is_dir() {
            let p = copy_project(source);
            let o = uncle(&p, &["test", dir_name(&p)]);
            let s = out(&o);
            if o.status.code() != Some(0) || s.contains("skipped") || !s.contains("(x86_64-linux-elf, vm)") {
                diffs.push(format!("{g}: uncle test did not pass on both targets:\n{s}"));
            }
        }
    }
    eprintln!("{section}: {count} programs swept on two targets");
    assert!(diffs.is_empty(), "{section}: {} differences ({count} programs swept):\n{}", diffs.len(), diffs.join("\n"));
}

#[test]
fn tarama_e2e() {
    tara("tests/e2e");
}

#[test]
fn tarama_m3() {
    tara("tests/m3");
}

#[test]
fn tarama_m4() {
    tara("tests/m4");
}

#[test]
fn tarama_m42() {
    tara("tests/m42");
}

#[test]
fn tarama_m43() {
    tara("tests/m43");
}

#[test]
fn tarama_m5() {
    tara("tests/m5");
}

#[test]
fn tarama_b0() {
    tara("tests/b0");
}

/// Scope of the sweep: every directory under `tests/` is a section; the lists point at real projects.
#[test]
fn tarama_her_seyi_kapsar() {
    let mut dirs: Vec<String> = std::fs::read_dir(root().join("tests"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .map(|p| format!("tests/{}", dir_name(&p)))
        .collect();
    dirs.sort();
    let mut sections: Vec<String> = SECTIONS.iter().chain(DELEGATED.iter().map(|(d, _)| d)).map(|s| s.to_string()).collect();
    sections.sort();
    assert_eq!(dirs, sections, "every directory under tests/ must be swept (a new directory is added to SECTIONS and to a sweep test, or to DELEGATED with its runner)");
    for (d, runner) in DELEGATED {
        assert!(root().join(runner).is_file(), "the runner `{runner}` of directory `{d}` does not exist");
        assert!(!SECTIONS.contains(d), "`{d}` is both swept and delegated");
    }
    for r in RAW {
        assert!(root().join(r).join("src/config.erkin").is_file(), "`{r}` in the RAW list is not a project");
    }
    for h in FAULTY {
        assert!(root().join("tests/b0").join(h.0).join("src/config.erkin").is_file(), "`{}` in the FAULTY list is not a project", h.0);
    }
}
