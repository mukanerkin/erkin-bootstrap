### Task 2: Everyday features in the core

**Design:** §1.2 · **Files:** `crates/uncle/src` (contract loading), the embedded sources (`contracts/{types,while,for}.erkin` + `match`/`enum` moved from erkin-contracts), `crates/erkin_syntax/src/diag.rs` (new code), every `config.erkin` and profile in both repositories and `bench/`, `docs/spec.md`, erkin-contracts README.

- [ ] **Failing tests:** `no_config_needed` (empty contracts: while/for/match/enum/typed f64 all work, both targets), `listing_core_feature_is_diagnostic` (each of the five names, in config and in a profile), `user_contract_order_kept` (`dbc` with `post result` still works without listing types), `untyped_metal_unchanged` (byte-identical to before), `match_enum_reserved`.
- [ ] Red → implement → migrate all configs/profiles → green; books stdout unchanged.
- [ ] Zero warnings, `cargo test` green, 5 stress rounds. **Commit** in both repositories.
