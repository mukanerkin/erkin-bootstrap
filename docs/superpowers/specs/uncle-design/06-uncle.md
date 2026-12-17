# Erkin and uncle — design: §6 The uncle toolchain · §7 Repository layout

> A section of the approved design document. Index: [README.md](README.md)

## 6. uncle — the toolchain

**Command form** (user decision; moved to the named form in B0, see `b0-safety-net.md` §3):

```
uncle compile <source> [to:<dir>] [as:<name>] [with key:value (and|,) key:value ...]
uncle run . as:example with layer:sys and args:"input:input.txt, repeat:5"
```

- `<source>` is a project directory (`.` included); the entry point is
  `<dir>/src/<dir-name>.erkin`, the settings `<dir>/src/config.erkin`.
- Name = the `as:` value if given, otherwise the project name. uncle adds the
  extension according to the target OS's convention.
- The default output directory is `target/`.

**Subcommands and their stage**

| Command | Job | Stage |
|---|---|---|
| `uncle help` | help | M0 |
| `uncle new <name>` | creates a project skeleton | M0 |
| `uncle compile` | compiles | M1 |
| `uncle run` | compiles (`cache/`) and runs | M1 — *engineer's proposal:* native compile-and-run at first; the old project's meaning "interpret the source in a VM" is added once the meta-VM matures (`@script`) |
| `uncle test` | compiles the programs under `tests/` and compares them with what is expected | M1 |
| `uncle check` | diagnostics only, without generating code | M2 |
| `uncle doc` | produces Markdown from documentation blocks in the code | later |

**Project layout** (user decision):

```
project/
├─ src/
│  ├─ project.erkin
│  ├─ config.erkin
│  └─ contracts/          project-specific contracts
├─ tests/                 ← uncle test
├─ target/                ← uncle compile
├─ cache/                 ← uncle run
└─ docs/                  ← uncle doc
```

**Installation layout:** `contracts/` and `profiles/` directories next to the
`uncle` binary (or in `~/.uncle/`). The example contracts live here and never
enter any project on their own.

**Official packages (decision of 2026-12-13):** only the basic loop and type
contracts ship with the installation (`while`, `for`, `types`). Official contracts
outside the core (`match`, `enum`, later HTTP, PostgreSQL, model contracts…) and
the library written in Erkin (`lib/`) live in the separate `erkin-contracts`
repository. The repository follows the user tier's layout with `contracts/` and
`lib/` directories: `git clone https://github.com/mukanerkin/erkin-contracts.git ~/.erkin`
(or `ERKIN_HOME`) installs all of it. In the erkin-lang repository it is the git
submodule `packages/erkin-contracts`.

**`uncle test` format — engineer's proposal:** every `.erkin` file under `tests/`
is a program; it states what it expects in the comment at its top:

```erkin
// expected-exit: 0
// expected-stdout: hello, world\n
```

## 7. Repository layout — engineer's proposal

```
erkin-lang/
├─ Cargo.toml              workspace
├─ crates/
│  ├─ uncle/               CLI (bin) — subcommands
│  ├─ erkin_syntax/        lexer, parser, generic AST, source locations
│  ├─ erkin_core/          core AST + IR, validation, diagnostic catalogue
│  ├─ erkin_meta/          meta-VM + meta API + contract loading (M3)
│  └─ erkin_x86_64/        instruction encoder, ELF64 writer
├─ contracts/              contracts that ship with the installation (while, for, types)
├─ packages/erkin-contracts/  official packages (git submodule): match, enum, lib/
├─ profiles/               example profiles (M5+)
├─ tests/                  end-to-end tests (Erkin programs)
└─ docs/
   ├─ spec.md              the language as it is today
   └─ superpowers/specs/   design documents
```

The number of documents is deliberately small: `README.md`, `docs/spec.md`, the
design documents and a short `CLAUDE.md` (working rules). Plans and status live
with `git log`; no separate journal is kept.
