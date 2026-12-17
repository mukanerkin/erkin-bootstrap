//! M2 end-to-end tests: the e2e project, the `cat` example, division by zero.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn uncle() -> Command {
    Command::new(env!("CARGO_BIN_EXE_uncle"))
}

/// Root of the repository (`crates/uncle` is two levels up).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps the directories of two tests that pick the same label apart.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m2-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Builds `examples/cat` and returns the path of the binary.
fn build_cat(tag: &str) -> (PathBuf, PathBuf) {
    let tmp = temp_dir(tag);
    let to = format!("to:{}", tmp.display());
    let o = uncle().arg("compile").arg(root().join("examples/cat")).arg(to).output().unwrap();
    assert!(o.status.success(), "cat must build: {}", String::from_utf8_lossy(&o.stderr));
    let bin = tmp.join("cat");
    assert!(bin.is_file(), "the cat binary must be created");
    (tmp, bin)
}

#[test]
fn e2e_project_passes_with_m2() {
    let o = uncle().arg("test").arg(root().join("tests/e2e")).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "the e2e tests must pass: {out}{}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains("12/12 passed"), "12/12 must pass: {out}");
}

#[test]
fn cat_prints_file() {
    let (tmp, bin) = build_cat("cat-dosya");
    // UTF-8 content and a 10 KB content larger than 4096 (needs several reads).
    let utf8 = "naïve café — ñ λ €\n".as_bytes().to_vec();
    let big: Vec<u8> = (0..10 * 1024).map(|i| (i * 7 % 251) as u8).collect();
    for (name, content) in [("utf8.txt", utf8), ("big.bin", big)] {
        let path = tmp.join(name);
        std::fs::write(&path, &content).unwrap();
        let o = Command::new(&bin).arg(&path).output().unwrap();
        assert!(o.status.success(), "cat must exit 0 for `{name}`");
        assert_eq!(o.stdout, content, "the output for `{name}` must equal the file");
    }
}

#[test]
fn cat_stdin() {
    let (_tmp, bin) = build_cat("cat-stdin");
    let mut c = Command::new(&bin).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(b"abc").unwrap();
    let o = c.wait_with_output().unwrap();
    assert!(o.status.success(), "cat with stdin must exit 0");
    assert_eq!(o.stdout, b"abc", "the stdin content must be written as it is");
}

#[test]
fn cat_missing_file_exits_1() {
    let (tmp, bin) = build_cat("cat-yok");
    let o = Command::new(&bin).arg(tmp.join("yok.txt")).output().unwrap();
    assert_eq!(o.status.code(), Some(1), "the exit code must be 1 for a missing file");
    assert!(o.stdout.is_empty(), "stdout must be empty for a missing file");
}

#[test]
fn divide_by_zero_136() {
    let tmp = temp_dir("division");
    let project = tmp.join("div");
    let o = uncle().current_dir(&tmp).args(["new", "div"]).output().unwrap();
    assert!(o.status.success(), "new must work: {}", String::from_utf8_lossy(&o.stderr));
    std::fs::write(project.join("src/div.erkin"), "@metal\n\nfn main() {\n    return udiv(1, 0)\n}\n").unwrap();
    let o = uncle().arg("run").arg(&project).output().unwrap();
    assert_eq!(o.status.code(), Some(136), "division by zero must be SIGFPE → 128+8 = 136");
}
