# Erkin and uncle — design: §1 Intent · §2 Goals · §3 Constraints

> A section of the approved design document. Index: [README.md](README.md)

## 1. Intent — why it exists

Erkin is a **universal** programming language: from a bootloader to a space rocket,
from a blockchain to a firewall, from a server to a script. It achieves this breadth
**not by growing the core of the language, but by extending it per project**.

The core idea (user decision):

- **The compiler is primitive and agnostic.** A bare-metal core at the assembly
  level, without optimisation. `class`, `interface`, `string`, even `while` are not
  in the core.
- **Nothing is imposed.** There is no default standard library. Rocket software or
  a bootloader carries no feature it does not use.
- **Contracts give the language its character.** A contract is what changes the
  language's character per project, adds capabilities, optimises, and lets the
  primitive core branch out and grow. It can be classes, structs, or spaghetti code.
  A project includes whichever contract it needs.
- **Optimisation is optional.** A blockchain, a firewall or a server wants speed; a
  rocket wants predictability. Which one applies is chosen through **profile files
  and `config.erkin`**.

The toolchain is called **uncle** (UNiversal Computer Language Erkin). Like Cargo it
is a Swiss army knife: compiler, test runner, project generator, documentation
generator — all are subcommands of `uncle`.

### 1.1 This is a restart

The previous attempt (`/projects/erkin`, compiler named `kam`) reached self-hosting,
but its code base became a mess. This document takes **ideas** from that attempt,
not **code**. Lessons from it shape the design directly:

| Problem in the old project | Its counterpart in this design |
|---|---|
| kam was single-pass with no AST; bytes were emitted directly | A proper pipeline: lexer → parser → AST → contract lowering → core IR → code generation (§5) |
| Fixed BSS buffers (256 KB source limit), global state | Dynamic structures on the Rust side; no capacity limit |
| Contract = a plug-in writing bytes into the compiler (code calling `arch.jmp_back()`) | Contract = Erkin code that lives inside the project and runs at compile time (§4) |
| Self-hosting came too early; every feature was written twice | Self-hosting last (§8) |
| The type system never arrived | Types as a contract, in a separate stage (M4) |
| The generated binary was a single RWX segment (W^X violation) | Code R-X and data RW- in separate segments (from M1 on) |
| Document bureaucracy (6 documents, notes correcting each other) | Few documents: README, language definition, this design, a short CLAUDE.md |

## 2. Goals, non-goals, anti-goals

**Goals**

1. `uncle` is a single binary; its subcommands: `new`, `compile`, `run`, `check`,
   `test`, `doc`, `help`.
2. A primitive core language and a compiler that translates it directly into ELF
   running on x86-64 Linux — without an assembler, linker or libc.
3. Contracts that run at compile time: new syntax/capabilities, types, optimisation.
4. Choosing a project's character with a profile + `config.erkin`.

**Non-goals (for now)**

- A default stdlib. Example contracts (`while`, `for`, `struct`…) ship with the
  installation but **never enter any project on their own.**
- Optimisation in the core. The core translates every expression in its plainest form.
- Self-hosting, the `.e` portable binary format, Windows/PE, GPU — when their turn comes.
- Interoperating with C (FFI) — it is in tension with having no linker and needs a
  separate decision.

**Anti-goals — count as failure even if they technically work**

- A project carrying a feature it did not ask for (hidden runtime, hidden start-up
  code, a contract added on its own).
- The compiler embedding a contract's job into itself ("let's put this in the core so
  it is fast") — the black box comes back.
- **Silence.** An unresolvable name, syntax with no owner, something a contract does
  not recognise → a diagnostic by name and a non-zero exit code. Nothing is silently
  made up. (User decision, carried over from the old project.)
- Third-party compiler infrastructure: LLVM, Cranelift, an assembler, a linker, libc.

## 3. Constraints

- **The bootstrap language is Rust** (user decision). Installed version: rustc 1.94.
- **No external dependencies** (user decision for LLVM etc.). *Engineer's proposal:*
  extend this to every crate — Rust `std` only. CLI parsing, ELF writing and
  instruction encoding are written by hand. Rationale: consistent with the
  language's philosophy, and the work is small.
- **Language rule** (user decision): the code base (identifiers, file names) is
  English; comments, documents, explanations and tests are Turkish.
  *Engineer's proposal:* test function names in ASCII Turkish
  (`bos_main_sifir_ile_cikar`), since they are Rust identifiers; test messages and
  explanations in full Turkish.
  **Superseded 2026-12-17 (user decision):** everything in the repository is English —
  code, comments, diagnostics, tests, documents and commit messages. See `CLAUDE.md`.
- **User-facing diagnostics** — *engineer's proposal:* Turkish, but collected in a
  single message catalogue (the `diagnostics` module) so they can be translated into
  another language later. Every diagnostic has a fixed code (`E0001`).
  **Superseded 2026-12-17:** diagnostics are English; the single catalogue remains
  (`crates/erkin_syntax/src/diag.rs`).
- **First target:** x86-64, Linux, static ELF64 (the development machine is x86-64).
- **Memory preference** (user decision): everything on the stack as far as possible;
  the heap only for data of unknown size — and the heap is a contract, not core.
