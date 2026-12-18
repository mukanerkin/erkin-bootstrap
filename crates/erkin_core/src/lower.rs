//! Lowering from the AST to the core IR: name resolution, labels and the layer check.

use crate::config::{Config, Layer};
use crate::ir::*;
use erkin_syntax::ast::{self, ContractFile, Expr, FnDef, Program, Stmt, TypeExpr, UnOp};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::span::Span;
use std::collections::HashMap;

/// Built-ins that the user cannot define in any form (function, static, variable).
pub const BUILTINS: [&str; 30] = [
    "syscall", "len", "load8", "load16", "load32", "load64", "store8", "store16", "store32", "store64",
    "udiv", "urem", "sdiv", "srem", "sar", "slt", "sle", "argc", "argv", "call",
    "fadd", "fsub", "fmul", "fdiv", "fsqrt", "flt", "fle", "feq", "itof", "ftoi",
];

/// Registers allowed in `raw ... clobbers [..]` (`rsp`/`rbp` are left out for the frame).
const CLOBBERABLE: [&str; 14] = [
    "rax", "rbx", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13", "r14", "r15",
];

/// Names known at module level: functions and statics.
struct Globals<'a> {
    funcs: HashMap<&'a str, (FuncId, usize)>,
    statics: HashMap<&'a str, StaticId>,
}

impl Globals<'_> {
    fn defined(&self, name: &str) -> bool {
        BUILTINS.contains(&name) || self.funcs.contains_key(name) || self.statics.contains_key(name)
    }
}

/// Non-core forms left over after the hooks are rejected during traversal, the first one
/// met at its own location (E0052–E0054, E0006 for `/` `%`).
pub fn lower(prog: &Program, cfg: &Config) -> Result<Module, Diagnostic> {
    check_layers(prog, cfg)?;
    if let Some(d) = prog.decls.first() {
        return Err(diag::decl_without_program(&d.keyword, &d.contract, d.span));
    }

    // A single namespace: built-ins, statics and functions. Collect them all first;
    // calls and static reads may also look ahead.
    let mut g = Globals { funcs: HashMap::new(), statics: HashMap::new() };
    let mut statics = Vec::new();
    for s in &prog.statics {
        no_type(&s.ty)?;
        // Merging resolves `const` sizes; an unresolved name left over is not silently counted as 0.
        if let Some((n, at)) = &s.size_const {
            return Err(diag::size_needs_const(n, *at));
        }
        let size = s.size.unwrap_or(0);
        if size == 0 {
            return Err(diag::static_size_zero(&s.name, s.span));
        }
        // Initial value: each item is one byte, the item count cannot exceed the size (handed to the IR in task 3).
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
        // The bytes were checked above to be 0..=255 and ≤ N; the back end zeroes the remaining bytes.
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

/// A contract's IR: hooks and helpers in a single module.
#[derive(Debug, Clone)]
pub struct ContractIr {
    pub module: Module,
    pub parse_hook: Option<FuncId>,
    pub lower_hook: Option<FuncId>,
    /// The `program(p)` hook; inherited from the underlying contract if not written.
    pub program_hook: Option<FuncId>,
}

/// Lowers a contract file to IR. `base`: the IR of the underlying contract from `extends`.
///
/// The underlying contract's functions are copied to the **start** of the module under the name
/// `base$<name>`; this way `FuncId`s and string ids stay unchanged and inherited hooks can be
/// used with the same id.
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
    // One of the two is enough in the chain: a `program` hook can also carry a contract without words.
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

/// The targets of `base.` calls while a contract is lowered.
struct ContractCx<'a> {
    name: &'a str,
    has_base: bool,
    base_parse: Option<FuncId>,
    base_lower: Option<FuncId>,
    base_program: Option<FuncId>,
}

/// E0052 if no contract gives meaning to a type annotation (the annotation is left over).
fn no_type(ty: &Option<TypeExpr>) -> Result<(), Diagnostic> {
    match ty {
        Some(t) => Err(diag::type_without_contract(t.span())),
        None => Ok(()),
    }
}

/// E0053 for `Field`/`Index`/`Cast`/`AddrOfPlace`; `None` for the others.
fn foreign_form(e: &Expr) -> Option<Diagnostic> {
    match e {
        Expr::Field { span, .. } => Some(diag::form_without_contract("`.` field access", *span)),
        Expr::Index { span, .. } => Some(diag::form_without_contract("`[]` index", *span)),
        Expr::Cast { span, .. } => Some(diag::form_without_contract("`as` conversion", *span)),
        Expr::AddrOfPlace { span, .. } => Some(diag::addr_place_without_contract(*span)),
        _ => None,
    }
}

/// The rule `cfg.layer ≥ the highest @layer in the source`.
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
    /// `Some` → a contract file is being lowered (`meta.`/`base.` allowed).
    contract: Option<&'a ContractCx<'a>>,
    g: &'a Globals<'a>,
    strings: &'a mut Vec<Vec<u8>>,
    uses_args: &'a mut bool,
    params: HashMap<String, u32>,
    locals: HashMap<String, u32>,
    /// `let name[N]` buffers: name → the lowest-addressed slot (the name's value is `AddrLocal`).
    bufs: HashMap<String, u32>,
    /// The number of local slots allocated; buffers take several slots.
    slots: u32,
    /// User labels (a separate namespace, function scoped).
    labels: HashMap<String, LabelId>,
    next_label: LabelId,
    body: Vec<Inst>,
    /// Same length as `body`: the location of each instruction.
    spans: Vec<Span>,
    /// The location of the expression/statement being lowered right now; `emit` writes it.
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
    // For forward `goto`s all labels in the body are collected first.
    cx.collect_labels(&f.body)?;
    for stmt in &f.body {
        cx.stmt(stmt)?;
    }
    if cx.body.last() != Some(&Inst::Return) {
        // The implicit `return 0` carries the function's location.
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

/// A core operator; `/` and `%` are meaningless in the core (`None`): a type contract gives
/// them meaning (signed/unsigned).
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
        A::LogAnd | A::LogOr => unreachable!("`&&`/`||` do not lower to a single instruction; `FnCx::expr` lowers them with short-circuiting"),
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
        "fadd" => Some(BinOp::Fadd),
        "fsub" => Some(BinOp::Fsub),
        "fmul" => Some(BinOp::Fmul),
        "fdiv" => Some(BinOp::Fdiv),
        "flt" => Some(BinOp::Flt),
        "fle" => Some(BinOp::Fle),
        "feq" => Some(BinOp::Feq),
        "sle" => Some(BinOp::Sle),
        _ => None,
    }
}

