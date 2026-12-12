//! AST'den çekirdek IR'a indirme: ad çözümleme, etiketler ve katman denetimi.

use crate::config::{Config, Layer};
use crate::ir::*;
use erkin_syntax::ast::{self, ContractFile, Expr, FnDef, Program, Stmt, TypeExpr, UnOp};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::span::Span;
use std::collections::HashMap;

/// Kullanıcı tarafından hiçbir biçimde (fonksiyon, static, değişken) tanımlanamayan yerleşikler.
pub const BUILTINS: [&str; 19] = [
    "syscall", "len", "load8", "load16", "load32", "load64", "store8", "store16", "store32", "store64",
    "udiv", "urem", "sdiv", "srem", "sar", "slt", "sle", "argc", "argv",
];

/// `raw ... clobbers [..]` içinde izin verilen yazmaçlar (`rsp`/`rbp` çerçeve için dışarıda).
const CLOBBERABLE: [&str; 14] = [
    "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
];

/// Modül düzeyinde bilinen adlar: fonksiyonlar ve static'ler.
struct Globals<'a> {
    funcs: HashMap<&'a str, (FuncId, usize)>,
    statics: HashMap<&'a str, StaticId>,
}

impl Globals<'_> {
    fn defined(&self, name: &str) -> bool {
        BUILTINS.contains(&name) || self.funcs.contains_key(name) || self.statics.contains_key(name)
    }
}

/// Kancalardan sonra kalan çekirdek dışı biçimler gezinme sırasında, ilk rastlanan
/// kendi konumuyla reddedilir (E0052–E0054, `/` `%` için E0006).
pub fn lower(prog: &Program, cfg: &Config) -> Result<Module, Diagnostic> {
    check_layers(prog, cfg)?;
    if let Some(d) = prog.decls.first() {
        return Err(diag::decl_without_program(&d.keyword, &d.contract, d.span));
    }

    // Tek ad alanı: yerleşikler, static'ler ve fonksiyonlar. Önce hepsini topla;
    // çağrılar ve static okumaları ileriye de bakabilir.
    let mut g = Globals { funcs: HashMap::new(), statics: HashMap::new() };
    let mut statics = Vec::new();
    for s in &prog.statics {
        no_type(&s.ty)?;
        // Birleştirme `const` boyutlarını çözer; çözülmemiş ad kaldıysa sessizce 0 sayılmaz.
        if let Some((n, at)) = &s.size_const {
            return Err(diag::size_needs_const(n, *at));
        }
        let size = s.size.unwrap_or(0);
        if size == 0 {
            return Err(diag::static_size_zero(&s.name, s.span));
        }
        // İlk değer: her öğe bir bayt, öğe sayısı boyutu aşamaz (IR'a aktarma Görev 3'te).
        if let Some(init) = &s.init {
            if let Some(&(v, at)) = init.iter().find(|(v, _)| *v > 255) {
                return Err(diag::static_init_byte(&s.name, v, at));
            }
            if init.len() as u64 > size {
                let (_, at) = init[size as usize];
                return Err(diag::static_init_too_many(&s.name, init.len(), size, at));
            }
        }
        if g.defined(&s.name) {
            return Err(diag::duplicate_name(&s.name, s.span));
        }
        g.statics.insert(&s.name, statics.len());
        // Baytlar yukarıda 0..=255 ve ≤ N diye denetlendi; kalan baytları arka uç sıfırlar.
        let init = s.init.as_ref().map(|v| v.iter().map(|&(b, _)| b as u8).collect());
        statics.push(Static { name: s.name.clone(), size, init });
    }
    for (id, f) in prog.functions.iter().enumerate() {
        if g.defined(&f.name) {
            return Err(diag::duplicate_name(&f.name, f.span));
        }
        g.funcs.insert(&f.name, (id, f.params.len()));
    }
    let main = match g.funcs.get("main") {
        Some(&(id, 0)) => id,
        Some(&(id, n)) => return Err(diag::arity("main", 0, n, prog.functions[id].span)),
        None => return Err(diag::missing_main()),
    };

    let mut strings: Vec<Vec<u8>> = Vec::new();
    let mut uses_args = false;
    let mut functions = Vec::new();
    for f in &prog.functions {
        functions.push(lower_fn(f, &g, &mut strings, &mut uses_args, None)?);
    }
    Ok(Module { functions, strings, statics, main, uses_args })
}

/// Bir kontratın IR'ı: kancalar ve yardımcılar tek modülde.
#[derive(Debug, Clone)]
pub struct ContractIr {
    pub module: Module,
    pub parse_hook: Option<FuncId>,
    pub lower_hook: Option<FuncId>,
    /// `program(p)` kancası; yazılmamışsa alttakinden kalıtılır.
    pub program_hook: Option<FuncId>,
}

/// Kontrat dosyasını IR'a indirir. `base`: `extends` ile alttaki kontratın IR'ı.
///
/// Alttakinin fonksiyonları modülün **başına** `base$<ad>` adıyla kopyalanır; böylece
/// `FuncId`'leri ve dize kimlikleri değişmeden kalır ve kalıtılan kancalar aynı kimlikle
/// kullanılabilir.
pub fn lower_contract(file: &ContractFile, base: Option<&ContractIr>) -> Result<ContractIr, Diagnostic> {
    let c = &file.contract;
    let (mut functions, mut strings) = match base {
        Some(b) => {
            let renamed = b
                .module
                .functions
                .iter()
                .map(|f| Function { name: format!("base${}", f.name), ..f.clone() })
                .collect();
            (renamed, b.module.strings.clone())
        }
        None => (Vec::new(), Vec::new()),
    };
    let offset = functions.len();

    let own: Vec<&FnDef> = c
        .parse_hook
        .iter()
        .chain(c.lower_hook.iter())
        .chain(c.program_hook.iter())
        .chain(c.helpers.iter())
        .collect();
    let mut g = Globals { funcs: HashMap::new(), statics: HashMap::new() };
    for (i, f) in own.iter().enumerate() {
        if g.defined(&f.name) {
            return Err(diag::duplicate_name(&f.name, f.span));
        }
        g.funcs.insert(&f.name, (offset + i, f.params.len()));
    }
    let cc = ContractCx {
        name: &c.name,
        base_parse: base.and_then(|b| b.parse_hook),
        base_lower: base.and_then(|b| b.lower_hook),
        base_program: base.and_then(|b| b.program_hook),
        has_base: base.is_some(),
    };
    let mut uses_args = base.map_or(false, |b| b.module.uses_args);
    for f in &own {
        functions.push(lower_fn(f, &g, &mut strings, &mut uses_args, Some(&cc))?);
    }

    let id_of = |name: &str| g.funcs.get(name).map(|&(id, _)| id);
    let parse_hook = id_of("parse").filter(|_| c.parse_hook.is_some()).or(cc.base_parse);
    let lower_hook = id_of("lower").filter(|_| c.lower_hook.is_some()).or(cc.base_lower);
    let program_hook = id_of("program").filter(|_| c.program_hook.is_some()).or(cc.base_program);
    // Zincirde ikisinden biri yeterli: `program` kancası kelimesiz bir kontratı da taşıyabilir.
    if lower_hook.is_none() && program_hook.is_none() {
        return Err(diag::contract_no_hooks(&c.name, c.span));
    }
    Ok(ContractIr {
        module: Module { functions, strings, statics: Vec::new(), main: 0, uses_args },
        parse_hook,
        lower_hook,
        program_hook,
    })
}

/// Kontrat indirilirken `base.` çağrılarının hedefleri.
struct ContractCx<'a> {
    name: &'a str,
    has_base: bool,
    base_parse: Option<FuncId>,
    base_lower: Option<FuncId>,
    base_program: Option<FuncId>,
}

/// Tür işaretini anlamlandıran kontrat yoksa (işaret kaldıysa) E0052.
fn no_type(ty: &Option<TypeExpr>) -> Result<(), Diagnostic> {
    match ty {
        Some(t) => Err(diag::type_without_contract(t.span())),
        None => Ok(()),
    }
}

