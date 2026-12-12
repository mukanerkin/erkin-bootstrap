//! `uncle test`: `<root>/tests/*.erkin` programlarını derler, çalıştırır ve
//! başlık yorumlarındaki beklentilerle karşılaştırır. Her test dosyası giriş dosyasıdır ve
//! `use` ile `src/` dosyalarını içerebilir; `src/<proje>.erkin`'in `main`'i derlemeye girmez.

use crate::build::{build_file, exit_code, resolve_project, write_atomic};
use erkin_syntax::diag::{self, Diagnostic};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Bir test dosyasının başlık yorumlarından okunan beklentiler.
struct Expect {
    exit: Option<String>,
    stdout: Option<Vec<u8>>,
}

fn read_headers(src: &str) -> Expect {
    let mut e = Expect { exit: None, stdout: None };
    for line in src.lines() {
        if let Some(v) = line.strip_prefix("// beklenen-cikis:") {
            e.exit = Some(v.trim().to_string());
        } else if let Some(v) = line.strip_prefix("// beklenen-stdout:") {
            e.stdout = Some(unescape(v.strip_prefix(' ').unwrap_or(v)));
        }
    }
    e
}

/// `\n`, `\t`, `\\` kaçışlarını çözer; bilinmeyen kaçışı olduğu gibi bırakır.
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

/// Yeni yazılmış ikiliyi çalıştırır; ETXTBSY'de kısa bekleyip yeniden dener.
fn run_capture(path: &Path) -> std::io::Result<Output> {
    let mut tries = 0;
    loop {
        match Command::new(path).output() {
            Err(e) if e.raw_os_error() == Some(26) && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            r => return r,
        }
    }
}

/// Bir test dosyasını sınar: `Ok(None)` geçti, `Ok(Some(neden))` kaldı,
/// `Err` derleme/G-Ç teşhisi (yolu ile birlikte).
fn check_one(root: &Path, project: &str, file: &Path, cache: &Path, name: &str) -> Result<Option<String>, (PathBuf, Diagnostic)> {
    let shown = file.display().to_string();
    let src = std::fs::read_to_string(file).map_err(|e| (file.to_path_buf(), diag::io(&shown, e)))?;
    let expect = read_headers(&src);
    let bytes = build_file(root, project, Some(file), None)?;
    let Some(exit_text) = expect.exit else {
        return Ok(Some("`// beklenen-cikis: N` başlığı yok".to_string()));
    };
    let Ok(want_exit) = exit_text.parse::<i32>() else {
        return Ok(Some(format!("`beklenen-cikis` sayı olmalı: `{exit_text}`")));
    };
    let bin = write_atomic(cache, name, &bytes).map_err(|d| (file.to_path_buf(), d))?;
    let out = run_capture(&bin).map_err(|e| (bin.clone(), diag::io(&bin.display().to_string(), e)))?;
    let got = exit_code(out.status);
    if got != want_exit {
        return Ok(Some(format!("çıkış kodu {got}, beklenen {want_exit}")));
    }
    if let Some(want) = expect.stdout {
        if out.stdout != want {
            return Ok(Some(format!(
                "stdout {:?}, beklenen {:?}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&want)
            )));
        }
    }
    Ok(None)
}

/// `uncle test`: hepsi geçerse 0, bir test kalırsa 1, teşhis varsa 2.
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
        match check_one(&project.root, &project.name, file, &cache, &name) {
            Ok(None) => {
                println!("ok   {name}");
                passed += 1;
            }
            Ok(Some(why)) => println!("HATA {name}: {why}"),
            Err((path, d)) => {
                let rel = path.strip_prefix(&project.root).unwrap_or(&path);
                eprint!("{}", d.render(&source.join(rel).display().to_string()));
                return 2;
            }
        }
    }
    println!("{passed}/{total} geçti");
    if passed == total { 0 } else { 1 }
}
