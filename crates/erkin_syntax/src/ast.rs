//! Abstract syntax tree (core).

use crate::span::Span;

/// A source file or the combined program: `@layer` lines, `use`, `static`s and functions.
#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub layers: Vec<(String, Span)>,
    pub statics: Vec<StaticDef>,
    pub functions: Vec<FnDef>,
    /// Top-level contract forms; only `program` hooks see them.
    pub decls: Vec<Decl>,
    /// Forms handed over to contracts: (source location of the word, contract name).
    pub expansions: Vec<(Span, String)>,
    /// The file names in the `use a, b` line, with their locations.
    pub uses: Vec<(String, Span)>,
    /// Selective `use lib { a, b }` items (step 4.5): only the listed names of `lib` are visible from this file.
    /// `lib` is also in `uses`.
    pub use_lists: Vec<UseList>,
    /// The combined program's file table (index = `Span.file`); empty for a single file.
    pub files: Vec<FileInfo>,
    /// `const NAME = value` definitions (B1.5). Merging substitutes them before the hooks and
    /// empties the list; contracts and `lower` never see `const`.
    pub consts: Vec<ConstDef>,
}

/// One `lib { a, b }` item of a `use` line.
#[derive(Debug, Clone, PartialEq)]
pub struct UseList {
    /// The module (path) as written in `uses`.
    pub module: String,
    /// The listed names, each with its own location; never empty (the parser rejects `{ }`).
    pub names: Vec<(String, Span)>,
}

/// `[pub] const NAME = value`: only at the top level.
#[derive(Debug, Clone, PartialEq)]
pub struct ConstDef {
    pub name: String,
    pub value: ConstValue,
    pub public: bool,
    /// Location of the `const` keyword.
    pub span: Span,
    /// Location of the name.
    pub name_span: Span,
}

/// A `const` value: the core does no arithmetic, only these forms may be written.
#[derive(Debug, Clone, PartialEq)]
pub enum ConstValue {
    /// An integer literal or a character literal.
    Int(u64, Span),
    /// A float literal: the binary64 bit pattern (B4).
    Float(u64, Span),
    /// `-literal`; when substituted it stays `-literal` (for the type contract's literal rule).
    Neg(u64, Span),
    /// Another `const` name.
    Name(String, Span),
}

/// A source file in the combined program: module name, path and `@layer`.
#[derive(Debug, Clone, PartialEq)]
pub struct FileInfo {
    pub module: String,
    pub path: String,
    pub layer: Option<String>,
}

/// A contract file: `@layer` lines and one complete `contract` declaration.
#[derive(Debug, Clone, PartialEq)]
pub struct ContractFile {
    pub layers: Vec<(String, Span)>,
    pub contract: ContractDef,
}

/// B2: a profile file `profile <name> { contracts [..]  forbid [..] }`.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileFile {
    pub name: String,
    /// Location of the name.
    pub name_span: Span,
    /// The contracts brought in, in the order written.
    pub contracts: Vec<(String, Span)>,
    /// The forbidden capabilities.
    pub forbid: Vec<(String, Span)>,
    /// Step 4.5: default target, layer and memory model (`target <name>`, `layer <name>`, `memory <name>`), if given.
    pub target: Option<(String, Span)>,
    pub layer: Option<(String, Span)>,
    pub memory: Option<(String, Span)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExtendsTarget {
    Name(String),
    Path(String),
}

/// `contract name [extends ..] { keywords/uses/provides/libs/parse/lower/fn }`.
#[derive(Debug, Clone, PartialEq)]
pub struct ContractDef {
    pub name: String,
    pub extends: Option<(ExtendsTarget, Span)>,
    pub keywords: Vec<(String, Span)>,
    pub uses: Vec<(String, Span)>,
    /// B2: `provides [heap]`: the capabilities the contract provides (a profile's `forbid` checks these).
    pub provides: Vec<(String, Span)>,
    /// B2: `libs [mem]`: library modules the opened code depends on (in `use` path form).
    pub libs: Vec<(String, Span)>,
    /// `FnDef.name == "parse"`, one parameter.
    pub parse_hook: Option<FnDef>,
    /// `FnDef.name == "lower"`, one parameter.
    pub lower_hook: Option<FnDef>,
    /// `FnDef.name == "program"`, one parameter.
    pub program_hook: Option<FnDef>,
    pub helpers: Vec<FnDef>,
    pub span: Span,
}

/// `static name[size]`: a zeroed `size`-byte area in BSS; `static name: T`: typed
/// (its meaning comes from a contract). Exactly one of `size` and `ty` is `Some`.
#[derive(Debug, Clone, PartialEq)]
pub struct StaticDef {
    pub name: String,
    pub size: Option<u64>,
    /// `static name[NAME]`: a `const` name written in the size position; merging turns it into `size`.
    pub size_const: Option<(String, Span)>,
    pub ty: Option<TypeExpr>,
    /// `static name[N] = [b0, ..]`: the items and their locations; range and count are checked in `lower`.
    pub init: Option<Vec<(u64, Span)>>,
    /// Typed `static name: T = ..`; a contract gives its meaning (and its lowering).
    pub init_expr: Option<StaticInit>,
    /// `pub static`
    pub public: bool,
    pub span: Span,
}

