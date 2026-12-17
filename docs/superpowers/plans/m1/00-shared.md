# M0 + M1 — Skeleton and Hello World — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Historical plan (translated 2026-12-17).** This plan was written and carried out in Turkish. Its language rules
> (Turkish comments, diagnostics, test names and commit messages) were replaced on 2026-12-17 by "English everywhere";
> see `CLAUDE.md`. Names are shown as renamed in the 2026-12-17 English migration (e.g. `error[…]` for `hata[…]`).

**Goal:** Build the `uncle` CLI and compile the hello world program from the design directly to x86-64 Linux ELF64 and run it, without using LLVM, an assembler, a linker or libc.

**Architecture:** A Cargo workspace with four crates:
- `erkin_syntax`: locations, diagnostics, lexer, AST, parser
- `erkin_core`: config, a stack-based core IR, AST→IR lowering
- `erkin_x86_64`: instruction encoder, ELF writer, IR→machine code
- `uncle`: the CLI

Dependencies point one way: `uncle → erkin_x86_64 → erkin_core → erkin_syntax`.

**Technology:** Rust 2021 (rustc 1.94), `std` only, zero external crates.

**Design document:** [docs/superpowers/specs/uncle-design/](../../specs/uncle-design/README.md). This plan is derived from it. The § numbers map to the section files like this: §1–3 `00-overview.md`, §4 `04-contract-model.md`, §5 `05-core-language.md`, §6–7 `06-uncle.md`, §8–10 `08-roadmap.md`. Read only the section you need.

## General constraints

- No external crates: `[dependencies]` in the `Cargo.toml`s are only in-workspace paths.
- Identifiers, file names and crate names are **English**. Comments, doc comments (`///`, `//!`), commit messages and diagnostic texts are **Turkish** (at the time; now English).
- Test function names in ASCII Turkish (`bos_main_sifir_ile_cikar`); assert messages in full Turkish (at the time; now English).
- Diagnostic format: `error[E0001]: <message>` followed by `  --> <path>:<line>:<column>` (if there is a location). On a diagnostic the exit code is **2**, stdout is empty, and the output file is **not written**.
- All diagnostic texts live in the constructor functions in `erkin_syntax/src/diag.rs`. No text is written anywhere else. **That file is the single source of the current list of codes** (E0032 `invalid_project_name` and E0033 `path_exists` were added to the Task 2 table later). If a new code is needed, it is added there.
- No segment in the generated ELF may be both writable and executable (W^X).
- The ban on silence: everything unrecognised is rejected by name.
- Commit messages in Turkish (at the time; now English), with their rationale, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Scope: M1's subset of the core

M1 implements only this part of the design's §5 table. The rest comes in M2.

- the `@metal|@sys|@app|@script` line
- `fn name(p1, p2) { ... }`
- `let x = expr`
- `x = expr`
- `return expr`
- expression statement
- expressions: integer (decimal, `0x`, `0b`), string, name, call
- built-ins: `syscall(n, a0..a5)` and `len("...")`
- calls to user functions

Everything outside this subset (`if`, operators, `load*` etc.) is rejected in the parser **with a diagnostic**. It is never silently ignored.

## Review focus

Five situations that no task's main flow tests on its own, and that would bite the user hardest. A test for each was added to the relevant task.

1. **UTF-8 strings:** `len("hello, wörld\n")` must be **14** (a byte count, not a character count; `ö` is two bytes). Test in Task 4. (The original plan used a Turkish greeting, 16 bytes.)
2. **Escape sequences:** `\n \t \\ \" \0` are decoded. An unknown escape (`\q`) gives a diagnostic; it is not left as is. Test in Task 4.
3. **An overflowing number:** `18446744073709551616` (u64::MAX+1) gives a diagnostic. `0xFFFFFFFFFFFFFFFF` is accepted. Test in Task 4.
4. **Project path `.` or a trailing `/`:** the project name is taken from the canonical directory name. Test in Task 10.
5. **No output is left from a faulty source:** for an unterminated string or a missing `}`, a line:column diagnostic, exit 2, and **no file is created** under `target/`. A file left from a previous build is not deleted either, but it is not overwritten. Test in Task 10.

## Task index

Each task is in its own file. A session reads **this file + only its own task files**. A task's "Interfaces → Consumes" block already states everything it needs from earlier tasks; there is no need to open those tasks' files.

| # | File | Subject | Depends on | Status |
|---|---|---|---|---|
| 1 | [task-01.md](task-01.md) | workspace, `uncle help` | — | ✅ on the main branch |
| 2 | [task-02.md](task-02.md) | span, diagnostic catalogue, config | 1 | ✅ on the main branch |
| 3 | [task-03.md](task-03.md) | `uncle new` | 2 | ✅ on the main branch |
| 4 | [task-04.md](task-04.md) | lexer | 2 | ✅ on the main branch |
| 5 | [task-05.md](task-05.md) | AST, parser | 4 | ✅ on the main branch |
| 6 | [task-06.md](task-06.md) | core IR, lowering | 2, 5 | ✅ on the main branch |
| 7 | [task-07.md](task-07.md) | x86-64 encoder | 1 | ✅ on the main branch |
| 8 | [task-08.md](task-08.md) | ELF64 writer | 1 | ✅ on the main branch |
| 9 | [task-09.md](task-09.md) | code generator, `_start` | 6, 7, 8 | ✅ M1 final session |
| 10 | [task-10.md](task-10.md) | `uncle compile` | 2, 6, 9 | ✅ M1 final session |
| 11 | [task-11.md](task-11.md) | `uncle run` | 10 | ✅ M1 final session |
| 12 | [task-12.md](task-12.md) | `uncle test`, e2e, `docs/spec.md` | 10 | ✅ M1 final session |
