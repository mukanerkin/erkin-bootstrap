### Task 12: `uncle test`, the end-to-end test project and the language definition

**Files:**
- Create: `crates/uncle/src/test.rs`
- Modify: `crates/uncle/src/main.rs`
- Create: `tests/e2e/src/e2e.erkin`, `tests/e2e/src/config.erkin`
- Create: `tests/e2e/tests/{hello,exit_code,params,locals,utf8_len}.erkin` (file names as renamed in English migration wave 1)
- Create: `crates/uncle/tests/e2e.rs`
- Create: `docs/spec.md`. This is the language's definition **as it is today**: the M1 subset, the calling convention, the `_start` bytes, the diagnostic code table. It links to the design document.

**Interfaces:**
- Produces: `pub fn test(source: &Path) -> i32`
- Rules:
  - `<root>/tests/*.erkin` are found in name order.
  - Each file is compiled on its own as a program, with the project's config. The output is written to `<root>/cache/tests/<file>`.
  - Header comments (names as of English migration wave 1; originally Turkish):
    - `// expected-exit: N`: required.
    - `// expected-stdout: ...`: optional. `\n` escapes in the value are decoded.
  - If the `expected-exit` header is missing, that file counts as **failed**. It is not silently skipped.
  - Output format, one line per file: `ok   <name>` or `FAIL <name>: <reason>`. At the end: `<passed>/<total> passed`.
  - Exit 0 if all pass, otherwise 1; 2 if there is a build diagnostic.

- [ ] **Step 1: Write the tests.**

```rust
// crates/uncle/tests/e2e.rs
#[test] fn e2e_project_passes()             // uncle test tests/e2e → exit 0, stdout "5/5 passed"
#[test] fn wrong_expectation_fails()        // in a temporary project expected-exit: 1 but the program returns 0 → exit 1, "FAIL"
#[test] fn expectation_header_required()    // file without a header → exit 1
```

`tests/e2e/tests/utf8_len.erkin` returns the value of `len("ü")` as its exit code and carries `// expected-exit: 2`.

- [ ] **Step 2:** FAIL. **Step 3:** Implement; write `docs/spec.md`. **Step 4:** `cargo test` all PASS, zero warnings.
- [ ] **Step 5: Verification.** Run these by hand and put the output in the commit message:

```bash
cargo build --release
cd "$(mktemp -d)" && /z/erkin-lang/target/release/uncle new hello && /z/erkin-lang/target/release/uncle run hello; echo "exit=$?"
```

Expected: `hello, world` and `exit=0`.

- [ ] **Step 6: Commit** ("M1 done: uncle test, e2e project, language definition").
