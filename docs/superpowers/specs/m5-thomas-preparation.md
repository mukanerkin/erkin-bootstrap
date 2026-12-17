# M5 — Preparing for Thomas: multi-file projects and initialised tables — design

Date: 2026-12-12 · Status: **approved by the user** (2026-12-12) · **M5 complete** (2026-12-12)

> **Status (M5 complete).** The completion criterion was met (`80fc061`):
> 1. `tests/m5/sha256_split` in three files (`digest`, `@sys` + `pub static K: [u32; 64]` with an initial value;
>    `base16`; the entry) prints the same three digests as the single-file M4 version and exits with 0; the RW data
>    segment is not executable (W^X), the entry is 0x400120.
> 2. `tests/m5/three_files`: private `fn`/`static`s of the same name do not clash across three files; `@metal` and
>    `@sys` together.
> 3. Visibility errors (E0055–E0064, and the `use` check for structs) with code, file path and location.
> 4. The 26 projects of M1–M4 produce byte-identical binaries; 767 tests, 5 stress rounds green.
>
> **Deviations from the design (main-session decision):** declaration (`Decl`) names are not renamed, `types`
> resolves struct visibility; the six new meta API functions (`layer_of`, `static_data`, `file_of`, `is_pub`,
> `file_text`, `uses_file`) are `program`-hook only.
> **Open question (for the Thomas design round):** an initial-value list must be on a single line (a line break ends
> the statement); a multi-line list is a syntax decision.

Parent documents: [uncle-design/](uncle-design/README.md) (§5 core language, §6 uncle, §8 roadmap),
[m4-types.md](m4-types.md). If they conflict, the parent document wins; the conflict is written down here.

> What is marked "user decision" was said by the user; "engineer's proposal" is written with its rationale and is
> open to objection.

---

## 1. Purpose and completion criterion

