### Task 5: `uncle check`

**Files:** `crates/uncle/src/{cli,main,build}.rs`, `crates/uncle/tests/cli.rs`

**Interfaces:**
- `cli.rs`: `Command::Check(BuildArgs)`. The form is `uncle check <source> [with -switch:value ...]`. Giving `to` or `as` is a parse error: "`check` produces no output".
- `build.rs`: `pub fn check(args: &BuildArgs) -> i32`. It follows the same path as M1's `build_file` (project resolution, config, `with -layer`, parse, `lower`), but **generates no code and writes no file or directory**. Move the shared part out of `build_file` into a helper; do not write the behaviour twice.
- On success, one line to stdout: `ok: <project name>` (wave-1 English name; originally Turkish), exit 0. On a diagnostic, written to stderr in the M1 format, exit 2.
- A `check` line is added to the `HELP` text.

- [ ] **Step 1: Write the failing tests** (`tests/cli.rs`)

```rust
#[test] fn check_clean_project()          // uncle new p; uncle check p → exit 0, stdout "ok: p", NO p/target and NO p/cache
#[test] fn check_error_with_location()    // write "goto nowhere" into the source → exit 2, stderr "E0035" and ":line:col"
#[test] fn check_rejects_to()             // "check p to x" → exit 2
#[test] fn help_contains_check()
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** `cargo test -p uncle` → PASS.
- [ ] **Step 5: Commit** ("M2 Task 5: uncle check").
