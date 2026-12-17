# Step 1 — Today's Erkin, directory modules and a small library — design

Date: 2026-12-12 · Status: **approved by the user** (2026-12-12) · **Step 1 complete** (2026-12-12, `a9d77e0`)

> **Status.** 21 book projects and CHIP-8 live under `tests/books/`; ~100 example runs are byte-identical to the
> reference output on both targets. Directory `use` and the `lib/` library were tested in real use. Details and
> findings: the wave notes in the plan `b1/00-shared.md`.

Parent documents: [uncle-design/](uncle-design/README.md) (§8.1 capability ladder),
[inventory-book-projects.md](inventory-book-projects.md), [b0-safety-net.md](b0-safety-net.md),
[m5-thomas-preparation.md](m5-thomas-preparation.md), the language as it is today [docs/spec.md](../../spec.md).

## 1. Purpose

To show **by an external measure** that Erkin can write real small programs without adding a new feature to the
language: 21 projects from the book series that can be written in today's Erkin, plus the **CHIP-8** capstone,
must give output byte-identical to the reference code's output, on both targets (`x86_64-linux-elf`, `vm`). Two
pieces of infrastructure come for this: **directory modules** (library sharing) and **a small library written in
Erkin** that ships with uncle.

**Completion criterion:**
- The 21 projects of the inventory's `TODAY` list (`inventory-book-projects.md`, "What can be done with `TODAY`")
  and CHIP-8 under `tests/books/`; every example run gives the same stdout and exit code as the reference output
  on both targets.
- `use third_party/foo/bar` and `use text` (the installation library) work; a module that cannot be found is
  rejected with all the paths searched.
- The M1–M5 and Step 0 binaries byte-identical; Step 0's cross sweep green.

## 2. Directory modules — "like in CI4" (user decision, 2026-12-12)

The user's description: `use` points at a path and the file is at that path; it is clear what is where, free of
clutter. As in CodeIgniter 4: **module name = directory path** (namespace = directory) and **the application is
looked at first, then the system** (`helper('text')` looks in `app/Helpers` first, otherwise `system/Helpers`).

```
use text, third_party/foo/bar
```

- A `use` item is an identifier or a sequence of identifiers separated by `/`: `a/b/c` → `a/b/c.erkin`.
  `..`, an empty part, a path starting or ending with `/` are E0055.
- The path is **always** resolved relative to the project's `src/` root (not the directory of the file that wrote
  it; main-session decision: the same `use` line points at the same file in every file).
- **Search order** (the first match wins; the same layout as the contract search):
  1. `<project>/src/<path>.erkin`
  2. `$ERKIN_HOME/lib/<path>.erkin` (otherwise `~/.erkin/lib/<path>.erkin`)
  3. `$UNCLE_LIB_DIR/<path>.erkin` (otherwise `<directory of the uncle binary>/lib/<path>.erkin`)

  If it is in none of them, E0056; the message lists every path searched.
- **The project wins:** if the same path exists both in the project and in a library, the project's is chosen
  (like "override" for contracts; the user can change the library in their own project and use that). So that this
  is not silent, `uncle check` prints a `module <path> → <file>` line for every external module (like the contract
  lines).
- **Subdirectories are allowed** under `src/` (E0063 for directories from M5 goes away). Every `.erkin` file under
  `src/`, subdirectories included, is compiled and checked as in M5. `src/contracts/` stays reserved for contracts.
  A non-`.erkin` file, or a file/directory whose name is not an identifier, is still E0063.
- Files outside the project (tiers 2 and 3) enter the build **only when reached through `use`**; nothing is added
  from outside on its own. A library file's own `use`s are resolved in the same search order.
- Visibility, private names, the per-file layer and diagnostic paths are as in M5; the module name is now the path
  (`third_party/foo/bar`). A diagnostic shows a library file by its absolute path.
- **Later (note):** binding a prefix to another directory in config, like CI4's `$psr4` mapping. Not in this step.

## 3. The library: `lib/`

- Ships with uncle, in a `lib/` directory next to `contracts/`. It never enters a project on its own; whoever
  writes `use text` uses it.
- **Written in Erkin**, `@sys`, with the `types`/`while`/`for` contracts. A project that uses the library writes
  these contracts in its `contracts` list (if it does not, the existing E0006/E0052 hints appear; documented at the
  top of each file).
- Modules and names (main-session decision: English, to match the built-ins — `load8`, `syscall`, `argc`; since
  there are no namespaces, function names are prefixed):
  - `text` — length, comparison, memory copy/fill, number ↔ text (decimal, base 2–16), fixed-point formatting
    (`45000`, 2 digits → `450.00`).
  - `io` — writing to stdout/stderr, writing numbers, aligned writing, line-by-line reading (`LineReader`),
    opening files.
  - `args` — named arguments (`arg("input")` → `input.txt` from `input:input.txt`), unnamed arguments (B0 §3: uncle
    passes `args` items to argv as they are; lookup by name happens here).
  - `rand` — a seed from the operating system (`getrandom`) and a small PRNG.
  - `time` — monotonic clock, wall clock.
- The library's own tests run on both targets.

## 4. Book projects

- Each project is an uncle project: `tests/books/<book>_<project>/` (e.g. `tests/books/c_counter`).
- **Example runs** in `tests/books/<…>/examples/<name>.*`: `.args` (optional, the `args:` value), `.in` (optional
  stdin), `.out` (expected stdout), `.code` (expected exit code). A shared cargo test runs every example on both
  targets.
- **Reference output:** the reference code is run once and frozen (the machine has C, Python, Rust, Ada, NASM,
  QEMU). Go and Zig are not installed; their output is taken from the example outputs in the book text.
  `examples/SOURCE.md` states where each output came from and with which command.
- A port carries the reference's **behaviour**; language-specific ornament (Rust ownership, Ada contract syntax) is
  written in Erkin with its counterpart or with a manual check.

## 5. The CHIP-8 capstone

The emulator from Book 4 (Zig): 4096 bytes of memory, 16 registers, a stack, 35 opcodes, a font table, a 64×32
screen, a demo ROM (draws the digits 0–4). No keyboard and no real timing; the output is deterministic. Done when:
the demo ROM's terminal output is byte-identical to the output in the README (on both targets), opcode tests via
`uncle test`.

## 6. Approaches (library sharing)

| | Path | Decision |
|---|---|---|
| A | The `use` path points at the file; the project first, then the user and installation `lib/` (as in CI4) | **The user chose it**, and extended it with directory paths |
| B | `libs = [...]` in `config.erkin` + `use` | The dependency is written in two places |
| C | Copying the library into every project | The copies drift apart |

## 7. Left to the implementer

- The internal writing of the library functions; the signatures in the plan are fixed.
- The number and choice of example runs (at least one example for every run the reference shows in the book).
- Which representative of each repeated family is written is chosen in the inventory; the others are optional.
