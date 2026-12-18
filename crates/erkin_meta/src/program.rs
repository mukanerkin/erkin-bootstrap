//! The `program` hook (design m4-types §5): `Program` is turned into a node tree with
//! handles, hooks walk it and change it with `replace`, then the tree becomes a
//! `Program` again. Node kinds, child order and the `replace` rules are in the "Node tree"
//! table of plan 00-shared (the contract with M4-2's `types` contract).
//!
//! Deletion and replacement by a block do not shift indexes while the hooks run: the node becomes an
//! empty/full `block`; flattening happens when the tree turns back into a `Program`.

use crate::contract::ContractSet;
use crate::host::{expr_span, Host, Item};
use crate::vm::{Memory, Vm};
use erkin_core::config::Layer;
use erkin_core::ir::MetaFn;
use erkin_syntax::ast::{BinOp, Decl, Expr, FnDef, Form, Program, StaticDef, StaticInit, Stmt, TypeExpr, UnOp};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::span::Span;
use std::cell::Cell;

/// The temporary location of items built in the program hook (lines are 1-based, so it
/// never mixes with a real location). `replace` changes it to the replaced node's location.
pub(crate) const BUILT: Span = Span::new(0, 0);

/// Node kind; with the names of `is(h, "name")`. The `kind(h)` code is its position in `KINDS` (1-based).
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
    /// `fn(T, ..) -> R`: children = parameter types then the result type (if `int` is 1).
    TypeFn,
    /// B4: a float literal; `int` holds the binary64 bit pattern. Last, so every older kind code stays as it was.
    Float,
}

/// The node kind table: `is`, `kind` and `kind_code` use only this.
const KINDS: [(Kind, &str); 34] = [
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
    (Kind::TypeFn, "type_fn"),
    (Kind::Float, "float"),
];

/// Operator codes (plan 00-shared): `op(h)` and `op_code("name")` are the name's position in this
/// table (1-based). Unary `-` gets the same code as binary `-`.
const OPS: [&str; 19] = ["+", "-", "*", "&", "|", "^", "<<", ">>", "==", "!=", "<", "<=", ">", ">=", "/", "%", "&&", "||", "~"];

/// The names of AST operators; `op_eq` and `op` look up `OPS` with these names.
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

/// What `replace` accepts in place of which node.
#[derive(PartialEq)]
enum Group {
    Expr,
    /// A statement or `block` (0 deletes).
    Stmt,
    /// `decl`, `static`, `fn` (0 deletes).
    Top,
    Type,
    /// Only a node of the same kind (`param`, `list`).
    Exact,
    /// Cannot be replaced (`program`).
    Root,
}

impl Kind {
    pub fn name(self) -> &'static str {
        KINDS.iter().find(|(k, _)| *k == self).map(|(_, n)| *n).unwrap_or("?")
    }

    pub fn from_name(s: &str) -> Option<Kind> {
        KINDS.iter().find(|(_, n)| *n == s).map(|(k, _)| *k)
    }

    /// The `kind(h)` code.
    pub fn code(self) -> u64 {
        KINDS.iter().position(|(k, _)| *k == self).map_or(0, |i| i as u64 + 1)
    }

    fn group(self) -> Group {
        use Kind::*;
        match self {
            Int | Float | Str | Name | Addr | Call | Unary | Binary | Field | Index | Cast => Group::Expr,
            Block | Let | LetBuf | Assign | Set | Return | ExprStmt | If | Label | Goto | Raw | Break | Continue => Group::Stmt,
            Decl | Static | Fn => Group::Top,
            TypeName | TypePtr | TypeArray | TypeFn => Group::Type,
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

    /// Kinds that take `type_of`/`set_type`.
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

/// The `op(h)`/`op_code("name")` code.
fn op_code(name: &str) -> Option<u64> {
    OPS.iter().position(|o| *o == name).map(|i| i as u64 + 1)
}

/// The kind of an item: nodes and items made with builders (`meta.int`, `meta.block` …).
fn item_kind(item: &Item) -> Option<Kind> {
    Some(match item {
        Item::Node(n) => n.kind,
        Item::Expr(e) => match e {
            Expr::Int(..) => Kind::Int,
            Expr::Float(..) => Kind::Float,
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
            TypeExpr::Fn(..) => Kind::TypeFn,
        },
        Item::Cursor | Item::Label(_) | Item::Map(_) => return None,
    })
}

/// The operator of an item: a `unary`/`binary` node or a built expression.
fn item_op(item: &Item) -> Option<Op> {
    match item {
        Item::Node(n) => n.op,
        Item::Expr(Expr::Unary { op, .. }) => Some(Op::Un(*op)),
        Item::Expr(Expr::Binary { op, .. }) => Some(Op::Bin(*op)),
        _ => None,
    }
}

/// The node's opaque payload that is not in the table.
#[derive(Debug, Clone, PartialEq)]
pub enum Extra {
    None,
    /// A `raw` statement as is.
    Raw(Stmt),
    /// `str` bytes.
    Bytes(Vec<u8>),
    /// The contract that owns the `decl`.
    Owner(String),
}

/// A node in the tree. Its location lives in the arena entry.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub kind: Kind,
    /// The "name" column (the word for `decl`).
    pub name: Option<String>,
    /// The "number" column (`None` if a `static` is typed).
    pub int: Option<u64>,
    pub op: Option<Op>,
    /// The "type" column: the handle of the type node.
    pub ty: Option<u64>,
    pub kids: Vec<u64>,
    pub extra: Extra,
    /// Came from `Form::Int`/`Form::Name`; becomes that form again on the way back.
    pub atom: bool,
    /// The parent node (`parent`); 0 for the root and for a node not placed yet.
    pub parent: u64,
    /// The `pub` flag (`fn`, `static`, `decl`); given back on the tree → AST conversion.
    pub public: bool,
}

impl Node {
    fn new(kind: Kind) -> Node {
        Node { kind, name: None, int: None, op: None, ty: None, kids: Vec::new(), extra: Extra::None, atom: false, parent: 0, public: false }
    }
}

// ---- AST → node ----

/// The node builder. `fix`: the location that items with the `BUILT` location take.
struct Build<'b, 'x, 'a, 'h> {
    host: &'b mut Host<'x, 'a, 'h>,
    fix: Span,
}

impl Build<'_, '_, '_, '_> {
    /// Puts the node into the arena; its children and type node take it as their parent.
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

    /// The initial value is child 0: a byte list is a `list` of `int`s, a typed list a `list`,
    /// a scalar initial value an expression node. A static without an initial value has no children.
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
            // `size_const` was resolved in the merge; program hooks see only the number.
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
            Expr::Float(v, s) => {
                let mut n = Node::new(Kind::Float);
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
            // An unnamed `addr`: child 0 is the suffix chain (M4-3).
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
            // `meta.`/`base.` in application code are rejected by the parser; if they arrive here, the same diagnostic.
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
            TypeExpr::Fn(ps, r, s) => {
                let mut kids: Vec<u64> = ps.iter().map(|p| self.ty(p)).collect();
                let mut n = Node::new(Kind::TypeFn);
                n.int = Some(r.is_some() as u64);
                if let Some(r) = r {
                    kids.push(self.ty(r));
                }
                self.with_kids(n, kids, *s)
            }
            TypeExpr::Array(e, len, s) => {
                let k = self.ty(e);
                let mut n = Node::new(Kind::TypeArray);
                n.int = Some(*len);
                self.with_kids(n, vec![k], *s)
            }
            // The merge resolves a `const` size; an unresolved name (only for callers that skip the
            // front end) becomes a `type_array` without a number and carries the name, so the contract does not see size 0.
            TypeExpr::ArrayConst(e, name, s) => {
                let k = self.ty(e);
                let mut n = Node::new(Kind::TypeArray);
                n.name = Some(name.clone());
                self.with_kids(n, vec![k], *s)
            }
        }
    }

    /// A deep copy of the node; `BUILT` locations become `fix`, the others are kept.
    fn clone_node(&mut self, h: u64) -> u64 {
        let Some((n, span)) = self.host.node(h) else { return h };
        let mut n = n.clone();
        n.kids = n.kids.iter().map(|&k| self.clone_node(k)).collect();
        n.ty = n.ty.map(|t| self.clone_node(t));
        self.put(n, span)
    }
}

/// Turns `prog` into a node tree in the `host` arena; returns the root handle.
pub(crate) fn build_program(host: &mut Host, prog: &Program) -> Result<u64, Diagnostic> {
    Build { host, fix: BUILT }.program(prog)
}

/// `bind_jumps` in program mode: the `break`/`continue` nodes under a statement node (`block` and
/// `if` bodies) become `goto` nodes in place; the handle and location stay the same.
pub(crate) fn bind_node_jumps(host: &mut Host, h: u64, brk: &str, cont: &str) {
    let Some((n, _)) = host.node(h) else { return };
    let (kind, kids) = (n.kind, n.kids.clone());
    match kind {
        Kind::Break | Kind::Continue => {
            let n = host.node_mut(h).expect("the node was read above");
            n.kind = Kind::Goto;
            n.name = Some(if kind == Kind::Break { brk } else { cont }.to_string());
        }
        Kind::Block => kids.iter().for_each(|&k| bind_node_jumps(host, k, brk, cont)),
        // Child 0 is the condition expression; it contains no statements.
        Kind::If => kids.iter().skip(1).for_each(|&k| bind_node_jumps(host, k, brk, cont)),
        _ => {}
    }
}

/// `before_returns` in program mode. If `h` is an `fn` node it applies to its body, if a statement
/// node to itself; below it only `block` and `if` bodies are entered (not inner `fn`s nor what is
/// under the `program` root). Every `return` node becomes, in place,
/// `block { let t = e; stmt; return t }`; its handle and location stay the same.
pub(crate) fn before_node_returns(host: &mut Host, f: MetaFn, h: u64, d: u64) -> Result<(), Diagnostic> {
    if !matches!(host.item(d), Some(Item::Node(n)) if n.kind.is_stmt()) && !matches!(host.item(d), Some(Item::Stmt(_)) | Some(Item::Block(_))) {
        return Err(host.bad(f.name(), "a statement or a block", d));
    }
    let Some((n, _)) = host.node(h) else { return Err(host.bad(f.name(), "block", h)) };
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
        _ => Err(host.bad(f.name(), "block", h)),
    }
}

