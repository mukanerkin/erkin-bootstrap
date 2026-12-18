//! The expander side of the meta API (design §7): the handle arena and `MetaHost`.

use crate::vm::{Memory, MetaHost};
use erkin_core::ir::MetaFn;
use crate::program::{self, Node, BUILT};
use erkin_syntax::ast::{BinOp, Expr, FileInfo, Form, Stmt, TypeExpr};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::parser::Cursor;
use erkin_syntax::span::Span;
use std::cell::Cell;
use std::collections::HashMap;

/// An arena entry. Handle = 1-based index; 0 means null.
#[derive(Debug, Clone)]
pub enum Item {
    Cursor,
    Expr(Expr),
    Stmt(Stmt),
    Block(Vec<Stmt>),
    Name(String, Span),
    Label(String),
    List(Vec<u64>),
    /// The `meta.map()` table.
    Map(Table),
    /// A type expression read with `meta.parse_type`.
    Type(TypeExpr),
    /// A node in the `program` hook's node tree (`crate::program`).
    Node(Node),
}

/// A table key: name/label handles compare by their text, other numbers by their value.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MapKey {
    Int(u64),
    Text(String),
}

/// A `meta.map()` table. Keys are also kept in insertion order: `map_keys` returns them
/// in that order, so `HashMap` iteration order never leaks into any output.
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

    /// Writing to an existing key does not change the order.
    fn set(&mut self, k: MapKey, v: u64) {
        if self.values.insert(k.clone(), v).is_none() {
            self.order.push(k);
        }
    }
}

/// Handles are tagged with this bit; since VM memory cannot reach this size, a string
/// address can never collide with a handle. The null handle is 0.
const TAG: u64 = 1 << 62;

/// Core operators (design §7).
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
        | Expr::Float(_, s)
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

/// The meta API of a single expansion: it has its own arena, while the `new_name`/`new_label`
/// counter is shared across the expander.
pub struct Host<'x, 'a, 'h> {
    contract: &'x str,
    at: Span,
    counter: &'x Cell<u64>,
    /// Every entry with its source location: those read with `parse_*` carry their own location, built ones carry `at`.
    arena: Vec<(Item, Span)>,
    cur: Option<&'x mut Cursor<'a, 'h>>,
    /// `Some(layer)`: `program` hook mode; the node functions and `layer()` are available.
    layer: Option<u64>,
    /// The merged program's file table (index = `Span.file`); empty for a single file.
    files: Vec<FileInfo>,
    /// `(i, j)`: file i wrote `use <module of j>` (in the program hook).
    uses: Vec<(usize, usize)>,
    /// B3: line and source text of the expressions read with `parse_expr`, by handle.
    origins: HashMap<u64, (u32, String)>,
    /// B3: the word that opened this expansion (what `source_text` of the cursor writes).
    word: String,
}

impl<'x, 'a, 'h> Host<'x, 'a, 'h> {
    /// Without `cur`, the reading functions (`parse_*`, `expect_*`, ...) give E0045.
    pub fn new(contract: &'x str, at: Span, counter: &'x Cell<u64>, cur: Option<&'x mut Cursor<'a, 'h>>) -> Self {
        Host { contract, at, counter, arena: vec![(Item::Cursor, at)], cur, layer: None, files: Vec::new(), uses: Vec::new(), origins: HashMap::new(), word: String::new() }
    }

    /// `program` hook mode: there is no cursor; built items carry the temporary `BUILT` location
    /// and take the location of the node they are placed into through `replace`.
    pub fn for_program(contract: &'x str, counter: &'x Cell<u64>, layer: u64) -> Self {
        Host { contract, at: BUILT, counter, arena: Vec::new(), cur: None, layer: Some(layer), files: Vec::new(), uses: Vec::new(), origins: HashMap::new(), word: String::new() }
    }

    /// Records the statement word that triggered this expansion.
    pub(crate) fn set_word(&mut self, w: &str) {
        self.word = w.to_string();
    }

    /// The contract's name.
    pub(crate) fn contract(&self) -> &str {
        self.contract
    }

    /// The location of the word that triggered the hook.
    pub(crate) fn at(&self) -> Span {
        self.at
    }

    /// Turns the item returned by the `parse` hook into a top-level form (design §4).
    pub fn take_form(&self, h: u64) -> Result<Form, Diagnostic> {
        self.form_at(h, 0)
    }

