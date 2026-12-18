//! Multi-file projects: finds the `.erkin` files under `src/` (subdirectories included),
//! adds the library files reached through `use`, parses each with its own file id
//! and merges them into one program.
//!
//! A module name is the path relative to `src/` (`third_party/foo/bar`). A `use` path is searched first in the project, then in
//! the library tiers (`$ERKIN_HOME/lib`, `$UNCLE_LIB_DIR`) and finally the standard library embedded in uncle
//! (`stdlib.rs`); the first one found wins
//! (B1, "as in CI4"). Files outside the project enter the build only when reached through `use`.
//!
//! Merging turns file-private `fn` and `static` names into `$<module>$<name>` (the lexer does not accept `$`,
//! so they cannot clash with user names), resolves every name reference with the
//! visibility of the file it is written in (its own names, its own `pub` names, the `pub`
//! names of the files it `use`s) and rejects visibility errors by name (E0056–E0063). The `$..` names
//! produced by contract expansions are left alone. In a single-file project no name changes.
//!
//! B1.5: `const` names also enter the same name table (same visibility rules); after merging,
//! `resolve_consts` replaces every `const` reference with its value and deletes the definitions.
//! So the `program` hooks and `lower` do not see `const`; they see an integer literal in its place.

use crate::stdlib;
use erkin_core::config::Layer;
use erkin_core::lower::BUILTINS;
use erkin_meta::contract::LibRef;
use erkin_syntax::ast::{ConstValue, Expr, FileInfo, Form, Program, Stmt, StaticInit, TypeExpr, UnOp};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::parser::{parse_with_file, FormHost};
use erkin_syntax::span::Span;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

type Failure = (PathBuf, Diagnostic);

/// A source file: internal prefix key (module name; `tests:<name>` for a test file), its path and
/// whether it comes from outside the project (from the library).
struct Source {
    module: String,
    path: PathBuf,
    external: bool,
    /// The text comes from the embedded standard library (`path` is only a display name).
    embedded: bool,
}

/// Library tiers, in search order (after the project's `src/`). The same layout as the contracts'
/// `SearchPaths`, with `lib` instead of `contracts`.
pub struct LibPaths {
    /// `$ERKIN_HOME/lib` (otherwise `~/.erkin/lib`)
    pub user: Option<PathBuf>,
    /// `$UNCLE_LIB_DIR` (otherwise `<uncle dir>/lib`)
    pub install: Option<PathBuf>,
}

impl LibPaths {
    pub fn from_env(exe_dir: Option<&Path>) -> LibPaths {
        let var = |k: &str| std::env::var_os(k);
        LibPaths::from_values(exe_dir, var("ERKIN_HOME"), var("HOME").or_else(|| var("USERPROFILE")), var("UNCLE_LIB_DIR"))
    }

    /// Pure constructor that does not touch the environment: `from_env` reads the values and passes them here.
    pub fn from_values(exe_dir: Option<&Path>, erkin_home: Option<OsString>, home: Option<OsString>, install: Option<OsString>) -> LibPaths {
        let user = match (erkin_home, home) {
            (Some(h), _) => Some(PathBuf::from(h).join("lib")),
            (None, Some(h)) => Some(PathBuf::from(h).join(".erkin").join("lib")),
            (None, None) => None,
        };
        let install = match install {
            Some(d) => Some(PathBuf::from(d)),
            None => exe_dir.map(|d| d.join("lib")),
        };
        LibPaths { user, install }
    }

    /// Candidate paths of a module in the library tiers, in search order.
    fn candidates(&self, module: &str) -> Vec<PathBuf> {
        [&self.user, &self.install].into_iter().flatten().map(|d| d.join(format!("{module}.erkin"))).collect()
    }

    /// The first library file found, with its absolute path (diagnostics point at it), after the tiers on disk
    /// the embedded standard library. The flag says the file is an embedded one.
    fn find(&self, module: &str) -> Option<(PathBuf, bool)> {
        if let Some(p) = self.candidates(module).into_iter().find(|p| p.is_file()) {
            return Some((fs::canonicalize(&p).unwrap_or(p), false));
        }
        stdlib::find(module).map(|_| (stdlib::path_of(module), true))
    }

    /// Every place `use module` looks, in order, for the "file not found" diagnostic.
    fn searched(&self, module: &str) -> Vec<String> {
        let mut v = vec![format!("src/{module}.erkin")];
        v.extend(self.candidates(module).iter().map(|p| p.display().to_string()));
        v.push(format!("the embedded standard library ({} has no `{module}`)", stdlib::PREFIX));
        v
    }
}