/// `Field`/`Index`/`Cast`/`AddrOfPlace` için E0053; ötekiler için `None`.
fn foreign_form(e: &Expr) -> Option<Diagnostic> {
    match e {
        Expr::Field { span, .. } => Some(diag::form_without_contract("`.` alan erişimi", *span)),
        Expr::Index { span, .. } => Some(diag::form_without_contract("`[]` indeks", *span)),
        Expr::Cast { span, .. } => Some(diag::form_without_contract("`as` dönüşümü", *span)),
        Expr::AddrOfPlace { span, .. } => Some(diag::addr_place_without_contract(*span)),
        _ => None,
    }
}

/// `cfg.layer ≥ kaynaktaki en yüksek @katman` kuralı.
fn check_layers(prog: &Program, cfg: &Config) -> Result<(), Diagnostic> {
    let mut highest: Option<(Layer, Span)> = None;
    for (name, span) in &prog.layers {
        let layer = Layer::parse(name).ok_or_else(|| diag::unknown_layer(name, *span))?;
        if highest.map_or(true, |(h, _)| layer > h) {
            highest = Some((layer, *span));
        }
    }
    match highest {
        Some((h, span)) if cfg.layer < h => Err(diag::layer_too_low(cfg.layer.name(), h.name(), span)),
        _ => Ok(()),
    }
}

struct FnCx<'a> {
    /// `Some` → kontrat dosyası indiriliyor (`meta.`/`base.` serbest).
    contract: Option<&'a ContractCx<'a>>,
    g: &'a Globals<'a>,
    strings: &'a mut Vec<Vec<u8>>,
    uses_args: &'a mut bool,
    params: HashMap<String, u32>,
    locals: HashMap<String, u32>,
    /// `let ad[N]` tamponları: ad → en düşük adresli yuva (adın değeri `AddrLocal`).
    bufs: HashMap<String, u32>,
    /// Ayrılan yerel yuva sayısı; tamponlar birden çok yuva alır.
    slots: u32,
    /// Kullanıcı etiketleri (ayrı ad alanı, fonksiyon kapsamlı).
    labels: HashMap<String, LabelId>,
    next_label: LabelId,
    body: Vec<Inst>,
    /// `body` ile aynı uzunlukta: her komutun konumu.
    spans: Vec<Span>,
    /// Şu an indirilen ifadenin/deyimin konumu; `emit` bunu yazar.
    at: Span,
}

fn lower_fn(
    f: &FnDef,
    g: &Globals,
    strings: &mut Vec<Vec<u8>>,
    uses_args: &mut bool,
    contract: Option<&ContractCx>,
) -> Result<Function, Diagnostic> {
    for t in &f.param_types {
        no_type(t)?;
    }
    no_type(&f.ret)?;
    let mut params = HashMap::new();
    for (i, p) in f.params.iter().enumerate() {
        if g.defined(p) || params.insert(p.clone(), i as u32).is_some() {
            return Err(diag::duplicate_name(p, f.span));
        }
    }
    let mut cx = FnCx {
        contract,
        g,
        strings,
        uses_args,
        params,
        locals: HashMap::new(),
        bufs: HashMap::new(),
        slots: 0,
        labels: HashMap::new(),
        next_label: 0,
        body: Vec::new(),
        spans: Vec::new(),
        at: f.span,
    };
    // İleri `goto` için önce gövdedeki bütün etiketler toplanır.
    cx.collect_labels(&f.body)?;
    for stmt in &f.body {
        cx.stmt(stmt)?;
    }
    if cx.body.last() != Some(&Inst::Return) {
        // Örtük `return 0` fonksiyonun konumunu taşır.
        cx.at = f.span;
        cx.emit(Inst::PushInt(0));
        cx.emit(Inst::Return);
    }
    Ok(Function {
        name: f.name.clone(),
        params: f.params.len() as u32,
        locals: cx.slots,
        labels: cx.next_label,
        body: cx.body,
        spans: cx.spans,
    })
}

/// Çekirdek işleci; `/` ve `%` çekirdekte anlamsızdır (`None`): anlamlarını
/// (işaretli/işaretsiz) bir tür kontratı verir.
fn binop(op: ast::BinOp) -> Option<BinOp> {
    use ast::BinOp as A;
    Some(match op {
        A::Add => BinOp::Add,
        A::Sub => BinOp::Sub,
        A::Mul => BinOp::Mul,
        A::Div | A::Rem => return None,
        A::And => BinOp::And,
        A::Or => BinOp::Or,
        A::Xor => BinOp::Xor,
        A::Shl => BinOp::Shl,
        A::Shr => BinOp::Shr,
        A::Eq => BinOp::Eq,
        A::Ne => BinOp::Ne,
        A::Lt => BinOp::Ult,
        A::Le => BinOp::Ule,
        A::Gt => BinOp::Ugt,
        A::Ge => BinOp::Uge,
        A::LogAnd | A::LogOr => unreachable!("`&&`/`||` tek komuta inmez; `FnCx::expr` kısa devreyle indirir"),
    })
}

fn width_of(name: &str) -> Option<Width> {
    match name {
        "load8" | "store8" => Some(Width::W8),
        "load16" | "store16" => Some(Width::W16),
        "load32" | "store32" => Some(Width::W32),
        "load64" | "store64" => Some(Width::W64),
        _ => None,
    }
}

fn named_binop(name: &str) -> Option<BinOp> {
    match name {
        "udiv" => Some(BinOp::Udiv),
        "urem" => Some(BinOp::Urem),
        "sdiv" => Some(BinOp::Sdiv),
        "srem" => Some(BinOp::Srem),
        "sar" => Some(BinOp::Sar),
        "slt" => Some(BinOp::Slt),
        "sle" => Some(BinOp::Sle),
        _ => None,
    }
}

/// Deyimin konumu (`Stmt::Expr` ifadeninkini taşır).
fn stmt_span(s: &Stmt) -> Span {
    match s {
        Stmt::Let { span, .. }
        | Stmt::LetBuf { span, .. }
        | Stmt::Assign { span, .. }
        | Stmt::Set { span, .. }
        | Stmt::Return { span, .. }
        | Stmt::If { span, .. }
        | Stmt::Label { span, .. }
        | Stmt::Goto { span, .. }
        | Stmt::Raw { span, .. } => *span,
        Stmt::Break(span) | Stmt::Continue(span) => *span,
        Stmt::Expr(e) => expr_span(e),
    }
}

fn expr_span(e: &Expr) -> Span {
    match e {
        Expr::Int(_, span) | Expr::Str(_, span) | Expr::Name(_, span) | Expr::AddrOf(_, span) => *span,
        Expr::Call { span, .. }
        | Expr::Unary { span, .. }
        | Expr::Binary { span, .. }
        | Expr::AddrOfPlace { span, .. }
        | Expr::QualCall { span, .. }
        | Expr::Field { span, .. }
        | Expr::Index { span, .. }
        | Expr::Cast { span, .. } => *span,
    }
}

