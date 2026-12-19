//! Build pipeline: project resolution, parsing, lowering, code generation and
//! atomic writing of the output.

use crate::cli::BuildArgs;
use crate::sources::{hide_prefixes, load_project_sources, LibPaths, Sources};
use erkin_core::config::{parse_config, Config, ContractRef, Layer};
use erkin_core::ir::Module;
use erkin_core::lower::lower;
use erkin_syntax::diag::{self, Diagnostic};
use erkin_meta::contract::{ContractSet, LibRef};
use erkin_meta::expand::{Expander, ExpanderFactory};
use erkin_meta::load::{forbidden, is_core_contract, load_contracts_with_core, load_profile, ProfilePaths, SearchPaths};
use erkin_meta::program::run_program_hooks;
use erkin_meta::run::{run_program, ProgramIo, RealIo};
use erkin_meta::vm::Vm;
use erkin_syntax::ast::{FileInfo, Program};
use erkin_syntax::span::Span;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// A resolved project: canonical root directory and project name.
pub struct Project {
    pub root: PathBuf,
    pub name: String,
}

/// Canonicalizes the source path; the name is the last component of the canonical path
/// (so `.` and a trailing `/` give the right name).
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

/// A contract resolved by the front end: name and `extends` chain (`[itself, the one below, ...]`).
pub struct ResolvedContract {
    pub name: String,
    pub chain: Vec<PathBuf>,
}

type Failure = (PathBuf, Diagnostic);

/// Checks the `layers` of the contracts against the config layer (same rule as the ones in the source).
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

/// An `Expander::new` error carries the contract name but not the path; finds which contract
/// could not be loaded and returns its file.
fn locate_load_failure(set: &ContractSet, root: &Path, d: Diagnostic) -> Failure {
    let path = set
        .contracts
        .iter()
        .find(|c| Vm::load(c.module.clone(), &c.name).is_err())
        .map(|c| c.chain[0].clone())
        .unwrap_or_default();
    // These diagnostics have no position; put the file in the message.
    let d = if d.span.is_none() {
        diag::in_contract_file(d, &path.strip_prefix(root).unwrap_or(&path).display().to_string())
    } else {
        d
    };
    (path, d)
}

/// The layer passed to the `program` hooks: the `@layer` line of the entry file (the highest one
/// if there are several), otherwise the one in config. An unknown layer name becomes E0012 here. The
/// layers of the other files are in `Program.files`.
fn hook_layer(prog: &Program, cfg: &Config) -> Result<Layer, Diagnostic> {
    let mut highest = None;
    for (name, span) in prog.layers.iter().filter(|(_, s)| s.file == 0) {
        let l = Layer::parse(name).ok_or_else(|| diag::unknown_layer(name, *span))?;
        highest = highest.max(Some(l));
    }
    Ok(highest.unwrap_or(cfg.layer))
}

/// Target names (`target` in `config.erkin`).
pub const MACHINE: &str = "x86_64-linux-elf";
pub const VM: &str = "vm";

/// Output of the front end: lowered module, resolved contracts, effective target (config + `with`) and
/// the locator that binds VM diagnostics to the right file.
pub struct Frontend {
    pub module: Module,
    pub contracts: Vec<(ResolvedContract, bool)>,
    pub target: String,
    pub locator: Locator,
    /// `use` resolutions (see `Sources::modules`).
    pub modules: Vec<(String, PathBuf)>,
    /// B2: the effective profile (if not `none`): its name and the selected file.
    pub profile: Option<(String, PathBuf)>,
}

/// Files of the combined program and contract expansions: finds the path from the `span.file` of a diagnostic,
/// adds the contract note to a diagnostic at an expansion position, strips internal prefixes.
pub struct Locator {
    files: Vec<PathBuf>,
    info: Vec<FileInfo>,
    expansions: Vec<(Span, String)>,
}

impl Locator {
    /// From the position of the diagnostic's file; a diagnostic without a position belongs to the entry file. If the position is a word of a contract
    /// expansion, *(in code opened by contract `name`)* is appended to the message (M3 rule).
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

/// Lowers a project without code generation: config → contracts → finding the sources and parsing each file
/// (with contract expansion) → merging and visibility → `program` hooks →
/// layer rule (per file) → `lower`. Returns the diagnostic together with the path of the file
/// it belongs to (by `span.file`). `overrides` override the values in config.
/// If `test_file` is given the entry is that file (see `sources::load_project_sources`).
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

