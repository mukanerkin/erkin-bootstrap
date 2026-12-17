# M2 — Core Complete — Implementation Plan (shared part)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Historical plan (translated 2026-12-17).** This plan was written and carried out in Turkish. Its language rules
> (Turkish comments, diagnostics, test names and commit messages) were replaced on 2026-12-17 by "English everywhere";
> see `CLAUDE.md`. Names are shown as renamed in the 2026-12-17 English migration.

**Goal:** Add the rest of the design §5 table to the core and write `uncle check`. To be added:
- operators and comparisons
- `if`/`else`, `label`/`goto`
- `static`, `load*`/`store*`, `&x`
- named signed and unsigned operations
- `argc`/`argv`
- `raw`

Completion criterion: Fibonacci, factorial and `cat` are written with the core and pass their tests. Every rejection gives a diagnostic by name.

**Architecture:** The M1 pipeline stays as it is: lexer → parser → AST → `lower` → stack-based IR → x86-64 code generator → ELF. What changes:
- The AST and IR grow new structures.
- A third segment is added to the ELF: BSS, `RW-`.
- `_start` saves the initial `rsp` only if `argc`/`argv` are used.

**Design document:** [uncle-design/](../../specs/uncle-design/README.md). Relevant sections:
- §5 → `05-core-language.md`
- §6 → `06-uncle.md`

**The language as it is today:** [docs/spec.md](../../../spec.md). Updated at the end of M2.

## General Constraints

The same as M1's ([../m1/00-shared.md](../m1/00-shared.md) "General Constraints"):
- Zero external crates.
- Code in English; comments, tests and diagnostics in Turkish (at the time; now English). Test names in ASCII Turkish (at the time; now English).
- On a diagnostic: exit code 2, empty stdout, no file written.
- Diagnostic texts live only in `crates/erkin_syntax/src/diag.rs`. That file is the single source of the current code list.
- W^X.
- Encoder bytes are derived from the Intel SDM.
- Commit messages in Turkish (at the time; now English), ending with a `Co-Authored-By` line.

Specific to M2:
- **The core does not optimise.** No constant folding; `2 + 3` is added at run time. (`len("...")` is not an exception: it is a property of the string literal, as it has been since M1.)
- **Semantics (design §5):**
  - All arithmetic and comparison is **unsigned**. Signed ones are written by name: `slt`, `sle`, `sar`, `sdiv`, `srem`.
  - A comparison produces 0/1 and emits no branch (`cmp` + `setcc`).
  - The shift amount is masked to 64 by the x86 rule, so `1 << 64 == 1`. This is documented.
  - Division by zero at run time is a CPU trap (SIGFPE). `uncle run` reports it with exit 136 (128+8). This is documented too.
- **Keywords** (end of M2): `fn let return if else label goto static raw clobbers`.
- **Built-in names** (not keywords; they cannot be defined as user functions or variables, `E0008`): `syscall len load8 load16 load32 load64 store8 store16 store32 store64 udiv urem sdiv srem sar slt sle argc argv`.
- **New diagnostic codes.** This plan adds only these:

| Code | Constructor | Message (gist) |
|---|---|---|
| E0034 | `no_value(name, span)` | `store*` produces no value and cannot be used in an expression |
| E0035 | `unknown_label(name, span)` | undefined label |
| E0036 | `static_is_address(name, span)` | a `static` name is already an address: it cannot be assigned and `&` cannot be taken |
| E0037 | `raw_byte_range(value, span)` | a `raw` byte must be 0..=255 |
| E0038 | `bad_clobber(name, span)` | unknown register, or `rsp`/`rbp` (the frame relies on them) |
| E0039 | `static_size_zero(name, span)` | a `static` size cannot be zero |

`/`, `%` and `!` are not in the core. The lexer leaves them as `Other` and the parser gives `E0006`: "not in the core; it needs a contract".

## Out of scope (on purpose)

These come in M3 with contracts:
- removing unreachable functions
- the unused-function warning
- the warning infrastructure
- `while`/`for`

## Review Focus

1. **Unsigned comparison:** `(0 - 1) < 1` is **0**, `slt(0 - 1, 1)` is **1**. → Task 6 and Task 7 tests.
2. **Shift mask:** `1 << 64` → 1; `1 << 63 >> 63` → 1. → Task 7 e2e.
3. **Width:** after `store64(buf, 0)` then `store8(buf, 0xFF)`, `load64(buf)` is 255. `load8` zero-extends the byte 0xFF to 255, not sign-extends. → Task 6 and Task 7.
4. **Labels:** a forward `goto` (written before the label) and a backward `goto` both work. Jumping from inside an `if` block to a label outside it is allowed; labels are function-scoped. → Task 4 and Task 7.
5. **Division by zero:** `udiv(1, 0)` compiles (no constant folding) and `uncle run` exits with 136. → Task 7.

## Task index and waves

Each session reads this file and **only its own task files**.

| # | File | Topic | Crate / area | Depends on | Wave |
|---|---|---|---|---|---|
| 1 | [task-01.md](task-01.md) | lexer operators, AST, parser | `erkin_syntax` | — | ✅ on main |
| 2 | [task-02.md](task-02.md) | IR types + temporary arms | `erkin_core/ir.rs`, `lower.rs`, `erkin_x86_64/codegen.rs` (temporary arm only) | 1 | ✅ on main |
| 3 | [task-03.md](task-03.md) | encoder additions + ELF BSS segment | `erkin_x86_64/encode.rs`, `elf.rs` | — | ✅ on main |
| 4 | [task-04.md](task-04.md) | lowering (lower) | `erkin_core/lower.rs` | 1, 2 | ✅ on main |
| 5 | [task-05.md](task-05.md) | `uncle check` | `uncle` | 4 | ✅ on main |
| 6 | [task-06.md](task-06.md) | code generator | `erkin_x86_64/codegen.rs`, `lib.rs` | 2, 3 | ✅ on main |
| 7 | [task-07.md](task-07.md) | e2e: fib, fact, cat, edge tests; `docs/spec.md` | `tests/e2e`, `examples/cat`, `docs` | 4, 6 ✅ done |

In wave 1, A and B run in parallel. In wave 2, C and D also run in parallel: D tests the code generator with hand-built IR and does not need `lower`.
