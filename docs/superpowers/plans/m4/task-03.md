### Task 3: The contract's `program` hook: lowering and loading

**Design:** §5 (first three items)

**Files:** `crates/erkin_core/src/lower.rs` (only `lower_contract` and the contract path), `crates/erkin_meta/src/load.rs`

**Consumes:** `ContractDef.program_hook`, the new AST (Task 1); `LoadedContract.program_hook`, `lower_hook: Option` (Task 2).

**Produces:** `ContractIr.program_hook`; the loader filling `LoadedContract.program_hook`.

**Rules:**
- The `program` hook is lowered and inherited like `parse`/`lower`: if it is not written, the `base`'s is used.
- `base.program(p)` → a call to `base$program`; if the `base` has none → E0047.
- M3's rule "if there is no `lower` anywhere in the chain → E0045" becomes: **if both `lower` and `program` are missing** → E0045: "the contract has no `lower` or `program` hook".
- `as` is a core keyword: it is added to `CORE_WORDS`; `keywords [as]` → E0043.
- Contract code is also subject to Task 1's `lower` rules (e.g. `a / b` in a contract → E0006). `let name[N]` works in contract code.

- [ ] **Step 1: Write the failing tests** (`lower.rs` tests with `parse_contract`, `load.rs` tests with real files in a temporary directory; using the M3 helpers)

```rust
#[test] fn program_hook_ir()               // program(p) { return 0 } → ContractIr.program_hook Some, lower_hook None
#[test] fn program_hook_inheritance()      // the lower one writes program, the upper one only lower → program_hook from the lower one
#[test] fn base_program_call()             // base.program(p) → base$program in the module and a Call to it
#[test] fn base_program_missing_e0047()
#[test] fn neither_lower_nor_program_e0045()
#[test] fn loaded_program_hook()           // load_contracts → LoadedContract.program_hook Some
#[test] fn as_core_keyword()               // keywords [as] → E0043
#[test] fn buffer_in_contract()            // let t[16] in a helper fn; store8/load8 work when called with the Vm
```

- [ ] **Step 2:** Run the tests and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → PASS, zero warnings.
- [ ] **Step 5: Commit** ("M4 Task 3: the contracts' program hook").
