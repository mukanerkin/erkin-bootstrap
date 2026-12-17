# M4-1 — Core Infrastructure for Types — Implementation Plan (shared part)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Historical plan (translated 2026-12-17).** This plan was written and carried out in Turkish. Its language rules
> (Turkish comments, diagnostics, test names and commit messages) were replaced on 2026-12-17 by "English everywhere";
> see `CLAUDE.md`. Names are shown as renamed in the 2026-12-17 English migration.

**Goal:** The core **reads** type annotations and new expression forms and keeps them in the AST without giving them meaning; a `let name[N]` stack buffer; the contracts' `program(prog)` hook and its meta AST API. M4-2 (the `types` contract) will be written on top of this.

**Design (approved, single source):** [m4-types.md](../../specs/m4-types.md) — this plan implements M4-1 from §4, §5, §8 and §9. The task files refer to § numbers; read **the sections relevant to your task**. The M3 design ([m3-contract-engine.md](../../specs/m3-contract-engine.md)) remains valid.

**Architecture:**
- The parser puts the new forms into the AST (`TypeExpr`, `Field`, `Index`, `Cast`, `Div`/`Rem`, `Set`, `LetBuf`, `Decl`).
- `program` hooks run on a **node tree** after parsing finishes: the `Program` is converted to handle-addressed nodes, the hook walks them and changes them with `replace`, then the tree is turned back into a `Program`.
- After the hooks, `lower` rejects by name every non-core node that remains.
- `let name[N]` needs no new IR instruction: it lowers to consecutive local slots (Task 1).
- The dependency direction does not change: `uncle → erkin_meta → erkin_core → erkin_syntax`.

## General Constraints

The M1–M3 constraints apply unchanged (`CLAUDE.md` and [../m3/00-shared.md](../m3/00-shared.md)):
- zero external crates, no `unsafe`
- code in English; comments, tests and diagnostics in Turkish (at the time; now English); diagnostic texts only in `diag.rs`
- on a diagnostic: exit code 2, empty stdout, no file written
- W^X; contract code does not go into the binary
- TDD: test first, and it is **seen** to fail
- before merging, `cargo test -q -- --test-threads=64` at least 5 rounds

Specific to M4-1:
- **Existing tests may change** only in these two cases, listed in the report:
  (1) in application code `a.b` is no longer E0006 but is read as `Field`;
  (2) `/` and `%` are no longer `Tok::Other` but `Tok::Op`. The diagnostic codes (E0006) are kept.
- **Diagnostic codes:** E0052–E0054 are new. Owner: Task 1. Task 2 adds only one new constructor with code E0045.
- **Step limit:** the other hooks 10M (`STEP_LIMIT`), the `program` hook 200M (`PROGRAM_STEP_LIMIT`).

## Shared interfaces (contract)

Parallel sessions build on these signatures. If one needs to change, **stop and ask the PM.**