    fn form_at(&self, h: u64, depth: usize) -> Result<Form, Diagnostic> {
        if h & TAG == 0 {
            return Ok(Form::Int(h, self.at));
        }
        let expected = "a form item (a number, name, expression, type, list or block)";
        // A list containing itself would be an infinite form; the depth cannot exceed the arena size.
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

    // ---- node tree access (`crate::program`) ----

    pub(crate) fn alloc_at(&mut self, item: Item, span: Span) -> u64 {
        self.arena.push((item, span));
        TAG | self.arena.len() as u64
    }

    /// The node and its location; `None` for a handle that is not a node.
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

    /// Replaces the node's shape and location in place (the handle stays the same).
    pub(crate) fn set_node(&mut self, h: u64, n: Node, span: Span) {
        if let Some(slot) = self.index(h).and_then(|i| self.arena.get_mut(i)) {
            *slot = (Item::Node(n), span);
        }
    }

    /// The layer (in `program` mode).
    pub(crate) fn layer(&self) -> Option<u64> {
        self.layer
    }

    /// The merged program's file table in the program hook (`Program.files`).
    pub(crate) fn set_files(&mut self, files: Vec<FileInfo>) {
        self.files = files;
    }

    /// The merged program's `use` lines (`Program.uses`; the location's file is the file that wrote `use`).
    /// A module name not in the file table (uncle rejects this earlier with E0056) is not ignored:
    /// having no entry in the table it enters no pair, and `uses_file` returns 0.
    pub(crate) fn set_uses(&mut self, uses: &[(String, Span)]) {
        self.uses = uses
            .iter()
            .filter_map(|(m, sp)| self.files.iter().position(|f| f.module == *m).map(|j| (sp.file as usize, j)))
            .collect();
    }

    /// `uses_file(i, j)`: whether file i sees file j. An index outside the table is `None`; for a
    /// single file only 0 is valid.
    pub(crate) fn uses_file(&self, i: u64, j: u64) -> Option<bool> {
        let n = self.files.len().max(1) as u64;
        if i >= n || j >= n {
            return None;
        }
        Some(i == j || self.uses.contains(&(i as usize, j as usize)))
    }

    /// The file's `@layer` name; `None` if the file is not in the table or has no layer.
    pub(crate) fn file_layer(&self, file: u32) -> Option<&str> {
        self.files.get(file as usize).and_then(|f| f.layer.as_deref())
    }

    /// The file's path relative to the project root (`src/object.erkin`); for a single file file 0 is the empty string.
    fn file_path(&self, file: u64) -> Option<&str> {
        if self.files.is_empty() {
            return (file == 0).then_some("");
        }
        usize::try_from(file).ok().and_then(|i| self.files.get(i)).map(|f| f.path.as_str())
    }

    /// The `Cursor` handle (always 1).
    pub fn cursor_handle(&self) -> u64 {
        TAG | 1
    }

    /// Adds an entry to the arena and returns its handle; its location is `at`.
    pub fn alloc(&mut self, item: Item) -> u64 {
        self.alloc_at(item, self.at)
    }

    /// The handle's entry (for tests and the expander).
    pub fn item(&self, h: u64) -> Option<&Item> {
        self.entry(h).map(|(i, _)| i)
    }

    fn entry(&self, h: u64) -> Option<&(Item, Span)> {
        self.index(h).and_then(|i| self.arena.get(i))
    }

    /// The arena index of a tagged handle; an untagged value is not a handle.
    fn index(&self, h: u64) -> Option<usize> {
        if h & TAG == 0 {
            return None;
        }
        usize::try_from(h & !TAG).ok()?.checked_sub(1)
    }

    /// The default form (design §3): the list `[parse_expr, parse_block]`.
    pub fn default_form(&mut self) -> Result<u64, Diagnostic> {
        let e = self.read_expr()?;
        let b = self.read_block()?;
        Ok(self.alloc(Item::List(vec![e, b])))
    }

    /// Turns the block handle returned by the `lower` hook into a statement list.
    pub fn take_block(&mut self, h: u64) -> Result<Vec<Stmt>, Diagnostic> {
        match self.item(h) {
            Some(Item::Block(v)) => Ok(v.clone()),
            Some(Item::Stmt(st)) => Ok(vec![st.clone()]),
            _ => Err(self.bad("lower", "a block", h)),
        }
    }

    // ---- helpers ----

    pub(crate) fn bad(&self, func: &str, expected: &str, h: u64) -> Diagnostic {
        let span = self.entry(h).map(|(_, s)| *s).unwrap_or(self.at);
        diag::bad_handle(self.contract, func, expected, Some(span))
    }


    fn cursor(&mut self, f: MetaFn, h: u64) -> Result<&mut Cursor<'a, 'h>, Diagnostic> {
        if !matches!(self.item(h), Some(Item::Cursor)) {
            return Err(self.bad(f.name(), "a cursor", h));
        }
        let err = diag::meta_no_cursor(self.contract, f.name(), self.at);
        match self.cur.as_deref_mut() {
            Some(c) => Ok(c),
            None => Err(err),
        }
    }

    fn read_expr(&mut self) -> Result<u64, Diagnostic> {
        let c = self.cursor(MetaFn::ParseExpr, TAG | 1)?;
        let start = c.span();
        let e = c.parse_expr()?;
        let text = c.text_since(start);
        let sp = expr_span(&e);
        let h = self.alloc_at(Item::Expr(e), sp);
        self.origins.insert(h, (start.line, text));
        Ok(h)
    }

    fn read_block(&mut self) -> Result<u64, Diagnostic> {
        let c = self.cursor(MetaFn::ParseBlock, TAG | 1)?;
        let at = c.span();
        let b = c.parse_block()?;
        Ok(self.alloc_at(Item::Block(b), at))
    }

    /// An expression argument: a built expression or (in the program hook) an expression node.
    fn expr(&self, f: MetaFn, h: u64) -> Result<Expr, Diagnostic> {
        match self.item(h) {
            Some(Item::Expr(e)) => Ok(e.clone()),
            Some(Item::Node(n)) if n.kind.is_expr() => program::node_expr(self, h),
            _ => Err(self.bad(f.name(), "an expression", h)),
        }
    }

    /// A name argument: a `Name` handle (`parse_ident`/`new_name`) or a string literal.
    /// In the program hook a node that has a name may be given too.
    pub(crate) fn name_arg(&self, f: MetaFn, h: u64, mem: &Memory) -> Result<String, Diagnostic> {
        if h & TAG != 0 {
            return match self.item(h) {
                Some(Item::Name(n, _)) => Ok(n.clone()),
                Some(Item::Node(Node { name: Some(n), .. })) => Ok(n.clone()),
                _ => Err(self.bad(f.name(), "a name", h)),
            };
        }
        self.string(f, h, mem, "a name")
    }

    /// A label argument: a `Label` handle (`new_label`) or a string literal.
    fn label_arg(&self, f: MetaFn, h: u64, mem: &Memory) -> Result<String, Diagnostic> {
        if h & TAG != 0 {
            return match self.item(h) {
                Some(Item::Label(n)) => Ok(n.clone()),
                _ => Err(self.bad(f.name(), "a label", h)),
            };
        }
        self.string(f, h, mem, "a label")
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
            _ => Err(self.bad(f.name(), "a list", h)),
        }
    }

    /// A table key. String literals are addresses, so they do not count as text; a text key
    /// is given as a name (`meta.name`, `parse_ident`, `new_name`) or a label handle.
    /// The name of an item that has one (name, label, name expression, named node); otherwise `None`.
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
            _ => Err(self.bad(f.name(), "an integer, name or label key", k)),
        }
    }

    fn map_mut(&mut self, f: MetaFn, h: u64) -> Result<&mut Table, Diagnostic> {
        let err = self.bad(f.name(), "a table", h);
        match self.index(h).and_then(|i| self.arena.get_mut(i)) {
            Some((Item::Map(m), _)) => Ok(m),
            _ => Err(err),
        }
    }

    /// The `load`/`store` width: 8, 16, 32 or 64.
    fn width(&self, f: MetaFn, w: u64) -> Result<u64, Diagnostic> {
        match w {
            8 | 16 | 32 | 64 => Ok(w),
            _ => Err(diag::meta_bad_width(self.contract, f.name(), w, self.at)),
        }
    }

    /// `bind_jumps(block, brk, cont)`: every `break` in the block (nested `if` bodies included)
    /// becomes `goto brk` and every `continue` `goto cont`; locations are kept. In expansion mode the
    /// block is a built statement list, in program mode a node tree. Since the inner loop's `lower`
    /// runs first, its statements are already `goto`s; only the remaining ones are bound here.
    fn bind_jumps(&mut self, f: MetaFn, h: u64, brk: &str, cont: &str) -> Result<(), Diagnostic> {
        let idx = self.index(h);
        match idx.and_then(|i| self.arena.get_mut(i)) {
            Some((Item::Block(v), _)) => {
                bind_stmts(v, brk, cont);
                Ok(())
            }
            Some((Item::Stmt(st), _)) => {
                bind_stmts(std::slice::from_mut(st), brk, cont);
                Ok(())
            }
            Some((Item::Node(n), _)) if n.kind.is_stmt() => {
                program::bind_node_jumps(self, h, brk, cont);
                Ok(())
            }
            _ => Err(self.bad(f.name(), "a block", h)),
        }
    }

    /// `before_returns(block, stmt)`: every `return e` in the block (nested `if` bodies included)
    /// becomes `{ let t = e; stmt; return t }` (`t` is a `$` name like `new_name`'s); the value
    /// is computed before the statement. In expansion mode the block is a built statement list, in
    /// program mode a node tree (inner `fn`s are not entered there). `stmt` is a statement or a block.
    fn before_returns(&mut self, f: MetaFn, h: u64, d: u64) -> Result<(), Diagnostic> {
        if let Some((Item::Node(_), _)) = self.entry(h) {
            return program::before_node_returns(self, f, h, d);
        }
        let inserted = match self.item(d) {
            Some(Item::Stmt(st)) => vec![st.clone()],
            Some(Item::Block(v)) => v.clone(),
            _ => return Err(self.bad(f.name(), "a statement or a block", d)),
        };
        let i = self.index(h);
        let (stmts, was_block) = match i.and_then(|i| self.arena.get_mut(i)) {
            Some((Item::Block(v), _)) => (std::mem::take(v), true),
            Some((Item::Stmt(st), _)) => (vec![st.clone()], false),
            _ => return Err(self.bad(f.name(), "a block", h)),
        };
        let out = wrap_returns(stmts, &inserted, &mut || self.fresh('v'));
        let item = match (was_block, out.len()) {
            (false, 1) => Item::Stmt(out.into_iter().next().expect("a single statement")),
            _ => Item::Block(out),
        };
        let slot = i.and_then(|i| self.arena.get_mut(i)).expect("the handle was read above");
        slot.0 = item;
        Ok(())
    }

    /// The program hook's names are kept apart from expansions' by the `p` prefix.
    pub(crate) fn fresh(&self, tag: char) -> String {
        let n = self.counter.get();
        self.counter.set(n + 1);
        let pre = if self.layer.is_some() { "p" } else { "" };
        format!("${}${pre}{}{}", self.contract, tag, n)
    }
}

