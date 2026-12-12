//! Kontrat yükleme: arama sırası, `extends`/`base` zinciri, `uses` sırası ve kelime tablosu.

use crate::contract::{ContractSet, LibRef, LoadedContract};
use erkin_core::config::ContractRef;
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

/// Kontrat arama kademeleri. Her alan, `<ad>.erkin` dosyalarını **doğrudan** içeren dizindir.
#[derive(Debug, Clone)]
pub struct SearchPaths {
    /// `<proje>/src/contracts`
    pub project_src: PathBuf,
    /// `$ERKIN_HOME/contracts` (yoksa `~/.erkin/contracts`)
    pub user: Option<PathBuf>,
    /// `$UNCLE_CONTRACTS_DIR` (yoksa `<uncle dizini>/contracts`)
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

    /// Ortama dokunmayan saf kurucu: `from_env` değerleri okuyup buraya verir.
    ///
    /// Kullanıcı kademesi: `erkin_home` varsa `<erkin_home>/contracts`, yoksa
    /// `<home>/.erkin/contracts`. Kurulum: `install` olduğu gibi, yoksa `<exe_dir>/contracts`.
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

/// Bir kontratı okurken kullanılacak host'u üretir; `deps` o ana kadar yüklenmiş bütün kontratlardır.
pub trait HostFactory {
    fn host_for(&mut self, deps: &ContractSet) -> Box<dyn FormHost + '_>;
}

/// Her zaman `NoForms` veren fabrika.
pub struct NoFormsFactory;

impl HostFactory for NoFormsFactory {
    fn host_for(&mut self, _deps: &ContractSet) -> Box<dyn FormHost + '_> {
        Box::new(NoForms)
    }
}

type Err = (PathBuf, Diagnostic);

/// Çekirdek kelimeleri; bir kontrat bunları sahiplenemez (yerleşik adlar da dahil).
const CORE_WORDS: [&str; 16] = [
    "fn", "let", "return", "if", "else", "label", "goto", "static", "raw", "clobbers", "as", "use", "pub", "const", "break", "continue",
];

fn is_core_word(w: &str) -> bool {
    CORE_WORDS.contains(&w) || BUILTINS.contains(&w)
}

/// Bir kontrat dosyasının (alttaki halkalar dahil) yüklenmiş hali.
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
    /// Şu an yüklenmekte olan dosyalar (döngü tespiti için): `(ad, yol)`.
    stack: Vec<(String, PathBuf)>,
}

/// Dosyanın `uses` listesini ve bildirilen adını, ayrıştırmadan önce sözcüklerden okur
/// (kontratın kendi kodu `uses` ile gelen kelimeleri kullanabilir; host onlarsız kurulamaz).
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

    /// `from` kademesinden başlayarak `<ad>.erkin` arar. `skip`: bu dosya sonuç sayılmaz.
    /// Bulunamazsa aranan yollar döner.
    fn find(&self, name: &str, from: usize, skip: Option<&Path>) -> Result<(usize, PathBuf), Vec<String>> {
        let mut searched = Vec::new();
        for (lvl, dir) in self.levels().into_iter().enumerate().skip(from) {
            let Some(dir) = dir else { continue };
            let p = dir.join(format!("{name}.erkin"));
            searched.push(p.display().to_string());
            if p.is_file() && skip.map_or(true, |s| s != p) {
                return Ok((lvl, p));
            }
        }
        Err(searched)
    }

    fn config_path(&self) -> PathBuf {
        self.root.join("src").join("config.erkin")
    }

    /// `origin`: başvurunun yazıldığı dosya (çözülemezse teşhis onu gösterir); `None` config.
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

    /// Dosyayı yükler ve kümeye ekler; zaten yüklüyse indeksini döndürür.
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
            // `lower_contract` ikisinin birden eksikliğini E0045 ile reddeder; biri `None` olabilir.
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
        let src = fs::read_to_string(path).map_err(|e| fail(diag::io(&path.display().to_string(), e)))?;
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

        let host = self.f.host_for(&self.set);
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
                        // Kendi adı: bir alt kademeden başla (yolla yüklenmişse kademe bilinmez; kendisi atlanır).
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
        // `provides` ve `libs` `extends` ile kalıtılır; üstteki halka ekler (tekrarsız).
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

