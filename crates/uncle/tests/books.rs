//! Stage 1: the example runner of the book projects.
//!
//! `tests/books/<project>/` is an uncle project; every example under `examples/` runs on two targets
//! (`x86_64-linux-elf` and `vm`) with `uncle run . with target:<target> [and args:…]`, with the project root
//! as the working directory. Example layout (00-shared):
//!
//! - `<name>.out` (required): the expected stdout, byte for byte.
//! - `<name>.args` (optional): the `args:` value; trailing newlines are dropped. Relative file
//!   paths are relative to the project root.
//! - `<name>.in` (optional): stdin.
//! - `<name>.code` (optional): the expected exit code; 0 if absent.
//! - `SOURCE.md` (required): names the source of every `<name>.out`.
//!
//! Not silent: an example without `.out`, an unrecognised file, a project without `examples/` or `SOURCE.md`,
//! an example that `SOURCE.md` does not mention and a difference on one of the two targets are test errors; the report
//! names the project, the example and the target. Every run is made on a temporary copy of the project.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

mod common;

fn root() -> PathBuf {
    std::fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps the directories of two tests that pick the same label apart.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-books-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Copies the directory (except `cache/` and `target/`) to a temporary place as `<temp>/<name>`.
fn copy_dir(from: &Path) -> PathBuf {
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

const TARGETS: [&str; 2] = ["x86_64-linux-elf", "vm"];

/// The files of one example.
#[derive(Default)]
struct Example {
    args: Option<String>,
    input: Option<Vec<u8>>,
    output: Option<Vec<u8>>,
    code: Option<String>,
}

/// Reads the `examples/` directory of a project; returns the layout error with its explanation.
fn read_examples(project: &Path, name: &str) -> Result<BTreeMap<String, Example>, String> {
    let dir = project.join("examples");
    if !project.join("src/config.erkin").is_file() {
        return Err(format!("{name}: not an uncle project (`src/config.erkin` is missing)"));
    }
    if !dir.is_dir() {
        return Err(format!("{name}: `examples/` directory is missing"));
    }
    let mut examples: BTreeMap<String, Example> = BTreeMap::new();
    let mut source = None;
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        let file_name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_dir() {
            return Err(format!("{name}: unrecognised directory under `examples/`: `{file_name}`"));
        }
        if file_name == "SOURCE.md" {
            source = Some(std::fs::read_to_string(&path).unwrap());
            continue;
        }
        let Some((stem, extension)) = file_name.rsplit_once('.').filter(|(k, _)| !k.is_empty()) else {
            return Err(format!("{name}: unrecognised file under `examples/`: `{file_name}`"));
        };
        let o = examples.entry(stem.to_string()).or_default();
        let bytes = std::fs::read(&path).unwrap();
        let text = || String::from_utf8(bytes.clone()).map_err(|_| format!("{name}: `{file_name}` is not UTF-8"));
        match extension {
            "args" => {
                let a = text()?.trim_end_matches(['\n', '\r']).to_string();
                if a.is_empty() {
                    return Err(format!("{name}: `{file_name}` is empty"));
                }
                o.args = Some(a);
            }
            "in" => o.input = Some(bytes),
            "out" => o.output = Some(bytes),
            "code" => o.code = Some(text()?.trim().to_string()),
            _ => return Err(format!("{name}: unrecognised file under `examples/`: `{file_name}` (extensions: .args .in .out .code)")),
        }
    }
    let Some(source) = source else {
        return Err(format!("{name}: `examples/SOURCE.md` is missing (the source of every `.out` is written there)"));
    };
    if examples.is_empty() {
        return Err(format!("{name}: no example under `examples/`"));
    }
    for (stem, o) in &examples {
        if o.output.is_none() {
            return Err(format!("{name}/{stem}: `{stem}.out` is missing (the expected stdout is required)"));
        }
        if !source.contains(&format!("{stem}.out")) {
            return Err(format!("{name}/{stem}: `SOURCE.md` does not mention the source of `{stem}.out`"));
        }
    }
    Ok(examples)
}

/// Runs the example on one target; returns the difference from the expectation with its explanation.
fn run_example(project: &Path, name: &str, stem: &str, o: &Example, target: &str) -> Option<String> {
    let who = format!("{name}/{stem} ({target})");
    let expected_code: i32 = match o.code.as_deref().map(str::parse).unwrap_or(Ok(0)) {
        Ok(k) => k,
        Err(_) => return Some(format!("{who}: `.code` is not a number: `{}`", o.code.as_deref().unwrap_or(""))),
    };
    let p = copy_dir(project);
    let mut args = vec!["run".to_string(), ".".to_string(), "with".to_string(), format!("target:{target}")];
    if let Some(a) = &o.args {
        args.push("and".to_string());
        args.push(format!("args:{a}"));
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(&p)
        .env("UNCLE_CONTRACTS_DIR", root().join("contracts"))
        .env_remove("UNCLE_LIB_DIR")
        .env("ERKIN_HOME", common::packages())
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The input is written on a separate thread so that the pipe does not clog if the program writes without reading.
    let mut stdin = child.stdin.take().unwrap();
    let input = o.input.clone().unwrap_or_default();
    let writer = std::thread::spawn(move || {
        // The program may exit without reading all of the input; a broken pipe is not an error.
        let _ = stdin.write_all(&input);
    });
    let result = child.wait_with_output().unwrap();
    writer.join().unwrap();
    let code = result.status.code();
    let expected = o.output.as_ref().unwrap();
    if code == Some(expected_code) && &result.stdout == expected {
        return None;
    }
    Some(format!(
        "{who}: expected exit {expected_code}, got {code:?}\n  expected stdout: {:?}\n  actual stdout:   {:?}\n  stderr: {}",
        String::from_utf8_lossy(expected),
        String::from_utf8_lossy(&result.stdout),
        String::from_utf8_lossy(&result.stderr)
    ))
}

/// Runs every example of every project under `stem` on two targets. The number of (example, target)
/// runs and all errors are returned.
fn run_books(stem: &Path, only: Option<&str>) -> (usize, Vec<String>) {
    let mut projects: Vec<PathBuf> = std::fs::read_dir(stem).unwrap().map(|e| e.unwrap().path()).collect();
    projects.sort();
    let mut errors = Vec::new();
    let mut count = 0;
    for project in projects {
        let name = project.file_name().unwrap().to_string_lossy().into_owned();
        if only.is_some_and(|y| y != name) {
            continue;
        }
        if !project.is_dir() {
            errors.push(format!("{name}: only project directories may be under `tests/books/`"));
            continue;
        }
        let examples = match read_examples(&project, &name) {
            Ok(o) => o,
            Err(e) => {
                errors.push(e);
                continue;
            }
        };
        for (example, o) in &examples {
            for target in TARGETS {
                count += 1;
                if let Some(h) = run_example(&project, &name, example, o, target) {
                    errors.push(h);
                }
            }
        }
    }
    (count, errors)
}

/// All book examples pass on two targets.
#[test]
fn book_examples_on_two_targets() {
    let (count, errors) = run_books(&root().join("tests/books"), None);
    eprintln!("tests/books: {count} (example, target) runs done");
    assert!(errors.is_empty(), "{} errors ({count} runs):\n{}", errors.len(), errors.join("\n"));
    assert!(count >= 4, "at least the sample port must run: {count}");
}

/// Proof of the runner: a sample port independent of any book, two examples × two targets.
#[test]
fn book_runner_sample() {
    let (count, errors) = run_books(&root().join("tests/books"), Some("sample_hello"));
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    assert_eq!(count, 4, "sample_hello: two examples must run on two targets");
}

/// Stage 4 acceptance (design b4 §3): the three float/decimal ports print byte for byte the output frozen from the
/// book's own toolchain (C `gcc`, Python 3.12, Go 1.27), on both targets. A named test so that a missing or
/// renamed port cannot pass silently (`book_examples_on_two_targets` only runs what exists).
#[test]
fn book_stage4_ports() {
    for name in ["c_guidance", "py_micrograd", "go_inventory_decimal"] {
        let (count, errors) = run_books(&root().join("tests/books"), Some(name));
        assert!(errors.is_empty(), "{name}: {}", errors.join("\n"));
        assert_eq!(count, 2, "{name}: one example on two targets must run");
    }
}

// ---- Layout errors: in a temporary book directory ----

/// Puts a copy of the sample port into a temporary book directory with a single project: (book directory, project).
fn temp_book() -> (PathBuf, PathBuf) {
    let p = copy_dir(&root().join("tests/books/sample_hello"));
    (p.parent().unwrap().to_path_buf(), p)
}

fn single_error(book: &Path, part: &str) {
    let (_, errors) = run_books(book, None);
    assert_eq!(errors.len(), 1, "a single error was expected: {errors:?}");
    assert!(errors[0].contains(part), "`{part}` was expected: {}", errors[0]);
}

#[test]
fn book_runner_missing_output() {
    let (book, p) = temp_book();
    std::fs::write(p.join("examples/new_example.in"), "x\n").unwrap();
    single_error(&book, "sample_hello/new_example: `new_example.out` is missing");
}

#[test]
fn book_runner_unknown_extension() {
    let (book, p) = temp_book();
    std::fs::write(p.join("examples/hello.txt"), "x\n").unwrap();
    single_error(&book, "unrecognised file under `examples/`: `hello.txt`");
}

#[test]
fn book_runner_no_examples() {
    let (book, p) = temp_book();
    std::fs::remove_dir_all(p.join("examples")).unwrap();
    single_error(&book, "sample_hello: `examples/` directory is missing");
}

#[test]
fn book_runner_source_not_mentioned() {
    let (book, p) = temp_book();
    let k = std::fs::read_to_string(p.join("examples/SOURCE.md")).unwrap();
    std::fs::write(p.join("examples/SOURCE.md"), k.replace("with_stdin.out", "")).unwrap();
    single_error(&book, "`SOURCE.md` does not mention the source of `with_stdin.out`");
}

#[test]
fn book_runner_wrong_output_names_target() {
    let (book, p) = temp_book();
    std::fs::write(p.join("examples/with_stdin.out"), "wrong\n").unwrap();
    let (count, errors) = run_books(&book, None);
    assert_eq!(count, 4);
    assert_eq!(errors.len(), 2, "a difference on both targets: {errors:?}");
    assert!(errors[0].starts_with("sample_hello/with_stdin (x86_64-linux-elf)"), "{}", errors[0]);
    assert!(errors[1].starts_with("sample_hello/with_stdin (vm)"), "{}", errors[1]);
}

#[test]
fn book_runner_single_target_difference() {
    // The address of a static buffer differs on the two targets (machine 0x401000, vm 1<<32; see b0.rs):
    // machine code returns 1, the VM 0. With 1 expected, only errors naming the VM must come out.
    let (book, p) = temp_book();
    std::fs::write(p.join("src/sample_hello.erkin"), "@metal\nstatic t[8]\nfn main() {\n    return (t >> 12) & 255\n}\n").unwrap();
    for f in ["hello", "with_stdin"] {
        for u in ["args", "in"] {
            let _ = std::fs::remove_file(p.join(format!("examples/{f}.{u}")));
        }
        std::fs::write(p.join(format!("examples/{f}.out")), "").unwrap();
        std::fs::write(p.join(format!("examples/{f}.code")), "1\n").unwrap();
    }
    let (count, errors) = run_books(&book, None);
    assert_eq!(count, 4);
    assert_eq!(errors.len(), 2, "only the vm must differ: {errors:?}");
    for h in &errors {
        assert!(h.contains("(vm): expected exit 1, got Some(0)"), "{h}");
    }
}

/// The `uncle test` of every book project that has a `tests/` directory passes on two targets (uncle test runs every test
/// on two targets anyway). Since these tests run nowhere else they must not stay silent.
#[test]
fn book_projects_uncle_tests() {
    let book = root().join("tests/books");
    let mut names: Vec<PathBuf> = std::fs::read_dir(&book)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("tests").is_dir())
        .collect();
    names.sort();
    assert!(names.len() >= 2, "at least the tests of c_range and zig_chip8 were expected: {names:?}");
    let mut errors = Vec::new();
    for project in &names {
        let p = copy_dir(project);
        let out = Command::new(env!("CARGO_BIN_EXE_uncle"))
            .current_dir(p.parent().unwrap())
            .env("UNCLE_CONTRACTS_DIR", root().join("contracts"))
            .env_remove("UNCLE_LIB_DIR")
            .env("ERKIN_HOME", common::packages())
            .args(["test", p.file_name().unwrap().to_str().unwrap()])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        if !out.status.success() {
            errors.push(format!(
                "{}: uncle test failed ({:?})\n{}{}",
                project.file_name().unwrap().to_string_lossy(),
                out.status.code(),
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }
    assert!(errors.is_empty(), "book projelerinin uncle testleri:\n{}", errors.join("\n"));
}
