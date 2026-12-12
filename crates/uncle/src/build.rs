//! Derleme boru hattı: proje çözümleme, ayrıştırma, indirme, kod üretimi ve
//! çıktının atomik yazımı.

use crate::cli::BuildArgs;
use crate::sources::{hide_prefixes, load_project_sources, LibPaths, Sources};
use erkin_core::config::{parse_config, Config, ContractRef, Layer};
use erkin_core::ir::Module;
use erkin_core::lower::lower;
use erkin_syntax::diag::{self, Diagnostic};
use erkin_meta::contract::{ContractSet, LibRef};
use erkin_meta::expand::{Expander, ExpanderFactory};
use erkin_meta::load::{forbidden, load_contracts_from, load_profile, ProfilePaths, SearchPaths};
use erkin_meta::program::run_program_hooks;
use erkin_meta::run::{run_program, ProgramIo, RealIo};
use erkin_meta::vm::Vm;
use erkin_syntax::ast::{FileInfo, Program};
use erkin_syntax::span::Span;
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

/// Hedef adları (`config.erkin`'deki `target`).
pub const MACHINE: &str = "x86_64-linux-elf";
pub const VM: &str = "vm";

/// Ön yüzün çıktısı: indirilmiş modül, çözülmüş kontratlar, etkin hedef (config + `with`) ve
/// VM teşhislerini doğru dosyaya bağlamak için konumlayıcı.
pub struct Frontend {
    pub module: Module,
    pub contracts: Vec<(ResolvedContract, bool)>,
    pub target: String,
    pub locator: Locator,
    /// `use` çözümleri (bkz. `Sources::modules`).
    pub modules: Vec<(String, PathBuf)>,
    /// B2: etkin profil (`none` değilse): adı ve seçilen dosya.
    pub profile: Option<(String, PathBuf)>,
}

/// Birleşik programın dosyaları ve kontrat genişletmeleri: bir teşhisin `span.file`'ından yolu
/// bulur, genişletme konumundaki teşhise kontrat notunu ekler, iç önekleri siler.
pub struct Locator {
    files: Vec<PathBuf>,
    info: Vec<FileInfo>,
    expansions: Vec<(Span, String)>,
}

impl Locator {
    /// Teşhisin dosyası konumundan; konumsuz teşhis giriş dosyasına aittir. Konum bir kontrat
    /// genişletmesinin kelimesiyse mesaja *(`ad` kontratının açtığı kodda)* eklenir (M3 kuralı).
    pub fn locate(&self, d: Diagnostic) -> Failure {
        let owner = self.expansions.iter().find(|(s, _)| Some(*s) == d.span).map(|(_, c)| c.clone());
        let d = match owner {
            Some(c) => diag::in_contract_code(d, &c),
            None => d,
        };
        self.place(d)
    }

