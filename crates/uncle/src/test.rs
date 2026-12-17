//! `uncle test`: compiles and runs the `<root>/tests/*.erkin` programs and
//! compares them with the expectations in their header comments. Every test file is an entry file and
//! may include `src/` files with `use`; the `main` of `src/<project>.erkin` is not part of the build.
//!
//! Headers: `// expected-exit: N` (required), `// expected-stdout: …`, `// args: a b`,
//! `// stdin: …`, `// target: x86_64-linux-elf|vm`. Escapes `\n`, `\t`, `\\`. `args`
//! is split with `cli::split_list` after unescaping (comma; `{{ … }}` is a literal group).
//!
//! Every test runs on two targets (B0): machine code and the meta-VM; the `target:` header selects only one.
//! Each target must meet the expectation separately; if the two targets give different results this is reported
//! separately (measuring the compiler with an independent runner: the difference is a bug of the code generator or the VM).

use crate::build::{exit_code, front_end_full, resolve_project, run_vm, write_atomic, Overrides, MACHINE, VM};
use erkin_meta::run::RealIo;
use erkin_syntax::diag::{self, Diagnostic};
use std::path::{Path, PathBuf};
use std::io::Write;
use std::process::{Command, Output, Stdio};

/// Expectations and run settings read from the header comments of a test file.
#[derive(Default)]
struct Expect {
    exit: Option<String>,
    stdout: Option<Vec<u8>>,
    /// `// args:` — split at commas after unescaping (`cli::split_list`).
    args: Vec<String>,
    /// `// stdin:` — written to stdin; stdin is empty if absent.
    stdin: Option<Vec<u8>>,
    /// `// target:` — runs only on this target.
    target: Option<String>,
}

/// Header names.
const HEADERS: [&str; 5] = ["expected-exit", "expected-stdout", "args", "stdin", "target"];

/// Old (Turkish) header names and their replacements: not silently ignored, rejected by name.
const OLD_HEADERS: [(&str, &str); 5] = [
    ("beklenen-cikis", "expected-exit"),
    ("beklenen-stdout", "expected-stdout"),
    ("argumanlar", "args"),
    ("girdi", "stdin"),
    ("hedef", "target"),
];

/// Reads the headers. Giving the same header twice or using an old header name is the reason a test is rejected (`Err`).
fn read_headers(src: &str) -> Result<Expect, String> {
    let mut e = Expect::default();
    let mut seen: Vec<&str> = Vec::new();
    for line in src.lines() {
        let Some(rest) = line.strip_prefix("// ") else { continue };
        let Some((name, value)) = rest.split_once(':') else { continue };
        if let Some((_, new)) = OLD_HEADERS.iter().find(|(old, _)| *old == name) {
            return Err(format!("`// {name}:` is the old header name; write `// {new}:`"));
        }
        if !HEADERS.contains(&name) {
            continue;
        }
        if seen.contains(&name) {
            return Err(format!("`// {name}:` header given twice"));
        }
        seen.push(name);
        // The single blank before the value is the separator; the rest (trailing blanks included) is the value.
        let raw = value.strip_prefix(' ').unwrap_or(value);
        match name {
            "expected-exit" => e.exit = Some(value.trim().to_string()),
            "expected-stdout" => e.stdout = Some(unescape(raw)),
            "args" => {
                let text = String::from_utf8_lossy(&unescape(raw)).into_owned();
                e.args = crate::cli::split_list(&text)
                    .map_err(|why| format!("invalid `args` header: {why}: `{}`", text.trim()))?;
            }
            "stdin" => e.stdin = Some(unescape(raw)),
            _ => e.target = Some(value.trim().to_string()),
        }
    }
    Ok(e)
}

/// Decodes the `\n`, `\t`, `\\` escapes; leaves an unknown escape as it is.
fn unescape(s: &str) -> Vec<u8> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some(o) => {
                out.push('\\');
                out.push(o);
            }
            None => out.push('\\'),
        }
    }
    out.into_bytes()
}

