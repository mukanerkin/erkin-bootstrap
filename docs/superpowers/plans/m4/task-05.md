### Task 5: uncle integration, end-to-end tests, the language definition

**Design:** §5, §8, §9 (the M4-1 criterion)

**Files:** `crates/uncle/src/build.rs`, new `crates/uncle/tests/m4.rs`, new `tests/m4/` projects, `docs/spec.md`, `docs/superpowers/plans/m4/00-shared.md` (status column)

**Rules — front end:** one step is added to the M3 order:
1. config → 2. search paths → 3. `load_contracts` → 4. `Expander` → 5. `parse_with`
6. **`run_program_hooks(&set, prog, layer)`**: the layer is the file's `@layer` line if it has one, otherwise the config's (0 `@metal` … 3 `@script`)
7. layer rule → 8. `lower`

If the location of a `lower` diagnostic equals a word in `expansions`, M3's note "(in code expanded by the `<contract>` contract)" is appended (decls are in `expansions` too).

**`tests/m4/` projects** (names as renamed in English migration wave 1; they run with `UNCLE_CONTRACTS_DIR` and a temporary `ERKIN_HOME` as in M3):

| Project | Tests | Expected |
|---|---|---|
| `division` | project contract `src/contracts/div.erkin`: the `program` hook turns `/` → `udiv`, `%` → `urem`; the hook uses `let t[16]` and `map` while walking. `main`: `100 / 7 + 100 % 7` | exit 16 |
| `constant` | project contract `sabit`: top-level `sabit X = 42` (parse hook); the program hook deletes the decl and turns the names `X` into `int(42)`; `main` returns `X` | exit 42 |
| `layer` | the program hook turns a `layer()` call into `int(meta.layer())`; the file is `@sys` | exit 1 |
| `buffer` | no contracts: `let b[32]`, fill/read without loops, a function is called twice and the buffer is seen to be zero on each entry | the expected sum |
| `unsigned` | with `contracts = []`, separate sources: `let x: u32 = 1` · `a / b` · `h.f` · a `sabit` declaration whose contract has no program hook | E0052 · E0006 · E0053 · E0054, with hints and locations |
| `bad_program` | infinite loop in the program hook · a statement in place of an expression via `meta.replace` · `meta.is` during expansion | E0042 · E0050 · E0045 |

**Extra test `byte_identical_m4`:** the same program is compiled with `contracts = []` and with a contract whose program hook changes nothing; the binaries are `==`.

- [ ] **Step 1:** Write the tests and projects, run them, see them fail.
- [ ] **Step 2:** Write the integration. On an unexpected result, suspect the contract or the test first. If you find a compiler bug, make the smallest fix with a unit test you first saw fail, and mention it in the report.
- [ ] **Step 3:** `cargo test` green, zero warnings; `cargo test -q -- --test-threads=64` at least 5 rounds.
- [ ] **Step 4:** Update `docs/spec.md`: the new syntax (type annotations, `->`, `.`, `[]`, `as`, `/ %`, `let name[N]`, top-level declarations) and the rule "the core reads, a contract gives meaning"; the `program` hook; the node tree table and the new meta functions; E0052–E0054, the E0006/E0036 text changes. Update the task index.
- [ ] **Step 5: Manual verification.** Put the output in the commit message.

```bash
cargo build --release
export UNCLE_CONTRACTS_DIR=$PWD/contracts
./target/release/uncle run tests/m4/division; echo "exit=$?"
./target/release/uncle run tests/m4/constant; echo "exit=$?"
```

- [ ] **Step 6: Commit** ("M4-1 done: the core reads type annotations, the program hook works").
