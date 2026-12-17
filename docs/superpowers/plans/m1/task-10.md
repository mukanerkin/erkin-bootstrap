### Task 10: `uncle compile` — wire up the pipeline

**Files:**
- Create: `crates/uncle/src/build.rs`
- Modify: `crates/uncle/src/main.rs`

**Interfaces:**
- Consumes: `parse`, `parse_config`, `lower`, `erkin_x86_64::compile`, `BuildArgs`
- Produces:
  - `pub struct Project { pub root: PathBuf, pub name: String }`
  - `pub fn resolve_project(source: &Path) -> Result<Project, Diagnostic>`. It calls `canonicalize`; the name is the last path component.
  - `pub fn build_file(entry: &Path, config: &Path) -> Result<Vec<u8>, (PathBuf, Diagnostic)>`. Together with the diagnostic it returns the path of the file the diagnostic belongs to.
  - `pub fn compile(args: &BuildArgs) -> Result<PathBuf, ()>`. It prints the diagnostic to stderr itself.
- Rules:
  - The entry is `<root>/src/<name>.erkin`. If it is missing → `E0031`.
  - Output goes to `to` or `<root>/target/`, named `as` or `<name>`. On Linux there is no extension; mode 0755.
  - `with` switches in M1: `-layer:X` overrides the config. Any other switch gives `E0021`.
  - **Output is written only on success.** It is first written to a temporary `.<name>.tmp` file and then `rename`d.
  - In a diagnostic, the path is printed relative to the root the user gave.

- [ ] **Step 1: Write the tests** (`crates/uncle/tests/cli.rs`). These are Review Focus items 4–5.

```rust
#[test] fn new_then_compile_then_run()            // uncle new p; uncle compile p → p/target/p exists, running it prints stdout "hello, world\n"
#[test] fn compile_with_dot()                     // with current_dir(p), "compile ." → p/target/p
#[test] fn trailing_slash()                       // "compile p/" → name "p"
#[test] fn to_and_as()                            // "compile p to <tmp>/out as z" → <tmp>/out/z
#[test] fn no_output_on_bad_source()              // write an unterminated string into src → exit 2, stderr has "E0002" and ":line:col", target/p does not exist
#[test] fn bad_source_keeps_old_output()          // first compile successfully, then break it and compile again → the old file's bytes are unchanged
#[test] fn with_layer_overrides()                 // @sys in the source, config metal → E0011; succeeds with "with -layer:sys"
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5: Commit** ("M1: uncle compile").
