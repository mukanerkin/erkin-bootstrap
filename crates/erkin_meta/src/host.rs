//! Meta API'nin (tasarım §7) genişletici tarafı: tutamaç arenası ve `MetaHost`.

use crate::vm::{Memory, MetaHost};
use erkin_core::ir::MetaFn;
use crate::program::{self, Node, BUILT};
use erkin_syntax::ast::{BinOp, Expr, FileInfo, Form, Stmt, TypeExpr};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::parser::Cursor;
use erkin_syntax::span::Span;
use std::cell::Cell;
use std::collections::HashMap;

/// Arena girdisi. Tutamaç = 1 tabanlı indeks; 0 boş anlamına gelir.
#[derive(Debug, Clone)]
pub enum Item {
    Cursor,
    Expr(Expr),
    Stmt(Stmt),
    Block(Vec<Stmt>),
    Name(String, Span),
    Label(String),
    List(Vec<u64>),
    /// `meta.map()` tablosu.
    Map(Table),
    /// `meta.parse_type` ile okunan tür ifadesi.
    Type(TypeExpr),
    /// `program` kancasının düğüm ağacındaki bir düğüm (`crate::program`).
    Node(Node),
}

/// Tablo anahtarı: ad/etiket tutamaçları metinleriyle, öbür sayılar değerleriyle karşılaştırılır.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MapKey {
    Int(u64),
    Text(String),
}

/// `meta.map()` tablosu. Anahtarlar ayrıca ekleme sırasıyla tutulur: `map_keys` bu
/// sırayla döner, böylece `HashMap` gezinme sırası hiçbir çıktıya sızmaz.
#[derive(Debug, Clone, Default)]
pub struct Table {
    values: HashMap<MapKey, u64>,
    order: Vec<MapKey>,
}

impl Table {
    fn get(&self, k: &MapKey) -> Option<u64> {
        self.values.get(k).copied()
    }

    fn has(&self, k: &MapKey) -> bool {
        self.values.contains_key(k)
    }

    /// Var olan anahtara yazmak sırayı değiştirmez.
    fn set(&mut self, k: MapKey, v: u64) {
        if self.values.insert(k.clone(), v).is_none() {
            self.order.push(k);
        }
    }
}

/// Tutamaçlar bu bitle etiketlenir; VM belleği bu büyüklüğe ulaşamadığı için bir dize
/// adresi hiçbir tutamaçla çakışamaz. Boş tutamaç 0'dır.
const TAG: u64 = 1 << 62;

/// Çekirdek işleçleri (tasarım §7).
const BINOPS: [(&str, BinOp); 16] = [
    ("+", BinOp::Add),
    ("-", BinOp::Sub),
    ("*", BinOp::Mul),
    ("&", BinOp::And),
    ("|", BinOp::Or),
    ("^", BinOp::Xor),
    ("<<", BinOp::Shl),
    (">>", BinOp::Shr),
    ("==", BinOp::Eq),
    ("!=", BinOp::Ne),
    ("<", BinOp::Lt),
    ("<=", BinOp::Le),
    (">", BinOp::Gt),
    (">=", BinOp::Ge),
    ("&&", BinOp::LogAnd),
    ("||", BinOp::LogOr),
];

pub(crate) fn expr_span(e: &Expr) -> Span {
    match e {
        Expr::Int(_, s)
        | Expr::Str(_, s)
        | Expr::Name(_, s)
        | Expr::AddrOf(_, s)
        | Expr::AddrOfPlace { span: s, .. }
        | Expr::Call { span: s, .. }
        | Expr::Unary { span: s, .. }
        | Expr::Binary { span: s, .. }
        | Expr::QualCall { span: s, .. }
        | Expr::Field { span: s, .. }
        | Expr::Index { span: s, .. }
        | Expr::Cast { span: s, .. } => *s,
    }
}

/// Tek bir genişletmenin meta API'si: kendi arenası vardır, `new_name`/`new_label`
/// sayacı ise genişletici boyunca paylaşılır.
pub struct Host<'x, 'a, 'h> {
    contract: &'x str,
    at: Span,
    counter: &'x Cell<u64>,
    /// Her girdi kaynak konumuyla: `parse_*` ile okunanlar kendi konumunu, kurulanlar `at`'i taşır.
    arena: Vec<(Item, Span)>,
    cur: Option<&'x mut Cursor<'a, 'h>>,
    /// `Some(katman)`: `program` kancası modu; düğüm işlevleri ve `layer()` açıktır.
    layer: Option<u64>,
    /// Birleşik programın dosya tablosu (indeks = `Span.file`); tek dosyada boş.
    files: Vec<FileInfo>,
    /// `(i, j)`: i. dosya `use <j'nin modülü>` yazmış (program kancasında).
    uses: Vec<(usize, usize)>,
}

impl<'x, 'a, 'h> Host<'x, 'a, 'h> {
    /// `cur` verilmezse okuma işlevleri (`parse_*`, `expect_*`, ...) E0045 verir.
    pub fn new(contract: &'x str, at: Span, counter: &'x Cell<u64>, cur: Option<&'x mut Cursor<'a, 'h>>) -> Self {
        Host { contract, at, counter, arena: vec![(Item::Cursor, at)], cur, layer: None, files: Vec::new(), uses: Vec::new() }
    }

    /// `program` kancası modu: imleç yoktur; kurulan öğeler geçici `BUILT` konumunu
    /// taşır ve `replace` ile yerleştikleri düğümün konumunu alır.
    pub fn for_program(contract: &'x str, counter: &'x Cell<u64>, layer: u64) -> Self {
        Host { contract, at: BUILT, counter, arena: Vec::new(), cur: None, layer: Some(layer), files: Vec::new(), uses: Vec::new() }
    }

    /// Kontratın adı.
    pub(crate) fn contract(&self) -> &str {
        self.contract
    }

    /// Kancayı tetikleyen kelimenin konumu.
    pub(crate) fn at(&self) -> Span {
        self.at
    }

    /// `parse` kancasının döndürdüğü öğeyi üst seviye biçime çevirir (tasarım §4).
    pub fn take_form(&self, h: u64) -> Result<Form, Diagnostic> {
        self.form_at(h, 0)
    }

    fn form_at(&self, h: u64, depth: usize) -> Result<Form, Diagnostic> {
        if h & TAG == 0 {
            return Ok(Form::Int(h, self.at));
        }
        let expected = "biçim öğesi (sayı, ad, ifade, tür, liste ya da blok)";
        // Kendini içeren liste sonsuz biçim olurdu; derinlik arena boyunu aşamaz.
        if depth > self.arena.len() {
            return Err(self.bad("parse", expected, h));
        }
        match self.entry(h) {
            Some((Item::Name(n, sp), _)) => Ok(Form::Name(n.clone(), *sp)),
            Some((Item::Expr(e), _)) => Ok(Form::Expr(e.clone())),
            Some((Item::Type(t), _)) => Ok(Form::Type(t.clone())),
            Some((Item::Block(b), sp)) => Ok(Form::Block(b.clone(), *sp)),
            Some((Item::List(v), sp)) => {
                let parts = v.iter().map(|&x| self.form_at(x, depth + 1)).collect::<Result<_, _>>()?;
                Ok(Form::List(parts, *sp))
            }
            _ => Err(self.bad("parse", expected, h)),
        }
    }

    // ---- düğüm ağacı erişimi (`crate::program`) ----

    pub(crate) fn alloc_at(&mut self, item: Item, span: Span) -> u64 {
        self.arena.push((item, span));
        TAG | self.arena.len() as u64
    }

    /// Düğüm ve konumu; düğüm olmayan tutamaçta `None`.
    pub(crate) fn node(&self, h: u64) -> Option<(&Node, Span)> {
        match self.entry(h) {
            Some((Item::Node(n), sp)) => Some((n, *sp)),
            _ => None,
        }
    }

    pub(crate) fn node_mut(&mut self, h: u64) -> Option<&mut Node> {
        match self.index(h).and_then(|i| self.arena.get_mut(i)) {
            Some((Item::Node(n), _)) => Some(n),
            _ => None,
        }
    }

    /// Düğümün kaydını ve konumunu yerinde değiştirir (tutamaç aynı kalır).
    pub(crate) fn set_node(&mut self, h: u64, n: Node, span: Span) {
        if let Some(slot) = self.index(h).and_then(|i| self.arena.get_mut(i)) {
            *slot = (Item::Node(n), span);
        }
    }

    /// Katman (`program` modunda).
    pub(crate) fn layer(&self) -> Option<u64> {
        self.layer
    }

    /// Program kancasında birleşik programın dosya tablosu (`Program.files`).
    pub(crate) fn set_files(&mut self, files: Vec<FileInfo>) {
        self.files = files;
    }

