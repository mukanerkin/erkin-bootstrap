//! `program` kancası (tasarım m4-turler §5): `Program` tutamaçlı bir düğüm ağacına
//! çevrilir, kancalar onu gezip `replace` ile değiştirir, sonra ağaç yeniden
//! `Program` olur. Düğüm türleri, çocuk sırası ve `replace` kuralları plan
//! 00-ortak'taki "Düğüm ağacı" tablosundadır (M4-2'nin `types` kontratıyla sözleşme).
//!
//! Silme ve blokla değiştirme kanca sürerken indeks kaydırmaz: düğüm boş/dolu bir
//! `block` olur; düzleştirme ağaç `Program`'a dönerken yapılır.

use crate::contract::ContractSet;
use crate::host::{expr_span, Host, Item};
use crate::vm::{Memory, Vm};
use erkin_core::config::Layer;
use erkin_core::ir::MetaFn;
use erkin_syntax::ast::{BinOp, Decl, Expr, FnDef, Form, Program, StaticDef, StaticInit, Stmt, TypeExpr, UnOp};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::span::Span;
use std::cell::Cell;

/// Program kancasında kurulan öğelerin geçici konumu (satırlar 1 tabanlı olduğundan
/// gerçek bir konumla karışmaz). `replace` onu değiştirilen düğümün konumuyla değiştirir.
pub(crate) const BUILT: Span = Span::new(0, 0);

/// Düğüm türü; `is(h, "ad")` adlarıyla. `kind(h)` kodu `KINDS`'teki sırasıdır (1 tabanlı).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Program,
    Fn,
    Param,
    Static,
    Decl,
    Block,
    List,
    Let,
    LetBuf,
    Assign,
    Set,
    Return,
    ExprStmt,
    If,
    Label,
    Goto,
    Raw,
    Int,
    Str,
    Name,
    Addr,
    Call,
    Unary,
    Binary,
    Field,
    Index,
    Cast,
    TypeName,
    TypePtr,
    TypeArray,
    Break,
    Continue,
}

/// Düğüm türü tablosu: `is`, `kind` ve `kind_code` yalnız bunu kullanır.
const KINDS: [(Kind, &str); 32] = [
    (Kind::Program, "program"),
    (Kind::Fn, "fn"),
    (Kind::Param, "param"),
    (Kind::Static, "static"),
    (Kind::Decl, "decl"),
    (Kind::Block, "block"),
    (Kind::List, "list"),
    (Kind::Let, "let"),
    (Kind::LetBuf, "let_buf"),
    (Kind::Assign, "assign"),
    (Kind::Set, "set"),
    (Kind::Return, "return"),
    (Kind::ExprStmt, "expr_stmt"),
    (Kind::If, "if"),
    (Kind::Label, "label"),
    (Kind::Goto, "goto"),
    (Kind::Raw, "raw"),
    (Kind::Int, "int"),
    (Kind::Str, "str"),
    (Kind::Name, "name"),
    (Kind::Addr, "addr"),
    (Kind::Call, "call"),
    (Kind::Unary, "unary"),
    (Kind::Binary, "binary"),
    (Kind::Field, "field"),
    (Kind::Index, "index"),
    (Kind::Cast, "cast"),
    (Kind::TypeName, "type_name"),
    (Kind::TypePtr, "type_ptr"),
    (Kind::TypeArray, "type_array"),
    (Kind::Break, "break"),
    (Kind::Continue, "continue"),
];

/// İşleç kodları (plan 00-ortak): `op(h)` ve `op_code("ad")` adın bu tablodaki
/// sırasıdır (1 tabanlı). Tekli `-` ikili `-` ile aynı kodu alır.
const OPS: [&str; 19] = ["+", "-", "*", "&", "|", "^", "<<", ">>", "==", "!=", "<", "<=", ">", ">=", "/", "%", "&&", "||", "~"];

/// AST işleçlerinin adları; `op_eq` ve `op` bu adlarla `OPS`'a bakar.
const UNOPS: [(&str, UnOp); 2] = [("-", UnOp::Neg), ("~", UnOp::Not)];
const BINOPS: [(&str, BinOp); 18] = [
    ("+", BinOp::Add),
    ("-", BinOp::Sub),
    ("*", BinOp::Mul),
    ("/", BinOp::Div),
    ("%", BinOp::Rem),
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

/// `replace`'in hangi düğümün yerine neyi kabul ettiği.
#[derive(PartialEq)]
enum Group {
    Expr,
    /// Deyim ya da `block` (0 siler).
    Stmt,
    /// `decl`, `static`, `fn` (0 siler).
    Top,
    Type,
    /// Yalnız aynı türden düğüm (`param`, `list`).
    Exact,
    /// Değiştirilemez (`program`).
    Root,
}

impl Kind {
    pub fn name(self) -> &'static str {
        KINDS.iter().find(|(k, _)| *k == self).map(|(_, n)| *n).unwrap_or("?")
    }

    pub fn from_name(s: &str) -> Option<Kind> {
        KINDS.iter().find(|(_, n)| *n == s).map(|(k, _)| *k)
    }

    /// `kind(h)` kodu.
    pub fn code(self) -> u64 {
        KINDS.iter().position(|(k, _)| *k == self).map_or(0, |i| i as u64 + 1)
    }

    fn group(self) -> Group {
        use Kind::*;
        match self {
            Int | Str | Name | Addr | Call | Unary | Binary | Field | Index | Cast => Group::Expr,
            Block | Let | LetBuf | Assign | Set | Return | ExprStmt | If | Label | Goto | Raw | Break | Continue => Group::Stmt,
            Decl | Static | Fn => Group::Top,
            TypeName | TypePtr | TypeArray => Group::Type,
            Param | List => Group::Exact,
            Program => Group::Root,
        }
    }

    pub fn is_expr(self) -> bool {
        self.group() == Group::Expr
    }

    /// Deyim ya da `block`.
    pub fn is_stmt(self) -> bool {
        self.group() == Group::Stmt
    }

    /// `type_of`/`set_type` alan türler.
    fn has_type(self) -> bool {
        matches!(self, Kind::Let | Kind::Param | Kind::Static | Kind::Fn | Kind::Cast)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Op {
    Un(UnOp),
    Bin(BinOp),
}

impl Op {
    fn name(self) -> Option<&'static str> {
        match self {
            Op::Un(op) => UNOPS.iter().find(|(_, o)| *o == op).map(|(s, _)| *s),
            Op::Bin(op) => BINOPS.iter().find(|(_, o)| *o == op).map(|(s, _)| *s),
        }
    }
}

/// `op(h)`/`op_code("ad")` kodu.
fn op_code(name: &str) -> Option<u64> {
    OPS.iter().position(|o| *o == name).map(|i| i as u64 + 1)
}

/// Öğenin türü: düğümler ve kurucuyla yapılmış öğeler (`meta.int`, `meta.block` …).
fn item_kind(item: &Item) -> Option<Kind> {
    Some(match item {
        Item::Node(n) => n.kind,
        Item::Expr(e) => match e {
            Expr::Int(..) => Kind::Int,
            Expr::Str(..) => Kind::Str,
            Expr::Name(..) => Kind::Name,
            Expr::AddrOf(..) | Expr::AddrOfPlace { .. } => Kind::Addr,
            Expr::Call { .. } => Kind::Call,
            Expr::Unary { .. } => Kind::Unary,
            Expr::Binary { .. } => Kind::Binary,
            Expr::Field { .. } => Kind::Field,
            Expr::Index { .. } => Kind::Index,
            Expr::Cast { .. } => Kind::Cast,
            Expr::QualCall { .. } => return None,
        },
        Item::Stmt(st) => match st {
            Stmt::Let { .. } => Kind::Let,
            Stmt::LetBuf { .. } => Kind::LetBuf,
            Stmt::Assign { .. } => Kind::Assign,
            Stmt::Set { .. } => Kind::Set,
            Stmt::Return { .. } => Kind::Return,
            Stmt::Expr(_) => Kind::ExprStmt,
            Stmt::If { .. } => Kind::If,
            Stmt::Label { .. } => Kind::Label,
            Stmt::Goto { .. } => Kind::Goto,
            Stmt::Raw { .. } => Kind::Raw,
            Stmt::Break(_) => Kind::Break,
            Stmt::Continue(_) => Kind::Continue,
        },
        Item::Block(_) => Kind::Block,
        Item::List(_) => Kind::List,
        Item::Name(..) => Kind::Name,
        Item::Type(t) => match t {
            TypeExpr::Name(..) => Kind::TypeName,
            TypeExpr::Ptr(..) => Kind::TypePtr,
            TypeExpr::Array(..) | TypeExpr::ArrayConst(..) => Kind::TypeArray,
        },
        Item::Cursor | Item::Label(_) | Item::Map(_) => return None,
    })
}

/// Öğenin işleci: `unary`/`binary` düğümü ya da kurulmuş ifadesi.
fn item_op(item: &Item) -> Option<Op> {
    match item {
        Item::Node(n) => n.op,
        Item::Expr(Expr::Unary { op, .. }) => Some(Op::Un(*op)),
        Item::Expr(Expr::Binary { op, .. }) => Some(Op::Bin(*op)),
        _ => None,
    }
}

/// Düğümün tabloda olmayan opak yükü.
#[derive(Debug, Clone, PartialEq)]
pub enum Extra {
    None,
    /// `raw` deyimi olduğu gibi.
    Raw(Stmt),
    /// `str` baytları.
    Bytes(Vec<u8>),
    /// `decl`'in sahibi kontrat.
    Owner(String),
}

/// Ağaçtaki bir düğüm. Konumu arena girdisinde durur.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub kind: Kind,
    /// "ad" sütunu (`decl` için kelime).
    pub name: Option<String>,
    /// "sayı" sütunu (`static` türlüyse `None`).
    pub int: Option<u64>,
    pub op: Option<Op>,
    /// "tür" sütunu: tür düğümü tutamacı.
    pub ty: Option<u64>,
    pub kids: Vec<u64>,
    pub extra: Extra,
    /// `Form::Int`/`Form::Name`'den geldi; dönüşte yine o biçim olur.
    pub atom: bool,
    /// Üst düğüm (`parent`); kök ve henüz yerleştirilmemiş düğüm 0.
    pub parent: u64,
    /// `pub` bayrağı (`fn`, `static`, `decl`); ağaç → AST dönüşünde geri verilir.
    pub public: bool,
}

impl Node {
    fn new(kind: Kind) -> Node {
        Node { kind, name: None, int: None, op: None, ty: None, kids: Vec::new(), extra: Extra::None, atom: false, parent: 0, public: false }
    }
}

// ---- AST → düğüm ----

/// Düğüm kurucu. `fix`: `BUILT` konumlu öğelerin alacağı konum.
struct Build<'b, 'x, 'a, 'h> {
    host: &'b mut Host<'x, 'a, 'h>,
    fix: Span,
}

impl Build<'_, '_, '_, '_> {
    /// Düğümü arenaya koyar; çocukları ve tür düğümü onu üst düğüm olarak alır.
    fn put(&mut self, n: Node, span: Span) -> u64 {
        let span = if span == BUILT { self.fix } else { span };
        let kids = n.kids.iter().copied().chain(n.ty).collect::<Vec<_>>();
        let h = self.host.alloc_at(Item::Node(n), span);
        self.host.adopt(&kids, h);
        h
    }

    fn named(&mut self, kind: Kind, name: &str, span: Span) -> u64 {
        let mut n = Node::new(kind);
        n.name = Some(name.to_string());
        self.put(n, span)
    }

    fn with_kids(&mut self, mut n: Node, kids: Vec<u64>, span: Span) -> u64 {
        n.kids = kids;
        self.put(n, span)
    }

    fn program(&mut self, p: &Program) -> Result<u64, Diagnostic> {
        let mut kids = Vec::new();
        for d in &p.decls {
            kids.push(self.decl(d)?);
        }
        for s in &p.statics {
            kids.push(self.static_def(s)?);
        }
        for f in &p.functions {
            kids.push(self.function(f)?);
        }
        Ok(self.with_kids(Node::new(Kind::Program), kids, Span::new(1, 1)))
    }

    fn decl(&mut self, d: &Decl) -> Result<u64, Diagnostic> {
        let form = self.form(&d.form)?;
        let mut n = Node::new(Kind::Decl);
        n.name = Some(d.keyword.clone());
        n.extra = Extra::Owner(d.contract.clone());
        n.public = d.public;
        Ok(self.with_kids(n, vec![form], d.span))
    }

    /// İlk değer 0. çocuktur: bayt listesi `int`'lerden bir `list`, türlü liste `list`,
    /// skaler ilk değer ifade düğümü. İlk değersiz static çocuksuzdur.
    fn static_def(&mut self, s: &StaticDef) -> Result<u64, Diagnostic> {
        let mut n = Node::new(Kind::Static);
        n.name = Some(s.name.clone());
        n.int = s.size;
        n.public = s.public;
        n.ty = s.ty.as_ref().map(|t| self.ty(t));
        let mut kids = Vec::new();
        if let Some(bytes) = &s.init {
            let items = bytes
                .iter()
                .map(|&(v, at)| {
                    let mut b = Node::new(Kind::Int);
                    b.int = Some(v);
                    self.put(b, at)
                })
                .collect();
            kids.push(self.with_kids(Node::new(Kind::List), items, s.span));
        }
        match &s.init_expr {
            Some(StaticInit::Scalar(e)) => kids.push(self.expr(e)?),
            Some(StaticInit::List(v, at)) => {
                let items = v.iter().map(|e| self.expr(e)).collect::<Result<_, _>>()?;
                kids.push(self.with_kids(Node::new(Kind::List), items, *at));
            }
            None => {}
        }
        Ok(self.with_kids(n, kids, s.span))
    }

    fn function(&mut self, f: &FnDef) -> Result<u64, Diagnostic> {
        let mut params = Vec::new();
        for ((name, ty), at) in f.params.iter().zip(&f.param_types).zip(&f.param_spans) {
            let mut n = Node::new(Kind::Param);
            n.name = Some(name.clone());
            n.ty = ty.as_ref().map(|t| self.ty(t));
            params.push(self.put(n, *at));
        }
        let list = self.with_kids(Node::new(Kind::List), params, f.span);
        let body = self.block(&f.body, f.span)?;
        let mut n = Node::new(Kind::Fn);
        n.name = Some(f.name.clone());
        n.ty = f.ret.as_ref().map(|t| self.ty(t));
        n.public = f.public;
        Ok(self.with_kids(n, vec![list, body], f.span))
    }