    // B2 profile: its contracts come before those of config (profile < config < command); the same
    // contract written twice is loaded once. `none` brings nothing.
    let profile = match cfg.profile.as_str() {
        "none" => None,
        name => {
            let mut ppaths = ProfilePaths::from_env(&project_src, exe_dir.as_deref());
            ppaths.embedded = crate::profiles::FILES;
            Some(load_profile(name, &ppaths, cfg.profile_span).map_err(|(p, d)| (p.unwrap_or_else(|| config.clone()), d))?)
        }
    };
    // Step 4.5 precedence: `with` > config > profile for `target`, `layer` and `memory` (`forbid` is checked below
    // on the final contract set, so nothing can bring back what the profile forbids).
    let mut memory: Option<(ContractRef, Option<PathBuf>)> = cfg.memory.as_ref().map(|m| {
        let sp = cfg.memory_span.unwrap_or(erkin_syntax::span::Span::new(1, 1));
        (ContractRef::Name(m.clone(), sp), None)
    });
    if let Some((path, prof)) = &profile {
        if !cfg.target_set {
            if let Some((t, _)) = &prof.target {
                cfg.target = t.clone();
            }
        }
        if !cfg.layer_set {
            if let Some(l) = prof.layer.as_ref().and_then(|(l, _)| Layer::parse(l)) {
                cfg.layer = l;
            }
        }
        if memory.is_none() {
            memory = prof.memory.as_ref().map(|(m, sp)| (ContractRef::Name(m.clone(), *sp), Some(path.clone())));
        }
    }
    let mut refs: Vec<(ContractRef, Option<PathBuf>)> = Vec::new();
    if let Some((path, prof)) = &profile {
        refs.extend(prof.contracts.iter().map(|(n, sp)| (ContractRef::Name(n.clone(), *sp), Some(path.clone()))));
    }
    // The memory model is the contract of that name: the same binary as listing it (after the profile's contracts).
    refs.extend(memory.filter(|(r, _)| !matches!(r, ContractRef::Name(n, _) if refs.iter().any(|(q, _)| matches!(q, ContractRef::Name(m, _) if m == n)))));
    for r in &cfg.contracts {
        let dup = matches!(r, ContractRef::Name(n, _) if refs.iter().any(|(q, _)| matches!(q, ContractRef::Name(m, _) if m == n)));
        if !dup {
            refs.push((r.clone(), None));
        }
    }

    let paths = SearchPaths::from_env(&project_src, exe_dir.as_deref());
    let set = load_contracts_with_core(&refs, &paths, root, &mut ExpanderFactory::default()).map_err(|(p, mut d)| {
        // The position of contract references from the command does not point to the config file; delete the position.
        if (overrides.contracts.is_some() || overrides.memory.is_some()) && p == config {
            d.span = None;
        }
        (p, d)
    })?;
    // Forbidden capabilities after the contract set is resolved (`uses`/`extends` included), before the hooks.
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
    // Hooks run in config order, by layer number: 0 @metal … 3 @script.
    let layer = hook_layer(&prog, &cfg).map_err(|d| locator.place(d))?;
    let prog = run_program_hooks(&set, prog, layer as u64).map_err(|d| locator.place(d))?;
    check_contract_layers(&set, &cfg)?;
    locator.expansions = prog.expansions.clone();
    // `lower` applies the layer rule to all `@layer` lines of the combined program: the config
    // layer cannot be lower than the layer of any file (E0011, with the position of that file).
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

/// Runs the module on the meta-VM (`target = vm`). `Ok(exit code)` or a VM diagnostic, with its file.
pub fn run_vm(fe: &Frontend, args: &[Vec<u8>], io: &mut dyn ProgramIo) -> Result<i32, Failure> {
    run_program(&fe.module, args, io).map_err(|d| fe.locator.locate(d))
}

/// Config overrides from the `with` items of the command line (`profile < config < command`).
#[derive(Debug, Default)]
pub struct Overrides {
    layer: Option<Layer>,
    target: Option<String>,
    profile: Option<String>,
    contracts: Option<Vec<ContractRef>>,
    memory: Option<String>,
}

impl Overrides {
    /// Resolves the `with` items and checks the values with the rules of config; an invalid value
    /// is a positionless E0021. Key names and duplicates were checked in `cli`.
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
                // The value is given to the config parser so that accepted values live in one place;
                // if the parsed value does not come back unchanged (comment, line end) it is rejected.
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
                "memory" => {
                    if !erkin_core::config::MEMORY_MODELS.contains(&v.as_str()) {
                        return Err(bad());
                    }
                    o.memory = Some(v.clone());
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
            cfg.layer_set = true;
        }
        if let Some(t) = &self.target {
            cfg.target = t.clone();
            cfg.target_set = true;
        }
        if let Some(m) = &self.memory {
            cfg.memory = Some(m.clone());
            cfg.memory_span = None;
        }
        if let Some(p) = &self.profile {
            cfg.profile = p.clone();
            // The value from the command has no position in config.
            cfg.profile_span = None;
        }
        if let Some(c) = &self.contracts {
            cfg.contracts = c.clone();
        }
    }
}