    /// Birleşik programın `use` satırları (`Program.uses`; konumun dosyası `use` eden dosya).
    /// Dosya tablosunda olmayan modül adı (uncle bunu E0056 ile önceden reddeder) yok sayılmaz:
    /// tabloda karşılığı olmadığı için hiçbir çifte girmez ve `uses_file` 0 döner.
    pub(crate) fn set_uses(&mut self, uses: &[(String, Span)]) {
        self.uses = uses
            .iter()
            .filter_map(|(m, sp)| self.files.iter().position(|f| f.module == *m).map(|j| (sp.file as usize, j)))
            .collect();
    }

    /// `uses_file(i, j)`: i. dosya j. dosyayı görür mü. Tablo dışı indeks `None`; tek dosyada
    /// yalnız 0 geçerlidir.
    pub(crate) fn uses_file(&self, i: u64, j: u64) -> Option<bool> {
        let n = self.files.len().max(1) as u64;
        if i >= n || j >= n {
            return None;
        }
        Some(i == j || self.uses.contains(&(i as usize, j as usize)))
    }

    /// Dosyanın `@katman` adı; dosya tabloda yoksa ya da katmansızsa `None`.
    pub(crate) fn file_layer(&self, file: u32) -> Option<&str> {
        self.files.get(file as usize).and_then(|f| f.layer.as_deref())
    }

    /// Dosyanın proje köküne göre yolu (`src/nesne.erkin`); tek dosyada 0. dosya boş dizedir.
    fn file_path(&self, file: u64) -> Option<&str> {
        if self.files.is_empty() {
            return (file == 0).then_some("");
        }
        usize::try_from(file).ok().and_then(|i| self.files.get(i)).map(|f| f.path.as_str())
    }

    /// `Cursor` tutamacı (her zaman 1).
    pub fn cursor_handle(&self) -> u64 {
        TAG | 1
    }

    /// Arenaya girdi ekler, tutamacını verir; konumu `at`'tir.
    pub fn alloc(&mut self, item: Item) -> u64 {
        self.alloc_at(item, self.at)
    }

    /// Tutamacın girdisi (testler ve genişletici için).
    pub fn item(&self, h: u64) -> Option<&Item> {
        self.entry(h).map(|(i, _)| i)
    }

    fn entry(&self, h: u64) -> Option<&(Item, Span)> {
        self.index(h).and_then(|i| self.arena.get(i))
    }

    /// Etiketli tutamacın arena indeksi; etiketsiz değer tutamaç değildir.
    fn index(&self, h: u64) -> Option<usize> {
        if h & TAG == 0 {
            return None;
        }
        usize::try_from(h & !TAG).ok()?.checked_sub(1)
    }

    /// Varsayılan biçim (tasarım §3): `[parse_expr, parse_block]` listesi.
    pub fn default_form(&mut self) -> Result<u64, Diagnostic> {
        let e = self.read_expr()?;
        let b = self.read_block()?;
        Ok(self.alloc(Item::List(vec![e, b])))
    }

    /// `lower` kancasının döndürdüğü blok tutamacını deyim listesine çevirir.
    pub fn take_block(&mut self, h: u64) -> Result<Vec<Stmt>, Diagnostic> {
        match self.item(h) {
            Some(Item::Block(v)) => Ok(v.clone()),
            Some(Item::Stmt(st)) => Ok(vec![st.clone()]),
            _ => Err(self.bad("lower", "blok", h)),
        }
    }

    // ---- yardımcılar ----

    pub(crate) fn bad(&self, func: &str, expected: &str, h: u64) -> Diagnostic {
        let span = self.entry(h).map(|(_, s)| *s).unwrap_or(self.at);
        diag::bad_handle(self.contract, func, expected, Some(span))
    }


    fn cursor(&mut self, f: MetaFn, h: u64) -> Result<&mut Cursor<'a, 'h>, Diagnostic> {
        if !matches!(self.item(h), Some(Item::Cursor)) {
            return Err(self.bad(f.name(), "imleç", h));
        }
        let err = diag::meta_no_cursor(self.contract, f.name(), self.at);
        match self.cur.as_deref_mut() {
            Some(c) => Ok(c),
            None => Err(err),
        }
    }

    fn read_expr(&mut self) -> Result<u64, Diagnostic> {
        let c = self.cursor(MetaFn::ParseExpr, TAG | 1)?;
        let e = c.parse_expr()?;
        let sp = expr_span(&e);
        Ok(self.alloc_at(Item::Expr(e), sp))
    }

    fn read_block(&mut self) -> Result<u64, Diagnostic> {
        let c = self.cursor(MetaFn::ParseBlock, TAG | 1)?;
        let at = c.span();
        let b = c.parse_block()?;
        Ok(self.alloc_at(Item::Block(b), at))
    }

    /// İfade argümanı: kurulmuş ifade ya da (program kancasında) ifade düğümü.
    fn expr(&self, f: MetaFn, h: u64) -> Result<Expr, Diagnostic> {
        match self.item(h) {
            Some(Item::Expr(e)) => Ok(e.clone()),
            Some(Item::Node(n)) if n.kind.is_expr() => program::node_expr(self, h),
            _ => Err(self.bad(f.name(), "ifade", h)),
        }
    }

    /// Ad argümanı: `Name` tutamacı (`parse_ident`/`new_name`) ya da dize sabiti.
    /// Program kancasında adı olan bir düğüm de verilebilir.
    pub(crate) fn name_arg(&self, f: MetaFn, h: u64, mem: &Memory) -> Result<String, Diagnostic> {
        if h & TAG != 0 {
            return match self.item(h) {
                Some(Item::Name(n, _)) => Ok(n.clone()),
                Some(Item::Node(Node { name: Some(n), .. })) => Ok(n.clone()),
                _ => Err(self.bad(f.name(), "ad", h)),
            };
        }
        self.string(f, h, mem, "ad")
    }

    /// Etiket argümanı: `Label` tutamacı (`new_label`) ya da dize sabiti.
    fn label_arg(&self, f: MetaFn, h: u64, mem: &Memory) -> Result<String, Diagnostic> {
        if h & TAG != 0 {
            return match self.item(h) {
                Some(Item::Label(n)) => Ok(n.clone()),
                _ => Err(self.bad(f.name(), "etiket", h)),
            };
        }
        self.string(f, h, mem, "etiket")
    }

    pub(crate) fn string(&self, f: MetaFn, addr: u64, mem: &Memory, expected: &str) -> Result<String, Diagnostic> {
        if addr & TAG != 0 {
            return Err(self.bad(f.name(), expected, addr));
        }
        mem.read_cstr(addr).map(|b| String::from_utf8_lossy(&b).into_owned())
    }

    fn list(&self, f: MetaFn, h: u64) -> Result<&Vec<u64>, Diagnostic> {
        match self.item(h) {
            Some(Item::List(v)) => Ok(v),
            _ => Err(self.bad(f.name(), "liste", h)),
        }
    }

    /// Tablo anahtarı. Dize sabitleri adres olduğundan metin sayılmaz; metin anahtarı
    /// ad (`meta.name`, `parse_ident`, `new_name`) ya da etiket tutamacıyla verilir.
    /// Adı olan öğenin (ad, etiket, ad ifadesi, adlı düğüm) adı; değilse `None`.
    pub(crate) fn item_name(&self, h: u64) -> Option<String> {
        if h & TAG == 0 {
            return None;
        }
        match self.item(h) {
            Some(Item::Name(n, _))
            | Some(Item::Label(n))
            | Some(Item::Expr(Expr::Name(n, _)))
            | Some(Item::Node(Node { name: Some(n), .. })) => Some(n.clone()),
            _ => None,
        }
    }

    fn map_key(&self, f: MetaFn, k: u64) -> Result<MapKey, Diagnostic> {
        if k & TAG == 0 {
            return Ok(MapKey::Int(k));
        }
        match self.item(k) {
            Some(Item::Name(n, _))
            | Some(Item::Label(n))
            | Some(Item::Expr(Expr::Name(n, _)))
            | Some(Item::Node(Node { name: Some(n), .. })) => Ok(MapKey::Text(n.clone())),
            _ => Err(self.bad(f.name(), "tamsayı, ad ya da etiket anahtarı", k)),
        }
    }

    fn map_mut(&mut self, f: MetaFn, h: u64) -> Result<&mut Table, Diagnostic> {
        let err = self.bad(f.name(), "tablo", h);
        match self.index(h).and_then(|i| self.arena.get_mut(i)) {
            Some((Item::Map(m), _)) => Ok(m),
            _ => Err(err),
        }
    }

    /// `load`/`store` genişliği: 8, 16, 32 ya da 64.
    fn width(&self, f: MetaFn, w: u64) -> Result<u64, Diagnostic> {
        match w {
            8 | 16 | 32 | 64 => Ok(w),
            _ => Err(diag::meta_bad_width(self.contract, f.name(), w, self.at)),
        }
    }