/// Runs the freshly written binary with `args`; if `stdin` is given the process reads it, otherwise
/// stdin is empty (`Command::output()` does not inherit stdin). Waits briefly and retries on ETXTBSY.
fn run_capture(path: &Path, args: &[String], stdin: Option<&[u8]>) -> std::io::Result<Output> {
    let mut tries = 0;
    loop {
        let mut cmd = Command::new(path);
        cmd.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
        cmd.stdin(if stdin.is_some() { Stdio::piped() } else { Stdio::null() });
        match cmd.spawn() {
            Err(e) if e.raw_os_error() == Some(26) && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => return Err(e),
            Ok(mut child) => {
                // The input is written on a separate thread so that the pipe does not clog if the program writes more than it reads.
                let writer = match (stdin, child.stdin.take()) {
                    (Some(data), Some(mut pipe)) => {
                        let data = data.to_vec();
                        Some(std::thread::spawn(move || {
                            // The program may exit without reading all of the input (EPIPE); this is not a test failure.
                            let _ = pipe.write_all(&data);
                        }))
                    }
                    _ => None,
                };
                let out = child.wait_with_output();
                if let Some(w) = writer {
                    let _ = w.join();
                }
                return out;
            }
        }
    }
}

/// Result of one test file; `targets` are the targets that ran (named in the report).
enum Outcome {
    Passed { targets: Vec<&'static str> },
    Failed(String),
}

/// Observed result of running on one target: exit code and stdout, or a VM diagnostic.
#[derive(PartialEq)]
enum Run {
    Exited { code: i32, stdout: Vec<u8> },
    /// VM diagnostic, rendered (`error[E0067]: … --> path:line:column`).
    Diagnosed(String),
}

impl Run {
    fn describe(&self) -> String {
        match self {
            Run::Exited { code, stdout } => format!("exit code {code}, stdout {:?}", String::from_utf8_lossy(stdout)),
            Run::Diagnosed(text) => format!("diagnostic {:?}", text.trim_end()),
        }
    }

