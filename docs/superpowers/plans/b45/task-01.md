### Task 1: Dead-code elimination

**Design:** §1.1 · **Files:** IR-level pass in `crates/erkin_core` (expected), wiring in codegen and the vm, tests in `crates/uncle/tests/b45_dce.rs`.

- [ ] **Failing tests:** `unused_function_absent` (its unique byte pattern / string not in the file), `unused_static_and_string_absent`, `fn_reached_only_by_addr_kept` (`&f` in a static table, called through `call`), `math_sqrt_under_1kb`, `vm_same_output`, `no_dead_code_binary_identical` (a program without dead code is byte-identical to before).
- [ ] Red → implement → green; update frozen digests/sizes that change, each with a comment; `bench/run.sh` sizes refreshed in `bench/README.md`; spec section on output contents.
- [ ] Zero warnings, `cargo test` green, 5 stress rounds. **Commit.**