/// The name shown to the user: the merge's private name `$<module>$<name>` shows as just `<name>`.
/// Contract-generated names (`$<contract>$L3`, `$<contract>$v3`; in the program hook
/// `$<contract>$pL3`, `$<contract>$pv3`) stay as they are. Rule: starts with `$`, has a non-empty
/// part before the second `$` and after it a non-empty name without `$`; if the name has the
/// form `p?[Lv][0-9]+` it is contract-generated.
pub(crate) fn user_name(n: &str) -> &str {
    let Some(rest) = n.strip_prefix('$') else { return n };
    let Some((module, local)) = rest.split_once('$') else { return n };
    if module.is_empty() || local.is_empty() || local.contains('$') {
        return n;
    }
    let tail = local.strip_prefix('p').unwrap_or(local);
    let fresh = tail.len() > 1 && matches!(tail.as_bytes()[0], b'L' | b'v') && tail[1..].bytes().all(|b| b.is_ascii_digit());
    if fresh { n } else { local }
}

/// The expansion mode of `before_returns`: every `return e` → `let t = e`, `stmt`, `return t`
/// (three statements in place; `let` is valid in nested blocks too).
fn wrap_returns(stmts: Vec<Stmt>, inserted: &[Stmt], fresh: &mut dyn FnMut() -> String) -> Vec<Stmt> {
    let mut out = Vec::with_capacity(stmts.len());
    for st in stmts {
        match st {
            Stmt::Return { value, span } => {
                let t = fresh();
                out.push(Stmt::Let { name: t.clone(), ty: None, value: Some(value), span });
                out.extend(inserted.iter().cloned());
                out.push(Stmt::Return { value: Expr::Name(t, span), span });
            }
            Stmt::If { cond, then, els, span } => {
                let then = wrap_returns(then, inserted, fresh);
                let els = els.map(|e| wrap_returns(e, inserted, fresh));
                out.push(Stmt::If { cond, then, els, span });
            }
            st => out.push(st),
        }
    }
    out
}

/// Binds the `break`/`continue`s in a statement list (nested `if` bodies included) to labels.
fn bind_stmts(stmts: &mut [Stmt], brk: &str, cont: &str) {
    for st in stmts {
        match st {
            Stmt::Break(span) => *st = Stmt::Goto { name: brk.to_string(), span: *span },
            Stmt::Continue(span) => *st = Stmt::Goto { name: cont.to_string(), span: *span },
            Stmt::If { then, els, .. } => {
                bind_stmts(then, brk, cont);
                if let Some(e) = els {
                    bind_stmts(e, brk, cont);
                }
            }
            _ => {}
        }
    }
}