/// Can a file name be a module name: the ASCII identifier rule (same as the lexer).
fn is_ident(s: &str) -> bool {
    let mut cs = s.chars();
    matches!(cs.next(), Some(c) if c.is_ascii_alphabetic() || c == '_') && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Modules under `src/` (subdirectories included), sorted by path. `config.erkin` at the root,
/// `contracts/` and `profiles/` (B2) are skipped; a non-`.erkin` file or one whose name is not an identifier
/// file/directory is E0063.
fn discover(src: &Path) -> Result<Vec<String>, Failure> {
    let mut names = Vec::new();
    walk(src, "", &mut names)?;
    names.sort();
    Ok(names)
}

/// Walks under `dir` (`prefix` relative to `src/`). Entries are processed by name so that the first diagnostic
/// is deterministic.
fn walk(dir: &Path, prefix: &str, out: &mut Vec<String>) -> Result<(), Failure> {
    let io = |e| (dir.to_path_buf(), diag::io(&dir.display().to_string(), e));
    let mut entries = Vec::new();
    for e in fs::read_dir(dir).map_err(io)? {
        let e = e.map_err(io)?;
        entries.push((e.file_name().to_string_lossy().into_owned(), e.file_type().map_err(io)?.is_dir()));
    }
    entries.sort();
    for (name, is_dir) in entries {
        let rel = format!("{prefix}{name}");
        let bad = || (dir.to_path_buf(), diag::unknown_src_entry(&format!("src/{rel}")));
        let top = prefix.is_empty();
        if is_dir {
            if top && (name == "contracts" || name == "profiles") {
                continue;
            }
            if !is_ident(&name) {
                return Err(bad());
            }
            walk(&dir.join(&name), &format!("{rel}/"), out)?;
            continue;
        }
        if top && name == "config.erkin" {
            continue;
        }
        match name.strip_suffix(".erkin") {
            Some(stem) if is_ident(stem) => out.push(format!("{prefix}{stem}")),
            _ => return Err(bad()),
        }
    }
    Ok(())
}

/// A top-level name defined in a file.
#[derive(Clone, Copy)]
struct Def {
    file: usize,
    public: bool,
    span: Span,
}

/// What a name resolves to when looked at from a file.
enum Seen {
    /// A name of this file or of a `use`d file; the name in the merged program.
    Visible(String),
    /// A `pub` name of a file that was not `use`d (module).
    NotUsed(usize),
    /// A `pub` name of a `use`d file whose `use lib { … }` list does not name it (module).
    NotListed(usize),
    /// A private name of another file (module).
    Private(usize),
    /// Step 4.5: the same bare name is exported by several `use`d files (§1.6); the files, in file order.
    Ambiguous(Vec<usize>),
    /// Not in any file (or built in); stays as it is, `lower` decides.
    Unknown,
}

struct Merger<'a> {
    files: &'a [Source],
    /// Name → the files it is defined in (in file order).
    defs: HashMap<String, Vec<Def>>,
    /// `uses[i]`: the files that file i `use`s.
    uses: Vec<HashSet<usize>>,
    /// `listed[i][j]`: file i said `use j { names }`; only those names of j are visible from i (absent: all of them).
    listed: Vec<HashMap<usize, HashSet<String>>>,
    /// B2: word position of a contract expansion → the `libs` files of that contract. The nodes
    /// built by the expanded code carry the position of the word; the names at that position see the `pub` names of these files
    /// without a `use`. Code written by the user carries its own position and does not see them.
    generated: Vec<(Span, HashSet<usize>)>,
    /// Step 4.5 (§1.6): `pub` names defined in more than one file. Such a name keeps no bare form in the merged program
    /// (it is `$<module>$<name>` like a private one), so two libraries may export the same name.
    shared_pub: HashSet<String>,
    /// `pub` contract declarations (`pub struct P`) of each file, by name: what `lib.Type` may name.
    decl_names: Vec<HashSet<String>>,
}

impl Merger<'_> {
    /// The name in the merged program of the definition `name` of `file`.
    fn def_name(&self, file: usize, name: &str, public: bool) -> String {
        if public && !self.shared_pub.contains(name) {
            name.to_string()
        } else {
            self.private_name(file, name)
        }
    }

    /// The `use`d file whose module name is `qual` (the part before the dot of `qual.name`).
    fn lib_file(&self, file: usize, qual: &str) -> Option<usize> {
        self.uses[file].iter().copied().find(|&j| self.files[j].module == qual)
    }

    /// `qual.name` in a value position: the name in the merged program, under the `use` list rules of `file`.
    fn qualified(&self, file: usize, qual: &str, name: &str, span: Span) -> Result<String, Diagnostic> {
        let Some(j) = self.lib_file(file, qual) else {
            return Err(diag::not_in_core_yet(".", span));
        };
        let module = &self.files[j].module;
        match self.defs.get(name).and_then(|ds| ds.iter().find(|d| d.file == j)) {
            Some(d) if d.public && self.sees(file, j, name) => Ok(self.def_name(j, name, true)),
            Some(d) if d.public => Err(diag::name_not_listed(name, module, span)),
            Some(_) => Err(diag::name_private(name, module, span)),
            None => Err(diag::qualified_unknown(name, module, span)),
        }
    }

    /// `qual.Type` in a type position.
    fn qualified_type(&self, file: usize, qual: &str, name: &str, span: Span) -> Result<String, Diagnostic> {
        let Some(j) = self.lib_file(file, qual) else {
            return Err(diag::not_in_core_yet(".", span));
        };
        if self.decl_names[j].contains(name) {
            Ok(name.to_string())
        } else {
            Err(diag::qualified_unknown(name, &self.files[j].module, span))
        }
    }

    /// Name of a file-private name in the merged program; the `main` of the entry file does not change.
    fn private_name(&self, file: usize, name: &str) -> String {
        if file == 0 && name == "main" {
            name.to_string()
        } else {
            format!("${}${}", self.files[file].module, name)
        }
    }

    /// Can `file` see the `pub` name `name` of file `owner`? It must `use` the owner, and if the `use` has a list, name it.
    fn sees(&self, file: usize, owner: usize, name: &str) -> bool {
        self.uses[file].contains(&owner) && self.listed[file].get(&owner).map_or(true, |l| l.contains(name))
    }

    fn lookup(&self, file: usize, name: &str) -> Seen {
        if name.starts_with('$') || BUILTINS.contains(&name) {
            return Seen::Unknown;
        }
        let Some(defs) = self.defs.get(name) else { return Seen::Unknown };
        if let Some(d) = defs.iter().find(|d| d.file == file) {
            return Seen::Visible(self.def_name(file, name, d.public));
        }
        let pubs: Vec<&Def> = defs.iter().filter(|d| d.public).collect();
        if !pubs.is_empty() {
            let seen: Vec<&&Def> = pubs.iter().filter(|d| self.sees(file, d.file, name)).collect();
            return match seen.len() {
                0 => match pubs.iter().find(|d| self.uses[file].contains(&d.file)) {
                    Some(d) => Seen::NotListed(d.file),
                    None => Seen::NotUsed(pubs[0].file),
                },
                1 => Seen::Visible(self.def_name(seen[0].file, name, true)),
                _ => Seen::Ambiguous(seen.iter().map(|d| d.file).collect()),
            };
        }
        Seen::Private(defs[0].file)
    }

    /// Global name reference: a diagnostic by name if it is not visible.
    fn global(&self, file: usize, name: &str, span: Span) -> Result<String, Diagnostic> {
        match self.lookup(file, name) {
            Seen::Visible(n) => Ok(n),
            Seen::NotUsed(m) | Seen::NotListed(m) if self.generated.iter().any(|(s, libs)| *s == span && libs.contains(&m)) => Ok(self.def_name(m, name, true)),
            Seen::NotUsed(m) => Err(diag::name_not_used(name, &self.files[m].module, span)),
            Seen::NotListed(m) => Err(diag::name_not_listed(name, &self.files[m].module, span)),
            Seen::Private(m) => Err(diag::name_private(name, &self.files[m].module, span)),
            Seen::Ambiguous(ms) => {
                let modules: Vec<&str> = ms.iter().map(|&m| self.files[m].module.as_str()).collect();
                Err(diag::ambiguous_use(name, &modules, span))
            }
            Seen::Unknown => Ok(name.to_string()),
        }
    }

    /// Local name (parameter, `let`): if it equals a private name of this file it gets the same internal name
    /// (`lower` catches the clash with E0008, as in a single file); if it equals an invisible `pub` name
    /// it is kept apart from it.
    fn local(&self, file: usize, name: &str) -> String {
        match self.lookup(file, name) {
            Seen::Visible(n) => n,
            Seen::NotUsed(_) | Seen::NotListed(_) | Seen::Ambiguous(_) => self.private_name(file, name),
            Seen::Private(_) | Seen::Unknown => name.to_string(),
        }
    }
}

