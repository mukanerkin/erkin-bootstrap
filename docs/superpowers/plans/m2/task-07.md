### Task 7: End-to-end programs, edge tests and the language definition

**Files:**
- Create: `tests/e2e/tests/{fib,fact,unsigned,shift,width,label,if_else}.erkin` (file names as renamed in English migration wave 1)
- Create: `examples/cat/src/{cat,config}.erkin` (an uncle project)
- Create: `crates/uncle/tests/m2.rs`
- Modify: `docs/spec.md`, `docs/superpowers/plans/m2/00-shared.md` (the status column of the task index)

**Content.** The programs are written **with the core only**: loops are built with `label` / `goto` / `if`.

| File | What it does | `expected-exit` |
|---|---|---|
| `fib.erkin` | `fib(10)` with a loop | 55 |
| `fact.erkin` | recursive `fact(5)` | 120 |
| `unsigned.erkin` | `(0 - 1) < 1` gives 0, `slt(0 - 1, 1)` gives 1 → returns `a * 10 + b` | 1 |
| `shift.erkin` | `(1 << 64) + ((1 << 63) >> 63)` | 2 |
| `width.erkin` | `static b[8]` · `store64(b, 0)` · `store8(b, 0xFF)` · `load64(b)` | 255 |
| `label.erkin` | a forward `goto` skips a block, a backward `goto` loops 3 times, the result is the counter | 3 |
| `if_else.erkin` | an `else if` chain, the right one of three branches | 2 |

**`examples/cat`:**
- If `argc() > 1`, it opens the file `argv(1)` with `open` (syscall 2, `O_RDONLY`); otherwise it uses stdin (fd 0).
- It copies through a 4096-byte `static buf[4096]` with `read` (0) and `write` (1), then `close`s (3).
- If the file cannot be opened (negative return), the exit code is 1.

**`crates/uncle/tests/m2.rs`:**

```rust
#[test] fn e2e_project_passes_with_m2()     // uncle test tests/e2e → exit 0, "12/12 passed"
#[test] fn cat_prints_file()                // uncle compile examples/cat to <tmp>; <tmp>/cat <temp file> → stdout identical to the file's bytes (UTF-8 and 10 KB of content)
#[test] fn cat_stdin()                      // "abc" from stdin → stdout "abc"
#[test] fn cat_missing_file_exits_1()
#[test] fn divide_by_zero_136()             // temporary project: return udiv(1, 0) → uncle run exits 136
```

**`docs/spec.md` update:**
- The whole §5 table is written out.
- The precedence ladder is written out.
- Unsigned semantics, the shift mask and division by zero (136) are explained.
- The two forms of `_start` (with and without arguments) are written out byte for byte.
- The BSS layout is described.
- E0034–E0039 are added to the table.

- [ ] **Step 1:** Write the tests and programs, run them with `cargo test -p uncle --test m2`. This task tests the combination of the previous tasks. If a test fails, fix the bug in the relevant crate **with the smallest fix and a unit test that shows it**, and mention it separately in your report.
- [ ] **Step 2:** `cargo test` (the whole workspace) green, `cargo build` zero warnings.
- [ ] **Step 3: Manual verification.** Put the output in the commit message:

```bash
cargo build --release
U=$PWD/target/release/uncle
$U compile examples/cat to /tmp/m2 && /tmp/m2/cat README.md | head -3 && echo hello | /tmp/m2/cat
$U check examples/cat; echo "check=$?"
```

- [ ] **Step 4:** Update `docs/spec.md` and the task index.
- [ ] **Step 5: Commit** ("M2 done: fib, fact, cat and edge tests; language definition").
