# M3 — Contract Engine — Implementation Plan (shared part)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Historical plan (translated 2026-12-17).** This plan was written and carried out in Turkish. Its language rules
> (Turkish comments, diagnostics, test names and commit messages) were replaced on 2026-12-17 by "English everywhere";
> see `CLAUDE.md`. Names are shown as renamed in the 2026-12-17 English migration.

**Goal:** Build the meta-VM that runs contracts at compile time, the meta API and the agnostic parser. Then take `while` and `for` out of the core and write them as contracts that ship with the installation.

**Design (approved, single source):** [m3-contract-engine.md](../../specs/m3-contract-engine.md). The task files refer to its § numbers; read **the sections relevant to your task**.

**Architecture:**
- New crate: `erkin_meta`. It holds the meta-VM, contract loading and the expander. It depends on `erkin_core`.
- Contract source goes through the same path as application code: parse → `lower` → `ir::Module`. The VM interprets this IR.
- When the parser sees a word from the keyword table, it hands parsing over to the expander through the `FormHost` trait. The core statements that come back are spliced in place.
- Dependency direction:
  ```
  uncle → erkin_meta → erkin_core → erkin_syntax
  uncle → erkin_x86_64 → erkin_core
  ```

## General Constraints

The M1 and M2 constraints apply unchanged. Source: the "General Constraints" section of [../m1/00-shared.md](../m1/00-shared.md) and `CLAUDE.md`.
- zero external crates
- code in English; comments, tests and diagnostics in Turkish (at the time; now English)
- on a diagnostic: exit code 2 and no file written
- diagnostic texts live only in `diag.rs`
- W^X
- TDD: the test is written first and is **seen** to fail

Specific to M3:
- **Contract code never goes into the binary.** If the code generator sees `Inst::Meta` it stops with `unreachable!`. Because `meta.` is rejected in application code with E0040, this arm cannot be reached.
- **Diagnostic codes E0040–E0050.** Their meanings are in design §9. Owners of the constructors:
  - Task 1 (session A): E0040, E0043, E0044, E0046–E0050 and the hinted form of E0006
  - Task 3 (session B): E0041, E0042, E0045

  The two sessions add to `diag.rs` in parallel. The PM resolves the line conflict at merge time.
- **The installation directory** is given in tests with `UNCLE_CONTRACTS_DIR`. The user directory is given with `ERKIN_HOME`. Tests pass these variables only to the **child process** (`Command::env`). They do not change their own process environment, because that causes races in parallel tests.

## Shared interfaces (contract)

Parallel sessions build on these signatures. If one needs to change, **stop and ask the PM.**

