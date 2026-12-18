### Task 1: Core indirect call

**Design:** §2.1 · **Contract:** 00-shared

**Files:** `crates/erkin_syntax/src/{parser,diag}.rs` (if needed), `crates/erkin_core/src/{lower,ir}.rs`, `crates/erkin_x86_64/src/{encode,codegen}.rs`, the VM in `crates/erkin_meta/src/vm.rs` (or wherever `target = vm` runs user IR), tests in `crates/uncle/tests/b3_call.rs` and the encoder unit tests.

- [ ] **Step 1: Failing tests**
```rust
#[test] fn encode_call_r64()               // call rax = FF D0, call r11 = 41 FF D3 (Intel manual, FF /2)
#[test] fn addr_of_function_and_call()     // let p = &add; call(p, 2, 3) → exit 5, both targets
#[test] fn call_through_static_table()     // a static table of &f values, dispatch by index, both targets
#[test] fn addr_of_pub_fn_other_file()     // &f of a pub fn from a `use`d file
#[test] fn call_is_reserved_e0008()        // fn call() { } → E0008
#[test] fn assign_to_fn_addr_e0036()       // &f is not assignable / f = 1 → E0036
#[test] fn vm_call_bad_address_e0076()     // call(12345) on vm → E0076
#[test] fn vm_call_wrong_arity_e0077()     // call(&add, 1) on vm → E0077
#[test] fn existing_binaries_identical()   // covered by the existing byte-identity suites; must stay green
```
- [ ] **Step 2:** see red. **Step 3:** implement. **Step 4:** `cargo test` green, zero warnings, 5 stress rounds.
- [ ] **Step 5: Commit.**