    fn form(&mut self, f: &Form) -> Result<u64, Diagnostic> {
        Ok(match f {
            Form::Int(v, s) => {
                let mut n = Node::new(Kind::Int);
                n.int = Some(*v);
                n.atom = true;
                self.put(n, *s)
            }
            Form::Name(x, s) => {
                let mut n = Node::new(Kind::Name);
                n.name = Some(x.clone());
                n.atom = true;
                self.put(n, *s)
            }
            Form::Expr(e) => self.expr(e)?,
            Form::Type(t) => self.ty(t),
            Form::List(v, s) => {
                let kids = v.iter().map(|x| self.form(x)).collect::<Result<_, _>>()?;
                self.with_kids(Node::new(Kind::List), kids, *s)
            }
            Form::Block(b, s) => self.block(b, *s)?,
        })
    }

    fn block(&mut self, b: &[Stmt], span: Span) -> Result<u64, Diagnostic> {
        let kids = b.iter().map(|s| self.stmt(s)).collect::<Result<_, _>>()?;
        Ok(self.with_kids(Node::new(Kind::Block), kids, span))
    }

    fn stmt(&mut self, st: &Stmt) -> Result<u64, Diagnostic> {
        Ok(match st {
            Stmt::Let { name, ty, value, span } => {
                let mut n = Node::new(Kind::Let);
                n.name = Some(name.clone());
                n.ty = ty.as_ref().map(|t| self.ty(t));
                let kids = match value {
                    Some(v) => vec![self.expr(v)?],
                    None => vec![],
                };
                self.with_kids(n, kids, *span)
            }
            // `size_const` birleştirmede çözüldü; program kancaları yalnız sayı görür.
            Stmt::LetBuf { name, size, span, .. } => {
                let mut n = Node::new(Kind::LetBuf);
                n.name = Some(name.clone());
                n.int = Some(*size);
                self.put(n, *span)
            }
            Stmt::Assign { name, value, span } => {
                let v = self.expr(value)?;
                let mut n = Node::new(Kind::Assign);
                n.name = Some(name.clone());
                self.with_kids(n, vec![v], *span)
            }
            Stmt::Set { place, value, span } => {
                let kids = vec![self.expr(place)?, self.expr(value)?];
                self.with_kids(Node::new(Kind::Set), kids, *span)
            }
            Stmt::Return { value, span } => {
                let v = self.expr(value)?;
                self.with_kids(Node::new(Kind::Return), vec![v], *span)
            }
            Stmt::Expr(e) => {
                let v = self.expr(e)?;
                self.with_kids(Node::new(Kind::ExprStmt), vec![v], expr_span(e))
            }
            Stmt::If { cond, then, els, span } => {
                let mut kids = vec![self.expr(cond)?, self.block(then, *span)?];
                if let Some(e) = els {
                    kids.push(self.block(e, *span)?);
                }
                self.with_kids(Node::new(Kind::If), kids, *span)
            }
            Stmt::Label { name, span } => self.named(Kind::Label, name, *span),
            Stmt::Goto { name, span } => self.named(Kind::Goto, name, *span),
            Stmt::Raw { span, .. } => {
                let mut n = Node::new(Kind::Raw);
                n.extra = Extra::Raw(st.clone());
                self.put(n, *span)
            }
            Stmt::Break(span) => self.put(Node::new(Kind::Break), *span),
            Stmt::Continue(span) => self.put(Node::new(Kind::Continue), *span),
        })
    }

    fn expr(&mut self, e: &Expr) -> Result<u64, Diagnostic> {
        Ok(match e {
            Expr::Int(v, s) => {
                let mut n = Node::new(Kind::Int);
                n.int = Some(*v);
                self.put(n, *s)
            }
            Expr::Str(b, s) => {
                let mut n = Node::new(Kind::Str);
                n.extra = Extra::Bytes(b.clone());
                self.put(n, *s)
            }
            Expr::Name(x, s) => self.named(Kind::Name, x, *s),
            Expr::AddrOf(x, s) => self.named(Kind::Addr, x, *s),
            // Adsız `addr`, 0. çocuk sonek zinciri (M4-3).
            Expr::AddrOfPlace { place, span } => {
                let k = self.expr(place)?;
                self.with_kids(Node::new(Kind::Addr), vec![k], *span)
            }
            Expr::Call { name, args, span } => {
                let kids = args.iter().map(|a| self.expr(a)).collect::<Result<_, _>>()?;
                let mut n = Node::new(Kind::Call);
                n.name = Some(name.clone());
                self.with_kids(n, kids, *span)
            }
            Expr::Unary { op, expr, span } => {
                let k = self.expr(expr)?;
                let mut n = Node::new(Kind::Unary);
                n.op = Some(Op::Un(*op));
                self.with_kids(n, vec![k], *span)
            }
            Expr::Binary { op, lhs, rhs, span } => {
                let kids = vec![self.expr(lhs)?, self.expr(rhs)?];
                let mut n = Node::new(Kind::Binary);
                n.op = Some(Op::Bin(*op));
                self.with_kids(n, kids, *span)
            }
            // Uygulama kodunda `meta.`/`base.` ayrıştırıcıda reddedilir; buraya gelirse aynı teşhis.
            Expr::QualCall { ns, span, .. } => return Err(diag::outside_contract(ns, *span)),
            Expr::Field { base, name, span } => {
                let b = self.expr(base)?;
                let mut n = Node::new(Kind::Field);
                n.name = Some(name.clone());
                self.with_kids(n, vec![b], *span)
            }
            Expr::Index { base, index, span } => {
                let kids = vec![self.expr(base)?, self.expr(index)?];
                self.with_kids(Node::new(Kind::Index), kids, *span)
            }
            Expr::Cast { expr, ty, span } => {
                let k = self.expr(expr)?;
                let mut n = Node::new(Kind::Cast);
                n.ty = Some(self.ty(ty));
                self.with_kids(n, vec![k], *span)
            }
        })
    }

    fn ty(&mut self, t: &TypeExpr) -> u64 {
        match t {
            TypeExpr::Name(x, s) => self.named(Kind::TypeName, x, *s),
            TypeExpr::Ptr(e, s) => {
                let k = self.ty(e);
                self.with_kids(Node::new(Kind::TypePtr), vec![k], *s)
            }
            TypeExpr::Array(e, len, s) => {
                let k = self.ty(e);
                let mut n = Node::new(Kind::TypeArray);
                n.int = Some(*len);
                self.with_kids(n, vec![k], *s)
            }
            // Birleştirme `const` boyutunu çözer; çözülmemiş ad (yalnız ön yüzü atlayan
            // çağıranlarda) sayısız `type_array` olur, kontrat boyutu 0 görmesin diye adı taşır.
            TypeExpr::ArrayConst(e, name, s) => {
                let k = self.ty(e);
                let mut n = Node::new(Kind::TypeArray);
                n.name = Some(name.clone());
                self.with_kids(n, vec![k], *s)
            }
        }
    }

    /// Düğümün derin kopyası; `BUILT` konumlar `fix` olur, öbürleri korunur.
    fn clone_node(&mut self, h: u64) -> u64 {
        let Some((n, span)) = self.host.node(h) else { return h };
        let mut n = n.clone();
        n.kids = n.kids.iter().map(|&k| self.clone_node(k)).collect();
        n.ty = n.ty.map(|t| self.clone_node(t));
        self.put(n, span)
    }
}

/// `prog`'u `host` arenasında düğüm ağacına çevirir; kök tutamacını verir.
pub(crate) fn build_program(host: &mut Host, prog: &Program) -> Result<u64, Diagnostic> {
    Build { host, fix: BUILT }.program(prog)
}

/// `bind_jumps` program kipinde: deyim düğümünün altındaki (`block` ve `if` gövdeleri)
/// `break`/`continue` düğümleri yerinde `goto` düğümü olur; tutamaç ve konum aynı kalır.
pub(crate) fn bind_node_jumps(host: &mut Host, h: u64, kir: &str, devam: &str) {
    let Some((n, _)) = host.node(h) else { return };
    let (kind, kids) = (n.kind, n.kids.clone());
    match kind {
        Kind::Break | Kind::Continue => {
            let n = host.node_mut(h).expect("düğüm yukarıda okundu");
            n.kind = Kind::Goto;
            n.name = Some(if kind == Kind::Break { kir } else { devam }.to_string());
        }
        Kind::Block => kids.iter().for_each(|&k| bind_node_jumps(host, k, kir, devam)),
        // 0. çocuk koşul ifadesidir; deyim içermez.
        Kind::If => kids.iter().skip(1).for_each(|&k| bind_node_jumps(host, k, kir, devam)),
        _ => {}
    }
}

/// `before_returns` program kipinde. `h` bir `fn` düğümüyse gövdesine, deyim düğümüyse
/// kendisine uygulanır; altında yalnız `block` ve `if` gövdelerine inilir (iç `fn`'lere ve
/// `program` kökünün altındakilere girilmez). Her `return` düğümü yerinde
/// `block { let t = e; deyim; return t }` olur; tutamacı ve konumu aynı kalır.
pub(crate) fn before_node_returns(host: &mut Host, f: MetaFn, h: u64, d: u64) -> Result<(), Diagnostic> {
    if !matches!(host.item(d), Some(Item::Node(n)) if n.kind.is_stmt()) && !matches!(host.item(d), Some(Item::Stmt(_)) | Some(Item::Block(_))) {
        return Err(host.bad(f.name(), "deyim ya da blok", d));
    }
    let Some((n, _)) = host.node(h) else { return Err(host.bad(f.name(), "blok", h)) };
    match n.kind {
        Kind::Fn => {
            let body = n.kids.get(1).copied();
            if let Some(b) = body {
                wrap_node_returns(host, b, d)?;
            }
            Ok(())
        }
        Kind::Program => Ok(()),
        k if k.is_stmt() => wrap_node_returns(host, h, d),
        _ => Err(host.bad(f.name(), "blok", h)),
    }
}

fn wrap_node_returns(host: &mut Host, h: u64, d: u64) -> Result<(), Diagnostic> {
    let Some((n, span)) = host.node(h) else { return Ok(()) };
    let (kind, kids, parent) = (n.kind, n.kids.clone(), n.parent);
    match kind {
        Kind::Block => kids.iter().try_for_each(|&k| wrap_node_returns(host, k, d)),
        // 0. çocuk koşul ifadesidir.
        Kind::If => kids.iter().skip(1).try_for_each(|&k| wrap_node_returns(host, k, d)),
        Kind::Return => {
            let t = host.fresh('v');
            let mut b = Build { host, fix: span };
            let mut let_node = Node::new(Kind::Let);
            let_node.name = Some(t.clone());
            let let_h = b.with_kids(let_node, kids.clone(), span);
            let dey = match b.host.item(d).cloned() {
                Some(Item::Node(_)) => b.clone_node(d),
                Some(Item::Stmt(st)) => b.stmt(&st)?,
                Some(Item::Block(v)) => b.block(&v, span)?,
                _ => return Err(b.host.bad("before_returns", "deyim ya da blok", d)),
            };
            let name = b.named(Kind::Name, &t, span);
            let ret = b.with_kids(Node::new(Kind::Return), vec![name], span);
            let mut blk = Node::new(Kind::Block);
            blk.kids = vec![let_h, dey, ret];
            blk.parent = parent;
            host.set_node(h, blk, span);
            host.adopt(&[let_h, dey, ret], h);
            Ok(())
        }
        _ => Ok(()),
    }
}

/// `static_buf(ad, n)`: `static ad[n]` düğümü (konumu `replace` ile gelir).
pub(crate) fn static_node(host: &mut Host, name: String, size: u64) -> u64 {
    let mut n = Node::new(Kind::Static);
    n.name = Some(name);
    n.int = Some(size);
    host.alloc_at(Item::Node(n), BUILT)
}

/// `static_data(ad, n, baytlar)`: `static ad[n] = [baytlar]` düğümü (konumu `replace` ile gelir).
fn static_data_node(host: &mut Host, name: String, size: u64, bytes: &[u64]) -> u64 {
    let mut b = Build { host, fix: BUILT };
    let items = bytes
        .iter()
        .map(|&v| {
            let mut n = Node::new(Kind::Int);
            n.int = Some(v);
            b.put(n, BUILT)
        })
        .collect();
    let list = b.with_kids(Node::new(Kind::List), items, BUILT);
    let mut n = Node::new(Kind::Static);
    n.name = Some(name);
    n.int = Some(size);
    b.with_kids(n, vec![list], BUILT)
}

// ---- düğüm → AST ----

fn node_of<'h>(host: &'h Host, h: u64) -> Result<(&'h Node, Span), Diagnostic> {
    host.node(h).ok_or_else(|| host.bad("program", "düğüm", h))
}

fn kid(host: &Host, n: &Node, h: u64, i: usize) -> Result<u64, Diagnostic> {
    n.kids.get(i).copied().ok_or_else(|| host.bad("program", &format!("`{}` düğümünün {i}. çocuğu", n.kind.name()), h))
}

fn name_of(host: &Host, n: &Node, h: u64) -> Result<String, Diagnostic> {
    n.name.clone().ok_or_else(|| host.bad("program", &format!("adlı `{}` düğümü", n.kind.name()), h))
}

