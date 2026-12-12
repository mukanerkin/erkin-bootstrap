//! Genişletici: `FormHost`'u kontratları meta-VM'de koşturarak uygular.

use crate::contract::{ContractSet, LoadedContract};
use crate::host::Host;
use crate::vm::Vm;
use erkin_syntax::ast::{Decl, Form, Stmt};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::parser::{Cursor, FormHost};
use erkin_syntax::span::Span;
use std::cell::{Cell, RefCell};

pub struct Expander<'c> {
    set: &'c ContractSet,
    only_exposed: bool,
    /// Kontrat başına idleki VM'ler. Bir kanca sürerken VM havuzdan **çıkarılır**; iç içe
    /// genişletme aynı kontratı yeniden isterse havuz boştur ve yeni bir VM yüklenir.
    /// `RefCell` ödüncü yalnız `pop`/`push` anında açıktır, `vm.call`/`cur` sürerken kapalıdır.
    pool: RefCell<Vec<Vec<Vm>>>,
    /// `new_name`/`new_label` sayacı: genişletici boyunca artar, arena başına sıfırlanmaz.
    counter: Cell<u64>,
}

impl<'c> Expander<'c> {
    /// Her kontrat için `Vm::load` çalıştırır (E0041 taraması burada yapılır).
    pub fn new(set: &'c ContractSet, only_exposed: bool) -> Result<Expander<'c>, Diagnostic> {
        let mut pool = Vec::new();
        for c in &set.contracts {
            pool.push(vec![Vm::load(c.module.clone(), &c.name)?]);
        }
        Ok(Expander { set, only_exposed, pool: RefCell::new(pool), counter: Cell::new(0) })
    }

    fn owner(&self, word: &str) -> Option<usize> {
        let idx = *self.set.keywords.get(word)?;
        (!self.only_exposed || self.set.exposed.get(idx).copied().unwrap_or(false)).then_some(idx)
    }

    fn take_vm(&self, idx: usize, c: &LoadedContract) -> Result<Vm, Diagnostic> {
        let idle = self.pool.borrow_mut()[idx].pop();
        match idle {
            Some(vm) => Ok(vm),
            None => Vm::load(c.module.clone(), &c.name),
        }
    }

    fn run(&self, vm: &mut Vm, c: &LoadedContract, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
        // Biçim okunmadan reddedilir: `lower`'sız kontratın kelimesi deyim değildir.
        let Some(lower) = c.lower_hook else {
            return Err(diag::contract_no_lower_hook(&c.name, at));
        };
        let mut host = Host::new(&c.name, at, &self.counter, Some(cur));
        // Meta-VM hataları IR'da konum taşımaz; konumu kelimenin yeri yap.
        let konum = |mut e: Diagnostic| {
            e.span = e.span.or(Some(at));
            e
        };
        let form = match c.parse_hook {
            Some(f) => vm.call(f, &[host.cursor_handle()], &mut host).map_err(konum)?,
            None => host.default_form()?,
        };
        let block = vm.call(lower, &[form], &mut host).map_err(konum)?;
        host.take_block(block)
    }

    /// Üst seviye biçim: `parse` kancası zorunludur, dönen öğe `Form`'a çevrilir.
    fn run_decl(&self, vm: &mut Vm, c: &LoadedContract, word: &str, at: Span, cur: &mut Cursor) -> Result<Form, Diagnostic> {
        let Some(parse) = c.parse_hook else {
            return Err(diag::contract_no_parse_hook(&c.name, word, at));
        };
        let mut host = Host::new(&c.name, at, &self.counter, Some(cur));
        let konum = |mut e: Diagnostic| {
            e.span = e.span.or(Some(at));
            e
        };
        let form = vm.call(parse, &[host.cursor_handle()], &mut host).map_err(konum)?;
        host.take_form(form)
    }
}

impl FormHost for Expander<'_> {
    fn owns(&self, word: &str) -> Option<String> {
        self.owner(word).map(|i| self.set.contracts[i].name.clone())
    }