```rust
// erkin_syntax::ast  (Task 1)
pub enum TypeExpr { Name(String, Span), Ptr(Box<TypeExpr>, Span), Array(Box<TypeExpr>, u64, Span) }
pub struct FnDef { pub name: String, pub params: Vec<String>,
    pub param_types: Vec<Option<TypeExpr>>,   // same length as params
    pub ret: Option<TypeExpr>, pub body: Vec<Stmt>, pub span: Span }
pub struct StaticDef { pub name: String, pub size: Option<u64>, pub ty: Option<TypeExpr>, pub span: Span } // exactly one is Some
Stmt::Let { name: String, ty: Option<TypeExpr>, value: Option<Expr>, span: Span }  // value None ⇒ ty Some
Stmt::LetBuf { name: String, size: u64, span: Span }        // let name[N]
Stmt::Set { place: Expr, value: Expr, span: Span }          // place: Field | Index
Expr::Field { base: Box<Expr>, name: String, span: Span }
Expr::Index { base: Box<Expr>, index: Box<Expr>, span: Span }
Expr::Cast { expr: Box<Expr>, ty: TypeExpr, span: Span }
BinOp::Div, BinOp::Rem                                       // added to ast::BinOp
pub struct Decl { pub keyword: String, pub contract: String, pub form: Form, pub span: Span }
pub enum Form { Int(u64, Span), Name(String, Span), Expr(Expr), Type(TypeExpr), List(Vec<Form>, Span), Block(Vec<Stmt>, Span) }
// Field added to Program:
pub decls: Vec<Decl>
// Field added to ContractDef:
pub program_hook: Option<FnDef>                              // `program(p) { }`, one parameter

// erkin_syntax::parser  (Task 1)
pub trait FormHost {
    fn owns(&self, word: &str) -> Option<String>;
    fn expand(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic>;
    /// Top-level form. Default: Err(diag::no_contract_for(word, at)).
    fn expand_decl(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Decl, Diagnostic> { .. }
}
impl Cursor<'_, '_> { pub fn parse_type(&mut self) -> Result<TypeExpr, Diagnostic>; }

// erkin_core::ir  (Task 2) — added to MetaFn; from_name name and arity
Is "is" 2 · ChildCount "child_count" 1 · Child "child" 2 · IntValue "int_value" 1 ·
NameEq "name_eq" 2 · OpEq "op_eq" 2 · TypeOf "type_of" 1 · SetType "set_type" 2 ·
Replace "replace" 2 · Layer "layer" 0 ·                         // only in the program hook
Map "map" 0 · MapGet "map_get" 2 · MapSet "map_set" 3 · MapHas "map_has" 2 ·
Load "load" 2 · Store "store" 3 · ParseType "parse_type" 1 · LetBuf "let_buf" 2 · StaticBuf "static_buf" 2

// erkin_meta::contract  (Task 2)
pub struct LoadedContract { .., pub lower_hook: Option<FuncId>, pub program_hook: Option<FuncId>, .. }

// erkin_meta::vm  (Task 2)
pub const PROGRAM_STEP_LIMIT: u64 = 200_000_000;
impl Vm { pub fn call_limited(&mut self, func: FuncId, args: &[u64], host: &mut dyn MetaHost, limit: u64) -> Result<u64, Diagnostic>; }
// call(..) = call_limited(.., STEP_LIMIT)

// erkin_core::lower  (Task 3)
pub struct ContractIr { pub module: Module, pub parse_hook: Option<FuncId>,
    pub lower_hook: Option<FuncId>, pub program_hook: Option<FuncId> }

// erkin_meta::program  (Task 4)
/// Runs the contracts in `set` that are exposed and have a program hook, in set order.
/// layer: 0 @metal, 1 @sys, 2 @app, 3 @script.
pub fn run_program_hooks(set: &ContractSet, prog: Program, layer: u64) -> Result<Program, Diagnostic>
```

`items(p)` from design §5 did not become a separate function: the items are the children of the root (`program`). `span_of` turned out to be unnecessary: `meta.error(h, ..)` already takes the location from the node.

### Node tree (implemented by Task 4, consumed by M4-2)

The kind names for `is(h, "kind")` and the order of `child(h, i)`. The "name" column is read with `name_eq`, "number" with `int_value`, "operator" with `op_eq`; "type" is read with `type_of` and changed with `set_type`.

| Kind name | Source | Children | name / number / operator / type |
|---|---|---|---|
| `program` | `Program` | decls, then statics, then fns | — |
| `fn` | `FnDef` | 0: `list` (params), 1: `block` (body) | name; type = return |
| `param` | parameter | — | name; type |
| `static` | `StaticDef` | — | name; number = size (0 if typed); type |
| `decl` | `Decl` | 0: the form (below) | name = keyword |
| `block` · `list` | block, `Form::List` | items | — |
| `let` | `Let` | 0: value (no child if none) | name; type |
| `let_buf` | `LetBuf` | — | name; number = size |
| `assign` | `Assign` | 0: value | name |
| `set` | `Set` | 0: place, 1: value | — |
| `return` · `expr_stmt` | | 0: expression | — |
| `if` | `If` | 0: condition, 1: `block`, 2: `block` (if there is an else) | — |
| `label` · `goto` | | — | name |
| `raw` | `Raw` | — (opaque) | — |
| `int` · `str` · `name` · `addr` | | — | number / — / name / name |
| `call` | `Call` | arguments | name |
| `unary` · `binary` | | 0 (,1): operands | operator (`-` `~` / `+` … `/` `%`) |
| `field` | `Field` | 0: base | name = field |
| `index` | `Index` | 0: base, 1: index | — |
| `cast` | `Cast` | 0: expression | type = target |
| `type_name` · `type_ptr` · `type_array` | `TypeExpr` | ptr/array: 0: element | name / — / number = N |

