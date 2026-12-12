//! `uncle test`: `<root>/tests/*.erkin` programlarını derler, çalıştırır ve
//! başlık yorumlarındaki beklentilerle karşılaştırır. Her test dosyası giriş dosyasıdır ve
//! `use` ile `src/` dosyalarını içerebilir; `src/<proje>.erkin`'in `main`'i derlemeye girmez.
//!
//! Başlıklar: `// beklenen-cikis: N` (zorunlu), `// beklenen-stdout: …`, `// argumanlar: a b`,
//! `// girdi: …` (stdin), `// hedef: x86_64-linux-elf|vm`. Kaçışlar `\n`, `\t`, `\\`. `argumanlar`
//! kaçış çözüldükten sonra `cli::split_list` ile bölünür (virgül; `{{ … }}` değişmez grup).

use crate::build::{build_file, exit_code, resolve_project, write_atomic, Overrides};
use erkin_syntax::diag::{self, Diagnostic};
use std::path::{Path, PathBuf};
use std::io::Write;
use std::process::{Command, Output, Stdio};

/// Bir test dosyasının başlık yorumlarından okunan beklentiler ve koşma ayarları.
#[derive(Default)]
struct Expect {
    exit: Option<String>,
    stdout: Option<Vec<u8>>,
    /// `// argumanlar:` — kaçışlar çözüldükten sonra virgüllerden bölünür (`cli::split_list`).
    args: Vec<String>,
    /// `// girdi:` — stdin'e yazılır; yoksa stdin boştur.
    stdin: Option<Vec<u8>>,
    /// `// hedef:` — yalnız bu hedefte koşar.
    target: Option<String>,
}

/// Testin koşacağı hedefler. Bu basamakta yalnız makine kodu koşar.
const MACHINE: &str = "x86_64-linux-elf";
const VM: &str = "vm";

/// Başlıkları okur. Aynı başlığın iki kez verilmesi testin kalma nedenidir (`Err`).
fn read_headers(src: &str) -> Result<Expect, String> {
    let mut e = Expect::default();
    let mut seen: Vec<&str> = Vec::new();
    for line in src.lines() {
        let Some(rest) = line.strip_prefix("// ") else { continue };
        let Some((name, value)) = rest.split_once(':') else { continue };
        if !["beklenen-cikis", "beklenen-stdout", "argumanlar", "girdi", "hedef"].contains(&name) {
            continue;
        }
        if seen.contains(&name) {
            return Err(format!("`// {name}:` başlığı iki kez verildi"));
        }
        seen.push(name);
        // Değerden önceki tek boşluk ayırıcıdır; kalanı (sondaki boşluklar dahil) değerdir.
        let raw = value.strip_prefix(' ').unwrap_or(value);
        match name {
            "beklenen-cikis" => e.exit = Some(value.trim().to_string()),
            "beklenen-stdout" => e.stdout = Some(unescape(raw)),
            "argumanlar" => {
                let text = String::from_utf8_lossy(&unescape(raw)).into_owned();
                e.args = crate::cli::split_list(&text)
                    .map_err(|why| format!("`argumanlar` başlığı geçersiz: {why}: `{}`", text.trim()))?;
            }
            "girdi" => e.stdin = Some(unescape(raw)),
            _ => e.target = Some(value.trim().to_string()),
        }
    }
    Ok(e)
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

/// Yeni yazılmış ikiliyi `args` ile çalıştırır; `stdin` verilirse süreç onu okur, verilmezse
/// stdin boştur (`Command::output()` stdin'i miras vermez). ETXTBSY'de kısa bekleyip yeniden dener.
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
                // Girdi ayrı iş parçacığında yazılır: program okumadan çok yazarsa boru tıkanmasın.
                let writer = match (stdin, child.stdin.take()) {
                    (Some(data), Some(mut pipe)) => {
                        let data = data.to_vec();
                        Some(std::thread::spawn(move || {
                            // Program girdinin hepsini okumadan çıkabilir (EPIPE); bu test hatası değil.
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

/// Bir test dosyasının sonucu.
enum Outcome {
    Passed,
    Failed(String),
    /// Hedefi bu basamakta koşturulamıyor; raporda adıyla listelenir.
    Skipped(String),
}

/// Bir test dosyasını sınar; `Err` derleme/G-Ç teşhisi (yolu ile birlikte).
fn check_one(root: &Path, project: &str, file: &Path, cache: &Path, name: &str) -> Result<Outcome, (PathBuf, Diagnostic)> {
    let shown = file.display().to_string();
    let src = std::fs::read_to_string(file).map_err(|e| (file.to_path_buf(), diag::io(&shown, e)))?;
    let expect = match read_headers(&src) {
        Ok(e) => e,
        Err(why) => return Ok(Outcome::Failed(why)),
    };
    match expect.target.as_deref() {
        None | Some(MACHINE) => {}
        Some(VM) => return Ok(Outcome::Skipped("vm hedefi henüz yok".to_string())),
        Some(other) => {
            return Ok(Outcome::Failed(format!("`hedef` başlığı için geçersiz değer: `{other}` ({MACHINE} ya da {VM})")))
        }
    }
    let bytes = build_file(root, project, Some(file), &Overrides::default())?;
    let Some(exit_text) = expect.exit else {
        return Ok(Outcome::Failed("`// beklenen-cikis: N` başlığı yok".to_string()));
    };
    let Ok(want_exit) = exit_text.parse::<i32>() else {
        return Ok(Outcome::Failed(format!("`beklenen-cikis` sayı olmalı: `{exit_text}`")));
    };
    let bin = write_atomic(cache, name, &bytes).map_err(|d| (file.to_path_buf(), d))?;
    let out = run_capture(&bin, &expect.args, expect.stdin.as_deref())
        .map_err(|e| (bin.clone(), diag::io(&bin.display().to_string(), e)))?;
    let got = exit_code(out.status);
    if got != want_exit {
        return Ok(Outcome::Failed(format!("çıkış kodu {got}, beklenen {want_exit}")));
    }
    if let Some(want) = expect.stdout {
        if out.stdout != want {
            return Ok(Outcome::Failed(format!(
                "stdout {:?}, beklenen {:?}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&want)
            )));
        }
    }
    Ok(Outcome::Passed)
}

/// `uncle test`: kalan test yoksa 0 (atlananlar adıyla listelenir), bir test kalırsa 1,
/// teşhis varsa 2.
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
    let (mut passed, mut skipped, total) = (0, 0, files.len());
    for file in &files {
        let name = file.file_stem().and_then(|s| s.to_str()).unwrap_or("?").to_string();
        match check_one(&project.root, &project.name, file, &cache, &name) {
            Ok(Outcome::Passed) => {
                println!("ok   {name}");
                passed += 1;
            }
            Ok(Outcome::Failed(why)) => println!("HATA {name}: {why}"),
            Ok(Outcome::Skipped(why)) => {
                println!("atlandı {name}: {why}");
                skipped += 1;
            }
            Err((path, d)) => {
                let rel = path.strip_prefix(&project.root).unwrap_or(&path);
                eprint!("{}", d.render(&source.join(rel).display().to_string()));
                return 2;
            }
        }
    }
    if skipped == 0 {
        println!("{passed}/{total} geçti");
    } else {
        println!("{passed}/{total} geçti, {skipped} atlandı");
    }
    if passed + skipped == total { 0 } else { 1 }
}