/// The location of a statement (`Stmt::Expr` carries its expression's).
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
        Expr::Int(_, span) | Expr::Float(_, span) | Expr::Str(_, span) | Expr::Name(_, span) | Expr::AddrOf(_, span) => *span,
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
    /// Appends an instruction to the body together with the current location.
    fn emit(&mut self, i: Inst) {
        self.body.push(i);
        self.spans.push(self.at);
    }

    /// A new local name (`let`, `let name[N]`): it cannot be a built-in, a global, a parameter or a local.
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

    /// Lowers a statement; the instructions it produces (except those of subexpressions) carry the statement's location.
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
                // Without `ty` the parser makes the value mandatory; still, it is not silently skipped.
                let value = value.as_ref().ok_or_else(|| diag::expected("`=`", "end of line", *span))?;
                // The value is lowered first: `let x = x` must not see the new `x`.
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
                // ⌈N/8⌉ consecutive slots; since slots are laid out downwards on the stack, the
                // lowest address is the last slot. All are zeroed at the point of declaration (again
                // on every pass in a loop).
                let k = size.div_ceil(8) as u32;
                for j in self.slots..self.slots + k {
                    self.emit(Inst::PushInt(0));
                    self.emit(Inst::StoreLocal(j));
                }
                self.bufs.insert(name.clone(), self.slots + k - 1);
                self.slots += k;
            }
            Stmt::Set { place, span, .. } => {
                // In the parser the place is always a `Field`/`Index`; anything else is also rejected by name.
                return Err(foreign_form(place).unwrap_or_else(|| diag::expected("a field or an index", "an expression", *span)));
            }
            Stmt::Assign { name, value, span } => {
                if self.g.statics.contains_key(name.as_str()) || self.bufs.contains_key(name) {
                    return Err(diag::static_is_address(name, *span));
                }
                if self.g.funcs.contains_key(name.as_str()) && !self.params.contains_key(name) && !self.locals.contains_key(name) {
                    return Err(diag::function_is_address(name, *span));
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
                // `store*` produces no value: free as an expression statement, gets no `Drop`.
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
            // If a loop contract (`meta.bind_jumps`) did not bind it, it is outside a loop.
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

    /// The shared end of short-circuiting: `1; Jump E; F: 0; E:`. Both paths reach
    /// `E` with exactly one value (0 or 1) on the stack.
    fn bool_tail(&mut self, lf: LabelId, le: LabelId) {
        for i in [Inst::PushInt(1), Inst::Jump(le), Inst::Label(lf), Inst::PushInt(0), Inst::Label(le)] {
            self.emit(i);
        }
    }

    /// Lowers an expression; the instructions it produces (except those of subexpressions) carry the expression's location.
    fn expr(&mut self, e: &Expr) -> Result<(), Diagnostic> {
        let outer = std::mem::replace(&mut self.at, expr_span(e));
        let r = self.expr_inner(e);
        self.at = outer;
        r
    }

    fn expr_inner(&mut self, e: &Expr) -> Result<(), Diagnostic> {
        match e {
            Expr::Int(v, _) | Expr::Float(v, _) => self.emit(Inst::PushInt(*v)),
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
                return Err(foreign_form(e).expect("all four forms are E0053"));
            }
            Expr::AddrOf(name, span) => {
                if self.g.statics.contains_key(name.as_str()) || self.bufs.contains_key(name) {
                    return Err(diag::static_is_address(name, *span));
                }
                if let Some(&i) = self.params.get(name) {
                    self.emit(Inst::AddrParam(i));
                } else if let Some(&i) = self.locals.get(name) {
                    self.emit(Inst::AddrLocal(i));
                } else if let Some(&(func, _)) = self.g.funcs.get(name.as_str()) {
                    self.emit(Inst::AddrFunc(func));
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

    /// `meta.x(..)` and `base.x(..)` in a contract file.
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
                // The first argument is the system call number; the rest are at most 6.
                let k = args.len() - 1;
                if k > 6 {
                    return Err(diag::too_many_syscall_args(k, span));
                }
                for a in args {
                    self.expr(a)?;
                }
                self.emit(Inst::Syscall { args: k as u8 });
            }
            "call" => {
                if args.is_empty() {
                    return Err(diag::arity("call", 1, 0, span));
                }
                for a in args {
                    self.expr(a)?;
                }
                self.emit(Inst::CallIndirect { args: args.len() as u32 - 1 });
            }
            "fsqrt" | "itof" | "ftoi" => {
                self.args(name, 1, args, span)?;
                self.emit(match name {
                    "fsqrt" => Inst::Fsqrt,
                    "itof" => Inst::Itof,
                    _ => Inst::Ftoi,
                });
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
            // `store*` in expression position: produces no value.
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

    /// Strings with the same contents share one `StrId`.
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
    fn hello_ir() {
        let src = "@metal\n\nfn main() {\n    let msg = \"héllo, wórld!\\n\"\n    syscall(1, 1, msg, len(\"héllo, wórld!\\n\"))\n    return 0\n}\n";
        let m = lower_src(src).unwrap();
        assert_eq!(m.main, 0);
        assert_eq!(m.strings, vec!["héllo, wórld!\n".as_bytes().to_vec()]);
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
    fn addition_ir() {
        assert_eq!(
            body_of("fn main() { return 1 + 2 }"),
            vec![Inst::PushInt(1), Inst::PushInt(2), Inst::Bin(BinOp::Add), Inst::Return]
        );
    }

    #[test]
    fn unary_operators() {
        assert_eq!(body_of("fn main() { return -1 }"), vec![Inst::PushInt(1), Inst::Neg, Inst::Return]);
        assert_eq!(body_of("fn main() { return ~1 }"), vec![Inst::PushInt(1), Inst::Not, Inst::Return]);
    }

    #[test]
    fn less_than_is_unsigned() {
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
    fn slt_builtin() {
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
    fn evaluation_order_left_to_right() {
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
    fn builtin_argument_count() {
        for src in [
            "fn main() { load8() }", "fn main() { load8(1, 2) }", "fn main() { store8(1) }",
            "fn main() { udiv(1) }", "fn main() { argc(1) }", "fn main() { argv() }",
        ] {
            assert_eq!(code_of(src), "E0009", "{src}");
        }
    }

    #[test]
    fn load_and_store() {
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
    fn and_lowering() {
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
        assert_eq!(f.labels, 2, "`&&` must allocate two labels");
    }

    #[test]
    fn or_lowering() {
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
        assert_eq!(f.labels, 3, "`||` must allocate three labels");
    }

    #[test]
    fn logical_labels_come_after_user_labels() {
        // The user label is collected first (0); the `&&` labels continue the counter.
        let m = lower_src("fn main() {\nlabel end\n return 1 && 2\n}").unwrap();
        let f = &m.functions[0];
        assert_eq!(f.labels, 3);
        assert_eq!(f.body[0], Inst::Label(0));
        assert!(f.body.contains(&Inst::JumpIfZero(1)) && f.body.contains(&Inst::Jump(2)), "the labels must be 1 and 2: {:?}", f.body);
    }

    #[test]
    fn if_without_else_ir() {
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
    fn else_if_chain() {
        let m = lower_src("fn main() { if 0 { } else if 1 { } else { } }").unwrap();
        assert_eq!(m.functions[0].labels, 4);
    }

    #[test]
    fn forward_goto() {
        let b = body_of("fn main() {
 goto son
 label son
}");
        assert_eq!(&b[..2], &[Inst::Jump(0), Inst::Label(0)]);
        assert_eq!(&b[2..], &[Inst::PushInt(0), Inst::Return]);
    }

    #[test]
    fn backward_goto_and_jump_out_of_if() {
        let m = lower_src("fn main() {
 label a
 if 1 { goto a }
}").unwrap();
        assert_eq!(m.functions[0].labels, 2);
        assert_eq!(m.functions[0].body[0], Inst::Label(0));
        assert!(m.functions[0].body.contains(&Inst::Jump(0)));
    }

    #[test]
    fn undefined_label() {
        assert_eq!(code_of("fn main() {
 goto yok
}"), "E0035");
    }

    #[test]
    fn label_is_function_scoped() {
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
    fn repeated_label() {
        assert_eq!(code_of("fn main() {
 label a
 label a
}"), "E0008");
    }

    #[test]
    fn label_namespace_is_separate() {
        assert!(lower_src("fn main() {
 let a = 1
 label a
 goto a
}").is_ok());
    }

    #[test]
    fn break_outside_loop_e0073() {
        // A `break`/`continue` without a contract is left over after the hooks: E0073, located at the word.
        let e = lower_src("fn main() {\n if 1 {\n  break\n }\n return 0\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0073", Some(Span::new(3, 3))), "break E0073: {}", e.message);
        assert!(e.message.contains("while"), "the hint must name `while`: {}", e.message);
        let e = lower_src("fn main() {\n continue\n}").unwrap_err();
        assert_eq!((e.code, e.span), ("E0073", Some(Span::new(2, 2))), "continue E0073: {}", e.message);
        assert!(e.message.contains("continue"), "the message must name the word: {}", e.message);
    }

    #[test]
    fn initial_value_bounds() {
        let m = lower_src("static t[4] = [1, 2, 255]\nfn main() { return 0 }").unwrap();
        assert_eq!((m.statics[0].name.as_str(), m.statics[0].size), ("t", 4), "a valid initial value must be accepted");
        let e = lower_src("static t[4] = [1, 256]\nfn main() { return 0 }").unwrap_err();
        assert_eq!((e.code, e.span), ("E0064", Some(Span::new(1, 19))), "256 does not fit in a byte, located at the item");
        let e = lower_src("static t[4] = [1, 2, 3, 4, 5]\nfn main() { return 0 }").unwrap_err();
        assert_eq!((e.code, e.span), ("E0064", Some(Span::new(1, 28))), "5 items exceed N=4, located at the extra item");
        assert!(lower_src("static t[4] = [1, 2, 3, 4]\nfn main() { return 0 }").is_ok(), "exactly N items is valid");
    }

    #[test]
    fn initial_value_reaches_the_ir() {
        let m = lower_src("static t[4] = [5, 6, 7]\nfn main() { return 0 }").unwrap();
        assert_eq!(
            m.statics,
            vec![Static { name: "t".into(), size: 4, init: Some(vec![5, 6, 7]) }],
            "the initial value must not be silently dropped; the back end fills the missing bytes with zero"
        );
    }

    #[test]
    fn static_read_is_an_address() {
        let m = lower_src("static b[8]
fn main() { return b }").unwrap();
        assert_eq!(m.statics, vec![Static { name: "b".into(), size: 8, init: None }]);
        assert_eq!(m.functions[0].body, vec![Inst::AddrStatic(0), Inst::Return]);
    }

    #[test]
    fn static_assignment_is_rejected() {
        assert_eq!(code_of("static b[8]
fn main() { b = 1 }"), "E0036");
    }

    #[test]
    fn static_address_cannot_be_taken() {
        assert_eq!(code_of("static b[8]
fn main() { return &b }"), "E0036");
    }

    #[test]
    fn static_zero_size() {
        assert_eq!(code_of("static b[0]
fn main() { }"), "E0039");
    }

    #[test]
    fn static_is_not_shadowed_by_a_local() {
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
    fn store_inside_an_expression() {
        assert_eq!(code_of("static b[8]
fn main() { let x = store8(b, 1) }"), "E0034");
        assert_eq!(code_of("static b[8]
fn main() { return store8(b, 1) + 1 }"), "E0034");
    }

    #[test]
    fn store_statement_has_no_drop() {
        let b = body_of("static b[8]
fn main() { store8(b, 1) }");
        assert_eq!(
            b,
            vec![Inst::AddrStatic(0), Inst::PushInt(1), Inst::Store(Width::W8), Inst::PushInt(0), Inst::Return]
        );
    }

    #[test]
    fn address_of_local_and_parameter() {
        let b = body_of("fn main() { let x = 1
 return &x }");
        assert_eq!(&b[2..], &[Inst::AddrLocal(0), Inst::Return]);
        let m = lower_src("fn f(p) { return &p }
fn main() { }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::AddrParam(0), Inst::Return]);
        assert_eq!(code_of("fn main() { return &missing }"), "E0007");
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
    fn raw_is_lowered() {
        let b = body_of("fn main() { raw [0x90, 0xC3] clobbers [rax, r15] }");
        assert_eq!(b[0], Inst::Raw(vec![0x90, 0xC3]));
    }

    #[test]
    fn raw_rsp_is_rejected() {
        assert_eq!(code_of("fn main() { raw [0x90] clobbers [rsp] }"), "E0038");
        assert_eq!(code_of("fn main() { raw [0x90] clobbers [rbp] }"), "E0038");
        assert_eq!(code_of("fn main() { raw [0x90] clobbers [xyz] }"), "E0038");
    }

    #[test]
    fn raw_byte_range() {
        assert_eq!(code_of("fn main() { raw [256] clobbers [] }"), "E0037");
    }

    #[test]
    fn builtin_name_cannot_be_a_static() {
        assert_eq!(code_of("static load8[1]
fn main() { }"), "E0008");
        assert_eq!(code_of("fn main() { let argc = 1 }"), "E0008");
        assert_eq!(code_of("fn slt() { }
fn main() { }"), "E0008");
    }

    #[test]
    fn undefined_name() {
        assert_eq!(code_of("fn main() { return x }"), "E0007");
        assert_eq!(code_of("fn main() { x = 1 }"), "E0007");
    }

    #[test]
    fn undefined_function() {
        assert_eq!(code_of("fn main() { return g(1) }"), "E0007");
    }

    #[test]
    fn arity() {
        assert_eq!(code_of("fn f(a){return a} fn main(){return f(1,2)}"), "E0009");
    }

    #[test]
    fn repeated_let() {
        assert_eq!(code_of("fn main() {\n let x = 1\n let x = 2\n}"), "E0008");
    }

    #[test]
    fn let_with_the_same_name_as_a_parameter() {
        assert_eq!(code_of("fn f(a) {\n let a = 1\n}\nfn main() { }"), "E0008");
    }

    #[test]
    fn repeated_function_and_parameter() {
        assert_eq!(code_of("fn f() { }\nfn f() { }\nfn main() { }"), "E0008");
        assert_eq!(code_of("fn f(a, a) { }\nfn main() { }"), "E0008");
    }

    #[test]
    fn builtin_cannot_be_defined_as_a_function() {
        assert_eq!(code_of("fn syscall() { }\nfn main() { }"), "E0008");
        assert_eq!(code_of("fn len(a) { }\nfn main() { }"), "E0008");
    }

    #[test]
    fn missing_main() {
        assert_eq!(code_of("fn f() { }"), "E0010");
    }

    #[test]
    fn layer_too_low() {
        let p = parse("@sys\nfn main() { }").unwrap();
        let e = lower(&p, &Config::default()).unwrap_err();
        assert_eq!(e.code, "E0011");
        assert_eq!(e.span.map(|s| s.line), Some(1));
    }

    #[test]
    fn layer_sufficient_and_unknown() {
        let p = parse("@sys\nfn main() { }").unwrap();
        let cfg = Config { layer: Layer::App, ..Config::default() };
        assert!(lower(&p, &cfg).is_ok(), "@sys must be accepted when the config is app");
        assert_eq!(code_of("@kernel\nfn main() { }"), "E0012");
    }

    #[test]
    fn syscall_seven_arguments() {
        assert_eq!(code_of("fn main() { syscall(1, 1, 2, 3, 4, 5, 6, 7) }"), "E0014");
        // nr + 6 arguments are allowed.
        assert!(lower_src("fn main() { syscall(1, 1, 2, 3, 4, 5, 6) }").is_ok());
    }

    #[test]
    fn syscall_nr_is_required() {
        assert_eq!(code_of("fn main() { syscall() }"), "E0009");
    }

    #[test]
    fn implicit_return_zero() {
        let m = lower_src("fn main() { }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::PushInt(0), Inst::Return]);
    }

    #[test]
    fn explicit_return_gets_no_trailer() {
        let m = lower_src("fn main() { return 5 }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::PushInt(5), Inst::Return]);
    }

    #[test]
    fn same_string_one_entry() {
        let m = lower_src("fn main() {\n let a = \"a\"\n let b = \"a\"\n}").unwrap();
        assert_eq!(m.strings.len(), 1, "strings with the same contents must be one entry");
        assert_eq!(&m.functions[0].body[..4], &[Inst::PushStr(0), Inst::StoreLocal(0), Inst::PushStr(0), Inst::StoreLocal(1)]);
    }

    #[test]
    fn len_only_string_literal() {
        assert_eq!(code_of("fn main() { let s = \"a\"\n len(s) }"), "E0013");
        assert_eq!(code_of("fn main() { len(1) }"), "E0013");
        assert_eq!(code_of("fn main() { len() }"), "E0009");
    }

    #[test]
    fn len_counts_bytes_and_adds_no_string() {
        let m = lower_src("fn main() { return len(\"é\") }").unwrap();
        assert_eq!(m.functions[0].body, vec![Inst::PushInt(2), Inst::Return]);
        assert!(m.strings.is_empty(), "len must not enter the string pool");
    }

    #[test]
    fn parameter_and_call() {
        let m = lower_src("fn f(a, b) { return b }\nfn main() { return f(3, 7) }").unwrap();
        assert_eq!(m.functions[0].params, 2);
        assert_eq!(m.functions[0].body, vec![Inst::LoadParam(1), Inst::Return]);
        assert_eq!(
            m.functions[1].body,
            vec![Inst::PushInt(3), Inst::PushInt(7), Inst::Call { func: 0, args: 2 }, Inst::Return]
        );
        assert_eq!(m.main, 1, "main is the second function");
    }

    #[test]
    fn assignment_to_local_and_parameter() {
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
    fn let_is_not_visible_in_its_own_value() {
        assert_eq!(code_of("fn main() { let x = x }"), "E0007");
    }

    #[test]
    fn call_statement_drops_the_result() {
        let m = lower_src("fn g() { return 1 }\nfn main() { g() }").unwrap();
        assert_eq!(
            m.functions[1].body,
            vec![Inst::Call { func: 0, args: 0 }, Inst::Drop, Inst::PushInt(0), Inst::Return]
        );
    }

    // ---- Task 4: contract lowering ----

    use erkin_syntax::parser::{parse_contract, NoForms};

    fn contract_ir(src: &str, base: Option<&ContractIr>) -> Result<ContractIr, Diagnostic> {
        lower_contract(&parse_contract(src, &NoForms).unwrap(), base)
    }

    #[test]
    fn meta_call_ir() {
        let c = contract_ir("contract t { lower(f) { return meta.int(5) } }", None).unwrap();
        let id = c.lower_hook.unwrap();
        assert_eq!(
            c.module.functions[id].body,
            vec![Inst::PushInt(5), Inst::Meta { func: MetaFn::Int, args: 1 }, Inst::Return]
        );
    }

    #[test]
    fn logical_lowering_in_a_contract() {
        let c = contract_ir("contract t { lower(f) { return f && 1 || 0 } }", None).unwrap();
        let f = &c.module.functions[c.lower_hook.unwrap()];
        assert_eq!(f.labels, 5, "bir `&&` (2) ve bir `||` (3) etiketi");
        assert!(!f.body.iter().any(|i| matches!(i, Inst::Bin(_))), "a logical operator must not lower to Bin: {:?}", f.body);
    }

    #[test]
    fn unknown_meta() {
        let e = contract_ir("contract t { lower(f) { return meta.yok() } }", None).unwrap_err();
        assert_eq!(e.code, "E0007");
    }

    #[test]
    fn meta_arity() {
        let e = contract_ir("contract t { lower(f) { return meta.int(1, 2) } }", None).unwrap_err();
        assert_eq!(e.code, "E0009");
    }

    #[test]
    fn base_lower_call() {
        let base = contract_ir("contract w { lower(f) { return f } }", None).unwrap();
        let c = contract_ir("contract w extends w { lower(f) { return base.lower(f) } }", Some(&base)).unwrap();
        let bid = c.module.functions.iter().position(|f| f.name == "base$lower").expect("base$lower must be in the module");
        let own = &c.module.functions[c.lower_hook.unwrap()];
        assert!(own.body.contains(&Inst::Call { func: bid, args: 1 }), "the base.lower call must go to base$lower");
    }

    #[test]
    fn missing_base_is_e0047() {
        let e = contract_ir("contract w { lower(f) { return base.lower(f) } }", None).unwrap_err();
        assert_eq!(e.code, "E0047");
        let base = contract_ir("contract w { lower(f) { return f } }", None).unwrap();
        let e = contract_ir("contract w extends w { lower(f) { return base.parse(f) } }", Some(&base)).unwrap_err();
        assert_eq!(e.code, "E0047", "the underlying contract did not write parse");
    }

    #[test]
    fn hook_is_inherited() {
        let base = contract_ir("contract w { parse(c) { return c } lower(f) { return f } }", None).unwrap();
        let c = contract_ir("contract w extends w { lower(f) { return 1 } }", Some(&base)).unwrap();
        assert!(c.parse_hook.is_some(), "parse must come from the underlying contract");
        let lower_only = contract_ir("contract w extends w { }", Some(&base)).unwrap();
        assert!(lower_only.lower_hook.is_some());
    }

    #[test]
    fn no_lower_at_all_e0045() {
        let e = contract_ir("contract w { keywords [w] }", None).unwrap_err();
        assert_eq!(e.code, "E0045");
    }

    // ---- M4 task 3: the program hook ----

    #[test]
    fn program_hook_ir() {
        let c = contract_ir("contract t { program(p) { return 0 } }", None).unwrap();
        let id = c.program_hook.expect("the program hook must be in the IR");
        assert!(c.lower_hook.is_none(), "lower was not written");
        assert_eq!(c.module.functions[id].name, "program");
        assert_eq!(c.module.functions[id].params, 1);
    }

    #[test]
    fn program_hook_inheritance() {
        let base = contract_ir("contract t { program(p) { return 0 } }", None).unwrap();
        let c = contract_ir("contract t extends t { lower(f) { return f } }", Some(&base)).unwrap();
        let id = c.program_hook.expect("program alttakinden gelmeli");
        assert_eq!(c.module.functions[id].name, "base$program");
        assert!(c.lower_hook.is_some());
    }

    #[test]
    fn base_program_call() {
        let base = contract_ir("contract t { program(p) { return 0 } }", None).unwrap();
        let c = contract_ir("contract t extends t { program(p) { return base.program(p) } }", Some(&base)).unwrap();
        let bid = c.module.functions.iter().position(|f| f.name == "base$program").expect("base$program must be in the module");
        let own = &c.module.functions[c.program_hook.unwrap()];
        assert_eq!(own.name, "program", "its own program hook must shadow the underlying one");
        assert!(own.body.contains(&Inst::Call { func: bid, args: 1 }), "the base.program call must go to base$program");
    }

    #[test]
    fn missing_base_program_is_e0047() {
        let e = contract_ir("contract t { program(p) { return base.program(p) } }", None).unwrap_err();
        assert_eq!(e.code, "E0047", "there is no underlying contract");
        let base = contract_ir("contract t { lower(f) { return f } }", None).unwrap();
        let e = contract_ir("contract t extends t { program(p) { return base.program(p) } }", Some(&base)).unwrap_err();
        assert_eq!(e.code, "E0047", "the underlying contract did not write program");
    }

    #[test]
    fn neither_lower_nor_program_e0045() {
        let e = contract_ir("contract t { keywords [t] parse(c) { return c } }", None).unwrap_err();
        assert_eq!(e.code, "E0045");
        assert!(e.message.contains("lower") && e.message.contains("program"), "the message must name both hooks: {}", e.message);
        let base = contract_ir("contract t { program(p) { return 0 } }", None).unwrap();
        assert!(contract_ir("contract t extends t { }", Some(&base)).is_ok(), "an inherited program is enough");
    }

    #[test]
    fn meta_in_application_code_is_still_e0040() {
        // The application path (`lower`) does not lower contract calls.
        assert!(parse("fn main() { return meta.int(1) }").is_err());
    }


    // ---- M4 task 1: non-core leftovers and buffers ----

    fn err_of(src: &str) -> Diagnostic {
        lower_src(src).unwrap_err()
    }

    #[test]
    fn type_annotation_e0052() {
        for (src, line, col) in [
            ("fn main() {\n let x: u32 = 1\n}", 2, 9),
            ("fn f(a: u32) { }\nfn main() { }", 1, 9),
            ("fn f() -> u64 { }\nfn main() { }", 1, 11),
            ("static s: u32\nfn main() { }", 1, 11),
            ("fn main() {\n let h: Header\n}", 2, 9),
        ] {
            let e = err_of(src);
            assert_eq!((e.code, e.span), ("E0052", Some(Span::new(line, col))), "{src}");
            assert!(e.message.contains("types"), "the hint must name `types`: {}", e.message);
        }
    }

    #[test]
    fn field_index_as_e0053() {
        for (src, form, col) in [
            ("fn main() { return h.n }", "`.` field access", 20),
            ("fn main() { return x[1] }", "`[]` index", 20),
            ("fn main() { return 1 as u8 }", "`as` conversion", 20),
            ("fn main() { h.n = 1 }", "`.` field access", 13),
            ("fn main() { x[0] = 1 }", "`[]` index", 13),
        ] {
            let e = err_of(src);
            assert_eq!(e.code, "E0053", "{src}");
            assert!(e.message.contains(form), "the message must contain `{form}`: {}", e.message);
            assert!(e.message.contains("types"), "the hint must name `types`: {}", e.message);
            assert_eq!(e.span.map(|s| s.col), Some(col), "{src}");
        }
    }

    #[test]
    fn division_e0006_with_hint() {
        for (src, op) in [("fn main() { return 4 / 2 }", '/'), ("fn main() { return 4 % 2 }", '%')] {
            let e = err_of(src);
            assert_eq!(e.code, "E0006");
            assert!(e.message.contains(op) && e.message.contains("types"), "the message must name the operator and `types`: {}", e.message);
        }
    }

    #[test]
    fn declaration_e0054() {
        let mut p = parse("fn main() { }").unwrap();
        let at = Span::new(3, 1);
        p.decls.push(ast::Decl { keyword: "struct".into(), contract: "types".into(), form: ast::Form::Int(0, at), public: false, span: at });
        let e = lower(&p, &Config::default()).unwrap_err();
        assert_eq!((e.code, e.span), ("E0054", Some(at)));
        assert!(e.message.contains("struct") && e.message.contains("types"), "the word and the contract must be named: {}", e.message);
    }

    #[test]
    fn buffer_lowering() {
        let m = lower_src("fn main() {\n let a = 1\n let b[12]\n return b\n}").unwrap();
        let f = &m.functions[0];
        assert_eq!(f.locals, 3, "1 slot for a, ⌈12/8⌉ = 2 for b[12]");
        assert_eq!(
            f.body,
            vec![
                Inst::PushInt(1), Inst::StoreLocal(0),
                Inst::PushInt(0), Inst::StoreLocal(1),
                Inst::PushInt(0), Inst::StoreLocal(2),
                Inst::AddrLocal(2), Inst::Return,
            ],
            "the buffer must be zeroed; its name must be the lowest address (the last slot)"
        );
        // A let after the buffer gets a new slot.
        let m = lower_src("fn main() {\n let b[8]\n let c = 2\n return c\n}").unwrap();
        assert_eq!(m.functions[0].locals, 2);
        assert_eq!(m.functions[0].body[2..4], [Inst::PushInt(2), Inst::StoreLocal(1)]);
        assert_eq!(code_of("fn main() {\n let b[8]\n let b = 1\n}"), "E0008");
    }

    #[test]
    fn buffer_cannot_be_assigned() {
        assert_eq!(code_of("fn main() {\n let b[8]\n b = 1\n}"), "E0036");
        assert_eq!(code_of("fn main() {\n let b[8]\n return &b\n}"), "E0036");
    }

    #[test]
    fn addr_field_index_e0053() {
        for (src, col) in [("fn main() { return &h.n }", 20), ("fn main() { return &x[1] }", 20)] {
            let e = err_of(src);
            assert_eq!(e.code, "E0053", "{src}");
            assert!(e.message.contains("`&` field/index address"), "the message must name the form: {}", e.message);
            assert!(e.message.contains("types"), "the hint must name `types`: {}", e.message);
            assert_eq!(e.span.map(|s| s.col), Some(col), "located at `&`: {src}");
        }
    }

    // ---- B0: IR locations ----

    #[test]
    fn spans_same_length_as_body() {
        let src = "fn sum(a, b) {\n    if a < b && b != 0 {\n        return udiv(a, b)\n    }\n    let t[16]\n    store8(t, 1)\n    return load8(t) || a\n}\nfn main() {\n    syscall(1, 1, \"x\", 1)\n    return sum(1, 2)\n}\n";
        let m = lower_src(src).unwrap();
        for f in &m.functions {
            assert_eq!(f.spans.len(), f.body.len(), "every instruction in `{}` must have a location", f.name);
        }
        let c = contract_ir("contract t {\n  lower(f) {\n    return meta.int(5)\n  }\n}\n", None).unwrap();
        for f in &c.module.functions {
            assert_eq!(f.spans.len(), f.body.len(), "`{}` must carry locations in a contract IR too", f.name);
        }
    }

    #[test]
    fn spans_point_at_the_right_line() {
        // `return load8(0)` on line 3: PushInt(0), Load(W8), Return — all three on line 3.
        let src = "fn main() {\n    let x = 1\n    return load8(0)\n}\n";
        let f = &lower_src(src).unwrap().functions[0];
        assert_eq!(f.body[2..], [Inst::PushInt(0), Inst::Load(Width::W8), Inst::Return], "expected IR");
        for (i, s) in f.spans.iter().enumerate().skip(2) {
            assert_eq!(s.line, 3, "instruction {} ({:?}) must point at line 3", i, f.body[i]);
        }
        assert_eq!(f.spans[0].line, 2, "`let x = 1` is line 2");
        assert_eq!(f.spans[1].line, 2, "StoreLocal is line 2");
        // The `load8` instruction carries the call's column (where `load8` starts, not column 5).
        assert_eq!(f.spans[3].col, 12, "Load must carry the location of the `load8(` call");
    }
}
