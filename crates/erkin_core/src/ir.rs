//! Core IR: stack based and target independent.
//!
//! Every instruction changes the value stack as its comment says.

use erkin_syntax::span::Span;

pub type FuncId = usize;
pub type StrId = usize;
pub type LabelId = u32;
pub type StaticId = usize;

/// A compilation unit: functions, the string pool and the entry function.
#[derive(Debug, Clone, PartialEq)]
pub struct Module {
    pub functions: Vec<Function>,
    pub strings: Vec<Vec<u8>>,
    pub statics: Vec<Static>,
    pub main: FuncId,
    /// If `argc`/`argv` are used, `_start` saves the initial `rsp`.
    pub uses_args: bool,
}

/// A `static` area. Without `init` it sits zeroed in BSS; with it, it is in the initialised
/// data segment (`init.len() <= size`, the remaining bytes zero).
#[derive(Debug, Clone, PartialEq)]
pub struct Static {
    pub name: String,
    pub size: u64,
    pub init: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub name: String,
    pub params: u32,
    pub locals: u32,
    pub labels: u32,
    pub body: Vec<Inst>,
    /// The source location of the expression/statement that produced `body[i]`; `spans.len() == body.len()`.
    /// The meta-VM's program mode uses it in diagnostics; the code generator never reads it (binaries do not change).
    pub spans: Vec<Span>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    W8,
    W16,
    W32,
    W64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    And,
    Or,
    Xor,
    Shl,
    Shr,
    Sar,
    Eq,
    Ne,
    Ult,
    Ule,
    Ugt,
    Uge,
    Slt,
    Sle,
    Udiv,
    Urem,
    Sdiv,
    Srem,
    /// B4: binary64 arithmetic on words holding IEEE bit patterns (`fadd fsub fmul fdiv`).
    Fadd,
    Fsub,
    Fmul,
    Fdiv,
    /// B4: `flt fle feq`: 0 or 1, 0 if either operand is NaN.
    Flt,
    Fle,
    Feq,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Inst {
    /// → v
    PushInt(u64),
    /// → address
    PushStr(StrId),
    /// → v
    LoadLocal(u32),
    /// v →
    StoreLocal(u32),
    /// → v
    LoadParam(u32),
    /// v →
    StoreParam(u32),
    /// a0..an-1 → result
    Call { func: FuncId, args: u32 },
    /// nr a0..ak-1 → result (args = k, 0..=6)
    Syscall { args: u8 },
    /// v →
    Drop,
    /// v → (returns from the function)
    Return,
    /// a b → (a op b); b on top
    Bin(BinOp),
    /// a → -a
    Neg,
    /// a → bitwise not
    Not,
    /// a → sqrt(a) (binary64 bits)
    Fsqrt,
    /// i → binary64 bits of the signed integer
    Itof,
    /// x → signed integer, truncating; NaN/out of range → 0x8000000000000000
    Ftoi,
    /// addr → value (zero-extended)
    Load(Width),
    /// addr v → (leaves no value)
    Store(Width),
    /// → address of the local
    AddrLocal(u32),
    /// → address of the parameter
    AddrParam(u32),
    /// → address of the static
    AddrStatic(StaticId),
    /// → address of the function (`&f`)
    AddrFunc(FuncId),
    /// p a0..an-1 → result; calls the function at address `p` (`p` is pushed first, `args` = n)
    CallIndirect { args: u32 },
    /// (stack unchanged)
    Label(LabelId),
    Jump(LabelId),
    /// c → ; jumps if c == 0
    JumpIfZero(LabelId),
    /// → argc
    Argc,
    /// i → argv[i] (address of a NUL-terminated string)
    Argv,
    /// (stack unchanged) the bytes are emitted as they are
    Raw(Vec<u8>),
    /// a0..an-1 → result. Exists only in contract code (meta-VM); the code generator
    /// never sees this instruction, because `meta.` is rejected with E0040 in application code.
    Meta { func: MetaFn, args: u32 },
}

/// The meta API functions a contract can call at compile time (design §7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetaFn {
    ParseExpr,
    ParseBlock,
    ParseIdent,
    ExpectWord,
    ExpectSymbol,
    PeekWord,
    Declared,
    Int,
    Name,
    Binary,
    Call,
    Let,
    Assign,
    ExprStmt,
    Label,
    Goto,
    IfNotGoto,
    Return,
    Block,
    BlockPush,
    NewLabel,
    NewName,
    List,
    ListPush,
    ListGet,
    ListLen,
    Error,
    // M4: the program hook's navigation/read/write functions (only in the `program` hook).
    Is,
    ChildCount,
    Child,
    IntValue,
    NameEq,
    OpEq,
    TypeOf,
    SetType,
    Replace,
    Layer,
    // M4: table and memory constructors, and type/buffer constructors.
    Map,
    MapGet,
    MapSet,
    MapHas,
    Load,
    Store,
    ParseType,
    LetBuf,
    StaticBuf,
    // M4-1b: number codes, table iteration and the parent node.
    Kind,
    KindCode,
    Op,
    OpCode,
    MapKeys,
    Parent,
    // M4-3: parsing tools for struct bodies (only in the `parse` hook).
    PeekSymbol,
    SkipNewlines,
    NameText,
    // M5: per-file layer, initialised statics, file and `pub` information (only in the `program` hook).
    LayerOf,
    StaticData,
    FileOf,
    IsPub,
    FileText,
    /// `uses_file(i, j)`: does file i see file j (itself or through `use`)?
    UsesFile,
    /// B1.5: `bind_jumps(block, brk, cont)`: turns the unbound `break`s in the block into `goto brk`
    /// and the `continue`s into `goto cont` (nested blocks included); in every hook.
    BindJumps,
    /// B2: `before_returns(block, stmt)`: every `return e` in the block (nested blocks included,
    /// inner `fn` excluded) → `{ let t = e; stmt; return t }`; in every hook.
    BeforeReturns,
    /// B3: `line(h)`: the 1-based source line of an expression read with `parse_expr` (or, in the
    /// `program` hook, of a node that came from source); 0 for anything a contract built; in every hook.
    Line,
    /// B3: `source_text(h, addr, max)`: the source text of an expression read with `parse_expr`,
    /// written to `addr` with a NUL like `name_text`; empty for anything else; in every hook.
    SourceText,
}

