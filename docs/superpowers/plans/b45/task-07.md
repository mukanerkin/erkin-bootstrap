### Task 7: Official optional contracts embedded

**Design:** §1.8 · **Files:** the contract lookup in `crates/uncle/src` (where E0046 is raised), a new `crates/uncle/src/contracts_embedded.rs` (or an extension of `profiles.rs`) using `include_str!` like `stdlib.rs`, `docs/spec.md` (contract search order), tests in `crates/uncle/tests/b45_contracts_embedded.rs`.

- [ ] **Failing tests:** `profile_aerospace_with_no_install` (fresh `HOME`, no env vars: `profile = aerospace` compiles a program with `pre`/`post` and runs it on both targets), `profile_web_with_no_install`, `memory_region_with_no_install`, `project_contract_shadows_embedded`, `embedded_contracts_equal_submodule` (unit test: file set and bytes), `unused_embedded_contract_costs_nothing` (a program that names none is byte-identical), `e0046_lists_embedded` (an unknown contract name lists the embedded tier).
- [ ] Red → implement → green; tests that copy `dbc`/`region` into a temp `ERKIN_HOME` only for lookup may drop the copy; every existing binary byte-identical; 0 warnings, `cargo test` green, 5 stress rounds (one heavy command at a time). **Commit.**