fn wrap_node_returns(host: &mut Host, h: u64, d: u64) -> Result<(), Diagnostic> {
    let Some((n, span)) = host.node(h) else { return Ok(()) };
    let (kind, kids, parent) = (n.kind, n.kids.clone(), n.parent);
    match kind {
        Kind::Block => kids.iter().try_for_each(|&k| wrap_node_returns(host, k, d)),
        // Child 0 is the condition expression.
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
                _ => return Err(b.host.bad("before_returns", "a statement or a block", d)),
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

/// `static_buf(name, n)`: a `static name[n]` node (its location comes through `replace`).
pub(crate) fn static_node(host: &mut Host, name: String, size: u64) -> u64 {
    let mut n = Node::new(Kind::Static);
    n.name = Some(name);
    n.int = Some(size);
    host.alloc_at(Item::Node(n), BUILT)
}

/// `static_data(name, n, bytes)`: a `static name[n] = [bytes]` node (its location comes through `replace`).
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

// ---- node → AST ----

fn node_of<'h>(host: &'h Host, h: u64) -> Result<(&'h Node, Span), Diagnostic> {
    host.node(h).ok_or_else(|| host.bad("program", "a node", h))
}

fn kid(host: &Host, n: &Node, h: u64, i: usize) -> Result<u64, Diagnostic> {
    n.kids.get(i).copied().ok_or_else(|| host.bad("program", &format!("child {i} of a `{}` node", n.kind.name()), h))
}

fn name_of(host: &Host, n: &Node, h: u64) -> Result<String, Diagnostic> {
    n.name.clone().ok_or_else(|| host.bad("program", &format!("a named `{}` node", n.kind.name()), h))
}

pub(crate) fn node_expr(host: &Host, h: u64) -> Result<Expr, Diagnostic> {
    let (n, sp) = node_of(host, h)?;
    let k = |i| kid(host, n, h, i).and_then(|x| node_expr(host, x)).map(Box::new);
    Ok(match n.kind {
        Kind::Int => Expr::Int(n.int.unwrap_or(0), sp),
        Kind::Float => Expr::Float(n.int.unwrap_or(0), sp),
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
            _ => return Err(host.bad("program", "a unary operator", h)),
        },
        Kind::Binary => match n.op {
            Some(Op::Bin(op)) => Expr::Binary { op, lhs: k(0)?, rhs: k(1)?, span: sp },
            _ => return Err(host.bad("program", "a binary operator", h)),
        },
        Kind::Field => Expr::Field { base: k(0)?, name: name_of(host, n, h)?, span: sp },
        Kind::Index => Expr::Index { base: k(0)?, index: k(1)?, span: sp },
        Kind::Cast => {
            let t = n.ty.ok_or_else(|| host.bad("program", "a typed `cast`", h))?;
            Expr::Cast { expr: k(0)?, ty: node_type(host, t)?, span: sp }
        }
        _ => return Err(host.bad("program", &format!("`{}` instead of an expression", n.kind.name()), h)),
    })
}

/// A statement list: `block` nodes (nested ones included) are flattened.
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
            _ => return Err(host.bad("program", "an opaque `raw` statement", h)),
        },
        Kind::Break => Stmt::Break(span),
        Kind::Continue => Stmt::Continue(span),
        _ => return Err(host.bad("program", &format!("`{}` yerine inserted", n.kind.name()), h)),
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
        Kind::TypeFn => {
            let total = n.kids.len();
            let has_ret = n.int == Some(1);
            let params = total - has_ret as usize;
            let ps = (0..params).map(|i| kid(host, n, h, i).and_then(|x| node_type(host, x))).collect::<Result<Vec<_>, _>>()?;
            let ret = if has_ret { Some(k(params)?) } else { None };
            TypeExpr::Fn(ps, ret, sp)
        }
        _ => return Err(host.bad("program", &format!("a type in place of `{}`", n.kind.name()), h)),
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
        _ => return Err(host.bad("program", &format!("a form in place of `{}`", n.kind.name()), h)),
    })
}

/// Program level: `block`s (deleted items) are flattened, items are sorted by their kind.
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
                    // A sized static: a `list` of `int`s.
                    if k.kind != Kind::List {
                        return Err(host.bad("program", "`list` as a static's initial value", x));
                    }
                    let mut bytes = Vec::new();
                    for &b in &k.kids {
                        match node_of(host, b)? {
                            (Node { kind: Kind::Int, int, .. }, bs) => bytes.push((int.unwrap_or(0), bs)),
                            _ => return Err(host.bad("program", "`int` in a static's initial value", b)),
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
                    return Err(host.bad("program", "a parameter", x));
                }
                params.push(name_of(host, pn, x)?);
                param_types.push(pn.ty.map(|t| node_type(host, t)).transpose()?);
            }
            let body = node_stmts(host, kid(host, n, h, 1)?)?;
            let ret = n.ty.map(|t| node_type(host, t)).transpose()?;
            out.functions.push(FnDef { name: name_of(host, n, h)?, params, param_types, param_spans, ret, body, public: n.public, span });
        }
        _ => return Err(host.bad("program", &format!("`{}` instead of a decl, static or fn", n.kind.name()), h)),
    }
    Ok(())
}

/// `Program` from the root node; layers and expansion records come from `orig`.
pub(crate) fn take_program(host: &Host, root: u64, orig: &Program) -> Result<Program, Diagnostic> {
    let mut out = Program {
        layers: orig.layers.clone(),
        statics: Vec::new(),
        functions: Vec::new(),
        decls: Vec::new(),
        expansions: orig.expansions.clone(),
        uses: orig.uses.clone(),
        use_lists: orig.use_lists.clone(),
        files: orig.files.clone(),
        consts: orig.consts.clone(),
    };
    let (n, _) = node_of(host, root)?;
    for &x in &n.kids.clone() {
        node_top(host, x, &mut out)?;
    }
    Ok(out)
}

// ---- meta functions ----

impl Host<'_, '_, '_> {
    /// The node's kind name.
    /// Sets the parent of the `kids` nodes to `up`.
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
        let (n, _) = self.node(h).ok_or_else(|| self.bad("child_count", "a node", h))?;
        Ok(n.kids.len() as u64)
    }

    pub(crate) fn child_of(&self, h: u64, i: u64) -> Result<u64, Diagnostic> {
        let (n, _) = self.node(h).ok_or_else(|| self.bad("child", "a node", h))?;
        match usize::try_from(i).ok().and_then(|i| n.kids.get(i)) {
            Some(&c) => Ok(c),
            None => Err(self.bad("child", &format!("an index smaller than the `{}` node's child count ({}), {i} given", n.kind.name(), n.kids.len()), h)),
        }
    }

    fn replace(&mut self, h: u64, x: u64) -> Result<(), Diagnostic> {
        let (hk, span, up, public) = match self.node(h) {
            Some((n, sp)) => (n.kind, sp, n.parent, n.public),
            None => return Err(self.bad("replace", "a node", h)),
        };
        let g = hk.group();
        let expected = match g {
            Group::Expr => "an expression".to_string(),
            Group::Stmt => "a statement, a block or 0".to_string(),
            Group::Top => "a decl, static, fn or 0".to_string(),
            Group::Type => "a type".to_string(),
            Group::Exact => format!("a `{}` node", hk.name()),
            Group::Root => "a node other than the root".to_string(),
        };
        let wrong = |host: &Self| host.bad("replace", &format!("{expected} in place of `{}`", hk.name()), h);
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
                _ => return Err(b.host.bad("replace", "a node, an expression, a statement, a block or a type", x)),
            }
        };
        let (mut n, nspan) = self.node(new).map(|(n, s)| (n.clone(), s)).expect("the new node was just built");
        let ok = match g {
            Group::Top => n.kind.group() == Group::Top || (n.kind == Kind::Block && n.kids.is_empty()),
            Group::Exact => n.kind == hk,
            _ => n.kind.group() == g,
        };
        if !ok {
            return Err(wrong(self));
        }
        // `h` stays in place: its parent does not change, the new children know `h` as their parent.
        n.parent = up;
        // An item built in place of a top-level item (`static_buf`, `static_data`) inherits the `pub` flag.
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
            _ => return Err(self.bad("set_type", "a let, param, static, fn or cast node", h)),
        };
        let ty = if t == 0 {
            // A `cast` cannot be untyped; if a sizeless `static`'s type is removed it has neither a size nor a type.
            if n.kind == Kind::Cast || (n.kind == Kind::Static && n.int.is_none()) {
                return Err(self.bad("set_type", &format!("a type (not 0) for `{}`", n.kind.name()), h));
            }
            None
        } else {
            let mut b = Build { host: self, fix: span };
            match b.host.item(t).cloned() {
                Some(Item::Node(tn)) if tn.kind.group() == Group::Type => Some(b.clone_node(t)),
                Some(Item::Type(te)) => Some(b.ty(&te)),
                _ => return Err(b.host.bad("set_type", "a type", t)),
            }
        };
        let node = self.node_mut(h).expect("the node was checked above");
        node.ty = ty;
        // A `static` has exactly one of a size and a type.
        if node.kind == Kind::Static && ty.is_some() {
            node.int = None;
        }
        if let Some(t) = ty {
            self.adopt(&[t], h);
        }
        Ok(())
    }
}