    /// `bind_jumps(blok, kir, devam)`: bloktaki (iç içe `if` gövdeleri dahil) bütün `break`'ler
    /// `goto kir`, `continue`'lar `goto devam` olur; konumları korunur. Genişletme kipinde blok
    /// kurulmuş bir deyim listesidir, program kipinde düğüm ağacı. İç döngünün `lower`'ı önce
    /// koştuğu için onun deyimleri zaten `goto`'dur; burada yalnız kalanlar bağlanır.
    fn bind_jumps(&mut self, f: MetaFn, h: u64, kir: &str, devam: &str) -> Result<(), Diagnostic> {
        let idx = self.index(h);
        match idx.and_then(|i| self.arena.get_mut(i)) {
            Some((Item::Block(v), _)) => {
                bind_stmts(v, kir, devam);
                Ok(())
            }
            Some((Item::Stmt(st), _)) => {
                bind_stmts(std::slice::from_mut(st), kir, devam);
                Ok(())
            }
            Some((Item::Node(n), _)) if n.kind.is_stmt() => {
                program::bind_node_jumps(self, h, kir, devam);
                Ok(())
            }
            _ => Err(self.bad(f.name(), "blok", h)),
        }
    }

    /// `before_returns(blok, deyim)`: bloktaki (iç içe `if` gövdeleri dahil) her `return e`
    /// `{ let t = e; deyim; return t }` olur (`t` `new_name` gibi `$`'lı bir addır); değer
    /// deyimden önce hesaplanır. Genişletme kipinde blok kurulmuş deyim listesidir, program
    /// kipinde düğüm ağacı (orada iç `fn`'lere girilmez). `deyim` bir deyim ya da bloktur.
    fn before_returns(&mut self, f: MetaFn, h: u64, d: u64) -> Result<(), Diagnostic> {
        if let Some((Item::Node(_), _)) = self.entry(h) {
            return program::before_node_returns(self, f, h, d);
        }
        let deyim = match self.item(d) {
            Some(Item::Stmt(st)) => vec![st.clone()],
            Some(Item::Block(v)) => v.clone(),
            _ => return Err(self.bad(f.name(), "deyim ya da blok", d)),
        };
        let i = self.index(h);
        let (stmts, was_block) = match i.and_then(|i| self.arena.get_mut(i)) {
            Some((Item::Block(v), _)) => (std::mem::take(v), true),
            Some((Item::Stmt(st), _)) => (vec![st.clone()], false),
            _ => return Err(self.bad(f.name(), "blok", h)),
        };
        let out = wrap_returns(stmts, &deyim, &mut || self.fresh('v'));
        let item = match (was_block, out.len()) {
            (false, 1) => Item::Stmt(out.into_iter().next().expect("tek deyim")),
            _ => Item::Block(out),
        };
        let slot = i.and_then(|i| self.arena.get_mut(i)).expect("tutamaç yukarıda okundu");
        slot.0 = item;
        Ok(())
    }

    /// Program kancasının adları `p` önekiyle genişletmelerinkinden ayrılır.
    pub(crate) fn fresh(&self, tag: char) -> String {
        let n = self.counter.get();
        self.counter.set(n + 1);
        let pre = if self.layer.is_some() { "p" } else { "" };
        format!("${}${pre}{}{}", self.contract, tag, n)
    }
}

/// Kullanıcıya gösterilen ad: birleştirmenin özel adı `$<modül>$<ad>` yalnız `<ad>` olarak
/// görünür. Kontrat üretimi adlar (`$<kontrat>$L3`, `$<kontrat>$v3`; program kancasında
/// `$<kontrat>$pL3`, `$<kontrat>$pv3`) olduğu gibi kalır. Kural: `$` ile başlar, ikinci `$`'tan
/// önce boş olmayan bir bölüm ve sonra boş olmayan, `$` içermeyen bir ad vardır; ad
/// `p?[Lv][0-9]+` biçimindeyse kontrat üretimidir.
pub(crate) fn user_name(n: &str) -> &str {
    let Some(rest) = n.strip_prefix('$') else { return n };
    let Some((module, ad)) = rest.split_once('$') else { return n };
    if module.is_empty() || ad.is_empty() || ad.contains('$') {
        return n;
    }
    let tail = ad.strip_prefix('p').unwrap_or(ad);
    let fresh = tail.len() > 1 && matches!(tail.as_bytes()[0], b'L' | b'v') && tail[1..].bytes().all(|b| b.is_ascii_digit());
    if fresh { n } else { ad }
}

/// `before_returns`'ün genişletme kipi: her `return e` → `let t = e`, `deyim`, `return t`
/// (yerinde üç deyim; `let` iç içe bloklarda da geçerlidir).
fn wrap_returns(stmts: Vec<Stmt>, deyim: &[Stmt], fresh: &mut dyn FnMut() -> String) -> Vec<Stmt> {
    let mut out = Vec::with_capacity(stmts.len());
    for st in stmts {
        match st {
            Stmt::Return { value, span } => {
                let t = fresh();
                out.push(Stmt::Let { name: t.clone(), ty: None, value: Some(value), span });
                out.extend(deyim.iter().cloned());
                out.push(Stmt::Return { value: Expr::Name(t, span), span });
            }
            Stmt::If { cond, then, els, span } => {
                let then = wrap_returns(then, deyim, fresh);
                let els = els.map(|e| wrap_returns(e, deyim, fresh));
                out.push(Stmt::If { cond, then, els, span });
            }
            st => out.push(st),
        }
    }
    out
}

/// Deyim listesindeki `break`/`continue`'ları (iç içe `if` gövdeleri dahil) etiketlere bağlar.
fn bind_stmts(stmts: &mut [Stmt], kir: &str, devam: &str) {
    for st in stmts {
        match st {
            Stmt::Break(span) => *st = Stmt::Goto { name: kir.to_string(), span: *span },
            Stmt::Continue(span) => *st = Stmt::Goto { name: devam.to_string(), span: *span },
            Stmt::If { then, els, .. } => {
                bind_stmts(then, kir, devam);
                if let Some(e) = els {
                    bind_stmts(e, kir, devam);
                }
            }
            _ => {}
        }
    }
}

/// Metni `adr`'ye NUL ile bitirerek yazar; `max - 1` baytta keser (`max` 0 ise hiçbir şey
/// yazmaz). Yazılan uzunluk döner.
fn write_text(mem: &mut Memory, n: &str, adr: u64, max: u64) -> Result<u64, Diagnostic> {
    if max == 0 {
        return Ok(0);
    }
    let keep = n.len().min((max - 1).min(usize::MAX as u64) as usize);
    let mut bytes = n.as_bytes()[..keep].to_vec();
    bytes.push(0);
    mem.write_bytes(adr, &bytes)?;
    Ok(keep as u64)
}

