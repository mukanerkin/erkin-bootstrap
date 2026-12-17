### Task 2: Meta API additions, step limit, contract fields

**Design:** §5

**Files:** `crates/erkin_core/src/ir.rs`, `crates/erkin_meta/src/{vm,host,contract,expand,load}.rs`, `crates/erkin_syntax/src/diag.rs` (one constructor only)

**Consumes:** M3's existing AST. **It does not touch Task 1's AST additions**; those are being written in parallel.

**Produces:** the `MetaFn` additions from `00-shared.md`, `PROGRAM_STEP_LIMIT`, `Vm::call_limited`, `LoadedContract.lower_hook: Option<FuncId>`, `LoadedContract.program_hook: Option<FuncId>`.

**Rules:**
- **`MetaFn`:** 19 new variants; the `from_name` names and `arity` values come from the table in 00-shared.
- **`call_limited`:** the step counter is compared with the limit; if it is exceeded → E0042 (the existing constructor). `call` = `call_limited(.., STEP_LIMIT)`.
- **`LoadedContract`:**
  - `lower_hook` becomes `Option`. Today the loader gives E0045 if there is no `lower`; this behaviour stays **exactly** the same until Task 3, only the field is filled with `Some(..)`.
  - `program_hook` is added; for now the loader always writes `None` (Task 3 fills it).
  - If the keyword of a contract with `lower_hook == None` is used as a statement, the expander gives E0045: "the `<contract>` contract has no `lower` hook; this word cannot be used as a statement". The location is the word's location.
- **`Host` (expansion mode):**
  - `Item::Map(HashMap<MapKey, u64>)` is added. `map()` is an empty table; `map_set(m, k, v)` returns 0; `map_get(m, k)` returns 0 if absent; `map_has` 1/0.
  - The key is `MapKey::Int(u64)` or `MapKey::Text(String)`: a `Name`/`Label` handle → `Text` (its text), other handles → E0050, every number that is not a handle → `Int`. String literals are also non-handle numbers (addresses), so they are **not interpreted as text**; a contract that wants a text key from a string first builds a name handle with `meta.name("name")`. In the program hook, `name`, `call`, `let` … nodes also become `Text` keys by their names (Task 4).
  - `load(w, addr)` → `Expr::Call { name: "load<w>" }`; `store(w, addr, v)` → `Stmt::Expr(Call "store<w>")`. `w` ∈ {8,16,32,64}, otherwise E0045.
  - Functions that belong only to the program hook (`is`, `child_count`, `child`, `int_value`, `name_eq`, `op_eq`, `type_of`, `set_type`, `replace`, `layer`) give E0045 in expansion mode: new constructor `meta_program_only(contract, fn, span)`: "`meta.<fn>` can only be used in the `program` hook".
  - In this task `parse_type`, `let_buf` and `static_buf` say "not implemented yet" with E0045; Task 4 changes this. Mark it in the code with a `// Task 4` comment.

- [ ] **Step 1: Write the failing tests**

```rust
// ir.rs
#[test] fn new_metafn_names()              // from_name("child_count") == Some(ChildCount), arity 1; "map_set" arity 3; "layer" arity 0
// vm.rs
#[test] fn call_limited_limit()            // infinite loop, limit 1000 → E0042, fast
#[test] fn call_default_limit()            // with call, STEP_LIMIT applies (the existing step_limit test is kept)
// host.rs
#[test] fn map_basic()                     // set/get/has; a missing key gives 0
#[test] fn map_name_key()                  // two separate name("x") handles are the same key
#[test] fn map_wrong_key()                 // a block handle as key → E0050
#[test] fn load_store_constructor()        // load(32, a) → Call "load32"; store(8, a, v) → Stmt::Expr(Call "store8"); load(12, a) → E0045
#[test] fn program_function_forbidden_in_expansion() // is(..) → E0045, message contains "program"
// expand.rs
#[test] fn statement_without_lower_e0045() // hand-built contract with lower_hook None → E0045
```

- [ ] **Step 2:** Run the tests and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → PASS, zero warnings.
- [ ] **Step 5: Commit** ("M4 Task 2: meta API additions and the program-hook step limit").