    /// Compares with the expectation; the reason if it does not hold.
    fn check(&self, want_exit: i32, want_stdout: Option<&[u8]>) -> Option<String> {
        match self {
            Run::Diagnosed(text) => Some(text.trim_end().to_string()),
            Run::Exited { code, .. } if *code != want_exit => Some(format!("exit code {code}, expected {want_exit}")),
            Run::Exited { stdout, .. } => match want_stdout {
                Some(want) if stdout != want => Some(format!(
                    "stdout {:?}, expected {:?}",
                    String::from_utf8_lossy(stdout),
                    String::from_utf8_lossy(want)
                )),
                _ => None,
            },
        }
    }
}

/// Difference between the two targets, only the differing fields (`exit code 2 / 0`).
fn difference(machine: &Run, vm: &Run) -> String {
    match (machine, vm) {
        (Run::Exited { code: a, stdout: sa }, Run::Exited { code: b, stdout: sb }) => {
            let mut parts = Vec::new();
            if a != b {
                parts.push(format!("exit code {a} / {b}"));
            }
            if sa != sb {
                parts.push(format!("stdout {:?} / {:?}", String::from_utf8_lossy(sa), String::from_utf8_lossy(sb)));
            }
            parts.join(", ")
        }
        _ => format!("{} / {}", machine.describe(), vm.describe()),
    }
}

/// Runs one test file; `Err` is a compile/I-O diagnostic (with its path).
fn check_one(root: &Path, project: &str, file: &Path, cache: &Path, name: &str, shown_root: &Path) -> Result<Outcome, (PathBuf, Diagnostic)> {
    let shown = file.display().to_string();
    let src = std::fs::read_to_string(file).map_err(|e| (file.to_path_buf(), diag::io(&shown, e)))?;
    let expect = match read_headers(&src) {
        Ok(e) => e,
        Err(why) => return Ok(Outcome::Failed(why)),
    };
    let targets: Vec<&'static str> = match expect.target.as_deref() {
        None => vec![MACHINE, VM],
        Some(MACHINE) => vec![MACHINE],
        Some(VM) => vec![VM],
        Some(other) => {
            return Ok(Outcome::Failed(format!("invalid value for the `target` header: `{other}` ({MACHINE} or {VM})")))
        }
    };
    let fe = front_end_full(root, project, Some(file), &Overrides::default())?;
    let Some(exit_text) = expect.exit else {
        return Ok(Outcome::Failed("missing `// expected-exit: N` header".to_string()));
    };
    let Ok(want_exit) = exit_text.parse::<i32>() else {
        return Ok(Outcome::Failed(format!("`expected-exit` must be a number: `{exit_text}`")));
    };
    // Both targets see the same argv: `argv(0)` is the path the machine code was written to.
    let bin = cache.join(name);
    let mut runs: Vec<(&str, Run)> = Vec::new();
    for &t in &targets {
        let run = if t == MACHINE {
            let bytes = erkin_x86_64::compile(&fe.module);
            let bin = write_atomic(cache, name, &bytes).map_err(|d| (file.to_path_buf(), d))?;
            let out = run_capture(&bin, &expect.args, expect.stdin.as_deref())
                .map_err(|e| (bin.clone(), diag::io(&bin.display().to_string(), e)))?;
            Run::Exited { code: exit_code(out.status), stdout: out.stdout }
        } else {
            let mut argv = vec![bin.clone().into_os_string().into_encoded_bytes()];
            argv.extend(expect.args.iter().map(|a| a.as_bytes().to_vec()));
            let mut io = RealIo::new(Some(expect.stdin.clone().unwrap_or_default()), true);
            match run_vm(&fe, &argv, &mut io) {
                Ok(code) => Run::Exited { code, stdout: io.take_stdout() },
                Err((p, d)) => {
                    let rel = p.strip_prefix(root).unwrap_or(&p);
                    Run::Diagnosed(d.render(&shown_root.join(rel).display().to_string()))
                }
            }
        };
        runs.push((t, run));
    }
    let mut problems: Vec<String> = runs
        .iter()
        .filter_map(|(t, r)| r.check(want_exit, expect.stdout.as_deref()).map(|why| format!("failed ({t}): {why}")))
        .collect();
    if let [(_, machine), (_, vm)] = runs.as_slice() {
        if machine != vm {
            problems.push(format!("machine code and vm differ: {}", difference(machine, vm)));
        }
    }
    if problems.is_empty() {
        Ok(Outcome::Passed { targets })
    } else {
        Ok(Outcome::Failed(problems.join("; ")))
    }
}

/// `uncle test`: 0 if every test passes, 1 if any test fails, 2 if there is a diagnostic.
pub fn test(source: &Path) -> i32 {
    let project = match resolve_project(source) {
        Ok(p) => p,
        Err(d) => {
            eprint!("{}", d.render(&source.display().to_string()));
            return 2;
        }
    };
    let tests_dir = project.root.join("tests");
    let mut files: Vec<PathBuf> = match std::fs::read_dir(&tests_dir) {
        Ok(rd) => rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "erkin")).collect(),
        Err(e) => {
            let shown = source.join("tests").display().to_string();
            eprint!("{}", diag::io(&shown, e).render(&shown));
            return 2;
        }
    };
    files.sort();
    let cache = project.root.join("cache/tests");
    let (mut passed, total) = (0, files.len());
    for file in &files {
        let name = file.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
        match check_one(&project.root, &project.name, file, &cache, &name, source) {
            Ok(Outcome::Passed { targets }) => {
                println!("ok   {name} ({})", targets.join(", "));
                passed += 1;
            }
            Ok(Outcome::Failed(why)) => println!("FAIL {name}: {why}"),
            Err((path, d)) => {
                let rel = path.strip_prefix(&project.root).unwrap_or(&path);
                eprint!("{}", d.render(&source.join(rel).display().to_string()));
                return 2;
            }
        }
    }
    println!("{passed}/{total} passed");
    if passed == total { 0 } else { 1 }
}