impl MetaHost for Host<'_, '_, '_> {
    fn call(&mut self, f: MetaFn, a: &[u64], mem: &mut Memory) -> Result<u64, Diagnostic> {
        let at = self.at;
        match f {
            MetaFn::ParseExpr => {
                self.cursor(f, a[0])?;
                self.read_expr()
            }
            MetaFn::ParseBlock => {
                self.cursor(f, a[0])?;
                self.read_block()
            }
            MetaFn::ParseIdent => {
                let (n, sp) = self.cursor(f, a[0])?.parse_ident()?;
                Ok(self.alloc_at(Item::Name(n, sp), sp))
            }
            MetaFn::ExpectWord => {
                let w = self.string(f, a[1], mem, "dize")?;
                self.cursor(f, a[0])?.expect_word(&w)?;
                Ok(0)
            }
            MetaFn::ExpectSymbol => {
                let w = self.string(f, a[1], mem, "dize")?;
                self.cursor(f, a[0])?.expect_symbol(&w)?;
                Ok(0)
            }
            MetaFn::PeekWord => {
                let w = self.string(f, a[1], mem, "dize")?;
                Ok(self.cursor(f, a[0])?.peek_word(&w) as u64)
            }
            MetaFn::PeekSymbol => {
                let w = self.string(f, a[1], mem, "dize")?;
                Ok(self.cursor(f, a[0])?.peek_symbol(&w) as u64)
            }
            MetaFn::SkipNewlines => {
                self.cursor(f, a[0])?.skip_newlines();
                Ok(0)
            }
            // Adın metni `adr`'ye NUL ile biter; `max - 1` baytta kesilir. Yazılan uzunluk döner.
            MetaFn::NameText => {
                let n = self.item_name(a[0]).ok_or_else(|| self.bad(f.name(), "adlı öğe", a[0]))?;
                write_text(mem, user_name(&n), a[1], a[2])
            }
            // Dosya yolu `name_text` sözleşmesiyle; yalnız program kancasında.
            MetaFn::FileText => {
                if self.layer.is_none() {
                    return Err(diag::meta_program_only(self.contract, f.name(), Some(at)));
                }
                let n = self.file_path(a[0]).ok_or_else(|| self.bad(f.name(), "dosya tablosunda bir indeks", a[0]))?.to_string();
                write_text(mem, &n, a[1], a[2])
            }
            MetaFn::Declared => {
                let n = self.name_arg(f, a[0], mem)?;
                // İmleç her zaman 1 numaralı tutamaçtır; kontrat onu argüman olarak vermez.
                self.cursor(f, TAG | 1)?;
                let cur = self.cur.as_deref().expect("cursor() imlecin var olduğunu doğruladı");
                Ok(cur.declared(&n) as u64)
            }
            MetaFn::Int => Ok(self.alloc(Item::Expr(Expr::Int(a[0], at)))),
            MetaFn::Name => {
                let n = self.name_arg(f, a[0], mem)?;
                Ok(self.alloc(Item::Expr(Expr::Name(n, at))))
            }
            MetaFn::Binary => {
                let op = self.string(f, a[0], mem, "işleç")?;
                let Some(&(_, bop)) = BINOPS.iter().find(|(s, _)| *s == op) else {
                    return Err(diag::meta_unknown_binop(self.contract, &op, self.at));
                };
                let lhs = Box::new(self.expr(f, a[1])?);
                let rhs = Box::new(self.expr(f, a[2])?);
                Ok(self.alloc(Item::Expr(Expr::Binary { op: bop, lhs, rhs, span: at })))
            }
            MetaFn::Call => {
                let name = self.string(f, a[0], mem, "ad")?;
                let mut args = Vec::new();
                for &h in self.list(f, a[1])?.clone().iter() {
                    args.push(self.expr(f, h)?);
                }
                Ok(self.alloc(Item::Expr(Expr::Call { name, args, span: at })))
            }
            MetaFn::Let => {
                let name = self.name_arg(f, a[0], mem)?;
                let value = self.expr(f, a[1])?;
                Ok(self.alloc(Item::Stmt(Stmt::Let { name, ty: None, value: Some(value), span: at })))
            }
            MetaFn::Assign => {
                let name = self.name_arg(f, a[0], mem)?;
                let value = self.expr(f, a[1])?;
                Ok(self.alloc(Item::Stmt(Stmt::Assign { name, value, span: at })))
            }
            MetaFn::ExprStmt => {
                let e = self.expr(f, a[0])?;
                Ok(self.alloc(Item::Stmt(Stmt::Expr(e))))
            }
            MetaFn::Label => {
                let name = self.label_arg(f, a[0], mem)?;
                Ok(self.alloc(Item::Stmt(Stmt::Label { name, span: at })))
            }
            MetaFn::Goto => {
                let name = self.label_arg(f, a[0], mem)?;
                Ok(self.alloc(Item::Stmt(Stmt::Goto { name, span: at })))
            }
            MetaFn::IfNotGoto => {
                let e = self.expr(f, a[0])?;
                let name = self.label_arg(f, a[1], mem)?;
                let cond = Expr::Binary { op: BinOp::Eq, lhs: Box::new(e), rhs: Box::new(Expr::Int(0, at)), span: at };
                let then = vec![Stmt::Goto { name, span: at }];
                Ok(self.alloc(Item::Stmt(Stmt::If { cond, then, els: None, span: at })))
            }
            MetaFn::Return => {
                let value = self.expr(f, a[0])?;
                Ok(self.alloc(Item::Stmt(Stmt::Return { value, span: at })))
            }
            MetaFn::Block => Ok(self.alloc(Item::Block(Vec::new()))),
            MetaFn::BlockPush => {
                let add = match self.item(a[1]) {
                    Some(Item::Stmt(st)) => vec![st.clone()],
                    Some(Item::Block(v)) => v.clone(),
                    Some(Item::Node(n)) if n.kind.is_stmt() => program::node_stmts(self, a[1])?,
                    _ => return Err(self.bad(f.name(), "deyim ya da blok", a[1])),
                };
                let target = self.index(a[0]);
                match target.and_then(|i| self.arena.get_mut(i)) {
                    Some((Item::Block(v), _)) => v.extend(add),
                    _ => return Err(self.bad(f.name(), "blok", a[0])),
                }
                Ok(a[0])
            }
            MetaFn::NewLabel => {
                let n = self.fresh('L');
                Ok(self.alloc(Item::Label(n)))
            }
            MetaFn::NewName => {
                let n = self.fresh('v');
                Ok(self.alloc(Item::Name(n, at)))
            }
            MetaFn::List => Ok(self.alloc(Item::List(Vec::new()))),
            MetaFn::ListPush => {
                self.list(f, a[0])?;
                let i = self.index(a[0]).expect("list() tutamacı doğruladı");
                if let (Item::List(v), _) = &mut self.arena[i] {
                    v.push(a[1]);
                }
                Ok(a[0])
            }
            MetaFn::ListGet => {
                let v = self.list(f, a[0])?;
                match usize::try_from(a[1]).ok().and_then(|i| v.get(i)) {
                    Some(&x) => Ok(x),
                    None => Err(diag::meta_list_index(self.contract, a[1], v.len(), self.at)),
                }
            }
            MetaFn::ListLen => Ok(self.list(f, a[0])?.len() as u64),
            MetaFn::Error => {
                let mut msg = self.string(f, a[1], mem, "dize")?;
                // `{ad}` yer tutucusu: tutamaç adı olan bir öğeyse onun adıyla değişir.
                if let Some(ad) = self.item_name(a[0]) {
                    msg = msg.replace("{ad}", user_name(&ad));
                }
                let span = self.entry(a[0]).map(|(_, s)| *s).unwrap_or(at);
                Err(diag::contract_error(self.contract, &msg, Some(span)))
            }
            MetaFn::Map => Ok(self.alloc(Item::Map(Table::default()))),
            MetaFn::MapGet => {
                let k = self.map_key(f, a[1])?;
                Ok(self.map_mut(f, a[0])?.get(&k).unwrap_or(0))
            }
            MetaFn::MapSet => {
                let k = self.map_key(f, a[1])?;
                self.map_mut(f, a[0])?.set(k, a[2]);
                Ok(0)
            }
            MetaFn::MapHas => {
                let k = self.map_key(f, a[1])?;
                Ok(self.map_mut(f, a[0])?.has(&k) as u64)
            }
            // Ekleme sırasıyla: sayı anahtarı sayı olarak, metin anahtarı `Name` tutamacı olarak.
            MetaFn::MapKeys => {
                let keys = self.map_mut(f, a[0])?.order.clone();
                let mut v = Vec::with_capacity(keys.len());
                for k in keys {
                    v.push(match k {
                        MapKey::Int(x) => x,
                        MapKey::Text(n) => self.alloc(Item::Name(n, at)),
                    });
                }
                Ok(self.alloc(Item::List(v)))
            }
            // Sayı kodları iki modda da çalışır.
            MetaFn::Kind | MetaFn::KindCode | MetaFn::Op | MetaFn::OpCode => program::code_call(self, f, a, mem),
            MetaFn::Load => {
                let w = self.width(f, a[0])?;
                let addr = self.expr(f, a[1])?;
                Ok(self.alloc(Item::Expr(Expr::Call { name: format!("load{w}"), args: vec![addr], span: at })))
            }
            MetaFn::Store => {
                let w = self.width(f, a[0])?;
                let args = vec![self.expr(f, a[1])?, self.expr(f, a[2])?];
                Ok(self.alloc(Item::Stmt(Stmt::Expr(Expr::Call { name: format!("store{w}"), args, span: at }))))
            }
            // Düğüm ağacı yalnız `program` kancasında vardır.
            MetaFn::Is
            | MetaFn::ChildCount
            | MetaFn::Child
            | MetaFn::IntValue
            | MetaFn::NameEq
            | MetaFn::OpEq
            | MetaFn::TypeOf
            | MetaFn::SetType
            | MetaFn::Replace
            | MetaFn::Layer
            | MetaFn::LayerOf
            | MetaFn::StaticData
            | MetaFn::FileOf
            | MetaFn::IsPub
            | MetaFn::UsesFile
            | MetaFn::Parent => match self.layer {
                Some(_) => program::node_call(self, f, a, mem),
                None => Err(diag::meta_program_only(self.contract, f.name(), Some(at))),
            },
            MetaFn::ParseType => {
                let t = self.cursor(f, a[0])?.parse_type()?;
                let sp = t.span();
                Ok(self.alloc_at(Item::Type(t), sp))
            }
            MetaFn::LetBuf => {
                let name = self.name_arg(f, a[0], mem)?;
                Ok(self.alloc(Item::Stmt(Stmt::LetBuf { name, size: a[1], size_const: None, span: at })))
            }
            MetaFn::BeforeReturns => {
                self.before_returns(f, a[0], a[1])?;
                Ok(0)
            }
            MetaFn::BindJumps => {
                let kir = self.label_arg(f, a[1], mem)?;
                let devam = self.label_arg(f, a[2], mem)?;
                self.bind_jumps(f, a[0], &kir, &devam)?;
                Ok(0)
            }
            // `static` deyim değil üst seviye öğedir; yalnız düğüm ağacına konabilir.
            MetaFn::StaticBuf => match self.layer {
                Some(_) => {
                    let name = self.name_arg(f, a[0], mem)?;
                    Ok(program::static_node(self, name, a[1]))
                }
                None => Err(diag::meta_program_only(self.contract, f.name(), Some(at))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erkin_core::ir::{Function, Inst, Module};
    use erkin_syntax::ast::BinOp;
    use crate::vm::Vm;

    const AT: Span = Span::new(7, 3);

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

    /// `body` ifadesini bir fonksiyon olarak koşturur; host'u VM üzerinden sürer.
    fn kos(host: &mut Host, strs: &[&str], mut body: Vec<Inst>) -> Result<u64, Diagnostic> {
        body.push(Inst::Return);
        let m = Module {
            functions: vec![Function { name: "f".into(), params: 0, locals: 0, labels: 0, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }],
            strings: strs.iter().map(|x| x.as_bytes().to_vec()).collect(),
            statics: vec![],
            main: 0,
            uses_args: false,
        };
        Vm::load(m, "deneme").unwrap().call(0, &[], host)
    }

    fn yeni(counter: &Cell<u64>) -> Host<'_, 'static, 'static> {
        Host::new("deneme", AT, counter, None)
    }

    #[test]
    fn int_ve_name() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let a = kos(&mut h, &[], mc(MetaFn::Int, vec![i(5)])).unwrap();
        assert!(matches!(h.item(a), Some(Item::Expr(Expr::Int(5, sp))) if *sp == AT), "Int(5) konumu kelimenin yeri olmalı: {:?}", h.item(a));
        let n = kos(&mut h, &["x"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        assert!(matches!(h.item(n), Some(Item::Expr(Expr::Name(x, _))) if x == "x"), "Name(x) bekleniyordu: {:?}", h.item(n));
    }

    #[test]
    fn binary_isleci() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let ok = mc(MetaFn::Binary, vec![s(0), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(2)])]);
        let b = kos(&mut h, &["<"], ok).unwrap();
        assert!(matches!(h.item(b), Some(Item::Expr(Expr::Binary { op: BinOp::Lt, .. }))), "`<` Lt olmalı: {:?}", h.item(b));
        let kotu = mc(MetaFn::Binary, vec![s(0), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(2)])]);
        let e = kos(&mut h, &["%"], kotu).unwrap_err();
        assert_eq!(e.code, "E0045", "bilinmeyen işleç E0045 olmalı: {}", e.message);
        assert!(e.message.contains('%') && e.message.contains("deneme"), "mesaj işleci ve kontratı anmalı: {}", e.message);
        assert_eq!(e.message, diag::meta_unknown_binop("deneme", "%", Span::new(1, 1)).message, "metin kurucudan gelmeli");
    }

    #[test]
    fn binary_mantiksal() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        for (ad, beklenen) in [("&&", BinOp::LogAnd), ("||", BinOp::LogOr)] {
            let e = mc(MetaFn::Binary, vec![s(0), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(0)])]);
            let b = kos(&mut h, &[ad], e).unwrap();
            assert!(
                matches!(h.item(b), Some(Item::Expr(Expr::Binary { op, .. })) if *op == beklenen),
                "`{ad}` {beklenen:?} olmalı: {:?}",
                h.item(b)
            );
        }
    }

    #[test]
    fn yanlis_tutamac_turu() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let int = mc(MetaFn::Int, vec![i(1)]);
        let e = kos(&mut h, &[], mc(MetaFn::BlockPush, vec![int, mc(MetaFn::Block, vec![])])).unwrap_err();
        assert_eq!(e.code, "E0050", "blok yerine ifade verilince E0050 olmalı: {}", e.message);
        assert!(e.message.contains("deneme") && e.message.contains("block_push"), "mesaj kontratı ve işlevi anmalı: {}", e.message);
        assert!(e.message.contains("blok"), "beklenen tür anılmalı: {}", e.message);
    }

    #[test]
    fn block_push_duzlestirir() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        // iç = block(); iç += expr_stmt(1); iç += expr_stmt(2); dış = block(); dış += iç
        let b = kos(&mut h, &[], {
            let ic = mc(MetaFn::Block, vec![]);
            let ic = mc(MetaFn::BlockPush, vec![ic, mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(1)])])]);
            let ic = mc(MetaFn::BlockPush, vec![ic, mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(2)])])]);
            let dis = mc(MetaFn::Block, vec![]);
            mc(MetaFn::BlockPush, vec![dis, ic])
        })
        .unwrap();
        let Some(Item::Block(v)) = h.item(b) else { panic!("blok bekleniyordu: {:?}", h.item(b)) };
        assert_eq!(v.len(), 2, "iç blok düzleşmeli: {v:?}");
    }

    #[test]
    fn bind_jumps_birim() {
        // Genişletme kipi: blok [if c { break }, continue] → [if c { goto kir }, goto devam]; iç
        // içe bloklar dahil. Dönüş 0; bloktaki öteki deyimler değişmez.
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let b = h.alloc(Item::Block(vec![
            Stmt::If { cond: Expr::Name("c".into(), AT), then: vec![Stmt::Break(Span::new(2, 5))], els: Some(vec![Stmt::Return { value: Expr::Int(1, AT), span: AT }]), span: AT },
            Stmt::Continue(Span::new(3, 1)),
            Stmt::Label { name: "x".into(), span: AT },
        ]));
        let kir = kos(&mut h, &[], mc(MetaFn::NewLabel, vec![])).unwrap();
        let r = kos(&mut h, &["devam"], mc(MetaFn::BindJumps, vec![i(b), i(kir), s(0)])).unwrap();
        assert_eq!(r, 0, "bind_jumps 0 döner");
        let Some(Item::Label(kir_adi)) = h.item(kir).cloned() else { panic!("etiket bekleniyordu") };
        let Some(Item::Block(v)) = h.item(b) else { panic!("blok bekleniyordu") };
        assert_eq!(
            v,
            &vec![
                Stmt::If { cond: Expr::Name("c".into(), AT), then: vec![Stmt::Goto { name: kir_adi.clone(), span: Span::new(2, 5) }], els: Some(vec![Stmt::Return { value: Expr::Int(1, AT), span: AT }]), span: AT },
                Stmt::Goto { name: "devam".into(), span: Span::new(3, 1) },
                Stmt::Label { name: "x".into(), span: AT },
            ],
            "break → goto kir, continue → goto devam (konumlar korunur)"
        );
        // Blok olmayan tutamaç E0050.
        let e = kos(&mut h, &["a", "b"], mc(MetaFn::BindJumps, vec![mc(MetaFn::Int, vec![i(1)]), s(0), s(1)])).unwrap_err();
        assert_eq!(e.code, "E0050", "blok yerine ifade E0050: {}", e.message);
        assert!(e.message.contains("bind_jumps"), "mesaj işlevi anmalı: {}", e.message);
    }

    #[test]
    fn before_returns_birim() {
        // Genişletme kipi: [if c { return 1 } else { x }, return 2] → her return'den önce deyim;
        // değer önce bir `$`'lı yerele alınır. Dönüş 0.
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let ret = |v| Stmt::Return { value: Expr::Int(v, AT), span: Span::new(v as u32, 1) };
        let b = h.alloc(Item::Block(vec![
            Stmt::If { cond: Expr::Name("c".into(), AT), then: vec![ret(1)], els: Some(vec![Stmt::Label { name: "x".into(), span: AT }]), span: AT },
            ret(2),
        ]));
        let r = kos(&mut h, &["iz"], mc(MetaFn::BeforeReturns, vec![i(b), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Call, vec![s(0), mc(MetaFn::List, vec![])])])])).unwrap();
        assert_eq!(r, 0, "before_returns 0 döner");
        let Some(Item::Block(v)) = h.item(b).cloned() else { panic!("blok bekleniyordu") };
        let iz = Stmt::Expr(Expr::Call { name: "iz".into(), args: vec![], span: AT });
        let sarili = |v: u64, t: &str| {
            let sp = Span::new(v as u32, 1);
            vec![
                Stmt::Let { name: t.to_string(), ty: None, value: Some(Expr::Int(v, AT)), span: sp },
                iz.clone(),
                Stmt::Return { value: Expr::Name(t.to_string(), sp), span: sp },
            ]
        };
        let (t1, t2) = match (&v[0], &v[1]) {
            (Stmt::If { then, .. }, Stmt::Let { name, .. }) => match &then[0] {
                Stmt::Let { name: n1, .. } => (n1.clone(), name.clone()),
                x => panic!("let bekleniyordu: {x:?}"),
            },
            x => panic!("beklenmeyen biçim: {x:?}"),
        };
        assert!(t1.contains('$') && t2.contains('$') && t1 != t2, "üretilen adlar `$`'lı ve farklı olmalı: {t1} {t2}");
        let mut bek = vec![Stmt::If { cond: Expr::Name("c".into(), AT), then: sarili(1, &t1), els: Some(vec![Stmt::Label { name: "x".into(), span: AT }]), span: AT }];
        bek.extend(sarili(2, &t2));
        assert_eq!(v, bek, "her return sarılmalı, öteki deyimler değişmemeli");
        // Tek deyimlik öğe: `return 3` bloğa dönüşür.
        let st = h.alloc(Item::Stmt(ret(3)));
        kos(&mut h, &["iz"], mc(MetaFn::BeforeReturns, vec![i(st), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Call, vec![s(0), mc(MetaFn::List, vec![])])])])).unwrap();
        assert!(matches!(h.item(st), Some(Item::Block(v)) if v.len() == 3), "tek return üç deyimlik blok olmalı: {:?}", h.item(st));
        // Return'süz blok değişmez; blok olmayan tutamaç E0050.
        let d = h.alloc(Item::Block(vec![Stmt::Label { name: "y".into(), span: AT }]));
        let z = h.alloc(Item::Block(vec![]));
        kos(&mut h, &[], mc(MetaFn::BeforeReturns, vec![i(d), i(z)])).unwrap();
        assert!(matches!(h.item(d), Some(Item::Block(v)) if *v == vec![Stmt::Label { name: "y".into(), span: AT }]), "return'süz blok değişmemeli");
        let e = kos(&mut h, &[], mc(MetaFn::BeforeReturns, vec![mc(MetaFn::Int, vec![i(1)]), i(z)])).unwrap_err();
        assert_eq!(e.code, "E0050", "blok yerine ifade E0050: {}", e.message);
        assert!(e.message.contains("before_returns"), "mesaj işlevi anmalı: {}", e.message);
        let e = kos(&mut h, &[], mc(MetaFn::BeforeReturns, vec![i(d), mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0050", "deyim yerine ifade E0050: {}", e.message);
    }

    #[test]
    fn if_not_goto_bicimi() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let l = mc(MetaFn::NewLabel, vec![]);
        let d = kos(&mut h, &[], mc(MetaFn::IfNotGoto, vec![mc(MetaFn::Int, vec![i(1)]), l])).unwrap();
        let Some(Item::Stmt(Stmt::If { cond, then, els: None, .. })) = h.item(d) else { panic!("if bekleniyordu: {:?}", h.item(d)) };
        assert!(
            matches!(cond, Expr::Binary { op: BinOp::Eq, lhs, rhs, .. } if matches!(**lhs, Expr::Int(1, _)) && matches!(**rhs, Expr::Int(0, _))),
            "koşul `e == 0` olmalı: {cond:?}"
        );
        assert!(matches!(&then[..], [Stmt::Goto { name, .. }] if name.starts_with('$')), "then = [goto $etiket] olmalı: {then:?}");
    }

    #[test]
    fn new_label_cakismaz() {
        let c = Cell::new(0);
        let mut ad = Vec::new();
        for _ in 0..2 {
            let mut h = yeni(&c);
            let l = kos(&mut h, &[], mc(MetaFn::NewLabel, vec![])).unwrap();
            let Some(Item::Label(n)) = h.item(l) else { panic!("etiket bekleniyordu") };
            ad.push(n.clone());
        }
        assert_ne!(ad[0], ad[1], "iki genişletmede etiketler farklı olmalı");
        assert!(ad[0].contains('$') && ad[0].contains("deneme"), "etiket `$` ve kontrat adını içermeli: {}", ad[0]);
        let mut h = yeni(&c);
        let v = kos(&mut h, &[], mc(MetaFn::NewName, vec![])).unwrap();
        assert!(matches!(h.item(v), Some(Item::Name(n, _)) if n.contains('$')), "new_name `$` içermeli: {:?}", h.item(v));
    }

    #[test]
    fn liste_islemleri() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let l = kos(&mut h, &[], mc(MetaFn::List, vec![])).unwrap();
        kos(&mut h, &[], mc(MetaFn::ListPush, vec![i(l), i(42)])).unwrap();
        kos(&mut h, &[], mc(MetaFn::ListPush, vec![i(l), i(7)])).unwrap();
        assert_eq!(kos(&mut h, &[], mc(MetaFn::ListLen, vec![i(l)])).unwrap(), 2, "uzunluk iki olmalı");
        assert_eq!(kos(&mut h, &[], mc(MetaFn::ListGet, vec![i(l), i(1)])).unwrap(), 7, "list_get(1) yedi olmalı");
        let e = kos(&mut h, &[], mc(MetaFn::ListGet, vec![i(l), i(2)])).unwrap_err();
        assert_eq!(e.code, "E0045", "aralık dışı indeks E0045 olmalı: {}", e.message);
        assert_eq!(e.message, diag::meta_list_index("deneme", 2, 2, Span::new(1, 1)).message, "metin kurucudan gelmeli");
    }

    #[test]
    fn hata_mesaji_kontrat_adiyla() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let e = kos(&mut h, &["gövde boş olamaz"], mc(MetaFn::Error, vec![mc(MetaFn::Int, vec![i(1)]), s(0)])).unwrap_err();
        assert_eq!(e.code, "E0045", "meta.error E0045 vermeli");
        assert!(e.message.contains("deneme") && e.message.contains("gövde boş olamaz"), "mesaj kontratı ve metni taşımalı: {}", e.message);
        assert_eq!(e.span, Some(AT), "konum tutamacın konumu olmalı");
    }

    #[test]
    fn hata_mesajinda_ad_yer_tutucusu() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let ad = mc(MetaFn::Name, vec![s(1)]);
        let e = kos(&mut h, &["`{ad}` tanımsız; {ad} yine", "sayac"], mc(MetaFn::Error, vec![ad, s(0)])).unwrap_err();
        assert_eq!(e.code, "E0045", "meta.error E0045 vermeli");
        assert!(e.message.contains("`sayac` tanımsız; sayac yine"), "{{ad}} her geçişte adla değişmeli: {}", e.message);
        // Adsız öğede metin olduğu gibi kalır.
        let e = kos(&mut h, &["`{ad}` adsız"], mc(MetaFn::Error, vec![mc(MetaFn::Int, vec![i(1)]), s(0)])).unwrap_err();
        assert!(e.message.contains("`{ad}` adsız"), "adsız öğede yer tutucu kalmalı: {}", e.message);
    }

    #[test]
    fn dize_adresi_tutamacla_karismaz() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        // Eski şemada 2 numaralı tutamaç canlı bir Name'di; sayı olarak 2 artık tutamaç değildir.
        let n = kos(&mut h, &[], mc(MetaFn::Int, vec![i(1)])).unwrap();
        let ad = kos(&mut h, &["a"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        let (n_idx, ad_idx) = (n & !(1 << 62), ad & !(1 << 62));
        assert!(ad_idx > n_idx && ad_idx >= 2, "ön koşul: canlı tutamaç indeksi 2 ve üstü");
        let e = kos(&mut h, &[], mc(MetaFn::Let, vec![i(ad_idx), mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0045", "etiketsiz sayı tutamaç sayılmamalı, adres olarak okunamayıp E0045 vermeli: {}", e.message);
        // Gerçek dize adresi ile gerçek tutamaç iki ayrı ad üretir.
        let a1 = kos(&mut h, &["xyz"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        let ln = kos(&mut h, &[], mc(MetaFn::NewName, vec![])).unwrap();
        let a2 = kos(&mut h, &[], mc(MetaFn::Name, vec![i(ln)])).unwrap();
        let ad1 = format!("{:?}", h.item(a1));
        let ad2 = format!("{:?}", h.item(a2));
        assert_ne!(ad1, ad2, "dize adı ile tutamaç adı karışmamalı");
        assert!(ad2.contains('$'), "tutamaç new_name adına çözülmeli: {ad2}");
        // Etiketli ama arenada olmayan değer E0050.
        let e = kos(&mut h, &[], mc(MetaFn::Name, vec![i((1 << 62) | 999)])).unwrap_err();
        assert_eq!(e.code, "E0050", "arenada olmayan etiketli değer E0050 olmalı: {}", e.message);
    }

    #[test]
    fn map_temel() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let m = kos(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(5), i(50)])).unwrap(), 0, "map_set 0 dönmeli");
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(5)])).unwrap(), 50, "map_get(5) 50 olmalı");
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(5)])).unwrap(), 1, "map_has(5) 1 olmalı");
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(6)])).unwrap(), 0, "olmayan anahtar 0 olmalı");
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(6)])).unwrap(), 0, "map_has(6) 0 olmalı");
        kos(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(5), i(51)])).unwrap();
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(5)])).unwrap(), 51, "map_set üzerine yazmalı");
        // Tablo olmayan tutamaç E0050.
        let l = kos(&mut h, &[], mc(MetaFn::List, vec![])).unwrap();
        let e = kos(&mut h, &[], mc(MetaFn::MapGet, vec![i(l), i(5)])).unwrap_err();
        assert_eq!(e.code, "E0050", "liste tablo değildir: {}", e.message);
    }

    #[test]
    fn map_ad_anahtari() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let m = kos(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
        let x1 = kos(&mut h, &["x"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        let x2 = kos(&mut h, &["x"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        let y = kos(&mut h, &["y"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        assert_ne!(x1, x2, "ön koşul: iki ayrı tutamaç");
        kos(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(x1), i(7)])).unwrap();
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(x2)])).unwrap(), 7, "aynı adlı tutamaç aynı anahtar olmalı");
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(y)])).unwrap(), 0, "başka ad başka anahtar");
        // Ad anahtarı tutamacın sayısal değeriyle karışmaz.
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(x1 & !(1 << 62))])).unwrap(), 0, "sayı anahtarı ad anahtarıyla karışmamalı");
        // new_label/new_name tutamaçları da metin anahtarıdır.
        let lb = kos(&mut h, &[], mc(MetaFn::NewLabel, vec![])).unwrap();
        kos(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(lb), i(3)])).unwrap();
        assert_eq!(kos(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(lb)])).unwrap(), 3, "etiket anahtarı çalışmalı");
    }

    #[test]
    fn map_yanlis_anahtar() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let m = kos(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
        let b = kos(&mut h, &[], mc(MetaFn::Block, vec![])).unwrap();
        let e = kos(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(b), i(1)])).unwrap_err();
        assert_eq!(e.code, "E0050", "blok tutamacı anahtar olamaz: {}", e.message);
        assert!(e.message.contains("map_set"), "mesaj işlevi anmalı: {}", e.message);
        let e = kos(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(b)])).unwrap_err();
        assert_eq!(e.code, "E0050", "map_has da E0050 vermeli: {}", e.message);
    }

    #[test]
    fn load_store_kurucu() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let a = kos(&mut h, &[], mc(MetaFn::Load, vec![i(32), mc(MetaFn::Int, vec![i(64)])])).unwrap();
        assert!(
            matches!(h.item(a), Some(Item::Expr(Expr::Call { name, args, span })) if name == "load32" && matches!(&args[..], [Expr::Int(64, _)]) && *span == AT),
            "load(32, a) → load32(a) olmalı: {:?}", h.item(a)
        );
        let st = kos(&mut h, &[], mc(MetaFn::Store, vec![i(8), mc(MetaFn::Int, vec![i(64)]), mc(MetaFn::Int, vec![i(1)])])).unwrap();
        assert!(
            matches!(h.item(st), Some(Item::Stmt(Stmt::Expr(Expr::Call { name, args, .. }))) if name == "store8" && matches!(&args[..], [Expr::Int(64, _), Expr::Int(1, _)])),
            "store(8, a, v) → store8(a, v) deyimi olmalı: {:?}", h.item(st)
        );
        for w in [16, 64] {
            kos(&mut h, &[], mc(MetaFn::Load, vec![i(w), mc(MetaFn::Int, vec![i(0)])])).unwrap();
        }
        let e = kos(&mut h, &[], mc(MetaFn::Load, vec![i(12), mc(MetaFn::Int, vec![i(64)])])).unwrap_err();
        assert_eq!(e.code, "E0045", "geçersiz genişlik E0045 olmalı: {}", e.message);
        assert!(e.message.contains("12"), "mesaj genişliği anmalı: {}", e.message);
        assert_eq!(e.message, diag::meta_bad_width("deneme", "load", 12, Span::new(1, 1)).message, "metin kurucudan gelmeli");
        let e = kos(&mut h, &[], mc(MetaFn::Store, vec![i(7), mc(MetaFn::Int, vec![i(64)]), mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0045", "store'da da geçersiz genişlik E0045 olmalı: {}", e.message);
        let blk = kos(&mut h, &[], mc(MetaFn::Block, vec![])).unwrap();
        let e = kos(&mut h, &[], mc(MetaFn::Load, vec![i(8), i(blk)])).unwrap_err();
        assert_eq!(e.code, "E0050", "adres ifade olmalı: {}", e.message);
    }

    #[test]
    fn program_fonksiyonu_genislemede_yasak() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let e = kos(&mut h, &["fn"], mc(MetaFn::Is, vec![i(1 << 62 | 1), s(0)])).unwrap_err();
        assert_eq!(e.code, "E0045", "is genişletmede E0045 olmalı: {}", e.message);
        assert!(e.message.contains("program") && e.message.contains("meta.is"), "mesaj `program` kancasını ve işlevi anmalı: {}", e.message);
        assert_eq!(e.span, Some(AT), "konum kelimenin yeri olmalı");
        let yasak = [
            MetaFn::Is, MetaFn::ChildCount, MetaFn::Child, MetaFn::IntValue, MetaFn::NameEq,
            MetaFn::OpEq, MetaFn::TypeOf, MetaFn::SetType, MetaFn::Replace, MetaFn::Layer,
            MetaFn::Parent, MetaFn::LayerOf, MetaFn::StaticData, MetaFn::FileOf, MetaFn::IsPub, MetaFn::FileText,
            MetaFn::UsesFile,
        ];
        for f in yasak {
            let args = (0..f.arity()).map(|_| i(0)).collect();
            let e = kos(&mut h, &[], mc(f, args)).unwrap_err();
            assert_eq!(e.code, "E0045", "`{}` genişletmede E0045 olmalı", f.name());
            assert!(e.message.contains(f.name()) && e.message.contains("program"), "mesaj işlevi anmalı: {}", e.message);
        }
    }


    // ---- M4-1b: kind, op, map_keys genişletmede ----

    #[test]
    fn kurulan_ogenin_turu_genislemede() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        assert_eq!(kos(&mut h, &[], mc(MetaFn::Kind, vec![mc(MetaFn::Int, vec![i(5)])])).unwrap(), 18, "int 18 olmalı");
        assert_eq!(kos(&mut h, &["x"], mc(MetaFn::Kind, vec![mc(MetaFn::Name, vec![s(0)])])).unwrap(), 20, "name 20 olmalı");
        assert_eq!(kos(&mut h, &[], mc(MetaFn::Kind, vec![mc(MetaFn::Block, vec![])])).unwrap(), 6, "block 6 olmalı");
        assert_eq!(kos(&mut h, &[], mc(MetaFn::Kind, vec![i(0)])).unwrap(), 0, "kind(0) 0 olmalı");
        assert_eq!(kos(&mut h, &["binary"], mc(MetaFn::KindCode, vec![s(0)])).unwrap(), 24, "kind_code genişletmede de çalışmalı");
        let ikili = mc(MetaFn::Binary, vec![s(0), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(2)])]);
        assert_eq!(kos(&mut h, &["<"], mc(MetaFn::Op, vec![ikili])).unwrap(), 11, "`<` 11 olmalı");
        assert_eq!(kos(&mut h, &["%"], mc(MetaFn::OpCode, vec![s(0)])).unwrap(), 16, "`%` 16 olmalı");
        let e = kos(&mut h, &[], mc(MetaFn::Kind, vec![mc(MetaFn::Map, vec![])])).unwrap_err();
        assert_eq!(e.code, "E0050", "tablonun türü yoktur: {}", e.message);
        let e = kos(&mut h, &[], mc(MetaFn::Op, vec![mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0050", "int'in işleci yoktur: {}", e.message);
        let e = kos(&mut h, &["yok"], mc(MetaFn::KindCode, vec![s(0)])).unwrap_err();
        assert_eq!(e.code, "E0045", "bilinmeyen tür adı E0045 olmalı: {}", e.message);
        assert_eq!(e.message, diag::meta_unknown_kind("deneme", "kind_code", "yok", Span::new(1, 1)).message, "metin kurucudan gelmeli");
    }

    /// `m` tablosunun anahtar listesi: sayılar olduğu gibi, adlar metinleriyle.
    fn anahtarlar(h: &mut Host, m: u64) -> Vec<String> {
        let l = kos(h, &[], mc(MetaFn::MapKeys, vec![i(m)])).unwrap();
        let n = kos(h, &[], mc(MetaFn::ListLen, vec![i(l)])).unwrap();
        (0..n)
            .map(|k| {
                let x = kos(h, &[], mc(MetaFn::ListGet, vec![i(l), i(k)])).unwrap();
                match h.item(x) {
                    _ if x & TAG == 0 => x.to_string(),
                    Some(Item::Name(ad, _)) => ad.clone(),
                    o => panic!("metin anahtarı Name tutamacı olmalı: {o:?}"),
                }
            })
            .collect()
    }

    #[test]
    fn map_keys_ekleme_sirasi() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let m = kos(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
        for (ad, v) in [("c", 1), ("a", 2)] {
            kos(&mut h, &[ad], mc(MetaFn::MapSet, vec![i(m), mc(MetaFn::Name, vec![s(0)]), i(v)])).unwrap();
        }
        kos(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(7), i(3)])).unwrap();
        kos(&mut h, &["b"], mc(MetaFn::MapSet, vec![i(m), mc(MetaFn::Name, vec![s(0)]), i(4)])).unwrap();
        // Var olan anahtara yeniden yazmak sırayı değiştirmez.
        kos(&mut h, &["a"], mc(MetaFn::MapSet, vec![i(m), mc(MetaFn::Name, vec![s(0)]), i(5)])).unwrap();
        assert_eq!(anahtarlar(&mut h, m), vec!["c", "a", "7", "b"], "anahtarlar ekleme sırasıyla dönmeli");
        assert_eq!(kos(&mut h, &["a"], mc(MetaFn::MapGet, vec![i(m), mc(MetaFn::Name, vec![s(0)])])).unwrap(), 5, "map_get değişmemeli");
        let l = kos(&mut h, &[], mc(MetaFn::List, vec![])).unwrap();
        let e = kos(&mut h, &[], mc(MetaFn::MapKeys, vec![i(l)])).unwrap_err();
        assert_eq!(e.code, "E0050", "liste tablo değildir: {}", e.message);
    }

    #[test]
    fn map_keys_belirlenimci() {
        let adlar: Vec<String> = (0..100).map(|k| format!("k{}", (k * 37) % 100)).collect();
        let tur = || {
            let c = Cell::new(0);
            let mut h = yeni(&c);
            let m = kos(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
            for (v, ad) in adlar.iter().enumerate() {
                kos(&mut h, &[ad.as_str()], mc(MetaFn::MapSet, vec![i(m), mc(MetaFn::Name, vec![s(0)]), i(v as u64)])).unwrap();
            }
            anahtarlar(&mut h, m)
        };
        let (bir, iki) = (tur(), tur());
        assert_eq!(bir, adlar, "sıra ekleme sırası olmalı");
        assert_eq!(bir, iki, "iki çalıştırma aynı sırayı vermeli");
    }

    #[test]
    fn parent_genislemede_yasak() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let e = kos(&mut h, &[], mc(MetaFn::Parent, vec![mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0045", "parent genişletmede E0045 olmalı: {}", e.message);
        assert!(e.message.contains("meta.parent") && e.message.contains("program"), "mesaj işlevi ve `program`'ı anmalı: {}", e.message);
        assert_eq!(e.span, Some(AT), "konum kelimenin yeri olmalı");
    }

    #[test]
    fn let_buf_ve_static_buf_genisletmede() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let b = kos(&mut h, &["t"], mc(MetaFn::LetBuf, vec![s(0), i(16)])).unwrap();
        assert!(
            matches!(h.item(b), Some(Item::Stmt(Stmt::LetBuf { name, size: 16, size_const: None, span })) if name == "t" && *span == AT),
            "let_buf(\"t\", 16) → Stmt::LetBuf olmalı: {:?}", h.item(b)
        );
        let e = kos(&mut h, &["u"], mc(MetaFn::StaticBuf, vec![s(0), i(8)])).unwrap_err();
        assert_eq!(e.code, "E0045", "static_buf genişletmede E0045 olmalı: {}", e.message);
        assert!(e.message.contains("static_buf") && e.message.contains("program"), "mesaj işlevi ve `program`'ı anmalı: {}", e.message);
        let e = kos(&mut h, &[], mc(MetaFn::ParseType, vec![i(1 << 62 | 1)])).unwrap_err();
        assert_eq!(e.code, "E0045", "imleçsiz parse_type E0045 olmalı: {}", e.message);
    }

    /// `name_text(ad, &yerel0, max)` sonucunu ve yazılan ilk dört baytı döndürür:
    /// sonuç = uzunluk << 32 | load32(adres).
    fn name_text_kos(h: &mut Host, ad_ifadesi: Vec<Inst>, adres: Vec<Inst>, max: u64, strs: &[&str]) -> Result<u64, Diagnostic> {
        use erkin_core::ir::{BinOp as IrBin, Width};
        let mut body = vec![Inst::AddrLocal(0), Inst::PushInt(0), Inst::Store(Width::W64)];
        body.extend(mc(MetaFn::NameText, vec![ad_ifadesi, adres, i(max)]));
        body.extend([Inst::PushInt(32), Inst::Bin(IrBin::Shl), Inst::AddrLocal(0), Inst::Load(Width::W32), Inst::Bin(IrBin::Or), Inst::Return]);
        let m = Module {
            functions: vec![Function { name: "f".into(), params: 0, locals: 2, labels: 0, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }],
            strings: strs.iter().map(|x| x.as_bytes().to_vec()).collect(),
            statics: vec![],
            main: 0,
            uses_args: false,
        };
        Vm::load(m, "deneme").unwrap().call(0, &[], h)
    }

    #[test]
    fn name_text_yazar_ve_keser() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let ad = || mc(MetaFn::Name, vec![s(0)]);
        let yer = || vec![Inst::AddrLocal(0)];
        let r = name_text_kos(&mut h, ad(), yer(), 8, &["abc"]).unwrap();
        assert_eq!(r >> 32, 3, "uzunluk 3 olmalı");
        assert_eq!(r & 0xFFFF_FFFF, 0x0063_6261, "`abc` ve NUL yazılmalı");
        let r = name_text_kos(&mut h, ad(), yer(), 3, &["abc"]).unwrap();
        assert_eq!(r >> 32, 2, "max 3: iki bayt ve NUL");
        assert_eq!(r & 0xFFFF_FFFF, 0x0000_6261, "`ab` ve NUL yazılmalı");
        // Adsız öğe E0050.
        let e = name_text_kos(&mut h, mc(MetaFn::Int, vec![i(1)]), yer(), 8, &[]).unwrap_err();
        assert_eq!(e.code, "E0050", "adsız öğe E0050 olmalı: {}", e.message);
        assert!(e.message.contains("meta.name_text"), "mesaj işlevi anmalı: {}", e.message);
        // Geçersiz adres: VM'in bellek teşhisi.
        let e = name_text_kos(&mut h, ad(), i(1), 8, &["abc"]).unwrap_err();
        assert_eq!(e.code, "E0045", "geçersiz adres E0045 olmalı: {}", e.message);
    }

    // ---- M5: iç önek gizleme ----

    #[test]
    fn kullanici_adi_kurali() {
        // Birleştirmenin özel adı `$<modül>$<ad>` → `<ad>`.
        assert_eq!(user_name("$nesne$yardimci"), "yardimci");
        assert_eq!(user_name("$a$b_2"), "b_2");
        // Kontrat üretimi adlar (`new_label`/`new_name`, program kancasında `p` önekli) olduğu gibi.
        for ad in ["$while$L3", "$for$v12", "$types$pL0", "$types$pv7"] {
            assert_eq!(user_name(ad), ad, "`{ad}` kontrat üretimi; kırpılmamalı");
        }
        // Önek biçiminde olmayanlar olduğu gibi.
        for ad in ["sayac", "$tek", "$$x", "$a$"] {
            assert_eq!(user_name(ad), ad, "`{ad}` iç önek biçiminde değil");
        }
        // Kırpılmış ad rakamla başlamaz ama `L`/`v` ile başlayıp rakamsız devam edebilir.
        assert_eq!(user_name("$m$Liste"), "Liste");
        assert_eq!(user_name("$m$v"), "v");
        assert_eq!(user_name("$m$pLx"), "pLx");
    }

    #[test]
    fn ic_onek_gizlenir() {
        let c = Cell::new(0);
        let mut h = yeni(&c);
        let e = kos(&mut h, &["`{ad}` tanımsız", "$nesne$yardimci"], mc(MetaFn::Error, vec![mc(MetaFn::Name, vec![s(1)]), s(0)])).unwrap_err();
        assert!(e.message.contains("`yardimci` tanımsız") && !e.message.contains('$'), "{{ad}} iç öneki göstermemeli: {}", e.message);
        let e = kos(&mut h, &["`{ad}` tanımsız", "$while$L3"], mc(MetaFn::Error, vec![mc(MetaFn::Name, vec![s(1)]), s(0)])).unwrap_err();
        assert!(e.message.contains("`$while$L3` tanımsız"), "kontrat üretimi ad olduğu gibi kalmalı: {}", e.message);
        // name_text de kullanıcının adını yazar.
        let yer = || vec![Inst::AddrLocal(0)];
        let r = name_text_kos(&mut h, mc(MetaFn::Name, vec![s(0)]), yer(), 8, &["$nesne$ab"]).unwrap();
        assert_eq!(r >> 32, 2, "yalnız `ab` yazılmalı");
        assert_eq!(r & 0xFFFF_FFFF, 0x0000_6261, "`ab` ve NUL yazılmalı");
    }
}
