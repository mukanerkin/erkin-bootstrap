//! Soyut sözdizimi ağacı (çekirdek).

use crate::span::Span;

/// Bir kaynak dosya: `@katman` satırları, `static`lar ve fonksiyonlar.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub layers: Vec<(String, Span)>,
    pub statics: Vec<StaticDef>,
    pub functions: Vec<FnDef>,
    /// Kontratlara devredilen biçimler: (kelimenin kaynak konumu, kontrat adı).
    pub expansions: Vec<(Span, String)>,
}

/// Bir kontrat dosyası: `@katman` satırları ve tam bir `contract` bildirimi.
#[derive(Debug, Clone, PartialEq)]
pub struct ContractFile {
    pub layers: Vec<(String, Span)>,
    pub contract: ContractDef,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExtendsTarget {
    Name(String),
    Path(String),
}

/// `contract ad [extends ..] { keywords/uses/parse/lower/fn }`.
#[derive(Debug, Clone, PartialEq)]
pub struct ContractDef {
    pub name: String,
    pub extends: Option<(ExtendsTarget, Span)>,
    pub keywords: Vec<(String, Span)>,
    pub uses: Vec<(String, Span)>,
    /// `FnDef.name == "parse"`, tek parametre.
    pub parse_hook: Option<FnDef>,
    /// `FnDef.name == "lower"`, tek parametre.
    pub lower_hook: Option<FnDef>,
    pub helpers: Vec<FnDef>,
    pub span: Span,
}

/// `static ad[boyut]`: BSS'te `boyut` baytlık sıfırlı alan.
#[derive(Debug, Clone, PartialEq)]
pub struct StaticDef {
    pub name: String,
    pub size: u64,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnDef {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

/// Tekli işleçler: `-x`, `~x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
}

/// İkili işleçler. Hepsi işaretsizdir; işaretli olanlar adla yazılır.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Let { name: String, value: Expr, span: Span },
    Assign { name: String, value: Expr, span: Span },
    Return { value: Expr, span: Span },
    Expr(Expr),
    /// `else if` → `els = Some(vec![Stmt::If { .. }])`.
    If { cond: Expr, then: Vec<Stmt>, els: Option<Vec<Stmt>>, span: Span },
    Label { name: String, span: Span },
    Goto { name: String, span: Span },
    /// Aralık denetimi (0..=255) ve yazmaç denetimi indirmede yapılır.
    Raw { bytes: Vec<(u64, Span)>, clobbers: Vec<(String, Span)>, span: Span },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(u64, Span),
    Str(Vec<u8>, Span),
    Name(String, Span),
    Call { name: String, args: Vec<Expr>, span: Span },
    Unary { op: UnOp, expr: Box<Expr>, span: Span },
    Binary { op: BinOp, lhs: Box<Expr>, rhs: Box<Expr>, span: Span },
    /// `&ad`
    AddrOf(String, Span),
    /// `meta.ad(..)` / `base.ad(..)`; yalnız kontrat dosyasında. `ns`: "meta" | "base".
    QualCall { ns: String, name: String, args: Vec<Expr>, span: Span },
}
