//! Derleme boru hattı: proje çözümleme, ayrıştırma, indirme, kod üretimi ve
//! çıktının atomik yazımı.

use crate::cli::BuildArgs;
use crate::sources::{hide_prefixes, load_project_sources};
use erkin_core::config::{parse_config, Config, ContractRef, Layer};
use erkin_core::ir::Module;
use erkin_core::lower::lower;
use erkin_syntax::diag::{self, Diagnostic};
use erkin_meta::contract::ContractSet;
use erkin_meta::expand::{Expander, ExpanderFactory};
use erkin_meta::load::{load_contracts, SearchPaths};
use erkin_meta::program::run_program_hooks;
use erkin_meta::vm::Vm;
use erkin_syntax::ast::Program;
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

/// Ön yüzün çözdüğü bir kontrat: ad ve `extends` zinciri (`[kendisi, alttaki, ...]`).
pub struct ResolvedContract {
    pub name: String,
    pub chain: Vec<PathBuf>,
}

type Failure = (PathBuf, Diagnostic);

/// Kontratların `layers`'ını config katmanına karşı denetler (kaynaktakilerle aynı kural).
fn check_contract_layers(set: &ContractSet, cfg: &Config) -> Result<(), Failure> {
    for c in &set.contracts {
        for (name, span) in &c.layers {
            let fail = |d| (c.chain[0].clone(), d);
            let layer = Layer::parse(name).ok_or_else(|| fail(diag::unknown_layer(name, *span)))?;
            if cfg.layer < layer {
                return Err(fail(diag::layer_too_low(cfg.layer.name(), layer.name(), *span)));
            }
        }
    }
    Ok(())
}

/// `Expander::new` hatası kontrat adı taşır ama yolu taşımaz; hangi kontratın
/// yüklenemediğini bulup dosyasını döndürür.
fn locate_load_failure(set: &ContractSet, root: &Path, d: Diagnostic) -> Failure {
    let path = set
        .contracts
        .iter()
        .find(|c| Vm::load(c.module.clone(), &c.name).is_err())
        .map(|c| c.chain[0].clone())
        .unwrap_or_default();
    // Bu teşhislerin konumu yoktur; dosyayı mesaja yaz.
    let d = if d.span.is_none() {
        diag::in_contract_file(d, &path.strip_prefix(root).unwrap_or(&path).display().to_string())
    } else {
        d
    };
    (path, d)
}

/// `program` kancalarına verilen katman: giriş dosyasının `@katman` satırı (birden çoksa en
/// yükseği), yoksa config'teki. Bilinmeyen katman adı burada E0012 olur. Öteki dosyaların
/// katmanı `Program.files`'tadır.
fn hook_layer(prog: &Program, cfg: &Config) -> Result<Layer, Diagnostic> {
    let mut highest = None;
    for (name, span) in prog.layers.iter().filter(|(_, s)| s.file == 0) {
        let l = Layer::parse(name).ok_or_else(|| diag::unknown_layer(name, *span))?;
        highest = highest.max(Some(l));
    }
    Ok(highest.unwrap_or(cfg.layer))
}

