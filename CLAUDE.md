# Erkin / uncle — working rules

Erkin is a universal language that starts at the assembly level and grows through contracts.
`uncle` (UNiversal Computer Language Erkin) is its single-binary toolchain.
The bootstrap language is Rust.

## Documents
- Design (approved): `docs/superpowers/specs/uncle-design/`. `README.md` is the section index;
  read only the section file your work needs.
- Implementation plans: `docs/superpowers/plans/<stage>/`. Read the shared file (`00-*.md`) first,
  then only your own task files. A session that takes a task implements **only its own tasks**.
- The language as it is today: `docs/spec.md`.

## Invariant rules
- **Language: English everywhere.** Erkin is an open-source project for an international audience.
  Identifiers, file and crate names, comments, `///`/`//!` doc comments, diagnostic texts, test
  names, assert messages, documentation and commit messages are all English — in Rust and in
  Erkin (contracts, `erkin-contracts`, test programs, book ports). The only exception is reference
  data that must match an external source byte for byte (e.g. the output of a Turkish book's
  program); mark such data as reference data where it lives.
- **No `unsafe`.** If it seems necessary, stop and ask the main session; look for a safe signature first.
- **Zero external crates.** Only `std` and in-workspace paths. No LLVM, assembler, linker or libc.
- **No silence:** everything unrecognised is diagnosed by name, exit code 2, empty stdout, no output
  file written. Nothing is silently ignored.
- Diagnostic texts live only in the constructors in `crates/erkin_syntax/src/diag.rs`.
- No segment of a generated binary may be both writable and executable (W^X).
- Expected bytes in encoder tests are derived from the Intel manual, never copied from the code's output.
- **The core stays clean:** only needs common to every kind of project go into the core; everything
  else is a contract or an Erkin library (`erkin-contracts`).
- Design decisions (new syntax, a new file axis, relaxing a rule) are never taken without asking.
  If a decision is needed that the plan does not cover, **stop and ask the main session / the user.**

## Ritual
- **TDD:** write the test first, watch it fail, then write the code.
- After every change `cargo test` must be all green and `cargo build` must produce zero warnings.
- Before merging, run the tests under parallel load as well: `cargo test -q -- --test-threads=64`
  at least 5 rounds. One round misses intermittent failures.
- Temporary directories in tests come from the `temp_dir` helper; never invent names by hand.
- **Never claim "it works" without measuring:** every claim is backed by a command that was run and its output.
- Every plan task ends with its own commit. Commit messages are English, explain the why, and end
  with a `Co-Authored-By` line.

## Way of working
The main session is the project manager: it hands tasks to sub-sessions with a brief, reviews and
merges the results. When a sub-session finishes it writes a short report:
- **Done:** what was done
- **Measured:** which commands were run and what they printed
- **Skipped/Asked:** what was skipped or asked, and why