impl MetaFn {
    /// All functions; `from_name` and the tests walk this table.
    pub const ALL: [MetaFn; 65] = [
        MetaFn::ParseExpr,
        MetaFn::ParseBlock,
        MetaFn::ParseIdent,
        MetaFn::ExpectWord,
        MetaFn::ExpectSymbol,
        MetaFn::PeekWord,
        MetaFn::Declared,
        MetaFn::Int,
        MetaFn::Name,
        MetaFn::Binary,
        MetaFn::Call,
        MetaFn::Let,
        MetaFn::Assign,
        MetaFn::ExprStmt,
        MetaFn::Label,
        MetaFn::Goto,
        MetaFn::IfNotGoto,
        MetaFn::Return,
        MetaFn::Block,
        MetaFn::BlockPush,
        MetaFn::NewLabel,
        MetaFn::NewName,
        MetaFn::List,
        MetaFn::ListPush,
        MetaFn::ListGet,
        MetaFn::ListLen,
        MetaFn::Error,
        MetaFn::Is,
        MetaFn::ChildCount,
        MetaFn::Child,
        MetaFn::IntValue,
        MetaFn::NameEq,
        MetaFn::OpEq,
        MetaFn::TypeOf,
        MetaFn::SetType,
        MetaFn::Replace,
        MetaFn::Layer,
        MetaFn::Map,
        MetaFn::MapGet,
        MetaFn::MapSet,
        MetaFn::MapHas,
        MetaFn::Load,
        MetaFn::Store,
        MetaFn::ParseType,
        MetaFn::LetBuf,
        MetaFn::StaticBuf,
        MetaFn::Kind,
        MetaFn::KindCode,
        MetaFn::Op,
        MetaFn::OpCode,
        MetaFn::MapKeys,
        MetaFn::Parent,
        MetaFn::PeekSymbol,
        MetaFn::SkipNewlines,
        MetaFn::NameText,
        MetaFn::LayerOf,
        MetaFn::StaticData,
        MetaFn::FileOf,
        MetaFn::IsPub,
        MetaFn::FileText,
        MetaFn::UsesFile,
        MetaFn::BindJumps,
        MetaFn::BeforeReturns,
        MetaFn::Line,
        MetaFn::SourceText,
    ];

