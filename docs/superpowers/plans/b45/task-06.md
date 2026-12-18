### Task 6: Profiles as bundles, part 1

**Design:** §1.7 (keys and precedence table) · **Files:** profile loader in `crates/uncle/src`, embedding like `crates/uncle/src/stdlib.rs`, `crates/erkin_syntax/src/diag.rs` (texts only there), `packages/erkin-contracts/profiles/*.md` (document the keys), `docs/spec.md` (Profiles section), tests in `crates/uncle/tests/b45_profiles.rs`.

- [ ] **Failing tests:** `profile_sets_target` (`profile = p` with `target vm` runs on the VM with no target in config), `profile_sets_layer`, `profile_sets_memory` (same binary as listing the memory contract today), `config_overrides_profile_target_layer_memory`, `with_overrides_both`, `forbid_cannot_be_overridden` (config brings a forbidden capability → E0074), `rules_empty_ok_nonempty_diagnosed`, `unknown_profile_key_is_e0075`, `official_profiles_embedded` (`profile = aerospace` with no profile files anywhere), `project_profile_shadows_embedded`, `embedded_profiles_equal_submodule`.
- [ ] Red → implement → green; every existing program byte-identical; zero warnings, `cargo test` green, 5 stress rounds (one heavy command at a time). **Commit** (and in erkin-contracts for the profile docs).