    fn place(&self, d: Diagnostic) -> Failure {
        let file = d.span.map_or(0, |s| s.file as usize);
        (self.files.get(file).unwrap_or(&self.files[0]).clone(), hide_prefixes(d, &self.info))
    }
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
) -> Result<Frontend, Failure> {
    let config = root.join("src/config.erkin");
    let read = |p: &Path| fs::read_to_string(p).map_err(|e| (p.to_path_buf(), diag::io(&p.display().to_string(), e)));
    let cfg_text = read(&config)?;
    let mut cfg: Config = parse_config(&cfg_text).map_err(|d| (config.clone(), d))?;
    overrides.apply(&mut cfg);

    let project_src = root.join("src");
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf));

    // B2 profil: kontratları config'inkilerden önce gelir (profil < config < komut); aynı
    // kontrat iki kez yazılırsa bir kez yüklenir. `none` hiçbir şey getirmez.
    let profile = match cfg.profile.as_str() {
        "none" => None,
        name => {
            let ppaths = ProfilePaths::from_env(&project_src, exe_dir.as_deref());
            Some(load_profile(name, &ppaths, cfg.profile_span).map_err(|(p, d)| (p.unwrap_or_else(|| config.clone()), d))?)
        }
    };
    let mut refs: Vec<(ContractRef, Option<PathBuf>)> = Vec::new();
    if let Some((path, prof)) = &profile {
        refs.extend(prof.contracts.iter().map(|(n, sp)| (ContractRef::Name(n.clone(), *sp), Some(path.clone()))));
    }
    for r in &cfg.contracts {
        let dup = matches!(r, ContractRef::Name(n, _) if refs.iter().any(|(q, _)| matches!(q, ContractRef::Name(m, _) if m == n)));
        if !dup {
            refs.push((r.clone(), None));
        }
    }

    let paths = SearchPaths::from_env(&project_src, exe_dir.as_deref());
    let set = load_contracts_from(&refs, &paths, root, &mut ExpanderFactory::default()).map_err(|(p, mut d)| {
        // Komuttan gelen kontrat başvurularının konumu config dosyasını göstermez; konumu sil.
        if overrides.contracts.is_some() && p == config {
            d.span = None;
        }
        (p, d)
    })?;
    // Yasak yetenekler kontrat kümesi çözüldükten sonra (`uses`/`extends` dahil), kancalardan önce.
    if let Some((_, prof)) = &profile {
        if let Some((contract, cap)) = forbidden(&set, &prof.forbid) {
            return Err((config.clone(), diag::capability_forbidden(&prof.name, &contract, &cap, cfg.profile_span)));
        }
    }
    let expander = Expander::new(&set, true).map_err(|d| locate_load_failure(&set, root, d))?;
    let lib = LibPaths::from_env(exe_dir.as_deref());
    let libs: Vec<(String, LibRef)> =
        set.contracts.iter().flat_map(|c| c.libs.iter().map(|l| (c.name.clone(), l.clone()))).collect();
    let Sources { program: prog, paths: files, modules } = load_project_sources(root, entry_module, test_file, &lib, &expander, &libs)?;
    let mut locator = Locator { files, info: prog.files.clone(), expansions: Vec::new() };
    // Kancalar config sırasıyla, katman numarasıyla koşar: 0 @metal … 3 @script.
    let layer = hook_layer(&prog, &cfg).map_err(|d| locator.place(d))?;
    let prog = run_program_hooks(&set, prog, layer as u64).map_err(|d| locator.place(d))?;
    check_contract_layers(&set, &cfg)?;
    locator.expansions = prog.expansions.clone();
    // `lower` katman kuralını birleşik programın bütün `@katman` satırlarına uygular: config
    // katmanı her dosyanın katmanından düşük olamaz (E0011, o dosyanın konumuyla).
    let module = lower(&prog, &cfg).map_err(|d| locator.locate(d))?;
    let contracts = set
        .contracts
        .iter()
        .zip(&set.exposed)
        .map(|(c, e)| (ResolvedContract { name: c.name.clone(), chain: c.chain.clone() }, *e))
        .collect();
    let profile = profile.map(|(path, prof)| (prof.name, path));
    Ok(Frontend { module, contracts, target: cfg.target, locator, modules, profile })
}