/// Writes the output to a temporary file and `rename`s it; an error leaves no half-written file.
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

/// In a diagnostic the path is printed relative to the root the user gave.
fn shown_path(args: &BuildArgs, project: &Project, p: &Path) -> PathBuf {
    args.source.join(p.strip_prefix(&project.root).unwrap_or(p))
}

/// Resolves the project and passes it through the front end (parsing + lowering). `compile` and
/// `check` follow the same path; it prints the diagnostic to stderr itself.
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

/// Machine code destination: `<root>/<default_dir>` if `out_dir` is absent; the name is `as:` or the project name.
fn output_path(args: &BuildArgs, project: &Project, out_dir: Option<&Path>, default_dir: &str) -> (PathBuf, String) {
    let dir = out_dir.map(Path::to_path_buf).unwrap_or_else(|| project.root.join(default_dir));
    let name = args.as_name.as_deref().unwrap_or(&project.name).to_string();
    (dir, name)
}

/// Generates code and writes it (the `vm` target does not come here).
fn write_machine_code(args: &BuildArgs, project: &Project, fe: &Frontend, out_dir: Option<&Path>, default_dir: &str) -> Result<PathBuf, ()> {
    let bytes = erkin_x86_64::compile(&fe.module);
    let (dir, name) = output_path(args, project, out_dir, default_dir);
    write_atomic(&dir, &name, &bytes).map_err(|d| print_diag(&d, &args.source))
}

/// `uncle check` output: every contract listed in config (not the always-on core features) and its `extends` chain.
/// Paths are relative to the project root; those outside the root are written absolute.
fn print_contracts(project: &Project, contracts: &[(ResolvedContract, bool)]) {
    let shown = |p: &Path| p.strip_prefix(&project.root).unwrap_or(p).display().to_string();
    let listed: Vec<&ResolvedContract> = contracts.iter().filter(|(c, e)| *e && !is_core_contract(&c.name)).map(|(c, _)| c).collect();
    let width = listed.iter().map(|c| c.name.chars().count()).max().unwrap_or(0);
    for c in listed {
        let chain: Vec<String> = c.chain.iter().map(|p| shown(p)).collect();
        println!("contract {:<width$} → {}", c.name, chain.join(" ⟶ "));
    }
}

/// `uncle check` output: the effective profile and its selected file (project file relative to the root).
fn print_profile(project: &Project, profile: &Option<(String, PathBuf)>) {
    if let Some((name, p)) = profile {
        println!("profile {name} → {}", p.strip_prefix(&project.root).unwrap_or(p).display());
    }
}

/// `uncle check` output: every module coming from the library or overriding one in the library, and the selected
/// file (project file relative to the root, library file absolute).
fn print_modules(project: &Project, modules: &[(String, PathBuf)]) {
    for (m, p) in modules {
        println!("module {m} → {}", p.strip_prefix(&project.root).unwrap_or(p).display());
    }
}

/// `uncle check`: same front end as `compile`, but generates no code and writes nothing.
pub fn check(args: &BuildArgs) -> i32 {
    match front_end_project(args) {
        Ok((project, fe)) => {
            println!("ok: {}", project.name);
            print_profile(&project, &fe.profile);
            print_contracts(&project, &fe.contracts);
            print_modules(&project, &fe.modules);
            0
        }
        Err(()) => 2,
    }
}

/// `uncle compile`: writes the output, prints diagnostics itself to stderr. The `vm` target has no compile
/// output: E0070, nothing is written.
pub fn compile(args: &BuildArgs) -> Result<PathBuf, ()> {
    let (project, fe) = front_end_project(args)?;
    if fe.target == VM {
        print_diag(&diag::vm_compile_only(), &args.source);
        return Err(());
    }
    write_machine_code(args, &project, &fe, args.to.as_deref(), "target")
}

/// Exit code of the process that ran; `128 + signal` if it died by a signal.
pub fn exit_code(status: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(0))
}

/// `uncle run`: compiles to `<root>/cache/<name>` and runs with `args` (`argv(0)` is the path of the binary).
/// On the `vm` target no binary is written; the module runs on the meta-VM (`argv(0)` the same path, so both targets see the same
/// argv). The return value is uncle's exit code: 2 on a compile or VM diagnostic, otherwise
/// the program's code.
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
    // If another fork inherited the write handle right after the same file was written, ETXTBSY is returned.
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