/// Meta functions of the program hook (`Host` comes here only in `program` mode).
pub(crate) fn node_call(host: &mut Host, f: MetaFn, a: &[u64], mem: &Memory) -> Result<u64, Diagnostic> {
    let fname = f.name();
    let node = |host: &Host, h: u64| -> Result<Node, Diagnostic> {
        host.node(h).map(|(n, _)| n.clone()).ok_or_else(|| host.bad(fname, "a node", h))
    };
    match f {
        MetaFn::Is => {
            let name = host.string(f, a[1], mem, "a string")?;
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
                Kind::Int | Kind::Float | Kind::LetBuf | Kind::Static | Kind::TypeArray | Kind::TypeFn => Ok(n.int.unwrap_or(0)),
                _ => Err(host.bad(fname, "an int, let_buf, static or type_array node", a[0])),
            }
        }
        MetaFn::NameEq => {
            let n = node(host, a[0])?;
            let Some(name) = n.name else {
                return Err(host.bad(fname, "a node with a name", a[0]));
            };
            Ok((host.name_arg(f, a[1], mem)? == name) as u64)
        }
        MetaFn::OpEq => {
            let n = node(host, a[0])?;
            let want = host.string(f, a[1], mem, "an operator")?;
            let Some(op) = n.op else {
                return Err(host.bad(fname, "a unary or binary node", a[0]));
            };
            Ok((op.name() == Some(want.as_str())) as u64)
        }
        MetaFn::Parent => {
            if a[0] == 0 {
                return Ok(0);
            }
            match host.item(a[0]) {
                Some(Item::Node(n)) => Ok(n.parent),
                // Made with a builder, not placed yet.
                Some(it) if item_kind(it).is_some() => Ok(0),
                _ => Err(host.bad(fname, "a node", a[0])),
            }
        }
        MetaFn::TypeOf => {
            let n = node(host, a[0])?;
            if !n.kind.has_type() {
                return Err(host.bad(fname, "a let, param, static, fn or cast node", a[0]));
            }
            Ok(n.ty.unwrap_or(0))
        }
        MetaFn::SetType => host.set_type(a[0], a[1]).map(|_| 0),
        MetaFn::Replace => host.replace(a[0], a[1]).map(|_| 0),
        MetaFn::Layer => Ok(host.layer().unwrap_or(0)),
        // The layer of the node's file; if the file has no layer (or for a single file), the config's layer.
        MetaFn::LayerOf => {
            let (_, sp) = host.node(a[0]).ok_or_else(|| host.bad(fname, "a node", a[0]))?;
            match host.file_layer(sp.file) {
                None => Ok(host.layer().unwrap_or(0)),
                Some(l) => match Layer::parse(l) {
                    Some(l) => Ok(l as u64),
                    None => Err(host.bad(fname, &format!("a node in a file with a known layer (`@{l}` is not recognised)"), a[0])),
                },
            }
        }
        // The node's file (`Span.file`; 0 for a single file).
        MetaFn::FileOf => match host.node(a[0]) {
            Some((_, sp)) => Ok(sp.file as u64),
            None => Err(host.bad(fname, "a node", a[0])),
        },
        // Whether file i sees file j (itself or `use`); an index outside the table is E0050.
        MetaFn::UsesFile => match host.uses_file(a[0], a[1]) {
            Some(v) => Ok(v as u64),
            None => Err(host.bad(fname, "two indexes into the file table", if a[0] >= a[1] { a[0] } else { a[1] })),
        },
        MetaFn::IsPub => match host.node(a[0]) {
            Some((n, _)) if matches!(n.kind, Kind::Fn | Kind::Static | Kind::Decl) => Ok(n.public as u64),
            _ => Err(host.bad(fname, "a fn, static or decl node", a[0])),
        },
        MetaFn::StaticData => {
            let name = host.name_arg(f, a[0], mem)?;
            let bytes = match host.item(a[2]) {
                Some(Item::List(v)) => v.clone(),
                _ => return Err(host.bad(fname, "a byte list", a[2])),
            };
            if a[1] == 0 || bytes.len() as u64 > a[1] {
                return Err(host.bad(fname, &format!("a size greater than zero and not less than the byte count ({}), {} given", bytes.len(), a[1]), a[2]));
            }
            if let Some(b) = bytes.iter().find(|&&b| b > 255) {
                return Err(host.bad(fname, &format!("a byte in the range 0..=255, {b} given"), a[2]));
            }
            Ok(static_data_node(host, name, a[1], &bytes))
        }
        _ => Err(diag::meta_program_only(host.contract(), fname, None)),
    }
}

/// `kind`, `kind_code`, `op`, `op_code`: work in both modes.
pub(crate) fn code_call(host: &Host, f: MetaFn, a: &[u64], mem: &Memory) -> Result<u64, Diagnostic> {
    let fname = f.name();
    match f {
        MetaFn::Kind => {
            if a[0] == 0 {
                return Ok(0);
            }
            match host.item(a[0]).and_then(item_kind) {
                Some(k) => Ok(k.code()),
                None => Err(host.bad(fname, "a node", a[0])),
            }
        }
        MetaFn::KindCode => {
            let name = host.string(f, a[0], mem, "a string")?;
            match Kind::from_name(&name) {
                Some(k) => Ok(k.code()),
                None => Err(diag::meta_unknown_kind(host.contract(), fname, &name, host.at())),
            }
        }
        MetaFn::Op => match host.item(a[0]).and_then(item_op).and_then(Op::name).and_then(op_code) {
            Some(c) => Ok(c),
            None => Err(host.bad(fname, "a unary or binary node", a[0])),
        },
        MetaFn::OpCode => {
            let name = host.string(f, a[0], mem, "an operator")?;
            match op_code(&name) {
                Some(c) => Ok(c),
                None => Err(diag::meta_unknown_op_code(host.contract(), &name, host.at())),
            }
        }
        _ => Err(diag::meta_not_code_fn(host.contract(), fname, host.at())),
    }
}

// ---- running the hooks ----

/// Runs the contracts in `set` that are exposed and have a program hook, in set order.
/// layer: 0 @metal, 1 @sys, 2 @app, 3 @script.
pub fn run_program_hooks(set: &ContractSet, prog: Program, layer: u64) -> Result<Program, Diagnostic> {
    run_program_hooks_limited(set, prog, layer, crate::vm::PROGRAM_STEP_LIMIT)
}