pub(crate) fn node_expr(host: &Host, h: u64) -> Result<Expr, Diagnostic> {
    let (n, sp) = node_of(host, h)?;
    let k = |i| kid(host, n, h, i).and_then(|x| node_expr(host, x)).map(Box::new);
    Ok(match n.kind {
        Kind::Int => Expr::Int(n.int.unwrap_or(0), sp),
        Kind::Str => match &n.extra {
            Extra::Bytes(b) => Expr::Str(b.clone(), sp),
            _ => Expr::Str(Vec::new(), sp),
        },
        Kind::Name => Expr::Name(name_of(host, n, h)?, sp),
        Kind::Addr if n.name.is_none() && !n.kids.is_empty() => Expr::AddrOfPlace { place: k(0)?, span: sp },
        Kind::Addr => Expr::AddrOf(name_of(host, n, h)?, sp),
        Kind::Call => {
            let args = n.kids.iter().map(|&a| node_expr(host, a)).collect::<Result<_, _>>()?;
            Expr::Call { name: name_of(host, n, h)?, args, span: sp }
        }
        Kind::Unary => match n.op {
            Some(Op::Un(op)) => Expr::Unary { op, expr: k(0)?, span: sp },
            _ => return Err(host.bad("program", "tekli işleç", h)),
        },
        Kind::Binary => match n.op {
            Some(Op::Bin(op)) => Expr::Binary { op, lhs: k(0)?, rhs: k(1)?, span: sp },
            _ => return Err(host.bad("program", "ikili işleç", h)),
        },
        Kind::Field => Expr::Field { base: k(0)?, name: name_of(host, n, h)?, span: sp },
        Kind::Index => Expr::Index { base: k(0)?, index: k(1)?, span: sp },
        Kind::Cast => {
            let t = n.ty.ok_or_else(|| host.bad("program", "türlü `cast`", h))?;
            Expr::Cast { expr: k(0)?, ty: node_type(host, t)?, span: sp }
        }
        _ => return Err(host.bad("program", &format!("`{}` yerine ifade", n.kind.name()), h)),
    })
}

/// Deyim listesi: `block` düğümleri (iç içe olanlar dahil) düzleşir.
pub(crate) fn node_stmts(host: &Host, h: u64) -> Result<Vec<Stmt>, Diagnostic> {
    let (n, _) = node_of(host, h)?;
    if n.kind == Kind::Block {
        let mut out = Vec::new();
        for &x in &n.kids {
            out.extend(node_stmts(host, x)?);
        }
        return Ok(out);
    }
    Ok(vec![node_stmt(host, h)?])
}

fn node_stmt(host: &Host, h: u64) -> Result<Stmt, Diagnostic> {
    let (n, span) = node_of(host, h)?;
    let e = |i| kid(host, n, h, i).and_then(|x| node_expr(host, x));
    let ty = || n.ty.map(|t| node_type(host, t)).transpose();
    Ok(match n.kind {
        Kind::Let => {
            let value = match n.kids.first() {
                Some(&v) => Some(node_expr(host, v)?),
                None => None,
            };
            Stmt::Let { name: name_of(host, n, h)?, ty: ty()?, value, span }
        }
        Kind::LetBuf => Stmt::LetBuf { name: name_of(host, n, h)?, size: n.int.unwrap_or(0), size_const: None, span },
        Kind::Assign => Stmt::Assign { name: name_of(host, n, h)?, value: e(0)?, span },
        Kind::Set => Stmt::Set { place: e(0)?, value: e(1)?, span },
        Kind::Return => Stmt::Return { value: e(0)?, span },
        Kind::ExprStmt => Stmt::Expr(e(0)?),
        Kind::If => {
            let then = node_stmts(host, kid(host, n, h, 1)?)?;
            let els = match n.kids.get(2) {
                Some(&b) => Some(node_stmts(host, b)?),
                None => None,
            };
            Stmt::If { cond: e(0)?, then, els, span }
        }
        Kind::Label => Stmt::Label { name: name_of(host, n, h)?, span },
        Kind::Goto => Stmt::Goto { name: name_of(host, n, h)?, span },
        Kind::Raw => match &n.extra {
            Extra::Raw(st) => st.clone(),
            _ => return Err(host.bad("program", "opak `raw` deyimi", h)),
        },
        Kind::Break => Stmt::Break(span),
        Kind::Continue => Stmt::Continue(span),
        _ => return Err(host.bad("program", &format!("`{}` yerine deyim", n.kind.name()), h)),
    })
}

fn node_type(host: &Host, h: u64) -> Result<TypeExpr, Diagnostic> {
    let (n, sp) = node_of(host, h)?;
    let k = |i| kid(host, n, h, i).and_then(|x| node_type(host, x)).map(Box::new);
    Ok(match n.kind {
        Kind::TypeName => TypeExpr::Name(name_of(host, n, h)?, sp),
        Kind::TypePtr => TypeExpr::Ptr(k(0)?, sp),
        Kind::TypeArray => match (&n.name, n.int) {
            (Some(name), None) => TypeExpr::ArrayConst(k(0)?, name.clone(), sp),
            _ => TypeExpr::Array(k(0)?, n.int.unwrap_or(0), sp),
        },
        _ => return Err(host.bad("program", &format!("`{}` yerine tür", n.kind.name()), h)),
    })
}

fn node_form(host: &Host, h: u64) -> Result<Form, Diagnostic> {
    let (n, sp) = node_of(host, h)?;
    Ok(match n.kind {
        Kind::Int if n.atom => Form::Int(n.int.unwrap_or(0), sp),
        Kind::Name if n.atom => Form::Name(name_of(host, n, h)?, sp),
        Kind::List => Form::List(n.kids.iter().map(|&x| node_form(host, x)).collect::<Result<_, _>>()?, sp),
        k if k.is_stmt() => Form::Block(node_stmts(host, h)?, sp),
        k if k.group() == Group::Type => Form::Type(node_type(host, h)?),
        k if k.is_expr() => Form::Expr(node_expr(host, h)?),
        _ => return Err(host.bad("program", &format!("`{}` yerine biçim", n.kind.name()), h)),
    })
}

/// Program düzeyi: `block`lar (silinmiş öğeler) düzleşir, öğeler türüne göre ayrılır.
fn node_top(host: &Host, h: u64, out: &mut Program) -> Result<(), Diagnostic> {
    let (n, span) = node_of(host, h)?;
    match n.kind {
        Kind::Block => {
            for &x in &n.kids {
                node_top(host, x, out)?;
            }
        }
        Kind::Decl => {
            let contract = match &n.extra {
                Extra::Owner(c) => c.clone(),
                _ => String::new(),
            };
            let form = node_form(host, kid(host, n, h, 0)?)?;
            out.decls.push(Decl { keyword: name_of(host, n, h)?, contract, form, public: n.public, span });
        }
        Kind::Static => {
            let ty = n.ty.map(|t| node_type(host, t)).transpose()?;
            let (mut init, mut init_expr) = (None, None);
            if let Some(&x) = n.kids.first() {
                let (k, at) = node_of(host, x)?;
                if n.int.is_some() {
                    // Boyutlu static: `int`'lerden oluşan `list`.
                    if k.kind != Kind::List {
                        return Err(host.bad("program", "static ilk değeri olarak `list`", x));
                    }
                    let mut bytes = Vec::new();
                    for &b in &k.kids {
                        match node_of(host, b)? {
                            (Node { kind: Kind::Int, int, .. }, bs) => bytes.push((int.unwrap_or(0), bs)),
                            _ => return Err(host.bad("program", "static ilk değerinde `int`", b)),
                        }
                    }
                    init = Some(bytes);
                } else if k.kind == Kind::List {
                    let items = k.kids.iter().map(|&e| node_expr(host, e)).collect::<Result<_, _>>()?;
                    init_expr = Some(StaticInit::List(items, at));
                } else {
                    init_expr = Some(StaticInit::Scalar(node_expr(host, x)?));
                }
            }
            out.statics.push(StaticDef { name: name_of(host, n, h)?, size: n.int, size_const: None, ty, init, init_expr, public: n.public, span });
        }
        Kind::Fn => {
            let (list, _) = node_of(host, kid(host, n, h, 0)?)?;
            let (mut params, mut param_types, mut param_spans) = (Vec::new(), Vec::new(), Vec::new());
            for &x in &list.kids {
                let (pn, at) = node_of(host, x)?;
                param_spans.push(at);
                if pn.kind != Kind::Param {
                    return Err(host.bad("program", "parametre", x));
                }
                params.push(name_of(host, pn, x)?);
                param_types.push(pn.ty.map(|t| node_type(host, t)).transpose()?);
            }
            let body = node_stmts(host, kid(host, n, h, 1)?)?;
            let ret = n.ty.map(|t| node_type(host, t)).transpose()?;
            out.functions.push(FnDef { name: name_of(host, n, h)?, params, param_types, param_spans, ret, body, public: n.public, span });
        }
        _ => return Err(host.bad("program", &format!("`{}` yerine decl, static ya da fn", n.kind.name()), h)),
    }
    Ok(())
}

/// Kök düğümden `Program`; katmanlar ve genişletme kayıtları `orig`'den gelir.
pub(crate) fn take_program(host: &Host, root: u64, orig: &Program) -> Result<Program, Diagnostic> {
    let mut out = Program {
        layers: orig.layers.clone(),
        statics: Vec::new(),
        functions: Vec::new(),
        decls: Vec::new(),
        expansions: orig.expansions.clone(),
        uses: orig.uses.clone(),
        files: orig.files.clone(),
        consts: orig.consts.clone(),
    };
    let (n, _) = node_of(host, root)?;
    for &x in &n.kids.clone() {
        node_top(host, x, &mut out)?;
    }
    Ok(out)
}

// ---- meta işlevleri ----

