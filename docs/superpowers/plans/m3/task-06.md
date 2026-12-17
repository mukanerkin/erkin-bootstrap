### Task 6: uncle integration, the `while` and `for` contracts, end-to-end tests, the language definition

**Design:** §1 (completion criterion), §5 (visibility), §9 (note on errors in expanded code)

**Files:**
- `crates/uncle/src/{build,main}.rs`, `crates/uncle/Cargo.toml` (`erkin_meta` dependency)
- New: `contracts/while.erkin`, `contracts/for.erkin` (at the repository root; this is the installation directory)
- New: `crates/uncle/tests/m3.rs`, test projects under `tests/m3/`
- `docs/spec.md`, `docs/superpowers/plans/m3/00-shared.md` (status column)

**Notes from wave 2 (PM):**
- Loader: `SearchPaths::from_env(project_src, exe_dir)` reads the environment and passes it to the pure `SearchPaths::from_values(..)`; tests use `from_values` or the child-process environment (`Command::env`).
- For `HostFactory`, write a factory that returns `Expander::new(deps, false)` (named `ExpanderFactory`, in `erkin_meta::expand`). `uses` works with it.
- Handles are tagged in the form `(1 << 62) | index`. Name and label arguments can be either a handle or a string literal (`meta.let("i", ...)` is valid).
- **To fix (in this task):** if `foo.erkin` contains `contract bar`, the loader today silently uses the name `bar`. In a file found through a name reference, the declared name must equal the name looked up. If not, the new diagnostic **E0051** `contract_name_mismatch(file, expected, found, span)` is given. Add it with a test that is first seen to fail (`contract_name_matches_file_name`). This rule does not apply to a path reference (`"vendor/x.erkin"`).

**Rules:**
- **Front end:** the shared front end of `compile`, `run`, `check` and `test` follows this order:
  1. read the config
  2. build `SearchPaths::from_env(<root>/src, exe_dir)`
  3. call `load_contracts(..., &mut ExpanderFactory)`. `ExpanderFactory` produces an `Expander` for the dependencies; this is how `uses` works.
  4. build `Expander::new(&set, true)`
  5. call `parse_with(src, &mut expander)`
  6. apply the layer rule: the source's `@layer`s **and** the contracts' `layers` are evaluated together
  7. call `lower`
- **Note on errors in expanded code:** if the `span` of a `lower` diagnostic equals a word location in `program.expansions`, "(in code expanded by the `<contract>` contract)" is appended to the message.
- **`uncle check`:** on success, prints each contract and its chain in the form from design §5. Paths are relative to the project root; those outside the root are written absolute.
- **`contracts/while.erkin`:**
  - uses the default form and does not write `parse`;
  - `lower` produces the label-and-jump sequence from design §4.4.1.
- **`contracts/for.erkin`:**
  - form `for i in a..b { }`; `a` inclusive, `b` exclusive;
  - `b` is evaluated **once** at the start of the loop and kept in a variable produced with `new_name`;
  - if `meta.declared(i)` is true, it uses `assign` instead of `let`.

**`tests/m3/` projects** (names as renamed in English migration wave 1). Each is an uncle project; the e2e tests run with `UNCLE_CONTRACTS_DIR=<repo>/contracts` and a temporary `ERKIN_HOME`:

| Project | Tests | Expected |
|---|---|---|
| `loop` | fib(10) with `while`, the sum of `for i in 0..10`, nested `for`+`while` | exit codes 55 / 45 / 50 (with `uncle test`) |
| `two_for` | two `for i` loops in the same function | 90 |
| `no_list` | `while` with `contracts = []` | E0006 + "contracts" hint |
| `extend` | `src/contracts/while.erkin`: `extends while`; its `lower` adds `counter = counter + 1` at the **start** of the form's body and calls `base.lower(form)` | after a loop that runs 5 times, `counter == 5`; `uncle check` shows a chain of two links |
| `override` | a `while` without `extends` in the project (runs the body once) | `check` shows a one-link chain; the result differs |
| `with_uses` | the project contract has `uses [while]` and uses `while` in its own `lower` | correct exit |
| `bad_contract` | `syscall` inside `lower` · infinite loop · `meta.block_push(meta.int(1), 0)` | E0041 · E0042 · E0050, with the path of the contract file |

**Extra test:** `byte_identical`. The same program is compiled with `contracts = []` and with `contracts = [while, for]` (unused); the two binaries must be `==`.

- [ ] **Step 1:** Write the tests and projects, run them, see them fail.
- [ ] **Step 2:** Write the integration and the contracts. If a test gives an unexpected result, suspect the contract or the test first. If you find a compiler bug, make the smallest fix with a unit test that you first saw fail, and mention it in your report.
- [ ] **Step 3:** `cargo test` green, zero warnings. `cargo test -q -- --test-threads=64` at least 5 rounds.
- [ ] **Step 4:** Update `docs/spec.md`:
  - contract file syntax
  - lookup order and environment variables
  - `extends`/`base`
  - the meta API table
  - E0040–E0050
  - that E0022 was removed
  - the change in the ELF layout

  Then update the task index.
- [ ] **Step 5: Manual verification.** Put the output in the commit message.

```bash
cargo build --release
export UNCLE_CONTRACTS_DIR=$PWD/contracts
./target/release/uncle check tests/m3/extend
./target/release/uncle run tests/m3/loop; echo "exit=$?"
```

- [ ] **Step 6: Commit** ("M3 done: while and for became contracts").
