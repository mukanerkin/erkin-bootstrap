//! Derleme boru hattı: proje çözümleme, ayrıştırma, indirme, kod üretimi ve
//! çıktının atomik yazımı.

use crate::cli::BuildArgs;
use erkin_core::config::{parse_config, Config, Layer};
use erkin_core::ir::Module;
use erkin_core::lower::lower;
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::parser::parse;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Çözümlenmiş proje: kanonik kök dizin ve proje adı.
pub struct Project {
    pub root: PathBuf,
    pub name: String,
}

/// Kaynak yolunu kanonikleştirir; ad, kanonik yolun son bileşenidir
/// (`.` ve sondaki `/` bu sayede doğru adı verir).
pub fn resolve_project(source: &Path) -> Result<Project, Diagnostic> {
    let shown = source.display().to_string();
    let root = fs::canonicalize(source).map_err(|e| diag::io(&shown, e))?;
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| diag::invalid_project_name(&shown))?
        .to_string();
    Ok(Project { root, name })
}

/// Bir giriş dosyasını kod üretmeden indirir (ayrıştırma + `lower`). Teşhisle
/// birlikte teşhisin ait olduğu dosyanın yolunu döndürür. `layer` verilirse
/// config'teki katmanı ezer.
pub fn front_end(
    entry: &Path,
    config: &Path,
    layer: Option<Layer>,
) -> Result<Module, (PathBuf, Diagnostic)> {
    let read = |p: &Path| fs::read_to_string(p).map_err(|e| (p.to_path_buf(), diag::io(&p.display().to_string(), e)));
    let cfg_text = read(config)?;
    let mut cfg: Config = parse_config(&cfg_text).map_err(|d| (config.to_path_buf(), d))?;
    if let Some(l) = layer {
        cfg.layer = l;
    }
    let src = read(entry)?;
    let prog = parse(&src).map_err(|d| (entry.to_path_buf(), d))?;
    lower(&prog, &cfg).map_err(|d| (entry.to_path_buf(), d))
}

/// Bir giriş dosyasını derler (bkz. `front_end`) ve kod üretir.
pub fn build_file(
    entry: &Path,
    config: &Path,
    layer: Option<Layer>,
) -> Result<Vec<u8>, (PathBuf, Diagnostic)> {
    Ok(erkin_x86_64::compile(&front_end(entry, config, layer)?))
}

/// `with` anahtarlarını çözer; M1'de yalnız `layer`.
pub fn layer_override(with: &[(String, String)]) -> Result<Option<Layer>, Diagnostic> {
    let mut layer = None;
    for (k, v) in with {
        match (k.as_str(), Layer::parse(v)) {
            ("layer", Some(l)) => layer = Some(l),
            _ => return Err(diag::with_bad_option(k, v)),
        }
    }
    Ok(layer)
}

/// Çıktıyı geçici dosyaya yazıp `rename` eder; hata yarım dosya bırakmaz.
pub fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, Diagnostic> {
    let out = dir.join(name);
    let shown = out.display().to_string();
    let io = |e: std::io::Error| diag::io(&shown, e);
    fs::create_dir_all(dir).map_err(io)?;
    let tmp = dir.join(format!(".{name}.tmp"));
    fs::write(&tmp, bytes).map_err(io)?;
    let finish = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755)).and_then(|_| fs::rename(&tmp, &out));
    if let Err(e) = finish {
        let _ = fs::remove_file(&tmp);
        return Err(io(e));
    }
    Ok(out)
}

fn print_diag(d: &Diagnostic, path: &Path) {
    eprint!("{}", d.render(&path.display().to_string()));
}

/// Projeyi çözer ve ön yüzden (ayrıştırma + indirme) geçirir. `compile` ve
/// `check` aynı yolu izler; teşhisi kendisi stderr'e basar.
fn front_end_project(args: &BuildArgs) -> Result<(Project, Module), ()> {
    let fail = |d: &Diagnostic| print_diag(d, &args.source);
    let project = resolve_project(&args.source).map_err(|d| fail(&d))?;
    let layer = layer_override(&args.with).map_err(|d| fail(&d))?;
    let entry = project.root.join("src").join(format!("{}.erkin", project.name));
    let config = project.root.join("src/config.erkin");
    // Teşhiste yol, kullanıcının verdiği köke göreli basılır.
    let shown = |p: &Path| args.source.join(p.strip_prefix(&project.root).unwrap_or(p));
    if !entry.is_file() {
        let d = diag::project_entry_missing(&shown(&entry).display().to_string());
        return Err(fail(&d));
    }
    let module = front_end(&entry, &config, layer).map_err(|(p, d)| print_diag(&d, &shown(&p)))?;
    Ok((project, module))
}

/// Çözümleme + derleme + yazım; `out_dir` yoksa `<root>/<default_dir>` kullanılır.
pub fn compile_into(args: &BuildArgs, out_dir: Option<&Path>, default_dir: &str) -> Result<PathBuf, ()> {
    let (project, module) = front_end_project(args)?;
    let bytes = erkin_x86_64::compile(&module);
    let dir = out_dir.map(Path::to_path_buf).unwrap_or_else(|| project.root.join(default_dir));
    let name = args.as_name.as_deref().unwrap_or(&project.name);
    write_atomic(&dir, name, &bytes).map_err(|d| print_diag(&d, &args.source))
}

/// `uncle check`: `compile` ile aynı ön yüz, ama kod üretmez ve hiçbir şey yazmaz.
pub fn check(args: &BuildArgs) -> i32 {
    match front_end_project(args) {
        Ok((project, _)) => {
            println!("sorun yok: {}", project.name);
            0
        }
        Err(()) => 2,
    }
}

/// `uncle compile`: çıktıyı yazar, teşhisleri kendisi stderr'e basar.
pub fn compile(args: &BuildArgs) -> Result<PathBuf, ()> {
    compile_into(args, args.to.as_deref(), "target")
}

/// Çalıştırılan sürecin çıkış kodu; sinyalle ölürse `128 + sinyal`.
pub fn exit_code(status: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

/// `uncle run`: `<root>/cache/<ad>`'a derler ve çalıştırır. Dönen değer
/// uncle'ın çıkış kodudur: derleme teşhisinde 2, aksi halde programın kodu.
pub fn run(args: &BuildArgs) -> i32 {
    if args.to.is_some() {
        print_diag(&diag::run_takes_no_to(), &args.source);
        return 2;
    }
    let Ok(out) = compile_into(args, None, "cache") else {
        return 2;
    };
    // Aynı dosyayı yeni yazmışken başka bir fork yazma tutamacını miras almışsa ETXTBSY döner.
    let mut tries = 0;
    loop {
        match std::process::Command::new(&out).status() {
            Ok(st) => return exit_code(st),
            Err(e) if e.raw_os_error() == Some(26) && tries < 50 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => {
                print_diag(&diag::io(&out.display().to_string(), e), &args.source);
                return 2;
            }
        }
    }
}