    fn expand(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic> {
        let Some(idx) = self.owner(word) else {
            return Err(diag::no_contract_for(word, at));
        };
        let c = &self.set.contracts[idx];
        let mut vm = self.take_vm(idx, c)?;
        let r = self.run(&mut vm, c, at, cur);
        self.pool.borrow_mut()[idx].push(vm);
        r
    }

    fn expand_decl(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Decl, Diagnostic> {
        let Some(idx) = self.owner(word) else {
            return Err(diag::no_contract_for(word, at));
        };
        let c = &self.set.contracts[idx];
        let mut vm = self.take_vm(idx, c)?;
        let r = self.run_decl(&mut vm, c, word, at, cur);
        self.pool.borrow_mut()[idx].push(vm);
        Ok(Decl { keyword: word.to_string(), contract: c.name.clone(), form: r?, public: false, span: at })
    }
}

/// `uses` için: o ana kadar yüklenmiş bağımlılıklardan, kapalı kontratlar dahil
/// (`only_exposed = false`) bir `Expander` üretir.
#[derive(Default)]
pub struct ExpanderFactory {
    /// Üretilen host'un ödünç aldığı bağımlılık kopyası.
    deps: ContractSet,
    /// Bağımlılık kontratı yüklenemediyse (ör. E0041) ilk hata. Host o durumda
    /// kelime tanımaz; hata ana yüklemede aynı kontrat için yeniden doğar.
    pub failed: Option<Diagnostic>,
}

impl crate::load::HostFactory for ExpanderFactory {
    fn host_for(&mut self, deps: &ContractSet) -> Box<dyn FormHost + '_> {
        self.deps = deps.clone();
        match Expander::new(&self.deps, false) {
            Ok(e) => Box::new(e),
            Err(d) => {
                self.failed.get_or_insert(d);
                Box::new(erkin_syntax::parser::NoForms)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::LoadedContract;
    use erkin_core::ir::{Function, Inst, MetaFn, Module};
    use erkin_syntax::ast::{BinOp, Expr};
    use erkin_syntax::parser::parse_with;
    use std::collections::{HashMap, HashSet};

    fn mc(f: MetaFn, args: Vec<Vec<Inst>>) -> Vec<Inst> {
        let mut v: Vec<Inst> = args.into_iter().flatten().collect();
        v.push(Inst::Meta { func: f, args: f.arity() });
        v
    }
    fn i(v: u64) -> Vec<Inst> {
        vec![Inst::PushInt(v)]
    }
    fn s(id: usize) -> Vec<Inst> {
        vec![Inst::PushStr(id)]
    }
    fn l(n: u32) -> Vec<Inst> {
        vec![Inst::LoadLocal(n)]
    }
    fn p0() -> Vec<Inst> {
        vec![Inst::LoadParam(0)]
    }
    /// `yerel[n] = ifade`
    fn st(n: u32, mut e: Vec<Inst>) -> Vec<Inst> {
        e.push(Inst::StoreLocal(n));
        e
    }
    /// ifadeyi çalıştırıp sonucu atar
    fn drop_(mut e: Vec<Inst>) -> Vec<Inst> {
        e.push(Inst::Drop);
        e
    }
    fn ret(mut e: Vec<Inst>) -> Vec<Inst> {
        e.push(Inst::Return);
        e
    }
    fn func(name: &str, locals: u32, body: Vec<Vec<Inst>>) -> Function {
        let body: Vec<Inst> = body.into_iter().flatten().collect();
        Function { name: name.into(), params: 1, locals, labels: 0, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }
    }
    fn push(b: u32, x: Vec<Inst>) -> Vec<Inst> {
        drop_(mc(MetaFn::BlockPush, vec![l(b), x]))
    }

    /// Varsayılan biçimli `while`: form = [koşul, gövde].
    fn while_contract() -> LoadedContract {
        let lower = func("lower", 5, vec![
            st(0, mc(MetaFn::ListGet, vec![p0(), i(0)])),
            st(1, mc(MetaFn::ListGet, vec![p0(), i(1)])),
            st(2, mc(MetaFn::NewLabel, vec![])),
            st(3, mc(MetaFn::NewLabel, vec![])),
            st(4, mc(MetaFn::Block, vec![])),
            push(4, mc(MetaFn::Label, vec![l(2)])),
            push(4, mc(MetaFn::IfNotGoto, vec![l(0), l(3)])),
            push(4, l(1)),
            push(4, mc(MetaFn::Goto, vec![l(2)])),
            push(4, mc(MetaFn::Label, vec![l(3)])),
            ret(l(4)),
        ]);
        LoadedContract {
            name: "while".into(),
            chain: vec![],
            module: Module { functions: vec![lower], strings: vec![], statics: vec![], main: 0, uses_args: false },
            parse_hook: None,
            lower_hook: Some(0),
            program_hook: None,
            keywords: vec!["while".into()],
            layers: vec![],
            provides: vec![],
            libs: vec![],
        }
    }

    /// `parse` kancalı `for i in a..b { .. }`.
    fn for_contract() -> LoadedContract {
        let parse = func("parse", 5, vec![
            st(0, mc(MetaFn::ParseIdent, vec![p0()])),
            drop_(mc(MetaFn::ExpectWord, vec![p0(), s(0)])),
            st(1, mc(MetaFn::ParseExpr, vec![p0()])),
            drop_(mc(MetaFn::ExpectSymbol, vec![p0(), s(1)])),
            st(2, mc(MetaFn::ParseExpr, vec![p0()])),
            st(3, mc(MetaFn::ParseBlock, vec![p0()])),
            st(4, mc(MetaFn::List, vec![])),
            drop_(mc(MetaFn::ListPush, vec![l(4), l(0)])),
            drop_(mc(MetaFn::ListPush, vec![l(4), l(1)])),
            drop_(mc(MetaFn::ListPush, vec![l(4), l(2)])),
            drop_(mc(MetaFn::ListPush, vec![l(4), l(3)])),
            ret(l(4)),
        ]);
        let lower = func("lower", 7, vec![
            st(0, mc(MetaFn::ListGet, vec![p0(), i(0)])),
            st(1, mc(MetaFn::ListGet, vec![p0(), i(1)])),
            st(2, mc(MetaFn::ListGet, vec![p0(), i(2)])),
            st(3, mc(MetaFn::ListGet, vec![p0(), i(3)])),
            st(4, mc(MetaFn::NewLabel, vec![])),
            st(5, mc(MetaFn::NewLabel, vec![])),
            st(6, mc(MetaFn::Block, vec![])),
            push(6, mc(MetaFn::Let, vec![l(0), l(1)])),
            push(6, mc(MetaFn::Label, vec![l(4)])),
            push(
                6,
                mc(MetaFn::IfNotGoto, vec![mc(MetaFn::Binary, vec![s(2), mc(MetaFn::Name, vec![l(0)]), l(2)]), l(5)]),
            ),
            push(6, l(3)),
            push(
                6,
                mc(MetaFn::Assign, vec![
                    l(0),
                    mc(MetaFn::Binary, vec![s(3), mc(MetaFn::Name, vec![l(0)]), mc(MetaFn::Int, vec![i(1)])]),
                ]),
            ),
            push(6, mc(MetaFn::Goto, vec![l(4)])),
            push(6, mc(MetaFn::Label, vec![l(5)])),
            ret(l(6)),
        ]);
        LoadedContract {
            name: "for".into(),
            chain: vec![],
            module: Module {
                functions: vec![parse, lower],
                strings: vec![b"in".to_vec(), b"..".to_vec(), b"<".to_vec(), b"+".to_vec()],
                statics: vec![],
                main: 0,
                uses_args: false,
            },
            parse_hook: Some(0),
            lower_hook: Some(1),
            program_hook: None,
            keywords: vec!["for".into()],
            layers: vec![],
            provides: vec![],
            libs: vec![],
        }
    }

    fn set_of(cs: Vec<LoadedContract>, exposed: Vec<bool>) -> ContractSet {
        let mut keywords = HashMap::new();
        for (idx, c) in cs.iter().enumerate() {
            for k in &c.keywords {
                keywords.insert(k.clone(), idx);
            }
        }
        ContractSet { contracts: cs, keywords, exposed }
    }

    fn parse_main(set: &ContractSet, src: &str) -> Result<Vec<Stmt>, Diagnostic> {
        let ex = Expander::new(set, true)?;
        Ok(parse_with(src, &ex)?.functions.remove(0).body)
    }

    fn etiketler(b: &[Stmt], out: &mut Vec<String>) {
        for st in b {
            match st {
                Stmt::Label { name, .. } => out.push(name.clone()),
                Stmt::If { then, els, .. } => {
                    etiketler(then, out);
                    if let Some(e) = els {
                        etiketler(e, out);
                    }
                }
                _ => {}
            }
        }
    }

    #[test]
    fn varsayilan_bicim_while() {
        let set = set_of(vec![while_contract()], vec![true]);
        let b = parse_main(&set, "fn main() {\n let x = 0\n while x < 3 { x = x + 1 }\n return x\n}").unwrap();
        assert_eq!(b.len(), 7, "let, label, if, assign, goto, label, return olmalı: {b:?}");
        assert!(matches!(&b[1], Stmt::Label { .. }) && matches!(&b[5], Stmt::Label { .. }), "baş ve son etiket olmalı: {b:?}");
        assert!(matches!(&b[4], Stmt::Goto { .. }), "döngü sonu goto olmalı: {b:?}");
    }

    #[test]
    fn owns_yalniz_acik_kontratlari_sayar() {
        let set = set_of(vec![while_contract(), for_contract()], vec![true, false]);
        let ex = Expander::new(&set, true).unwrap();
        assert_eq!(ex.owns("while"), Some("while".to_string()), "açık kontrat sahiplenmeli");
        assert_eq!(ex.owns("for"), None, "yalnız `uses` ile gelen kelime sahiplenilmemeli");
        let tum = Expander::new(&set, false).unwrap();
        assert_eq!(tum.owns("for"), Some("for".to_string()), "only_exposed=false hepsini sahiplenmeli");
    }

    #[test]
    fn parse_kancali_for() {
        let set = set_of(vec![for_contract()], vec![true]);
        let b = parse_main(&set, "fn main() {\n let s = 0\n for i in 0..3 { s = s + i }\n return s\n}").unwrap();
        assert_eq!(b.len(), 9, "let s, let i, label, if, assign s, assign i, goto, label, return: {b:?}");
        assert!(matches!(&b[1], Stmt::Let { name, .. } if name == "i"), "ikinci deyim `let i` olmalı: {:?}", b[1]);
        let Stmt::If { cond, .. } = &b[3] else { panic!("if bekleniyordu: {:?}", b[3]) };
        assert!(matches!(cond, Expr::Binary { op: BinOp::Eq, .. }), "if koşulu `== 0` olmalı: {cond:?}");
        assert!(matches!(&b[5], Stmt::Assign { name, .. } if name == "i"), "artırma `i = i + 1` olmalı: {:?}", b[5]);
    }

    #[test]
    fn ic_ice_genisletme() {
        let set = set_of(vec![while_contract(), for_contract()], vec![true, true]);
        let src = "fn main() {\n let s = 0\n for i in 0..3 {\n  while s < 9 { s = s + 1 }\n }\n while s < 20 { s = s + 1 }\n return s\n}";
        let b = parse_main(&set, src).unwrap();
        let mut et = Vec::new();
        etiketler(&b, &mut et);
        assert_eq!(et.len(), 6, "for + iç while + dış while = 6 etiket: {et:?}");
        let uniq: HashSet<_> = et.iter().collect();
        assert_eq!(uniq.len(), 6, "bütün etiketler farklı olmalı: {et:?}");
        assert!(et.iter().all(|e| e.contains('$')), "üretilen etiketler `$` içermeli: {et:?}");
    }

    #[test]
    fn ayri_genisletmeler_cakismaz() {
        let set = set_of(vec![while_contract()], vec![true]);
        let src = "fn main() {\n let x = 0\n while x < 3 { x = x + 1 }\n while x < 9 { x = x + 1 }\n return x\n}";
        let b = parse_main(&set, src).unwrap();
        let mut et = Vec::new();
        etiketler(&b, &mut et);
        assert_eq!(et.iter().collect::<HashSet<_>>().len(), 4, "iki while'ın dört etiketi de farklı olmalı: {et:?}");
    }

    #[test]
    fn dilsel_hata_kullanici_kaynaginda() {
        let set = set_of(vec![for_contract()], vec![true]);
        let e = parse_main(&set, "fn main() {\n for i of 0..3 { }\n}").unwrap_err();
        assert_eq!(e.code, "E0005", "`in` yerine `of` → E0005 kullanıcı kaynağında: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2), "hata kullanıcının 2. satırında olmalı");
    }

    #[test]
    fn fabrika_kapali_kontratlari_da_tanir() {
        use crate::load::HostFactory;
        let set = set_of(vec![while_contract()], vec![false]);
        let mut f = ExpanderFactory::default();
        let host = f.host_for(&set);
        assert_eq!(host.owns("while"), Some("while".to_string()), "uses ile gelen kapalı kontrat da sahiplenmeli");
    }

    #[test]
    fn lower_yoksa_deyim_e0045() {
        let mut c = while_contract();
        c.lower_hook = None;
        let set = set_of(vec![c], vec![true]);
        let e = parse_main(&set, "fn main() {\n let x = 0\n  while x < 3 { x = x + 1 }\n return x\n}").unwrap_err();
        assert_eq!(e.code, "E0045", "lower kancası olmayan kelime deyim olamaz: {}", e.message);
        assert!(e.message.contains("while") && e.message.contains("lower"), "mesaj kontratı ve `lower`'ı anmalı: {}", e.message);
        assert_eq!(e.span, Some(Span::new(3, 3)), "konum kelimenin konumu olmalı");
    }

    /// M4-3: `peek_symbol` tüketmez, `skip_newlines` satır sonlarını atlar, `expect_symbol("}")`.
    /// `kayit {\n}` → form = 100·a + 10·b + c; a: satır sonu varken `}` (0), b ve c: atladıktan sonra (1, 1).
    fn sembol_contract() -> LoadedContract {
        use erkin_core::ir::BinOp as IrBin;
        let parse = func("parse", 3, vec![
            drop_(mc(MetaFn::ExpectSymbol, vec![p0(), s(0)])),
            st(0, mc(MetaFn::PeekSymbol, vec![p0(), s(1)])),
            drop_(mc(MetaFn::SkipNewlines, vec![p0()])),
            st(1, mc(MetaFn::PeekSymbol, vec![p0(), s(1)])),
            st(2, mc(MetaFn::PeekSymbol, vec![p0(), s(1)])),
            drop_(mc(MetaFn::ExpectSymbol, vec![p0(), s(1)])),
            ret(vec![
                l(0), i(100), vec![Inst::Bin(IrBin::Mul)], l(1), i(10), vec![Inst::Bin(IrBin::Mul)],
                vec![Inst::Bin(IrBin::Add)], l(2), vec![Inst::Bin(IrBin::Add)],
            ].into_iter().flatten().collect()),
        ]);
        let program = func("program", 0, vec![ret(i(0))]);
        LoadedContract {
            name: "kayit".into(),
            chain: vec![],
            module: Module {
                functions: vec![parse, program],
                strings: vec![b"{".to_vec(), b"}".to_vec()],
                statics: vec![],
                main: 0,
                uses_args: false,
            },
            parse_hook: Some(0),
            lower_hook: None,
            program_hook: Some(1),
            keywords: vec!["kayit".into()],
            layers: vec![],
            provides: vec![],
            libs: vec![],
        }
    }

    #[test]
    fn peek_symbol_ve_skip_newlines_host() {
        let set = set_of(vec![sembol_contract()], vec![true]);
        let ex = Expander::new(&set, true).unwrap();
        let p = parse_with("kayit {\n\n}\nfn main() {\n return 0\n}", &ex).unwrap();
        assert!(
            matches!(&p.decls[0].form, erkin_syntax::ast::Form::Int(11, _)),
            "a = 0, b = c = 1 olmalı (peek_symbol tüketmez): {:?}",
            p.decls[0].form
        );
        let e = parse_with("kayit {\n)\nfn main() {\n return 0\n}", &ex).unwrap_err();
        assert_eq!(e.code, "E0005", "`}}` yerine `)` kullanıcının kaynağında E0005 olmalı: {}", e.message);
        assert_eq!(e.span, Some(Span::new(2, 1)), "konum `)` olmalı");
    }
}