/// Writes the text to `adr` terminated by NUL; truncates at `max - 1` bytes (writes nothing
/// if `max` is 0). Returns the length written.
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
                let w = self.string(f, a[1], mem, "a string")?;
                self.cursor(f, a[0])?.expect_word(&w)?;
                Ok(0)
            }
            MetaFn::ExpectSymbol => {
                let w = self.string(f, a[1], mem, "a string")?;
                self.cursor(f, a[0])?.expect_symbol(&w)?;
                Ok(0)
            }
            MetaFn::PeekWord => {
                let w = self.string(f, a[1], mem, "a string")?;
                Ok(self.cursor(f, a[0])?.peek_word(&w) as u64)
            }
            MetaFn::PeekSymbol => {
                let w = self.string(f, a[1], mem, "a string")?;
                Ok(self.cursor(f, a[0])?.peek_symbol(&w) as u64)
            }
            MetaFn::SkipNewlines => {
                self.cursor(f, a[0])?.skip_newlines();
                Ok(0)
            }
            // The name's text goes to `adr` terminated by NUL; truncated at `max - 1` bytes. Returns the length written.
            MetaFn::NameText => {
                let n = self.item_name(a[0]).ok_or_else(|| self.bad(f.name(), "a named item", a[0]))?;
                write_text(mem, user_name(&n), a[1], a[2])
            }
            // The file path, with the `name_text` contract; only in the program hook.
            MetaFn::FileText => {
                if self.layer.is_none() {
                    return Err(diag::meta_program_only(self.contract, f.name(), Some(at)));
                }
                let n = self.file_path(a[0]).ok_or_else(|| self.bad(f.name(), "an index into the file table", a[0]))?.to_string();
                write_text(mem, &n, a[1], a[2])
            }
            MetaFn::Declared => {
                let n = self.name_arg(f, a[0], mem)?;
                // The cursor is always handle number 1; the contract does not pass it as an argument.
                self.cursor(f, TAG | 1)?;
                let cur = self.cur.as_deref().expect("cursor() checked that the cursor exists");
                Ok(cur.declared(&n) as u64)
            }
            MetaFn::Int => Ok(self.alloc(Item::Expr(Expr::Int(a[0], at)))),
            MetaFn::Name => {
                let n = self.name_arg(f, a[0], mem)?;
                Ok(self.alloc(Item::Expr(Expr::Name(n, at))))
            }
            MetaFn::Binary => {
                let op = self.string(f, a[0], mem, "an operator")?;
                let Some(&(_, bop)) = BINOPS.iter().find(|(s, _)| *s == op) else {
                    return Err(diag::meta_unknown_binop(self.contract, &op, self.at));
                };
                let lhs = Box::new(self.expr(f, a[1])?);
                let rhs = Box::new(self.expr(f, a[2])?);
                Ok(self.alloc(Item::Expr(Expr::Binary { op: bop, lhs, rhs, span: at })))
            }
            MetaFn::Call => {
                let name = self.string(f, a[0], mem, "a name")?;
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
                    _ => return Err(self.bad(f.name(), "a statement or a block", a[1])),
                };
                let target = self.index(a[0]);
                match target.and_then(|i| self.arena.get_mut(i)) {
                    Some((Item::Block(v), _)) => v.extend(add),
                    _ => return Err(self.bad(f.name(), "a block", a[0])),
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
                let i = self.index(a[0]).expect("list() checked the handle");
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
                let mut msg = self.string(f, a[1], mem, "a string")?;
                // The `{name}` placeholder: if the handle is an item with a name, it is replaced by that name.
                if let Some(n) = self.item_name(a[0]) {
                    msg = msg.replace("{name}", user_name(&n));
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
            // In insertion order: a number key as a number, a text key as a `Name` handle.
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
            // Number codes work in both modes.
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
            // The node tree exists only in the `program` hook.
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
            // The source line: from `parse_expr`, or a program node that came from source; 0 otherwise.
            MetaFn::Line => {
                if a[0] == 0 {
                    return Ok(0);
                }
                let (_, sp) = *self.entry(a[0]).ok_or_else(|| self.bad(f.name(), "a handle", a[0]))?;
                Ok(match self.origins.get(&a[0]) {
                    Some((l, _)) => *l as u64,
                    None if self.layer.is_some() => sp.line as u64,
                    None => 0,
                })
            }
            // The text goes to `addr` with a NUL, truncated at `max - 1` bytes (nothing written for `max` 0).
            MetaFn::SourceText => {
                self.entry(a[0]).ok_or_else(|| self.bad(f.name(), "a handle", a[0]))?;
                // The cursor handle gives the word that opened the form: a contract with several
                // keywords (`dbc`: pre, post, assert, invariant) tells them apart with it.
                if matches!(self.item(a[0]), Some(Item::Cursor)) {
                    let w = self.word.clone();
                    return write_text(mem, &w, a[1], a[2]);
                }
                let t = self.origins.get(&a[0]).map(|(_, t)| t.clone()).unwrap_or_default();
                write_text(mem, &t, a[1], a[2])
            }
            MetaFn::BindJumps => {
                let brk = self.label_arg(f, a[1], mem)?;
                let cont = self.label_arg(f, a[2], mem)?;
                self.bind_jumps(f, a[0], &brk, &cont)?;
                Ok(0)
            }
            // `static` is a top-level item, not a statement; it can only be placed into the node tree.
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

    /// Runs the `body` expression as a function; drives the host through the VM.
    fn run(host: &mut Host, strs: &[&str], mut body: Vec<Inst>) -> Result<u64, Diagnostic> {
        body.push(Inst::Return);
        let m = Module {
            functions: vec![Function { name: "f".into(), params: 0, locals: 0, labels: 0, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }],
            strings: strs.iter().map(|x| x.as_bytes().to_vec()).collect(),
            statics: vec![],
            main: 0,
            uses_args: false,
        };
        Vm::load(m, "probe").unwrap().call(0, &[], host)
    }

    fn new_host(counter: &Cell<u64>) -> Host<'_, 'static, 'static> {
        Host::new("probe", AT, counter, None)
    }

    #[test]
    fn int_and_name() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let a = run(&mut h, &[], mc(MetaFn::Int, vec![i(5)])).unwrap();
        assert!(matches!(h.item(a), Some(Item::Expr(Expr::Int(5, sp))) if *sp == AT), "the location of Int(5) must be the word's place: {:?}", h.item(a));
        let n = run(&mut h, &["x"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        assert!(matches!(h.item(n), Some(Item::Expr(Expr::Name(x, _))) if x == "x"), "Name(x) was expected: {:?}", h.item(n));
    }

    #[test]
    fn binary_operator() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let ok = mc(MetaFn::Binary, vec![s(0), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(2)])]);
        let b = run(&mut h, &["<"], ok).unwrap();
        assert!(matches!(h.item(b), Some(Item::Expr(Expr::Binary { op: BinOp::Lt, .. }))), "`<` must be Lt: {:?}", h.item(b));
        let bad = mc(MetaFn::Binary, vec![s(0), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(2)])]);
        let e = run(&mut h, &["%"], bad).unwrap_err();
        assert_eq!(e.code, "E0045", "an unknown operator must be E0045: {}", e.message);
        assert!(e.message.contains('%') && e.message.contains("probe"), "the message must mention the operator and the contract: {}", e.message);
        assert_eq!(e.message, diag::meta_unknown_binop("probe", "%", Span::new(1, 1)).message, "the text must come from the constructor");
    }

    #[test]
    fn binary_logical() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        for (nm, expected) in [("&&", BinOp::LogAnd), ("||", BinOp::LogOr)] {
            let e = mc(MetaFn::Binary, vec![s(0), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(0)])]);
            let b = run(&mut h, &[nm], e).unwrap();
            assert!(
                matches!(h.item(b), Some(Item::Expr(Expr::Binary { op, .. })) if *op == expected),
                "`{nm}` must be {expected:?}: {:?}",
                h.item(b)
            );
        }
    }

    #[test]
    fn wrong_handle_kind() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let int = mc(MetaFn::Int, vec![i(1)]);
        let e = run(&mut h, &[], mc(MetaFn::BlockPush, vec![int, mc(MetaFn::Block, vec![])])).unwrap_err();
        assert_eq!(e.code, "E0050", "an expression instead of a block must be E0050: {}", e.message);
        assert!(e.message.contains("probe") && e.message.contains("block_push"), "the message must mention the contract and the function: {}", e.message);
        assert!(e.message.contains("a block"), "the expected kind must be mentioned: {}", e.message);
    }

    #[test]
    fn block_push_flattens() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        // inner = block(); inner += expr_stmt(1); inner += expr_stmt(2); outer = block(); outer += inner
        let b = run(&mut h, &[], {
            let inner = mc(MetaFn::Block, vec![]);
            let inner = mc(MetaFn::BlockPush, vec![inner, mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(1)])])]);
            let inner = mc(MetaFn::BlockPush, vec![inner, mc(MetaFn::ExprStmt, vec![mc(MetaFn::Int, vec![i(2)])])]);
            let outer = mc(MetaFn::Block, vec![]);
            mc(MetaFn::BlockPush, vec![outer, inner])
        })
        .unwrap();
        let Some(Item::Block(v)) = h.item(b) else { panic!("a block was expected: {:?}", h.item(b)) };
        assert_eq!(v.len(), 2, "the inner block must be flattened: {v:?}");
    }

    #[test]
    fn bind_jumps_unit() {
        // Expansion mode: block [if c { break }, continue] → [if c { goto brk }, goto cont]; nested
        // blocks included. Returns 0; the block's other statements do not change.
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let b = h.alloc(Item::Block(vec![
            Stmt::If { cond: Expr::Name("c".into(), AT), then: vec![Stmt::Break(Span::new(2, 5))], els: Some(vec![Stmt::Return { value: Expr::Int(1, AT), span: AT }]), span: AT },
            Stmt::Continue(Span::new(3, 1)),
            Stmt::Label { name: "x".into(), span: AT },
        ]));
        let brk = run(&mut h, &[], mc(MetaFn::NewLabel, vec![])).unwrap();
        let r = run(&mut h, &["cont"], mc(MetaFn::BindJumps, vec![i(b), i(brk), s(0)])).unwrap();
        assert_eq!(r, 0, "bind_jumps returns 0");
        let Some(Item::Label(brk_name)) = h.item(brk).cloned() else { panic!("a label was expected") };
        let Some(Item::Block(v)) = h.item(b) else { panic!("a block was expected") };
        assert_eq!(
            v,
            &vec![
                Stmt::If { cond: Expr::Name("c".into(), AT), then: vec![Stmt::Goto { name: brk_name.clone(), span: Span::new(2, 5) }], els: Some(vec![Stmt::Return { value: Expr::Int(1, AT), span: AT }]), span: AT },
                Stmt::Goto { name: "cont".into(), span: Span::new(3, 1) },
                Stmt::Label { name: "x".into(), span: AT },
            ],
            "break → goto brk, continue → goto cont (locations are kept)"
        );
        // A handle that is not a block is E0050.
        let e = run(&mut h, &["a", "b"], mc(MetaFn::BindJumps, vec![mc(MetaFn::Int, vec![i(1)]), s(0), s(1)])).unwrap_err();
        assert_eq!(e.code, "E0050", "an expression instead of a block is E0050: {}", e.message);
        assert!(e.message.contains("bind_jumps"), "the message must mention the function: {}", e.message);
    }

    #[test]
    fn before_returns_unit() {
        // Expansion mode: [if c { return 1 } else { x }, return 2] → the statement before every return;
        // the value is first taken into a `$` local. Returns 0.
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let ret = |v| Stmt::Return { value: Expr::Int(v, AT), span: Span::new(v as u32, 1) };
        let b = h.alloc(Item::Block(vec![
            Stmt::If { cond: Expr::Name("c".into(), AT), then: vec![ret(1)], els: Some(vec![Stmt::Label { name: "x".into(), span: AT }]), span: AT },
            ret(2),
        ]));
        let r = run(&mut h, &["iz"], mc(MetaFn::BeforeReturns, vec![i(b), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Call, vec![s(0), mc(MetaFn::List, vec![])])])])).unwrap();
        assert_eq!(r, 0, "before_returns returns 0");
        let Some(Item::Block(v)) = h.item(b).cloned() else { panic!("a block was expected") };
        let iz = Stmt::Expr(Expr::Call { name: "iz".into(), args: vec![], span: AT });
        let wrapped = |v: u64, t: &str| {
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
                x => panic!("a let was expected: {x:?}"),
            },
            x => panic!("unexpected shape: {x:?}"),
        };
        assert!(t1.contains('$') && t2.contains('$') && t1 != t2, "the generated names must contain `$` and differ: {t1} {t2}");
        let mut expected = vec![Stmt::If { cond: Expr::Name("c".into(), AT), then: wrapped(1, &t1), els: Some(vec![Stmt::Label { name: "x".into(), span: AT }]), span: AT }];
        expected.extend(wrapped(2, &t2));
        assert_eq!(v, expected, "every return must be wrapped, other statements must not change");
        // A single-statement item: `return 3` becomes a block.
        let st = h.alloc(Item::Stmt(ret(3)));
        run(&mut h, &["iz"], mc(MetaFn::BeforeReturns, vec![i(st), mc(MetaFn::ExprStmt, vec![mc(MetaFn::Call, vec![s(0), mc(MetaFn::List, vec![])])])])).unwrap();
        assert!(matches!(h.item(st), Some(Item::Block(v)) if v.len() == 3), "a single return must become a three-statement block: {:?}", h.item(st));
        // A block without return does not change; a handle that is not a block is E0050.
        let d = h.alloc(Item::Block(vec![Stmt::Label { name: "y".into(), span: AT }]));
        let z = h.alloc(Item::Block(vec![]));
        run(&mut h, &[], mc(MetaFn::BeforeReturns, vec![i(d), i(z)])).unwrap();
        assert!(matches!(h.item(d), Some(Item::Block(v)) if *v == vec![Stmt::Label { name: "y".into(), span: AT }]), "a block without return must not change");
        let e = run(&mut h, &[], mc(MetaFn::BeforeReturns, vec![mc(MetaFn::Int, vec![i(1)]), i(z)])).unwrap_err();
        assert_eq!(e.code, "E0050", "an expression instead of a block is E0050: {}", e.message);
        assert!(e.message.contains("before_returns"), "the message must mention the function: {}", e.message);
        let e = run(&mut h, &[], mc(MetaFn::BeforeReturns, vec![i(d), mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0050", "an expression instead of a statement is E0050: {}", e.message);
    }

    #[test]
    fn if_not_goto_shape() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let l = mc(MetaFn::NewLabel, vec![]);
        let d = run(&mut h, &[], mc(MetaFn::IfNotGoto, vec![mc(MetaFn::Int, vec![i(1)]), l])).unwrap();
        let Some(Item::Stmt(Stmt::If { cond, then, els: None, .. })) = h.item(d) else { panic!("an if was expected: {:?}", h.item(d)) };
        assert!(
            matches!(cond, Expr::Binary { op: BinOp::Eq, lhs, rhs, .. } if matches!(**lhs, Expr::Int(1, _)) && matches!(**rhs, Expr::Int(0, _))),
            "the condition must be `e == 0`: {cond:?}"
        );
        assert!(matches!(&then[..], [Stmt::Goto { name, .. }] if name.starts_with('$')), "then must be [goto $label]: {then:?}");
    }

    #[test]
    fn new_label_does_not_collide() {
        let c = Cell::new(0);
        let mut nm = Vec::new();
        for _ in 0..2 {
            let mut h = new_host(&c);
            let l = run(&mut h, &[], mc(MetaFn::NewLabel, vec![])).unwrap();
            let Some(Item::Label(n)) = h.item(l) else { panic!("a label was expected") };
            nm.push(n.clone());
        }
        assert_ne!(nm[0], nm[1], "labels must differ across two expansions");
        assert!(nm[0].contains('$') && nm[0].contains("probe"), "the label must contain `$` and the contract name: {}", nm[0]);
        let mut h = new_host(&c);
        let v = run(&mut h, &[], mc(MetaFn::NewName, vec![])).unwrap();
        assert!(matches!(h.item(v), Some(Item::Name(n, _)) if n.contains('$')), "new_name must contain `$`: {:?}", h.item(v));
    }

    #[test]
    fn list_operations() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let l = run(&mut h, &[], mc(MetaFn::List, vec![])).unwrap();
        run(&mut h, &[], mc(MetaFn::ListPush, vec![i(l), i(42)])).unwrap();
        run(&mut h, &[], mc(MetaFn::ListPush, vec![i(l), i(7)])).unwrap();
        assert_eq!(run(&mut h, &[], mc(MetaFn::ListLen, vec![i(l)])).unwrap(), 2, "the length must be two");
        assert_eq!(run(&mut h, &[], mc(MetaFn::ListGet, vec![i(l), i(1)])).unwrap(), 7, "list_get(1) must be seven");
        let e = run(&mut h, &[], mc(MetaFn::ListGet, vec![i(l), i(2)])).unwrap_err();
        assert_eq!(e.code, "E0045", "an out-of-range index must be E0045: {}", e.message);
        assert_eq!(e.message, diag::meta_list_index("probe", 2, 2, Span::new(1, 1)).message, "the text must come from the constructor");
    }

    #[test]
    fn error_message_with_contract_name() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let e = run(&mut h, &["the body cannot be empty"], mc(MetaFn::Error, vec![mc(MetaFn::Int, vec![i(1)]), s(0)])).unwrap_err();
        assert_eq!(e.code, "E0045", "meta.error must give E0045");
        assert!(e.message.contains("probe") && e.message.contains("the body cannot be empty"), "the message must carry the contract and the text: {}", e.message);
        assert_eq!(e.span, Some(AT), "the location must be the handle's location");
    }

    #[test]
    fn error_message_name_placeholder() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let nm = mc(MetaFn::Name, vec![s(1)]);
        let e = run(&mut h, &["`{name}` undefined; {name} again", "counter"], mc(MetaFn::Error, vec![nm, s(0)])).unwrap_err();
        assert_eq!(e.code, "E0045", "meta.error must give E0045");
        assert!(e.message.contains("`counter` undefined; counter again"), "{{name}} must be replaced by the name at every occurrence: {}", e.message);
        // For an unnamed item the text stays as is.
        let e = run(&mut h, &["`{name}` unnamed"], mc(MetaFn::Error, vec![mc(MetaFn::Int, vec![i(1)]), s(0)])).unwrap_err();
        assert!(e.message.contains("`{name}` unnamed"), "the placeholder must stay for an unnamed item: {}", e.message);
    }

    #[test]
    fn string_address_does_not_mix_with_handle() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        // In the old scheme handle number 2 was a live Name; the number 2 is no longer a handle.
        let n = run(&mut h, &[], mc(MetaFn::Int, vec![i(1)])).unwrap();
        let nm = run(&mut h, &["a"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        let (n_idx, nm_idx) = (n & !(1 << 62), nm & !(1 << 62));
        assert!(nm_idx > n_idx && nm_idx >= 2, "precondition: a live handle index of 2 or more");
        let e = run(&mut h, &[], mc(MetaFn::Let, vec![i(nm_idx), mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0045", "an untagged number must not count as a handle; unreadable as an address it must give E0045: {}", e.message);
        // A real string address and a real handle produce two different names.
        let a1 = run(&mut h, &["xyz"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        let ln = run(&mut h, &[], mc(MetaFn::NewName, vec![])).unwrap();
        let a2 = run(&mut h, &[], mc(MetaFn::Name, vec![i(ln)])).unwrap();
        let nm1 = format!("{:?}", h.item(a1));
        let nm2 = format!("{:?}", h.item(a2));
        assert_ne!(nm1, nm2, "a string name and a handle name must not mix");
        assert!(nm2.contains('$'), "the handle must resolve to the new_name name: {nm2}");
        // A tagged value that is not in the arena is E0050.
        let e = run(&mut h, &[], mc(MetaFn::Name, vec![i((1 << 62) | 999)])).unwrap_err();
        assert_eq!(e.code, "E0050", "a tagged value not in the arena must be E0050: {}", e.message);
    }

    #[test]
    fn map_basic() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let m = run(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(5), i(50)])).unwrap(), 0, "map_set must return 0");
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(5)])).unwrap(), 50, "map_get(5) must be 50");
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(5)])).unwrap(), 1, "map_has(5) must be 1");
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(6)])).unwrap(), 0, "a missing key must be 0");
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(6)])).unwrap(), 0, "map_has(6) must be 0");
        run(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(5), i(51)])).unwrap();
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(5)])).unwrap(), 51, "map_set must overwrite");
        // A handle that is not a table is E0050.
        let l = run(&mut h, &[], mc(MetaFn::List, vec![])).unwrap();
        let e = run(&mut h, &[], mc(MetaFn::MapGet, vec![i(l), i(5)])).unwrap_err();
        assert_eq!(e.code, "E0050", "a list is not a table: {}", e.message);
    }

    #[test]
    fn map_name_key() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let m = run(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
        let x1 = run(&mut h, &["x"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        let x2 = run(&mut h, &["x"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        let y = run(&mut h, &["y"], mc(MetaFn::Name, vec![s(0)])).unwrap();
        assert_ne!(x1, x2, "precondition: two separate handles");
        run(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(x1), i(7)])).unwrap();
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(x2)])).unwrap(), 7, "handles with the same name must be the same key");
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(y)])).unwrap(), 0, "another name is another key");
        // A name key does not mix with the handle's numeric value.
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(x1 & !(1 << 62))])).unwrap(), 0, "a number key must not mix with a name key");
        // new_label/new_name handles are text keys too.
        let lb = run(&mut h, &[], mc(MetaFn::NewLabel, vec![])).unwrap();
        run(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(lb), i(3)])).unwrap();
        assert_eq!(run(&mut h, &[], mc(MetaFn::MapGet, vec![i(m), i(lb)])).unwrap(), 3, "a label key must work");
    }

    #[test]
    fn map_wrong_key() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let m = run(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
        let b = run(&mut h, &[], mc(MetaFn::Block, vec![])).unwrap();
        let e = run(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(b), i(1)])).unwrap_err();
        assert_eq!(e.code, "E0050", "a block handle cannot be a key: {}", e.message);
        assert!(e.message.contains("map_set"), "the message must mention the function: {}", e.message);
        let e = run(&mut h, &[], mc(MetaFn::MapHas, vec![i(m), i(b)])).unwrap_err();
        assert_eq!(e.code, "E0050", "map_has must give E0050 too: {}", e.message);
    }

    #[test]
    fn load_store_builder() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let a = run(&mut h, &[], mc(MetaFn::Load, vec![i(32), mc(MetaFn::Int, vec![i(64)])])).unwrap();
        assert!(
            matches!(h.item(a), Some(Item::Expr(Expr::Call { name, args, span })) if name == "load32" && matches!(&args[..], [Expr::Int(64, _)]) && *span == AT),
            "load(32, a) must be load32(a): {:?}", h.item(a)
        );
        let st = run(&mut h, &[], mc(MetaFn::Store, vec![i(8), mc(MetaFn::Int, vec![i(64)]), mc(MetaFn::Int, vec![i(1)])])).unwrap();
        assert!(
            matches!(h.item(st), Some(Item::Stmt(Stmt::Expr(Expr::Call { name, args, .. }))) if name == "store8" && matches!(&args[..], [Expr::Int(64, _), Expr::Int(1, _)])),
            "store(8, a, v) must be the statement store8(a, v): {:?}", h.item(st)
        );
        for w in [16, 64] {
            run(&mut h, &[], mc(MetaFn::Load, vec![i(w), mc(MetaFn::Int, vec![i(0)])])).unwrap();
        }
        let e = run(&mut h, &[], mc(MetaFn::Load, vec![i(12), mc(MetaFn::Int, vec![i(64)])])).unwrap_err();
        assert_eq!(e.code, "E0045", "an invalid width must be E0045: {}", e.message);
        assert!(e.message.contains("12"), "the message must mention the width: {}", e.message);
        assert_eq!(e.message, diag::meta_bad_width("probe", "load", 12, Span::new(1, 1)).message, "the text must come from the constructor");
        let e = run(&mut h, &[], mc(MetaFn::Store, vec![i(7), mc(MetaFn::Int, vec![i(64)]), mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0045", "an invalid width in store must be E0045 too: {}", e.message);
        let blk = run(&mut h, &[], mc(MetaFn::Block, vec![])).unwrap();
        let e = run(&mut h, &[], mc(MetaFn::Load, vec![i(8), i(blk)])).unwrap_err();
        assert_eq!(e.code, "E0050", "the address must be an expression: {}", e.message);
    }

    #[test]
    fn program_function_forbidden_in_expansion() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let e = run(&mut h, &["fn"], mc(MetaFn::Is, vec![i(1 << 62 | 1), s(0)])).unwrap_err();
        assert_eq!(e.code, "E0045", "is must be E0045 in an expansion: {}", e.message);
        assert!(e.message.contains("program") && e.message.contains("meta.is"), "the message must mention the `program` hook and the function: {}", e.message);
        assert_eq!(e.span, Some(AT), "the location must be the word's place");
        let forbidden = [
            MetaFn::Is, MetaFn::ChildCount, MetaFn::Child, MetaFn::IntValue, MetaFn::NameEq,
            MetaFn::OpEq, MetaFn::TypeOf, MetaFn::SetType, MetaFn::Replace, MetaFn::Layer,
            MetaFn::Parent, MetaFn::LayerOf, MetaFn::StaticData, MetaFn::FileOf, MetaFn::IsPub, MetaFn::FileText,
            MetaFn::UsesFile,
        ];
        for f in forbidden {
            let args = (0..f.arity()).map(|_| i(0)).collect();
            let e = run(&mut h, &[], mc(f, args)).unwrap_err();
            assert_eq!(e.code, "E0045", "`{}` must be E0045 in an expansion", f.name());
            assert!(e.message.contains(f.name()) && e.message.contains("program"), "the message must mention the function: {}", e.message);
        }
    }


    // ---- M4-1b: kind, op, map_keys in an expansion ----

    #[test]
    fn built_item_kind_in_expansion() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        assert_eq!(run(&mut h, &[], mc(MetaFn::Kind, vec![mc(MetaFn::Int, vec![i(5)])])).unwrap(), 18, "int must be 18");
        assert_eq!(run(&mut h, &["x"], mc(MetaFn::Kind, vec![mc(MetaFn::Name, vec![s(0)])])).unwrap(), 20, "name must be 20");
        assert_eq!(run(&mut h, &[], mc(MetaFn::Kind, vec![mc(MetaFn::Block, vec![])])).unwrap(), 6, "block must be 6");
        assert_eq!(run(&mut h, &[], mc(MetaFn::Kind, vec![i(0)])).unwrap(), 0, "kind(0) must be 0");
        assert_eq!(run(&mut h, &["binary"], mc(MetaFn::KindCode, vec![s(0)])).unwrap(), 24, "kind_code must work in an expansion too");
        let bin_expr = mc(MetaFn::Binary, vec![s(0), mc(MetaFn::Int, vec![i(1)]), mc(MetaFn::Int, vec![i(2)])]);
        assert_eq!(run(&mut h, &["<"], mc(MetaFn::Op, vec![bin_expr])).unwrap(), 11, "`<` must be 11");
        assert_eq!(run(&mut h, &["%"], mc(MetaFn::OpCode, vec![s(0)])).unwrap(), 16, "`%` must be 16");
        let e = run(&mut h, &[], mc(MetaFn::Kind, vec![mc(MetaFn::Map, vec![])])).unwrap_err();
        assert_eq!(e.code, "E0050", "a table has no kind: {}", e.message);
        let e = run(&mut h, &[], mc(MetaFn::Op, vec![mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0050", "an int has no operator: {}", e.message);
        let e = run(&mut h, &["missing"], mc(MetaFn::KindCode, vec![s(0)])).unwrap_err();
        assert_eq!(e.code, "E0045", "an unknown kind name must be E0045: {}", e.message);
        assert_eq!(e.message, diag::meta_unknown_kind("probe", "kind_code", "missing", Span::new(1, 1)).message, "the text must come from the constructor");
    }

    /// The key list of table `m`: numbers as they are, names by their text.
    fn keys_of(h: &mut Host, m: u64) -> Vec<String> {
        let l = run(h, &[], mc(MetaFn::MapKeys, vec![i(m)])).unwrap();
        let n = run(h, &[], mc(MetaFn::ListLen, vec![i(l)])).unwrap();
        (0..n)
            .map(|k| {
                let x = run(h, &[], mc(MetaFn::ListGet, vec![i(l), i(k)])).unwrap();
                match h.item(x) {
                    _ if x & TAG == 0 => x.to_string(),
                    Some(Item::Name(nm, _)) => nm.clone(),
                    o => panic!("a text key must be a Name handle: {o:?}"),
                }
            })
            .collect()
    }

    #[test]
    fn map_keys_insertion_order() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let m = run(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
        for (nm, v) in [("c", 1), ("a", 2)] {
            run(&mut h, &[nm], mc(MetaFn::MapSet, vec![i(m), mc(MetaFn::Name, vec![s(0)]), i(v)])).unwrap();
        }
        run(&mut h, &[], mc(MetaFn::MapSet, vec![i(m), i(7), i(3)])).unwrap();
        run(&mut h, &["b"], mc(MetaFn::MapSet, vec![i(m), mc(MetaFn::Name, vec![s(0)]), i(4)])).unwrap();
        // Writing to an existing key again does not change the order.
        run(&mut h, &["a"], mc(MetaFn::MapSet, vec![i(m), mc(MetaFn::Name, vec![s(0)]), i(5)])).unwrap();
        assert_eq!(keys_of(&mut h, m), vec!["c", "a", "7", "b"], "keys must come back in insertion order");
        assert_eq!(run(&mut h, &["a"], mc(MetaFn::MapGet, vec![i(m), mc(MetaFn::Name, vec![s(0)])])).unwrap(), 5, "map_get must not change");
        let l = run(&mut h, &[], mc(MetaFn::List, vec![])).unwrap();
        let e = run(&mut h, &[], mc(MetaFn::MapKeys, vec![i(l)])).unwrap_err();
        assert_eq!(e.code, "E0050", "a list is not a table: {}", e.message);
    }

    #[test]
    fn map_keys_deterministic() {
        let names: Vec<String> = (0..100).map(|k| format!("k{}", (k * 37) % 100)).collect();
        let round = || {
            let c = Cell::new(0);
            let mut h = new_host(&c);
            let m = run(&mut h, &[], mc(MetaFn::Map, vec![])).unwrap();
            for (v, nm) in names.iter().enumerate() {
                run(&mut h, &[nm.as_str()], mc(MetaFn::MapSet, vec![i(m), mc(MetaFn::Name, vec![s(0)]), i(v as u64)])).unwrap();
            }
            keys_of(&mut h, m)
        };
        let (first, second) = (round(), round());
        assert_eq!(first, names, "the order must be insertion order");
        assert_eq!(first, second, "two runs must give the same order");
    }

    #[test]
    fn parent_forbidden_in_expansion() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let e = run(&mut h, &[], mc(MetaFn::Parent, vec![mc(MetaFn::Int, vec![i(1)])])).unwrap_err();
        assert_eq!(e.code, "E0045", "parent must be E0045 in an expansion: {}", e.message);
        assert!(e.message.contains("meta.parent") && e.message.contains("program"), "the message must mention the function and `program`: {}", e.message);
        assert_eq!(e.span, Some(AT), "the location must be the word's place");
    }

    #[test]
    fn let_buf_and_static_buf_in_expansion() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let b = run(&mut h, &["t"], mc(MetaFn::LetBuf, vec![s(0), i(16)])).unwrap();
        assert!(
            matches!(h.item(b), Some(Item::Stmt(Stmt::LetBuf { name, size: 16, size_const: None, span })) if name == "t" && *span == AT),
            "let_buf(\"t\", 16) must be Stmt::LetBuf: {:?}", h.item(b)
        );
        let e = run(&mut h, &["u"], mc(MetaFn::StaticBuf, vec![s(0), i(8)])).unwrap_err();
        assert_eq!(e.code, "E0045", "static_buf must be E0045 in an expansion: {}", e.message);
        assert!(e.message.contains("static_buf") && e.message.contains("program"), "the message must mention the function and `program`: {}", e.message);
        let e = run(&mut h, &[], mc(MetaFn::ParseType, vec![i(1 << 62 | 1)])).unwrap_err();
        assert_eq!(e.code, "E0045", "parse_type without a cursor must be E0045: {}", e.message);
    }

    /// Returns the result of `name_text(name, &local0, max)` and the first four bytes written:
    /// result = length << 32 | load32(address).
    fn run_name_text(h: &mut Host, name_expr: Vec<Inst>, addr: Vec<Inst>, max: u64, strs: &[&str]) -> Result<u64, Diagnostic> {
        use erkin_core::ir::{BinOp as IrBin, Width};
        let mut body = vec![Inst::AddrLocal(0), Inst::PushInt(0), Inst::Store(Width::W64)];
        body.extend(mc(MetaFn::NameText, vec![name_expr, addr, i(max)]));
        body.extend([Inst::PushInt(32), Inst::Bin(IrBin::Shl), Inst::AddrLocal(0), Inst::Load(Width::W32), Inst::Bin(IrBin::Or), Inst::Return]);
        let m = Module {
            functions: vec![Function { name: "f".into(), params: 0, locals: 2, labels: 0, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }],
            strings: strs.iter().map(|x| x.as_bytes().to_vec()).collect(),
            statics: vec![],
            main: 0,
            uses_args: false,
        };
        Vm::load(m, "probe").unwrap().call(0, &[], h)
    }

    #[test]
    fn name_text_writes_and_truncates() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let nm = || mc(MetaFn::Name, vec![s(0)]);
        let place = || vec![Inst::AddrLocal(0)];
        let r = run_name_text(&mut h, nm(), place(), 8, &["abc"]).unwrap();
        assert_eq!(r >> 32, 3, "the length must be 3");
        assert_eq!(r & 0xFFFF_FFFF, 0x0063_6261, "`abc` and NUL must be written");
        let r = run_name_text(&mut h, nm(), place(), 3, &["abc"]).unwrap();
        assert_eq!(r >> 32, 2, "max 3: two bytes and NUL");
        assert_eq!(r & 0xFFFF_FFFF, 0x0000_6261, "`ab` and NUL must be written");
        // An unnamed item is E0050.
        let e = run_name_text(&mut h, mc(MetaFn::Int, vec![i(1)]), place(), 8, &[]).unwrap_err();
        assert_eq!(e.code, "E0050", "an unnamed item must be E0050: {}", e.message);
        assert!(e.message.contains("meta.name_text"), "the message must mention the function: {}", e.message);
        // An invalid address: the VM's memory diagnostic.
        let e = run_name_text(&mut h, nm(), i(1), 8, &["abc"]).unwrap_err();
        assert_eq!(e.code, "E0045", "an invalid address must be E0045: {}", e.message);
    }

    // ---- B3: `line` and `source_text` ----

    #[test]
    fn line_and_source_text_of_built_items() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        // Built by a contract: no source location, so line 0 and an empty text.
        assert_eq!(run(&mut h, &[], mc(MetaFn::Line, vec![mc(MetaFn::Int, vec![i(5)])])).unwrap(), 0, "a built item has no line");
        assert_eq!(run(&mut h, &[], mc(MetaFn::Line, vec![i(0)])).unwrap(), 0, "line(0) must be 0");
        let place = || vec![Inst::AddrLocal(0)];
        let text = |h: &mut Host, e: Vec<Inst>, max: u64| {
            use erkin_core::ir::{BinOp as IrBin, Width};
            let mut body = vec![Inst::AddrLocal(0), Inst::PushInt(0), Inst::Store(Width::W64)];
            body.extend(mc(MetaFn::SourceText, vec![e, place(), i(max)]));
            body.extend([Inst::PushInt(32), Inst::Bin(IrBin::Shl), Inst::AddrLocal(0), Inst::Load(Width::W32), Inst::Bin(IrBin::Or), Inst::Return]);
            let m = Module {
                functions: vec![Function { name: "f".into(), params: 0, locals: 2, labels: 0, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }],
                strings: vec![],
                statics: vec![],
                main: 0,
                uses_args: false,
            };
            Vm::load(m, "probe").unwrap().call(0, &[], h)
        };
        // The length written is 0 and the buffer holds just the NUL (the first byte stays 0 either way).
        assert_eq!(text(&mut h, mc(MetaFn::Int, vec![i(5)]), 8).unwrap(), 0, "a built item has an empty text");
        // A wrong handle kind is E0050.
        let e = run(&mut h, &[], mc(MetaFn::Line, vec![i(7)])).unwrap_err();
        assert_eq!(e.code, "E0050", "a non-handle must be E0050: {}", e.message);
    }

    // ---- M5: hiding the internal prefix ----

    #[test]
    fn user_name_rule() {
        // The merge's private name `$<module>$<name>` → `<name>`.
        assert_eq!(user_name("$object$helper"), "helper");
        assert_eq!(user_name("$a$b_2"), "b_2");
        // Contract-generated names (`new_label`/`new_name`, `p`-prefixed in the program hook) stay as they are.
        for nm in ["$while$L3", "$for$v12", "$types$pL0", "$types$pv7"] {
            assert_eq!(user_name(nm), nm, "`{nm}` is contract-generated; it must not be trimmed");
        }
        // Those not in prefix form stay as they are.
        for nm in ["counter", "$tek", "$$x", "$a$"] {
            assert_eq!(user_name(nm), nm, "`{nm}` is not in internal-prefix form");
        }
        // A trimmed name does not start with a digit, but may start with `L`/`v` and continue without digits.
        assert_eq!(user_name("$m$List"), "List");
        assert_eq!(user_name("$m$v"), "v");
        assert_eq!(user_name("$m$pLx"), "pLx");
    }

    #[test]
    fn internal_prefix_is_hidden() {
        let c = Cell::new(0);
        let mut h = new_host(&c);
        let e = run(&mut h, &["`{name}` undefined", "$object$helper"], mc(MetaFn::Error, vec![mc(MetaFn::Name, vec![s(1)]), s(0)])).unwrap_err();
        assert!(e.message.contains("`helper` undefined") && !e.message.contains('$'), "{{name}} must not show the internal prefix: {}", e.message);
        let e = run(&mut h, &["`{name}` undefined", "$while$L3"], mc(MetaFn::Error, vec![mc(MetaFn::Name, vec![s(1)]), s(0)])).unwrap_err();
        assert!(e.message.contains("`$while$L3` undefined"), "a contract-generated name must stay as is: {}", e.message);
        // name_text writes the user's name too.
        let place = || vec![Inst::AddrLocal(0)];
        let r = run_name_text(&mut h, mc(MetaFn::Name, vec![s(0)]), place(), 8, &["$object$ab"]).unwrap();
        assert_eq!(r >> 32, 2, "only `ab` must be written");
        assert_eq!(r & 0xFFFF_FFFF, 0x0000_6261, "`ab` and NUL must be written");
    }
}