/// The initial value of a typed static: `= 5` or `= [a, b, c]` (a list is read only here).
#[derive(Debug, Clone, PartialEq)]
pub enum StaticInit {
    Scalar(Expr),
    /// The items and the location of `[`.
    List(Vec<Expr>, Span),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnDef {
    pub name: String,
    pub params: Vec<String>,
    /// Same length as `params`; an unannotated parameter is `None`.
    pub param_types: Vec<Option<TypeExpr>>,
    /// Same length as `params`; the location of each parameter name.
    pub param_spans: Vec<Span>,
    /// `-> T`
    pub ret: Option<TypeExpr>,
    pub body: Vec<Stmt>,
    /// `pub fn`
    pub public: bool,
    pub span: Span,
}

/// A type expression: `name` · `*T` · `[T; N]` · `fn(T, ..) -> R`. The core reads it but gives it no meaning.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpr {
    Name(String, Span),
    Ptr(Box<TypeExpr>, Span),
    Array(Box<TypeExpr>, u64, Span),
    /// `[T; NAME]`: the size is a `const` name; merging turns it into `Array`, contracts never see it.
    ArrayConst(Box<TypeExpr>, String, Span),
    /// `fn(T1, .., Tn) -> R` or `fn(T1, .., Tn)` (no result): a function pointer's type.
    Fn(Vec<TypeExpr>, Option<Box<TypeExpr>>, Span),
}

impl TypeExpr {
    pub fn span(&self) -> Span {
        match self {
            TypeExpr::Name(_, s) | TypeExpr::Ptr(_, s) | TypeExpr::Array(_, _, s) | TypeExpr::ArrayConst(_, _, s) | TypeExpr::Fn(_, _, s) => *s,
        }
    }
}

/// A top-level contract form (such as `struct P { .. }`): the word, the owning contract and
/// the form read by the contract's `parse` hook.
#[derive(Debug, Clone, PartialEq)]
pub struct Decl {
    pub keyword: String,
    pub contract: String,
    pub form: Form,
    /// A declaration starting with `pub` (`pub struct ..`); the contract applies the visibility.
    pub public: bool,
    pub span: Span,
}

/// The parsed form of a declaration.
#[derive(Debug, Clone, PartialEq)]
pub enum Form {
    Int(u64, Span),
    Name(String, Span),
    Expr(Expr),
    Type(TypeExpr),
    List(Vec<Form>, Span),
    Block(Vec<Stmt>, Span),
}

/// Unary operators: `-x`, `~x`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UnOp {
    Neg,
    Not,
}

/// Binary operators. All are unsigned; signed ones are written by name.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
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
    /// `&&`: short-circuit logical and; the result is 0 or 1.
    LogAnd,
    /// `||`: short-circuit logical or; the result is 0 or 1.
    LogOr,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Stmt {
    /// `let name [: T] [= e]`; if `value` is `None` then `ty` is `Some`.
    Let { name: String, ty: Option<TypeExpr>, value: Option<Expr>, span: Span },
    /// `let name[N]`: an N-byte zeroed buffer on the stack; `name` is its address. In `let name[NAME]`
    /// `size_const` is the `const` name written in the size position; merging turns it into `size`.
    LetBuf { name: String, size: u64, size_const: Option<(String, Span)>, span: Span },
    Assign { name: String, value: Expr, span: Span },
    /// `place = e`; `place` is a `Field` or an `Index`.
    Set { place: Expr, value: Expr, span: Span },
    Return { value: Expr, span: Span },
    Expr(Expr),
    /// `else if` → `els = Some(vec![Stmt::If { .. }])`.
    If { cond: Expr, then: Vec<Stmt>, els: Option<Vec<Stmt>>, span: Span },
    Label { name: String, span: Span },
    Goto { name: String, span: Span },
    /// The range check (0..=255) and the register check happen during lowering.
    Raw { bytes: Vec<(u64, Span)>, clobbers: Vec<(String, Span)>, span: Span },
    /// `break`: the core reads it, its meaning comes from a loop contract (`meta.bind_jumps`); if left over, E0073.
    Break(Span),
    /// `continue`: like `break`.
    Continue(Span),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Int(u64, Span),
    /// A float literal: the binary64 bit pattern (B4). The core treats it as that word; the `types` contract gives it type `f64`.
    Float(u64, Span),
    Str(Vec<u8>, Span),
    Name(String, Span),
    Call { name: String, args: Vec<Expr>, span: Span },
    Unary { op: UnOp, expr: Box<Expr>, span: Span },
    Binary { op: BinOp, lhs: Box<Expr>, rhs: Box<Expr>, span: Span },
    /// `&name`
    AddrOf(String, Span),
    /// `&name.f`, `&name[i]`, `&name.f[i].g` (M4-3): `place` is the suffix chain (`Field`/`Index`).
    /// The core gives it no meaning; a contract (`types`) translates it, and if left over, E0053.
    AddrOfPlace { place: Box<Expr>, span: Span },
    /// `meta.name(..)` / `base.name(..)`; only in contract files. `ns`: "meta" | "base".
    QualCall { ns: String, name: String, args: Vec<Expr>, span: Span },
    /// `e.name`
    Field { base: Box<Expr>, name: String, span: Span },
    /// `e[i]`
    Index { base: Box<Expr>, index: Box<Expr>, span: Span },
    /// `e as T`
    Cast { expr: Box<Expr>, ty: TypeExpr, span: Span },
}