Erkin's first big customer, **Thomas** (a git-like VCS), will consist of dozens of files. At the end of M4 the
language is ready for writing typed code, but it compiles a single file. M5 makes Thomas's first version
(`thomas init`, taking and storing a file's digest, reading it back) writable.

**Roadmap change (user decision, 2026-12-12):** the old M5 (optimisation + profiles) moves to M6, the old M6 (arm64)
to M7. Rationale: not writing optimisation while there is no real program (Thomas) to measure it on.

M5 counts as done if:

1. A three-file project (`use`, `pub`, two private functions with the same name, two different `@layer`s) compiles
   and runs.
2. The M4 SHA-256 program is split into three files (the digest core, hexadecimal formatting, `main`) and the K table
   becomes a `static` with an initial value; it prints the same three digests.
3. Visibility errors are rejected by name and **with the file path**: a function of a file that was not `use`d, a
   name that is not `pub`, the same `pub` name in two files (two locations), `use`ing a file that does not exist.
4. A test file under `tests/` `use`s `src/` files and tests their `pub` functions.
5. Old single-file projects keep producing byte-identical binaries.

## 2. Multi-file projects (user decision: B, complete)

```
// src/object.erkin
@sys
use digest, file

pub fn object_write(path: *u8) -> i64 {
    let h = digest_compute(path)       // a pub function of the `digest` file
    return helper(h)
}

fn helper(h: u64) -> i64 {             // visible only in this file
    ...
}
```

**Rules:**
- A project consists of the `src/*.erkin` files (except `config.erkin` and `src/contracts/`). No subdirectories for
  now; a non-`.erkin` file or a subdirectory under `src/` (other than contracts) is not ignored, it is diagnosed by
  name. *(Engineer's proposal: the ban on silence.)*
- **File name = module name:** `src/object.erkin` → `object`. The name must follow the identifier rule.
- `use a, b`: at the top of the file, after `@layer`, at most one line *(engineer's proposal)*. `use`ing itself and a
  missing file are diagnosed. Cycles are allowed (`a` can use `b` and `b` can use `a`).
- **Visibility:** a file sees its own names and only the `pub` names of the files it `use`s.
  - A `pub` name of a file that was not `use`d → a diagnostic, hint: "add `use object`".
  - A non-`pub` name from another file → a diagnostic: "`helper` is private to file `object`".
- **Private names** belong to their file; the same private name in two files does not clash. **`pub` names** are
  unique across the project; on a clash, a diagnostic showing both locations. If a file's private name is the same as
  a `pub` name of another file and that file is `use`d: a diagnostic (ambiguity) *(engineer's proposal)*.
- `pub` is used before `fn` and `static`. `struct` names (the types contract) follow the same rule: `pub struct`.
- **`main`** only in the entry file (`src/<project>.erkin`); it cannot be `pub`. The entry file can be `use`d too (but
  `main` is not visible).
- **The layer is per file.** The config layer cannot be lower than the highest layer of the files (the E0011 rule is
  applied per file).
- `uncle test`: `tests/x.erkin` is a test program; it can `use` `src/` files; the entry function is the test file's
  `main`, and the entry file's `main` does not enter the build.

**Architecture (engineer's proposal):**
- `use` and `pub` become core keywords; the parser reads them.
- Finding, reading, parsing and merging files is `uncle`'s job. Merging internally renames private names to
  `$<file>$<name>` (since the lexer does not accept `$`, this never clashes with a user name) and checks visibility.
  Contracts (statement expansions) run during per-file parsing, `program` hooks on the merged program.
- **The file in the location:** a file id is added to `Span`; diagnostics show the right file in the form
  `--> src/object.erkin:4:9`. In the node tree every `fn`, `static` and `decl` carries the layer of its own file;
  `layer_of(h)` is added to the meta API (`layer()` keeps giving the entry file's layer). The `types` contract checks
  every function against its own file's layer.
- Renaming happens **before** the `program` hooks (so hooks can tell two private functions of the same name apart in
  the merged program). Everywhere the user sees (diagnostics, `{name}`, `name_text`) the internal prefix is not shown;
  the user sees the name they wrote.
- `pub struct`: `pub` can also come before a top-level contract declaration; `Decl` carries it, the contract applies
  the visibility.
- In a single-file project merging changes no name: the binary stays byte-identical.

**Eliminated:** A (merging only, no `use`) — the user wanted visibility to be explicit; C (module namespaces,
`object.write(x)`) — clashes with `a.b` field access; it could be added later as a `module` contract.

## 3. Initialised tables (engineer's proposal)

```
static K: [u32; 64] = [0x428a2f98, 0x71374491, ...]
static counter: u64 = 1
```

- **Core primitive:** `static name[N] = [b0, b1, ...]` — N bytes, each element an integer literal 0..=255, the element
  count cannot exceed N (missing bytes are zero). The values live in an **RW** data segment loaded from the file (W^X is
  kept: writable, not executable). Without an initialised static the ELF layout is the same as today.
- **The `types` contract:** checks the typed form (`[T; N] = [...]`, scalar `= literal`) (fitting, element count) and
  lowers it to the core primitive, converted to little-endian bytes. Struct initial values and string initial values
  are not in this stage.

## 4. Not language features (engineer's proposal)

- **Heap:** written in Erkin inside Thomas (a simple allocator that requests blocks from the operating system with
  `mmap`). Neither the language nor `uncle` imposes a heap; it could later become a shareable package.
- **Error handling:** the Linux tradition — a negative return is an error code (`-2` no such file). `syscall`'s `i64`
  type carries this. A more structured form (something like `Result`) could become a contract later.
- **Package/library search path** (sharing Erkin code from `~/.erkin`): later.

## 5. Diagnostics

New core diagnostic codes start at E0055 (numbers in the plan): `use` syntax/position, a missing file, `use`ing itself,
a name from a file that was not `use`d (with a hint), access to a private name, a `pub` clash (two locations), an
ambiguous name, `main` in the wrong place or `pub`, an unrecognised file under `src/`, a range/count error in an
initialised static. All with the file path.

## 6. Left to the implementer

- The representation of the file id in `Span` and how it shows in the diagnostic format.
- Where merging lives inside `uncle`, and its data structures.
- The place of the data segment in the ELF (before BSS, page-aligned).
- The exact wording of diagnostic texts.