```rust
// erkin_syntax::ast  (Task 1)
Expr::QualCall { ns: String, name: String, args: Vec<Expr>, span: Span }   // ns: "meta" | "base"
pub struct ContractFile { pub layers: Vec<(String, Span)>, pub contract: ContractDef }
pub struct ContractDef {
    pub name: String, pub extends: Option<(ExtendsTarget, Span)>,
    pub keywords: Vec<(String, Span)>, pub uses: Vec<(String, Span)>,
    pub parse_hook: Option<FnDef>, pub lower_hook: Option<FnDef>,  // FnDef.name "parse" / "lower", one parameter
    pub helpers: Vec<FnDef>, pub span: Span,
}
pub enum ExtendsTarget { Name(String), Path(String) }
// Field added to Program:
pub expansions: Vec<(Span, String)>      // (source location of the word, contract name) — filled by Task 2

// erkin_syntax::parser  (Tasks 1–2)
pub fn parse_contract(src: &str, host: &dyn FormHost) -> Result<ContractFile, Diagnostic>
pub fn parse_with(src: &str, host: &dyn FormHost) -> Result<Program, Diagnostic>
pub fn parse(src: &str) -> Result<Program, Diagnostic>          // = parse_with(src, &mut NoForms)
pub struct NoForms;                                              // impl FormHost: owns → false
pub trait FormHost {
    fn owns(&self, word: &str) -> Option<String>;               // name of the contract that owns it
    // &self: during nested expansion, the same host is re-entered while expand is running.
    // Changing state is kept in Cell/RefCell; no RefCell borrow is open while cur is called.
    fn expand(&self, word: &str, at: Span, cur: &mut Cursor) -> Result<Vec<Stmt>, Diagnostic>;
}
pub struct Cursor<'a, 'h> { /* &mut to the parser */ }
impl Cursor<'_, '_> {
    pub fn parse_expr(&mut self) -> Result<Expr, Diagnostic>;
    pub fn parse_block(&mut self) -> Result<Vec<Stmt>, Diagnostic>;     // also expands inner forms
    pub fn parse_ident(&mut self) -> Result<(String, Span), Diagnostic>;
    pub fn expect_word(&mut self, w: &str) -> Result<(), Diagnostic>;   // E0005
    pub fn expect_symbol(&mut self, s: &str) -> Result<(), Diagnostic>; // expects Op(s); E0005
    pub fn peek_word(&self, w: &str) -> bool;
    pub fn declared(&self, name: &str) -> bool;                         // design §7 `declared`
    pub fn span(&self) -> Span;
}

// erkin_core::config  (Task 2)
pub enum ContractRef { Name(String, Span), Path(String, Span) }
pub contracts: Vec<ContractRef>                                    // Config field; E0022 goes away

// erkin_core::ir  (Task 3)
Inst::Meta { func: MetaFn, args: u32 }                             // args → return value
pub enum MetaFn { ParseExpr, ParseBlock, ParseIdent, ExpectWord, ExpectSymbol, PeekWord, Declared,
    Int, Name, Binary, Call, Let, Assign, ExprStmt, Label, Goto, IfNotGoto, Return,
    Block, BlockPush, NewLabel, NewName, List, ListPush, ListGet, ListLen, Error }
impl MetaFn { pub fn from_name(s: &str) -> Option<MetaFn>; pub fn arity(self) -> u32 }
// from_name: snake_case names ("parse_expr", "if_not_goto", "return", ...) — design §7

// erkin_meta::contract  (Task 3 — data types only)
pub struct LoadedContract {
    pub name: String,
    pub chain: Vec<PathBuf>,             // [itself, the one below, ...]
    pub module: erkin_core::ir::Module,  // hooks + helpers (+ the base's functions)
    pub parse_hook: Option<FuncId>,      // None → default form (design §3)
    pub lower_hook: FuncId,
    pub keywords: Vec<String>,
    pub layers: Vec<(String, Span)>,
}
pub struct ContractSet {
    pub contracts: Vec<LoadedContract>,
    pub keywords: HashMap<String, usize>, // the words of ALL loaded contracts
    pub exposed: Vec<bool>,               // listed in the config? (one that came only via `uses` → false)
}

// erkin_meta::expand  (Task 5)
impl<'c> Expander<'c> { pub fn new(set: &'c ContractSet, only_exposed: bool) -> Result<Expander<'c>, Diagnostic> }

// erkin_meta::vm  (Task 3)
pub const STEP_LIMIT: u64 = 10_000_000;
pub trait MetaHost { fn call(&mut self, f: MetaFn, args: &[u64], mem: &Memory) -> Result<u64, Diagnostic>; }
pub struct Memory { .. }  impl Memory { pub fn read_cstr(&self, addr: u64) -> Result<Vec<u8>, Diagnostic>; }
pub struct Vm { .. }
impl Vm {
    pub fn load(module: Module, contract: &str) -> Result<Vm, Diagnostic>;   // E0041 scan
    pub fn call(&mut self, func: FuncId, args: &[u64], host: &mut dyn MetaHost) -> Result<u64, Diagnostic>;
}
```

## Review Focus

1. **Nested expansion.** A `for` body can contain a `while`. `parse_block` reuses the parser that is called from inside an expansion; reentrancy must not break. → Task 5 and Task 6.
2. **Two `for i` loops in the same function.** `declared` must take into account both the `let`s the parser itself saw and the `let`s **returned from an expansion**. → Task 2 and Task 6.
3. **Hygiene.** Names produced with `new_name` and `new_label` do not clash with the user's names or with each other. The labels of two separate `while`s must not clash either. → Task 5 and Task 6.
4. **Byte identity.** Even if an unused contract is listed, the binary stays identical byte for byte. → Task 6.
5. **Shadowing visibility and the chain.** All three layers at once (project, user and installation): the `extends` chain and `base.lower`. → Task 4 and Task 6.

## Task index and waves

| # | File | Topic | Area | Depends on | Wave |
|---|---|---|---|---|---|
| 1 | [task-01.md](task-01.md) | `.`/`..`, `meta.`/`base.` calls, contract file parser, diagnostics | `erkin_syntax` | — | ✅ on main |
| 2 | [task-02.md](task-02.md) | `FormHost`/`Cursor`, hand-over, `declared`, `expansions`; config `ContractRef` | `erkin_syntax/parser.rs`, `erkin_core/config.rs` | 1 | ✅ on main |
| 3 | [task-03.md](task-03.md) | `Inst::Meta`, `MetaFn`, the `erkin_meta` crate: types + VM; ELF zero segment | `erkin_core/ir.rs`, `erkin_meta`, `erkin_x86_64` | — | ✅ on main |
| 4 | [task-04.md](task-04.md) | lowering a contract to IR, lookup, `extends`/`base`, `uses` order, keyword table | `erkin_core/lower.rs`, `erkin_meta/load.rs` | 1–3 | ✅ on main |
| 5 | [task-05.md](task-05.md) | meta API (host), handle arena, expander (`FormHost` implementation) | `erkin_meta/host.rs`, `expand.rs` | 1–3 | ✅ on main |
| 6 | [task-06.md](task-06.md) | uncle integration, `contracts/while.erkin`, `for.erkin`, e2e, spec | `uncle`, `contracts/`, `docs` | 4, 5 | ✅ 3 · E (on this branch) |
