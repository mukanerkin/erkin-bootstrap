### Task 4: Infer what is not written

**Design:** §1.5 · **Needs:** Task 2 · **Files:** `contracts/types.erkin`, `docs/spec.md` (types section), tests in `crates/uncle/tests/b45_infer.rs`.

- [ ] **Failing tests:** `metal_untyped_is_word` (unannotated `@metal` code that mixes widths compiles as before, byte-identical to the pre-4.5 binary), `metal_annotated_is_checked`, `sys_main_without_result_type`, `sys_result_inferred_from_returns` (and a mismatch between two returns is a diagnostic), `sys_local_inferred_from_use` (`let i = 0` compared with a `u64` is `u64`), `sys_local_undecidable_is_diagnostic`, `sys_params_still_required`, `sys_explicit_word_opts_out`, both targets where a program runs.
- [ ] Red → implement → revert the ~40 fixture workarounds from Task 2 where they are no longer needed (their output must stay identical) → green.
- [ ] Zero warnings, `cargo test` green, 5 stress rounds. **Commit.**
