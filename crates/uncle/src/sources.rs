//! Çok dosyalı projeler: `src/` altındaki `.erkin` dosyalarını (alt dizinler dahil) bulur,
//! `use` ile ulaşılan kütüphane dosyalarını ekler, her birini kendi dosya kimliğiyle ayrıştırır
//! ve tek bir programda birleştirir.
//!
//! Modül adı `src/`'ye göreli yoldur (`third_party/foo/bar`). `use` yolu önce projede, sonra
//! kütüphane kademelerinde (`$ERKIN_HOME/lib`, `$UNCLE_LIB_DIR`) aranır; ilk bulunan kazanır
//! (B1, "CI4'teki gibi"). Proje dışındaki dosyalar yalnız `use` ile ulaşılınca derlemeye girer.
//!
//! Birleştirme dosyaya özel `fn` ve `static` adlarını `$<modül>$<ad>` yapar (lexer `$` kabul
//! etmediği için kullanıcı adıyla çakışmaz), her ad başvurusunu yazıldığı dosyanın
//! görünürlüğüyle çözer (kendi adları, kendi `pub` adları, `use` ettiği dosyaların `pub`
//! adları) ve görünürlük hatalarını adıyla reddeder (E0056–E0063). Kontrat genişletmelerinin
//! ürettiği `$..` adlarına dokunulmaz. Tek dosyalı projede hiçbir ad değişmez.

use erkin_core::config::Layer;
use erkin_core::lower::BUILTINS;
use erkin_syntax::ast::{Expr, FileInfo, Form, Program, Stmt, StaticInit};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::parser::{parse_with_file, FormHost};
use erkin_syntax::span::Span;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

type Failure = (PathBuf, Diagnostic);

/// Bir kaynak dosya: iç önek anahtarı (modül adı; test dosyasında `tests:<ad>`), yolu ve
/// proje dışından (kütüphaneden) gelip gelmediği.
struct Source {
    module: String,
    path: PathBuf,
    external: bool,
}

/// Kütüphane kademeleri, arama sırasıyla (proje `src/`'sinden sonra). Kontratların
/// `SearchPaths` düzeninin aynısı, `contracts` yerine `lib`.
pub struct LibPaths {
    /// `$ERKIN_HOME/lib` (yoksa `~/.erkin/lib`)
    pub user: Option<PathBuf>,
    /// `$UNCLE_LIB_DIR` (yoksa `<uncle dizini>/lib`)
    pub install: Option<PathBuf>,
}

impl LibPaths {
    pub fn from_env(exe_dir: Option<&Path>) -> LibPaths {
        let var = |k: &str| std::env::var_os(k);
        LibPaths::from_values(exe_dir, var("ERKIN_HOME"), var("HOME").or_else(|| var("USERPROFILE")), var("UNCLE_LIB_DIR"))
    }

    /// Ortama dokunmayan saf kurucu: `from_env` değerleri okuyup buraya verir.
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

    /// Bir modülün kütüphane kademelerindeki aday yolları, arama sırasıyla.
    fn candidates(&self, module: &str) -> Vec<PathBuf> {
        [&self.user, &self.install].into_iter().flatten().map(|d| d.join(format!("{module}.erkin"))).collect()
    }

    /// İlk bulunan kütüphane dosyası, mutlak yoluyla (teşhis onu gösterir).
    fn find(&self, module: &str) -> Option<PathBuf> {
        let p = self.candidates(module).into_iter().find(|p| p.is_file())?;
        Some(fs::canonicalize(&p).unwrap_or(p))
    }
}

