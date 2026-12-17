### Task 1: Workspace skeleton and `uncle help`

**Files:**
- Create: `Cargo.toml` (workspace, `members = ["crates/*"]`, `resolver = "2"`)
- Create: `crates/erkin_syntax/{Cargo.toml,src/lib.rs}`
- Create: `crates/erkin_core/{Cargo.toml,src/lib.rs}`
- Create: `crates/erkin_x86_64/{Cargo.toml,src/lib.rs}`
- Create: `crates/uncle/{Cargo.toml,src/main.rs,src/cli.rs}`
- Create: `crates/uncle/tests/cli.rs`
- Create: `.gitignore` (`target/`, `cache/` — at every level)
- Create: `README.md` (two paragraphs: what it is, how to build and run it)
- Create: `CLAUDE.md` (≤40 lines: the language rule, the diagnostic rule, "never claim it works without measuring", the `cargo test` ritual, where the documents live)

**Interfaces:**
- Produces:
  - `uncle::cli::Command` enum: `Help`, `New { name: String }`, `Compile(BuildArgs)`, `Run(BuildArgs)`, `Test { source: PathBuf }`
  - `BuildArgs { source: PathBuf, to: Option<PathBuf>, as_name: Option<String>, with: Vec<(String, String)> }`
  - `pub fn parse_args(args: &[String]) -> Result<Command, String>`
- The command form is the same as in design §6: `compile <source> [to <dir>] [as <name>] [with -k:v ...]`. `to`, `as` and `with` may come in any order, each at most once. Every word after `with` must have the form `-key:value`. (B0 later replaced this with the named form `to:`, `as:`, `with key:value`.)

- [ ] **Step 1: Write the failing tests** (`#[cfg(test)]` in `crates/uncle/src/cli.rs`)

```rust
#[test] fn compile_four_forms() {
    assert_eq!(parse_args(&s(&["compile","x"])), Ok(Command::Compile(BuildArgs{source:"x".into(),to:None,as_name:None,with:vec![]})));
    // "compile x to y as z with -os:linux" → to=Some("y"), as_name=Some("z"), with=[("os","linux")]
    // "compile x as z" → as_name only
}
#[test] fn unknown_command_is_rejected() { assert!(parse_args(&s(&["derle","x"])).unwrap_err().contains("derle")); }
#[test] fn with_value_without_form_is_rejected() { assert!(parse_args(&s(&["compile","x","with","os"])).is_err()); }
#[test] fn no_arguments_is_help() { assert_eq!(parse_args(&[]), Ok(Command::Help)); }
```

`crates/uncle/tests/cli.rs`:

```rust
#[test] fn help_exits_zero_and_lists_commands() {
    let o = Command::new(env!("CARGO_BIN_EXE_uncle")).arg("help").output().unwrap();
    assert!(o.status.success());
    let out = String::from_utf8(o.stdout).unwrap();
    for k in ["new","compile","run","test","help"] { assert!(out.contains(k)); }
}
#[test] fn unknown_command_exits_two() { /* "uncle derle" → status.code()==Some(2), stderr contains "derle" */ }
```

(`derle` — Turkish for "compile" — is used here as an example of an unknown command.)

- [ ] **Step 2: Run, see it fail.** `cargo test -p uncle` → a build error or FAIL.
- [ ] **Step 3: Implement.**
  - `parse_args` is written by hand.
  - For `Help`, `main.rs` prints the help text (in Turkish at the time) to stdout.
  - On a parse error, `error: <message>` goes to stderr and the exit code is 2.
  - The other commands are not `todo!()` in this task; they give `error: '<command>' is not implemented yet` + exit 2. The ban on silence.
- [ ] **Step 4:** `cargo test` → all PASS, `cargo build` zero warnings.
- [ ] **Step 5: Commit** — `git add -A && git commit` (message: "M0: workspace skeleton and uncle help").
