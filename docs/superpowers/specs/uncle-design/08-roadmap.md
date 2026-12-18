# Erkin and uncle — design: §8 Roadmap · §9 Test strategy · §10 Left to the founder

> A section of the approved design document. Index: [README.md](README.md)

## 8. Roadmap

> 2026-12-12 (user decision): a new M5 was added to prepare for Thomas; optimisation moved to M6, arm64 to M7.
> 2026-12-12 (user decision, after M5): a capability ladder replaces M6/M7 (§8.1).
> 2026-12-12 (user decision, after B1): step 1.5 "syntax conveniences" was added; basic spellings (character literal, multi-line list, `const`) are in the core.

Each stage's completion criterion is verified **by running it**.

| Stage | Scope | Counts as done if |
|---|---|---|
| **M0 — Skeleton** | Workspace, `uncle help`, `uncle new`, test infrastructure, git | `uncle new hello` produces a valid project directory; `cargo test` is green |
| **M1 — Hello world** | Lexer/parser (a subset of the core), `fn main`, `return`, string literal, `syscall`, x86-64 encoder, W^X-separated ELF64; `uncle compile/run/test` | The hello world in §5 compiles, runs, and gives the right output and exit code; encoder tests derive their bytes from the Intel manual |
| **M2 — Core complete** | The whole table in §5, diagnostics (line/column), `uncle check` | Fibonacci, factorial and `cat` are written in the core and pass their tests; every rejection gives a diagnostic by name |
| **M3 — Contract engine** | Meta-VM, meta API, generic form parsing, `config.contracts`, contract search | `while` and `for` are written as contracts and work; if missing from config they are rejected by name; an unused contract adds no bytes to the binary |
| **M4 — Types as a contract** | Type annotation hook; `u8…u64`, `i8…i64`, `struct`, array contracts | A typed program lowers to the untyped core; a type error is rejected with the contract's diagnostic |
| **M5 — Thomas preparation** | Multi-file projects (`use`, `pub`), `static` with an initial value ([m5-thomas-preparation.md](../m5-thomas-preparation.md)) | A three-file project and SHA-256 split across three files work; visibility errors are rejected with the file path |
| **M6 → separate track** | Optimisation + profiles (IR→IR hook, `constfold`, `strength`) | Opened when performance projects (the books' "measure-and-speed-up" family) ask for it |
| **M7 → Step 7** | arm64 (QEMU); the decision to open the target to contracts | By Step 7's acceptance tests |

### 8.1 The capability ladder (after M5)

> 2026-12-12 (user decision): after M5, Erkin grows by writing the mini projects and capstones in
> the user's Turkish series of books on programming languages (`/projects/books/programlama-dilleri`).
> Input: [inventory-book-projects.md](../inventory-book-projects.md). The products (Thomas, scbot,
> Ekmekçi, ERP …) are not urgent; they are a showcase of "this language can do this" and a way to
> see market needs, and come in at a suitable step.

**Principles**
- **The core stays clean** (user, 2026-12-13): only needs common to every kind of project go into the core; the rest (e.g. HTTP) is a contract.
- **The core stays primitive.** A new capability is first sought as a contract or as a `use`-able
  file written in Erkin. Touching the core (syntax, IR, encoder) happens only if it is shown that a
  contract cannot do it, and with the user's approval.
- **Every step closes with a capstone.** Acceptance test: the Erkin version of the book projects
  gives the same output as the frozen output produced once from the reference code.
- **Correctness by an external measure:** reference outputs, the Intel manual, independent
  implementations. A self-hosting fixed point alone does not count as proof of correctness.
- **Big language decisions are asked when their turn comes**, in a separate design round, with options.
- Language-specific projects (ownership, Makefile, gas …) are skipped.

**Order of work (user decision 2026-12-19): the assembly throne first, then C's.** Erkin must do everything
assembly can, in humane code, and beat it in speed; then the same for C. Steps run in this order, not in number
order: 4.5 task 3 → 4 book ports (task 5) and profile bundles part 1 → 4.6 → 4.7 → 4.9 → 4.8 → 5 → 6 → 7. The assembly throne is complete when
every *Machine level* row of `docs/universality.md` is ✅ for Erkin and the 4.6 bench target is met.

| Step | Added to Erkin | Acceptance (from the books) | Decision | Showcase |
|---|---|---|---|---|
| **0 — Safety net** ✅ ([b0-safety-net.md](../b0-safety-net.md), `2fa12ee`) | Running the user's program in the meta-VM (memory access checked, system calls emulated); machine code ↔ VM output comparison; a layout for comparing book outputs | Every existing e2e program gives the same result on both paths; an out-of-bounds access is diagnosed by name | Small | — |
| **1 — Today + a small library** ✅ ([b1-today-and-library.md](../b1-today-and-library.md), `a9d77e0`) | Shared helpers written in Erkin (number↔text, line reading, random, time); sharing a library between projects | The inventory's `TODAY` list (21) + **CHIP-8** | Where the library lives | scbot backtest core |
| **1.5 — Syntax conveniences** ✅ ([b15-syntax-conveniences.md](../b15-syntax-conveniences.md), `33957cc`) | Core: character literal, multi-line list, `const`; contracts: `break`/`continue`, `match`, `enum` | CHIP-8 + `ada_calc` + `c_counter` rewritten, outputs identical | User decision: basic spellings in the core | — |
| **2 — Memory and data structures** ✅ ([b2-memory-and-data-structures.md](../b2-memory-and-data-structures.md), `16d13ee`; the memory model is chosen by profile, default `region`) | Allocator, dynamic string, growable list, dictionary | Word counters, vector, log analysis, ADTs | **Big:** the freeing model | Thomas (the Rust version as yardstick) |
| **3 — Identity** ✅ ([b3-identity.md](../b3-identity.md), `0422e9f`) | Function pointers / indirect calls; pre/postconditions and invariants by contract | Ada design-by-contract projects + **raykilit** | Medium | — |
| **4 — Decimals** ✅ (`cd02592`, [b4-decimals.md](../b4-decimals.md); then step 4.5 [b45-core-consolidation.md](../b45-core-consolidation.md)) | `f64`, or fixed point by contract | the **guidance computer** + **mikrograd** | **Big** | The SLM track |
| **4.6 — Lean code generation** ([b46-lean-codegen.md](../b46-lean-codegen.md); user decision 2026-12-18) | Top of the bench **without** an optimiser: expression values in registers, immediate operands, branching on flags, shorter encodings — rewrites of one expression or statement at a time | `bench/run.sh` `MODE=O0`: fastest row in fib and sieve, hand-written asm included; `MODE=O2` not worse; sizes not larger | Medium | step 4.8 (optimiser builds on it) |
| **4.7 — Machine words** (user decisions 2026-12-18/19) | A `cpu` package of named, checked machine instructions that C cannot express portably: `adc`/`sbb` carry chains, `mul128`, `rdtsc`, `cpuid`, `rdrand`, `popcnt`/`lzcnt`, AES-NI, SIMD (SSE/AVX vectors), atomics and memory fences, stack/call-frame control (context switch); each with a bit-identical `vm` meaning (replaces blind `raw` bytes). Privileged instructions come in step 4.9 | `decimal` multiply on `mul128`, a `u256` add/mul prototype, `rdtsc` in the bench | Medium | `u256` and blockchain (step 5) |
| **4.8 — Speed and debugging** (user decisions 2026-12-18) | Optimiser (register allocation, constant folding, fewer stack moves; every rewrite rule readable as a profile rule) so Erkin leads the bench in speed as it does in size; DWARF debug info so gdb stops on Erkin source lines and shows variables by name | `bench/` against C/Rust/asm/Zig; a book port debugged in gdb | Big | MukanMarket-size programs |
| **4.9 — Bare metal x86-64** (user decision 2026-12-19, pulled forward from step 7) | Privileged instructions (`in`/`out`, `cli`/`sti`, `hlt`, `lgdt`/`lidt`, `mov cr*`, `iretq`, `wrmsr`), interrupt handlers, a freestanding target that boots without an OS (no syscalls) | A **mini kernel written only in Erkin**: boots in QEMU, writes to the screen, reads the keyboard, handles a timer interrupt | Big | the assembly throne complete; first brick of "an OS kernel in Erkin" |
| **5 — Writing a language** | Generics (template instantiation by contract), rich text processing; `decimal` with a chosen scale and range (up to `u256`) for blockchain amounts | **minicw** | Big | Self-hosting rehearsal |
| **6 — Concurrency and networking** | Threads, sockets, HTTP | Worker pool + **goping** | Big | Ekmekçi |
| **7 — Targets** | arm64 (the old M7), RISC-V (bare metal x86-64 moved to step 4.9), 16-bit last | ARM/RISC-V projects + kernel capstones | Medium | — |
| **Profiles as shareable bundles** (user decision 2026-12-19) | One line, `profile = <name>`, instead of hand-written config. **Part 1 (small, before 4.6):** a profile may also carry `target`, `layer`, the memory model, rule sets and (later) optimisation rules and default args — the exact keys are decided in the part's design round; the official profiles (`web`, `aerospace`) are embedded in `uncle` like the standard library. **Part 2 (with the package manager):** inheritance (`profile ps4 extends console { … }`: shared rules once, platforms add only the difference) and fetching an organisation's profiles from a git repository or URL with one command | A company keeps its own profiles (e.g. `console`, `ps4`, `win11`) in one repository and every project uses them with one line; `profile = aerospace` works with no install | Medium | platform profiles need their targets (Windows PE is listed under *Later*; console SDK targets come as contracts from licensed companies) |
| **Safety-critical track** (user decision 2026-12-19) | Profiles that enforce coding standards at compile time — the Erkin counterparts of MISRA C, CERT C, JSF AV C++ and NASA's Power of 10 (no recursion, bounded loops, no heap after start-up, no implicit conversions…), each rule diagnosed by name, exit 2; **MC/DC coverage** reported by `uncle test` on the `vm` target; **traceability** (requirement ids on contracts, e.g. `pre(REQ-42)`, and a requirement → code → test report); a tool-qualification kit for `uncle` (DO-330: zero dependencies, one binary, reproducible builds); last, a **proof contract** that proves contracts for every input (DO-333, the SPARK level) | DO-178C (avionics), ISO 26262 (automotive), IEC 62304 (medical), EN 50128 (rail), IEC 61508 (industry) — a certified project, not a certified language | Big | order: rule profiles + MC/DC after step 5; traceability next; proof contract after the C throne. Takes Ada/SPARK's throne (rival #12) |
| Separate tracks | Optimisation (the old M6) — **measured with a benchmark suite** (user, 2026-12-13: small programs in Erkin vs assembly vs C vs Rust vs Zig; binary size and speed), C ABI, EVM | When a project asks for it | When its turn comes | — |
| Later | `class`/`interface` contracts, `uncle doc`, `@script` interpretation, `.e`, Windows/PE, **self-hosting** (criterion: the compiler that compiles itself compiles every test and book project to the same binary) | — | — | — |

## 9. Test strategy

- **Encoder:** a byte-level unit test for every instruction; the expected bytes are
  derived from the manual, not from the output (otherwise the test is a tautology).
- **End to end:** the Erkin programs under `tests/` are compiled and run, and stdout
  and the exit code are compared with what is expected. The same suite is also
  `uncle test`'s first customer.
- **Diagnostics:** for every rejection, a test "this program must be rejected with
  this code".
- **Contracts (M3+):** a contract's output (the lowered core AST) can be printed as
  text and compared with a golden file.

## 10. Left to the founder

- The module layout inside crates, the details of the AST/IR data structures.
- The lexer's Unicode policy (identifiers ASCII, strings UTF-8 — proposed).
- ELF details (segment alignment, start address) — subject to W^X.
- The meta-VM's internal design (tree-walking or an IR interpreter); the only thing
  visible from outside is the meta API.
- The exact wording of diagnostic texts.
