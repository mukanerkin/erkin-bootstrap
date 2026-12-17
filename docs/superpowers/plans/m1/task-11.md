### Task 11: `uncle run`

**Files:**
- Modify: `crates/uncle/src/build.rs`, `crates/uncle/src/main.rs`

**Interfaces:**
- Produces: `pub fn run(args: &BuildArgs) -> i32`. The return value is the exit code of the program that was run.
- Rules:
  - Per design §6, the build output goes to `<root>/cache/<name>`. If `to` is given → `E0021` ("run takes no output directory").
  - The program runs with stdin/stdout/stderr inherited.
  - uncle's exit code is the program's exit code. If the program dies from a signal, `128 + signal`.
  - On a build diagnostic it returns 2 and the program is not run.

- [ ] **Step 1: Write the tests.**

```rust
#[test] fn run_stdout_and_exit()          // uncle run p → stdout "hello, world\n", exit 0, p/cache/p exists, p/target does not
#[test] fn run_passes_exit_code()         // main return 7 → uncle exits with 7
#[test] fn run_does_not_run_on_error()    // broken source → exit 2, stdout empty
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5: Commit** ("M1: uncle run").
