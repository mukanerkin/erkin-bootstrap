//! Contract loading: search order, the `extends`/`base` chain, `uses` order and the word table.

use crate::contract::{ContractSet, LibRef, LoadedContract};
use erkin_core::config::{ContractRef, Layer, MEMORY_MODELS, TARGETS};
use erkin_core::lower::{lower_contract, ContractIr, BUILTINS};
use erkin_syntax::ast::ExtendsTarget;
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::lexer::{lex, Tok};
use erkin_syntax::ast::ProfileFile;
use erkin_syntax::parser::{parse_contract, parse_profile, FormHost, NoForms};
use erkin_syntax::span::Span;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// Contract search tiers. Each field is a directory that **directly** contains `<name>.erkin` files.
#[derive(Debug, Clone)]
pub struct SearchPaths {
    /// `<project>/src/contracts`
    pub project_src: PathBuf,
    /// `$ERKIN_HOME/contracts` (otherwise `~/.erkin/contracts`)
    pub user: Option<PathBuf>,
    /// `$UNCLE_CONTRACTS_DIR` (otherwise `<uncle directory>/contracts`)
    pub install: Option<PathBuf>,
}

impl SearchPaths {
    pub fn from_env(project_src: &Path, exe_dir: Option<&Path>) -> SearchPaths {
        let var = |k: &str| std::env::var_os(k);
        SearchPaths::from_values(
            project_src,
            exe_dir,
            var("ERKIN_HOME"),
            var("HOME").or_else(|| var("USERPROFILE")),
            var("UNCLE_CONTRACTS_DIR"),
        )
    }

    /// A pure constructor that does not touch the environment: `from_env` reads the values and passes them here.
    ///
    /// User tier: `<erkin_home>/contracts` if `erkin_home` is set, otherwise
    /// `<home>/.erkin/contracts`. Install: `install` as given, otherwise `<exe_dir>/contracts`.
    pub fn from_values(
        project_src: &Path,
        exe_dir: Option<&Path>,
        erkin_home: Option<OsString>,
        home: Option<OsString>,
        install: Option<OsString>,
    ) -> SearchPaths {
        let user = match (erkin_home, home) {
            (Some(h), _) => Some(PathBuf::from(h).join("contracts")),
            (None, Some(h)) => Some(PathBuf::from(h).join(".erkin").join("contracts")),
            (None, None) => None,
        };
        let install = match install {
            Some(d) => Some(PathBuf::from(d)),
            None => exe_dir.map(|d| d.join("contracts")),
        };
        SearchPaths { project_src: project_src.join("contracts"), user, install }
    }
}

/// Produces the host used while reading a contract; `deps` are all the contracts loaded so far.
pub trait HostFactory {
    fn host_for(&mut self, deps: &ContractSet) -> Box<dyn FormHost + '_>;
}

/// A factory that always gives `NoForms`.
pub struct NoFormsFactory;

impl HostFactory for NoFormsFactory {
    fn host_for(&mut self, _deps: &ContractSet) -> Box<dyn FormHost + '_> {
        Box::new(NoForms)
    }
}

type Err = (PathBuf, Diagnostic);

/// Core words; a contract cannot claim them (built-in names included).
const CORE_WORDS: [&str; 16] = [
    "fn", "let", "return", "if", "else", "label", "goto", "static", "raw", "clobbers", "as", "use", "pub", "const", "break", "continue",
];

fn is_core_word(w: &str) -> bool {
    CORE_WORDS.contains(&w) || BUILTINS.contains(&w)
}

/// The loaded form of a contract file (underlying links included).
struct Chained {
    name: String,
    chain: Vec<PathBuf>,
    ir: ContractIr,
    keywords: Vec<(String, Span)>,
    layers: Vec<(String, Span)>,
    provides: Vec<String>,
    libs: Vec<LibRef>,
}

struct Loader<'a> {
    paths: &'a SearchPaths,
    root: &'a Path,
    f: &'a mut dyn HostFactory,
    set: ContractSet,
    /// The files being loaded right now (for cycle detection): `(name, path)`.
    stack: Vec<(String, PathBuf)>,
    /// Core features are embedded: their names resolve to the embedded sources before any search path.
    core: bool,
}

/// The five everyday features that are part of the core since step 4.5: always on, embedded in the binary, never
/// searched for on disk and never named in a `contracts` list. `(name, source)`; the sources are the files in the
/// repository's `contracts/`.
const CORE_SOURCES: [(&str, &str); 5] = [
    ("while", include_str!("../../../contracts/while.erkin")),
    ("for", include_str!("../../../contracts/for.erkin")),
    ("enum", include_str!("../../../contracts/enum.erkin")),
    ("match", include_str!("../../../contracts/match.erkin")),
    ("types", include_str!("../../../contracts/types.erkin")),
];

/// Applied before the user's contracts: leaf features the others `uses`.
const CORE_FIRST: [&str; 2] = ["while", "for"];
/// Applied after the user's contracts: they rewrite what the user's contracts (e.g. `dbc`) have to see first
/// (`enum` and `match` before `types`, which rewrites comparisons and `Name.Member`).
const CORE_LAST: [&str; 3] = ["enum", "match", "types"];

/// Is `name` one of the core features?
pub fn is_core_contract(name: &str) -> bool {
    CORE_SOURCES.iter().any(|(n, _)| *n == name)
}

