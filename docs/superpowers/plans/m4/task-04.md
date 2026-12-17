### Task 4: Node tree, `run_program_hooks`, top-level forms

**Design:** §4 (top-level forms), §5, §7

**Files:** new `crates/erkin_meta/src/program.rs`; `crates/erkin_meta/src/{host,expand,lib}.rs`

**Consumes:** the new AST, `FormHost::expand_decl`, `Cursor::parse_type` (Task 1); the `MetaFn` additions, `call_limited`, `PROGRAM_STEP_LIMIT`, `LoadedContract.program_hook`, `Item::Map` (Task 2).

**Produces:** `erkin_meta::program::run_program_hooks`; the `Expander`'s `expand_decl`; the `parse_type`, `let_buf`, `static_buf` meta functions.

**Rules — node tree:** the "Node tree" table and the `replace` rules in 00-shared are **the contract**; M4-2's `types` contract will be written against them.
- `Program` → nodes → hook → nodes → `Program`. If the hook changed nothing, the returned `Program` must be `==` to the input.
- Node handles are `TAG | index` as in M3. Constructors (`int`, `binary`, `call`, `let`, …) also accept node handles as arguments.
- `child(h, i)`: `i ≥ child_count(h)` → E0050. `is(h, "unknown")` → E0045.
- `type_of(h)`: E0050 for anything other than `let`/`param`/`static`/`fn`/`cast`; 0 if there is no type. `set_type(h, 0)` deletes the type (0 on a `cast` is E0050).
- `layer()`: the value given to `run_program_hooks`.
- Contracts run in `set` order, only those with `exposed[i]` and `program_hook.is_some()`; each sees the previous one's output. A separate arena and a separate `Vm::load` for each hook.
- Step limit `PROGRAM_STEP_LIMIT`.
- Diagnostic location: for `meta.error(h, ..)`, the node's location. Nodes built by the hook take the location of the node they `replace`.

**Rules — top-level forms (`Expander::expand_decl`):**
- The contract's `parse` hook is **required**; otherwise E0045: "`<word>` was used at the top level but the `<contract>` contract has no `parse` hook".
- The item returned by `parse` is converted to a `Form`: a non-handle number → `Form::Int`, `Name` → `Form::Name`, `Expr` → `Form::Expr`, a type → `Form::Type`, `List` → `Form::List` (items recursively), `Block` → `Form::Block`. Any other item kind gives E0050.
- `Decl.span` is the word's location, `Decl.contract` the owner's name.

**Rules — new constructors (in both modes):**
- `parse_type(cur)` → `Item::Type(TypeExpr)` (a new arena entry).
- `let_buf(name, n)` → `Stmt::LetBuf`; `static_buf(name, n)` → a `static` node (`size: Some(n)`, `ty: None`; E0045 in expansion mode, because it is not a statement).

- [ ] **Step 1: Write the failing tests.** Contract modules are built with **hand-written IR**, as in M3 Task 5 (Task 3 cannot be relied on).

```rust
#[test] fn unchanged_program_same()        // empty program hook → output == input (program without decls)
#[test] fn turn_division_into_udiv()       // the hook walks the fns, binary "/" → call udiv; the result is a Call in the AST
#[test] fn child_order_table()             // fn → [list, block]; if → [condition, block, block]; set → [place, value]
#[test] fn delete_does_not_shift_index()   // in a 3-statement block statement 0 is deleted; child(block, 2) is still the 3rd statement; 2 statements on return
#[test] fn replace_with_block_flattens()   // statement → two-statement block → 3+1 statements on return
#[test] fn same_node_in_two_places()       // an expression taken with child is placed in two places → two correct copies
#[test] fn statement_for_expression_e0050()
#[test] fn unknown_node_kind_e0045()
#[test] fn read_and_delete_type()          // let x: u32 → type_of → type_name "u32"; set_type(h, 0) → ty None
#[test] fn decl_form_and_delete()          // decl "sabit X = 42" with a parse hook → the program hook deletes the decl and turns the Name X's into int 42
#[test] fn decl_without_parse_e0045()
#[test] fn layer_value()                   // layer() == the given value
#[test] fn program_step_limit()            // infinite loop → E0042 (an inner function with a limit parameter may be used for the test)
#[test] fn built_node_location()           // the span of an int built with replace is the old node's
#[test] fn let_buf_constructor()           // let_buf("t", 16) → Stmt::LetBuf
```

- [ ] **Step 2:** Run the tests and see them fail.
- [ ] **Step 3:** Implement. Remove Task 2's placeholders marked `// Task 4`.
- [ ] **Step 4:** `cargo test` → PASS, zero warnings.
- [ ] **Step 5: Commit** ("M4 Task 4: node tree for the program hook and top-level forms").
