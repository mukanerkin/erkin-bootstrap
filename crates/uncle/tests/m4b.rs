//! M4-1b end-to-end tests: short-circuit `&&` and `||` in the core (x86 binary).
//! Each test builds a small project, runs it with `uncle run` and looks at the exit code.

use std::path::PathBuf;
use std::process::{Command, Output};

fn uncle() -> Command {
    Command::new(env!("CARGO_BIN_EXE_uncle"))
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps the directories of two tests that pick the same label apart.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m4b-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Builds a project with `uncle new`, writes the source and runs it with `uncle run`.
fn run_source(tag: &str, source: &str) -> Output {
    let tmp = temp_dir(tag);
    let project = tmp.join("logic");
    let o = uncle().current_dir(&tmp).args(["new", "logic"]).output().unwrap();
    assert!(o.status.success(), "new must work: {}", String::from_utf8_lossy(&o.stderr));
    std::fs::write(project.join("src/logic.erkin"), source).unwrap();
    uncle().arg("run").arg(&project).output().unwrap()
}

fn exit_code(o: &Output) -> Option<i32> {
    assert!(o.stderr.is_empty() || o.status.code() != Some(2), "compile diagnostic: {}", String::from_utf8_lossy(&o.stderr));
    o.status.code()
}

/// A function with a side effect that increments the counter; short-circuit must not call it.
const SIDE: &str = "@metal\n\nstatic counter[8]\n\nfn side() {\n    store64(counter, load64(counter) + 1)\n    return 1\n}\n\n";

#[test]
fn short_circuit_and() {
    let src = format!(
        "{SIDE}fn main() {{\n    let a = 0 && side()\n    let b = 1 && side()\n    if 1 && 0 {{\n        return 200\n    }}\n    return a * 100 + b * 10 + load64(counter)\n}}\n"
    );
    let o = run_source("and", &src);
    assert_eq!(exit_code(&o), Some(11), "a=0, b=1, side must be called only once: {}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn short_circuit_or() {
    let src = format!(
        "{SIDE}fn main() {{\n    let a = 1 || side()\n    let b = 0 || side()\n    return a * 100 + b * 10 + load64(counter)\n}}\n"
    );
    let o = run_source("or", &src);
    assert_eq!(exit_code(&o), Some(111), "a=1, b=1, side must be called only once: {}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn logical_inside_argument() {
    // g(1, 1, 3) = 71; (0 || 1) && 1 = 1 → 100; g(2, 1 > 2 || 0, 0) = 2; 2 && 0 || 7 = 1.
    let src = format!(
        "{SIDE}fn g(x, y, z) {{\n    return x + y * 10 + z * 20\n}}\n\nfn main() {{\n    let r = g(1, 2 > 1 && 3 > 2, 3) + ((0 || 1) && 1) * 100 + g(2, 1 > 2 || 0, 0)\n    return r + (2 && 0 || 7) + load64(counter) * 50\n}}\n"
    );
    let o = run_source("argument", &src);
    assert_eq!(exit_code(&o), Some(174), "logical values inside arguments and a consistent stack: {}", String::from_utf8_lossy(&o.stderr));
}
