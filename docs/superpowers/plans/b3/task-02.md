### Task 2: Function types in the `types` contract

**Design:** §2.2 · **Contract:** 00-shared · **Needs:** Task 1

**Files:** the `types` contract (`contracts/types.erkin`, ships with uncle) and whatever core reading the type expression `fn(…) -> R` needs (it is a new type-expression form: the core reads it and keeps it; without `types` it is E0052 like the other type forms); tests in `crates/uncle/tests/b3_fn_types.rs`.

- [ ] **Step 1: Failing tests**
```rust
#[test] fn fn_type_local_and_sugar()       // let p: fn(u64, u64) -> u64 = &add; p(2, 3) → 5, both targets
#[test] fn fn_type_in_struct_field()       // a struct with a fn-typed field; call(s.f, x) type-checks and runs; s.f(x) is not added (no methods)
#[test] fn fn_type_wrong_arg_count()       // p(1) with fn(u64, u64) → the types arity error
#[test] fn fn_type_wrong_arg_type()        // passing *u8 where u64 expected → the types mismatch error
#[test] fn fn_type_signature_mismatch()    // let p: fn(u64) -> u64 = &add (two params) → type mismatch
#[test] fn fn_type_without_types_e0052()   // `let p: fn(u64)` with no types contract → E0052
```
- [ ] **Step 2:** red. **Step 3:** implement. **Step 4:** green, zero warnings, 5 stress rounds, existing binaries identical.
- [ ] **Step 5: Commit.**