`Form` nodes: `Int` → `int`, `Name` → `name`, `Expr` → an expression node, `Type` → a type node, `List` → `list`, `Block` → `block`.

**`replace(h, x)` rules:**
- `x` can be a node handle or an item made with a constructor. Nodes made with a constructor take the location of `h`; nodes taken with `child` keep their own locations.
- `x = 0`: a statement, `decl` or `static` is deleted. Deleting and replacing with a `block` **do not shift indexes while the hook is running**: the node becomes an empty or filled `block`, and flattening is done when the tree is turned back into a `Program`.
- A kind mismatch (a statement in place of an expression, deleting an expression …) gives E0050.

## Review Focus

1. **The `.` ambiguity.** In a contract file `meta.x(..)`/`base.x(..)` work as before; in an application `a.b` is now `Field`; `0..10` is still a range. → Task 1.
2. **Assignment and indexing.** `x[i] = v` is `Set`; `x[i]` as a statement is `expr_stmt`; `let name[N]` and `static name[N]` are buffers; `-x as u32` = `(-x) as u32`; `/` and `%` have the same precedence as `*`. → Task 1.
3. **Buffers.** `let buf[4096]` works both on x86 and in the meta-VM, is re-zeroed on every pass of a loop, and its address is aligned to 8. → Task 1 and Task 5.
4. **Tree stability while a hook runs.** Deleting and replacing with a block do not shift indexes; if the same node handle is placed in two places, both are copied correctly. → Task 4.
5. **Locations.** A `lower` error in code built by a `program` hook shows the right line; the diagnostic for a remaining non-core node carries its own location. → Task 4 and Task 5.

## Task index and waves

| # | File | Topic | Area | Depends on | Wave |
|---|---|---|---|---|---|
| 1 | [task-01.md](task-01.md) | lexer, AST, parser, parsing `program(p)`, `lower` rejecting the remainder, `let name[N]` | `erkin_syntax`, `erkin_core/lower.rs` (application path) | — | ✅ on main |
| 2 | [task-02.md](task-02.md) | `MetaFn` additions, `call_limited`, `LoadedContract` fields, `map`/`load`/`store` | `erkin_core/ir.rs`, `erkin_meta/{vm,host,contract,expand,load}.rs` | — | ✅ on main |
| 3 | [task-03.md](task-03.md) | the `program` hook in `lower_contract` and the loader, `as` as a core keyword | `erkin_core/lower.rs` (contract path), `erkin_meta/load.rs` | 1, 2 | ✅ on main |
| 4 | [task-04.md](task-04.md) | node tree, `run_program_hooks`, program-hook meta functions, `expand_decl`, `parse_type` | `erkin_meta/{program,host,expand}.rs` | 1, 2 | ✅ on main |
| 5 | [task-05.md](task-05.md) | uncle integration, e2e projects, `docs/spec.md` | `uncle`, `tests/m4/`, `docs` | 3, 4 | ✅ M4-1 done |

In wave 1, Tasks 1 and 2 touch different crates; Task 2 uses only the existing AST. In wave 2, Tasks 3 and 4 are in different files of `erkin_meta` (`load.rs` ↔ `program.rs`/`host.rs`/`expand.rs`).

**Note from wave 1 (PM):** `Cursor::expect_symbol("=")` now works (`=` is the separate token `Tok::Eq`). The application-path `lower` rules also apply in contract code (the shared `lower_fn`).

**Note from wave 2 (PM) — additions to the node-tree contract** (Task 4's decisions; M4-2 relies on them):
- Every node with a name (`let`, `param`, `fn`, `call`, `name`, `field` …) is used by its name in `name_eq`, in constructors that expect a name, and as a `map_*` key.
- `is(0, ..)` returns 0; a handle that is not a node gives E0050.
- `set_type(static, T)` removes the size (a `static` has exactly one of size and type).
- Names produced by `new_name`/`new_label` in a program hook get the prefix `$<contract>$p…`.
- An item made with a constructor is born with a temporary location and takes the location of the node it `replace`s; a placed node is deep-copied every time.
