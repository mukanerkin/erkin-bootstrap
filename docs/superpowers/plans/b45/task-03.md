### Task 3: The standard library ships inside `uncle`

**Design:** §1.4 · **Needs:** Task 2 · **Files:** `crates/uncle/src` (library lookup, embedding), a build-time/test check that embedded copies equal `packages/erkin-contracts/lib`, `docs/spec.md`, erkin-contracts README, tests in `crates/uncle/tests/b45_stdlib.rs`.

- [ ] **Failing tests:** `use_math_without_files` (empty `~/.erkin/lib`, no lib files in `src/`: `sqrt` works, both targets), `project_file_shadows_stdlib`, `user_lib_dir_before_embedded`, `missing_lib_lists_three_places`, `embedded_equals_submodule`, `unused_stdlib_costs_nothing` (a program with no `use` is byte-identical).
- [ ] Red → implement → green; remove now-unneeded library copying from tests where it only served the lookup.
- [ ] Zero warnings, `cargo test` green, 5 stress rounds. **Commit** (and in erkin-contracts if its README changes).

**Carried over from Task 4 review:** when a result type is inferred from a first `return` whose literal does not fit
(`return -1` then `return 3`), the diagnostic says the literal does not fit `u64`; add the hint
"write the result type, e.g. `-> i64`" (in `contracts/types.erkin`, with a test).