    /// The snake_case name written as `meta.<name>` in contract source.
    pub fn name(self) -> &'static str {
        match self {
            MetaFn::ParseExpr => "parse_expr",
            MetaFn::ParseBlock => "parse_block",
            MetaFn::ParseIdent => "parse_ident",
            MetaFn::ExpectWord => "expect_word",
            MetaFn::ExpectSymbol => "expect_symbol",
            MetaFn::PeekWord => "peek_word",
            MetaFn::Declared => "declared",
            MetaFn::Int => "int",
            MetaFn::Name => "name",
            MetaFn::Binary => "binary",
            MetaFn::Call => "call",
            MetaFn::Let => "let",
            MetaFn::Assign => "assign",
            MetaFn::ExprStmt => "expr_stmt",
            MetaFn::Label => "label",
            MetaFn::Goto => "goto",
            MetaFn::IfNotGoto => "if_not_goto",
            MetaFn::Return => "return",
            MetaFn::Block => "block",
            MetaFn::BlockPush => "block_push",
            MetaFn::NewLabel => "new_label",
            MetaFn::NewName => "new_name",
            MetaFn::List => "list",
            MetaFn::ListPush => "list_push",
            MetaFn::ListGet => "list_get",
            MetaFn::ListLen => "list_len",
            MetaFn::Error => "error",
            MetaFn::Is => "is",
            MetaFn::ChildCount => "child_count",
            MetaFn::Child => "child",
            MetaFn::IntValue => "int_value",
            MetaFn::NameEq => "name_eq",
            MetaFn::OpEq => "op_eq",
            MetaFn::TypeOf => "type_of",
            MetaFn::SetType => "set_type",
            MetaFn::Replace => "replace",
            MetaFn::Layer => "layer",
            MetaFn::Map => "map",
            MetaFn::MapGet => "map_get",
            MetaFn::MapSet => "map_set",
            MetaFn::MapHas => "map_has",
            MetaFn::Load => "load",
            MetaFn::Store => "store",
            MetaFn::ParseType => "parse_type",
            MetaFn::LetBuf => "let_buf",
            MetaFn::StaticBuf => "static_buf",
            MetaFn::Kind => "kind",
            MetaFn::KindCode => "kind_code",
            MetaFn::Op => "op",
            MetaFn::OpCode => "op_code",
            MetaFn::MapKeys => "map_keys",
            MetaFn::Parent => "parent",
            MetaFn::PeekSymbol => "peek_symbol",
            MetaFn::SkipNewlines => "skip_newlines",
            MetaFn::NameText => "name_text",
            MetaFn::LayerOf => "layer_of",
            MetaFn::StaticData => "static_data",
            MetaFn::FileOf => "file_of",
            MetaFn::IsPub => "is_pub",
            MetaFn::FileText => "file_text",
            MetaFn::UsesFile => "uses_file",
            MetaFn::BindJumps => "bind_jumps",
            MetaFn::BeforeReturns => "before_returns",
            MetaFn::Line => "line",
            MetaFn::SourceText => "source_text",
        }
    }

    pub fn from_name(s: &str) -> Option<MetaFn> {
        MetaFn::ALL.into_iter().find(|f| f.name() == s)
    }

    /// Argument count (the design §7 table); including `cur`, the contract's first
    /// argument.
    pub fn arity(self) -> u32 {
        match self {
            MetaFn::Block | MetaFn::NewLabel | MetaFn::NewName | MetaFn::List | MetaFn::Layer | MetaFn::Map => 0,
            MetaFn::ParseExpr
            | MetaFn::ParseBlock
            | MetaFn::ParseIdent
            | MetaFn::Declared
            | MetaFn::Int
            | MetaFn::Name
            | MetaFn::ExprStmt
            | MetaFn::Label
            | MetaFn::Goto
            | MetaFn::Return
            | MetaFn::ListLen
            | MetaFn::ChildCount
            | MetaFn::IntValue
            | MetaFn::TypeOf
            | MetaFn::ParseType
            | MetaFn::Kind
            | MetaFn::KindCode
            | MetaFn::Op
            | MetaFn::OpCode
            | MetaFn::MapKeys
            | MetaFn::Parent
            | MetaFn::SkipNewlines
            | MetaFn::LayerOf
            | MetaFn::FileOf
            | MetaFn::IsPub
            | MetaFn::Line => 1,
            MetaFn::ExpectWord
            | MetaFn::ExpectSymbol
            | MetaFn::PeekWord
            | MetaFn::PeekSymbol
            | MetaFn::Call
            | MetaFn::Let
            | MetaFn::Assign
            | MetaFn::IfNotGoto
            | MetaFn::BlockPush
            | MetaFn::ListPush
            | MetaFn::ListGet
            | MetaFn::Error
            | MetaFn::Is
            | MetaFn::Child
            | MetaFn::NameEq
            | MetaFn::OpEq
            | MetaFn::SetType
            | MetaFn::Replace
            | MetaFn::MapGet
            | MetaFn::MapHas
            | MetaFn::Load
            | MetaFn::LetBuf
            | MetaFn::StaticBuf
            | MetaFn::UsesFile
            | MetaFn::BeforeReturns => 2,
            MetaFn::Binary | MetaFn::MapSet | MetaFn::Store | MetaFn::NameText | MetaFn::StaticData | MetaFn::FileText | MetaFn::BindJumps | MetaFn::SourceText => 3,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_metafn_names() {
        assert_eq!(MetaFn::from_name("child_count"), Some(MetaFn::ChildCount), "child_count must be recognised");
        assert_eq!(MetaFn::ChildCount.arity(), 1, "child_count takes one argument");
        assert_eq!(MetaFn::from_name("map_set"), Some(MetaFn::MapSet), "map_set must be recognised");
        assert_eq!(MetaFn::MapSet.arity(), 3, "map_set takes three arguments");
        assert_eq!(MetaFn::from_name("layer"), Some(MetaFn::Layer), "layer must be recognised");
        assert_eq!(MetaFn::Layer.arity(), 0, "layer takes no arguments");
        // The 00-shared table: (name, arity)
        let table = [
            ("is", 2), ("child_count", 1), ("child", 2), ("int_value", 1), ("name_eq", 2),
            ("op_eq", 2), ("type_of", 1), ("set_type", 2), ("replace", 2), ("layer", 0),
            ("map", 0), ("map_get", 2), ("map_set", 3), ("map_has", 2), ("load", 2),
            ("store", 3), ("parse_type", 1), ("let_buf", 2), ("static_buf", 2),
        ];
        for (name, arity) in table {
            let f = MetaFn::from_name(name).unwrap_or_else(|| panic!("`{name}` must be recognised"));
            assert_eq!(f.name(), name, "the name must round-trip");
            assert_eq!(f.arity(), arity, "wrong arity for `{name}`");
        }
        assert_eq!(MetaFn::ALL.len(), 65, "there must be 27 old + 19 M4-1 + 6 M4-1b + 3 M4-3 + 6 M5 + 1 B1.5 + 1 B2 + 2 B3 functions");
        // B3: appended at the end of the table, so existing contract bytecode keeps its numbering.
        assert_eq!(MetaFn::ALL[63], MetaFn::Line);
        assert_eq!((MetaFn::Line.arity(), MetaFn::SourceText.arity()), (1, 3), "line takes 1, source_text 3");
    }

    #[test]
    fn new_metafn_names_m4b() {
        // The M4-1b 00-shared table: (name, arity)
        let table = [("kind", 1), ("kind_code", 1), ("op", 1), ("op_code", 1), ("map_keys", 1), ("parent", 1)];
        for (name, arity) in table {
            let f = MetaFn::from_name(name).unwrap_or_else(|| panic!("`{name}` must be recognised"));
            assert_eq!(f.name(), name, "the name must round-trip");
            assert_eq!(f.arity(), arity, "wrong arity for `{name}`");
        }
    }

    #[test]
    fn new_metafn_names_m43() {
        // The M4-3 00-shared "Rust addition": (name, arity)
        for (name, arity) in [("peek_symbol", 2), ("skip_newlines", 1), ("name_text", 3)] {
            let f = MetaFn::from_name(name).unwrap_or_else(|| panic!("`{name}` must be recognised"));
            assert_eq!(f.name(), name, "the name must round-trip");
            assert_eq!(f.arity(), arity, "wrong arity for `{name}`");
        }
    }

    #[test]
    fn new_metafn_names_b15() {
        // The B1.5 00-shared contract: bind_jumps(block, brk, cont).
        let f = MetaFn::from_name("bind_jumps").expect("`bind_jumps` must be recognised");
        assert_eq!((f.name(), f.arity()), ("bind_jumps", 3), "the name and arity must match the contract");
        assert!(MetaFn::ALL.contains(&f), "it must be in the ALL list");
    }

    #[test]
    fn new_metafn_names_m5() {
        // The M5 00-shared contract: (name, arity)
        for (name, arity) in [("layer_of", 1), ("static_data", 3), ("file_of", 1), ("is_pub", 1), ("file_text", 3), ("uses_file", 2)] {
            let f = MetaFn::from_name(name).unwrap_or_else(|| panic!("`{name}` must be recognised"));
            assert_eq!(f.name(), name, "the name must round-trip");
            assert_eq!(f.arity(), arity, "wrong arity for `{name}`");
        }
    }
}