/// Config'teki başvuruları yükler. Hata yolu, teşhisin ait olduğu kontrat dosyasıdır
/// (config'teki başvuru çözülemezse `src/config.erkin`).
pub fn load_contracts(
    refs: &[ContractRef],
    paths: &SearchPaths,
    project_root: &Path,
    f: &mut dyn HostFactory,
) -> Result<ContractSet, (PathBuf, Diagnostic)> {
    let refs: Vec<(ContractRef, Option<PathBuf>)> = refs.iter().map(|r| (r.clone(), None)).collect();
    load_contracts_from(&refs, paths, project_root, f)
}

/// `load_contracts` gibi; her başvuru yazıldığı dosyayla gelir (`None` config). Profilden gelen
/// başvurular çözülemezse teşhis profil dosyasını gösterir (B2).
pub fn load_contracts_from(
    refs: &[(ContractRef, Option<PathBuf>)],
    paths: &SearchPaths,
    project_root: &Path,
    f: &mut dyn HostFactory,
) -> Result<ContractSet, (PathBuf, Diagnostic)> {
    let mut l = Loader { paths, root: project_root, f, set: ContractSet::default(), stack: Vec::new() };
    for (r, origin) in refs {
        l.load_ref(r, origin.as_deref())?;
    }
    Ok(l.set)
}

/// B2: profil arama kademeleri; kontratlarınkiyle aynı düzen, `contracts` yerine `profiles`.
#[derive(Debug, Clone)]
pub struct ProfilePaths {
    /// `<proje>/src/profiles`
    pub project_src: PathBuf,
    /// `$ERKIN_HOME/profiles` (yoksa `~/.erkin/profiles`)
    pub user: Option<PathBuf>,
    /// `$UNCLE_PROFILES_DIR` (yoksa `<uncle dizini>/profiles`)
    pub install: Option<PathBuf>,
}

impl ProfilePaths {
    pub fn from_env(project_src: &Path, exe_dir: Option<&Path>) -> ProfilePaths {
        let var = |k: &str| std::env::var_os(k);
        ProfilePaths::from_values(project_src, exe_dir, var("ERKIN_HOME"), var("HOME").or_else(|| var("USERPROFILE")), var("UNCLE_PROFILES_DIR"))
    }

    /// Ortama dokunmayan saf kurucu (bkz. `SearchPaths::from_values`).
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
        ProfilePaths { project_src: project_src.join("profiles"), user, install }
    }
}

/// Profili kademelerde arar ve ayrıştırır. Bulunamazsa E0075 (aranan yollar mesajda, konum
/// `span`: config'teki değer ya da `with` için `None`; yol `None`); sözdizimi ya da ad
/// uyuşmazlığı E0075, profil dosyasının yoluyla.
pub fn load_profile(name: &str, paths: &ProfilePaths, span: Option<Span>) -> Result<(PathBuf, ProfileFile), (Option<PathBuf>, Diagnostic)> {
    let mut searched = Vec::new();
    let levels = [Some(&paths.project_src), paths.user.as_ref(), paths.install.as_ref()];
    let found = levels.into_iter().flatten().map(|d| d.join(format!("{name}.erkin"))).find(|p| {
        searched.push(p.display().to_string());
        p.is_file()
    });
    let Some(path) = found else {
        return Err((None, diag::profile_not_found(name, &searched, span)));
    };
    let fail = |d| (Some(path.clone()), d);
    let src = fs::read_to_string(&path).map_err(|e| fail(diag::io(&path.display().to_string(), e)))?;
    let prof = parse_profile(&src).map_err(fail)?;
    if prof.name != name {
        return Err(fail(diag::profile_name_mismatch(&format!("{name}.erkin"), name, &prof.name, prof.name_span)));
    }
    Ok((path, prof))
}