/// Bir projeyi kod üretmeden indirir: config → kontratlar → kaynakları bulma ve her dosyayı
/// ayrıştırma (kontrat genişletmesiyle) → birleştirme ve görünürlük → `program` kancaları →
/// katman kuralı (dosya başına) → `lower`. Teşhisle birlikte teşhisin ait olduğu dosyanın
/// yolunu döndürür (`span.file`'a göre). `overrides` config'teki değerleri ezer.
/// `test_file` verilirse giriş o dosyadır (bkz. `sources::load_project_sources`).
pub fn front_end_full(
    root: &Path,
    entry_module: &str,
    test_file: Option<&Path>,
    overrides: &Overrides,
) -> Result<(Module, Vec<(ResolvedContract, bool)>), Failure> {
    let config = root.join("src/config.erkin");
    let read = |p: &Path| fs::read_to_string(p).map_err(|e| (p.to_path_buf(), diag::io(&p.display().to_string(), e)));
    let cfg_text = read(&config)?;
    let mut cfg: Config = parse_config(&cfg_text).map_err(|d| (config.clone(), d))?;
    overrides.apply(&mut cfg);

    let project_src = root.join("src");
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));
    let paths = SearchPaths::from_env(&project_src, exe_dir.as_deref());
    let set = load_contracts(&cfg.contracts, &paths, root, &mut ExpanderFactory::default()).map_err(|(p, mut d)| {
        // Komuttan gelen kontrat başvurularının konumu config dosyasını göstermez; konumu sil.
        if overrides.contracts.is_some() && p == config {
            d.span = None;
        }
        (p, d)
    })?;
    let expander = Expander::new(&set, true).map_err(|d| locate_load_failure(&set, root, d))?;
    let (prog, files) = load_project_sources(root, entry_module, test_file, &expander)?;
    // Teşhisin dosyası konumundan; konumsuz teşhis giriş dosyasına aittir. İç önekler silinir.
    let info = prog.files.clone();
    let at = |d: Diagnostic| {
        let file = d.span.map_or(0, |s| s.file as usize);
        (files.get(file).unwrap_or(&files[0]).clone(), hide_prefixes(d, &info))
    };
    // Kancalar config sırasıyla, katman numarasıyla koşar: 0 @metal … 3 @script.
    let layer = hook_layer(&prog, &cfg).map_err(at)?;
    let prog = run_program_hooks(&set, prog, layer as u64).map_err(at)?;
    check_contract_layers(&set, &cfg)?;
    // `lower` katman kuralını birleşik programın bütün `@katman` satırlarına uygular: config
    // katmanı her dosyanın katmanından düşük olamaz (E0011, o dosyanın konumuyla).
    let module = lower(&prog, &cfg).map_err(|d| {
        let owner = prog.expansions.iter().find(|(s, _)| Some(*s) == d.span).map(|(_, c)| c.clone());
        at(match owner {
            Some(c) => diag::in_contract_code(d, &c),
            None => d,
        })
    })?;
    let resolved = set
        .contracts
        .iter()
        .zip(&set.exposed)
        .map(|(c, e)| (ResolvedContract { name: c.name.clone(), chain: c.chain.clone() }, *e))
        .collect();
    Ok((module, resolved))
}

/// Bir projeyi (ya da `test_file` ile bir test programını) derler ve kod üretir.
pub fn build_file(
    root: &Path,
    entry_module: &str,
    test_file: Option<&Path>,
    overrides: &Overrides,
) -> Result<Vec<u8>, (PathBuf, Diagnostic)> {
    let (module, _) = front_end_full(root, entry_module, test_file, overrides)?;
    Ok(erkin_x86_64::compile(&module))
}

/// Komut satırının `with` öğelerinden gelen config ezmeleri (`profil < config < komut`).
#[derive(Debug, Default)]
pub struct Overrides {
    layer: Option<Layer>,
    target: Option<String>,
    profile: Option<String>,
    contracts: Option<Vec<ContractRef>>,
}

impl Overrides {
    /// `with` öğelerini çözer ve değerleri config'in kurallarıyla denetler; geçersiz değer
    /// konumsuz E0021'dir. Anahtar adları ve tekrarlar `cli`'da denetlenmiştir.
    pub fn parse(with: &[(String, String)]) -> Result<Overrides, Diagnostic> {
        let mut o = Overrides::default();
        for (k, v) in with {
            let bad = || {
                let mut d = diag::config_bad_value(k, v, erkin_syntax::span::Span::new(1, 1));
                d.span = None;
                d
            };
            match k.as_str() {
                "layer" => o.layer = Some(Layer::parse(v).ok_or_else(bad)?),
                // Değer config ayrıştırıcısına verilir ki kabul edilen değerler tek yerde kalsın;
                // ayrıştırılan değer aynen geri gelmiyorsa (yorum, satır sonu) reddedilir.
                "target" | "profile" => {
                    let cfg = parse_config(&format!("{k} = {v}")).map_err(|_| bad())?;
                    let got = if k == "target" { cfg.target } else { cfg.profile };
                    if &got != v {
                        return Err(bad());
                    }
                    if k == "target" {
                        o.target = Some(got);
                    } else {
                        o.profile = Some(got);
                    }
                }
                "contracts" => {
                    let items: Vec<&str> = v.split_whitespace().collect();
                    if items.iter().any(|i| i.contains(',')) {
                        return Err(bad());
                    }
                    let cfg = parse_config(&format!("contracts = [{}]", items.join(", "))).map_err(|_| bad())?;
                    if cfg.contracts.len() != items.len() {
                        return Err(bad());
                    }
                    o.contracts = Some(cfg.contracts);
                }
                _ => return Err(bad()),
            }
        }
        Ok(o)
    }