/// `run_program_hooks` with step limit `limit` (for tests).
pub(crate) fn run_program_hooks_limited(set: &ContractSet, mut prog: Program, layer: u64, limit: u64) -> Result<Program, Diagnostic> {
    // The `new_name`/`new_label` counter is shared across all hooks.
    let counter = Cell::new(0);
    for (i, c) in set.contracts.iter().enumerate() {
        let Some(hook) = c.program_hook else { continue };
        if !set.exposed.get(i).copied().unwrap_or(false) {
            continue;
        }
        // Every hook runs with its own VM and its own arena.
        let mut vm = Vm::load(c.module.clone(), &c.name)?;
        let mut host = Host::for_program(&c.name, &counter, layer);
        host.set_files(prog.files.clone());
        host.set_uses(&prog.uses);
        let root = build_program(&mut host, &prog)?;
        // The temporary location of a built item does not leak into diagnostics.
        let loc = |mut e: Diagnostic| {
            if e.span == Some(BUILT) {
                e.span = None;
            }
            e
        };
        vm.call_limited(hook, &[root], &mut host, limit).map_err(loc)?;
        prog = take_program(&host, root, &prog).map_err(loc)?;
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

    // ---- helpers for writing IR by hand ----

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
    /// Jumps to `n` if `c == 0`.
    fn jz(mut c: Vec<Inst>, n: u32) -> Vec<Inst> {
        c.push(Inst::JumpIfZero(n));
        c
    }
    /// If the condition is zero, `meta.error(h, strings[msg])`; `lab` is the label reserved for this check.
    fn check(cond: Vec<Inst>, h: Vec<Inst>, msg: usize, lab: u32) -> Vec<Inst> {
        let mut v = jz(bin(IrOp::Eq, cond, i(0)), lab);
        v.extend(drop_(mc(MetaFn::Error, vec![h, s(msg)])));
        v.push(Inst::Label(lab));
        v
    }
    fn func(name: &str, params: u32, locals: u32, labels: u32, body: Vec<Vec<Inst>>) -> Function {
        let body: Vec<Inst> = body.into_iter().flatten().collect();
        Function { name: name.into(), params, locals, labels, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }
    }
    /// `walk(h, e1..en)`: walks the children first, then calls `visit(h, e1..en)`.
    fn walker(walk: usize, visit: usize, extra: u32) -> Function {
        let with_extra = |h: Vec<Inst>| {
            let mut a = vec![h];
            a.extend((1..=extra).map(p));
            a
        };
        func("walk", 1 + extra, 1, 2, vec![
            st(0, i(0)),
            lbl(0),
            jz(bin(IrOp::Ult, l(0), mc(MetaFn::ChildCount, vec![p(0)])), 1),
            drop_(cl(walk, with_extra(mc(MetaFn::Child, vec![p(0), l(0)])))),
            st(0, bin(IrOp::Add, l(0), i(1))),
            jmp(0),
            lbl(1),
            drop_(cl(visit, with_extra(p(0)))),
            ret(i(0)),
        ])
    }
    /// From the hook's parameter: the body block of the first function (when there is no decl or static).
    fn fn_block() -> Vec<Inst> {
        mc(MetaFn::Child, vec![mc(MetaFn::Child, vec![p(0), i(0)]), i(1)])
    }
    fn ch(h: Vec<Inst>, k: u64) -> Vec<Inst> {
        mc(MetaFn::Child, vec![h, i(k)])
    }

    fn contract_of(name: &str, functions: Vec<Function>, strings: &[&str], program: Option<usize>) -> LoadedContract {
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
    /// A hook contract with a single function (`program(p)`).
    fn hook(locals: u32, labels: u32, body: Vec<Vec<Inst>>, strings: &[&str]) -> LoadedContract {
        contract_of("probe", vec![func("program", 1, locals, labels, body)], strings, Some(0))
    }
    fn run(c: LoadedContract, src: &str) -> Result<Program, Diagnostic> {
        run_program_hooks(&set_of(vec![c], vec![true]), parse(src).unwrap(), 2)
    }
    fn body_of(p: &Program) -> &Vec<Stmt> {
        &p.functions[0].body
    }
    fn value_of(st: &Stmt) -> &Expr {
        match st {
            Stmt::Let { value: Some(v), .. } | Stmt::Return { value: v, .. } => v,
            _ => panic!("a statement with a value was expected: {st:?}"),
        }
    }
    fn loc(e: &Expr) -> Span {
        match e {
            Expr::Int(_, s) | Expr::Name(_, s) | Expr::Call { span: s, .. } | Expr::Binary { span: s, .. } => *s,
            _ => panic!("unexpected expression: {e:?}"),
        }
    }

    const RICH: &str = "static buf[16]
static counter: u64
fn sum(a: u32, b: *u8) -> u32 {
  let x: u32 = a / 2 % 3
  let y = -x + ~b
  let t[8]
  let z: [u8; 4]
  t[0] = 1
  b.alan = x as u8
  x = sum(x, &y)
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
    fn unchanged_program_is_same() {
        let input = parse(RICH).unwrap();
        let empty = hook(0, 0, vec![ret(i(0))], &[]);
        assert_eq!(run(empty, RICH).unwrap(), input, "an empty hook must not change the program");
        // A walker that replaces every node with itself must give the same program too.
        let visit = func("visit", 1, 0, 1, vec![
            // if it is not the root, jump to 0 and replace it with itself
            jz(mc(MetaFn::Is, vec![p(0), s(0)]), 0),
            ret(i(0)),
            lbl(0),
            drop_(mc(MetaFn::Replace, vec![p(0), p(0)])),
            ret(i(0)),
        ]);
        let c = contract_of("probe", vec![func("program", 1, 0, 0, vec![ret(cl(1, vec![p(0)]))]), walker(1, 2, 0), visit], &["program"], Some(0));
        assert_eq!(run(c, RICH).unwrap(), input, "replacing every node with itself must not change the program");
    }

    #[test]
    fn pub_and_initial_value_pass_through_tree() {
        let src = "use a, b\npub static t[4] = [1, 2]\nstatic z[2] = []\npub static K: [u32; 2] = [1, 2 + 3]\nstatic s: u64 = 5\nstatic n: u64\npub fn f() { return 0 }\nfn main() { return 0 }\n";
        let input = parse(src).unwrap();
        assert!(input.functions[0].public && input.statics[0].public, "the input must have pub flags");
        let empty = hook(0, 0, vec![ret(i(0))], &[]);
        let output = run(empty, src).unwrap();
        assert!(output.functions[0].public, "a pub fn must stay pub after an empty hook");
        assert_eq!(output, input, "an empty hook must keep pub flags and initial values");
        // A walker that replaces every node with itself walks the initial-value children too.
        let visit = func("visit", 1, 0, 1, vec![
            jz(mc(MetaFn::Is, vec![p(0), s(0)]), 0),
            ret(i(0)),
            lbl(0),
            drop_(mc(MetaFn::Replace, vec![p(0), p(0)])),
            ret(i(0)),
        ]);
        let c = contract_of("probe", vec![func("program", 1, 0, 0, vec![ret(cl(1, vec![p(0)]))]), walker(1, 2, 0), visit], &["program"], Some(0));
        assert_eq!(run(c, src).unwrap(), input, "replacing with itself must not change initial values");
        // The initial value is child 0 of the `static` node: a byte list is a `list`, a scalar an expression node.
        let kind = |h: Vec<Inst>| mc(MetaFn::Kind, vec![h]);
        let first = |k: u64| ch(ch(p(0), k), 0);
        let (list, int) = (super::Kind::List.code(), super::Kind::Int.code());
        let c = hook(0, 2, vec![
            check(bin(IrOp::Eq, kind(first(0)), i(list)), p(0), 0, 0),
            check(bin(IrOp::Eq, kind(first(3)), i(int)), p(0), 1, 1),
            ret(i(0)),
        ], &["a byte initial value is not a list", "a scalar initial value is not an int"]);
        run(c, src).expect("static 0's initial value must be a list, static 3's an int");
    }

    #[test]
    fn op_eq_logical() {
        // `return 1 && 2 || 3`: the return value is `||`, its left child `&&`.
        let src = "fn main() {\n return 1 && 2 || 3\n}";
        let value_h = || ch(ch(fn_block(), 0), 0);
        let c = hook(0, 2, vec![
            check(mc(MetaFn::OpEq, vec![value_h(), s(0)]), p(0), 2, 0),
            check(mc(MetaFn::OpEq, vec![ch(value_h(), 0), s(1)]), p(0), 2, 1),
            ret(i(0)),
        ], &["||", "&&", "operator name not recognised"]);
        let out = run(c, src).unwrap();
        assert_eq!(out, parse(src).unwrap(), "logical operators must come back from the node tree unchanged");
    }

    #[test]
    fn turn_division_into_udiv() {
        let src = "fn main() {\n let a = 10\n return a / 2 + 1\n}";
        let input = parse(src).unwrap();
        let Expr::Binary { lhs: division, .. } = value_of(&body_of(&input)[1]) else { panic!() };
        let old = loc(division);
        let visit = func("visit", 1, 1, 1, vec![
            jz(mc(MetaFn::Is, vec![p(0), s(0)]), 0),
            jz(mc(MetaFn::OpEq, vec![p(0), s(1)]), 0),
            st(0, mc(MetaFn::List, vec![])),
            drop_(mc(MetaFn::ListPush, vec![l(0), ch(p(0), 0)])),
            drop_(mc(MetaFn::ListPush, vec![l(0), ch(p(0), 1)])),
            drop_(mc(MetaFn::Replace, vec![p(0), mc(MetaFn::Call, vec![s(2), l(0)])])),
            lbl(0),
            ret(i(0)),
        ]);
        let c = contract_of(
            "probe",
            vec![func("program", 1, 0, 0, vec![ret(cl(1, vec![p(0)]))]), walker(1, 2, 0), visit],
            &["binary", "/", "udiv"],
            Some(0),
        );
        let out = run(c, src).unwrap();
        let Expr::Binary { op: BinOp::Add, lhs, rhs, .. } = value_of(&body_of(&out)[1]) else { panic!("an addition was expected: {out:?}") };
        let Expr::Call { name, args, span } = &**lhs else { panic!("a udiv call was expected: {lhs:?}") };
        assert_eq!(name, "udiv");
        assert!(matches!(&args[..], [Expr::Name(a, _), Expr::Int(2, _)] if a == "a"), "the arguments must be a and 2: {args:?}");
        assert_eq!(*span, old, "the built call must take the division's location");
        assert!(matches!(**rhs, Expr::Int(1, _)));
    }

    #[test]
    fn child_order_table() {
        let prog = parse("fn f(a, b) -> u8 {\n if a { b = 1 } else { b = 2 }\n a[0] = b\n}").unwrap();
        let c = Cell::new(0);
        let mut h = Host::for_program("probe", &c, 2);
        let root = build_program(&mut h, &prog).unwrap();
        let kind = |h: &Host, x: u64| h.kind_name(x).unwrap_or("?");
        let children = |h: &Host, x: u64| -> Vec<&'static str> {
            (0..h.child_count(x).unwrap()).map(|k| h.kind_name(h.child_of(x, k).unwrap()).unwrap_or("?")).collect()
        };
        assert_eq!(kind(&h, root), "program");
        assert_eq!(children(&h, root), vec!["fn"]);
        let f = h.child_of(root, 0).unwrap();
        assert_eq!(children(&h, f), vec!["list", "block"], "fn → [list, block]");
        assert_eq!(children(&h, h.child_of(f, 0).unwrap()), vec!["param", "param"], "parameter list");
        let b = h.child_of(f, 1).unwrap();
        assert_eq!(children(&h, b), vec!["if", "set"]);
        assert_eq!(children(&h, h.child_of(b, 0).unwrap()), vec!["name", "block", "block"], "if → [condition, block, block]");
        let set = h.child_of(b, 1).unwrap();
        assert_eq!(children(&h, set), vec!["index", "name"], "set → [place, value]");
        assert_eq!(children(&h, h.child_of(set, 0).unwrap()), vec!["name", "int"], "index → [base, index]");
        let e = h.child_of(set, 2).unwrap_err();
        assert_eq!(e.code, "E0050", "an index beyond the child count must be E0050: {}", e.message);
    }

    #[test]
    fn deletion_does_not_shift_indexes() {
        let src = "fn f() {\n let a = 1\n let b = 2\n let c = 3\n}";
        let c = hook(1, 3, vec![
            st(0, fn_block()),
            drop_(mc(MetaFn::Replace, vec![ch(l(0), 0), i(0)])),
            check(bin(IrOp::Eq, mc(MetaFn::ChildCount, vec![l(0)]), i(3)), l(0), 0, 0),
            check(mc(MetaFn::NameEq, vec![ch(l(0), 2), s(1)]), l(0), 0, 1),
            check(mc(MetaFn::Is, vec![ch(l(0), 0), s(2)]), l(0), 0, 2),
            ret(i(0)),
        ], &["index shift", "c", "block"]);
        let out = run(c, src).unwrap();
        let names: Vec<_> = body_of(&out).iter().map(|s| match s { Stmt::Let { name, .. } => name.as_str(), _ => "?" }).collect();
        assert_eq!(names, vec!["b", "c"], "a deleted statement must drop out on the way back");
    }

    #[test]
    fn replace_with_block_flattens() {
        let src = "fn f() {\n let a = 1\n let b = 2\n let c = 3\n}";
        let old = match &body_of(&parse(src).unwrap())[1] { Stmt::Let { span, .. } => *span, _ => panic!() };
        let c = hook(2, 1, vec![
            st(0, fn_block()),
            st(1, mc(MetaFn::Block, vec![])),
            drop_(mc(MetaFn::BlockPush, vec![l(1), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(7)])])])),
            drop_(mc(MetaFn::BlockPush, vec![l(1), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(8)])])])),
            drop_(mc(MetaFn::Replace, vec![ch(l(0), 1), l(1)])),
            check(bin(IrOp::Eq, mc(MetaFn::ChildCount, vec![l(0)]), i(3)), l(0), 0, 0),
            ret(i(0)),
        ], &["index shift"]);
        let out = run(c, src).unwrap();
        let b = body_of(&out);
        assert_eq!(b.len(), 4, "there must be 3 - 1 + 2 = 4 statements: {b:?}");
        assert!(matches!(&b[0], Stmt::Let { name, .. } if name == "a"));
        assert_eq!(b[1], Stmt::Expr(Expr::Int(7, old)), "a built statement must take the location of what it replaced");
        assert_eq!(b[2], Stmt::Expr(Expr::Int(8, old)));
        assert!(matches!(&b[3], Stmt::Let { name, .. } if name == "c"));
    }

    #[test]
    fn same_node_in_two_places() {
        let src = "fn f() {\n let a = 1 + 2\n let b = 0\n let c = 0\n}";
        let c = hook(2, 0, vec![
            st(0, fn_block()),
            st(1, ch(ch(l(0), 0), 0)),
            drop_(mc(MetaFn::Replace, vec![ch(ch(l(0), 1), 0), l(1)])),
            drop_(mc(MetaFn::Replace, vec![ch(ch(l(0), 2), 0), l(1)])),
            // only the left operand of the copy in b changes
            drop_(mc(MetaFn::Replace, vec![ch(ch(ch(l(0), 1), 0), 0), mc(MetaFn::Int, vec![i(9)])])),
            ret(i(0)),
        ], &[]);
        let out = run(c, src).unwrap();
        let b = body_of(&out);
        let a = value_of(&b[0]).clone();
        assert!(matches!(&a, Expr::Binary { lhs, .. } if matches!(**lhs, Expr::Int(1, _))), "a must not change: {a:?}");
        assert_eq!(value_of(&b[2]), &a, "c must be an identical copy of a's value, location included");
        let Expr::Binary { lhs, rhs, span, .. } = value_of(&b[1]) else { panic!() };
        assert_eq!(*span, loc(&a), "a node taken with child keeps its own location");
        let Expr::Binary { lhs: alhs, .. } = &a else { panic!() };
        assert_eq!(**lhs, Expr::Int(9, loc(alhs)), "b's left operand is 9, at the old operand's location");
        assert!(matches!(**rhs, Expr::Int(2, _)));
    }

    fn err(body: Vec<Vec<Inst>>, strings: &[&str], src: &str) -> Diagnostic {
        run(hook(4, 4, body, strings), src).unwrap_err()
    }

    #[test]
    fn param_node_at_its_own_location() {
        // `meta.error(the second parameter of the first function, "`{name}` parameter")`
        let src = "fn f(a, bc) {\n return a\n}";
        let param = ch(ch(mc(MetaFn::Child, vec![p(0), i(0)]), 0), 1);
        let e = err(vec![drop_(mc(MetaFn::Error, vec![param, s(0)])), ret(i(0))], &["`{name}` parameter"], src);
        assert_eq!(e.span, Some(Span::new(1, 9)), "a param node must carry its own location");
        assert!(e.message.contains("`bc` parameter"), "{{name}} must be replaced by the parameter's name: {}", e.message);
    }

    #[test]
    fn statement_instead_of_expression_e0050() {
        let src = "fn f() {\n let a = 1\n return (1 as u8)\n}";
        let e = err(vec![
            drop_(mc(MetaFn::Replace, vec![ch(ch(fn_block(), 0), 0), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(1)])])])),
            ret(i(0)),
        ], &[], src);
        assert_eq!(e.code, "E0050", "a statement instead of an expression must be E0050: {}", e.message);
        assert!(e.message.contains("replace") && e.message.contains("probe"), "the message must mention the function and the contract: {}", e.message);
        assert_eq!(e.span, Some(Span::new(2, 10)), "the location must be the replaced expression's place");
        let e = err(vec![drop_(mc(MetaFn::Replace, vec![ch(ch(fn_block(), 0), 0), i(0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "an expression cannot be deleted: {}", e.message);
        let e = err(vec![drop_(mc(MetaFn::Replace, vec![p(0), i(0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "the root cannot be replaced: {}", e.message);
        let e = err(vec![drop_(mc(MetaFn::Replace, vec![ch(fn_block(), 0), ch(ch(fn_block(), 0), 0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "an expression instead of a statement must be E0050: {}", e.message);
        let e = err(vec![drop_(mc(MetaFn::TypeOf, vec![fn_block()])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "an untyped let's type is 0, but a block's type cannot be asked: {}", e.message);
        let e = err(vec![drop_(mc(MetaFn::SetType, vec![ch(ch(fn_block(), 1), 0), i(0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "a cast's type cannot be removed: {}", e.message);
        let e = err(vec![drop_(mc(MetaFn::IntValue, vec![ch(fn_block(), 0)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "a let has no number: {}", e.message);
    }

    #[test]
    fn unknown_node_kind_e0045() {
        let e = err(vec![drop_(mc(MetaFn::Is, vec![p(0), s(0)])), ret(i(0))], &["missing"], "fn f() { }");
        assert_eq!(e.code, "E0045", "an unknown kind name must be E0045: {}", e.message);
        assert!(e.message.contains("missing") && e.message.contains("probe"), "the message must mention the kind name and the contract: {}", e.message);
        // Known names return 1/0.
        let c = hook(0, 2, vec![
            check(mc(MetaFn::Is, vec![p(0), s(0)]), p(0), 2, 0),
            check(bin(IrOp::Eq, mc(MetaFn::Is, vec![p(0), s(1)]), i(0)), p(0), 2, 1),
            ret(i(0)),
        ], &["program", "fn", "is is wrong"]);
        run(c, "fn f() { }").unwrap();
    }

    #[test]
    fn read_and_remove_type() {
        let src = "fn f(n: u64) {\n let x: u32 = 1\n}";
        let input = parse(src).unwrap();
        let c = hook(4, 3, vec![
            st(0, fn_block()),
            st(1, ch(l(0), 0)),
            st(2, mc(MetaFn::TypeOf, vec![l(1)])),
            check(mc(MetaFn::Is, vec![l(2), s(1)]), l(1), 0, 0),
            check(mc(MetaFn::NameEq, vec![l(2), s(2)]), l(1), 0, 1),
            drop_(mc(MetaFn::SetType, vec![l(1), i(0)])),
            check(bin(IrOp::Eq, mc(MetaFn::TypeOf, vec![l(1)]), i(0)), l(1), 0, 2),
            // the parameter's type (u64) becomes the function's return type
            st(3, ch(ch(ch(p(0), 0), 0), 0)),
            drop_(mc(MetaFn::SetType, vec![ch(p(0), 0), mc(MetaFn::TypeOf, vec![l(3)])])),
            ret(i(0)),
        ], &["type error", "type_name", "u32"]);
        let out = run(c, src).unwrap();
        assert!(matches!(&body_of(&out)[0], Stmt::Let { ty: None, value: Some(Expr::Int(1, _)), .. }), "the type must be removed: {:?}", body_of(&out)[0]);
        assert_eq!(out.functions[0].ret, input.functions[0].param_types[0], "the return type must be the parameter's type (with its location)");
        assert_eq!(out.functions[0].param_types, input.functions[0].param_types, "the parameter type must stay in place");
    }

    /// The top-level form `fixed NAME = e`: parse → [name, e]; the program hook deletes the decl
    /// and replaces the `NAME` names with `e`.
    fn fixed_contract(parse_kancasi: bool) -> LoadedContract {
        let parse = func("parse", 1, 2, 0, vec![
            st(0, mc(MetaFn::ParseIdent, vec![p(0)])),
            drop_(mc(MetaFn::ExpectSymbol, vec![p(0), s(0)])),
            st(1, mc(MetaFn::List, vec![])),
            drop_(mc(MetaFn::ListPush, vec![l(1), l(0)])),
            drop_(mc(MetaFn::ListPush, vec![l(1), mc(MetaFn::ParseExpr, vec![p(0)])])),
            ret(l(1)),
        ]);
        let program = func("program", 1, 2, 0, vec![
            st(0, ch(p(0), 0)),
            st(1, ch(l(0), 0)),
            drop_(mc(MetaFn::Replace, vec![l(0), i(0)])),
            drop_(cl(2, vec![p(0), ch(l(1), 0), ch(l(1), 1)])),
            ret(i(0)),
        ]);
        let visit = func("visit", 3, 0, 1, vec![
            jz(mc(MetaFn::Is, vec![p(0), s(1)]), 0),
            jz(mc(MetaFn::NameEq, vec![p(0), p(1)]), 0),
            drop_(mc(MetaFn::Replace, vec![p(0), p(2)])),
            lbl(0),
            ret(i(0)),
        ]);
        let mut c = contract_of("fixed_set", vec![parse, program, walker(2, 3, 2), visit], &["=", "name"], Some(1));
        c.parse_hook = parse_kancasi.then_some(0);
        c.keywords = vec!["fixed".into()];
        c
    }

    #[test]
    fn decl_form_and_deletion() {
        let set = set_of(vec![fixed_contract(true)], vec![true]);
        let ex = Expander::new(&set, true).unwrap();
        let prog = parse_with("fixed X = 42\nfn main() {\n return X + X\n}", &ex).unwrap();
        assert_eq!(prog.decls.len(), 1);
        let d = &prog.decls[0];
        assert_eq!((d.keyword.as_str(), d.contract.as_str(), d.span), ("fixed", "fixed_set", Span::new(1, 1)));
        let Form::List(parts, _) = &d.form else { panic!("a list was expected: {:?}", d.form) };
        assert!(matches!(&parts[..], [Form::Name(x, _), Form::Expr(Expr::Int(42, _))] if x == "X"), "the form must be [X, 42]: {parts:?}");
        let out = run_program_hooks(&set, prog, 2).unwrap();
        assert!(out.decls.is_empty(), "the decl must be deleted: {:?}", out.decls);
        assert!(
            matches!(value_of(&body_of(&out)[0]), Expr::Binary { lhs, rhs, .. } if matches!(**lhs, Expr::Int(42, _)) && matches!(**rhs, Expr::Int(42, _))),
            "the Xs must be 42: {:?}", body_of(&out)[0]
        );
    }

    #[test]
    fn decl_without_parse_e0045() {
        let set = set_of(vec![fixed_contract(false)], vec![true]);
        let ex = Expander::new(&set, true).unwrap();
        let e = parse_with("fn main() { }\nfixed X = 42\n", &ex).unwrap_err();
        assert_eq!(e.code, "E0045", "a top-level form without a parse hook must be E0045: {}", e.message);
        assert!(e.message.contains("`fixed`") && e.message.contains("`fixed_set`") && e.message.contains("parse"), "the message must mention the word, the contract and parse: {}", e.message);
        assert_eq!(e.span, Some(Span::new(2, 1)), "the location must be the word's place");
    }

    #[test]
    fn parse_type_and_form_conversion() {
        // tag *[u8; 4]  → Form::Type; a number that is not a handle is Form::Int
        let parse = func("parse", 1, 1, 0, vec![
            st(0, mc(MetaFn::List, vec![])),
            drop_(mc(MetaFn::ListPush, vec![l(0), mc(MetaFn::ParseType, vec![p(0)])])),
            drop_(mc(MetaFn::ListPush, vec![l(0), i(5)])),
            drop_(mc(MetaFn::ListPush, vec![l(0), mc(MetaFn::ParseBlock, vec![p(0)])])),
            ret(l(0)),
        ]);
        let mut c = contract_of("tags", vec![parse], &[], None);
        c.parse_hook = Some(0);
        c.keywords = vec!["tag".into()];
        let set = set_of(vec![c], vec![true]);
        let ex = Expander::new(&set, true).unwrap();
        let prog = parse_with("tag *[u8; 4] { return 1 }\nfn main() { }", &ex).unwrap();
        let Form::List(v, _) = &prog.decls[0].form else { panic!("a list was expected") };
        let Form::Type(TypeExpr::Ptr(inner, Span { line: 1, col: 5, .. })) = &v[0] else { panic!("a pointer type was expected: {:?}", v[0]) };
        assert!(matches!(&**inner, TypeExpr::Array(e, 4, _) if matches!(&**e, TypeExpr::Name(n, _) if n == "u8")), "[u8; 4] was expected: {inner:?}");
        assert_eq!(v[1], Form::Int(5, Span::new(1, 1)), "a number that is not a handle is Form::Int, at the word's location");
        assert!(matches!(&v[2], Form::Block(b, _) if b.len() == 1), "a block must be Form::Block: {:?}", v[2]);
        // There is no cursor in the program hook.
        let e = err(vec![drop_(mc(MetaFn::ParseType, vec![i(1 << 62 | 1)])), ret(i(0))], &[], "fn f() { }");
        assert_eq!(e.code, "E0050", "there is no cursor handle in the program hook: {}", e.message);
    }

    #[test]
    fn wrong_form_item_e0050() {
        let parse = func("parse", 1, 0, 0, vec![ret(mc(MetaFn::Map, vec![]))]);
        let mut c = contract_of("tags", vec![parse], &[], None);
        c.parse_hook = Some(0);
        c.keywords = vec!["tag".into()];
        let set = set_of(vec![c], vec![true]);
        let ex = Expander::new(&set, true).unwrap();
        let e = parse_with("tag\nfn main() { }", &ex).unwrap_err();
        assert_eq!(e.code, "E0050", "a table cannot be a form item: {}", e.message);
    }

    #[test]
    fn layer_value() {
        let c = || hook(0, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(ch(fn_block(), 0), 0), mc(MetaFn::Int, vec![mc(MetaFn::Layer, vec![])])])), ret(i(0))], &[]);
        for k in [0, 3] {
            let out = run_program_hooks(&set_of(vec![c()], vec![true]), parse("fn main() {\n return 9\n}").unwrap(), k).unwrap();
            assert!(matches!(value_of(&body_of(&out)[0]), Expr::Int(v, _) if *v == k), "layer() must be {k}: {:?}", body_of(&out)[0]);
        }
    }

    #[test]
    fn hooks_in_order_and_only_exposed() {
        // A sets the return value to 10, B doubles it; the disabled C would set 99.
        let set_to = |v: u64| hook(0, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(ch(fn_block(), 0), 0), mc(MetaFn::Int, vec![i(v)])])), ret(i(0))], &[]);
        let double = hook(1, 0, vec![
            st(0, ch(ch(fn_block(), 0), 0)),
            drop_(mc(MetaFn::Replace, vec![l(0), mc(MetaFn::Binary, vec![s(0), l(0), mc(MetaFn::Int, vec![i(2)])])])),
            ret(i(0)),
        ], &["*"]);
        let mut missing = set_to(5);
        missing.program_hook = None;
        let set = set_of(vec![missing, set_to(10), double, set_to(99)], vec![true, true, true, false]);
        let out = run_program_hooks(&set, parse("fn main() {\n return 0\n}").unwrap(), 2).unwrap();
        assert!(
            matches!(value_of(&body_of(&out)[0]), Expr::Binary { op: BinOp::Mul, lhs, .. } if matches!(**lhs, Expr::Int(10, _))),
            "the order must be A then B, the disabled contract must not run: {:?}", body_of(&out)[0]
        );
    }

    #[test]
    fn program_step_limit() {
        let c = hook(0, 1, vec![lbl(0), jmp(0)], &[]);
        let e = run_program_hooks_limited(&set_of(vec![c], vec![true]), parse("fn f() { }").unwrap(), 2, 1000).unwrap_err();
        assert_eq!(e.code, "E0042", "an infinite loop must give E0042: {}", e.message);
        assert!(e.message.contains("1000"), "the diagnostic must mention the given limit: {}", e.message);
    }

    #[test]
    fn built_node_location() {
        let src = "fn main() {\n let a = 0\n   return 5\n}";
        let five = loc(value_of(&body_of(&parse(src).unwrap())[1]));
        let c = hook(0, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(ch(fn_block(), 1), 0), mc(MetaFn::Int, vec![i(6)])])), ret(i(0))], &[]);
        let out = run(c, src).unwrap();
        assert_eq!(value_of(&body_of(&out)[1]), &Expr::Int(6, five), "the built int must take the old node's location");
        // meta.error(h, ..) gives the node's location.
        let e = err(vec![drop_(mc(MetaFn::Error, vec![ch(ch(fn_block(), 1), 0), s(0)])), ret(i(0))], &["never"], src);
        assert_eq!((e.code, e.span), ("E0045", Some(five)), "the error must be at the node's location: {}", e.message);
        // An error without a location does not carry the built node's temporary location.
        let e = err(vec![drop_(mc(MetaFn::Error, vec![mc(MetaFn::Int, vec![i(1)]), s(0)])), ret(i(0))], &["never"], src);
        assert!(e.span.is_none_or(|s| s.line > 0), "the temporary location must not leak: {:?}", e.span);
    }


    // ---- M4-1b: kind, op, parent ----

    /// The "Node kind codes" table of plan 00-shared (from the plan, not from the code).
    const PLAN_KINDS: [&str; 30] = [
        "program", "fn", "param", "static", "decl", "block", "list", "let", "let_buf", "assign",
        "set", "return", "expr_stmt", "if", "label", "goto", "raw", "int", "str", "name",
        "addr", "call", "unary", "binary", "field", "index", "cast", "type_name", "type_ptr", "type_array",
    ];
    /// The "Operator codes" list of plan 00-shared.
    const PLAN_OPS: [&str; 19] = ["+", "-", "*", "&", "|", "^", "<<", ">>", "==", "!=", "<", "<=", ">", ">=", "/", "%", "&&", "||", "~"];

    fn equals(a: Vec<Inst>, b: Vec<Inst>) -> Vec<Inst> {
        bin(IrOp::Eq, a, b)
    }

    #[test]
    fn kind_codes_table() {
        let src = "fn f(a) {\n let z: [u8; 4]\n return a + 1\n}";
        let c = hook(1, 5, vec![
            st(0, fn_block()),
            check(equals(mc(MetaFn::Kind, vec![p(0)]), i(1)), p(0), 0, 0),
            check(equals(mc(MetaFn::Kind, vec![ch(p(0), 0)]), i(2)), p(0), 0, 1),
            check(equals(mc(MetaFn::Kind, vec![ch(ch(l(0), 1), 0)]), i(24)), p(0), 0, 2),
            check(equals(mc(MetaFn::Kind, vec![mc(MetaFn::TypeOf, vec![ch(l(0), 0)])]), i(30)), p(0), 0, 3),
            check(equals(mc(MetaFn::Kind, vec![i(0)]), i(0)), p(0), 0, 4),
            ret(i(0)),
        ], &["kind code is wrong"]);
        run(c, src).unwrap();
        // A handle that is not a node is E0050.
        let e = err(vec![drop_(mc(MetaFn::Kind, vec![mc(MetaFn::Map, vec![])])), ret(i(0))], &[], "fn f() { }");
        assert_eq!(e.code, "E0050", "a table has no kind: {}", e.message);
    }

    #[test]
    fn kind_code_and_kind_agree() {
        // Each of the 30 names in the plan gives the code of its position.
        let mut body = Vec::new();
        for (k, _) in PLAN_KINDS.iter().enumerate() {
            body.push(check(equals(mc(MetaFn::KindCode, vec![s(k + 1)]), i(k as u64 + 1)), p(0), 0, k as u32));
        }
        // kind(h) == kind_code("binary")
        body.push(check(
            equals(mc(MetaFn::Kind, vec![ch(ch(fn_block(), 0), 0)]), mc(MetaFn::KindCode, vec![s(24)])),
            p(0), 0, 30,
        ));
        body.push(ret(i(0)));
        let mut strs = vec!["kind_code is wrong"];
        strs.extend(PLAN_KINDS);
        run(hook(0, 31, body, &strs), "fn f(a) {\n return a + 1\n}").unwrap();
        let e = err(vec![drop_(mc(MetaFn::KindCode, vec![s(0)])), ret(i(0))], &["missing"], "fn f() { }");
        assert_eq!(e.code, "E0045", "an unknown kind name must be E0045: {}", e.message);
        assert!(e.message.contains("missing") && e.message.contains("probe"), "the message must mention the name and the contract: {}", e.message);
    }

    #[test]
    fn break_continue_codes() {
        // B1.5 contract: `break` 31, `continue` 32; they come back from the tree unchanged.
        let src = "fn f(a) {\n break\n if a { continue }\n}";
        let c = hook(1, 4, vec![
            st(0, fn_block()),
            check(equals(mc(MetaFn::Kind, vec![ch(l(0), 0)]), i(31)), p(0), 0, 0),
            check(equals(mc(MetaFn::Kind, vec![ch(ch(ch(l(0), 1), 1), 0)]), i(32)), p(0), 0, 1),
            check(equals(mc(MetaFn::KindCode, vec![s(1)]), i(31)), p(0), 0, 2),
            check(equals(mc(MetaFn::KindCode, vec![s(2)]), i(32)), p(0), 0, 3),
            ret(i(0)),
        ], &["break/continue code is wrong", "break", "continue"]);
        assert_eq!(run(c, src).unwrap(), parse(src).unwrap(), "break/continue must come back from the tree unchanged");
    }

    #[test]
    fn bind_jumps_in_program_mode() {
        // bind_jumps(body, "brk", "cont"): every break/continue, nested `if`s included, becomes goto.
        let src = "fn f(a) {\n break\n if a { continue } else { if a { break } }\n}";
        let c = hook(0, 0, vec![
            drop_(mc(MetaFn::BindJumps, vec![fn_block(), s(0), s(1)])),
            ret(i(0)),
        ], &["brk", "cont"]);
        let out = run(c, src).unwrap();
        let g = body_of(&out);
        assert_eq!(g[0], Stmt::Goto { name: "brk".into(), span: Span::new(2, 2) }, "break → goto brk, the location is the break's");
        let Stmt::If { then, els: Some(els), .. } = &g[1] else { panic!("an if was expected: {:?}", g[1]) };
        assert_eq!(then[0], Stmt::Goto { name: "cont".into(), span: Span::new(3, 9) });
        let Stmt::If { then: inner, .. } = &els[0] else { panic!("an inner if was expected") };
        assert_eq!(inner[0], Stmt::Goto { name: "brk".into(), span: Span::new(3, 34) });
    }

    #[test]
    fn built_item_kind() {
        let c = hook(0, 4, vec![
            check(equals(mc(MetaFn::Kind, vec![mc(MetaFn::Int, vec![i(5)])]), i(18)), p(0), 0, 0),
            check(equals(mc(MetaFn::Kind, vec![mc(MetaFn::Block, vec![])]), i(6)), p(0), 0, 1),
            check(equals(mc(MetaFn::Kind, vec![mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(5)])])]), i(13)), p(0), 0, 2),
            check(equals(mc(MetaFn::Kind, vec![mc(MetaFn::StaticBuf, vec![s(1), i(8)])]), i(4)), p(0), 0, 3),
            ret(i(0)),
        ], &["the built item's kind is wrong", "t"]);
        run(c, "fn f() { }").unwrap();
    }

    #[test]
    fn op_codes() {
        let src = "fn f(a) {\n let x = a / 2\n let y = -a\n let z = ~a\n}";
        let value_ = |k: u64| ch(ch(fn_block(), k), 0);
        let mut body = vec![
            check(equals(mc(MetaFn::Op, vec![value_(0)]), i(15)), p(0), 0, 0),
            check(equals(mc(MetaFn::Op, vec![value_(1)]), i(2)), p(0), 0, 1),
            check(equals(mc(MetaFn::Op, vec![value_(2)]), i(19)), p(0), 0, 2),
        ];
        for (k, _) in PLAN_OPS.iter().enumerate() {
            body.push(check(equals(mc(MetaFn::OpCode, vec![s(k + 1)]), i(k as u64 + 1)), p(0), 0, 3 + k as u32));
        }
        body.push(ret(i(0)));
        let mut strs = vec!["operator code is wrong"];
        strs.extend(PLAN_OPS);
        run(hook(0, 22, body, &strs), src).unwrap();
        let e = err(vec![drop_(mc(MetaFn::Op, vec![ch(ch(ch(fn_block(), 0), 0), 1)])), ret(i(0))], &[], src);
        assert_eq!(e.code, "E0050", "an int node has no operator: {}", e.message);
        let e = err(vec![drop_(mc(MetaFn::OpCode, vec![s(0)])), ret(i(0))], &["**"], src);
        assert_eq!(e.code, "E0045", "an unknown operator must be E0045: {}", e.message);
        assert!(e.message.contains("**"), "the message must mention the operator: {}", e.message);
    }

    #[test]
    fn parent_chain() {
        let src = "fn f(a) {\n return a + 1\n}";
        // 0: block, 1: return, 2: binary
        let c = hook(3, 6, vec![
            st(0, fn_block()),
            st(1, ch(l(0), 0)),
            st(2, ch(l(1), 0)),
            check(equals(mc(MetaFn::Parent, vec![l(2)]), l(1)), p(0), 0, 0),
            check(equals(mc(MetaFn::Parent, vec![l(1)]), l(0)), p(0), 0, 1),
            check(equals(mc(MetaFn::Parent, vec![l(0)]), ch(p(0), 0)), p(0), 0, 2),
            check(equals(mc(MetaFn::Parent, vec![ch(p(0), 0)]), p(0)), p(0), 0, 3),
            check(equals(mc(MetaFn::Parent, vec![p(0)]), i(0)), p(0), 0, 4),
            // An item not placed yet is 0.
            check(equals(mc(MetaFn::Parent, vec![mc(MetaFn::Int, vec![i(1)])]), i(0)), p(0), 0, 5),
            ret(i(0)),
        ], &["parent is wrong"]);
        run(c, src).unwrap();
    }

    #[test]
    fn parent_after_replace() {
        let src = "fn f(a) {\n return a + 1\n let b = a * 2\n}";
        // 0: block, 1: return, 2: a + 1, 3: a * 2
        let c = hook(4, 7, vec![
            st(0, fn_block()),
            st(1, ch(l(0), 0)),
            st(2, ch(l(1), 0)),
            st(3, ch(ch(l(0), 1), 0)),
            // replace with a node taken with child (a deep copy)
            drop_(mc(MetaFn::Replace, vec![l(2), l(3)])),
            check(equals(mc(MetaFn::Parent, vec![l(2)]), l(1)), p(0), 0, 0),
            check(equals(mc(MetaFn::Parent, vec![ch(l(2), 0)]), l(2)), p(0), 0, 1),
            check(equals(mc(MetaFn::Parent, vec![ch(l(3), 0)]), l(3)), p(0), 0, 2),
            // replace with an item made with a builder
            drop_(mc(MetaFn::Replace, vec![l(2), mc(MetaFn::Binary, vec![s(1), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(2)])])])),
            check(equals(mc(MetaFn::Parent, vec![l(2)]), l(1)), p(0), 0, 3),
            check(equals(mc(MetaFn::Parent, vec![ch(l(2), 1)]), l(2)), p(0), 0, 4),
            // replace a statement with a block: the block in the same place, its contents under it
            drop_(mc(MetaFn::Replace, vec![l(1), mc(MetaFn::BlockPush, vec![mc(MetaFn::Block, vec![]), mc(MetaFn::Return, vec![mc(MetaFn::Int, vec![i(3)])])])])),
            check(equals(mc(MetaFn::Parent, vec![l(1)]), l(0)), p(0), 0, 5),
            check(equals(mc(MetaFn::Parent, vec![ch(l(1), 0)]), l(1)), p(0), 0, 6),
            ret(i(0)),
        ], &["parent after replace is wrong", "+"]);
        run(c, src).unwrap();
    }

    #[test]
    fn let_buf_builder() {
        let src = "static s[8]\nfn f() {\n let a = 0\n}";
        let input = parse(src).unwrap();
        let (let_loc, static_loc) = (match &body_of(&input)[0] { Stmt::Let { span, .. } => *span, _ => panic!() }, input.statics[0].span);
        let c = hook(0, 0, vec![
            drop_(mc(MetaFn::Replace, vec![ch(ch(ch(p(0), 1), 1), 0), mc(MetaFn::LetBuf, vec![s(0), i(16)])])),
            drop_(mc(MetaFn::Replace, vec![ch(p(0), 0), mc(MetaFn::StaticBuf, vec![s(1), i(32)])])),
            ret(i(0)),
        ], &["t", "u"]);
        let out = run(c, src).unwrap();
        assert_eq!(body_of(&out)[0], Stmt::LetBuf { name: "t".into(), size: 16, size_const: None, span: let_loc }, "let_buf → Stmt::LetBuf");
        assert_eq!(out.statics, vec![StaticDef { name: "u".into(), size: Some(32), size_const: None, ty: None, init: None, init_expr: None, public: false, span: static_loc }], "static_buf → a static node");
        // int_value: let_buf and static size
        let c = hook(0, 2, vec![
            check(bin(IrOp::Eq, mc(MetaFn::IntValue, vec![ch(p(0), 0)]), i(8)), p(0), 0, 0),
            check(mc(MetaFn::NameEq, vec![ch(p(0), 0), s(1)]), p(0), 0, 1),
            ret(i(0)),
        ], &["size is wrong", "s"]);
        run(c, src).unwrap();
    }

    #[test]
    fn addr_suffix_node() {
        let src = "fn f(a) {\n return &a.b[1]\n}\nfn main() { return &a }";
        let prog = parse(src).unwrap();
        let c = Cell::new(0);
        let mut h = Host::for_program("probe", &c, 2);
        let root = build_program(&mut h, &prog).unwrap();
        let ret_node = h.child_of(h.child_of(h.child_of(root, 0).unwrap(), 1).unwrap(), 0).unwrap();
        let addr = h.child_of(ret_node, 0).unwrap();
        assert_eq!(h.kind_name(addr), Some("addr"));
        assert_eq!(h.child_count(addr).unwrap(), 1, "the single child of a `&` with a suffix chain is the base expression");
        assert_eq!(h.kind_name(h.child_of(addr, 0).unwrap()), Some("index"));
        assert!(h.item_name(addr).is_none(), "a place address has no name");
        // A named `&a` stays without children.
        let main_ret = h.child_of(h.child_of(h.child_of(root, 1).unwrap(), 1).unwrap(), 0).unwrap();
        let nm = h.child_of(main_ret, 0).unwrap();
        assert_eq!(h.child_count(nm).unwrap(), 0);
        assert_eq!(h.item_name(nm).as_deref(), Some("a"));
        // Round trip: an empty hook does not change the program.
        let empty = hook(0, 0, vec![ret(i(0))], &[]);
        assert_eq!(run(empty, src).unwrap(), prog, "a place address must come back from the node unchanged");
    }

    // ---- M5: per-file layer and statics with initial values ----

    /// A hook that sets the return value of three functions to `layer_of(fn)`.
    fn layer_hook(n: u64) -> LoadedContract {
        let mut body = Vec::new();
        for k in 0..n {
            let ret_node = ch(ch(ch(p(0), k), 1), 0);
            body.push(drop_(mc(MetaFn::Replace, vec![ch(ret_node, 0), mc(MetaFn::Int, vec![mc(MetaFn::LayerOf, vec![ch(p(0), k)])])])));
        }
        body.push(ret(i(0)));
        hook(0, 0, body, &[])
    }
    const THREE_FN: &str = "fn a() {\n return 9\n}\nfn b() {\n return 9\n}\nfn c() {\n return 9\n}";
    fn file_info(module: &str, layer: Option<&str>) -> FileInfo {
        FileInfo { module: module.into(), path: format!("src/{module}.erkin"), layer: layer.map(str::to_string) }
    }
    fn returns(p: &Program) -> Vec<u64> {
        p.functions.iter().map(|f| match value_of(&f.body[0]) { Expr::Int(v, _) => *v, e => panic!("an int was expected: {e:?}") }).collect()
    }

    #[test]
    fn layer_of_file_layer() {
        let mut prog = parse(THREE_FN).unwrap();
        prog.functions[1].span.file = 1;
        prog.functions[2].span.file = 2;
        prog.files = vec![file_info("p", Some("metal")), file_info("b", Some("sys")), file_info("c", None)];
        let out = run_program_hooks(&set_of(vec![layer_hook(3)], vec![true]), prog, 3).unwrap();
        // a: the @metal file 0; b: the @sys file 1; c: a file without a layer takes the config layer (3).
        assert_eq!(returns(&out), vec![0, 1, 3], "every fn must take its own file's layer");
    }

    #[test]
    fn layer_of_single_file() {
        for k in [0, 2, 3] {
            let out = run_program_hooks(&set_of(vec![layer_hook(3)], vec![true]), parse(THREE_FN).unwrap(), k).unwrap();
            assert_eq!(returns(&out), vec![k; 3], "with an empty file table layer_of = layer() = {k}");
        }
    }

    #[test]
    fn layer_of_unknown_layer_diagnosed() {
        let mut prog = parse(THREE_FN).unwrap();
        prog.files = vec![file_info("p", Some("space"))];
        let e = run_program_hooks(&set_of(vec![layer_hook(1)], vec![true]), prog, 0).unwrap_err();
        assert_eq!(e.code, "E0050", "an unrecognised file layer must not pass silently: {}", e.message);
        assert!(e.message.contains("layer_of"), "the message must mention the function: {}", e.message);
    }

    /// The `replace(child(p, 0), static_data("u", n, [byte..]))` hook.
    fn static_data_hook(n: u64, bytes: &[u64]) -> LoadedContract {
        let mut body = vec![st(0, mc(MetaFn::List, vec![]))];
        for &b in bytes {
            body.push(drop_(mc(MetaFn::ListPush, vec![l(0), i(b)])));
        }
        body.push(drop_(mc(MetaFn::Replace, vec![ch(p(0), 0), mc(MetaFn::StaticData, vec![s(0), i(n), l(0)])])));
        body.push(ret(i(0)));
        hook(1, 0, body, &["u"])
    }

    #[test]
    fn static_data_builds_static_with_initial_value() {
        let src = "static t: u64\nfn main() { return 0 }";
        let loc = parse(src).unwrap().statics[0].span;
        let out = run(static_data_hook(4, &[1, 255]), src).unwrap();
        assert_eq!(
            out.statics,
            vec![StaticDef { name: "u".into(), size: Some(4), size_const: None, ty: None, init: Some(vec![(1, loc), (255, loc)]), init_expr: None, public: false, span: loc }],
            "static_data must build a sized static node with a byte initial value; the location is the replaced node's"
        );
        // An empty list: an empty initial value (all bytes zero).
        let out = run(static_data_hook(2, &[]), src).unwrap();
        assert_eq!(out.statics[0].init, Some(vec![]), "an empty byte list must be an empty initial value");
    }

    #[test]
    fn static_data_wrong_byte_and_count() {
        let src = "static t: u64\nfn main() { return 0 }";
        let e = run(static_data_hook(4, &[1, 256]), src).unwrap_err();
        assert_eq!(e.code, "E0050", "a byte outside 0..=255 must be rejected: {}", e.message);
        assert!(e.message.contains("static_data"), "the message must mention the function: {}", e.message);
        let e = run(static_data_hook(2, &[1, 2, 3]), src).unwrap_err();
        assert_eq!(e.code, "E0050", "more bytes than the size must be rejected: {}", e.message);
        let e = run(static_data_hook(0, &[]), src).unwrap_err();
        assert_eq!(e.code, "E0050", "a zero size must be rejected: {}", e.message);
    }

    #[test]
    fn file_of_and_is_pub() {
        // The return value is `file_of(fn) * 10 + is_pub(fn)`.
        let mut body = Vec::new();
        for k in 0..3 {
            let ret_node = ch(ch(ch(p(0), k), 1), 0);
            let value_of = bin(IrOp::Add, bin(IrOp::Mul, mc(MetaFn::FileOf, vec![ch(p(0), k)]), i(10)), mc(MetaFn::IsPub, vec![ch(p(0), k)]));
            body.push(drop_(mc(MetaFn::Replace, vec![ch(ret_node, 0), mc(MetaFn::Int, vec![value_of])])));
        }
        body.push(ret(i(0)));
        let c = || hook(0, 0, body.clone(), &[]);
        let mut prog = parse(THREE_FN).unwrap();
        prog.functions[1].span.file = 2;
        prog.functions[1].public = true;
        prog.functions[2].span.file = 1;
        prog.files = vec![file_info("p", None), file_info("b", None), file_info("c", None)];
        let out = run_program_hooks(&set_of(vec![c()], vec![true]), prog, 0).unwrap();
        assert_eq!(returns(&out), vec![0, 21, 10], "file_of must be span.file, is_pub the pub flag");
        // file_of is 0 for a single file.
        let out = run_program_hooks(&set_of(vec![c()], vec![true]), parse(THREE_FN).unwrap(), 0).unwrap();
        assert_eq!(returns(&out), vec![0, 0, 0], "file_of 0 for a single file, no pub");
        // is_pub only on fn, static and decl nodes.
        let c = hook(0, 0, vec![drop_(mc(MetaFn::IsPub, vec![ch(ch(p(0), 0), 1)])), ret(i(0))], &[]);
        let e = run(c, THREE_FN).unwrap_err();
        assert_eq!(e.code, "E0050", "a block node has no pub flag: {}", e.message);
        assert!(e.message.contains("is_pub"), "the message must mention the function: {}", e.message);
    }

    #[test]
    fn top_level_replace_keeps_pub() {
        // `types` replaces a typed static with `static_buf`/`static_data`; `pub` must not be lost.
        let src = "pub static t: u64\nstatic u: u64\nfn main() { return 0 }";
        let c = |f: MetaFn| {
            let mut body = Vec::new();
            for k in 0..2 {
                let new_node = match f {
                    MetaFn::StaticBuf => mc(f, vec![ch(p(0), k), i(8)]),
                    _ => mc(f, vec![ch(p(0), k), i(8), mc(MetaFn::List, vec![])]),
                };
                body.push(drop_(mc(MetaFn::Replace, vec![ch(p(0), k), new_node])));
            }
            body.push(ret(i(0)));
            hook(0, 0, body, &[])
        };
        for f in [MetaFn::StaticBuf, MetaFn::StaticData] {
            let out = run(c(f), src).unwrap();
            assert_eq!((out.statics[0].public, out.statics[1].public), (true, false), "pub must be kept when replacing with `{}`", f.name());
        }
    }

    /// `file_text(file, &local0, max)`: the result becomes fn 0's return value,
    /// `length << 32 | load32(&local0)`.
    fn file_text_hook(file_info: Vec<Inst>, max: u64) -> LoadedContract {
        use erkin_core::ir::Width;
        let mut value_of = vec![Inst::AddrLocal(0), Inst::PushInt(0), Inst::Store(Width::W64)];
        value_of.extend(mc(MetaFn::FileText, vec![file_info, vec![Inst::AddrLocal(0)], i(max)]));
        value_of.extend([Inst::PushInt(32), Inst::Bin(IrOp::Shl), Inst::AddrLocal(0), Inst::Load(Width::W32), Inst::Bin(IrOp::Or)]);
        let ret_node = ch(ch(ch(p(0), 0), 1), 0);
        hook(2, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(ret_node, 0), mc(MetaFn::Int, vec![value_of])])), ret(i(0))], &[])
    }

    #[test]
    fn file_text_writes_file_path() {
        let multi = || {
            let mut prog = parse(THREE_FN).unwrap();
            prog.functions[1].span.file = 1;
            prog.files = vec![file_info("p", None), file_info("b", Some("sys"))];
            prog
        };
        let run_ = |c: LoadedContract, prog: Program| run_program_hooks(&set_of(vec![c], vec![true]), prog, 0);
        // fn b's file: "src/b.erkin"; max 8 → 7 bytes "src/b.e" and NUL.
        let out = run_(file_text_hook(mc(MetaFn::FileOf, vec![ch(p(0), 1)]), 8), multi()).unwrap();
        assert_eq!(returns(&out)[0], 7 << 32 | 0x2f63_7273, "7 bytes starting with `src/` must be written");
        // max 5 → "src/" and NUL; max 0 → nothing is written.
        let out = run_(file_text_hook(i(1), 5), multi()).unwrap();
        assert_eq!(returns(&out)[0], 4 << 32 | 0x2f63_7273, "max 5: four bytes and NUL");
        let out = run_(file_text_hook(i(0), 0), multi()).unwrap();
        assert_eq!(returns(&out)[0], 0, "max 0 must write nothing");
        // An invalid index is a meta error.
        let e = run_(file_text_hook(i(2), 8), multi()).unwrap_err();
        assert_eq!(e.code, "E0050", "an index outside the file table must be rejected: {}", e.message);
        assert!(e.message.contains("file_text"), "the message must mention the function: {}", e.message);
        // A single file: 0 is the empty string, any other index an error.
        let out = run_(file_text_hook(i(0), 8), parse(THREE_FN).unwrap()).unwrap();
        assert_eq!(returns(&out)[0], 0, "the empty string for a single file (only NUL)");
        let e = run_(file_text_hook(i(1), 8), parse(THREE_FN).unwrap()).unwrap_err();
        assert_eq!(e.code, "E0050", "1 is invalid for a single file: {}", e.message);
    }

    /// `uses_file(a, b)` becomes fn 0's return value.
    fn uses_file_hook(a: u64, b: u64) -> LoadedContract {
        let ret_node = ch(ch(ch(p(0), 0), 1), 0);
        let value_of = mc(MetaFn::UsesFile, vec![i(a), i(b)]);
        hook(0, 0, vec![drop_(mc(MetaFn::Replace, vec![ch(ret_node, 0), mc(MetaFn::Int, vec![value_of])])), ret(i(0))], &[])
    }

    #[test]
    fn uses_file_visibility_between_files() {
        // Three files: p (0) `use b`, b (1) `use c`, c (2) nothing. The location of the `use` line
        // carries its own file (the merged `Program.uses`).
        let multi = || {
            let mut prog = parse(THREE_FN).unwrap();
            prog.files = vec![file_info("p", None), file_info("b", None), file_info("c", None)];
            let mut p_use = Span::new(1, 5);
            p_use.file = 0;
            let mut b_use = Span::new(1, 5);
            b_use.file = 1;
            prog.uses = vec![("b".into(), p_use), ("c".into(), b_use)];
            prog
        };
        let run_ = |c: LoadedContract, prog: Program| run_program_hooks(&set_of(vec![c], vec![true]), prog, 0);
        for (a, b, want) in [(0, 0, 1), (0, 1, 1), (0, 2, 0), (1, 2, 1), (1, 0, 0), (2, 0, 0), (2, 1, 0), (2, 2, 1)] {
            let out = run_(uses_file_hook(a, b), multi()).unwrap();
            assert_eq!(returns(&out)[0], want, "uses_file({a}, {b}) must be {want} (itself or a file it `use`s)");
        }
        // An index outside the table (on either side) is a meta error.
        for (a, b) in [(3, 0), (0, 3)] {
            let e = run_(uses_file_hook(a, b), multi()).unwrap_err();
            assert_eq!(e.code, "E0050", "uses_file({a}, {b}) must be rejected: {}", e.message);
            assert!(e.message.contains("uses_file"), "the message must mention the function: {}", e.message);
        }
        // A single file: (0, 0) is 1, any other index an error.
        let out = run_(uses_file_hook(0, 0), parse(THREE_FN).unwrap()).unwrap();
        assert_eq!(returns(&out)[0], 1, "uses_file(0, 0) is 1 for a single file");
        let e = run_(uses_file_hook(0, 1), parse(THREE_FN).unwrap()).unwrap_err();
        assert_eq!(e.code, "E0050", "1 is invalid for a single file: {}", e.message);
    }
}