/// Dosya adı modül adı olabilir mi: ASCII tanımlayıcı kuralı (lexer ile aynı).
fn is_ident(s: &str) -> bool {
    let mut cs = s.chars();
    matches!(cs.next(), Some(c) if c.is_ascii_alphabetic() || c == '_') && cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// `src/` altındaki modüller (alt dizinler dahil), yola göre sıralı. Kökteki `config.erkin`
/// ve `contracts/` atlanır; `.erkin` dışı dosya ya da adı tanımlayıcı olmayan dosya/dizin E0063.
fn discover(src: &Path) -> Result<Vec<String>, Failure> {
    let mut names = Vec::new();
    walk(src, "", &mut names)?;
    names.sort();
    Ok(names)
}

/// `dir` (`src/`'ye göre `prefix`) altını gezer. Girdiler ada göre işlenir ki ilk teşhis
/// belirlenimci olsun.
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
            if top && name == "contracts" {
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

/// Bir dosyada tanımlı üst seviye ad.
#[derive(Clone, Copy)]
struct Def {
    file: usize,
    public: bool,
    span: Span,
}

/// Bir adın bir dosyadan bakınca neye çözüldüğü.
enum Seen {
    /// Bu dosyanın ya da `use` edilen dosyanın adı; birleşik programdaki ad.
    Visible(String),
    /// `use` edilmemiş dosyanın `pub` adı (modül).
    NotUsed(usize),
    /// Başka dosyanın özel adı (modül).
    Private(usize),
    /// Hiçbir dosyada yok (ya da yerleşik); olduğu gibi kalır, `lower` karar verir.
    Unknown,
}

struct Merger<'a> {
    files: &'a [Source],
    /// Ad → tanımlandığı dosyalar (dosya sırasıyla).
    defs: HashMap<String, Vec<Def>>,
    /// `uses[i]`: i. dosyanın `use` ettiği dosyalar.
    uses: Vec<HashSet<usize>>,
}

impl Merger<'_> {
    /// Dosyaya özel adın birleşik programdaki adı; giriş dosyasının `main`'i değişmez.
    fn private_name(&self, file: usize, name: &str) -> String {
        if file == 0 && name == "main" {
            name.to_string()
        } else {
            format!("${}${}", self.files[file].module, name)
        }
    }

    fn lookup(&self, file: usize, name: &str) -> Seen {
        if name.starts_with('$') || BUILTINS.contains(&name) {
            return Seen::Unknown;
        }
        let Some(defs) = self.defs.get(name) else { return Seen::Unknown };
        if let Some(d) = defs.iter().find(|d| d.file == file) {
            return Seen::Visible(if d.public { name.to_string() } else { self.private_name(file, name) });
        }
        if let Some(d) = defs.iter().find(|d| d.public) {
            return if self.uses[file].contains(&d.file) { Seen::Visible(name.to_string()) } else { Seen::NotUsed(d.file) };
        }
        Seen::Private(defs[0].file)
    }

    /// Global ad başvurusu: görünmüyorsa adıyla teşhis.
    fn global(&self, file: usize, name: &str, span: Span) -> Result<String, Diagnostic> {
        match self.lookup(file, name) {
            Seen::Visible(n) => Ok(n),
            Seen::NotUsed(m) => Err(diag::name_not_used(name, &self.files[m].module, span)),
            Seen::Private(m) => Err(diag::name_private(name, &self.files[m].module, span)),
            Seen::Unknown => Ok(name.to_string()),
        }
    }

    /// Yerel ad (parametre, `let`): bu dosyanın özel adıyla aynıysa onunla aynı iç adı alır
    /// (`lower` çakışmayı E0008 ile yakalar, tek dosyadaki gibi); görünmeyen bir `pub` adla
    /// aynıysa ondan ayrılır.
    fn local(&self, file: usize, name: &str) -> String {
        match self.lookup(file, name) {
            Seen::Visible(n) => n,
            Seen::NotUsed(_) => self.private_name(file, name),
            Seen::Private(_) | Seen::Unknown => name.to_string(),
        }
    }
}

/// Bir fonksiyon gövdesinin yerel adları: parametreler ve her `let`/`let ad[N]`.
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

