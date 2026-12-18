### Task 3: `dbc` package and the memory-model record

**Design:** §2.3, §2.4 · **Contract:** 00-shared · **Needs:** Tasks 1–2

**Files:** erkin-contracts (local branch, no push): `contracts/dbc.erkin`, `profiles/aerospace.erkin` + `.md` (adds `dbc`), `lib/mem.erkin` (model record, `mem_use_model`; `region`/`alloc` provide records), containers allocate through the active record, README. erkin-lang: `crates/erkin_syntax/src/diag.rs` (E0078, E0079 if they are core-side; otherwise the contract's `meta.error`), tests in `crates/uncle/tests/b3_dbc.rs`.

- [ ] **Step 1: Failing tests**
```rust
#[test] fn pre_holds_and_fails()           // fails → stderr names "pre", the function, file:line, expression text; exit 134; both targets
#[test] fn post_with_result()              // post result > 0; a return that violates it → 134
#[test] fn post_checked_on_every_return()  // two returns, the second violates
#[test] fn post_on_fall_through()          // function without a result, post checked at the end
#[test] fn assert_and_invariant()          // invariant inside a while body, fails on the 3rd iteration
#[test] fn pre_after_statement_e0078()
#[test] fn result_without_return_type_e0079()
#[test] fn aerospace_has_dbc()             // profile = aerospace; pre works without listing dbc
#[test] fn custom_mem_model_used_by_list() // a user MemModel (counting allocator) → list_push goes through it
#[test] fn containers_binaries_unchanged_when_default() // a program using containers with the default model: output unchanged
```
- [ ] **Step 2:** red. **Step 3:** implement. **Step 4:** green, zero warnings, 5 stress rounds, existing binaries identical.
- [ ] **Step 5: Commit** in both repositories.