impl FnCx<'_> {
    /// Komutu şu anki konumla birlikte gövdeye ekler.
    fn emit(&mut self, i: Inst) {
        self.body.push(i);
        self.spans.push(self.at);
    }

    /// Yeni yerel ad (`let`, `let ad[N]`): yerleşik, global, parametre ya da yerel olamaz.
    fn fresh(&self, name: &str, span: Span) -> Result<(), Diagnostic> {
        if self.g.defined(name) || self.params.contains_key(name) || self.locals.contains_key(name) || self.bufs.contains_key(name) {
            return Err(diag::duplicate_name(name, span));
        }
        Ok(())
    }

    fn new_label(&mut self) -> LabelId {
        self.next_label += 1;
        self.next_label - 1
    }

    fn collect_labels(&mut self, stmts: &[Stmt]) -> Result<(), Diagnostic> {
        for s in stmts {
            match s {
                Stmt::Label { name, span } => {
                    let id = self.new_label();
                    if self.labels.insert(name.clone(), id).is_some() {
                        return Err(diag::duplicate_name(name, *span));
                    }
                }
                Stmt::If { then, els, .. } => {
                    self.collect_labels(then)?;
                    if let Some(e) = els {
                        self.collect_labels(e)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn block(&mut self, stmts: &[Stmt]) -> Result<(), Diagnostic> {
        stmts.iter().try_for_each(|s| self.stmt(s))
    }

    /// Deyimi indirir; ürettiği komutlar (alt ifadelerinkiler hariç) deyimin konumunu taşır.
    fn stmt(&mut self, s: &Stmt) -> Result<(), Diagnostic> {
        let outer = std::mem::replace(&mut self.at, stmt_span(s));
        let r = self.stmt_inner(s);
        self.at = outer;
        r
    }

    fn stmt_inner(&mut self, s: &Stmt) -> Result<(), Diagnostic> {
        match s {
            Stmt::Let { name, ty, value, span } => {
                no_type(ty)?;
                self.fresh(name, *span)?;
                // `ty` yoksa ayrıştırıcı değeri zorunlu kılar; yine de sessizce geçilmez.
                let value = value.as_ref().ok_or_else(|| diag::expected("`=`", "satır sonu", *span))?;
                // Değer önce indirilir: `let x = x` yeni `x`'i görmemeli.
                self.expr(value)?;
                let slot = self.slots;
                self.slots += 1;
                self.locals.insert(name.clone(), slot);
                self.emit(Inst::StoreLocal(slot));
            }
            Stmt::LetBuf { name, size, size_const, span } => {
                if let Some((n, at)) = size_const {
                    return Err(diag::size_needs_const(n, *at));
                }
                self.fresh(name, *span)?;
                // ⌈N/8⌉ ardışık yuva; yuvalar yığında aşağı doğru dizildiği için en
                // düşük adres son yuvadır. Bildirim noktasında hepsi sıfırlanır (döngüde
                // her geçişte yeniden).
                let k = size.div_ceil(8) as u32;
                for j in self.slots..self.slots + k {
                    self.emit(Inst::PushInt(0));
                    self.emit(Inst::StoreLocal(j));
                }
                self.bufs.insert(name.clone(), self.slots + k - 1);
                self.slots += k;
            }
            Stmt::Set { place, span, .. } => {
                // Yer ayrıştırıcıda hep `Field`/`Index`'tir; başka bir şey de adıyla reddedilir.
                return Err(foreign_form(place).unwrap_or_else(|| diag::expected("alan ya da indeks", "ifade", *span)));
            }
            Stmt::Assign { name, value, span } => {
                if self.g.statics.contains_key(name.as_str()) || self.bufs.contains_key(name) {
                    return Err(diag::static_is_address(name, *span));
                }
                self.expr(value)?;
                if let Some(&i) = self.params.get(name) {
                    self.emit(Inst::StoreParam(i));
                } else if let Some(&i) = self.locals.get(name) {
                    self.emit(Inst::StoreLocal(i));
                } else {
                    return Err(diag::unknown_name(name, *span));
                }
            }
            Stmt::Return { value, .. } => {
                self.expr(value)?;
                self.emit(Inst::Return);
            }
            Stmt::Expr(e) => {
                // `store*` değer üretmez: ifade deyimi olarak serbest, `Drop` almaz.
                if let Expr::Call { name, args, span } = e {
                    if let Some(w) = width_of(name).filter(|_| name.starts_with("store")) {
                        return self.store(w, args, *span);
                    }
                }
                self.expr(e)?;
                self.emit(Inst::Drop);
            }
            Stmt::If { cond, then, els, .. } => {
                self.expr(cond)?;
                match els {
                    Some(els) => {
                        let (le, lend) = (self.new_label(), self.new_label());
                        self.emit(Inst::JumpIfZero(le));
                        self.block(then)?;
                        self.emit(Inst::Jump(lend));
                        self.emit(Inst::Label(le));
                        self.block(els)?;
                        self.emit(Inst::Label(lend));
                    }
                    None => {
                        let lend = self.new_label();
                        self.emit(Inst::JumpIfZero(lend));
                        self.block(then)?;
                        self.emit(Inst::Label(lend));
                    }
                }
            }
            Stmt::Label { name, .. } => {
                let id = self.labels[name];
                self.emit(Inst::Label(id));
            }
            Stmt::Goto { name, span } => {
                let id = *self.labels.get(name).ok_or_else(|| diag::unknown_label(name, *span))?;
                self.emit(Inst::Jump(id));
            }
            Stmt::Raw { bytes, clobbers, .. } => {
                let mut out = Vec::with_capacity(bytes.len());
                for &(b, span) in bytes {
                    if b > 255 {
                        return Err(diag::raw_byte_range(b, span));
                    }
                    out.push(b as u8);
                }
                for (name, span) in clobbers {
                    if !CLOBBERABLE.contains(&name.as_str()) {
                        return Err(diag::bad_clobber(name, *span));
                    }
                }
                self.emit(Inst::Raw(out));
            }
            // Döngü kontratı (`meta.bind_jumps`) bağlamadıysa döngü dışındadır.
            Stmt::Break(span) => return Err(diag::jump_outside_loop("break", *span)),
            Stmt::Continue(span) => return Err(diag::jump_outside_loop("continue", *span)),
        }
        Ok(())
    }

    fn store(&mut self, w: Width, args: &[Expr], span: Span) -> Result<(), Diagnostic> {
        if args.len() != 2 {
            return Err(diag::arity("store", 2, args.len(), span));
        }
        self.expr(&args[0])?;
        self.expr(&args[1])?;
        self.emit(Inst::Store(w));
        Ok(())
    }

    /// Kısa devrenin ortak sonu: `1; Jump E; F: 0; E:`. Her iki yoldan da
    /// `E`'ye yığında tam bir değerle (0 ya da 1) varılır.
    fn bool_tail(&mut self, lf: LabelId, le: LabelId) {
        for i in [Inst::PushInt(1), Inst::Jump(le), Inst::Label(lf), Inst::PushInt(0), Inst::Label(le)] {
            self.emit(i);
        }
    }

    /// İfadeyi indirir; ürettiği komutlar (alt ifadelerinkiler hariç) ifadenin konumunu taşır.
    fn expr(&mut self, e: &Expr) -> Result<(), Diagnostic> {
        let outer = std::mem::replace(&mut self.at, expr_span(e));
        let r = self.expr_inner(e);
        self.at = outer;
        r
    }

    fn expr_inner(&mut self, e: &Expr) -> Result<(), Diagnostic> {
        match e {
            Expr::Int(v, _) => self.emit(Inst::PushInt(*v)),
            Expr::Str(bytes, _) => {
                let id = self.intern(bytes);
                self.emit(Inst::PushStr(id));
            }
            Expr::Name(name, span) => {
                if let Some(&i) = self.params.get(name) {
                    self.emit(Inst::LoadParam(i));
                } else if let Some(&i) = self.locals.get(name) {
                    self.emit(Inst::LoadLocal(i));
                } else if let Some(&i) = self.bufs.get(name) {
                    self.emit(Inst::AddrLocal(i));
                } else if let Some(&i) = self.g.statics.get(name.as_str()) {
                    self.emit(Inst::AddrStatic(i));
                } else {
                    return Err(diag::unknown_name(name, *span));
                }
            }
            Expr::Call { name, args, span } => self.call(name, args, *span)?,
            Expr::Unary { op, expr, .. } => {
                self.expr(expr)?;
                self.emit(match op {
                    UnOp::Neg => Inst::Neg,
                    UnOp::Not => Inst::Not,
                });
            }
            Expr::Binary { op: ast::BinOp::LogAnd, lhs, rhs, .. } => {
                // a; JumpIfZero F; b; JumpIfZero F; 1; Jump E; F: 0; E:
                let (lf, le) = (self.new_label(), self.new_label());
                self.expr(lhs)?;
                self.emit(Inst::JumpIfZero(lf));
                self.expr(rhs)?;
                self.emit(Inst::JumpIfZero(lf));
                self.bool_tail(lf, le);
            }
            Expr::Binary { op: ast::BinOp::LogOr, lhs, rhs, .. } => {
                // a; JumpIfZero R; 1; Jump E; R: b; JumpIfZero F; 1; Jump E; F: 0; E:
                let (lr, lf, le) = (self.new_label(), self.new_label(), self.new_label());
                self.expr(lhs)?;
                self.emit(Inst::JumpIfZero(lr));
                self.emit(Inst::PushInt(1));
                self.emit(Inst::Jump(le));
                self.emit(Inst::Label(lr));
                self.expr(rhs)?;
                self.emit(Inst::JumpIfZero(lf));
                self.bool_tail(lf, le);
            }
            Expr::Binary { op, lhs, rhs, span } => {
                let op = binop(*op).ok_or_else(|| {
                    diag::op_without_contract(if *op == ast::BinOp::Div { "/" } else { "%" }, *span)
                })?;
                self.expr(lhs)?;
                self.expr(rhs)?;
                self.emit(Inst::Bin(op));
            }
            Expr::QualCall { ns, name, args, span } => match self.contract {
                Some(cc) => self.qual_call(cc, ns, name, args, *span)?,
                None => return Err(diag::outside_contract(&format!("{ns}."), *span)),
            },
            Expr::Field { .. } | Expr::Index { .. } | Expr::Cast { .. } | Expr::AddrOfPlace { .. } => {
                return Err(foreign_form(e).expect("dört biçim de E0053"));
            }
            Expr::AddrOf(name, span) => {
                if self.g.statics.contains_key(name.as_str()) || self.bufs.contains_key(name) {
                    return Err(diag::static_is_address(name, *span));
                }
                if let Some(&i) = self.params.get(name) {
                    self.emit(Inst::AddrParam(i));
                } else if let Some(&i) = self.locals.get(name) {
                    self.emit(Inst::AddrLocal(i));
                } else {
                    return Err(diag::unknown_name(name, *span));
                }
            }
        }
        Ok(())
    }

    fn args(&mut self, name: &str, want: usize, args: &[Expr], span: Span) -> Result<(), Diagnostic> {
        if args.len() != want {
            return Err(diag::arity(name, want, args.len(), span));
        }
        args.iter().try_for_each(|a| self.expr(a))
    }

    /// Kontrat dosyasında `meta.x(..)` ve `base.x(..)`.
    fn qual_call(&mut self, cc: &ContractCx, ns: &str, name: &str, args: &[Expr], span: Span) -> Result<(), Diagnostic> {
        let full = format!("{ns}.{name}");
        if ns == "meta" {
            let f = MetaFn::from_name(name).ok_or_else(|| diag::unknown_name(&full, span))?;
            self.args(&full, f.arity() as usize, args, span)?;
            self.emit(Inst::Meta { func: f, args: f.arity() });
            return Ok(());
        }
        let hook = match name {
            "parse" => cc.base_parse,
            "lower" => cc.base_lower,
            "program" => cc.base_program,
            _ => return Err(diag::unknown_name(&full, span)),
        };
        let func = match hook {
            Some(h) if cc.has_base => h,
            _ => return Err(diag::base_hook_missing(cc.name, name, span)),
        };
        self.args(&full, 1, args, span)?;
        self.emit(Inst::Call { func, args: 1 });
        Ok(())
    }

    fn call(&mut self, name: &str, args: &[Expr], span: Span) -> Result<(), Diagnostic> {
        match name {
            "len" => match args {
                [Expr::Str(bytes, _)] => self.emit(Inst::PushInt(bytes.len() as u64)),
                [_] => return Err(diag::len_needs_string(span)),
                _ => return Err(diag::arity("len", 1, args.len(), span)),
            },
            "syscall" => {
                if args.is_empty() {
                    return Err(diag::arity("syscall", 1, 0, span));
                }
                // İlk argüman sistem çağrısı numarasıdır; geri kalanı en fazla 6.
                let k = args.len() - 1;
                if k > 6 {
                    return Err(diag::too_many_syscall_args(k, span));
                }
                for a in args {
                    self.expr(a)?;
                }
                self.emit(Inst::Syscall { args: k as u8 });
            }
            "argc" => {
                self.args(name, 0, args, span)?;
                *self.uses_args = true;
                self.emit(Inst::Argc);
            }
            "argv" => {
                self.args(name, 1, args, span)?;
                *self.uses_args = true;
                self.emit(Inst::Argv);
            }
            _ if name.starts_with("load") && width_of(name).is_some() => {
                self.args(name, 1, args, span)?;
                self.emit(Inst::Load(width_of(name).unwrap()));
            }
            // Ifade konumunda `store*`: değer üretmez.
            _ if name.starts_with("store") && width_of(name).is_some() => {
                return Err(diag::no_value(name, span));
            }
            _ if named_binop(name).is_some() => {
                self.args(name, 2, args, span)?;
                self.emit(Inst::Bin(named_binop(name).unwrap()));
            }
            _ => {
                let &(func, arity) = self.g.funcs.get(name).ok_or_else(|| diag::unknown_name(name, span))?;
                self.args(name, arity, args, span)?;
                self.emit(Inst::Call { func, args: arity as u32 });
            }
        }
        Ok(())
    }

    /// Aynı içerikli dizeler tek `StrId` paylaşır.
    fn intern(&mut self, bytes: &[u8]) -> StrId {
        if let Some(i) = self.strings.iter().position(|s| s == bytes) {
            return i;
        }
        self.strings.push(bytes.to_vec());
        self.strings.len() - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erkin_syntax::parser::parse;

    fn lower_src(src: &str) -> Result<Module, Diagnostic> {
        lower(&parse(src).unwrap(), &Config::default())
    }

    fn code_of(src: &str) -> &'static str {
        lower_src(src).unwrap_err().code
    }

    #[test]
    fn merhaba_ir() {
        let src = "@metal\n\nfn main() {\n    let msg = \"merhaba, dünya\\n\"\n    syscall(1, 1, msg, len(\"merhaba, dünya\\n\"))\n    return 0\n}\n";
        let m = lower_src(src).unwrap();
        assert_eq!(m.main, 0);
        assert_eq!(m.strings, vec!["merhaba, dünya\n".as_bytes().to_vec()]);
        let f = &m.functions[0];
        assert_eq!((f.params, f.locals), (0, 1));
        assert_eq!(
            f.body,
            vec![
                Inst::PushStr(0),
                Inst::StoreLocal(0),
                Inst::PushInt(1),
                Inst::PushInt(1),
                Inst::LoadLocal(0),
                Inst::PushInt(16),
                Inst::Syscall { args: 3 },
                Inst::Drop,
                Inst::PushInt(0),
                Inst::Return,
            ]
        );
    }

    fn body_of(src: &str) -> Vec<Inst> {
        lower_src(src).unwrap().functions.into_iter().last().unwrap().body
    }

    #[test]
    fn toplama_ir() {
        assert_eq!(
            body_of("fn main() { return 1 + 2 }"),
            vec![Inst::PushInt(1), Inst::PushInt(2), Inst::Bin(BinOp::Add), Inst::Return]
        );
    }

    #[test]
    fn tekli_islecler() {
        assert_eq!(body_of("fn main() { return -1 }"), vec![Inst::PushInt(1), Inst::Neg, Inst::Return]);
        assert_eq!(body_of("fn main() { return ~1 }"), vec![Inst::PushInt(1), Inst::Not, Inst::Return]);
    }

    #[test]
    fn kucuktur_isaretsiz() {
        let b = body_of("fn main() { let a = 1
 let b = 2
 return a < b }");
        assert_eq!(&b[4..], &[Inst::LoadLocal(0), Inst::LoadLocal(1), Inst::Bin(BinOp::Ult), Inst::Return]);
        for (op, ir) in [("<=", BinOp::Ule), (">", BinOp::Ugt), (">=", BinOp::Uge), ("==", BinOp::Eq), ("!=", BinOp::Ne)] {
            let b = body_of(&format!("fn main() {{ return 1 {op} 2 }}"));
            assert_eq!(b[2], Inst::Bin(ir), "{op}");
        }
    }

    #[test]
    fn slt_yerlesik() {
        let b = body_of("fn main() { return slt(1, 2) }");
        assert_eq!(b, vec![Inst::PushInt(1), Inst::PushInt(2), Inst::Bin(BinOp::Slt), Inst::Return]);
        for (name, ir) in [
            ("udiv", BinOp::Udiv), ("urem", BinOp::Urem), ("sdiv", BinOp::Sdiv),
            ("srem", BinOp::Srem), ("sle", BinOp::Sle), ("sar", BinOp::Sar),
        ] {
            let b = body_of(&format!("fn main() {{ return {name}(1, 2) }}"));
            assert_eq!(b[2], Inst::Bin(ir), "{name}");
        }
    }

    #[test]
    fn islem_sirasi_soldan_saga() {
        let b = body_of("fn main() { return 1 - 2 - 3 }");
        assert_eq!(
            b,
            vec![
                Inst::PushInt(1), Inst::PushInt(2), Inst::Bin(BinOp::Sub),
                Inst::PushInt(3), Inst::Bin(BinOp::Sub), Inst::Return,
            ]
        );
    }

    #[test]
    fn yerlesik_arguman_sayisi() {
        for src in [
            "fn main() { load8() }", "fn main() { load8(1, 2) }", "fn main() { store8(1) }",
            "fn main() { udiv(1) }", "fn main() { argc(1) }", "fn main() { argv() }",
        ] {
            assert_eq!(code_of(src), "E0009", "{src}");
        }
    }

    #[test]
    fn yuk_ve_depo() {
        assert_eq!(
            body_of("fn main() { return load16(8) }"),
            vec![Inst::PushInt(8), Inst::Load(Width::W16), Inst::Return]
        );
    }

    #[test]
    fn if_else_ir() {
        let b = body_of("fn main() { if 1 { return 2 } else { return 3 } }");
        assert_eq!(
            b,
            vec![
                Inst::PushInt(1), Inst::JumpIfZero(0),
                Inst::PushInt(2), Inst::Return,
                Inst::Jump(1), Inst::Label(0),
                Inst::PushInt(3), Inst::Return,
                Inst::Label(1),
                Inst::PushInt(0), Inst::Return,
            ]
        );
        assert_eq!(lower_src("fn main() { if 1 { } else { } }").unwrap().functions[0].labels, 2);
    }

    #[test]
    fn ve_indirmesi() {
        let m = lower_src("fn f(a, b) { return a && b }\nfn main() { return f(1, 2) }").unwrap();
        let f = &m.functions[0];
        assert_eq!(
            f.body,
            vec![
                Inst::LoadParam(0), Inst::JumpIfZero(0),
                Inst::LoadParam(1), Inst::JumpIfZero(0),
                Inst::PushInt(1), Inst::Jump(1),
                Inst::Label(0), Inst::PushInt(0),
                Inst::Label(1),
                Inst::Return,
            ]
        );
        assert_eq!(f.labels, 2, "`&&` iki etiket ayırmalı");
    }

    #[test]
    fn veya_indirmesi() {
        let m = lower_src("fn f(a, b) { return a || b }\nfn main() { return f(1, 2) }").unwrap();
        let f = &m.functions[0];
        assert_eq!(
            f.body,
            vec![
                Inst::LoadParam(0), Inst::JumpIfZero(0),
                Inst::PushInt(1), Inst::Jump(2),
                Inst::Label(0), Inst::LoadParam(1), Inst::JumpIfZero(1),
                Inst::PushInt(1), Inst::Jump(2),
                Inst::Label(1), Inst::PushInt(0),
                Inst::Label(2),
                Inst::Return,
            ]
        );
        assert_eq!(f.labels, 3, "`||` üç etiket ayırmalı");
    }

    #[test]
    fn mantiksal_etiketler_kullanici_etiketinden_sonra() {
        // Kullanıcı etiketi önce toplanır (0); `&&` etiketleri sayaçtan devam eder.
        let m = lower_src("fn main() {\nlabel son\n return 1 && 2\n}").unwrap();
        let f = &m.functions[0];
        assert_eq!(f.labels, 3);
        assert_eq!(f.body[0], Inst::Label(0));
        assert!(f.body.contains(&Inst::JumpIfZero(1)) && f.body.contains(&Inst::Jump(2)), "etiketler 1 ve 2 olmalı: {:?}", f.body);
    }

    #[test]
    fn if_else_yok_ir() {
        let b = body_of("fn main() { if 1 { return 2 } }");
        assert_eq!(
            b,
            vec![
                Inst::PushInt(1), Inst::JumpIfZero(0),
                Inst::PushInt(2), Inst::Return,
                Inst::Label(0),
                Inst::PushInt(0), Inst::Return,
            ]
        );
    }

    #[test]
    fn else_if_zinciri() {
        let m = lower_src("fn main() { if 0 { } else if 1 { } else { } }").unwrap();
        assert_eq!(m.functions[0].labels, 4);
    }

    #[test]
    fn ileri_goto() {
        let b = body_of("fn main() {
 goto son
 label son
}");
        assert_eq!(&b[..2], &[Inst::Jump(0), Inst::Label(0)]);
        assert_eq!(&b[2..], &[Inst::PushInt(0), Inst::Return]);
    }

    #[test]
    fn geri_goto_ve_if_icinden_atlama() {
        let m = lower_src("fn main() {
 label a
 if 1 { goto a }
}").unwrap();
        assert_eq!(m.functions[0].labels, 2);
        assert_eq!(m.functions[0].body[0], Inst::Label(0));
        assert!(m.functions[0].body.contains(&Inst::Jump(0)));
    }

    #[test]
    fn tanimsiz_etiket() {
        assert_eq!(code_of("fn main() {
 goto yok
}"), "E0035");
    }

    #[test]
    fn etiket_fonksiyon_kapsamli() {
        assert_eq!(code_of("fn f() {
 label a
}
fn main() {
 goto a
}"), "E0035");
        assert!(lower_src("fn f() {
 label a
}
fn main() {
 label a
}").is_ok());
    }

    #[test]
    fn yinelenen_etiket() {
        assert_eq!(code_of("fn main() {
 label a
 label a
}"), "E0008");
    }

    #[test]
    fn etiket_ad_alani_ayri() {
        assert!(lower_src("fn main() {
 let a = 1
 label a
 goto a
}").is_ok());
    }

    #[test]
    fn break_dongu_disinda_e0073() {
        // Kontratsız `break`/`continue` kancalardan sonra kalır: E0073, konum kelimenin yeri.
        let e = lower_src("fn main() {\n if 1 {\n  break\n }\n return 0\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0073", Some(Span::new(3, 3))), "break E0073: {}", e.message);
        assert!(e.message.contains("while"), "ipucu `while`'ı anmalı: {}", e.message);
        let e = lower_src("fn main() {\n continue\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0073", Some(Span::new(2, 2))), "continue E0073: {}", e.message);
        assert!(e.message.contains("continue"), "mesaj kelimeyi anmalı: {}", e.message);
    }

    #[test]
    fn ilk_deger_sinir() {
        let m = lower_src("static t[4] = [1, 2, 255]\nfn main() { return 0 }").unwrap();
        assert_eq!((m.statics[0].name.as_str(), m.statics[0].size), ("t", 4), "geçerli ilk değer kabul edilmeli");
        let e = lower_src("static t[4] = [1, 256]\nfn main() { return 0 }").unwrap_err();
        assert_eq!((e.code, e.span), ("E0064", Some(Span::new(1, 19))), "256 bayta sığmaz, konum öğe olmalı");
        let e = lower_src("static t[4] = [1, 2, 3, 4, 5]\nfn main() { return 0 }").unwrap_err();
        assert_eq!((e.code, e.span), ("E0064", Some(Span::new(1, 28))), "5 öğe N=4'ü aşar, konum fazla öğe olmalı");
        assert!(lower_src("static t[4] = [1, 2, 3, 4]\nfn main() { return 0 }").is_ok(), "tam N öğe geçerli");
    }

    #[test]
    fn ilk_deger_ir_ye_aktarilir() {
        let m = lower_src("static t[4] = [5, 6, 7]\nfn main() { return 0 }").unwrap();
        assert_eq!(
            m.statics,
            vec![Static { name: "t".into(), size: 4, init: Some(vec![5, 6, 7]) }],
            "ilk değer sessizce düşmemeli; eksik bayt sıfırını arka uç doldurur"
        );
    }

    #[test]
    fn static_okuma_adres() {
        let m = lower_src("static b[8]
fn main() { return b }").unwrap();
        assert_eq!(m.statics, vec![Static { name: "b".into(), size: 8, init: None }]);
        assert_eq!(m.functions[0].body, vec![Inst::AddrStatic(0), Inst::Return]);
    }

    #[test]
    fn static_atama_reddedilir() {
        assert_eq!(code_of("static b[8]
fn main() { b = 1 }"), "E0036");
    }

    #[test]
    fn static_adresi_alinamaz() {
        assert_eq!(code_of("static b[8]
fn main() { return &b }"), "E0036");
    }

    #[test]
    fn static_sifir_boyut() {
        assert_eq!(code_of("static b[0]
fn main() { }"), "E0039");
    }

    #[test]
    fn static_yerelle_golgelenmez() {
        assert_eq!(code_of("static b[8]
fn main() { let b = 1 }"), "E0008");
        assert_eq!(code_of("static b[8]
fn f(b) { }
fn main() { }"), "E0008");
        assert_eq!(code_of("static b[8]
static b[4]
fn main() { }"), "E0008");
        assert_eq!(code_of("static main[8]
fn main() { }"), "E0008");
    }

    #[test]
    fn store_ifade_icinde() {
        assert_eq!(code_of("static b[8]
fn main() { let x = store8(b, 1) }"), "E0034");
        assert_eq!(code_of("static b[8]
fn main() { return store8(b, 1) + 1 }"), "E0034");
    }

    #[test]
    fn store_deyim_drop_yok() {
        let b = body_of("static b[8]
fn main() { store8(b, 1) }");
        assert_eq!(
            b,
            vec![Inst::AddrStatic(0), Inst::PushInt(1), Inst::Store(Width::W8), Inst::PushInt(0), Inst::Return]
        );
    }

    #[test]
    fn adres_alma_yerel_ve_parametre() {
        let b = body_of("fn main() { let x = 1
 return &x }");
        assert_eq!(&b[2..], &[Inst::AddrLocal(0), Inst::Return]);
        let m = lower_src("fn f(p) { return &p }
fn main() { }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::AddrParam(0), Inst::Return]);
        assert_eq!(code_of("fn main() { return &yok }"), "E0007");
    }

    #[test]
    fn argv_uses_args() {
        assert!(lower_src("fn main() { return argv(1) }").unwrap().uses_args);
        assert!(lower_src("fn main() { return argc() }").unwrap().uses_args);
        assert!(!lower_src("fn main() { }").unwrap().uses_args);
        assert_eq!(body_of("fn main() { return argv(1) }"), vec![Inst::PushInt(1), Inst::Argv, Inst::Return]);
        assert_eq!(body_of("fn main() { return argc() }"), vec![Inst::Argc, Inst::Return]);
    }

    #[test]
    fn raw_indirilir() {
        let b = body_of("fn main() { raw [0x90, 0xC3] clobbers [rax, r15] }");
        assert_eq!(b[0], Inst::Raw(vec![0x90, 0xC3]));
    }

    #[test]
    fn raw_rsp_reddedilir() {
        assert_eq!(code_of("fn main() { raw [0x90] clobbers [rsp] }"), "E0038");
        assert_eq!(code_of("fn main() { raw [0x90] clobbers [rbp] }"), "E0038");
        assert_eq!(code_of("fn main() { raw [0x90] clobbers [xyz] }"), "E0038");
    }

    #[test]
    fn raw_bayt_araligi() {
        assert_eq!(code_of("fn main() { raw [256] clobbers [] }"), "E0037");
    }

    #[test]
    fn yerlesik_adi_static_olamaz() {
        assert_eq!(code_of("static load8[1]
fn main() { }"), "E0008");
        assert_eq!(code_of("fn main() { let argc = 1 }"), "E0008");
        assert_eq!(code_of("fn slt() { }
fn main() { }"), "E0008");
    }

    #[test]
    fn tanimsiz_ad() {
        assert_eq!(code_of("fn main() { return x }"), "E0007");
        assert_eq!(code_of("fn main() { x = 1 }"), "E0007");
    }

    #[test]
    fn tanimsiz_fonksiyon() {
        assert_eq!(code_of("fn main() { return g(1) }"), "E0007");
    }

    #[test]
    fn arity() {
        assert_eq!(code_of("fn f(a){return a} fn main(){return f(1,2)}"), "E0009");
    }

    #[test]
    fn yinelenen_let() {
        assert_eq!(code_of("fn main() {\n let x = 1\n let x = 2\n}"), "E0008");
    }

    #[test]
    fn parametreyle_ayni_adli_let() {
        assert_eq!(code_of("fn f(a) {\n let a = 1\n}\nfn main() { }"), "E0008");
    }

    #[test]
    fn yinelenen_fonksiyon_ve_parametre() {
        assert_eq!(code_of("fn f() { }\nfn f() { }\nfn main() { }"), "E0008");
        assert_eq!(code_of("fn f(a, a) { }\nfn main() { }"), "E0008");
    }

    #[test]
    fn yerlesik_fonksiyon_olarak_tanimlanamaz() {
        assert_eq!(code_of("fn syscall() { }\nfn main() { }"), "E0008");
        assert_eq!(code_of("fn len(a) { }\nfn main() { }"), "E0008");
    }

    #[test]
    fn main_yok() {
        assert_eq!(code_of("fn f() { }"), "E0010");
    }

    #[test]
    fn katman_dusuk() {
        let p = parse("@sys\nfn main() { }").unwrap();
        let e = lower(&p, &Config::default()).unwrap_err();
        assert_eq!(e.code, "E0011");
        assert_eq!(e.span.map(|s| s.line), Some(1));
    }

    #[test]
    fn katman_yeterli_ve_bilinmeyen() {
        let p = parse("@sys\nfn main() { }").unwrap();
        let cfg = Config { layer: Layer::App, ..Config::default() };
        assert!(lower(&p, &cfg).is_ok(), "config app iken @sys kabul edilmeli");
        assert_eq!(code_of("@kernel\nfn main() { }"), "E0012");
    }

    #[test]
    fn syscall_yedi_arguman() {
        assert_eq!(code_of("fn main() { syscall(1, 1, 2, 3, 4, 5, 6, 7) }"), "E0014");
        // nr + 6 argüman serbest.
        assert!(lower_src("fn main() { syscall(1, 1, 2, 3, 4, 5, 6) }").is_ok());
    }

    #[test]
    fn syscall_nr_zorunlu() {
        assert_eq!(code_of("fn main() { syscall() }"), "E0009");
    }

    #[test]
    fn ortuk_return_sifir() {
        let m = lower_src("fn main() { }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::PushInt(0), Inst::Return]);
    }

    #[test]
    fn acik_return_sona_ek_almaz() {
        let m = lower_src("fn main() { return 5 }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::PushInt(5), Inst::Return]);
    }

    #[test]
    fn ayni_dize_tek_kayit() {
        let m = lower_src("fn main() {\n let a = \"a\"\n let b = \"a\"\n}").unwrap();
        assert_eq!(m.strings.len(), 1, "aynı içerikli dizeler tek kayıt olmalı");
        assert_eq!(&m.functions[0].body[..4], &[Inst::PushStr(0), Inst::StoreLocal(0), Inst::PushStr(0), Inst::StoreLocal(1)]);
    }

    #[test]
    fn len_yalniz_dize_sabiti() {
        assert_eq!(code_of("fn main() { let s = \"a\"\n len(s) }"), "E0013");
        assert_eq!(code_of("fn main() { len(1) }"), "E0013");
        assert_eq!(code_of("fn main() { len() }"), "E0009");
    }

    #[test]
    fn len_bayt_sayar_ve_dize_eklemez() {
        let m = lower_src("fn main() { return len(\"ü\") }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::PushInt(2), Inst::Return]);
        assert!(m.strings.is_empty(), "len dize havuzuna girmemeli");
    }

    #[test]
    fn parametre_ve_cagri() {
        let m = lower_src("fn f(a, b) { return b }\nfn main() { return f(3, 7) }").unwrap();
        assert_eq!(m.functions[0].params, 2);
        assert_eq!(m.functions[0].body, vec![Inst::LoadParam(1), Inst::Return]);
        assert_eq!(
            m.functions[1].body,
            vec![Inst::PushInt(3), Inst::PushInt(7), Inst::Call { func: 0, args: 2 }, Inst::Return]
        );
        assert_eq!(m.main, 1, "main ikinci fonksiyon");
    }

    #[test]
    fn atama_yerel_ve_parametre() {
        let m = lower_src("fn f(a) {\n let x = 5\n x = 9\n a = x\n return a\n}\nfn main() { }").unwrap();
        assert_eq!(
            m.functions[0].body,
            vec![
                Inst::PushInt(5), Inst::StoreLocal(0),
                Inst::PushInt(9), Inst::StoreLocal(0),
                Inst::LoadLocal(0), Inst::StoreParam(0),
                Inst::LoadParam(0), Inst::Return,
            ]
        );
        assert_eq!(m.functions[0].locals, 1);
    }

    #[test]
    fn let_kendi_degerinde_gorunmez() {
        assert_eq!(code_of("fn main() { let x = x }"), "E0007");
    }

    #[test]
    fn deyim_cagrisi_sonucu_atar() {
        let m = lower_src("fn g() { return 1 }\nfn main() { g() }").unwrap();
        assert_eq!(
            m.functions[1].body,
            vec![Inst::Call { func: 0, args: 0 }, Inst::Drop, Inst::PushInt(0), Inst::Return]
        );
    }

    // ---- Görev 4: kontrat indirme ----

    use erkin_syntax::parser::{parse_contract, NoForms};

    fn contract_ir(src: &str, base: Option<&ContractIr>) -> Result<ContractIr, Diagnostic> {
        lower_contract(&parse_contract(src, &NoForms).unwrap(), base)
    }

    #[test]
    fn meta_cagrisi_ir() {
        let c = contract_ir("contract t { lower(f) { return meta.int(5) } }", None).unwrap();
        let id = c.lower_hook.unwrap();
        assert_eq!(
            c.module.functions[id].body,
            vec![Inst::PushInt(5), Inst::Meta { func: MetaFn::Int, args: 1 }, Inst::Return]
        );
    }

    #[test]
    fn kontratta_mantiksal_indirme() {
        let c = contract_ir("contract t { lower(f) { return f && 1 || 0 } }", None).unwrap();
        let f = &c.module.functions[c.lower_hook.unwrap()];
        assert_eq!(f.labels, 5, "bir `&&` (2) ve bir `||` (3) etiketi");
        assert!(!f.body.iter().any(|i| matches!(i, Inst::Bin(_))), "mantıksal işleç Bin'e inmemeli: {:?}", f.body);
    }

    #[test]
    fn bilinmeyen_meta() {
        let e = contract_ir("contract t { lower(f) { return meta.yok() } }", None).unwrap_err();
        assert_eq!(e.code, "E0007");
    }

    #[test]
    fn meta_arity() {
        let e = contract_ir("contract t { lower(f) { return meta.int(1, 2) } }", None).unwrap_err();
        assert_eq!(e.code, "E0009");
    }

    #[test]
    fn base_lower_cagrisi() {
        let base = contract_ir("contract w { lower(f) { return f } }", None).unwrap();
        let c = contract_ir("contract w extends w { lower(f) { return base.lower(f) } }", Some(&base)).unwrap();
        let bid = c.module.functions.iter().position(|f| f.name == "base$lower").expect("base$lower modülde olmalı");
        let own = &c.module.functions[c.lower_hook.unwrap()];
        assert!(own.body.contains(&Inst::Call { func: bid, args: 1 }), "base.lower çağrısı base$lower'a gitmeli");
    }

    #[test]
    fn base_yoksa_e0047() {
        let e = contract_ir("contract w { lower(f) { return base.lower(f) } }", None).unwrap_err();
        assert_eq!(e.code, "E0047");
        let base = contract_ir("contract w { lower(f) { return f } }", None).unwrap();
        let e = contract_ir("contract w extends w { lower(f) { return base.parse(f) } }", Some(&base)).unwrap_err();
        assert_eq!(e.code, "E0047", "alttaki parse yazmamış");
    }

    #[test]
    fn kanca_kalitilir() {
        let base = contract_ir("contract w { parse(c) { return c } lower(f) { return f } }", None).unwrap();
        let c = contract_ir("contract w extends w { lower(f) { return 1 } }", Some(&base)).unwrap();
        assert!(c.parse_hook.is_some(), "parse alttakinden gelmeli");
        let lower_only = contract_ir("contract w extends w { }", Some(&base)).unwrap();
        assert!(lower_only.lower_hook.is_some());
    }

    #[test]
    fn lower_hic_yok_e0045() {
        let e = contract_ir("contract w { keywords [w] }", None).unwrap_err();
        assert_eq!(e.code, "E0045");
    }

    // ---- M4 Görev 3: program kancası ----

    #[test]
    fn program_kancasi_ir() {
        let c = contract_ir("contract t { program(p) { return 0 } }", None).unwrap();
        let id = c.program_hook.expect("program kancası IR'da olmalı");
        assert!(c.lower_hook.is_none(), "lower yazılmadı");
        assert_eq!(c.module.functions[id].name, "program");
        assert_eq!(c.module.functions[id].params, 1);
    }

    #[test]
    fn program_kancasi_kalitimi() {
        let base = contract_ir("contract t { program(p) { return 0 } }", None).unwrap();
        let c = contract_ir("contract t extends t { lower(f) { return f } }", Some(&base)).unwrap();
        let id = c.program_hook.expect("program alttakinden gelmeli");
        assert_eq!(c.module.functions[id].name, "base$program");
        assert!(c.lower_hook.is_some());
    }

    #[test]
    fn base_program_cagrisi() {
        let base = contract_ir("contract t { program(p) { return 0 } }", None).unwrap();
        let c = contract_ir("contract t extends t { program(p) { return base.program(p) } }", Some(&base)).unwrap();
        let bid = c.module.functions.iter().position(|f| f.name == "base$program").expect("base$program modülde olmalı");
        let own = &c.module.functions[c.program_hook.unwrap()];
        assert_eq!(own.name, "program", "kendi program kancası alttakini gölgelemeli");
        assert!(own.body.contains(&Inst::Call { func: bid, args: 1 }), "base.program çağrısı base$program'a gitmeli");
    }

    #[test]
    fn base_program_yok_e0047() {
        let e = contract_ir("contract t { program(p) { return base.program(p) } }", None).unwrap_err();
        assert_eq!(e.code, "E0047", "alttaki kontrat yok");
        let base = contract_ir("contract t { lower(f) { return f } }", None).unwrap();
        let e = contract_ir("contract t extends t { program(p) { return base.program(p) } }", Some(&base)).unwrap_err();
        assert_eq!(e.code, "E0047", "alttaki program yazmamış");
    }

    #[test]
    fn ne_lower_ne_program_e0045() {
        let e = contract_ir("contract t { keywords [t] parse(c) { return c } }", None).unwrap_err();
        assert_eq!(e.code, "E0045");
        assert!(e.message.contains("lower") && e.message.contains("program"), "mesaj iki kancayı da anmalı: {}", e.message);
        let base = contract_ir("contract t { program(p) { return 0 } }", None).unwrap();
        assert!(contract_ir("contract t extends t { }", Some(&base)).is_ok(), "kalıtılan program yeterli");
    }

    #[test]
    fn uygulama_kodunda_meta_hala_e0040() {
        // Uygulama yolu (`lower`) kontrat çağrılarını indirmez.
        assert!(parse("fn main() { return meta.int(1) }").is_err());
    }


    // ---- M4 Görev 1: çekirdek dışı kalanlar ve tampon ----

    fn hata(src: &str) -> Diagnostic {
        lower_src(src).unwrap_err()
    }

    #[test]
    fn tur_isareti_e0052() {
        for (src, line, col) in [
            ("fn main() {\n let x: u32 = 1\n}", 2, 9),
            ("fn f(a: u32) { }\nfn main() { }", 1, 9),
            ("fn f() -> u64 { }\nfn main() { }", 1, 11),
            ("static s: u32\nfn main() { }", 1, 11),
            ("fn main() {\n let h: Header\n}", 2, 9),
        ] {
            let e = hata(src);
            assert_eq!((e.code, e.span), ("E0052", Some(Span::new(line, col))), "{src}");
            assert!(e.message.contains("types"), "ipucu `types` anmalı: {}", e.message);
        }
    }

    #[test]
    fn alan_indeks_as_e0053() {
        for (src, tur, col) in [
            ("fn main() { return h.n }", "`.` alan erişimi", 20),
            ("fn main() { return x[1] }", "`[]` indeks", 20),
            ("fn main() { return 1 as u8 }", "`as` dönüşümü", 20),
            ("fn main() { h.n = 1 }", "`.` alan erişimi", 13),
            ("fn main() { x[0] = 1 }", "`[]` indeks", 13),
        ] {
            let e = hata(src);
            assert_eq!(e.code, "E0053", "{src}");
            assert!(e.message.contains(tur), "mesaj `{tur}` içermeli: {}", e.message);
            assert!(e.message.contains("types"), "ipucu `types` anmalı: {}", e.message);
            assert_eq!(e.span.map(|s| s.col), Some(col), "{src}");
        }
    }

    #[test]
    fn bolme_e0006_ipuclu() {
        for (src, op) in [("fn main() { return 4 / 2 }", '/'), ("fn main() { return 4 % 2 }", '%')] {
            let e = hata(src);
            assert_eq!(e.code, "E0006");
            assert!(e.message.contains(op) && e.message.contains("types"), "mesaj işleci ve `types`'ı anmalı: {}", e.message);
        }
    }

    #[test]
    fn bildirim_e0054() {
        let mut p = parse("fn main() { }").unwrap();
        let at = Span::new(3, 1);
        p.decls.push(ast::Decl { keyword: "struct".into(), contract: "types".into(), form: ast::Form::Int(0, at), public: false, span: at });
        let e = lower(&p, &Config::default()).unwrap_err();
        assert_eq!((e.code, e.span), ("E0054", Some(at)));
        assert!(e.message.contains("struct") && e.message.contains("types"), "kelime ve kontrat anılmalı: {}", e.message);
    }

    #[test]
    fn tampon_indirme() {
        let m = lower_src("fn main() {\n let a = 1\n let b[12]\n return b\n}").unwrap();
        let f = &m.functions[0];
        assert_eq!(f.locals, 3, "a için 1, b[12] için ⌈12/8⌉ = 2 yuva");
        assert_eq!(
            f.body,
            vec![
                Inst::PushInt(1), Inst::StoreLocal(0),
                Inst::PushInt(0), Inst::StoreLocal(1),
                Inst::PushInt(0), Inst::StoreLocal(2),
                Inst::AddrLocal(2), Inst::Return,
            ],
            "tampon sıfırlanmalı; adı en düşük adres (son yuva) olmalı"
        );
        // Tampondan sonra gelen let yeni yuva alır.
        let m = lower_src("fn main() {\n let b[8]\n let c = 2\n return c\n}").unwrap();
        assert_eq!(m.functions[0].locals, 2);
        assert_eq!(m.functions[0].body[2..4], [Inst::PushInt(2), Inst::StoreLocal(1)]);
        assert_eq!(code_of("fn main() {\n let b[8]\n let b = 1\n}"), "E0008");
    }

    #[test]
    fn tampon_atanamaz() {
        assert_eq!(code_of("fn main() {\n let b[8]\n b = 1\n}"), "E0036");
        assert_eq!(code_of("fn main() {\n let b[8]\n return &b\n}"), "E0036");
    }

    #[test]
    fn addr_alan_indeks_e0053() {
        for (src, col) in [("fn main() { return &h.n }", 20), ("fn main() { return &x[1] }", 20)] {
            let e = hata(src);
            assert_eq!(e.code, "E0053", "{src}");
            assert!(e.message.contains("`&` alan/indeks adresi"), "mesaj biçimi anmalı: {}", e.message);
            assert!(e.message.contains("types"), "ipucu `types` anmalı: {}", e.message);
            assert_eq!(e.span.map(|s| s.col), Some(col), "konum `&` olmalı: {src}");
        }
    }

    // ---- B0: IR konumları ----

    #[test]
    fn spans_body_ile_ayni_uzunlukta() {
        let src = "fn topla(a, b) {\n    if a < b && b != 0 {\n        return udiv(a, b)\n    }\n    let t[16]\n    store8(t, 1)\n    return load8(t) || a\n}\nfn main() {\n    syscall(1, 1, \"x\", 1)\n    return topla(1, 2)\n}\n";
        let m = lower_src(src).unwrap();
        for f in &m.functions {
            assert_eq!(f.spans.len(), f.body.len(), "`{}` fonksiyonunda her komutun bir konumu olmalı", f.name);
        }
        let c = contract_ir("contract t {\n  lower(f) {\n    return meta.int(5)\n  }\n}\n", None).unwrap();
        for f in &c.module.functions {
            assert_eq!(f.spans.len(), f.body.len(), "kontrat IR'ında da `{}` konum taşımalı", f.name);
        }
    }

    #[test]
    fn spans_dogru_satiri_gosterir() {
        // 3. satırdaki `return load8(0)`: PushInt(0), Load(W8), Return — üçü de satır 3.
        let src = "fn main() {\n    let x = 1\n    return load8(0)\n}\n";
        let f = &lower_src(src).unwrap().functions[0];
        assert_eq!(f.body[2..], [Inst::PushInt(0), Inst::Load(Width::W8), Inst::Return], "beklenen IR");
        for (i, s) in f.spans.iter().enumerate().skip(2) {
            assert_eq!(s.line, 3, "{}. komut ({:?}) satır 3'ü göstermeli", i, f.body[i]);
        }
        assert_eq!(f.spans[0].line, 2, "`let x = 1` satır 2");
        assert_eq!(f.spans[1].line, 2, "StoreLocal satır 2");
        // `load8` komutu çağrının sütununu (5. değil, `load8`'in başladığı yeri) taşır.
        assert_eq!(f.spans[3].col, 12, "Load, `load8(` çağrısının konumunu taşımalı");
    }
}