/// Bir dosyanın gövdelerindeki adları birleşik programın adlarına çevirir.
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
            Stmt::Let { name, value, span, .. } => {
                if let Some(v) = value {
                    self.expr(v)?;
                }
                self.name(name, *span)
            }
            Stmt::LetBuf { name, span, .. } => self.name(name, *span),
            Stmt::Assign { name, value, span } => {
                self.expr(value)?;
                self.name(name, *span)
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
            // Etiketler ayrı, fonksiyon kapsamlı ad alanıdır; `raw` adı yoktur.
            Stmt::Label { .. } | Stmt::Goto { .. } | Stmt::Raw { .. } => Ok(()),
        }
    }

    fn exprs(&self, es: &mut [Expr]) -> Result<(), Diagnostic> {
        es.iter_mut().try_for_each(|e| self.expr(e))
    }

    fn expr(&self, e: &mut Expr) -> Result<(), Diagnostic> {
        match e {
            Expr::Int(..) | Expr::Str(..) => Ok(()),
            Expr::Name(name, span) | Expr::AddrOf(name, span) => self.name(name, *span),
            // Çağrılan her zaman global bir addır (yereller çağrılamaz).
            Expr::Call { name, args, span } => {
                self.exprs(args)?;
                *name = self.m.global(self.file, name, *span)?;
                Ok(())
            }
            Expr::Unary { expr, .. } => self.expr(expr),
            Expr::Binary { lhs, rhs, .. } => {
                self.expr(lhs)?;
                self.expr(rhs)
            }
            Expr::AddrOfPlace { place, .. } => self.expr(place),
            Expr::QualCall { args, .. } => self.exprs(args),
            // Alan adı bir yapının alanıdır, global ad değildir.
            Expr::Field { base, .. } => self.expr(base),
            Expr::Index { base, index, .. } => {
                self.expr(base)?;
                self.expr(index)
            }
            Expr::Cast { expr, .. } => self.expr(expr),
        }
    }

    /// Bildirim biçimlerindeki ifadeler ve bloklar; `Form::Name` kontratın anlamlandırdığı
    /// bir addır (yapı ya da alan adı), dokunulmaz.
    fn form(&self, f: &mut Form) -> Result<(), Diagnostic> {
        match f {
            Form::Int(..) | Form::Name(..) | Form::Type(..) => Ok(()),
            Form::Expr(e) => self.expr(e),
            Form::List(v, _) => v.iter_mut().try_for_each(|f| self.form(f)),
            Form::Block(b, _) => self.stmts(b),
        }
    }
}

/// Dosyaların `@katman`'larından en yükseğinin adı; bilinmeyen katman E0012.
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

/// Birleştirilmiş kaynaklar: program, `Span.file` indeksli yol tablosu ve `uncle check`'in
/// göstereceği modül çözümleri.
pub struct Sources {
    pub program: Program,
    pub paths: Vec<PathBuf>,
    /// `use` ile ulaşılan ve kütüphaneden gelen ya da bir kütüphane dosyasını ezen her modül:
    /// yol ve seçilen dosya, yola göre sıralı.
    pub modules: Vec<(String, PathBuf)>,
}