/// Local names of a function body: the parameters and every `let`/`let name[N]`.
fn collect_locals(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        match s {
            Stmt::Let { name, .. } | Stmt::LetBuf { name, .. } => {
                out.insert(name.clone());
            }
            Stmt::If { then, els, .. } => {
                collect_locals(then, out);
                if let Some(e) = els {
                    collect_locals(e, out);
                }
            }
            _ => {}
        }
    }
}

/// The first `let` of the body (nested blocks included) whose name satisfies `is_lib`, with its position.
fn first_local_named_like_lib(stmts: &[Stmt], is_lib: &dyn Fn(&str) -> bool) -> Option<(String, Span)> {
    for s in stmts {
        match s {
            Stmt::Let { name, span, .. } | Stmt::LetBuf { name, span, .. } if is_lib(name) => return Some((name.clone(), *span)),
            Stmt::If { then, els, .. } => {
                if let Some(r) = first_local_named_like_lib(then, is_lib) {
                    return Some(r);
                }
                if let Some(r) = els.as_deref().and_then(|e| first_local_named_like_lib(e, is_lib)) {
                    return Some(r);
                }
            }
            _ => {}
        }
    }
    None
}

/// Translates the names in the bodies of a file into names of the merged program.
struct Renamer<'a, 'b> {
    m: &'a Merger<'b>,
    file: usize,
    locals: HashSet<String>,
}

impl Renamer<'_, '_> {
    fn name(&self, name: &mut String, span: Span) -> Result<(), Diagnostic> {
        *name = if self.locals.contains(name.as_str()) { self.m.local(self.file, name) } else { self.m.global(self.file, name, span)? };
        Ok(())
    }

    fn stmts(&self, stmts: &mut [Stmt]) -> Result<(), Diagnostic> {
        stmts.iter_mut().try_for_each(|s| self.stmt(s))
    }

    fn stmt(&self, s: &mut Stmt) -> Result<(), Diagnostic> {
        match s {
            Stmt::Let { name, ty, value, span } => {
                self.opt_ty(ty)?;
                if let Some(v) = value {
                    self.expr(v)?;
                }
                self.name(name, *span)
            }
            Stmt::LetBuf { name, size_const, span, .. } => {
                self.size(size_const)?;
                self.name(name, *span)
            }
            Stmt::Assign { name, value, span } => {
                self.expr(value)?;
                self.name(name, *span)
            }
            Stmt::Set { place, value, span } => {
                self.expr(place)?;
                self.expr(value)?;
                // `lib.total = v`: the place became a plain name, so it is an assignment to that name.
                if let Expr::Name(name, _) = place {
                    let (name, value) = (std::mem::take(name), std::mem::replace(value, Expr::Int(0, *span)));
                    *s = Stmt::Assign { name, value, span: *span };
                }
                Ok(())
            }
            Stmt::Return { value, .. } => self.expr(value),
            Stmt::Expr(e) => self.expr(e),
            Stmt::If { cond, then, els, .. } => {
                self.expr(cond)?;
                self.stmts(then)?;
                match els {
                    Some(e) => self.stmts(e),
                    None => Ok(()),
                }
            }
            // Labels are a separate, function-scoped namespace; `raw`, `break`, `continue` have no name.
            Stmt::Label { .. } | Stmt::Goto { .. } | Stmt::Raw { .. } | Stmt::Break(_) | Stmt::Continue(_) => Ok(()),
        }
    }

    fn exprs(&self, es: &mut [Expr]) -> Result<(), Diagnostic> {
        es.iter_mut().try_for_each(|e| self.expr(e))
    }

