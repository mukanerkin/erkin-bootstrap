# Step 4.5 — Core consolidation: everyday features in the core, nothing unused in the output — design

Date: 2026-12-18 · Status: **direction decided by the user**, details are the main session's calls (open to review).

User decisions (2026-12-18):
- "Dead-code elimination, but more fundamentally: `for`, `while` etc. should be core features rather than contracts
  added to a project — plenty of applications use them, not everyone does primitive systems programming. Since adding
  to the core does not grow the compiled output, keeping them in the core beats dragging people into config hell.
  But the compiled output must contain only what the user wrote — nothing unused."
- Scope: **A — all of them**: `while`, `for`, `break`/`continue`, `match`, `enum` and the type system.

Measurement that triggered it (main, `fb6a1b4`): a program using no new feature is 158 B, one using a few `f64`
operations 272 B, but `use math` for a single `sqrt` is 27 454 B, because uncle emits every function of every used
file.

Parent documents: [uncle-design/08-roadmap.md](uncle-design/08-roadmap.md), [b4-decimals.md](b4-decimals.md),
the language today [docs/spec.md](../../spec.md).

## 1. Decisions

### 1.1 Dead-code elimination (core, always on)

- After lowering and before code generation, uncle computes what is **reachable from the entry point**: functions
  called directly, functions whose address is taken (`&f`, including inside static tables and struct values),
  statics and string literals referenced by reachable code. Everything else is not emitted — on both targets.
- It applies to every source: the user's files, `use`d libraries, code produced by contracts.
- Consequences: the "one library per file" workaround ends (the `MemModel` record may move back into `lib/mem`,
  `math`/`fmt_f64` may share helpers); programs with no dead code keep byte-identical binaries; programs with dead
  code shrink (frozen size/digest tests are updated, with a comment).
- Not in this step: removing unused *parts* of a function, merging identical functions, or any other optimisation.

### 1.2 Everyday features are core (no config)

- `while`, `for`, `break`/`continue`, `match`, `enum` and the type system (today the contracts `while`, `for`,
  `types` in `contracts/` and `match`, `enum` in `erkin-contracts`) are **always on** in every project and every
  layer. A new project needs no `contracts` line.
- **Implementation (main session's call):** the existing Erkin implementations are embedded in the `uncle` binary
  and always applied, in a fixed order that reproduces today's working order (`dbc`-style user contracts that must
  run before `types` still do). They are not rewritten in Rust in this step: the 1000+ tests that pin their
  behaviour stay valid, and a Rust port can come later where compile speed matters. To the user they are core
  features: documented in the core part of `docs/spec.md`, no config, no search path.
- `match` and `enum` become reserved words everywhere (as `while`/`for` already are). Any collision in the corpus is
  renamed.
- Naming a core feature in a `contracts = […]` list or a profile's `contracts [...]` is a diagnostic (new code)
  saying it is part of the core and the entry should be removed — the silence ban forbids ignoring it quietly.
  Every `config.erkin` and profile in both repositories (and `bench/`) is migrated in the same change.
- Contracts remain the extension mechanism for what is **not** common to every project: `dbc`, the memory models
  (`region`, `alloc`), profiles, future domain packages (HTTP, ORM…). `erkin-contracts` keeps `dbc`, `region`,
  `alloc`, the libraries and the profiles; `match.erkin` and `enum.erkin` move into uncle.
- The "unannotated means `word`" rule and `@metal` stay as they are: a program without annotations compiles exactly
  as before, so low-level code is not forced into types.

### 1.3 Selective `use` (user decision, 2026-12-18)

- `use math` keeps working: every `pub` name of `math` is visible; dead-code elimination (§1.1) already puts only
  what is used into the output.
- New form: `use math { sqrt, sin }` — only the listed names are visible from that file. Its purpose is naming
  hygiene (a reader sees where a name comes from; two libraries may export the same name), not output size.
- A listed name that `math` does not export `pub` is a diagnostic naming the library and the name; an empty list
  `{ }` is a diagnostic; using a name of `math` that was not listed is the usual unknown-name diagnostic, with a
  hint that it exists in `math`. Several libraries in one line keep today's comma form: `use io, math { sqrt }`.
- Paths (`use math/decimal`) are not part of this step.

### 1.4 The standard library ships inside `uncle` (user decision, 2026-12-18)

- The libraries of `erkin-contracts/lib` (`io text math fmt_f64 mt19937 decimal mem memmodel buf list map rand time
  args` …) are the Erkin standard library. They are embedded in the `uncle` binary, so `use math` works with no
  copying and no `~/.erkin/lib`.
- Search order for `use name`: the project's own `src/name.erkin` first (a project may shadow a standard library on
  purpose), then the user's `~/.erkin/lib`, then the embedded standard library. The diagnostic for a missing
  library lists all three.
