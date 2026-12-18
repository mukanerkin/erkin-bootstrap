### Task 2: Everyday features in the core, and selective `use`

**Design:** §1.2, §1.3 · **Files:** `crates/uncle/src` (contract loading), the embedded sources (`contracts/{types,while,for}.erkin` + `match`/`enum` moved from erkin-contracts), `crates/erkin_syntax/src/diag.rs` (new code), every `config.erkin` and profile in both repositories and `bench/`, `docs/spec.md`, erkin-contracts README.

- [ ] **Failing tests:** `no_config_needed` (empty contracts: while/for/match/enum/typed f64 all work, both targets), `listing_core_feature_is_diagnostic` (each of the five names, in config and in a profile), `user_contract_order_kept` (`dbc` with `post result` still works without listing types), `untyped_metal_unchanged` (byte-identical to before), `match_enum_reserved`, `selective_use_visible_names` (`use math { sqrt }`: `sqrt` works, `sin` is unknown with the hint), `selective_use_unknown_name_diagnostic`, `selective_use_empty_list_diagnostic`, `selective_use_mixed_line` (`use io, math { sqrt }`).
- [ ] Red → implement → migrate all configs/profiles → green; books stdout unchanged.
- [ ] Zero warnings, `cargo test` green, 5 stress rounds. **Commit** in both repositories.