    fn expr(&self, e: &mut Expr) -> Result<(), Diagnostic> {
        match e {
            Expr::Int(..) | Expr::Float(..) | Expr::Str(..) => Ok(()),
            Expr::Name(name, span) | Expr::AddrOf(name, span) => self.name(name, *span),
            // The callee is always a global name (locals cannot be called).
            Expr::Call { name, args, span } => {
                self.exprs(args)?;
                *name = match name.split_once('.') {
                    // `lib.name(..)` (the parser only builds it for a `use`d library).
                    Some((qual, member)) => self.m.qualified(self.file, qual, member, *span)?,
                    None => self.m.global(self.file, name, *span)?,
                };
                Ok(())
            }
            Expr::Unary { expr, .. } => self.expr(expr),
            Expr::Binary { lhs, rhs, .. } => {
                self.expr(lhs)?;
                self.expr(rhs)
            }
            Expr::AddrOfPlace { place, span } => {
                self.expr(place)?;
                // `&lib.name`: the place became a plain name.
                if let Expr::Name(name, _) = &**place {
                    *e = Expr::AddrOf(name.clone(), *span);
                }
                Ok(())
            }
            Expr::QualCall { args, .. } => self.exprs(args),
            // `lib.name` with `lib` a `use`d library is the name itself (a library name is never also a local or a
            // global, so it cannot be a struct value); any other field name is a field of a struct, not a global name.
            Expr::Field { base, name, span } => {
                if let Expr::Name(qual, _) = &**base {
                    if self.m.lib_file(self.file, qual).is_some() {
                        let resolved = self.m.qualified(self.file, qual, name, *span)?;
                        *e = Expr::Name(resolved, *span);
                        return Ok(());
                    }
                }
                self.expr(base)
            }
            Expr::Index { base, index, .. } => {
                self.expr(base)?;
                self.expr(index)
            }
            Expr::Cast { expr, ty, .. } => {
                self.expr(expr)?;
                self.ty(ty)
            }
        }
    }