/// The loaded core features only, as a set of their own (indices and words renumbered).
fn core_view(set: &ContractSet) -> ContractSet {
    let mut out = ContractSet::default();
    for (c, e) in set.contracts.iter().zip(&set.exposed) {
        if is_core_contract(&c.name) {
            for kw in &c.keywords {
                out.keywords.insert(kw.clone(), out.contracts.len());
            }
            out.contracts.push(c.clone());
            out.exposed.push(*e);
        }
    }
    out
}

/// The official optional contracts of `erkin-contracts/contracts`, embedded in the binary (Step 4.5, design §1.8):
/// searched after the project, the user's and the install tiers, and loaded only when something names them.
/// `(name, source)`, sorted by name; a test fails when the submodule's `contracts/` and this table differ.
pub const OFFICIAL_SOURCES: &[(&str, &str)] = &[
    ("alloc", include_str!("../../../packages/erkin-contracts/contracts/alloc.erkin")),
    ("dbc", include_str!("../../../packages/erkin-contracts/contracts/dbc.erkin")),
    ("region", include_str!("../../../packages/erkin-contracts/contracts/region.erkin")),
];

/// The place shown for an embedded official contract in `uncle check` and diagnostics.
pub const OFFICIAL_DIR: &str = "<embedded>/contracts";

fn official_path(name: &str) -> PathBuf {
    Path::new(OFFICIAL_DIR).join(format!("{name}.erkin"))
}

/// The embedded source behind a path made by `official_path`.
fn official_source(path: &Path) -> Option<&'static str> {
    let stem = path.file_stem()?.to_str()?;
    (path == official_path(stem)).then(|| OFFICIAL_SOURCES.iter().find(|(n, _)| *n == stem).map(|(_, s)| *s)).flatten()
}

/// The place shown for an embedded contract in diagnostics.
const CORE_DIR: &str = "<core>";

fn core_path(name: &str) -> PathBuf {
    Path::new(CORE_DIR).join(format!("{name}.erkin"))
}

/// The embedded source behind a path made by `core_path`.
fn core_source(path: &Path) -> Option<&'static str> {
    let stem = path.file_stem()?.to_str()?;
    (path == core_path(stem)).then(|| CORE_SOURCES.iter().find(|(n, _)| *n == stem).map(|(_, s)| *s)).flatten()
}