impl Host<'_, '_, '_> {
    /// Düğümün tür adı.
    /// `kids` düğümlerinin üst düğümünü `up` yapar.
    fn adopt(&mut self, kids: &[u64], up: u64) {
        for &k in kids {
            if let Some(n) = self.node_mut(k) {
                n.parent = up;
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn kind_name(&self, h: u64) -> Option<&'static str> {
        self.node(h).map(|(n, _)| n.kind.name())
    }

    pub(crate) fn child_count(&self, h: u64) -> Result<u64, Diagnostic> {
        let (n, _) = self.node(h).ok_or_else(|| self.bad("child_count", "düğüm", h))?;
        Ok(n.kids.len() as u64)
    }

    pub(crate) fn child_of(&self, h: u64, i: u64) -> Result<u64, Diagnostic> {
        let (n, _) = self.node(h).ok_or_else(|| self.bad("child", "düğüm", h))?;
        match usize::try_from(i).ok().and_then(|i| n.kids.get(i)) {
            Some(&c) => Ok(c),
            None => Err(self.bad("child", &format!("`{}` düğümünün çocuk sayısından ({}) küçük indeks, {i} verildi", n.kind.name(), n.kids.len()), h)),
        }
    }

    fn replace(&mut self, h: u64, x: u64) -> Result<(), Diagnostic> {
        let (hk, span, up, public) = match self.node(h) {
            Some((n, sp)) => (n.kind, sp, n.parent, n.public),
            None => return Err(self.bad("replace", "düğüm", h)),
        };
        let g = hk.group();
        let expected = match g {
            Group::Expr => "ifade".to_string(),
            Group::Stmt => "deyim, blok ya da 0".to_string(),
            Group::Top => "decl, static, fn ya da 0".to_string(),
            Group::Type => "tür".to_string(),
            Group::Exact => format!("`{}` düğümü", hk.name()),
            Group::Root => "kök dışında bir düğüm".to_string(),
        };
        let wrong = |host: &Self| host.bad("replace", &format!("`{}` yerine {expected}", hk.name()), h);
        if g == Group::Root {
            return Err(wrong(self));
        }
        let mut b = Build { host: self, fix: span };
        let new = if x == 0 {
            if !matches!(g, Group::Stmt | Group::Top) {
                return Err(wrong(b.host));
            }
            b.put(Node::new(Kind::Block), span)
        } else {
            match b.host.item(x).cloned() {
                Some(Item::Node(_)) => b.clone_node(x),
                Some(Item::Expr(e)) => b.expr(&e)?,
                Some(Item::Stmt(st)) => b.stmt(&st)?,
                Some(Item::Block(v)) => b.block(&v, span)?,
                Some(Item::Type(t)) => b.ty(&t),
                _ => return Err(b.host.bad("replace", "düğüm, ifade, deyim, blok ya da tür", x)),
            }
        };
        let (mut n, nspan) = self.node(new).map(|(n, s)| (n.clone(), s)).expect("yeni düğüm az önce kuruldu");
        let ok = match g {
            Group::Top => n.kind.group() == Group::Top || (n.kind == Kind::Block && n.kids.is_empty()),
            Group::Exact => n.kind == hk,
            _ => n.kind.group() == g,
        };
        if !ok {
            return Err(wrong(self));
        }
        // `h` yerinde kalır: üst düğümü değişmez, yeni çocuklar `h`'yi üst düğüm bilir.
        n.parent = up;
        // Üst seviye öğenin yerine kurulan öğe (`static_buf`, `static_data`) `pub` bayrağını devralır.
        if g == Group::Top {
            n.public |= public;
        }
        let kids = n.kids.iter().copied().chain(n.ty).collect::<Vec<_>>();
        self.set_node(h, n, nspan);
        self.adopt(&kids, h);
        Ok(())
    }

    fn set_type(&mut self, h: u64, t: u64) -> Result<(), Diagnostic> {
        let (n, span) = match self.node(h) {
            Some((n, sp)) if n.kind.has_type() => (n.clone(), sp),
            _ => return Err(self.bad("set_type", "let, param, static, fn ya da cast düğümü", h)),
        };
        let ty = if t == 0 {
            // `cast` türsüz olamaz; boyutsuz `static`'in türü silinirse ne boyutu ne türü kalır.
            if n.kind == Kind::Cast || (n.kind == Kind::Static && n.int.is_none()) {
                return Err(self.bad("set_type", &format!("`{}` için bir tür (0 değil)", n.kind.name()), h));
            }
            None
        } else {
            let mut b = Build { host: self, fix: span };
            match b.host.item(t).cloned() {
                Some(Item::Node(tn)) if tn.kind.group() == Group::Type => Some(b.clone_node(t)),
                Some(Item::Type(te)) => Some(b.ty(&te)),
                _ => return Err(b.host.bad("set_type", "tür", t)),
            }
        };
        let node = self.node_mut(h).expect("düğüm yukarıda doğrulandı");
        node.ty = ty;
        // `static`'in boyutu ile türünden tam biri vardır.
        if node.kind == Kind::Static && ty.is_some() {
            node.int = None;
        }
        if let Some(t) = ty {
            self.adopt(&[t], h);
        }
        Ok(())
    }
}

/// Program kancasına ait meta işlevleri (`Host` yalnız `program` modunda buraya gelir).
pub(crate) fn node_call(host: &mut Host, f: MetaFn, a: &[u64], mem: &Memory) -> Result<u64, Diagnostic> {
    let fname = f.name();
    let node = |host: &Host, h: u64| -> Result<Node, Diagnostic> {
        host.node(h).map(|(n, _)| n.clone()).ok_or_else(|| host.bad(fname, "düğüm", h))
    };
    match f {
        MetaFn::Is => {
            let name = host.string(f, a[1], mem, "dize")?;
            let Some(k) = Kind::from_name(&name) else {
                return Err(diag::meta_unknown_kind(host.contract(), fname, &name, host.at()));
            };
            if a[0] == 0 {
                return Ok(0);
            }
            Ok((node(host, a[0])?.kind == k) as u64)
        }
        MetaFn::ChildCount => host.child_count(a[0]),
        MetaFn::Child => host.child_of(a[0], a[1]),
        MetaFn::IntValue => {
            let n = node(host, a[0])?;
            match n.kind {
                Kind::Int | Kind::LetBuf | Kind::Static | Kind::TypeArray => Ok(n.int.unwrap_or(0)),
                _ => Err(host.bad(fname, "int, let_buf, static ya da type_array düğümü", a[0])),
            }
        }
        MetaFn::NameEq => {
            let n = node(host, a[0])?;
            let Some(name) = n.name else {
                return Err(host.bad(fname, "adı olan bir düğüm", a[0]));
            };
            Ok((host.name_arg(f, a[1], mem)? == name) as u64)
        }
        MetaFn::OpEq => {
            let n = node(host, a[0])?;
            let want = host.string(f, a[1], mem, "işleç")?;
            let Some(op) = n.op else {
                return Err(host.bad(fname, "unary ya da binary düğümü", a[0]));
            };
            Ok((op.name() == Some(want.as_str())) as u64)
        }
        MetaFn::Parent => {
            if a[0] == 0 {
                return Ok(0);
            }
            match host.item(a[0]) {
                Some(Item::Node(n)) => Ok(n.parent),
                // Kurucuyla yapılmış, henüz yerleştirilmemiş öğe.
                Some(it) if item_kind(it).is_some() => Ok(0),
                _ => Err(host.bad(fname, "düğüm", a[0])),
            }
        }
        MetaFn::TypeOf => {
            let n = node(host, a[0])?;
            if !n.kind.has_type() {
                return Err(host.bad(fname, "let, param, static, fn ya da cast düğümü", a[0]));
            }
            Ok(n.ty.unwrap_or(0))
        }
        MetaFn::SetType => host.set_type(a[0], a[1]).map(|_| 0),
        MetaFn::Replace => host.replace(a[0], a[1]).map(|_| 0),
        MetaFn::Layer => Ok(host.layer().unwrap_or(0)),
        // Düğümün dosyasının katmanı; dosya katmansızsa (ya da tek dosyada) config katmanı.
        MetaFn::LayerOf => {
            let (_, sp) = host.node(a[0]).ok_or_else(|| host.bad(fname, "düğüm", a[0]))?;
            match host.file_layer(sp.file) {
                None => Ok(host.layer().unwrap_or(0)),
                Some(ad) => match Layer::parse(ad) {
                    Some(l) => Ok(l as u64),
                    None => Err(host.bad(fname, &format!("bilinen katmanlı dosyada düğüm (`@{ad}` tanınmıyor)"), a[0])),
                },
            }
        }
        // Düğümün dosyası (`Span.file`; tek dosyada 0).
        MetaFn::FileOf => match host.node(a[0]) {
            Some((_, sp)) => Ok(sp.file as u64),
            None => Err(host.bad(fname, "düğüm", a[0])),
        },
        // i. dosya j. dosyayı görür mü (kendisi ya da `use`); tablo dışı indeks E0050.
        MetaFn::UsesFile => match host.uses_file(a[0], a[1]) {
            Some(v) => Ok(v as u64),
            None => Err(host.bad(fname, "dosya tablosunda iki indeks", if a[0] >= a[1] { a[0] } else { a[1] })),
        },
        MetaFn::IsPub => match host.node(a[0]) {
            Some((n, _)) if matches!(n.kind, Kind::Fn | Kind::Static | Kind::Decl) => Ok(n.public as u64),
            _ => Err(host.bad(fname, "fn, static ya da decl düğümü", a[0])),
        },
        MetaFn::StaticData => {
            let name = host.name_arg(f, a[0], mem)?;
            let bytes = match host.item(a[2]) {
                Some(Item::List(v)) => v.clone(),
                _ => return Err(host.bad(fname, "bayt listesi", a[2])),
            };
            if a[1] == 0 || bytes.len() as u64 > a[1] {
                return Err(host.bad(fname, &format!("sıfırdan büyük ve bayt sayısından ({}) küçük olmayan boyut, {} verildi", bytes.len(), a[1]), a[2]));
            }
            if let Some(b) = bytes.iter().find(|&&b| b > 255) {
                return Err(host.bad(fname, &format!("0..=255 aralığında bayt, {b} verildi"), a[2]));
            }
            Ok(static_data_node(host, name, a[1], &bytes))
        }
        _ => Err(diag::meta_program_only(host.contract(), fname, None)),
    }
}

/// `kind`, `kind_code`, `op`, `op_code`: iki modda da çalışır.
pub(crate) fn code_call(host: &Host, f: MetaFn, a: &[u64], mem: &Memory) -> Result<u64, Diagnostic> {
    let fname = f.name();
    match f {
        MetaFn::Kind => {
            if a[0] == 0 {
                return Ok(0);
            }
            match host.item(a[0]).and_then(item_kind) {
                Some(k) => Ok(k.code()),
                None => Err(host.bad(fname, "düğüm", a[0])),
            }
        }
        MetaFn::KindCode => {
            let name = host.string(f, a[0], mem, "dize")?;
            match Kind::from_name(&name) {
                Some(k) => Ok(k.code()),
                None => Err(diag::meta_unknown_kind(host.contract(), fname, &name, host.at())),
            }
        }
        MetaFn::Op => match host.item(a[0]).and_then(item_op).and_then(Op::name).and_then(op_code) {
            Some(c) => Ok(c),
            None => Err(host.bad(fname, "unary ya da binary düğümü", a[0])),
        },
        MetaFn::OpCode => {
            let name = host.string(f, a[0], mem, "işleç")?;
            match op_code(&name) {
                Some(c) => Ok(c),
                None => Err(diag::meta_unknown_op_code(host.contract(), &name, host.at())),
            }
        }
        _ => Err(diag::meta_not_code_fn(host.contract(), fname, host.at())),
    }
}

// ---- kancaları koşturma ----

/// `set` içinde exposed olan ve program kancası bulunan kontratları set sırasıyla koşturur.
/// layer: 0 @metal, 1 @sys, 2 @app, 3 @script.
pub fn run_program_hooks(set: &ContractSet, prog: Program, layer: u64) -> Result<Program, Diagnostic> {
    run_program_hooks_limited(set, prog, layer, crate::vm::PROGRAM_STEP_LIMIT)
}

/// `run_program_hooks`, adım sınırı `limit` ile (testler için).
pub(crate) fn run_program_hooks_limited(set: &ContractSet, mut prog: Program, layer: u64, limit: u64) -> Result<Program, Diagnostic> {
    // `new_name`/`new_label` sayacı bütün kancalar boyunca paylaşılır.
    let counter = Cell::new(0);
    for (i, c) in set.contracts.iter().enumerate() {
        let Some(hook) = c.program_hook else { continue };
        if !set.exposed.get(i).copied().unwrap_or(false) {
            continue;
        }
        // Her kanca kendi VM'i ve kendi arenasıyla koşar.
        let mut vm = Vm::load(c.module.clone(), &c.name)?;
        let mut host = Host::for_program(&c.name, &counter, layer);
        host.set_files(prog.files.clone());
        host.set_uses(&prog.uses);
        let root = build_program(&mut host, &prog)?;
        // Kurulan öğenin geçici konumu teşhise sızmaz.
        let konum = |mut e: Diagnostic| {
            if e.span == Some(BUILT) {
                e.span = None;
            }
            e
        };
        vm.call_limited(hook, &[root], &mut host, limit).map_err(konum)?;
        prog = take_program(&host, root, &prog).map_err(konum)?;
    }
    Ok(prog)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::LoadedContract;
    use crate::expand::Expander;
    use erkin_core::ir::{BinOp as IrOp, Function, Inst, MetaFn, Module};
    use erkin_syntax::ast::{BinOp, Expr, FileInfo, Form, Stmt, StaticDef, TypeExpr};
    use erkin_syntax::parser::{parse, parse_with};
    use erkin_syntax::span::Span;
    use std::cell::Cell;
    use std::collections::HashMap;

    // ---- elle IR yazma yardımcıları ----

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
    fn p(n: u32) -> Vec<Inst> {
        vec![Inst::LoadParam(n)]
    }
    fn st(n: u32, mut e: Vec<Inst>) -> Vec<Inst> {
        e.push(Inst::StoreLocal(n));
        e
    }
    fn drop_(mut e: Vec<Inst>) -> Vec<Inst> {
        e.push(Inst::Drop);
        e
    }
    fn ret(mut e: Vec<Inst>) -> Vec<Inst> {
        e.push(Inst::Return);
        e
    }
    fn cl(func: usize, args: Vec<Vec<Inst>>) -> Vec<Inst> {
        let n = args.len() as u32;
        let mut v: Vec<Inst> = args.into_iter().flatten().collect();
        v.push(Inst::Call { func, args: n });
        v
    }
    fn bin(op: IrOp, a: Vec<Inst>, b: Vec<Inst>) -> Vec<Inst> {
        let mut v = a;
        v.extend(b);
        v.push(Inst::Bin(op));
        v
    }
    fn lbl(n: u32) -> Vec<Inst> {
        vec![Inst::Label(n)]
    }
    fn jmp(n: u32) -> Vec<Inst> {
        vec![Inst::Jump(n)]
    }
    /// `c == 0` ise `n`'ye atlar.
    fn jz(mut c: Vec<Inst>, n: u32) -> Vec<Inst> {
        c.push(Inst::JumpIfZero(n));
        c
    }
    /// Koşul sıfırsa `meta.error(h, strings[msg])`; `lab` bu denetime ayrılmış etikettir.
    fn sart(cond: Vec<Inst>, h: Vec<Inst>, msg: usize, lab: u32) -> Vec<Inst> {
        let mut v = jz(bin(IrOp::Eq, cond, i(0)), lab);
        v.extend(drop_(mc(MetaFn::Error, vec![h, s(msg)])));
        v.push(Inst::Label(lab));
        v
    }
    fn fonk(name: &str, params: u32, locals: u32, labels: u32, body: Vec<Vec<Inst>>) -> Function {
        let body: Vec<Inst> = body.into_iter().flatten().collect();
        Function { name: name.into(), params, locals, labels, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }
    }
    /// `walk(h, e1..ek)`: önce çocukları gezer, sonra `visit(h, e1..ek)` çağırır.
    fn walker(walk: usize, visit: usize, extra: u32) -> Function {
        let ek = |h: Vec<Inst>| {
            let mut a = vec![h];
            a.extend((1..=extra).map(p));
            a
        };
        fonk("walk", 1 + extra, 1, 2, vec![
            st(0, i(0)),
            lbl(0),
            jz(bin(IrOp::Ult, l(0), mc(MetaFn::ChildCount, vec![p(0)])), 1),
            drop_(cl(walk, ek(mc(MetaFn::Child, vec![p(0), l(0)])))),
            st(0, bin(IrOp::Add, l(0), i(1))),
            jmp(0),
            lbl(1),
            drop_(cl(visit, ek(p(0)))),
            ret(i(0)),
        ])
    }
    /// Kancanın parametresinden: ilk fonksiyonun gövde bloğu (decl ve static yokken).
    fn fn_blok() -> Vec<Inst> {
        mc(MetaFn::Child, vec![mc(MetaFn::Child, vec![p(0), i(0)]), i(1)])
    }
    fn ch(h: Vec<Inst>, k: u64) -> Vec<Inst> {
        mc(MetaFn::Child, vec![h, i(k)])
    }

    fn kontrat(name: &str, functions: Vec<Function>, strings: &[&str], program: Option<usize>) -> LoadedContract {
        LoadedContract {
            name: name.into(),
            chain: vec![],
            module: Module {
                functions,
                strings: strings.iter().map(|x| x.as_bytes().to_vec()).collect(),
                statics: vec![],
                main: 0,
                uses_args: false,
            },
            parse_hook: None,
            lower_hook: None,
            program_hook: program,
            keywords: vec![],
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
    /// Tek fonksiyonlu (`program(p)`) kanca kontratı.
    fn kanca(locals: u32, labels: u32, body: Vec<Vec<Inst>>, strings: &[&str]) -> LoadedContract {
        kontrat("deneme", vec![fonk("program", 1, locals, labels, body)], strings, Some(0))
    }
    fn kos(c: LoadedContract, src: &str) -> Result<Program, Diagnostic> {
        run_program_hooks(&set_of(vec![c], vec![true]), parse(src).unwrap(), 2)
    }
    fn govde(p: &Program) -> &Vec<Stmt> {
        &p.functions[0].body
    }
    fn deger(st: &Stmt) -> &Expr {
        match st {
            Stmt::Let { value: Some(v), .. } | Stmt::Return { value: v, .. } => v,
            _ => panic!("değerli deyim bekleniyordu: {st:?}"),
        }
    }
    fn konum(e: &Expr) -> Span {
        match e {
            Expr::Int(_, s) | Expr::Name(_, s) | Expr::Call { span: s, .. } | Expr::Binary { span: s, .. } => *s,
            _ => panic!("beklenmeyen ifade: {e:?}"),
        }
    }

    const ZENGIN: &str = "static buf[16]
static sayac: u64
fn topla(a: u32, b: *u8) -> u32 {
  let x: u32 = a / 2 % 3
  let y = -x + ~b
  let t[8]
  let z: [u8; 4]
  t[0] = 1
  b.alan = x as u8
  x = topla(x, &y)
  label bas
  if x < 3 { goto bas } else if x == 4 { return 1 } else { x = 0 }
  if y { }
  raw [0x90] clobbers [rax]
  foo(\"abc\")
  t[1]
  return x
}
fn main() { return 0 }
";

    #[test]
    fn degismeyen_program_ayni() {
        let girdi = parse(ZENGIN).unwrap();
        let bos = kanca(0, 0, vec![ret(i(0))], &[]);
        assert_eq!(kos(bos, ZENGIN).unwrap(), girdi, "boş kanca programı değiştirmemeli");
        // Her düğümü kendisiyle değiştiren gezgin de aynı programı vermeli.
        let visit = fonk("visit", 1, 0, 1, vec![
            // kök değilse 0'a atla ve kendisiyle değiştir
            jz(mc(MetaFn::Is, vec![p(0), s(0)]), 0),
            ret(i(0)),
            lbl(0),
            drop_(mc(MetaFn::Replace, vec![p(0), p(0)])),
            ret(i(0)),
        ]);
        let c = kontrat("deneme", vec![fonk("program", 1, 0, 0, vec![ret(cl(1, vec![p(0)]))]), walker(1, 2, 0), visit], &["program"], Some(0));
        assert_eq!(kos(c, ZENGIN).unwrap(), girdi, "her düğümü kendisiyle değiştirmek programı değiştirmemeli");
    }

    #[test]
    fn pub_ve_ilk_deger_agactan_gecer() {
        let src = "use a, b\npub static t[4] = [1, 2]\nstatic z[2] = []\npub static K: [u32; 2] = [1, 2 + 3]\nstatic s: u64 = 5\nstatic n: u64\npub fn f() { return 0 }\nfn main() { return 0 }\n";
        let girdi = parse(src).unwrap();
        assert!(girdi.functions[0].public && girdi.statics[0].public, "girdi pub bayraklı olmalı");
        let bos = kanca(0, 0, vec![ret(i(0))], &[]);
        let cikti = kos(bos, src).unwrap();
        assert!(cikti.functions[0].public, "pub fn boş kancadan sonra da pub olmalı");
        assert_eq!(cikti, girdi, "boş kanca pub bayraklarını ve ilk değerleri korumalı");
        // Her düğümü kendisiyle değiştiren gezgin ilk değer çocuklarını da gezer.
        let visit = fonk("visit", 1, 0, 1, vec![
            jz(mc(MetaFn::Is, vec![p(0), s(0)]), 0),
            ret(i(0)),
            lbl(0),
            drop_(mc(MetaFn::Replace, vec![p(0), p(0)])),
            ret(i(0)),
        ]);
        let c = kontrat("deneme", vec![fonk("program", 1, 0, 0, vec![ret(cl(1, vec![p(0)]))]), walker(1, 2, 0), visit], &["program"], Some(0));
        assert_eq!(kos(c, src).unwrap(), girdi, "kendisiyle değiştirmek ilk değerleri değiştirmemeli");
        // İlk değer `static` düğümünün 0. çocuğu: bayt listesi `list`, skaler ifade düğümü.
        let tur = |h: Vec<Inst>| mc(MetaFn::Kind, vec![h]);
        let ilk = |k: u64| ch(ch(p(0), k), 0);
        let (list, int) = (super::Kind::List.code(), super::Kind::Int.code());
        let c = kanca(0, 2, vec![
            sart(bin(IrOp::Eq, tur(ilk(0)), i(list)), p(0), 0, 0),
            sart(bin(IrOp::Eq, tur(ilk(3)), i(int)), p(0), 1, 1),
            ret(i(0)),
        ], &["bayt ilk değeri list değil", "skaler ilk değer int değil"]);
        kos(c, src).expect("0. static'in ilk değeri list, 3.'nün int olmalı");
    }

    #[test]
    fn op_eq_mantiksal() {
        // `return 1 && 2 || 3`: dönüş değeri `||`, onun sol çocuğu `&&`.
        let src = "fn main() {\n return 1 && 2 || 3\n}";
        let deger_h = || ch(ch(fn_blok(), 0), 0);
        let c = kanca(0, 2, vec![
            sart(mc(MetaFn::OpEq, vec![deger_h(), s(0)]), p(0), 2, 0),
            sart(mc(MetaFn::OpEq, vec![ch(deger_h(), 0), s(1)]), p(0), 2, 1),
            ret(i(0)),
        ], &["||", "&&", "işleç adı tanınmadı"]);
        let out = kos(c, src).unwrap();
        assert_eq!(out, parse(src).unwrap(), "mantıksal işleçler düğüm ağacından aynen dönmeli");
    }

    #[test]
    fn bolmeyi_udive_cevir() {
        let src = "fn main() {\n let a = 10\n return a / 2 + 1\n}";
        let girdi = parse(src).unwrap();
        let Expr::Binary { lhs: bolme, .. } = deger(&govde(&girdi)[1]) else { panic!() };
        let eski = konum(bolme);
        let visit = fonk("visit", 1, 1, 1, vec![
            jz(mc(MetaFn::Is, vec![p(0), s(0)]), 0),
            jz(mc(MetaFn::OpEq, vec![p(0), s(1)]), 0),
            st(0, mc(MetaFn::List, vec![])),
            drop_(mc(MetaFn::ListPush, vec![l(0), ch(p(0), 0)])),
            drop_(mc(MetaFn::ListPush, vec![l(0), ch(p(0), 1)])),
            drop_(mc(MetaFn::Replace, vec![p(0), mc(MetaFn::Call, vec![s(2), l(0)])])),
            lbl(0),
            ret(i(0)),
        ]);
        let c = kontrat(
            "deneme",
            vec![fonk("program", 1, 0, 0, vec![ret(cl(1, vec![p(0)]))]), walker(1, 2, 0), visit],
            &["binary", "/", "udiv"],
            Some(0),
        );
        let out = kos(c, src).unwrap();
        let Expr::Binary { op: BinOp::Add, lhs, rhs, .. } = deger(&govde(&out)[1]) else { panic!("toplama bekleniyordu: {out:?}") };
        let Expr::Call { name, args, span } = &**lhs else { panic!("udiv çağrısı bekleniyordu: {lhs:?}") };
        assert_eq!(name, "udiv");
        assert!(matches!(&args[..], [Expr::Name(a, _), Expr::Int(2, _)] if a == "a"), "argümanlar a ve 2 olmalı: {args:?}");
        assert_eq!(*span, eski, "kurulan çağrı bölmenin konumunu almalı");
        assert!(matches!(**rhs, Expr::Int(1, _)));
    }

    #[test]
    fn cocuk_sirasi_tablosu() {
        let prog = parse("fn f(a, b) -> u8 {\n if a { b = 1 } else { b = 2 }\n a[0] = b\n}").unwrap();
        let c = Cell::new(0);
        let mut h = Host::for_program("deneme", &c, 2);
        let root = build_program(&mut h, &prog).unwrap();
        let tur = |h: &Host, x: u64| h.kind_name(x).unwrap_or("?");
        let cocuklar = |h: &Host, x: u64| -> Vec<&'static str> {
            (0..h.child_count(x).unwrap()).map(|k| h.kind_name(h.child_of(x, k).unwrap()).unwrap_or("?")).collect()
        };
        assert_eq!(tur(&h, root), "program");
        assert_eq!(cocuklar(&h, root), vec!["fn"]);
        let f = h.child_of(root, 0).unwrap();
        assert_eq!(cocuklar(&h, f), vec!["list", "block"], "fn → [list, block]");
        assert_eq!(cocuklar(&h, h.child_of(f, 0).unwrap()), vec!["param", "param"], "parametre listesi");
        let b = h.child_of(f, 1).unwrap();
        assert_eq!(cocuklar(&h, b), vec!["if", "set"]);
        assert_eq!(cocuklar(&h, h.child_of(b, 0).unwrap()), vec!["name", "block", "block"], "if → [koşul, block, block]");
        let set = h.child_of(b, 1).unwrap();
        assert_eq!(cocuklar(&h, set), vec!["index", "name"], "set → [yer, değer]");
        assert_eq!(cocuklar(&h, h.child_of(set, 0).unwrap()), vec!["name", "int"], "index → [taban, indeks]");
        let e = h.child_of(set, 2).unwrap_err();
        assert_eq!(e.code, "E0050", "çocuk sayısını aşan indeks E0050 olmalı: {}", e.message);
    }

    #[test]
    fn silme_indeks_kaydirmaz() {
        let src = "fn f() {\n let a = 1\n let b = 2\n let c = 3\n}";
        let c = kanca(1, 3, vec![
            st(0, fn_blok()),
            drop_(mc(MetaFn::Replace, vec![ch(l(0), 0), i(0)])),
            sart(bin(IrOp::Eq, mc(MetaFn::ChildCount, vec![l(0)]), i(3)), l(0), 0, 0),
            sart(mc(MetaFn::NameEq, vec![ch(l(0), 2), s(1)]), l(0), 0, 1),
            sart(mc(MetaFn::Is, vec![ch(l(0), 0), s(2)]), l(0), 0, 2),
            ret(i(0)),
        ], &["indeks kaydı", "c", "block"]);
        let out = kos(c, src).unwrap();
        let adlar: Vec<_> = govde(&out).iter().map(|s| match s { Stmt::Let { name, .. } => name.as_str(), _ => "?" }).collect();
        assert_eq!(adlar, vec!["b", "c"], "dönüşte silinen deyim düşmeli");
    }

    #[test]
    fn blokla_degistir_duzlestirir() {
        let src = "fn f() {\n let a = 1\n let b = 2\n let c = 3\n}";
        let eski = match &govde(&parse(src).unwrap())[1] { Stmt::Let { span, .. } => *span, _ => panic!() };
        let c = kanca(2, 1, vec![
            st(0, fn_blok()),
            st(1, mc(MetaFn::Block, vec![])),
            drop_(mc(MetaFn::BlockPush, vec![l(1), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(7)])])])),
            drop_(mc(MetaFn::BlockPush, vec![l(1), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(8)])])])),
            drop_(mc(MetaFn::Replace, vec![ch(l(0), 1), l(1)])),
            sart(bin(IrOp::Eq, mc(MetaFn::ChildCount, vec![l(0)]), i(3)), l(0), 0, 0),
            ret(i(0)),
        ], &["indeks kaydı"]);
        let out = kos(c, src).unwrap();
        let b = govde(&out);
        assert_eq!(b.len(), 4, "3 - 1 + 2 = 4 deyim olmalı: {b:?}");
        assert!(matches!(&b[0], Stmt::Let { name, .. } if name == "a"));
        assert_eq!(b[1], Stmt::Expr(Expr::Int(7, eski)), "kurulan deyim değiştirdiğinin konumunu almalı");
        assert_eq!(b[2], Stmt::Expr(Expr::Int(8, eski)));
        assert!(matches!(&b[3], Stmt::Let { name, .. } if name == "c"));
    }

    #[test]
    fn ayni_dugum_iki_yerde() {
        let src = "fn f() {\n let a = 1 + 2\n let b = 0\n let c = 0\n}";
        let c = kanca(2, 0, vec![
            st(0, fn_blok()),
            st(1, ch(ch(l(0), 0), 0)),
            drop_(mc(MetaFn::Replace, vec![ch(ch(l(0), 1), 0), l(1)])),
            drop_(mc(MetaFn::Replace, vec![ch(ch(l(0), 2), 0), l(1)])),
            // yalnız b'deki kopyanın sol işleneni değişir
            drop_(mc(MetaFn::Replace, vec![ch(ch(ch(l(0), 1), 0), 0), mc(MetaFn::Int, vec![i(9)])])),
            ret(i(0)),
        ], &[]);
        let out = kos(c, src).unwrap();
        let b = govde(&out);
        let a = deger(&b[0]).clone();
        assert!(matches!(&a, Expr::Binary { lhs, .. } if matches!(**lhs, Expr::Int(1, _))), "a değişmemeli: {a:?}");
        assert_eq!(deger(&b[2]), &a, "c, a'nın değerinin konumu dahil aynı kopyası olmalı");
        let Expr::Binary { lhs, rhs, span, .. } = deger(&b[1]) else { panic!() };
        assert_eq!(*span, konum(&a), "child ile alınan düğüm kendi konumunu korur");
        let Expr::Binary { lhs: alhs, .. } = &a else { panic!() };
        assert_eq!(**lhs, Expr::Int(9, konum(alhs)), "b'nin sol işleneni 9, eski işlenenin konumunda");
        assert!(matches!(**rhs, Expr::Int(2, _)));
    }

    fn hata(body: Vec<Vec<Inst>>, strings: &[&str], src: &str) -> Diagnostic {
        kos(kanca(4, 4, body, strings), src).unwrap_err()
    }

    #[test]
    fn param_dugumu_kendi_konumunda() {
        // `meta.error(ilk fonksiyonun ikinci parametresi, "`{ad}` parametresi")`
        let src = "fn f(a, bc) {\n return a\n}";
        let param = ch(ch(mc(MetaFn::Child, vec![p(0), i(0)]), 0), 1);
        let e = hata(vec![drop_(mc(MetaFn::Error, vec![param, s(0)])), ret(i(0))], &["`{ad}` parametresi"], src);
        assert_eq!(e.span, Some(Span::new(1, 9)), "param düğümü kendi konumunu taşımalı");
        assert!(e.message.contains("`bc` parametresi"), "{{ad}} parametrenin adıyla değişmeli: {}", e.message);
    }

    #[test]
    fn ifade_yerine_deyim_e0050() {
        let src = "fn f() {\n let a = 1\n return (1 as u8)\n}";
        let e = hata(vec![
            drop_(mc(MetaFn::Replace, vec![ch(ch(fn_blok(), 0), 0), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(1)])])])),
            ret(i(0)),
        ], &[], src);
        assert_eq!(e.code, "E0050", "ifade yerine deyim E0050 olmalı: {}", e.message);
        assert!(e.message.contains("replace") && e.message.contains("deneme"), "mesaj işlevi ve kontratı anmalı: {}", e.message);
        assert_eq!(e.span, Some(Span::new(2, 10)), "konum değiştirilen ifadenin yeri olmalı");
        let e = hata(vec![drop_(mc(MetaFn::Replace, vec![ch(ch(fn_blok(), 0), 0), i(0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "ifade silinemez: {}", e.message);
        let e = hata(vec![drop_(mc(MetaFn::Replace, vec![p(0), i(0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "kök değiştirilemez: {}", e.message);
        let e = hata(vec![drop_(mc(MetaFn::Replace, vec![ch(fn_blok(), 0), ch(ch(fn_blok(), 0), 0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "deyim yerine ifade E0050 olmalı: {}", e.message);
        let e = hata(vec![drop_(mc(MetaFn::TypeOf, vec![fn_blok()])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "türsüz let'in türü 0'dır ama blok türü sorulamaz: {}", e.message);
        let e = hata(vec![drop_(mc(MetaFn::SetType, vec![ch(ch(fn_blok(), 1), 0), i(0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "cast'in türü silinemez: {}", e.message);
        let e = hata(vec![drop_(mc(MetaFn::IntValue, vec![ch(fn_blok(), 0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "let'in sayısı yok: {}", e.message);
    }

    #[test]
    fn bilinmeyen_dugum_turu_e0045() {
        let e = hata(vec![drop_(mc(MetaFn::Is, vec![p(0), s(0)])), ret(i(0))], &["yok"], "fn f() { }");
        assert_eq!(e.code, "E0045", "bilinmeyen tür adı E0045 olmalı: {}", e.message);
        assert!(e.message.contains("yok") && e.message.contains("deneme"), "mesaj tür adını ve kontratı anmalı: {}", e.message);
        // Bilinen adlar 1/0 döner.
        let c = kanca(0, 2, vec![
            sart(mc(MetaFn::Is, vec![p(0), s(0)]), p(0), 2, 0),
            sart(bin(IrOp::Eq, mc(MetaFn::Is, vec![p(0), s(1)]), i(0)), p(0), 2, 1),
            ret(i(0)),
        ], &["program", "fn", "is yanlış"]);
        kos(c, "fn f() { }").unwrap();
    }

    #[test]
    fn tur_oku_ve_sil() {
        let src = "fn f(n: u64) {\n let x: u32 = 1\n}";
        let girdi = parse(src).unwrap();
        let c = kanca(4, 3, vec![
            st(0, fn_blok()),
            st(1, ch(l(0), 0)),
            st(2, mc(MetaFn::TypeOf, vec![l(1)])),
            sart(mc(MetaFn::Is, vec![l(2), s(1)]), l(1), 0, 0),
            sart(mc(MetaFn::NameEq, vec![l(2), s(2)]), l(1), 0, 1),
            drop_(mc(MetaFn::SetType, vec![l(1), i(0)])),
            sart(bin(IrOp::Eq, mc(MetaFn::TypeOf, vec![l(1)]), i(0)), l(1), 0, 2),
            // parametrenin türü (u64) fonksiyonun dönüş türü olur
            st(3, ch(ch(ch(p(0), 0), 0), 0)),
            drop_(mc(MetaFn::SetType, vec![ch(p(0), 0), mc(MetaFn::TypeOf, vec![l(3)])])),
            ret(i(0)),
        ], &["tür hatası", "type_name", "u32"]);
        let out = kos(c, src).unwrap();
        assert!(matches!(&govde(&out)[0], Stmt::Let { ty: None, value: Some(Expr::Int(1, _)), .. }), "tür silinmeli: {:?}", govde(&out)[0]);
        assert_eq!(out.functions[0].ret, girdi.functions[0].param_types[0], "dönüş türü parametrenin türü olmalı (konumuyla)");
        assert_eq!(out.functions[0].param_types, girdi.functions[0].param_types, "parametre türü yerinde kalmalı");
    }

    /// `sabit AD = e` üst seviye biçimi: parse → [ad, e]; program kancası decl'i siler,
    /// `AD` adlarını `e` ile değiştirir.
    fn sabit_kontrati(parse_kancasi: bool) -> LoadedContract {
        let parse = fonk("parse", 1, 2, 0, vec![
            st(0, mc(MetaFn::ParseIdent, vec![p(0)])),
            drop_(mc(MetaFn::ExpectSymbol, vec![p(0), s(0)])),
            st(1, mc(MetaFn::List, vec![])),
            drop_(mc(MetaFn::ListPush, vec![l(1), l(0)])),
            drop_(mc(MetaFn::ListPush, vec![l(1), mc(MetaFn::ParseExpr, vec![p(0)])])),
            ret(l(1)),
        ]);
        let program = fonk("program", 1, 2, 0, vec![
            st(0, ch(p(0), 0)),
            st(1, ch(l(0), 0)),
            drop_(mc(MetaFn::Replace, vec![l(0), i(0)])),
            drop_(cl(2, vec![p(0), ch(l(1), 0), ch(l(1), 1)])),
            ret(i(0)),
        ]);
        let visit = fonk("visit", 3, 0, 1, vec![
            jz(mc(MetaFn::Is, vec![p(0), s(1)]), 0),
            jz(mc(MetaFn::NameEq, vec![p(0), p(1)]), 0),
            drop_(mc(MetaFn::Replace, vec![p(0), p(2)])),
            lbl(0),
            ret(i(0)),
        ]);
        let mut c = kontrat("sabitler", vec![parse, program, walker(2, 3, 2), visit], &["=", "name"], Some(1));
        c.parse_hook = parse_kancasi.then_some(0);
        c.keywords = vec!["sabit".into()];
        c
    }

    #[test]
    fn decl_formu_ve_silme() {
        let set = set_of(vec![sabit_kontrati(true)], vec![true]);
        let ex = Expander::new(&set, true).unwrap();
        let prog = parse_with("sabit X = 42\nfn main() {\n return X + X\n}", &ex).unwrap();
        assert_eq!(prog.decls.len(), 1);
        let d = &prog.decls[0];
        assert_eq!((d.keyword.as_str(), d.contract.as_str(), d.span), ("sabit", "sabitler", Span::new(1, 1)));
        let Form::List(parcalar, _) = &d.form else { panic!("liste bekleniyordu: {:?}", d.form) };
        assert!(matches!(&parcalar[..], [Form::Name(x, _), Form::Expr(Expr::Int(42, _))] if x == "X"), "biçim [X, 42] olmalı: {parcalar:?}");
        let out = run_program_hooks(&set, prog, 2).unwrap();
        assert!(out.decls.is_empty(), "decl silinmeli: {:?}", out.decls);
        assert!(
            matches!(deger(&govde(&out)[0]), Expr::Binary { lhs, rhs, .. } if matches!(**lhs, Expr::Int(42, _)) && matches!(**rhs, Expr::Int(42, _))),
            "X'ler 42 olmalı: {:?}", govde(&out)[0]
        );
    }

    #[test]
    fn decl_parse_yok_e0045() {
        let set = set_of(vec![sabit_kontrati(false)], vec![true]);
        let ex = Expander::new(&set, true).unwrap();
        let e = parse_with("fn main() { }\nsabit X = 42\n", &ex).unwrap_err();
        assert_eq!(e.code, "E0045", "parse kancasız üst seviye biçim E0045 olmalı: {}", e.message);
        assert!(e.message.contains("`sabit`") && e.message.contains("`sabitler`") && e.message.contains("parse"), "mesaj kelimeyi, kontratı ve parse'ı anmalı: {}", e.message);
        assert_eq!(e.span, Some(Span::new(2, 1)), "konum kelimenin yeri olmalı");
    }

    #[test]
    fn parse_type_ve_bicim_cevirisi() {
        // tip *[u8; 4]  → Form::Type; sayı tutamaç değilse Form::Int
        let parse = fonk("parse", 1, 1, 0, vec![
            st(0, mc(MetaFn::List, vec![])),
            drop_(mc(MetaFn::ListPush, vec![l(0), mc(MetaFn::ParseType, vec![p(0)])])),
            drop_(mc(MetaFn::ListPush, vec![l(0), i(5)])),
            drop_(mc(MetaFn::ListPush, vec![l(0), mc(MetaFn::ParseBlock, vec![p(0)])])),
            ret(l(0)),
        ]);
        let mut c = kontrat("tipler", vec![parse], &[], None);
        c.parse_hook = Some(0);
        c.keywords = vec!["tip".into()];
        let set = set_of(vec![c], vec![true]);
        let ex = Expander::new(&set, true).unwrap();
        let prog = parse_with("tip *[u8; 4] { return 1 }\nfn main() { }", &ex).unwrap();
        let Form::List(v, _) = &prog.decls[0].form else { panic!("liste bekleniyordu") };
        let Form::Type(TypeExpr::Ptr(ic, Span { line: 1, col: 5, .. })) = &v[0] else { panic!("işaretçi türü bekleniyordu: {:?}", v[0]) };
        assert!(matches!(&**ic, TypeExpr::Array(e, 4, _) if matches!(&**e, TypeExpr::Name(n, _) if n == "u8")), "[u8; 4] bekleniyordu: {ic:?}");
        assert_eq!(v[1], Form::Int(5, Span::new(1, 1)), "tutamaç olmayan sayı Form::Int, kelimenin konumunda");
        assert!(matches!(&v[2], Form::Block(b, _) if b.len() == 1), "blok Form::Block olmalı: {:?}", v[2]);
        // Program kancasında imleç yok.
        let e = hata(vec![drop_(mc(MetaFn::ParseType, vec![i(1 << 62 | 1)])), ret(i(0))], &[], "fn f() { }");
        assert_eq!(e.code, "E0050", "program kancasında imleç tutamacı yoktur: {}", e.message);
    }

    #[test]
    fn bicim_ogesi_yanlissa_e0050() {
        let parse = fonk("parse", 1, 0, 0, vec![ret(mc(MetaFn::Map, vec![]))]);
        let mut c = kontrat("tipler", vec![parse], &[], None);
        c.parse_hook = Some(0);
        c.keywords = vec!["tip".into()];
        let set = set_of(vec![c], vec![true]);
        let ex = Expander::new(&set, true).unwrap();
        let e = parse_with("tip\nfn main() { }", &ex).unwrap_err();
        assert_eq!(e.code, "E0050", "tablo biçim öğesi olamaz: {}", e.message);
    }

    #[test]
    fn katman_degeri() {
        let c = || kanca(0, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(ch(fn_blok(), 0), 0), mc(MetaFn::Int, vec![mc(MetaFn::Layer, vec![])])])), ret(i(0))], &[]);
        for k in [0, 3] {
            let out = run_program_hooks(&set_of(vec![c()], vec![true]), parse("fn main() {\n return 9\n}").unwrap(), k).unwrap();
            assert!(matches!(deger(&govde(&out)[0]), Expr::Int(v, _) if *v == k), "layer() {k} olmalı: {:?}", govde(&out)[0]);
        }
    }

    #[test]
    fn kancalar_sirayla_ve_yalniz_acik() {
        // A dönüş değerini 10 yapar, B iki katına çıkarır; kapalı C 99 yapardı.
        let ata = |v: u64| kanca(0, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(ch(fn_blok(), 0), 0), mc(MetaFn::Int, vec![i(v)])])), ret(i(0))], &[]);
        let iki_kat = kanca(1, 0, vec![
            st(0, ch(ch(fn_blok(), 0), 0)),
            drop_(mc(MetaFn::Replace, vec![l(0), mc(MetaFn::Binary, vec![s(0), l(0), mc(MetaFn::Int, vec![i(2)])])])),
            ret(i(0)),
        ], &["*"]);
        let mut yok = ata(5);
        yok.program_hook = None;
        let set = set_of(vec![yok, ata(10), iki_kat, ata(99)], vec![true, true, true, false]);
        let out = run_program_hooks(&set, parse("fn main() {\n return 0\n}").unwrap(), 2).unwrap();
        assert!(
            matches!(deger(&govde(&out)[0]), Expr::Binary { op: BinOp::Mul, lhs, .. } if matches!(**lhs, Expr::Int(10, _))),
            "sıra A sonra B olmalı, kapalı kontrat koşmamalı: {:?}", govde(&out)[0]
        );
    }

    #[test]
    fn program_adim_siniri() {
        let c = kanca(0, 1, vec![lbl(0), jmp(0)], &[]);
        let e = run_program_hooks_limited(&set_of(vec![c], vec![true]), parse("fn f() { }").unwrap(), 2, 1000).unwrap_err();
        assert_eq!(e.code, "E0042", "sonsuz döngü E0042 vermeli: {}", e.message);
        assert!(e.message.contains("1000"), "teşhis verilen sınırı anmalı: {}", e.message);
    }

    #[test]
    fn kurulan_dugum_konumu() {
        let src = "fn main() {\n let a = 0\n   return 5\n}";
        let bes = konum(deger(&govde(&parse(src).unwrap())[1]));
        let c = kanca(0, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(ch(fn_blok(), 1), 0), mc(MetaFn::Int, vec![i(6)])])), ret(i(0))], &[]);
        let out = kos(c, src).unwrap();
        assert_eq!(deger(&govde(&out)[1]), &Expr::Int(6, bes), "kurulan int eski düğümün konumunu almalı");
        // meta.error(h, ..) düğümün konumunu verir.
        let e = hata(vec![drop_(mc(MetaFn::Error, vec![ch(ch(fn_blok(), 1), 0), s(0)])), ret(i(0))], &["olmaz"], src);
        assert_eq!((e.code, e.span), ("E0045", Some(bes)), "hata düğümün konumunda olmalı: {}", e.message);
        // Konumsuz hata kurulan düğümün geçici konumunu taşımaz.
        let e = hata(vec![drop_(mc(MetaFn::Error, vec![mc(MetaFn::Int, vec![i(1)]), s(0)])), ret(i(0))], &["olmaz"], src);
        assert!(e.span.is_none_or(|s| s.line > 0), "geçici konum sızmamalı: {:?}", e.span);
    }


    // ---- M4-1b: kind, op, parent ----

    /// Plan 00-ortak "Düğüm türü kodları" tablosu (koddan değil plandan).
    const PLAN_KINDS: [&str; 30] = [
        "program", "fn", "param", "static", "decl", "block", "list", "let", "let_buf", "assign",
        "set", "return", "expr_stmt", "if", "label", "goto", "raw", "int", "str", "name",
        "addr", "call", "unary", "binary", "field", "index", "cast", "type_name", "type_ptr", "type_array",
    ];
    /// Plan 00-ortak "İşleç kodları" listesi.
    const PLAN_OPS: [&str; 19] = ["+", "-", "*", "&", "|", "^", "<<", ">>", "==", "!=", "<", "<=", ">", ">=", "/", "%", "&&", "||", "~"];

    fn esit(a: Vec<Inst>, b: Vec<Inst>) -> Vec<Inst> {
        bin(IrOp::Eq, a, b)
    }

    #[test]
    fn kind_kodlari_tablo() {
        let src = "fn f(a) {\n let z: [u8; 4]\n return a + 1\n}";
        let c = kanca(1, 5, vec![
            st(0, fn_blok()),
            sart(esit(mc(MetaFn::Kind, vec![p(0)]), i(1)), p(0), 0, 0),
            sart(esit(mc(MetaFn::Kind, vec![ch(p(0), 0)]), i(2)), p(0), 0, 1),
            sart(esit(mc(MetaFn::Kind, vec![ch(ch(l(0), 1), 0)]), i(24)), p(0), 0, 2),
            sart(esit(mc(MetaFn::Kind, vec![mc(MetaFn::TypeOf, vec![ch(l(0), 0)])]), i(30)), p(0), 0, 3),
            sart(esit(mc(MetaFn::Kind, vec![i(0)]), i(0)), p(0), 0, 4),
            ret(i(0)),
        ], &["tür kodu yanlış"]);
        kos(c, src).unwrap();
        // Düğüm olmayan tutamaç E0050.
        let e = hata(vec![drop_(mc(MetaFn::Kind, vec![mc(MetaFn::Map, vec![])])), ret(i(0))], &[], "fn f() { }");
        assert_eq!(e.code, "E0050", "tablonun türü yoktur: {}", e.message);
    }

    #[test]
    fn kind_code_ve_kind_ayni() {
        // Plandaki 30 adın her biri sırasındaki kodu verir.
        let mut body = Vec::new();
        for (k, _) in PLAN_KINDS.iter().enumerate() {
            body.push(sart(esit(mc(MetaFn::KindCode, vec![s(k + 1)]), i(k as u64 + 1)), p(0), 0, k as u32));
        }
        // kind(h) == kind_code("binary")
        body.push(sart(
            esit(mc(MetaFn::Kind, vec![ch(ch(fn_blok(), 0), 0)]), mc(MetaFn::KindCode, vec![s(24)])),
            p(0), 0, 30,
        ));
        body.push(ret(i(0)));
        let mut strs = vec!["kind_code yanlış"];
        strs.extend(PLAN_KINDS);
        kos(kanca(0, 31, body, &strs), "fn f(a) {\n return a + 1\n}").unwrap();
        let e = hata(vec![drop_(mc(MetaFn::KindCode, vec![s(0)])), ret(i(0))], &["yok"], "fn f() { }");
        assert_eq!(e.code, "E0045", "bilinmeyen tür adı E0045 olmalı: {}", e.message);
        assert!(e.message.contains("yok") && e.message.contains("deneme"), "mesaj adı ve kontratı anmalı: {}", e.message);
    }

    #[test]
    fn break_continue_kodlari() {
        // B1.5 sözleşmesi: `break` 31, `continue` 32; ağaçtan aynen döner.
        let src = "fn f(a) {\n break\n if a { continue }\n}";
        let c = kanca(1, 4, vec![
            st(0, fn_blok()),
            sart(esit(mc(MetaFn::Kind, vec![ch(l(0), 0)]), i(31)), p(0), 0, 0),
            sart(esit(mc(MetaFn::Kind, vec![ch(ch(ch(l(0), 1), 1), 0)]), i(32)), p(0), 0, 1),
            sart(esit(mc(MetaFn::KindCode, vec![s(1)]), i(31)), p(0), 0, 2),
            sart(esit(mc(MetaFn::KindCode, vec![s(2)]), i(32)), p(0), 0, 3),
            ret(i(0)),
        ], &["break/continue kodu yanlış", "break", "continue"]);
        assert_eq!(kos(c, src).unwrap(), parse(src).unwrap(), "break/continue ağaçtan aynen dönmeli");
    }

    #[test]
    fn bind_jumps_program_kipinde() {
        // bind_jumps(gövde, "kir", "devam"): iç içe `if` dahil bütün break/continue goto olur.
        let src = "fn f(a) {\n break\n if a { continue } else { if a { break } }\n}";
        let c = kanca(0, 0, vec![
            drop_(mc(MetaFn::BindJumps, vec![fn_blok(), s(0), s(1)])),
            ret(i(0)),
        ], &["kir", "devam"]);
        let out = kos(c, src).unwrap();
        let g = govde(&out);
        assert_eq!(g[0], Stmt::Goto { name: "kir".into(), span: Span::new(2, 2) }, "break → goto kir, konum break'inki");
        let Stmt::If { then, els: Some(els), .. } = &g[1] else { panic!("if bekleniyordu: {:?}", g[1]) };
        assert_eq!(then[0], Stmt::Goto { name: "devam".into(), span: Span::new(3, 9) });
        let Stmt::If { then: ic, .. } = &els[0] else { panic!("iç if bekleniyordu") };
        assert_eq!(ic[0], Stmt::Goto { name: "kir".into(), span: Span::new(3, 34) });
    }

    #[test]
    fn kurulan_ogenin_turu() {
        let c = kanca(0, 4, vec![
            sart(esit(mc(MetaFn::Kind, vec![mc(MetaFn::Int, vec![i(5)])]), i(18)), p(0), 0, 0),
            sart(esit(mc(MetaFn::Kind, vec![mc(MetaFn::Block, vec![])]), i(6)), p(0), 0, 1),
            sart(esit(mc(MetaFn::Kind, vec![mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(5)])])]), i(13)), p(0), 0, 2),
            sart(esit(mc(MetaFn::Kind, vec![mc(MetaFn::StaticBuf, vec![s(1), i(8)])]), i(4)), p(0), 0, 3),
            ret(i(0)),
        ], &["kurulan öğenin türü yanlış", "t"]);
        kos(c, "fn f() { }").unwrap();
    }

    #[test]
    fn op_kodlari() {
        let src = "fn f(a) {\n let x = a / 2\n let y = -a\n let z = ~a\n}";
        let deger_ = |k: u64| ch(ch(fn_blok(), k), 0);
        let mut body = vec![
            sart(esit(mc(MetaFn::Op, vec![deger_(0)]), i(15)), p(0), 0, 0),
            sart(esit(mc(MetaFn::Op, vec![deger_(1)]), i(2)), p(0), 0, 1),
            sart(esit(mc(MetaFn::Op, vec![deger_(2)]), i(19)), p(0), 0, 2),
        ];
        for (k, _) in PLAN_OPS.iter().enumerate() {
            body.push(sart(esit(mc(MetaFn::OpCode, vec![s(k + 1)]), i(k as u64 + 1)), p(0), 0, 3 + k as u32));
        }
        body.push(ret(i(0)));
        let mut strs = vec!["işleç kodu yanlış"];
        strs.extend(PLAN_OPS);
        kos(kanca(0, 22, body, &strs), src).unwrap();
        let e = hata(vec![drop_(mc(MetaFn::Op, vec![ch(ch(ch(fn_blok(), 0), 0), 1)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "int düğümünün işleci yoktur: {}", e.message);
        let e = hata(vec![drop_(mc(MetaFn::OpCode, vec![s(0)])), ret(i(0))], &["**"], src);
        assert_eq!(e.code, "E0045", "bilinmeyen işleç E0045 olmalı: {}", e.message);
        assert!(e.message.contains("**"), "mesaj işleci anmalı: {}", e.message);
    }

    #[test]
    fn parent_zinciri() {
        let src = "fn f(a) {\n return a + 1\n}";
        // 0: blok, 1: return, 2: binary
        let c = kanca(3, 6, vec![
            st(0, fn_blok()),
            st(1, ch(l(0), 0)),
            st(2, ch(l(1), 0)),
            sart(esit(mc(MetaFn::Parent, vec![l(2)]), l(1)), p(0), 0, 0),
            sart(esit(mc(MetaFn::Parent, vec![l(1)]), l(0)), p(0), 0, 1),
            sart(esit(mc(MetaFn::Parent, vec![l(0)]), ch(p(0), 0)), p(0), 0, 2),
            sart(esit(mc(MetaFn::Parent, vec![ch(p(0), 0)]), p(0)), p(0), 0, 3),
            sart(esit(mc(MetaFn::Parent, vec![p(0)]), i(0)), p(0), 0, 4),
            // Henüz yerleştirilmemiş öğe 0.
            sart(esit(mc(MetaFn::Parent, vec![mc(MetaFn::Int, vec![i(1)])]), i(0)), p(0), 0, 5),
            ret(i(0)),
        ], &["üst düğüm yanlış"]);
        kos(c, src).unwrap();
    }

    #[test]
    fn parent_replace_sonrasi() {
        let src = "fn f(a) {\n return a + 1\n let b = a * 2\n}";
        // 0: blok, 1: return, 2: a + 1, 3: a * 2
        let c = kanca(4, 7, vec![
            st(0, fn_blok()),
            st(1, ch(l(0), 0)),
            st(2, ch(l(1), 0)),
            st(3, ch(ch(l(0), 1), 0)),
            // child ile alınan düğümle değiştir (derin kopya)
            drop_(mc(MetaFn::Replace, vec![l(2), l(3)])),
            sart(esit(mc(MetaFn::Parent, vec![l(2)]), l(1)), p(0), 0, 0),
            sart(esit(mc(MetaFn::Parent, vec![ch(l(2), 0)]), l(2)), p(0), 0, 1),
            sart(esit(mc(MetaFn::Parent, vec![ch(l(3), 0)]), l(3)), p(0), 0, 2),
            // kurucuyla yapılan öğeyle değiştir
            drop_(mc(MetaFn::Replace, vec![l(2), mc(MetaFn::Binary, vec![s(1), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(2)])])])),
            sart(esit(mc(MetaFn::Parent, vec![l(2)]), l(1)), p(0), 0, 3),
            sart(esit(mc(MetaFn::Parent, vec![ch(l(2), 1)]), l(2)), p(0), 0, 4),
            // deyimi blokla değiştir: blok aynı yerde, içindekiler onun altında
            drop_(mc(MetaFn::Replace, vec![l(1), mc(MetaFn::BlockPush, vec![mc(MetaFn::Block, vec![]), mc(MetaFn::Return, vec![mc(MetaFn::Int, vec![i(3)])])])])),
            sart(esit(mc(MetaFn::Parent, vec![l(1)]), l(0)), p(0), 0, 5),
            sart(esit(mc(MetaFn::Parent, vec![ch(l(1), 0)]), l(1)), p(0), 0, 6),
            ret(i(0)),
        ], &["replace sonrası üst düğüm yanlış", "+"]);
        kos(c, src).unwrap();
    }

    #[test]
    fn let_buf_kurucu() {
        let src = "static s[8]\nfn f() {\n let a = 0\n}";
        let girdi = parse(src).unwrap();
        let (let_konum, static_konum) = (match &govde(&girdi)[0] { Stmt::Let { span, .. } => *span, _ => panic!() }, girdi.statics[0].span);
        let c = kanca(0, 0, vec![
            drop_(mc(MetaFn::Replace, vec![ch(ch(ch(p(0), 1), 1), 0), mc(MetaFn::LetBuf, vec![s(0), i(16)])])),
            drop_(mc(MetaFn::Replace, vec![ch(p(0), 0), mc(MetaFn::StaticBuf, vec![s(1), i(32)])])),
            ret(i(0)),
        ], &["t", "u"]);
        let out = kos(c, src).unwrap();
        assert_eq!(govde(&out)[0], Stmt::LetBuf { name: "t".into(), size: 16, size_const: None, span: let_konum }, "let_buf → Stmt::LetBuf");
        assert_eq!(out.statics, vec![StaticDef { name: "u".into(), size: Some(32), size_const: None, ty: None, init: None, init_expr: None, public: false, span: static_konum }], "static_buf → static düğümü");
        // int_value: let_buf ve static boyutu
        let c = kanca(0, 2, vec![
            sart(bin(IrOp::Eq, mc(MetaFn::IntValue, vec![ch(p(0), 0)]), i(8)), p(0), 0, 0),
            sart(mc(MetaFn::NameEq, vec![ch(p(0), 0), s(1)]), p(0), 0, 1),
            ret(i(0)),
        ], &["boyut yanlış", "s"]);
        kos(c, src).unwrap();
    }

    #[test]
    fn addr_sonek_dugumu() {
        let src = "fn f(a) {\n return &a.b[1]\n}\nfn main() { return &a }";
        let prog = parse(src).unwrap();
        let c = Cell::new(0);
        let mut h = Host::for_program("deneme", &c, 2);
        let root = build_program(&mut h, &prog).unwrap();
        let donus = h.child_of(h.child_of(h.child_of(root, 0).unwrap(), 1).unwrap(), 0).unwrap();
        let addr = h.child_of(donus, 0).unwrap();
        assert_eq!(h.kind_name(addr), Some("addr"));
        assert_eq!(h.child_count(addr).unwrap(), 1, "sonek zincirli `&`'in tek çocuğu taban ifade");
        assert_eq!(h.kind_name(h.child_of(addr, 0).unwrap()), Some("index"));
        assert!(h.item_name(addr).is_none(), "yer adresinin adı yok");
        // Adlı `&a` çocuksuz kalır.
        let main_ret = h.child_of(h.child_of(h.child_of(root, 1).unwrap(), 1).unwrap(), 0).unwrap();
        let ad = h.child_of(main_ret, 0).unwrap();
        assert_eq!(h.child_count(ad).unwrap(), 0);
        assert_eq!(h.item_name(ad).as_deref(), Some("a"));
        // Gidiş-dönüş: boş kanca programı değiştirmez.
        let bos = kanca(0, 0, vec![ret(i(0))], &[]);
        assert_eq!(kos(bos, src).unwrap(), prog, "yer adresi düğümden aynen geri dönmeli");
    }

    // ---- M5: dosya başına katman ve ilk değerli static ----

    /// Üç fonksiyonun dönüş değerini `layer_of(fn)` yapan kanca.
    fn katman_kancasi(n: u64) -> LoadedContract {
        let mut body = Vec::new();
        for k in 0..n {
            let donus = ch(ch(ch(p(0), k), 1), 0);
            body.push(drop_(mc(MetaFn::Replace, vec![ch(donus, 0), mc(MetaFn::Int, vec![mc(MetaFn::LayerOf, vec![ch(p(0), k)])])])));
        }
        body.push(ret(i(0)));
        kanca(0, 0, body, &[])
    }
    const UC_FN: &str = "fn a() {\n return 9\n}\nfn b() {\n return 9\n}\nfn c() {\n return 9\n}";
    fn dosya(module: &str, layer: Option<&str>) -> FileInfo {
        FileInfo { module: module.into(), path: format!("src/{module}.erkin"), layer: layer.map(str::to_string) }
    }
    fn donusler(p: &Program) -> Vec<u64> {
        p.functions.iter().map(|f| match deger(&f.body[0]) { Expr::Int(v, _) => *v, e => panic!("int bekleniyordu: {e:?}") }).collect()
    }

    #[test]
    fn layer_of_dosya_katmani() {
        let mut prog = parse(UC_FN).unwrap();
        prog.functions[1].span.file = 1;
        prog.functions[2].span.file = 2;
        prog.files = vec![dosya("p", Some("metal")), dosya("b", Some("sys")), dosya("c", None)];
        let out = run_program_hooks(&set_of(vec![katman_kancasi(3)], vec![true]), prog, 3).unwrap();
        // a: @metal dosyası 0; b: @sys dosyası 1; c: katmansız dosya config katmanını (3) alır.
        assert_eq!(donusler(&out), vec![0, 1, 3], "her fn kendi dosyasının katmanını almalı");
    }

    #[test]
    fn layer_of_tek_dosya() {
        for k in [0, 2, 3] {
            let out = run_program_hooks(&set_of(vec![katman_kancasi(3)], vec![true]), parse(UC_FN).unwrap(), k).unwrap();
            assert_eq!(donusler(&out), vec![k; 3], "dosya tablosu boşken layer_of = layer() = {k}");
        }
    }

    #[test]
    fn layer_of_bilinmeyen_katman_teshis() {
        let mut prog = parse(UC_FN).unwrap();
        prog.files = vec![dosya("p", Some("uzay"))];
        let e = run_program_hooks(&set_of(vec![katman_kancasi(1)], vec![true]), prog, 0).unwrap_err();
        assert_eq!(e.code, "E0050", "tanınmayan dosya katmanı sessizce geçmemeli: {}", e.message);
        assert!(e.message.contains("layer_of"), "mesaj işlevi anmalı: {}", e.message);
    }

    /// `replace(child(p, 0), static_data("u", n, [bayt..]))` kancası.
    fn static_data_kancasi(n: u64, baytlar: &[u64]) -> LoadedContract {
        let mut body = vec![st(0, mc(MetaFn::List, vec![]))];
        for &b in baytlar {
            body.push(drop_(mc(MetaFn::ListPush, vec![l(0), i(b)])));
        }
        body.push(drop_(mc(MetaFn::Replace, vec![ch(p(0), 0), mc(MetaFn::StaticData, vec![s(0), i(n), l(0)])])));
        body.push(ret(i(0)));
        kanca(1, 0, body, &["u"])
    }

    #[test]
    fn static_data_ilk_degerli_static_kurar() {
        let src = "static t: u64\nfn main() { return 0 }";
        let konum = parse(src).unwrap().statics[0].span;
        let out = kos(static_data_kancasi(4, &[1, 255]), src).unwrap();
        assert_eq!(
            out.statics,
            vec![StaticDef { name: "u".into(), size: Some(4), size_const: None, ty: None, init: Some(vec![(1, konum), (255, konum)]), init_expr: None, public: false, span: konum }],
            "static_data boyutlu, bayt ilk değerli static düğümü kurmalı; konum değiştirilen düğümünki"
        );
        // Boş liste: ilk değeri boş (bütün baytlar sıfır).
        let out = kos(static_data_kancasi(2, &[]), src).unwrap();
        assert_eq!(out.statics[0].init, Some(vec![]), "boş bayt listesi boş ilk değer olmalı");
    }

    #[test]
    fn static_data_yanlis_bayt_ve_sayi() {
        let src = "static t: u64\nfn main() { return 0 }";
        let e = kos(static_data_kancasi(4, &[1, 256]), src).unwrap_err();
        assert_eq!(e.code, "E0050", "0..=255 dışı bayt reddedilmeli: {}", e.message);
        assert!(e.message.contains("static_data"), "mesaj işlevi anmalı: {}", e.message);
        let e = kos(static_data_kancasi(2, &[1, 2, 3]), src).unwrap_err();
        assert_eq!(e.code, "E0050", "boyuttan fazla bayt reddedilmeli: {}", e.message);
        let e = kos(static_data_kancasi(0, &[]), src).unwrap_err();
        assert_eq!(e.code, "E0050", "sıfır boyut reddedilmeli: {}", e.message);
    }

    #[test]
    fn file_of_ve_is_pub() {
        // Dönüş değeri `file_of(fn) * 10 + is_pub(fn)`.
        let mut body = Vec::new();
        for k in 0..3 {
            let donus = ch(ch(ch(p(0), k), 1), 0);
            let deger = bin(IrOp::Add, bin(IrOp::Mul, mc(MetaFn::FileOf, vec![ch(p(0), k)]), i(10)), mc(MetaFn::IsPub, vec![ch(p(0), k)]));
            body.push(drop_(mc(MetaFn::Replace, vec![ch(donus, 0), mc(MetaFn::Int, vec![deger])])));
        }
        body.push(ret(i(0)));
        let c = || kanca(0, 0, body.clone(), &[]);
        let mut prog = parse(UC_FN).unwrap();
        prog.functions[1].span.file = 2;
        prog.functions[1].public = true;
        prog.functions[2].span.file = 1;
        prog.files = vec![dosya("p", None), dosya("b", None), dosya("c", None)];
        let out = run_program_hooks(&set_of(vec![c()], vec![true]), prog, 0).unwrap();
        assert_eq!(donusler(&out), vec![0, 21, 10], "file_of span.file, is_pub pub bayrağı olmalı");
        // Tek dosyada file_of 0.
        let out = run_program_hooks(&set_of(vec![c()], vec![true]), parse(UC_FN).unwrap(), 0).unwrap();
        assert_eq!(donusler(&out), vec![0, 0, 0], "tek dosyada file_of 0, pub yok");
        // is_pub yalnız fn, static ve decl düğümünde.
        let c = kanca(0, 0, vec![drop_(mc(MetaFn::IsPub, vec![ch(ch(p(0), 0), 1)])), ret(i(0))], &[]);
        let e = kos(c, UC_FN).unwrap_err();
        assert_eq!(e.code, "E0050", "blok düğümünün pub bayrağı yok: {}", e.message);
        assert!(e.message.contains("is_pub"), "mesaj işlevi anmalı: {}", e.message);
    }

    #[test]
    fn ust_seviye_replace_pub_korur() {
        // `types` türlü static'i `static_buf`/`static_data` ile değiştirir; `pub` kaybolmamalı.
        let src = "pub static t: u64\nstatic u: u64\nfn main() { return 0 }";
        let c = |f: MetaFn| {
            let mut body = Vec::new();
            for k in 0..2 {
                let yeni = match f {
                    MetaFn::StaticBuf => mc(f, vec![ch(p(0), k), i(8)]),
                    _ => mc(f, vec![ch(p(0), k), i(8), mc(MetaFn::List, vec![])]),
                };
                body.push(drop_(mc(MetaFn::Replace, vec![ch(p(0), k), yeni])));
            }
            body.push(ret(i(0)));
            kanca(0, 0, body, &[])
        };
        for f in [MetaFn::StaticBuf, MetaFn::StaticData] {
            let out = kos(c(f), src).unwrap();
            assert_eq!((out.statics[0].public, out.statics[1].public), (true, false), "`{}` ile değiştirmede pub korunmalı", f.name());
        }
    }

    /// `file_text(dosya, &yerel0, max)`: sonuç fn 0'ın dönüş değeri olur,
    /// `uzunluk << 32 | load32(&yerel0)`.
    fn file_text_kancasi(dosya: Vec<Inst>, max: u64) -> LoadedContract {
        use erkin_core::ir::Width;
        let mut deger = vec![Inst::AddrLocal(0), Inst::PushInt(0), Inst::Store(Width::W64)];
        deger.extend(mc(MetaFn::FileText, vec![dosya, vec![Inst::AddrLocal(0)], i(max)]));
        deger.extend([Inst::PushInt(32), Inst::Bin(IrOp::Shl), Inst::AddrLocal(0), Inst::Load(Width::W32), Inst::Bin(IrOp::Or)]);
        let donus = ch(ch(ch(p(0), 0), 1), 0);
        kanca(2, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(donus, 0), mc(MetaFn::Int, vec![deger])])), ret(i(0))], &[])
    }

    #[test]
    fn file_text_dosya_yolunu_yazar() {
        let cok = || {
            let mut prog = parse(UC_FN).unwrap();
            prog.functions[1].span.file = 1;
            prog.files = vec![dosya("p", None), dosya("b", Some("sys"))];
            prog
        };
        let kos_ = |c: LoadedContract, prog: Program| run_program_hooks(&set_of(vec![c], vec![true]), prog, 0);
        // fn b'nin dosyası: "src/b.erkin"; max 8 → 7 bayt "src/b.e" ve NUL.
        let out = kos_(file_text_kancasi(mc(MetaFn::FileOf, vec![ch(p(0), 1)]), 8), cok()).unwrap();
        assert_eq!(donusler(&out)[0], 7 << 32 | 0x2f63_7273, "`src/` ile başlayan 7 bayt yazılmalı");
        // max 5 → "src/" ve NUL; max 0 → hiçbir şey yazılmaz.
        let out = kos_(file_text_kancasi(i(1), 5), cok()).unwrap();
        assert_eq!(donusler(&out)[0], 4 << 32 | 0x2f63_7273, "max 5: dört bayt ve NUL");
        let out = kos_(file_text_kancasi(i(0), 0), cok()).unwrap();
        assert_eq!(donusler(&out)[0], 0, "max 0 hiçbir şey yazmamalı");
        // Geçersiz indeks meta hatası.
        let e = kos_(file_text_kancasi(i(2), 8), cok()).unwrap_err();
        assert_eq!(e.code, "E0050", "dosya tablosu dışındaki indeks reddedilmeli: {}", e.message);
        assert!(e.message.contains("file_text"), "mesaj işlevi anmalı: {}", e.message);
        // Tek dosya: 0 boş dize, başka indeks hata.
        let out = kos_(file_text_kancasi(i(0), 8), parse(UC_FN).unwrap()).unwrap();
        assert_eq!(donusler(&out)[0], 0, "tek dosyada boş dize (yalnız NUL)");
        let e = kos_(file_text_kancasi(i(1), 8), parse(UC_FN).unwrap()).unwrap_err();
        assert_eq!(e.code, "E0050", "tek dosyada 1 geçersiz: {}", e.message);
    }

    /// `uses_file(a, b)` fn 0'ın dönüş değeri olur.
    fn uses_file_kancasi(a: u64, b: u64) -> LoadedContract {
        let donus = ch(ch(ch(p(0), 0), 1), 0);
        let deger = mc(MetaFn::UsesFile, vec![i(a), i(b)]);
        kanca(0, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(donus, 0), mc(MetaFn::Int, vec![deger])])), ret(i(0))], &[])
    }

    #[test]
    fn uses_file_dosyalar_arasi_gorunurluk() {
        // Üç dosya: p (0) `use b`, b (1) `use c`, c (2) hiçbir şey. `use` satırının konumu
        // kendi dosyasını taşır (birleşik `Program.uses`).
        let cok = || {
            let mut prog = parse(UC_FN).unwrap();
            prog.files = vec![dosya("p", None), dosya("b", None), dosya("c", None)];
            let mut p_use = Span::new(1, 5);
            p_use.file = 0;
            let mut b_use = Span::new(1, 5);
            b_use.file = 1;
            prog.uses = vec![("b".into(), p_use), ("c".into(), b_use)];
            prog
        };
        let kos_ = |c: LoadedContract, prog: Program| run_program_hooks(&set_of(vec![c], vec![true]), prog, 0);
        for (a, b, want) in [(0, 0, 1), (0, 1, 1), (0, 2, 0), (1, 2, 1), (1, 0, 0), (2, 0, 0), (2, 1, 0), (2, 2, 1)] {
            let out = kos_(uses_file_kancasi(a, b), cok()).unwrap();
            assert_eq!(donusler(&out)[0], want, "uses_file({a}, {b}) {want} olmalı (kendisi ya da `use` edilen)");
        }
        // Tablo dışı indeks (iki tarafta da) meta hatası.
        for (a, b) in [(3, 0), (0, 3)] {
            let e = kos_(uses_file_kancasi(a, b), cok()).unwrap_err();
            assert_eq!(e.code, "E0050", "uses_file({a}, {b}) reddedilmeli: {}", e.message);
            assert!(e.message.contains("uses_file"), "mesaj işlevi anmalı: {}", e.message);
        }
        // Tek dosya: (0, 0) 1, başka indeks hata.
        let out = kos_(uses_file_kancasi(0, 0), parse(UC_FN).unwrap()).unwrap();
        assert_eq!(donusler(&out)[0], 1, "tek dosyada uses_file(0, 0) 1");
        let e = kos_(uses_file_kancasi(0, 1), parse(UC_FN).unwrap()).unwrap_err();
        assert_eq!(e.code, "E0050", "tek dosyada 1 geçersiz: {}", e.message);
    }
}
