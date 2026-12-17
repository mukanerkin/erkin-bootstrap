### Task 3: `uncle new`

**Files:**
- Create: `crates/uncle/src/new.rs`
- Modify: `crates/uncle/src/main.rs` (wire up the command)
- Test: `crates/uncle/tests/cli.rs`

**Interfaces:**
- Produces: `pub fn create_project(parent: &Path, name: &str) -> Result<PathBuf, Diagnostic>`
- The files it creates:
  - `<name>/src/<name>.erkin`: the hello world from design §5, word for word
  - `<name>/src/config.erkin`: `layer = metal`, `target = x86_64-linux-elf`, `profile = none`, `contracts = []`
  - `<name>/tests/hello.erkin`: the same program, with `// expected-exit: 0` and `// expected-stdout: hello, world\n` at the top
  - `<name>/src/contracts/` (an empty directory)
- Name rule: `[a-z0-9_-]+`, at least one character. If the target directory already exists, a diagnostic is given and **nothing is overwritten**.

- [ ] **Step 1: Write the tests.** As a temporary directory, use a directory under `std::env::temp_dir()` made unique with the process id. (Later the `temp_dir` helper became mandatory; see `CLAUDE.md`.)

```rust
#[test] fn new_creates_project_skeleton()     // do the four paths exist, is the config content valid with parse_config
#[test] fn new_does_not_overwrite_existing()   // the second call exits 2, the first file's content is unchanged
#[test] fn new_rejects_invalid_name()         // "Hello World" → exit 2
```

- [ ] **Step 2:** FAIL.
- [ ] **Step 3:** Implement. `uncle new` creates in the working directory.
- [ ] **Step 4:** PASS.
- [ ] **Step 5: Commit** ("M0: uncle new").