/// Reads the file's `uses` list and declared name from the tokens, before parsing (the
/// contract's own code may use words that come through `uses`; the host cannot be built without them).
fn prescan(src: &str) -> (Option<String>, Vec<(String, Span)>) {
    let Ok(toks) = lex(src) else { return (None, Vec::new()) };
    let (mut name, mut uses, mut depth) = (None, Vec::new(), 0usize);
    let mut i = 0;
    while i < toks.len() {
        match &toks[i].tok {
            Tok::LBrace => depth += 1,
            Tok::RBrace => depth = depth.saturating_sub(1),
            Tok::Ident(w) if w == "contract" && depth == 0 && name.is_none() => {
                if let Some(Tok::Ident(n)) = toks.get(i + 1).map(|t| &t.tok) {
                    name = Some(n.clone());
                }
            }
            Tok::Ident(w) if w == "uses" && depth == 1 && matches!(toks.get(i + 1).map(|t| &t.tok), Some(Tok::LBracket)) => {
                i += 2;
                while i < toks.len() && toks[i].tok != Tok::RBracket && toks[i].tok != Tok::Eof {
                    if let Tok::Ident(u) = &toks[i].tok {
                        uses.push((u.clone(), toks[i].span));
                    }
                    i += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    (name, uses)
}

impl Loader<'_> {
    fn levels(&self) -> [Option<&Path>; 3] {
        [Some(&self.paths.project_src), self.paths.user.as_deref(), self.paths.install.as_deref()]
    }

    /// Searches for `<name>.erkin` starting at tier `from`. `skip`: this file does not count as a result.
    /// If not found, returns the paths searched.
    fn find(&self, name: &str, from: usize, skip: Option<&Path>) -> Result<(usize, PathBuf), Vec<String>> {
        if self.core && from == 0 && skip.is_none() && is_core_contract(name) {
            return Ok((3, core_path(name)));
        }
        let mut searched = Vec::new();
        for (lvl, dir) in self.levels().into_iter().enumerate().skip(from) {
            let Some(dir) = dir else { continue };
            let p = dir.join(format!("{name}.erkin"));
            searched.push(p.display().to_string());
            if p.is_file() && skip.map_or(true, |s| s != p) {
                return Ok((lvl, p));
            }
        }
        // The embedded official contracts come last (tier 3); they are listed among the searched places.
        if from <= 3 {
            let p = official_path(name);
            searched.push(p.display().to_string());
            if official_source(&p).is_some() && skip.map_or(true, |s| s != p) {
                return Ok((3, p));
            }
        }
        Err(searched)
    }

    fn config_path(&self) -> PathBuf {
        self.root.join("src").join("config.erkin")
    }

    /// `origin`: the file the reference was written in (the diagnostic points at it if unresolvable); `None` is the config.
    fn load_ref(&mut self, r: &ContractRef, origin: Option<&Path>) -> Result<(), Err> {
        let at = origin.map_or_else(|| self.config_path(), Path::to_path_buf);
        let (path, level, expected) = match r {
            ContractRef::Name(n, span) => match self.find(n, 0, None) {
                Ok((lvl, p)) => (p, Some(lvl), Some(n.as_str())),
                Err(searched) => return Err((at, diag::contract_not_found(n, &searched, *span))),
            },
            ContractRef::Path(p, span) => {
                let full = self.root.join(p);
                if !full.is_file() {
                    let searched = [full.display().to_string()];
                    return Err((at, diag::contract_not_found(p, &searched, *span)));
                }
                (full, None, None)
            }
        };
        self.load_entry(path, level, true, expected).map(|_| ())
    }

    fn load_core(&mut self, name: &str) -> Result<(), Err> {
        self.load_entry(core_path(name), Some(3), true, Some(name)).map(|_| ())
    }

    /// Loads the file and adds it to the set; if already loaded returns its index.
    fn load_entry(&mut self, path: PathBuf, level: Option<usize>, exposed: bool, expected: Option<&str>) -> Result<usize, Err> {
        if let Some(i) = self.set.contracts.iter().position(|c| c.chain[0] == path) {
            self.set.exposed[i] |= exposed;
            return Ok(i);
        }
        let c = self.load_chain(&path, level, expected)?;
        let chain0 = c.chain[0].clone();
        for (kw, span) in &c.keywords {
            if let Some(&j) = self.set.keywords.get(kw) {
                let other = self.set.contracts[j].name.clone();
                return Err((chain0, diag::word_owned_twice(kw, &other, &c.name, *span)));
            }
        }
        let idx = self.set.contracts.len();
        for (kw, _) in &c.keywords {
            self.set.keywords.insert(kw.clone(), idx);
        }
        self.set.exposed.push(exposed);
        self.set.contracts.push(LoadedContract {
            name: c.name,
            chain: c.chain,
            module: c.ir.module,
            parse_hook: c.ir.parse_hook,
            // `lower_contract` rejects the absence of both with E0045; one may be `None`.
            lower_hook: c.ir.lower_hook,
            program_hook: c.ir.program_hook,
            keywords: c.keywords.into_iter().map(|(k, _)| k).collect(),
            layers: c.layers,
            provides: c.provides,
            libs: c.libs,
        });
        Ok(idx)
    }

    fn cycle(&self, back_to: &Path, last: &str) -> Vec<String> {
        let start = self.stack.iter().position(|(_, p)| p == back_to).unwrap_or(0);
        let mut names: Vec<String> = self.stack[start..].iter().map(|(n, _)| n.clone()).collect();
        names.push(last.to_string());
        names
    }

    fn load_chain(&mut self, path: &Path, level: Option<usize>, expected: Option<&str>) -> Result<Chained, Err> {
        let fail = |e: Diagnostic| (path.to_path_buf(), e);
        let src = match core_source(path).or_else(|| official_source(path)) {
            Some(s) => s.to_string(),
            None => fs::read_to_string(path).map_err(|e| fail(diag::io(&path.display().to_string(), e)))?,
        };
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        let (declared, uses) = prescan(&src);
        let own_name = declared.unwrap_or_else(|| stem.clone());
        self.stack.push((own_name.clone(), path.to_path_buf()));

        for (u, span) in &uses {
            if *u == own_name || *u == stem {
                return Err(fail(diag::self_uses(u, *span)));
            }
            let (lvl, up) = self.find(u, 0, None).map_err(|s| fail(diag::contract_not_found(u, &s, *span)))?;
            if self.stack.iter().any(|(_, p)| *p == up) {
                return Err(fail(diag::uses_cycle(&self.cycle(&up, u), *span)));
            }
            self.load_entry(up, Some(lvl), false, Some(u))?;
        }

        // The source of a core feature is read with the words of the core features only: a keyword of a user contract
        // loaded earlier (`k`, `pre`, …) must not turn a local variable of the same name in `enum.erkin` into a form.
        let view;
        let deps = if core_source(path).is_some() {
            view = core_view(&self.set);
            &view
        } else {
            &self.set
        };
        let host = self.f.host_for(deps);
        let file = parse_contract(&src, &*host).map_err(fail)?;
        drop(host);
        let def = &file.contract;
        if let Some(want) = expected {
            if def.name != want {
                return Err(fail(diag::contract_name_mismatch(&format!("{stem}.erkin"), want, &def.name, def.span)));
            }
        }
        for (kw, span) in &def.keywords {
            if is_core_word(kw) {
                return Err(fail(diag::core_word_owned(kw, *span)));
            }
        }

        let base = match &def.extends {
            None => None,
            Some((target, span)) => {
                let (bpath, blevel, bexpected) = match target {
                    ExtendsTarget::Path(p) => {
                        let full = self.root.join(p);
                        if !full.is_file() {
                            let searched = [full.display().to_string()];
                            return Err(fail(diag::extends_not_found(&def.name, p, &searched, *span)));
                        }
                        (full, None, None)
                    }
                    ExtendsTarget::Name(n) => {
                        // Its own name: start from the tier below (if loaded by path the tier is unknown; it skips itself).
                        let own = *n == def.name || *n == stem;
                        let from = if own { level.map_or(0, |l| l + 1) } else { 0 };
                        let skip = if own { Some(path) } else { None };
                        let (lvl, p) = self
                            .find(n, from, skip)
                            .map_err(|s| fail(diag::extends_not_found(&def.name, n, &s, *span)))?;
                        (p, Some(lvl), Some(n.as_str()))
                    }
                };
                if self.stack.iter().any(|(_, p)| *p == bpath) {
                    let shown = bpath.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                    return Err(fail(diag::uses_cycle(&self.cycle(&bpath, &shown), *span)));
                }
                Some(self.load_chain(&bpath, blevel, bexpected)?)
            }
        };

        let ir = lower_contract(&file, base.as_ref().map(|b| &b.ir)).map_err(fail)?;
        let mut chain = vec![path.to_path_buf()];
        let mut keywords = Vec::new();
        let mut layers = file.layers.clone();
        let mut provides = Vec::new();
        let mut libs: Vec<LibRef> = Vec::new();
        if let Some(b) = base {
            chain.extend(b.chain);
            keywords = b.keywords;
            layers.extend(b.layers);
            provides = b.provides;
            libs = b.libs;
        }
        // `provides` and `libs` are inherited through `extends`; the upper link adds to them (without repeats).
        for (p, _) in &def.provides {
            if !provides.contains(p) {
                provides.push(p.clone());
            }
        }
        for (m, span) in &def.libs {
            if !libs.iter().any(|l| l.module == *m) {
                libs.push(LibRef { module: m.clone(), span: *span, file: path.to_path_buf() });
            }
        }
        for (kw, span) in &def.keywords {
            if !keywords.iter().any(|(k, _)| k == kw) {
                keywords.push((kw.clone(), *span));
            }
        }
        self.stack.pop();
        Ok(Chained { name: def.name.clone(), chain, ir, keywords, layers, provides, libs })
    }
}

/// Loads the references in the config. The error path is the contract file the diagnostic
/// belongs to (`src/config.erkin` if a reference in the config cannot be resolved).
pub fn load_contracts(
    refs: &[ContractRef],
    paths: &SearchPaths,
    project_root: &Path,
    f: &mut dyn HostFactory,
) -> Result<ContractSet, (PathBuf, Diagnostic)> {
    let refs: Vec<(ContractRef, Option<PathBuf>)> = refs.iter().map(|r| (r.clone(), None)).collect();
    load_contracts_from(&refs, paths, project_root, f)
}

/// Like `load_contracts`; each reference comes with the file it was written in (`None` is the config).
/// If references from a profile cannot be resolved, the diagnostic points at the profile file (B2).
pub fn load_contracts_from(
    refs: &[(ContractRef, Option<PathBuf>)],
    paths: &SearchPaths,
    project_root: &Path,
    f: &mut dyn HostFactory,
) -> Result<ContractSet, (PathBuf, Diagnostic)> {
    let mut l = Loader { paths, root: project_root, f, set: ContractSet::default(), stack: Vec::new(), core: false };
    for (r, origin) in refs {
        l.load_ref(r, origin.as_deref())?;
    }
    Ok(l.set)
}

/// What `uncle` uses: like `load_contracts_from`, plus the core features (step 4.5). `while` and `for` come first,
/// then the references (profile first, then config), then `enum`, `match` and `types`: the order every project
/// had to write by hand before. Naming a core feature in `refs` is E0082 (at the file the reference was written in).
pub fn load_contracts_with_core(
    refs: &[(ContractRef, Option<PathBuf>)],
    paths: &SearchPaths,
    project_root: &Path,
    f: &mut dyn HostFactory,
) -> Result<ContractSet, (PathBuf, Diagnostic)> {
    let mut l = Loader { paths, root: project_root, f, set: ContractSet::default(), stack: Vec::new(), core: true };
    for (r, origin) in refs {
        if let ContractRef::Name(n, span) = r {
            if is_core_contract(n) {
                let at = origin.clone().unwrap_or_else(|| l.config_path());
                // A reference from the command line (`with contracts:…`) has no place in the config file.
                return Err((at, diag::core_contract_listed(n, Some(*span))));
            }
        }
    }
    for n in CORE_FIRST {
        l.load_core(n)?;
    }
    for (r, origin) in refs {
        l.load_ref(r, origin.as_deref())?;
    }
    for n in CORE_LAST {
        l.load_core(n)?;
    }
    Ok(l.set)
}

/// B2: profile search tiers; the same layout as for contracts, `profiles` instead of `contracts`.
#[derive(Debug, Clone)]
pub struct ProfilePaths {
    /// `<project>/src/profiles`
    pub project_src: PathBuf,
    /// `$ERKIN_HOME/profiles` (otherwise `~/.erkin/profiles`)
    pub user: Option<PathBuf>,
    /// `$UNCLE_PROFILES_DIR` (otherwise `<uncle directory>/profiles`)
    pub install: Option<PathBuf>,
    /// The official profiles embedded in the binary, `(name, text)`; searched last (Step 4.5). Empty unless the
    /// caller fills it.
    pub embedded: &'static [(&'static str, &'static str)],
}

/// What the path of an embedded profile looks like in `uncle check` and in diagnostics.
pub const EMBEDDED_PREFIX: &str = "<embedded>/profiles";

impl ProfilePaths {
    pub fn from_env(project_src: &Path, exe_dir: Option<&Path>) -> ProfilePaths {
        let var = |k: &str| std::env::var_os(k);
        ProfilePaths::from_values(project_src, exe_dir, var("ERKIN_HOME"), var("HOME").or_else(|| var("USERPROFILE")), var("UNCLE_PROFILES_DIR"))
    }

    /// A pure constructor that does not touch the environment (see `SearchPaths::from_values`).
    pub fn from_values(
        project_src: &Path,
        exe_dir: Option<&Path>,
        erkin_home: Option<OsString>,
        home: Option<OsString>,
        install: Option<OsString>,
    ) -> ProfilePaths {
        let user = match (erkin_home, home) {
            (Some(h), _) => Some(PathBuf::from(h).join("profiles")),
            (None, Some(h)) => Some(PathBuf::from(h).join(".erkin").join("profiles")),
            (None, None) => None,
        };
        let install = match install {
            Some(d) => Some(PathBuf::from(d)),
            None => exe_dir.map(|d| d.join("profiles")),
        };
        ProfilePaths { project_src: project_src.join("profiles"), user, install, embedded: &[] }
    }
}

/// Searches the tiers for the profile and parses it. If not found, E0075 (the searched paths in
/// the message, located at `span`: the value in the config, or `None` for `with`; path `None`);
/// a syntax or name mismatch is E0075, with the path of the profile file.
pub fn load_profile(name: &str, paths: &ProfilePaths, span: Option<Span>) -> Result<(PathBuf, ProfileFile), (Option<PathBuf>, Diagnostic)> {
    let mut searched = Vec::new();
    let levels = [Some(&paths.project_src), paths.user.as_ref(), paths.install.as_ref()];
    let found = levels.into_iter().flatten().map(|d| d.join(format!("{name}.erkin"))).find(|p| {
        searched.push(p.display().to_string());
        p.is_file()
    });
    // The embedded official profiles come last; they are listed among the searched places.
    let embedded = paths.embedded.iter().find(|(n, _)| *n == name);
    let (path, src) = match (found, embedded) {
        (Some(path), _) => {
            let src = fs::read_to_string(&path).map_err(|e| (Some(path.clone()), diag::io(&path.display().to_string(), e)))?;
            (path, src)
        }
        (None, Some((_, text))) => (PathBuf::from(format!("{EMBEDDED_PREFIX}/{name}.erkin")), text.to_string()),
        (None, None) => {
            if !paths.embedded.is_empty() {
                searched.push(format!("{EMBEDDED_PREFIX}/{name}.erkin"));
            }
            return Err((None, diag::profile_not_found(name, &searched, span)));
        }
    };
    let fail = |d| (Some(path.clone()), d);
    let prof = parse_profile(&src).map_err(fail)?;
    if prof.name != name {
        return Err(fail(diag::profile_name_mismatch(&format!("{name}.erkin"), name, &prof.name, prof.name_span)));
    }
    // The values of `target`, `layer` and `memory` are checked here, so a bad one names the profile file.
    let bad = |key: &str, v: &(String, Span), list: String| {
        fail(diag::profile_syntax(&format!("`{key} {}` is not valid (one of: {list})", v.0), v.1))
    };
    if let Some(v) = prof.target.as_ref().filter(|v| !TARGETS.contains(&v.0.as_str())) {
        return Err(bad("target", v, TARGETS.join(", ")));
    }
    if let Some(v) = prof.layer.as_ref().filter(|v| Layer::parse(&v.0).is_none()) {
        return Err(bad("layer", v, "metal, sys, app, script".to_string()));
    }
    if let Some(v) = prof.memory.as_ref().filter(|v| !MEMORY_MODELS.contains(&v.0.as_str())) {
        return Err(bad("memory", v, MEMORY_MODELS.join(", ")));
    }
    Ok((path, prof))
}

/// The first contract that provides a capability in the profile's `forbid` list (in load order;
/// those that came through `uses` included): `(contract, capability)`.
pub fn forbidden(set: &ContractSet, forbid: &[(String, Span)]) -> Option<(String, String)> {
    set.contracts.iter().find_map(|c| {
        forbid.iter().find(|(cap, _)| c.provides.contains(cap)).map(|(cap, _)| (c.name.clone(), cap.clone()))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn embedded_official_contracts_equal_submodule() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/erkin-contracts/contracts");
        let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{}: {e}; run `git submodule update --init`", dir.display()))
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter_map(|f| f.strip_suffix(".erkin").map(str::to_string))
            .collect();
        on_disk.sort();
        let embedded: Vec<String> = super::OFFICIAL_SOURCES.iter().map(|(n, _)| n.to_string()).collect();
        assert_eq!(embedded, on_disk, "the embedded table and erkin-contracts/contracts must list the same files");
        for (name, text) in super::OFFICIAL_SOURCES {
            let disk = std::fs::read_to_string(dir.join(format!("{name}.erkin"))).unwrap();
            assert_eq!(*text, disk, "the embedded `{name}` differs from erkin-contracts/contracts/{name}.erkin");
        }
    }

    use super::*;
    use erkin_core::ir::Inst;
    use erkin_syntax::span::Span;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "erkin_load_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A three-tier layout: `<root>/{project,user,install}`.
    struct Layout {
        root: PathBuf,
        paths: SearchPaths,
    }

    fn layout() -> Layout {
        let root = temp_dir();
        let paths = SearchPaths {
            project_src: root.join("project"),
            user: Some(root.join("user")),
            install: Some(root.join("install")),
        };
        for d in [&paths.project_src, paths.user.as_ref().unwrap(), paths.install.as_ref().unwrap()] {
            fs::create_dir_all(d).unwrap();
        }
        Layout { root, paths }
    }

    impl Layout {
        fn write(&self, tier: &str, name: &str, src: &str) -> PathBuf {
            let p = self.root.join(tier).join(format!("{name}.erkin"));
            fs::write(&p, src).unwrap();
            p
        }

        fn load(&self, refs: &[ContractRef]) -> Result<ContractSet, (PathBuf, Diagnostic)> {
            load_contracts(refs, &self.paths, &self.root, &mut NoFormsFactory)
        }
    }

    fn name(n: &str) -> ContractRef {
        ContractRef::Name(n.to_string(), Span::new(1, 1))
    }

    fn plain(name: &str, kw: &str) -> String {
        format!("contract {name} {{ keywords [{kw}] parse(c) {{ return c }} lower(f) {{ return f }} }}")
    }

    fn err_of(r: Result<ContractSet, (PathBuf, Diagnostic)>) -> (PathBuf, Diagnostic) {
        r.expect_err("an error was expected")
    }

    #[test]
    fn search_order_project_first() {
        let d = layout();
        let p = d.write("project", "while", &plain("while", "while"));
        d.write("user", "while", &plain("while", "while"));
        d.write("install", "while", &plain("while", "while"));
        let s = d.load(&[name("while")]).unwrap();
        assert_eq!(s.contracts[0].chain, vec![p], "the project file must win, the chain has one link");
    }

    #[test]
    fn search_user_then_install() {
        let d = layout();
        let u = d.write("user", "while", &plain("while", "while"));
        d.write("install", "while", &plain("while", "while"));
        let s = d.load(&[name("while")]).unwrap();
        assert_eq!(s.contracts[0].chain, vec![u]);
        let d2 = layout();
        let k = d2.write("install", "while", &plain("while", "while"));
        assert_eq!(d2.load(&[name("while")]).unwrap().contracts[0].chain, vec![k]);
    }

    #[test]
    fn not_found_lists_paths() {
        let d = layout();
        let (_, e) = err_of(d.load(&[name("missing")]));
        assert_eq!(e.code, "E0046");
        for k in ["project", "user", "install"] {
            assert!(e.message.contains(&format!("{k}/missing.erkin")), "the {k} path must be in the message: {}", e.message);
        }
    }

    #[test]
    fn extends_one_tier_down() {
        let d = layout();
        let ext = "contract while extends while { lower(f) { return base.lower(f) } }";
        let p = d.write("project", "while", ext);
        let u = d.write("user", "while", ext);
        let k = d.write("install", "while", &plain("while", "while"));
        let s = d.load(&[name("while")]).unwrap();
        assert_eq!(s.contracts[0].chain, vec![p, u, k]);
        assert_eq!(s.contracts[0].keywords, vec!["while".to_string()], "keywords are inherited");
        assert!(s.contracts[0].parse_hook.is_some());
    }

    #[test]
    fn extends_target_missing() {
        let d = layout();
        let p = d.write("project", "while", "contract while extends while { lower(f) { return f } }");
        let (path, e) = err_of(d.load(&[name("while")]));
        assert_eq!(e.code, "E0047");
        assert_eq!(path, p);
    }

    #[test]
    fn extends_other_name_normal_search() {
        let d = layout();
        d.write("install", "parent", &plain("parent", "t"));
        d.write("project", "child", "contract child extends parent { keywords [y] lower(f) { return base.lower(f) } }");
        let s = d.load(&[name("child")]).unwrap();
        assert_eq!(s.contracts[0].chain.len(), 2);
        assert_eq!(s.contracts[0].keywords, vec!["t".to_string(), "y".to_string()]);
        assert!(s.keywords.contains_key("t") && s.keywords.contains_key("y"));
    }

    #[test]
    fn hook_inheritance() {
        let d = layout();
        d.write("install", "while", &plain("while", "while"));
        d.write("project", "while", "contract while extends while { lower(f) { return 1 } }");
        let s = d.load(&[name("while")]).unwrap();
        assert!(s.contracts[0].parse_hook.is_some(), "parse must come from the lower link");
    }

    #[test]
    fn base_lower_call() {
        let d = layout();
        d.write("install", "while", &plain("while", "while"));
        d.write("project", "while", "contract while extends while { lower(f) { return base.lower(f) } }");
        let c = &d.load(&[name("while")]).unwrap().contracts[0];
        let bid = c.module.functions.iter().position(|f| f.name == "base$lower").unwrap();
        assert!(c.module.functions[c.lower_hook.unwrap()].body.contains(&Inst::Call { func: bid, args: 1 }));
    }

    #[test]
    fn lower_missing_entirely() {
        let d = layout();
        let p = d.write("project", "a", "contract a { keywords [a] }");
        let (path, e) = err_of(d.load(&[name("a")]));
        assert_eq!(e.code, "E0045");
        assert_eq!(path, p);
    }

    #[test]
    fn loaded_program_hook() {
        let d = layout();
        d.write("project", "types", "contract types { program(p) { return 0 } }");
        let s = d.load(&[name("types")]).unwrap();
        let c = &s.contracts[0];
        let id = c.program_hook.expect("the program hook must be loaded");
        assert_eq!(c.module.functions[id].name, "program");
        assert!(c.lower_hook.is_none(), "lower is not written; the loader must not fail");
    }

    #[test]
    fn as_is_a_core_word() {
        let d = layout();
        let p = d.write("project", "a", &plain("a", "as"));
        let (path, e) = err_of(d.load(&[name("a")]));
        assert_eq!((e.code, path), ("E0043", p));
        assert!(is_core_word("as"));
    }

    #[test]
    fn buffer_in_contract() {
        use crate::vm::{MetaHost, Memory, Vm};
        use erkin_core::ir::MetaFn;
        struct NoHost;
        impl MetaHost for NoHost {
            fn call(&mut self, _: MetaFn, _: &[u64], _: &mut Memory) -> Result<u64, Diagnostic> {
                panic!("no meta call was expected")
            }
        }
        let d = layout();
        d.write(
            "project",
            "t",
            "contract t {
    program(p) { return scratch(p) }
    fn scratch(x) {
        let t[16]
        store8(t, x)
        store8(t + 15, 7)
        return load8(t) + load8(t + 15)
    }
}",
        );
        let c = d.load(&[name("t")]).unwrap().contracts.remove(0);
        let mut vm = Vm::load(c.module, "t").unwrap();
        let r = vm.call(c.program_hook.unwrap(), &[5], &mut NoHost).unwrap();
        assert_eq!(r, 12, "the bytes written to the buffer must read back");
    }

    #[test]
    fn uses_order_and_exposed() {
        let d = layout();
        d.write("project", "while", &plain("while", "while"));
        d.write("project", "for", "contract for { keywords [for] uses [while] lower(f) { return f } }");
        let s = d.load(&[name("for")]).unwrap();
        let names: Vec<_> = s.contracts.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["while", "for"], "dependency first");
        assert_eq!(s.exposed, [false, true]);
        assert_eq!(s.keywords["while"], 0);
        assert_eq!(s.keywords["for"], 1);
        // If also listed in the config it becomes exposed; it is not loaded twice.
        let s = d.load(&[name("for"), name("while")]).unwrap();
        assert_eq!(s.contracts.len(), 2);
        assert_eq!(s.exposed, [true, true]);
    }

    #[test]
    fn uses_cycle() {
        let d = layout();
        d.write("project", "a", "contract a { uses [b] lower(f) { return f } }");
        d.write("project", "b", "contract b { uses [a] lower(f) { return f } }");
        let (_, e) = err_of(d.load(&[name("a")]));
        assert_eq!(e.code, "E0049");
        assert!(e.message.contains('a') && e.message.contains('b'));
    }

    #[test]
    fn self_use() {
        let d = layout();
        let p = d.write("project", "a", "contract a { uses [a] lower(f) { return f } }");
        let (path, e) = err_of(d.load(&[name("a")]));
        assert_eq!(e.code, "E0048");
        assert_eq!(path, p);
    }

    #[test]
    fn uses_not_found() {
        let d = layout();
        let p = d.write("project", "a", "contract a { uses [missing] lower(f) { return f } }");
        let (path, e) = err_of(d.load(&[name("a")]));
        assert_eq!(e.code, "E0046");
        assert_eq!(path, p, "the diagnostic belongs to the contract that wrote `uses`");
    }

    #[test]
    fn core_word_cannot_be_claimed() {
        let d = layout();
        // Built-in names reach the loader and get E0043.
        for w in ["syscall", "len", "load8", "argv"] {
            let p = d.write("project", "b", &plain("b", w));
            let (path, e) = err_of(d.load(&[name("b")]));
            assert_eq!((e.code, path), ("E0043", p), "{w}");
        }
        // Core keywords are also read in the `keywords` list and get E0043.
        for w in ["if", "let", "fn", "clobbers"] {
            let p = d.write("project", "a", &plain("a", w));
            let (path, e) = err_of(d.load(&[name("a")]));
            assert_eq!((e.code, path), ("E0043", p), "{w}");
        }
        assert!(is_core_word("if") && is_core_word("clobbers") && is_core_word("slt"));
        assert!(!is_core_word("while"));
    }

    #[test]
    fn word_in_two_contracts() {
        let d = layout();
        d.write("project", "a", &plain("a", "x"));
        d.write("project", "b", &plain("b", "x"));
        let (_, e) = err_of(d.load(&[name("a"), name("b")]));
        assert_eq!(e.code, "E0044");
        assert!(e.message.contains("`a`") && e.message.contains("`b`"), "{}", e.message);
    }

    #[test]
    fn contract_by_path() {
        let d = layout();
        fs::create_dir_all(d.root.join("vendor")).unwrap();
        let p = d.root.join("vendor/x.erkin");
        fs::write(&p, plain("x", "x")).unwrap();
        // `x` is not on the search path; the path is used directly.
        let r = ContractRef::Path("vendor/x.erkin".into(), Span::new(1, 1));
        let s = d.load(&[r]).unwrap();
        assert_eq!(s.contracts[0].chain, vec![p]);
        let missing = ContractRef::Path("vendor/missing.erkin".into(), Span::new(1, 1));
        assert_eq!(err_of(d.load(&[missing])).1.code, "E0046");
    }

    #[test]
    fn contract_name_matches_file_name() {
        let d = layout();
        // `contract bar` inside `foo.erkin`: E0051 for a reference by name.
        let p = d.write("project", "foo", &plain("bar", "bar"));
        let (path, e) = err_of(d.load(&[name("foo")]));
        assert_eq!(e.code, "E0051", "{}", e.message);
        assert_eq!(path, p, "the error must come with the contract file's path");
        assert!(e.message.contains("`foo`") && e.message.contains("`bar`"), "{}", e.message);
        // A reference by name through `uses` follows the same rule.
        d.write("project", "a", "contract a { uses [foo] keywords [a] lower(f) { return f } }");
        assert_eq!(err_of(d.load(&[name("a")])).1.code, "E0051");
        // The rule does not apply to a reference by path.
        fs::create_dir_all(d.root.join("vendor")).unwrap();
        fs::write(d.root.join("vendor/foo.erkin"), plain("bar", "bar")).unwrap();
        let r = ContractRef::Path("vendor/foo.erkin".into(), Span::new(1, 1));
        assert_eq!(d.load(&[r]).unwrap().contracts[0].name, "bar");
    }

    #[test]
    fn provides_and_libs_are_inherited() {
        let d = layout();
        d.write("install", "parent", "contract parent { keywords [t] provides [heap] libs [mem] lower(f) { return f } }");
        let p = d.write("project", "child", "contract child extends parent { provides [net, heap] libs [a/b, mem] lower(f) { return base.lower(f) } }");
        let s = d.load(&[name("child")]).unwrap();
        let c = &s.contracts[0];
        assert_eq!(c.provides, ["heap", "net"], "capabilities are added, without repeats");
        let libs: Vec<(&str, &Path)> = c.libs.iter().map(|l| (l.module.as_str(), l.file.as_path())).collect();
        assert_eq!(libs, [("mem", d.root.join("install/parent.erkin").as_path()), ("a/b", p.as_path())], "libs are added; the location is the declaring file's");
        // A contract that came through `uses` is in the set too, with its own capabilities.
        d.write("project", "k2", "contract k2 { keywords [k2] uses [child] lower(f) { return f } }");
        let s = d.load(&[name("k2")]).unwrap();
        let forbid = [("net".to_string(), Span::new(1, 1))];
        assert_eq!(forbidden(&s, &forbid), Some(("child".to_string(), "net".to_string())), "the capability in the chain must be found");
        assert_eq!(forbidden(&s, &[("disk".to_string(), Span::new(1, 1))]), None);
    }

    #[test]
    fn profile_tiers_and_loading() {
        let sp = ProfilePaths::from_values(Path::new("/p/src"), Some(Path::new("/bin")), None, Some("/home/u".into()), None);
        assert_eq!(sp.project_src, Path::new("/p/src/profiles"));
        assert_eq!(sp.user, Some(PathBuf::from("/home/u/.erkin/profiles")));
        assert_eq!(sp.install, Some(PathBuf::from("/bin/profiles")));
        let sp = ProfilePaths::from_values(Path::new("/p/src"), None, Some("/h".into()), None, Some("/k".into()));
        assert_eq!((sp.user, sp.install), (Some(PathBuf::from("/h/profiles")), Some(PathBuf::from("/k"))), "ERKIN_HOME and UNCLE_PROFILES_DIR");

        let root = temp_dir();
        let paths = ProfilePaths { project_src: root.join("a"), user: Some(root.join("b")), install: Some(root.join("c")), embedded: &[] };
        for k in ["a", "b", "c"] {
            fs::create_dir_all(root.join(k)).unwrap();
        }
        fs::write(root.join("c/web.erkin"), "profile web { contracts [while] }").unwrap();
        fs::write(root.join("b/web.erkin"), "profile web { forbid [heap] }").unwrap();
        let (path, p) = load_profile("web", &paths, None).unwrap();
        assert_eq!(path, root.join("b/web.erkin"), "the user tier comes before install");
        assert_eq!(p.forbid.len(), 1);
        let (path, e) = load_profile("missing", &paths, Some(Span::new(3, 11))).unwrap_err();
        assert_eq!((path, e.code, e.span), (None, "E0075", Some(Span::new(3, 11))));
        for k in ["a", "b", "c"] {
            assert!(e.message.contains(&format!("{k}/missing.erkin")), "the {k} path must be in the message: {}", e.message);
        }
        fs::write(root.join("a/named.erkin"), "profile other {}").unwrap();
        let (path, e) = load_profile("named", &paths, None).unwrap_err();
        assert_eq!((path, e.code), (Some(root.join("a/named.erkin")), "E0075"), "name ≠ file name is E0075");
    }

    #[test]
    fn from_values_builds_tiers() {
        let sp = SearchPaths::from_values(
            Path::new("/p/src"),
            Some(Path::new("/bin")),
            Some("/h".into()),
            Some("/home/u".into()),
            None,
        );
        assert_eq!(sp.project_src, Path::new("/p/src/contracts"));
        assert_eq!(sp.user, Some(PathBuf::from("/h/contracts")), "ERKIN_HOME first");
        assert_eq!(sp.install, Some(PathBuf::from("/bin/contracts")));
        let sp = SearchPaths::from_values(Path::new("/p/src"), None, None, Some("/home/u".into()), Some("/k".into()));
        assert_eq!(sp.user, Some(PathBuf::from("/home/u/.erkin/contracts")));
        assert_eq!(sp.install, Some(PathBuf::from("/k")), "UNCLE_CONTRACTS_DIR as is");
        let sp = SearchPaths::from_values(Path::new("/p/src"), None, None, None, None);
        assert_eq!((sp.user, sp.install), (None, None));
    }
}