/// Projenin kaynaklarını bulur, ayrıştırır ve birleştirir.
///
/// - `test_file` yoksa giriş `src/<entry_module>.erkin` (dosya 0), ötekiler bütün `src/`
///   modülleri yola göre.
/// - `test_file` varsa giriş o dosyadır (dosya 0); `src/` modülleri yola göre ardından gelir
///   ama yalnız `use` ile (geçişli) ulaşılanlar derlemeye girer. `src/<entry_module>.erkin`
///   `use` edilirse `main`'i atlanır.
/// - Projede bulunmayan `use` yolu `lib` kademelerinde aranır; bulunan dosya ulaşıldığı sırayla
///   tablonun sonuna eklenir.
///
/// Dönen yol tablosunun indeksi `Span.file`'dır. Tek dosyada program olduğu gibi döner
/// (`files` boş, hiçbir ad değişmez). Teşhis, ait olduğu dosyanın yoluyla döner.
pub fn load_project_sources(
    root: &Path,
    entry_module: &str,
    test_file: Option<&Path>,
    lib: &LibPaths,
    host: &dyn FormHost,
) -> Result<Sources, Failure> {
    let src_dir = root.join("src");
    let modules = discover(&src_dir)?;
    let src_path = |m: &str| src_dir.join(format!("{m}.erkin"));
    let local = |m: &String| Source { module: m.clone(), path: src_path(m), external: false };
    let mut files: Vec<Source> = Vec::new();
    match test_file {
        None => {
            files.push(local(&entry_module.to_string()));
            files.extend(modules.iter().filter(|m| *m != entry_module).map(local));
        }
        Some(t) => {
            let stem = t.file_stem().and_then(|s| s.to_str()).unwrap_or("test");
            files.push(Source { module: format!("tests:{stem}"), path: t.to_path_buf(), external: false });
            files.extend(modules.iter().map(local));
        }
    }
    // Test dosyasının anahtarı (`tests:<ad>`) `:` taşıdığından hiçbir `use` yolu onu bulmaz.
    let mut index: HashMap<String, usize> = files.iter().enumerate().map(|(i, s)| (s.module.clone(), i)).collect();

    // Ayrıştırma: giriş dosyasından başlayıp `use` ile ulaşılanlar (derleme modunda hepsi).
    let mut progs: Vec<Option<Program>> = vec![None; files.len()];
    let mut uses: Vec<HashSet<usize>> = vec![HashSet::new(); files.len()];
    let mut queue: Vec<usize> = if test_file.is_some() { vec![0] } else { (0..files.len()).collect() };
    // `use` ile ulaşılan modüller (test dosyası hariç).
    let mut reached: HashSet<usize> = HashSet::new();
    while let Some(i) = queue.pop() {
        if progs[i].is_some() {
            continue;
        }
        let path = files[i].path.clone();
        let fail = |d| (path.clone(), d);
        let text = fs::read_to_string(&path).map_err(|e| fail(diag::io(&path.display().to_string(), e)))?;
        let prog = parse_with_file(&text, host, i as u32).map_err(fail)?;
        for (m, span) in &prog.uses {
            // Test dosyasının iç adı `tests:<ad>` olduğundan `use <ad>` onu değil `src/<ad>`'ı gösterir.
            if *m == files[i].module {
                return Err(fail(diag::use_self(m, *span)));
            }
            let j = match index.get(m) {
                Some(&j) => j,
                None => {
                    // Projede yok: kütüphane kademeleri, sırayla.
                    let Some(found) = lib.find(m) else {
                        let mut searched = vec![format!("src/{m}.erkin")];
                        searched.extend(lib.candidates(m).iter().map(|p| p.display().to_string()));
                        return Err(fail(diag::use_missing_file(m, &searched, *span)));
                    };
                    files.push(Source { module: m.clone(), path: found, external: true });
                    progs.push(None);
                    uses.push(HashSet::new());
                    index.insert(m.clone(), files.len() - 1);
                    files.len() - 1
                }
            };
            uses[i].insert(j);
            reached.insert(j);
            queue.push(j);
        }
        progs[i] = Some(prog);
    }
    // `uncle check`'in göstereceği çözümler: kütüphaneden gelenler ve kütüphanedekini ezenler.
    let resolved: BTreeMap<String, PathBuf> = reached
        .iter()
        .map(|&j| &files[j])
        .filter(|f| f.external || lib.find(&f.module).is_some())
        .map(|f| (f.module.clone(), f.path.clone()))
        .collect();
    let resolved: Vec<(String, PathBuf)> = resolved.into_iter().collect();

    // `main` yalnız giriş dosyasında (`pub main`'i ayrıştırıcı reddeder). Test modunda
    // `src/<giriş>.erkin`'in `main`'i derlemeye girmez.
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
        // Tek dosya: hiçbir ad değişmez, dosya tablosu boş kalır.
        let program = progs[0].take().expect("giriş dosyası ayrıştırıldı");
        return Ok(Sources { program, paths: files.into_iter().map(|s| s.path).collect(), modules: resolved });
    }

    // Ad tablosu. Aynı dosyada iki tanım `lower`'ın sırasıyla (önce static'ler) E0008;
    // iki dosyada aynı `pub` ad E0060.
    let mut defs: HashMap<String, Vec<Def>> = HashMap::new();
    let mut public: HashMap<String, Def> = HashMap::new();
    for &i in &included {
        let prog = progs[i].as_ref().expect("dahil edilen dosya ayrıştırıldı");
        let fail = |d| (files[i].path.clone(), d);
        let tops = prog.statics.iter().map(|s| (&s.name, s.public, s.span)).chain(prog.functions.iter().map(|f| (&f.name, f.public, f.span)));
        for (name, is_pub, span) in tops {
            let list = defs.entry(name.clone()).or_default();
            if list.iter().any(|d| d.file == i) || BUILTINS.contains(&name.as_str()) {
                return Err(fail(diag::duplicate_name(name, span)));
            }
            let def = Def { file: i, public: is_pub, span };
            list.push(def);
            if is_pub {
                if let Some(other) = public.get(name) {
                    let op = &files[other.file].path;
                    let shown = op.strip_prefix(root).unwrap_or(op).display().to_string();
                    return Err(fail(diag::pub_duplicate(name, span, &shown, other.span)));
                }
                public.insert(name.clone(), def);
            }
        }
    }
    let merger = Merger { files: &files, defs, uses };

    // Belirsizlik: dosyanın özel adı, `use` ettiği dosyanın `pub` adıyla aynı.
    for &i in &included {
        let prog = progs[i].as_ref().expect("dahil edilen dosya ayrıştırıldı");
        let tops = prog.statics.iter().map(|s| (&s.name, s.public, s.span)).chain(prog.functions.iter().map(|f| (&f.name, f.public, f.span)));
        for (name, is_pub, span) in tops {
            if is_pub {
                continue;
            }
            if let Some(p) = public.get(name).filter(|p| merger.uses[i].contains(&p.file)) {
                return Err((files[i].path.clone(), diag::ambiguous_name(name, &files[p.file].module, span)));
            }
        }
    }

    // Yeniden adlandırma ve birleştirme.
    let mut out = Program {
        layers: Vec::new(),
        statics: Vec::new(),
        functions: Vec::new(),
        decls: Vec::new(),
        expansions: Vec::new(),
        uses: Vec::new(),
        files: Vec::new(),
    };
    let mut infos = Vec::new();
    for (i, src) in files.iter().enumerate() {
        let fail = |d| (src.path.clone(), d);
        // Proje dosyası köke göreli (`src/a/b.erkin`), kütüphane dosyası mutlak yoluyla.
        let shown = if src.external { src.path.display().to_string() } else { src.path.strip_prefix(root).unwrap_or(&src.path).display().to_string() };
        let Some(mut prog) = progs[i].take() else {
            infos.push(FileInfo { module: src.module.clone(), path: shown, layer: None });
            continue;
        };
        infos.push(FileInfo { module: src.module.clone(), path: shown, layer: file_layer(&prog).map_err(fail)? });
        for s in &mut prog.statics {
            if !s.public {
                s.name = merger.private_name(i, &s.name);
            }
            let r = Renamer { m: &merger, file: i, locals: HashSet::new() };
            match &mut s.init_expr {
                Some(StaticInit::Scalar(e)) => r.expr(e).map_err(fail)?,
                Some(StaticInit::List(es, _)) => r.exprs(es).map_err(fail)?,
                None => {}
            }
        }
        for f in &mut prog.functions {
            let mut locals: HashSet<String> = f.params.iter().cloned().collect();
            collect_locals(&f.body, &mut locals);
            let r = Renamer { m: &merger, file: i, locals };
            for p in &mut f.params {
                *p = merger.local(i, p);
            }
            r.stmts(&mut f.body).map_err(fail)?;
            if !f.public {
                f.name = merger.private_name(i, &f.name);
            }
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
    }
    out.files = infos;
    Ok(Sources { program: out, paths: files.into_iter().map(|s| s.path).collect(), modules: resolved })
}

/// Teşhis metnindeki iç önekleri (`$<modül>$`) siler: kullanıcı kendi yazdığı adı görür.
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
        assert!(is_ident("ozet") && is_ident("_a1") && is_ident("A_b"));
        assert!(!is_ident("") && !is_ident("1a") && !is_ident("kötü") && !is_ident("a-b") && !is_ident("a.b"));
    }
}
