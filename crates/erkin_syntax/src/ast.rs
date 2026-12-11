//! Soyut sözdizimi ağacı (M1 çekirdek alt kümesi).

use crate::span::Span;

/// Bir kaynak dosya: `@katman` satırları ve fonksiyonlar.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub layers: Vec<(String, Span)>,
    pub functions: Vec<FnDef>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnDef {
    pub name: String,
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    Let { name: String, value: Expr, span: Span },
    Assign { name: String, value: Expr, span: Span },
    Return { value: Expr, span: Span },
    Expr(Expr),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(u64, Span),
    Str(Vec<u8>, Span),
    Name(String, Span),
    Call { name: String, args: Vec<Expr>, span: Span },
}
