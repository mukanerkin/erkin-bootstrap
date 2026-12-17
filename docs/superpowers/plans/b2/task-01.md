### Task 1: Profiles, `provides`/`forbid`, `libs`, `before_returns`

**Design:** §4, §5 (`libs`, `before_returns`) · **Contract:** 00-shared

**Rules:** as in design §4 and §5. Further details:
- In `config.erkin`, `profile` now accepts any identifier name; if the profile does not exist, E0075. `profile = none` brings nothing, as today.
- A profile file is parsed like a contract file (its own small syntax; `contracts` and `forbid` are word lists, multi-line is free, comments are free). An unknown key, two `profile` blocks, or a file name ≠ the profile name is E0075.
- `provides [..]` and `libs [..]` in a contract header work like `keywords`/`uses`; they are inherited through `extends` (added).
- The `forbid` check runs after the contract set is resolved (`uses`/`extends` included) and before the hooks; E0074 carries no position, or the position of the `profile` value in the config.
- `libs`: the modules are found by the indexed `use` search (src → ERKIN_HOME/lib → installation) and added to the file table. Visibility: names in the opened code (born from a contract expansion; told apart by `Span` or by the expansion record) see the `pub` names of the `libs` modules; code the user wrote does not (E0058 still occurs, with a `use mem` hint).
- `meta.before_returns(block, stmt)`: every `return e` in the block (nested blocks included, inner `fn` excluded) → `{ let t = e; stmt; return t }`; for a valueless `return` → `{ stmt; return }`. The generated name contains `$`, like `new_name`.
- `uncle check`: a `profile <name> → <file>` line (before the contract lines).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn profile_none_unchanged()          // profile = none → old binaries byte for byte identical (a few projects)
#[test] fn profile_brings_contract()         // src/profiles/p.erkin contracts [while]; config contracts [] → while works
#[test] fn profile_config_merge()             // profile [while] + config [for] → both; the same contract twice → once
#[test] fn with_profile_overrides()           // with profile:q
#[test] fn profile_search_order()             // project > ERKIN_HOME > UNCLE_PROFILES_DIR; the check line
#[test] fn profile_not_found_e0075()          // the searched paths are in the message
#[test] fn profile_syntax_e0075()             // unknown key, name ≠ file name
#[test] fn forbid_direct_e0074()              // forbid [heap], contracts [k] (k provides [heap]) → E0074, three names in the message
#[test] fn forbid_uses_chain_e0074()          // k2 uses [k] or extends k
#[test] fn provides_inherited()
#[test] fn libs_visible_in_opened_code()      // the contract's lower produces a `mem_x()` call, libs [m]; the user compiles without a use
#[test] fn libs_invisible_to_user()           // user code calling mem_x() directly → E0058 (use hint)
#[test] fn before_returns_unit()              // block: if c { return 1 } return 2 → the stmt before every return
#[test] fn before_returns_does_not_enter_inner_fn()
```

- [ ] **Step 2:** See it red. **Step 3:** Implement. **Step 4:** `cargo test` green, zero warnings, 5 stress rounds; old binaries byte for byte identical.
- [ ] **Step 5: Commit** ("B2 Task 1: profiles, provides/forbid, libs and before_returns").