    fn apply(&self, cfg: &mut Config) {
        if let Some(l) = self.layer {
            cfg.layer = l;
        }
        if let Some(t) = &self.target {
            cfg.target = t.clone();
        }
        if let Some(p) = &self.profile {
            cfg.profile = p.clone();
        }
        if let Some(c) = &self.contracts {
            cfg.contracts = c.clone();
        }
    }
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
fn front_end_project(args: &BuildArgs) -> Result<(Project, Module, Vec<(ResolvedContract, bool)>), ()> {
    let fail = |d: &Diagnostic| print_diag(d, &args.source);
    let project = resolve_project(&args.source).map_err(|d| fail(&d))?;
    let overrides = Overrides::parse(&args.with).map_err(|d| fail(&d))?;
    let entry = project.root.join("src").join(format!("{}.erkin", project.name));
    // Teşhiste yol, kullanıcının verdiği köke göreli basılır.
    let shown = |p: &Path| args.source.join(p.strip_prefix(&project.root).unwrap_or(p));
    if !entry.is_file() {
        let d = diag::project_entry_missing(&shown(&entry).display().to_string());
        return Err(fail(&d));
    }
    let (module, contracts) = front_end_full(&project.root, &project.name, None, &overrides).map_err(|(p, d)| print_diag(&d, &shown(&p)))?;
    Ok((project, module, contracts))
}

/// Çözümleme + derleme + yazım; `out_dir` yoksa `<root>/<default_dir>` kullanılır.
pub fn compile_into(args: &BuildArgs, out_dir: Option<&Path>, default_dir: &str) -> Result<PathBuf, ()> {
    let (project, module, _) = front_end_project(args)?;
    let bytes = erkin_x86_64::compile(&module);
    let dir = out_dir.map(Path::to_path_buf).unwrap_or_else(|| project.root.join(default_dir));
    let name = args.as_name.as_deref().unwrap_or(&project.name);
    write_atomic(&dir, name, &bytes).map_err(|d| print_diag(&d, &args.source))
}

/// `uncle check` çıktısı: config'te listelenen her kontrat ve `extends` zinciri.
/// Yollar proje köküne görelidir; kök dışındakiler mutlak yazılır.
fn print_contracts(project: &Project, contracts: &[(ResolvedContract, bool)]) {
    let shown = |p: &Path| p.strip_prefix(&project.root).unwrap_or(p).display().to_string();
    let listed: Vec<&ResolvedContract> = contracts.iter().filter(|(_, e)| *e).map(|(c, _)| c).collect();
    let width = listed.iter().map(|c| c.name.chars().count()).max().unwrap_or(0);
    for c in listed {
        let chain: Vec<String> = c.chain.iter().map(|p| shown(p)).collect();
        println!("kontrat {:<width$} → {}", c.name, chain.join(" ⟶ "));
    }
}

/// `uncle check`: `compile` ile aynı ön yüz, ama kod üretmez ve hiçbir şey yazmaz.
pub fn check(args: &BuildArgs) -> i32 {
    match front_end_project(args) {
        Ok((project, _, contracts)) => {
            println!("sorun yok: {}", project.name);
            print_contracts(&project, &contracts);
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

/// `uncle run`: `<root>/cache/<ad>`'a derler ve `args` ile çalıştırır (`argv(0)` ikilinin yolu).
/// Dönen değer uncle'ın çıkış kodudur: derleme teşhisinde 2, aksi halde programın kodu.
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
        match std::process::Command::new(&out).args(&args.args).status() {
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