/// Modülü meta-VM'de koşturur (`target = vm`). `Ok(çıkış kodu)` ya da VM teşhisi, dosyasıyla.
pub fn run_vm(fe: &Frontend, args: &[Vec<u8>], io: &mut dyn ProgramIo) -> Result<i32, Failure> {
    run_program(&fe.module, args, io).map_err(|d| fe.locator.locate(d))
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
                    let items = crate::cli::split_list(v).map_err(|_| bad())?;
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
            // Komuttan gelen değerin config'te konumu yoktur.
            cfg.profile_span = None;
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

/// Teşhiste yol, kullanıcının verdiği köke göreli basılır.
fn shown_path(args: &BuildArgs, project: &Project, p: &Path) -> PathBuf {
    args.source.join(p.strip_prefix(&project.root).unwrap_or(p))
}

/// Projeyi çözer ve ön yüzden (ayrıştırma + indirme) geçirir. `compile` ve
/// `check` aynı yolu izler; teşhisi kendisi stderr'e basar.
fn front_end_project(args: &BuildArgs) -> Result<(Project, Frontend), ()> {
    let fail = |d: &Diagnostic| print_diag(d, &args.source);
    let project = resolve_project(&args.source).map_err(|d| fail(&d))?;
    let overrides = Overrides::parse(&args.with).map_err(|d| fail(&d))?;
    let entry = project.root.join("src").join(format!("{}.erkin", project.name));
    let shown = |p: &Path| shown_path(args, &project, p);
    if !entry.is_file() {
        let d = diag::project_entry_missing(&shown(&entry).display().to_string());
        return Err(fail(&d));
    }
    let fe = front_end_full(&project.root, &project.name, None, &overrides).map_err(|(p, d)| print_diag(&d, &shown(&p)))?;
    Ok((project, fe))
}

/// Makine kodu yazım yeri: `out_dir` yoksa `<root>/<default_dir>`; ad `as:` ya da proje adı.
fn output_path(args: &BuildArgs, project: &Project, out_dir: Option<&Path>, default_dir: &str) -> (PathBuf, String) {
    let dir = out_dir.map(Path::to_path_buf).unwrap_or_else(|| project.root.join(default_dir));
    let name = args.as_name.as_deref().unwrap_or(&project.name).to_string();
    (dir, name)
}

/// Kod üretip yazar (`vm` hedefi buraya gelmez).
fn write_machine_code(args: &BuildArgs, project: &Project, fe: &Frontend, out_dir: Option<&Path>, default_dir: &str) -> Result<PathBuf, ()> {
    let bytes = erkin_x86_64::compile(&fe.module);
    let (dir, name) = output_path(args, project, out_dir, default_dir);
    write_atomic(&dir, &name, &bytes).map_err(|d| print_diag(&d, &args.source))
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

/// `uncle check` çıktısı: etkin profil ve seçilen dosyası (proje dosyası köke göreli).
fn print_profile(project: &Project, profile: &Option<(String, PathBuf)>) {
    if let Some((name, p)) = profile {
        println!("profil {name} → {}", p.strip_prefix(&project.root).unwrap_or(p).display());
    }
}

/// `uncle check` çıktısı: kütüphaneden gelen ya da kütüphanedekini ezen her modül ve seçilen
/// dosya (proje dosyası köke göreli, kütüphane dosyası mutlak).
fn print_modules(project: &Project, modules: &[(String, PathBuf)]) {
    for (m, p) in modules {
        println!("modül {m} → {}", p.strip_prefix(&project.root).unwrap_or(p).display());
    }
}

/// `uncle check`: `compile` ile aynı ön yüz, ama kod üretmez ve hiçbir şey yazmaz.
pub fn check(args: &BuildArgs) -> i32 {
    match front_end_project(args) {
        Ok((project, fe)) => {
            println!("sorun yok: {}", project.name);
            print_profile(&project, &fe.profile);
            print_contracts(&project, &fe.contracts);
            print_modules(&project, &fe.modules);
            0
        }
        Err(()) => 2,
    }
}

/// `uncle compile`: çıktıyı yazar, teşhisleri kendisi stderr'e basar. `vm` hedefinin derleme
/// çıktısı yoktur: E0070, hiçbir şey yazılmaz.
pub fn compile(args: &BuildArgs) -> Result<PathBuf, ()> {
    let (project, fe) = front_end_project(args)?;
    if fe.target == VM {
        print_diag(&diag::vm_compile_only(), &args.source);
        return Err(());
    }
    write_machine_code(args, &project, &fe, args.to.as_deref(), "target")
}

/// Çalıştırılan sürecin çıkış kodu; sinyalle ölürse `128 + sinyal`.
pub fn exit_code(status: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

/// `uncle run`: `<root>/cache/<ad>`'a derler ve `args` ile çalıştırır (`argv(0)` ikilinin yolu).
/// `vm` hedefinde ikili yazılmaz; modül meta-VM'de koşar (`argv(0)` aynı yol, iki hedef aynı
/// argv'yi görsün). Dönen değer uncle'ın çıkış kodudur: derleme ya da VM teşhisinde 2, aksi
/// halde programın kodu.
pub fn run(args: &BuildArgs) -> i32 {
    if args.to.is_some() {
        print_diag(&diag::run_takes_no_to(), &args.source);
        return 2;
    }
    let Ok((project, fe)) = front_end_project(args) else {
        return 2;
    };
    if fe.target == VM {
        let (dir, name) = output_path(args, &project, None, "cache");
        let mut argv = vec![dir.join(name).into_os_string().into_encoded_bytes()];
        argv.extend(args.args.iter().map(|a| a.as_bytes().to_vec()));
        return match run_vm(&fe, &argv, &mut RealIo::new(None, false)) {
            Ok(code) => code,
            Err((p, d)) => {
                print_diag(&d, &shown_path(args, &project, &p));
                2
            }
        };
    }
    let Ok(out) = write_machine_code(args, &project, &fe, None, "cache") else {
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