/// Profilin `forbid` listesindeki bir yeteneği sağlayan ilk kontrat (yüklenme sırasıyla;
/// `uses` ile gelenler dahil): `(kontrat, yetenek)`.
pub fn forbidden(set: &ContractSet, forbid: &[(String, Span)]) -> Option<(String, String)> {
    set.contracts.iter().find_map(|c| {
        forbid.iter().find(|(cap, _)| c.provides.contains(cap)).map(|(cap, _)| (c.name.clone(), cap.clone()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use erkin_core::ir::Inst;
    use erkin_syntax::span::Span;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static SAYAC: AtomicUsize = AtomicUsize::new(0);

    fn temp_dir() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "erkin_load_{}_{}",
            std::process::id(),
            SAYAC.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Üç kademeli düzen: `<kök>/{proje,kullanici,kurulum}`.
    struct Duzen {
        kok: PathBuf,
        paths: SearchPaths,
    }

    fn duzen() -> Duzen {
        let kok = temp_dir();
        let paths = SearchPaths {
            project_src: kok.join("proje"),
            user: Some(kok.join("kullanici")),
            install: Some(kok.join("kurulum")),
        };
        for d in [&paths.project_src, paths.user.as_ref().unwrap(), paths.install.as_ref().unwrap()] {
            fs::create_dir_all(d).unwrap();
        }
        Duzen { kok, paths }
    }

    impl Duzen {
        fn yaz(&self, kademe: &str, ad: &str, src: &str) -> PathBuf {
            let p = self.kok.join(kademe).join(format!("{ad}.erkin"));
            fs::write(&p, src).unwrap();
            p
        }

        fn yukle(&self, refs: &[ContractRef]) -> Result<ContractSet, (PathBuf, Diagnostic)> {
            load_contracts(refs, &self.paths, &self.kok, &mut NoFormsFactory)
        }
    }

    fn ad(n: &str) -> ContractRef {
        ContractRef::Name(n.to_string(), Span::new(1, 1))
    }

    fn duz(ad: &str, kw: &str) -> String {
        format!("contract {ad} {{ keywords [{kw}] parse(c) {{ return c }} lower(f) {{ return f }} }}")
    }

    fn hata(r: Result<ContractSet, (PathBuf, Diagnostic)>) -> (PathBuf, Diagnostic) {
        r.expect_err("hata bekleniyordu")
    }

    #[test]
    fn arama_sirasi_proje_once() {
        let d = duzen();
        let p = d.yaz("proje", "while", &duz("while", "while"));
        d.yaz("kullanici", "while", &duz("while", "while"));
        d.yaz("kurulum", "while", &duz("while", "while"));
        let s = d.yukle(&[ad("while")]).unwrap();
        assert_eq!(s.contracts[0].chain, vec![p], "proje dosyası kazanmalı, zincir tek halka");
    }

    #[test]
    fn arama_kullanici_sonra_kurulum() {
        let d = duzen();
        let u = d.yaz("kullanici", "while", &duz("while", "while"));
        d.yaz("kurulum", "while", &duz("while", "while"));
        let s = d.yukle(&[ad("while")]).unwrap();
        assert_eq!(s.contracts[0].chain, vec![u]);
        let d2 = duzen();
        let k = d2.yaz("kurulum", "while", &duz("while", "while"));
        assert_eq!(d2.yukle(&[ad("while")]).unwrap().contracts[0].chain, vec![k]);
    }

    #[test]
    fn bulunamadi_yollari_listeler() {
        let d = duzen();
        let (_, e) = hata(d.yukle(&[ad("yok")]));
        assert_eq!(e.code, "E0046");
        for k in ["proje", "kullanici", "kurulum"] {
            assert!(e.message.contains(&format!("{k}/yok.erkin")), "{k} yolu mesajda olmalı: {}", e.message);
        }
    }

    #[test]
    fn extends_bir_alt_kademe() {
        let d = duzen();
        let ext = "contract while extends while { lower(f) { return base.lower(f) } }";
        let p = d.yaz("proje", "while", ext);
        let u = d.yaz("kullanici", "while", ext);
        let k = d.yaz("kurulum", "while", &duz("while", "while"));
        let s = d.yukle(&[ad("while")]).unwrap();
        assert_eq!(s.contracts[0].chain, vec![p, u, k]);
        assert_eq!(s.contracts[0].keywords, vec!["while".to_string()], "kelimeler kalıtılır");
        assert!(s.contracts[0].parse_hook.is_some());
    }

    #[test]
    fn extends_hedef_yok() {
        let d = duzen();
        let p = d.yaz("proje", "while", "contract while extends while { lower(f) { return f } }");
        let (yol, e) = hata(d.yukle(&[ad("while")]));
        assert_eq!(e.code, "E0047");
        assert_eq!(yol, p);
    }

    #[test]
    fn extends_baska_ad_normal_arama() {
        let d = duzen();
        d.yaz("kurulum", "taban", &duz("taban", "t"));
        d.yaz("proje", "yeni", "contract yeni extends taban { keywords [y] lower(f) { return base.lower(f) } }");
        let s = d.yukle(&[ad("yeni")]).unwrap();
        assert_eq!(s.contracts[0].chain.len(), 2);
        assert_eq!(s.contracts[0].keywords, vec!["t".to_string(), "y".to_string()]);
        assert!(s.keywords.contains_key("t") && s.keywords.contains_key("y"));
    }

    #[test]
    fn kanca_kalitimi() {
        let d = duzen();
        d.yaz("kurulum", "while", &duz("while", "while"));
        d.yaz("proje", "while", "contract while extends while { lower(f) { return 1 } }");
        let s = d.yukle(&[ad("while")]).unwrap();
        assert!(s.contracts[0].parse_hook.is_some(), "parse alttakinden gelmeli");
    }

    #[test]
    fn base_lower_cagrisi() {
        let d = duzen();
        d.yaz("kurulum", "while", &duz("while", "while"));
        d.yaz("proje", "while", "contract while extends while { lower(f) { return base.lower(f) } }");
        let c = &d.yukle(&[ad("while")]).unwrap().contracts[0];
        let bid = c.module.functions.iter().position(|f| f.name == "base$lower").unwrap();
        assert!(c.module.functions[c.lower_hook.unwrap()].body.contains(&Inst::Call { func: bid, args: 1 }));
    }

    #[test]
    fn lower_hic_yok() {
        let d = duzen();
        let p = d.yaz("proje", "a", "contract a { keywords [a] }");
        let (yol, e) = hata(d.yukle(&[ad("a")]));
        assert_eq!(e.code, "E0045");
        assert_eq!(yol, p);
    }

    #[test]
    fn yuklenen_program_kancasi() {
        let d = duzen();
        d.yaz("proje", "types", "contract types { program(p) { return 0 } }");
        let s = d.yukle(&[ad("types")]).unwrap();
        let c = &s.contracts[0];
        let id = c.program_hook.expect("program kancası yüklenmeli");
        assert_eq!(c.module.functions[id].name, "program");
        assert!(c.lower_hook.is_none(), "lower yazılmadı; yükleyici hata vermemeli");
    }

    #[test]
    fn as_cekirdek_kelimesi() {
        let d = duzen();
        let p = d.yaz("proje", "a", &duz("a", "as"));
        let (yol, e) = hata(d.yukle(&[ad("a")]));
        assert_eq!((e.code, yol), ("E0043", p));
        assert!(is_core_word("as"));
    }

    #[test]
    fn kontratta_tampon() {
        use crate::vm::{MetaHost, Memory, Vm};
        use erkin_core::ir::MetaFn;
        struct Bos;
        impl MetaHost for Bos {
            fn call(&mut self, _: MetaFn, _: &[u64], _: &mut Memory) -> Result<u64, Diagnostic> {
                panic!("meta çağrısı beklenmiyordu")
            }
        }
        let d = duzen();
        d.yaz(
            "proje",
            "t",
            "contract t {
    program(p) { return tampon(p) }
    fn tampon(x) {
        let t[16]
        store8(t, x)
        store8(t + 15, 7)
        return load8(t) + load8(t + 15)
    }
}",
        );
        let c = d.yukle(&[ad("t")]).unwrap().contracts.remove(0);
        let mut vm = Vm::load(c.module, "t").unwrap();
        let r = vm.call(c.program_hook.unwrap(), &[5], &mut Bos).unwrap();
        assert_eq!(r, 12, "tampona yazılan baytlar geri okunmalı");
    }

    #[test]
    fn uses_sirasi_ve_exposed() {
        let d = duzen();
        d.yaz("proje", "while", &duz("while", "while"));
        d.yaz("proje", "for", "contract for { keywords [for] uses [while] lower(f) { return f } }");
        let s = d.yukle(&[ad("for")]).unwrap();
        let adlar: Vec<_> = s.contracts.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(adlar, ["while", "for"], "bağımlılık önce");
        assert_eq!(s.exposed, [false, true]);
        assert_eq!(s.keywords["while"], 0);
        assert_eq!(s.keywords["for"], 1);
        // config'te de listelenirse açığa çıkar, iki kez yüklenmez.
        let s = d.yukle(&[ad("for"), ad("while")]).unwrap();
        assert_eq!(s.contracts.len(), 2);
        assert_eq!(s.exposed, [true, true]);
    }

    #[test]
    fn uses_dongusu() {
        let d = duzen();
        d.yaz("proje", "a", "contract a { uses [b] lower(f) { return f } }");
        d.yaz("proje", "b", "contract b { uses [a] lower(f) { return f } }");
        let (_, e) = hata(d.yukle(&[ad("a")]));
        assert_eq!(e.code, "E0049");
        assert!(e.message.contains('a') && e.message.contains('b'));
    }

    #[test]
    fn kendini_kullanma() {
        let d = duzen();
        let p = d.yaz("proje", "a", "contract a { uses [a] lower(f) { return f } }");
        let (yol, e) = hata(d.yukle(&[ad("a")]));
        assert_eq!(e.code, "E0048");
        assert_eq!(yol, p);
    }

    #[test]
    fn uses_bulunamadi() {
        let d = duzen();
        let p = d.yaz("proje", "a", "contract a { uses [yok] lower(f) { return f } }");
        let (yol, e) = hata(d.yukle(&[ad("a")]));
        assert_eq!(e.code, "E0046");
        assert_eq!(yol, p, "teşhis `uses` yazan kontrata ait");
    }

    #[test]
    fn cekirdek_kelime_sahiplenilemez() {
        let d = duzen();
        // Yerleşik adlar yükleyiciye ulaşır ve E0043 alır.
        for w in ["syscall", "len", "load8", "argv"] {
            let p = d.yaz("proje", "b", &duz("b", w));
            let (yol, e) = hata(d.yukle(&[ad("b")]));
            assert_eq!((e.code, yol), ("E0043", p), "{w}");
        }
        // Çekirdek anahtar kelimeleri de `keywords` listesinde okunur ve E0043 alır.
        for w in ["if", "let", "fn", "clobbers"] {
            let p = d.yaz("proje", "a", &duz("a", w));
            let (yol, e) = hata(d.yukle(&[ad("a")]));
            assert_eq!((e.code, yol), ("E0043", p), "{w}");
        }
        assert!(is_core_word("if") && is_core_word("clobbers") && is_core_word("slt"));
        assert!(!is_core_word("while"));
    }

    #[test]
    fn kelime_iki_kontratta() {
        let d = duzen();
        d.yaz("proje", "a", &duz("a", "x"));
        d.yaz("proje", "b", &duz("b", "x"));
        let (_, e) = hata(d.yukle(&[ad("a"), ad("b")]));
        assert_eq!(e.code, "E0044");
        assert!(e.message.contains("`a`") && e.message.contains("`b`"), "{}", e.message);
    }

    #[test]
    fn yol_ile_kontrat() {
        let d = duzen();
        fs::create_dir_all(d.kok.join("vendor")).unwrap();
        let p = d.kok.join("vendor/x.erkin");
        fs::write(&p, duz("x", "x")).unwrap();
        // Arama yolunda `x` yok; yol doğrudan kullanılır.
        let r = ContractRef::Path("vendor/x.erkin".into(), Span::new(1, 1));
        let s = d.yukle(&[r]).unwrap();
        assert_eq!(s.contracts[0].chain, vec![p]);
        let yok = ContractRef::Path("vendor/yok.erkin".into(), Span::new(1, 1));
        assert_eq!(hata(d.yukle(&[yok])).1.code, "E0046");
    }

    #[test]
    fn kontrat_adi_dosya_adiyla_ayni() {
        let d = duzen();
        // `foo.erkin` içinde `contract bar`: ad başvurusunda E0051.
        let p = d.yaz("proje", "foo", &duz("bar", "bar"));
        let (yol, e) = hata(d.yukle(&[ad("foo")]));
        assert_eq!(e.code, "E0051", "{}", e.message);
        assert_eq!(yol, p, "hata kontrat dosyasının yoluyla gelmeli");
        assert!(e.message.contains("`foo`") && e.message.contains("`bar`"), "{}", e.message);
        // `uses` ile ad başvurusu da aynı kurala tabidir.
        d.yaz("proje", "a", "contract a { uses [foo] keywords [a] lower(f) { return f } }");
        assert_eq!(hata(d.yukle(&[ad("a")])).1.code, "E0051");
        // Yol başvurusunda kural uygulanmaz.
        fs::create_dir_all(d.kok.join("vendor")).unwrap();
        fs::write(d.kok.join("vendor/foo.erkin"), duz("bar", "bar")).unwrap();
        let r = ContractRef::Path("vendor/foo.erkin".into(), Span::new(1, 1));
        assert_eq!(d.yukle(&[r]).unwrap().contracts[0].name, "bar");
    }

    #[test]
    fn provides_ve_libs_kalitilir() {
        let d = duzen();
        d.yaz("kurulum", "taban", "contract taban { keywords [t] provides [heap] libs [mem] lower(f) { return f } }");
        let p = d.yaz("proje", "yeni", "contract yeni extends taban { provides [net, heap] libs [a/b, mem] lower(f) { return base.lower(f) } }");
        let s = d.yukle(&[ad("yeni")]).unwrap();
        let c = &s.contracts[0];
        assert_eq!(c.provides, ["heap", "net"], "yetenekler eklenir, tekrar etmez");
        let libs: Vec<(&str, &Path)> = c.libs.iter().map(|l| (l.module.as_str(), l.file.as_path())).collect();
        assert_eq!(libs, [("mem", d.kok.join("kurulum/taban.erkin").as_path()), ("a/b", p.as_path())], "libs eklenir; konum yazan dosyanın");
        // `uses` ile gelen kontrat da kümede, kendi yetenekleriyle.
        d.yaz("proje", "k2", "contract k2 { keywords [k2] uses [yeni] lower(f) { return f } }");
        let s = d.yukle(&[ad("k2")]).unwrap();
        let forbid = [("net".to_string(), Span::new(1, 1))];
        assert_eq!(forbidden(&s, &forbid), Some(("yeni".to_string(), "net".to_string())), "zincirdeki yetenek bulunmalı");
        assert_eq!(forbidden(&s, &[("disk".to_string(), Span::new(1, 1))]), None);
    }

    #[test]
    fn profil_kademeleri_ve_yukleme() {
        let sp = ProfilePaths::from_values(Path::new("/p/src"), Some(Path::new("/bin")), None, Some("/home/u".into()), None);
        assert_eq!(sp.project_src, Path::new("/p/src/profiles"));
        assert_eq!(sp.user, Some(PathBuf::from("/home/u/.erkin/profiles")));
        assert_eq!(sp.install, Some(PathBuf::from("/bin/profiles")));
        let sp = ProfilePaths::from_values(Path::new("/p/src"), None, Some("/h".into()), None, Some("/k".into()));
        assert_eq!((sp.user, sp.install), (Some(PathBuf::from("/h/profiles")), Some(PathBuf::from("/k"))), "ERKIN_HOME ve UNCLE_PROFILES_DIR");

        let kok = temp_dir();
        let paths = ProfilePaths { project_src: kok.join("a"), user: Some(kok.join("b")), install: Some(kok.join("c")) };
        for k in ["a", "b", "c"] {
            fs::create_dir_all(kok.join(k)).unwrap();
        }
        fs::write(kok.join("c/web.erkin"), "profile web { contracts [while] }").unwrap();
        fs::write(kok.join("b/web.erkin"), "profile web { forbid [heap] }").unwrap();
        let (yol, p) = load_profile("web", &paths, None).unwrap();
        assert_eq!(yol, kok.join("b/web.erkin"), "kullanıcı kademesi kurulumdan önce");
        assert_eq!(p.forbid.len(), 1);
        let (yol, e) = load_profile("yok", &paths, Some(Span::new(3, 11))).unwrap_err();
        assert_eq!((yol, e.code, e.span), (None, "E0075", Some(Span::new(3, 11))));
        for k in ["a", "b", "c"] {
            assert!(e.message.contains(&format!("{k}/yok.erkin")), "{k} yolu mesajda olmalı: {}", e.message);
        }
        fs::write(kok.join("a/ad.erkin"), "profile baska {}").unwrap();
        let (yol, e) = load_profile("ad", &paths, None).unwrap_err();
        assert_eq!((yol, e.code), (Some(kok.join("a/ad.erkin")), "E0075"), "ad ≠ dosya adı E0075");
    }

    #[test]
    fn from_values_kademeleri_kurar() {
        let sp = SearchPaths::from_values(
            Path::new("/p/src"),
            Some(Path::new("/bin")),
            Some("/h".into()),
            Some("/home/u".into()),
            None,
        );
        assert_eq!(sp.project_src, Path::new("/p/src/contracts"));
        assert_eq!(sp.user, Some(PathBuf::from("/h/contracts")), "ERKIN_HOME önce");
        assert_eq!(sp.install, Some(PathBuf::from("/bin/contracts")));
        let sp = SearchPaths::from_values(Path::new("/p/src"), None, None, Some("/home/u".into()), Some("/k".into()));
        assert_eq!(sp.user, Some(PathBuf::from("/home/u/.erkin/contracts")));
        assert_eq!(sp.install, Some(PathBuf::from("/k")), "UNCLE_CONTRACTS_DIR olduğu gibi");
        let sp = SearchPaths::from_values(Path::new("/p/src"), None, None, None, None);
        assert_eq!((sp.user, sp.install), (None, None));
    }
}
