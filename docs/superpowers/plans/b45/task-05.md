### Task 5: Qualified calls `math.sqrt(x)`

**Design:** §1.6 · **Files:** the name-resolution code in `crates/uncle/src` / `crates/erkin_syntax` (where `use` names become visible), `crates/erkin_syntax/src/diag.rs` (new texts only there), `docs/spec.md` (modules section), tests in `crates/uncle/tests/b45_qualified.rs`.

- [ ] **Failing tests** (both targets where a program runs): `qualified_call_works` (`use math` → `math.sqrt(16.0)`), `bare_and_qualified_same_bytes` (the two forms compile to identical binaries), `selective_use_allows_listed_qualified` (`use math { sqrt }` → `math.sqrt` ok, `math.sin` is the unknown-name diagnostic with the library hint), `qualified_const_and_type`, `ambiguous_bare_name_is_diagnostic` (two project libraries export `f`: bare `f` names both; `a.f`/`b.f` work), `local_named_like_library_is_diagnostic`, `field_access_unchanged` (struct `p.x` still works).
- [ ] Red → implement → green; existing binaries byte-identical; zero warnings, `cargo test` green, 5 stress rounds (one heavy command at a time — the machine has 11 GB RAM). **Commit.**