    /// A `const` name in a size position is a global name.
    fn size(&self, size: &mut Option<(String, Span)>) -> Result<(), Diagnostic> {
        match size {
            Some((n, at)) => {
                *n = self.m.global(self.file, n, *at)?;
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// In a type expression only the `[T; N]` size is a name; type names belong to the contract's namespace.
    fn ty(&self, t: &mut TypeExpr) -> Result<(), Diagnostic> {
        match t {
            // `lib.Type` (the parser only builds it for a `use`d library); other type names belong to the contract's namespace.
            TypeExpr::Name(n, at) => {
                if let Some((qual, member)) = n.split_once('.') {
                    *n = self.m.qualified_type(self.file, qual, member, *at)?;
                }
                Ok(())
            }
            TypeExpr::Array(..) => Ok(()),
            TypeExpr::Ptr(e, _) => self.ty(e),
            TypeExpr::Fn(ps, r, _) => {
                ps.iter_mut().try_for_each(|p| self.ty(p))?;
                r.as_mut().map_or(Ok(()), |r| self.ty(r))
            }
            TypeExpr::ArrayConst(e, n, at) => {
                self.ty(e)?;
                *n = self.m.global(self.file, n, *at)?;
                Ok(())
            }
        }
    }

    fn opt_ty(&self, t: &mut Option<TypeExpr>) -> Result<(), Diagnostic> {
        match t {
            Some(t) => self.ty(t),
            None => Ok(()),
        }
    }

    /// Expressions and blocks in declaration forms; `Form::Name` is a name that the contract
    /// gives meaning to (a struct or field name), left alone.
    fn form(&self, f: &mut Form) -> Result<(), Diagnostic> {
        match f {
            Form::Int(..) | Form::Name(..) => Ok(()),
            Form::Type(t) => self.ty(t),
            Form::Expr(e) => self.expr(e),
            Form::List(v, _) => v.iter_mut().try_for_each(|f| self.form(f)),
            Form::Block(b, _) => self.stmts(b),
        }
    }
}

/// The name of the highest of the files' `@layer`s; an unknown layer is E0012.
fn file_layer(prog: &Program) -> Result<Option<String>, Diagnostic> {
    let mut highest: Option<(Layer, &str)> = None;
    for (name, span) in &prog.layers {
        let l = Layer::parse(name).ok_or_else(|| diag::unknown_layer(name, *span))?;
        if highest.map_or(true, |(h, _)| l > h) {
            highest = Some((l, name));
        }
    }
    Ok(highest.map(|(_, n)| n.to_string()))
}

/// Merged sources: the program, the path table indexed by `Span.file`, and the module resolutions
/// that `uncle check` will show.
pub struct Sources {
    pub program: Program,
    pub paths: Vec<PathBuf>,
    /// Every module reached through `use` that comes from the library or overrides a library file:
    /// path and selected file, sorted by path.
    pub modules: Vec<(String, PathBuf)>,
}

/// Finds, parses and merges the sources of a project.
///
/// - Without `test_file` the entry is `src/<entry_module>.erkin` (file 0), the others are all `src/`
///   modules by path.
/// - With `test_file` the entry is that file (file 0); the `src/` modules follow by path
///   but only those reached (transitively) through `use` enter the build. If `src/<entry_module>.erkin`
///   is `use`d its `main` is skipped.
/// - A `use` path not found in the project is searched in the `lib` tiers; the file found is
///   appended to the end of the table in the order it was reached.
///
/// - B2: `libs` are the `libs` modules of the loaded contracts (`(contract, reference)`): searched like `use`
///   (project, then library tiers; E0056 if not found, with the position of the contract file) and
///   enter the build. Their `pub` names are visible only in the code that contract opens.
///
/// The index of the returned path table is `Span.file`. With a single file the program returns as it is
/// (`files` empty, no name changes). A diagnostic returns with the path of the file it belongs to.
pub fn load_project_sources(
    root: &Path,
    entry_module: &str,
    test_file: Option<&Path>,
    lib: &LibPaths,
    host: &dyn FormHost,
    libs: &[(String, LibRef)],
) -> Result<Sources, Failure> {
    let src_dir = root.join("src");
    let modules = discover(&src_dir)?;
    let src_path = |m: &str| src_dir.join(format!("{m}.erkin"));
    let local = |m: &String| Source { module: m.clone(), path: src_path(m), external: false, embedded: false };
    let mut files: Vec<Source> = Vec::new();
    match test_file {
        None => {
            files.push(local(&entry_module.to_string()));
            files.extend(modules.iter().filter(|m| *m != entry_module).map(local));
        }
        Some(t) => {
            let stem = t.file_stem().and_then(|s| s.to_str()).unwrap_or("test");
            files.push(Source { module: format!("tests:{stem}"), path: t.to_path_buf(), external: false, embedded: false });
            files.extend(modules.iter().map(local));
        }
    }
    // The key of a test file (`tests:<name>`) contains `:`, so no `use` path can find it.
    let mut index: HashMap<String, usize> = files.iter().enumerate().map(|(i, s)| (s.module.clone(), i)).collect();

    // Parsing: starting from the entry file, those reached through `use` (all of them in build mode).
    let mut progs: Vec<Option<Program>> = vec![None; files.len()];
    let mut uses: Vec<HashSet<usize>> = vec![HashSet::new(); files.len()];
    // `use lib { names }` lists: file → (used file → listed names), with the locations for the E0083 check.
    let mut listed: Vec<HashMap<usize, HashSet<String>>> = vec![HashMap::new(); files.len()];
    let mut list_spans: Vec<(usize, usize, String, Span)> = Vec::new();
    let mut queue: Vec<usize> = if test_file.is_some() { vec![0] } else { (0..files.len()).collect() };
    // Modules reached through `use` (except the test file).
    let mut reached: HashSet<usize> = HashSet::new();
    // B2: the `libs` modules of the contracts; `(contract, file)`.
    let mut lib_of: Vec<(String, usize)> = Vec::new();
    for (contract, l) in libs {
        let m = &l.module;
        let j = match index.get(m) {
            Some(&j) => j,
            None => {
                let Some((found, embedded)) = lib.find(m) else {
                    return Err((l.file.clone(), diag::use_missing_file(m, &lib.searched(m), l.span)));
                };
                files.push(Source { module: m.clone(), path: found, external: true, embedded });
                progs.push(None);
                uses.push(HashSet::new());
                listed.push(HashMap::new());
                index.insert(m.clone(), files.len() - 1);
                files.len() - 1
            }
        };
        lib_of.push((contract.clone(), j));
        reached.insert(j);
        queue.push(j);
    }
    while let Some(i) = queue.pop() {
        if progs[i].is_some() {
            continue;
        }
        let path = files[i].path.clone();
        let fail = |d| (path.clone(), d);
        let text = match (files[i].embedded, stdlib::find(&files[i].module)) {
            (true, Some(t)) => t.to_string(),
            _ => fs::read_to_string(&path).map_err(|e| fail(diag::io(&path.display().to_string(), e)))?,
        };
        let prog = parse_with_file(&text, host, i as u32).map_err(fail)?;
        for (m, span) in &prog.uses {
            // The internal name of a test file is `tests:<name>`, so `use <name>` points to `src/<name>`, not to it.
            if *m == files[i].module {
                return Err(fail(diag::use_self(m, *span)));
            }
            let j = match index.get(m) {
                Some(&j) => j,
                None => {
                    // Not in the project: the library tiers, in order.
                    let Some((found, embedded)) = lib.find(m) else {
                        return Err(fail(diag::use_missing_file(m, &lib.searched(m), *span)));
                    };
                    files.push(Source { module: m.clone(), path: found, external: true, embedded });
                    progs.push(None);
                    uses.push(HashSet::new());
                listed.push(HashMap::new());
                    index.insert(m.clone(), files.len() - 1);
                    files.len() - 1
                }
            };
            uses[i].insert(j);
            for l in prog.use_lists.iter().filter(|l| l.module == *m) {
                let set = listed[i].entry(j).or_default();
                for (n, sp) in &l.names {
                    set.insert(n.clone());
                    list_spans.push((i, j, n.clone(), *sp));
                }
            }
            reached.insert(j);
            queue.push(j);
        }
        progs[i] = Some(prog);
    }
    // The resolutions `uncle check` will show: those from the library and those overriding one in the library.
    let resolved: BTreeMap<String, PathBuf> = reached
        .iter()
        .map(|&j| &files[j])
        .filter(|f| f.external || lib.find(&f.module).is_some())
        .map(|f| (f.module.clone(), f.path.clone()))
        .collect();
    let resolved: Vec<(String, PathBuf)> = resolved.into_iter().collect();

    // `main` only in the entry file (the parser rejects `pub main`). In test mode the
    // `main` of `src/<entry>.erkin` does not enter the build.
    let entry_path = src_path(entry_module);
    let shown_entry = entry_path.strip_prefix(root).unwrap_or(&entry_path).display().to_string();
    for (i, prog) in progs.iter_mut().enumerate() {
        let Some(prog) = prog else { continue };
        let fail = |d| (files[i].path.clone(), d);
        for f in prog.functions.iter().filter(|f| f.name == "main") {
            let dropped = test_file.is_some() && files[i].module == entry_module;
            if i != 0 && !dropped {
                return Err(fail(diag::main_outside_entry(&shown_entry, f.span)));
            }
        }
        if test_file.is_some() && i != 0 && files[i].module == entry_module {
            prog.functions.retain(|f| f.name != "main");
        }
    }

    let included: Vec<usize> = (0..files.len()).filter(|&i| progs[i].is_some()).collect();
    if included.len() == 1 {
        // Single file: no name changes, the file table stays empty.
        let mut program = progs[0].take().expect("entry file was parsed");
        resolve_consts(&mut program).map_err(|d| (files[0].path.clone(), d))?;
        return Ok(Sources { program, paths: files.into_iter().map(|s| s.path).collect(), modules: resolved });
    }

    // Name table. Two definitions in the same file give E0008 in `lower`'s order (statics first);
    // the same `pub` name in two files gives E0060.
    let mut defs: HashMap<String, Vec<Def>> = HashMap::new();
    let mut public: HashMap<String, Vec<Def>> = HashMap::new();
    for &i in &included {
        let prog = progs[i].as_ref().expect("included file was parsed");
        let fail = |d| (files[i].path.clone(), d);
        let tops = prog
            .statics
            .iter()
            .map(|s| (&s.name, s.public, s.span))
            .chain(prog.functions.iter().map(|f| (&f.name, f.public, f.span)))
            .chain(prog.consts.iter().map(|c| (&c.name, c.public, c.name_span)));
        for (name, is_pub, span) in tops {
            let list = defs.entry(name.clone()).or_default();
            if list.iter().any(|d| d.file == i) || BUILTINS.contains(&name.as_str()) {
                return Err(fail(diag::duplicate_name(name, span)));
            }
            let def = Def { file: i, public: is_pub, span };
            list.push(def);
            if is_pub {
                // Step 4.5 (§1.6): two libraries may export the same name (a user then writes `a.f` / `b.f`). It stays
                // E0060 when one of the two files `use`s the other: that file would see two definitions of its own scope.
                let others = public.entry(name.clone()).or_default();
                if let Some(other) = others.iter().find(|o| uses[i].contains(&o.file) || uses[o.file].contains(&i)) {
                    let op = &files[other.file].path;
                    let shown = op.strip_prefix(root).unwrap_or(op).display().to_string();
                    return Err(fail(diag::pub_duplicate(name, span, &shown, other.span)));
                }
                others.push(def);
            }
        }
    }
    // Positions of the expanded code: the word of each expansion → the `libs` files of its contract.
    let mut generated: Vec<(Span, HashSet<usize>)> = Vec::new();
    if !lib_of.is_empty() {
        for prog in progs.iter().flatten() {
            for (span, contract) in &prog.expansions {
                let mods: HashSet<usize> = lib_of.iter().filter(|(c, _)| c == contract).map(|(_, j)| *j).collect();
                if !mods.is_empty() {
                    generated.push((*span, mods));
                }
            }
        }
    }
    // A listed name must be a `pub` name of the library (E0083).
    for (i, j, name, span) in &list_spans {
        if public.get(name).map_or(true, |ps| ps.iter().all(|p| p.file != *j)) {
            return Err((files[*i].path.clone(), diag::use_name_not_exported(name, &files[*j].module, *span)));
        }
    }
    let shared_pub: HashSet<String> = public.iter().filter(|(_, ps)| ps.len() > 1).map(|(n, _)| n.clone()).collect();
    // The `pub` declarations (`pub struct P`) of each file: the names `lib.Type` may use. A declaration's name is the
    // first name of its form (what the contract's `parse` reads first).
    let decl_names: Vec<HashSet<String>> = progs
        .iter()
        .map(|p| {
            let decls = p.iter().flat_map(|p| p.decls.iter()).filter(|d| d.public);
            decls
                .filter_map(|d| match &d.form {
                    Form::Name(n, _) => Some(n.clone()),
                    Form::List(v, _) => match v.first() {
                        Some(Form::Name(n, _)) => Some(n.clone()),
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        })
        .collect();
    let merger = Merger { files: &files, defs, uses, listed, generated, shared_pub, decl_names };

    // Ambiguity: a private name of the file equals a `pub` name of a file it `use`s.
    for &i in &included {
        let prog = progs[i].as_ref().expect("included file was parsed");
        let tops = prog
            .statics
            .iter()
            .map(|s| (&s.name, s.public, s.span))
            .chain(prog.functions.iter().map(|f| (&f.name, f.public, f.span)))
            .chain(prog.consts.iter().map(|c| (&c.name, c.public, c.name_span)));
        for (name, is_pub, span) in tops {
            if is_pub {
                continue;
            }
            if let Some(p) = public.get(name).and_then(|ps| ps.iter().find(|p| merger.sees(i, p.file, name))) {
                return Err((files[i].path.clone(), diag::ambiguous_name(name, &files[p.file].module, span)));
            }
        }
    }

    // Step 4.5 (§1.6): a top-level name equal to a library the file `use`s would make `name.x` ambiguous.
    for &i in &included {
        let prog = progs[i].as_ref().expect("included file was parsed");
        let tops = prog
            .statics
            .iter()
            .map(|s| (&s.name, "a static", s.span))
            .chain(prog.functions.iter().map(|f| (&f.name, "a function", f.span)))
            .chain(prog.consts.iter().map(|c| (&c.name, "a constant", c.name_span)));
        for (name, what, span) in tops {
            if merger.lib_file(i, name).is_some() {
                return Err((files[i].path.clone(), diag::library_name_taken(name, what, span)));
            }
        }
    }

    // Renaming and merging.
    let mut out = Program {
        layers: Vec::new(),
        statics: Vec::new(),
        functions: Vec::new(),
        decls: Vec::new(),
        expansions: Vec::new(),
        uses: Vec::new(),
        use_lists: Vec::new(),
        files: Vec::new(),
        consts: Vec::new(),
    };
    let mut infos = Vec::new();
    for (i, src) in files.iter().enumerate() {
        let fail = |d| (src.path.clone(), d);
        // The project file relative to the root (`src/a/b.erkin`), the library file with its absolute path.
        let shown = if src.external { src.path.display().to_string() } else { src.path.strip_prefix(root).unwrap_or(&src.path).display().to_string() };
        let Some(mut prog) = progs[i].take() else {
            infos.push(FileInfo { module: src.module.clone(), path: shown, layer: None });
            continue;
        };
        infos.push(FileInfo { module: src.module.clone(), path: shown, layer: file_layer(&prog).map_err(fail)? });
        for c in &mut prog.consts {
            c.name = merger.def_name(i, &c.name, c.public);
            if let ConstValue::Name(n, at) = &mut c.value {
                *n = merger.global(i, n, *at).map_err(fail)?;
            }
        }
        for s in &mut prog.statics {
            s.name = merger.def_name(i, &s.name, s.public);
            let r = Renamer { m: &merger, file: i, locals: HashSet::new() };
            r.size(&mut s.size_const).map_err(fail)?;
            r.opt_ty(&mut s.ty).map_err(fail)?;
            match &mut s.init_expr {
                Some(StaticInit::Scalar(e)) => r.expr(e).map_err(fail)?,
                Some(StaticInit::List(es, _)) => r.exprs(es).map_err(fail)?,
                None => {}
            }
        }
        for f in &mut prog.functions {
            let mut locals: HashSet<String> = f.params.iter().cloned().collect();
            collect_locals(&f.body, &mut locals);
            // A parameter or local named like a library the file `use`s (§1.6).
            for (p, at) in f.params.iter().zip(&f.param_spans) {
                if merger.lib_file(i, p).is_some() {
                    return Err(fail(diag::library_name_taken(p, "a parameter", *at)));
                }
            }
            if let Some((n, at)) = first_local_named_like_lib(&f.body, &|n| merger.lib_file(i, n).is_some()) {
                return Err(fail(diag::library_name_taken(&n, "a local variable", at)));
            }
            let r = Renamer { m: &merger, file: i, locals };
            for p in &mut f.params {
                *p = merger.local(i, p);
            }
            for t in &mut f.param_types {
                r.opt_ty(t).map_err(fail)?;
            }
            r.opt_ty(&mut f.ret).map_err(fail)?;
            r.stmts(&mut f.body).map_err(fail)?;
            f.name = merger.def_name(i, &f.name, f.public);
        }
        for d in &mut prog.decls {
            let r = Renamer { m: &merger, file: i, locals: HashSet::new() };
            r.form(&mut d.form).map_err(fail)?;
        }
        out.layers.append(&mut prog.layers);
        out.statics.append(&mut prog.statics);
        out.functions.append(&mut prog.functions);
        out.decls.append(&mut prog.decls);
        out.expansions.append(&mut prog.expansions);
        out.uses.append(&mut prog.uses);
        out.consts.append(&mut prog.consts);
    }
    out.files = infos;
    if let Err(d) = resolve_consts(&mut out) {
        let path = files.get(d.span.map_or(0, |s| s.file as usize)).map_or_else(|| files[0].path.clone(), |f| f.path.clone());
        return Err((path, hide_prefixes(d, &out.files)));
    }
    Ok(Sources { program: out, paths: files.into_iter().map(|s| s.path).collect(), modules: resolved })
}

/// Resolved `const` value: `neg` if it is `-literal`.
#[derive(Clone, Copy)]
struct ConstVal {
    neg: bool,
    value: u64,
    /// B4: `value` is a binary64 bit pattern (a float literal).
    float: bool,
}

/// Replaces the `const` definitions (with the names of the merged program) by their values and empties the list.
/// Runs before the hooks: a name in an expression becomes `Expr::Int` (or `-literal`); `static name[N]`,
/// `let name[N]` and the `[T; N]` size are turned into numbers. Assignment and `&` give E0036, a local or top-level name
/// equal to a `const` gives E0008, a cycle in the value chain or a non-`const` name gives E0072,
/// a size that is not greater than zero gives E0039.
fn resolve_consts(prog: &mut Program) -> Result<(), Diagnostic> {
    let defs = std::mem::take(&mut prog.consts);
    // Name table: the same name twice, or the same name as an `fn`/`static`/built-in, gives E0008.
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (i, c) in defs.iter().enumerate() {
        let taken = BUILTINS.contains(&c.name.as_str())
            || prog.statics.iter().any(|s| s.name == c.name)
            || prog.functions.iter().any(|f| f.name == c.name);
        if taken || index.insert(&c.name, i).is_some() {
            return Err(diag::duplicate_name(&c.name, c.name_span));
        }
    }
    // Values: the chain is followed; seeing a visited one again is a cycle.
    let mut table: HashMap<String, ConstVal> = HashMap::new();
    for c in &defs {
        let mut seen = vec![c.name.as_str()];
        let mut cur = c;
        let v = loop {
            match &cur.value {
                ConstValue::Int(v, _) => break ConstVal { neg: false, value: *v, float: false },
                ConstValue::Float(v, _) => break ConstVal { neg: false, value: *v, float: true },
                ConstValue::Neg(v, _) => break ConstVal { neg: true, value: *v, float: false },
                ConstValue::Name(n, at) => {
                    let Some(&j) = index.get(n.as_str()) else {
                        return Err(diag::const_bad_value(&cur.name, *at));
                    };
                    if seen.contains(&n.as_str()) {
                        return Err(diag::const_cycle(&c.name, c.name_span));
                    }
                    seen.push(n);
                    cur = &defs[j];
                }
            }
        };
        table.insert(c.name.clone(), v);
    }
    if table.is_empty() {
        return Ok(());
    }
    let r = ConstSubst { table: &table };
    for s in &mut prog.statics {
        if let Some((n, at)) = s.size_const.take() {
            s.size = Some(r.size(&n, at)?);
        }
        if let Some(t) = &mut s.ty {
            r.ty(t)?;
        }
        match &mut s.init_expr {
            Some(StaticInit::Scalar(e)) => r.expr(e)?,
            Some(StaticInit::List(es, _)) => es.iter_mut().try_for_each(|e| r.expr(e))?,
            None => {}
        }
    }
    for f in &mut prog.functions {
        for (p, at) in f.params.iter().zip(&f.param_spans) {
            if table.contains_key(p) {
                return Err(diag::duplicate_name(p, *at));
            }
        }
        for t in f.param_types.iter_mut().flatten() {
            r.ty(t)?;
        }
        if let Some(t) = &mut f.ret {
            r.ty(t)?;
        }
        r.stmts(&mut f.body)?;
    }
    for d in &mut prog.decls {
        r.form(&mut d.form)?;
    }
    Ok(())
}

/// The walker of `resolve_consts`: `table` holds the `const` names of the merged program.
struct ConstSubst<'t> {
    table: &'t HashMap<String, ConstVal>,
}

impl ConstSubst<'_> {
    /// The expression form of the value, with the position of the reference: `-literal` stays `-literal` as written.
    fn value(&self, v: ConstVal, at: Span) -> Expr {
        if v.float {
            return Expr::Float(v.value, at);
        }
        let int = Expr::Int(v.value, at);
        if v.neg {
            Expr::Unary { op: UnOp::Neg, expr: Box::new(int), span: at }
        } else {
            int
        }
    }

    /// Size: a `const` value that is greater than zero and not negative.
    fn size(&self, name: &str, at: Span) -> Result<u64, Diagnostic> {
        match self.table.get(name) {
            Some(v) if !v.neg && !v.float && v.value > 0 => Ok(v.value),
            _ => Err(diag::size_needs_const(name, at)),
        }
    }

    fn ty(&self, t: &mut TypeExpr) -> Result<(), Diagnostic> {
        match t {
            TypeExpr::Name(..) | TypeExpr::Array(..) => Ok(()),
            TypeExpr::Ptr(e, _) => self.ty(e),
            TypeExpr::Fn(ps, r, _) => {
                ps.iter_mut().try_for_each(|p| self.ty(p))?;
                r.as_mut().map_or(Ok(()), |r| self.ty(r))
            }
            TypeExpr::ArrayConst(e, n, at) => {
                self.ty(e)?;
                let len = self.size(n, *at)?;
                let elem = std::mem::replace(e, Box::new(TypeExpr::Name(String::new(), *at)));
                *t = TypeExpr::Array(elem, len, *at);
                Ok(())
            }
        }
    }

    fn stmts(&self, stmts: &mut [Stmt]) -> Result<(), Diagnostic> {
        stmts.iter_mut().try_for_each(|s| self.stmt(s))
    }

    fn stmt(&self, s: &mut Stmt) -> Result<(), Diagnostic> {
        match s {
            Stmt::Let { name, ty, value, span } => {
                if self.table.contains_key(name) {
                    return Err(diag::duplicate_name(name, *span));
                }
                if let Some(t) = ty {
                    self.ty(t)?;
                }
                match value {
                    Some(v) => self.expr(v),
                    None => Ok(()),
                }
            }
            Stmt::LetBuf { name, size, size_const, span } => {
                if self.table.contains_key(name) {
                    return Err(diag::duplicate_name(name, *span));
                }
                if let Some((n, at)) = size_const.take() {
                    *size = self.size(&n, at)?;
                }
                Ok(())
            }
            Stmt::Assign { name, value, span } => {
                if self.table.contains_key(name) {
                    return Err(diag::const_is_value(name, *span));
                }
                self.expr(value)
            }
            Stmt::Set { place, value, .. } => {
                self.expr(place)?;
                self.expr(value)
            }
            Stmt::Return { value, .. } => self.expr(value),
            Stmt::Expr(e) => self.expr(e),
            Stmt::If { cond, then, els, .. } => {
                self.expr(cond)?;
                self.stmts(then)?;
                match els {
                    Some(e) => self.stmts(e),
                    None => Ok(()),
                }
            }
            Stmt::Label { .. } | Stmt::Goto { .. } | Stmt::Raw { .. } | Stmt::Break(_) | Stmt::Continue(_) => Ok(()),
        }
    }

    fn expr(&self, e: &mut Expr) -> Result<(), Diagnostic> {
        match e {
            Expr::Int(..) | Expr::Float(..) | Expr::Str(..) => Ok(()),
            Expr::Name(n, at) => {
                if let Some(&v) = self.table.get(n.as_str()) {
                    *e = self.value(v, *at);
                }
                Ok(())
            }
            Expr::AddrOf(n, at) if self.table.contains_key(n.as_str()) => Err(diag::const_is_value(n, *at)),
            Expr::AddrOf(..) => Ok(()),
            Expr::AddrOfPlace { place, span } => {
                if let Some(n) = place_root(place).filter(|n| self.table.contains_key(*n)) {
                    return Err(diag::const_is_value(n, *span));
                }
                self.expr(place)
            }
            Expr::Call { args, .. } | Expr::QualCall { args, .. } => args.iter_mut().try_for_each(|a| self.expr(a)),
            Expr::Unary { expr, .. } => self.expr(expr),
            Expr::Binary { lhs, rhs, .. } => {
                self.expr(lhs)?;
                self.expr(rhs)
            }
            Expr::Field { base, .. } => self.expr(base),
            Expr::Index { base, index, .. } => {
                self.expr(base)?;
                self.expr(index)
            }
            Expr::Cast { expr, ty, .. } => {
                self.expr(expr)?;
                self.ty(ty)
            }
        }
    }

    fn form(&self, f: &mut Form) -> Result<(), Diagnostic> {
        match f {
            Form::Int(..) | Form::Name(..) => Ok(()),
            Form::Type(t) => self.ty(t),
            Form::Expr(e) => self.expr(e),
            Form::List(v, _) => v.iter_mut().try_for_each(|f| self.form(f)),
            Form::Block(b, _) => self.stmts(b),
        }
    }
}

/// The name at the root of the `&a.f[i]` chain.
fn place_root(e: &Expr) -> Option<&str> {
    match e {
        Expr::Name(n, _) => Some(n),
        Expr::Field { base, .. } | Expr::Index { base, .. } => place_root(base),
        _ => None,
    }
}

/// Removes the internal prefixes (`$<module>$`) from the diagnostic text: the user sees the name they wrote.
pub fn hide_prefixes(mut d: Diagnostic, files: &[FileInfo]) -> Diagnostic {
    for f in files {
        d.message = d.message.replace(&format!("${}$", f.module), "");
    }
    d
}

#[cfg(test)]
mod tests {
    use super::is_ident;

    #[test]
    fn modul_adi_tanimlayici_kurali() {
        assert!(is_ident("digest") && is_ident("_a1") && is_ident("A_b"));
        assert!(!is_ident("") && !is_ident("1a") && !is_ident("caf\u{e9}") && !is_ident("a-b") && !is_ident("a.b"));
    }
}