- Dead-code elimination (§1.1) keeps this free: an embedded library costs a program nothing unless it calls into it.
- `erkin-contracts` stays the source of truth (its files are what gets embedded; a build-time check fails if the
  embedded copy and the submodule differ).

### 1.5 Writing types: infer what is not written (user decision, 2026-12-18)

The type system is always on (§1.2), so the rule for code without annotations has to be explicit:

- **Written types are obeyed; missing ones are inferred.**
- **`@metal`** ("I know what I am doing"): annotations are optional; anything unannotated is `word` (raw 64-bit,
  no width rules, no checks) — registers, `raw`, syscalls, bit work and device addresses live here. Annotated
  names are checked.
- **`@sys` and above:** local variables (`let i = 0`) and function results (`fn main()`, results from the
  `return`s) are inferred; parameters and struct fields keep written types (they are the interface). A local
  whose type cannot be decided is a diagnostic suggesting an annotation — never a silent guess. `word` may be
  written explicitly in `@sys` to opt one name out of width checks.
- Deeper inference (generic parameters, closures) belongs to step 5.

### 1.6 Qualified calls: `math.sqrt(x)` (user decision, 2026-12-19)

Python-like: the library's name can prefix any of its names, so a reader sees where a function comes from and two
libraries may export the same name.

- `use math` makes both `sqrt(x)` and `math.sqrt(x)` valid. `use math { sqrt }` makes `sqrt` and `math.sqrt`
  valid and nothing else of `math` (selective `use` stays the naming-hygiene tool) *(main session's call)*.
- `lib.name` works for functions, constants, statics and types the library exports; an unexported or unknown name
  is the existing unknown-name diagnostic with a hint naming the library.
- **Ambiguity:** when two used libraries export the same name, the bare name is a diagnostic naming both libraries
  and suggesting `a.name` / `b.name`; the qualified forms work *(main session's call)*.
- **Collision with field access:** a local, parameter, static or function with the same name as a used library is
  a diagnostic (so `x.y` is never ambiguous between a library and a struct value) *(main session's call)*.
- Qualified names are resolved before contracts and types see the program: the tree they see is the same as for
  the bare name, so generated code is byte-identical to the bare-name form.

### 1.7 Profiles as bundles, part 1 (user decision, 2026-12-19)

A profile may carry more than `contracts` and `forbid`; the official profiles are embedded in `uncle` like the
standard library (lookup: project `src/profiles/`, `~/.erkin/profiles`, install dir, embedded copy last). Inheritance
and fetching an organisation's profiles are part 2, with the package manager.

Keys (user decision, 2026-12-19):

| Key | Meaning |
|---|---|
| `contracts [...]`, `forbid [...]` | as today |
| `target <name>` | default target (`x86_64-linux-elf`, `vm`, later others) |
| `layer <name>` | default layer (`metal`, `sys`, …) |
| `memory <name>` | memory model (`region`, `alloc`; today chosen as a contract) |
| `rules [...]` | rule sets; the key exists now and accepts only an empty list — a non-empty list is a diagnostic until the safety-critical track defines rule sets |

`args` is not a profile key yet. Any other key stays E0075.

**Precedence:** `config.erkin` overrides the profile for `target`, `layer` and `memory`; `with` overrides both (as
today). `contracts` keep today's merge (profile first, then config). **`forbid` cannot be overridden:** a config or
`with` setting that brings in something the profile forbids is E0074, so an organisation's rules cannot be bypassed.

### 1.8 Official optional contracts embedded too (main session's call, 2026-12-19, open to review)

Found while verifying Task 6: with the profiles embedded but not the contracts they name, `profile = aerospace`
still fails on a fresh machine (`contract not found: dbc`). So the official optional contracts of
`erkin-contracts/contracts` (`dbc`, `region`, `alloc`) are embedded the same way as the standard library and the
profiles, searched last (after project `src/contracts/`, `~/.erkin/contracts`, the install dir). They stay
optional: a contract runs only when a project, profile or `memory` key names it, so embedding costs nothing.

## 2. Acceptance

- `use math` + one `sqrt`: the binary is under 1 KB; a function reachable only through `&f` is kept; an unused
  function, static and string are absent (checked by bytes, not by trust).
- A project with an empty `contracts` list (or none) uses `while`, `for`, `match`, `enum` and typed code; listing
  one of them is the new diagnostic.
- `use math { sqrt }` makes `sqrt` visible and `sin` an unknown name (with the hint); a listed name `math` does
  not export is the new diagnostic.
- A fresh project with only `use math` and no library files anywhere compiles and runs; a project file named
  `math.erkin` in `src/` shadows the embedded one.
- Every existing test, book port and the bench pass after the config migration; stdout of every book port is
  unchanged; existing binaries are identical except where dead code was removed.

## 3. Left to the builder

The reachability algorithm and where it lives (IR level is expected); how the embedded contracts are stored
(`include_str!` is expected); the exact fixed order and how user contracts are placed relative to it; the
diagnostic's code number (next free) and wording.
