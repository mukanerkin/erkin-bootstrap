# Universality matrix — can Erkin do what other languages do?

Goal (user, 2026-12-18): nothing that mainstream languages can do should be impossible in Erkin — reached through
the core or through contracts/libraries, and written with Python-like ease, not in a robotic assembly style.

Vision (user, 2026-12-19): every language holds its own throne — each one focuses on some things and neglects
others. Erkin answers every demand of technology without trouble, so it takes each of those thrones and sits on
all of them. Every language is a rival, the ones we use as references included. This matrix (what is possible)
and `bench/` (how fast, how small, how little memory, with and without optimisation) are how the claim is
measured.

Legend: ✅ natively / in the standard toolchain · 🟡 partly, through an extension, an external library or an unsafe
escape hatch · ❌ no. "Erkin path" says how Erkin gets there: **core**, **contract**, **library** (`erkin-contracts`),
and the roadmap step (`docs/superpowers/specs/uncle-design/08-roadmap.md`). State as of 2026-12-18 (main `0bb74e0`).

## Machine level

The assembly throne (user, 2026-12-19: first goal): every row of this table ✅ for Erkin, plus the step 4.6
bench target (fastest row without an optimiser, hand-written assembly included).

| Capability | asm | C | C++ | Rust | Zig | Go | Python | Erkin | Erkin path |
|---|---|---|---|---|---|---|---|---|---|
| System calls without libc | ✅ | 🟡 | 🟡 | 🟡 | ✅ | 🟡 | 🟡 | ✅ | core `syscall` |
| Inline machine code | ✅ | 🟡 | 🟡 | ✅ | ✅ | 🟡 | ❌ | 🟡 | `raw` bytes today → named words, step 4.7 |
| Carry chains, 128-bit multiply | ✅ | 🟡 | 🟡 | ✅ | ✅ | ✅ | ✅ | ❌ | `cpu` package, step 4.7 |
| CPU-specific instructions (rdtsc, cpuid, popcnt, AES) | ✅ | 🟡 | 🟡 | 🟡 | ✅ | 🟡 | ❌ | 🟡 | `cpu` package, step 4.7 |
| SIMD / vectors | ✅ | 🟡 | 🟡 | 🟡 | ✅ | 🟡 | 🟡 | ❌ | `cpu` package, step 4.7 |
| Atomics and memory ordering | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ❌ | `cpu` package, step 4.7 (threads use it in step 6) |
| Bare metal: kernels, bootloaders, privileged instructions | ✅ | ✅ | 🟡 | ✅ | ✅ | 🟡 | ❌ | ❌ | step 4.9 (bare-metal x86-64; ARM/RISC-V in step 7) |
| Smallest binaries, no runtime | ✅ | 🟡 | 🟡 | 🟡 | ✅ | ❌ | ❌ | ✅ | core (compact ELF, dead-code elimination) |

## Memory and safety

| Capability | asm | C | C++ | Rust | Zig | Go | Python | Erkin | Erkin path |
|---|---|---|---|---|---|---|---|---|---|
| Manual memory management | ✅ | ✅ | ✅ | 🟡 | ✅ | 🟡 | ❌ | ✅ | contract `alloc` |
| Automatic memory (GC, ownership or RAII) | ❌ | ❌ | 🟡 | ✅ | ❌ | ✅ | ✅ | 🟡 | `region` today; ownership or RC as a contract/profile, after step 5 |
| Memory-safety guarantees | ❌ | ❌ | 🟡 | ✅ | 🟡 | ✅ | ✅ | 🟡 | checked `vm` target today; checked native code as a profile, after step 4.8 |
| Checked sandbox execution | ❌ | ❌ | ❌ | 🟡 | 🟡 | ❌ | 🟡 | ✅ | core `target = vm` |
| Design by contract (pre/post/invariant) | ❌ | 🟡 | 🟡 | 🟡 | 🟡 | ❌ | 🟡 | ✅ | contract `dbc` |
| Coding-standard enforcement (MISRA-style rules) | ❌ | 🟡 | 🟡 | 🟡 | ❌ | 🟡 | 🟡 | 🟡 | profiles (`aerospace` forbids the heap today); rule profiles, safety-critical track |
| Certification support (MC/DC, traceability, DO-178C/ISO 26262) | ❌ | 🟡 | 🟡 | 🟡 | ❌ | ❌ | ❌ | ❌ | safety-critical track |
| Formal proof of correctness | ❌ | 🟡 | 🟡 | 🟡 | ❌ | ❌ | ❌ | ❌ | proof contract, safety-critical track (after the C throne) |

## Language

| Capability | asm | C | C++ | Rust | Zig | Go | Python | Erkin | Erkin path |
|---|---|---|---|---|---|---|---|---|---|
| Static types | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | core (step 4.5) |
| Type inference | ❌ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | core: `let x = e` today; wider with step 5 |
| 64-bit floats | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | core (step 4) |
| 32-bit floats | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ❌ | core `f32`, small addition when needed |
| Big integers (arbitrary / u256) | ❌ | 🟡 | 🟡 | 🟡 | ✅ | ✅ | ✅ | ❌ | library on the `cpu` package, step 5 |
| Exact decimals | ❌ | 🟡 | 🟡 | 🟡 | 🟡 | 🟡 | ✅ | ✅ | library `decimal`; any scale/width in step 5 |
| Unicode text | ❌ | 🟡 | 🟡 | ✅ | 🟡 | ✅ | ✅ | 🟡 | bytes + `text` today; UTF-8 library, step 5 |
| Generics | ❌ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | step 5 |
| Closures / lambdas | ❌ | ❌ | ✅ | ✅ | 🟡 | ✅ | ✅ | 🟡 | function pointers today; closures in step 5 |
| Classes, interfaces, traits | ❌ | 🟡 | ✅ | ✅ | 🟡 | ✅ | ✅ | ❌ | contract `class`/`interface`, step 5 |
| Operator overloading | ❌ | ❌ | ✅ | ✅ | ❌ | ❌ | ✅ | ❌ | step 5 |
| Pattern matching, tagged unions | ❌ | 🟡 | 🟡 | ✅ | ✅ | 🟡 | ✅ | 🟡 | `match`/`enum` on integers today; tagged unions in step 5 |
| Error handling (exceptions / Result) | ❌ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | return codes today; a `Result`-style contract, step 5 |
| Compile-time code / metaprogramming | 🟡 | 🟡 | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ | core contracts (Erkin code at compile time) |
| Reflection / introspection | ❌ | ❌ | 🟡 | 🟡 | ✅ | ✅ | ✅ | 🟡 | contracts see the program at compile time; runtime reflection not planned |
| Runtime eval / REPL | ❌ | ❌ | ❌ | ❌ | ❌ | ❌ | ✅ | ❌ | possible through the meta-VM; not planned yet |
| Modules and a package manager | ❌ | 🟡 | 🟡 | ✅ | ✅ | ✅ | ✅ | 🟡 | `use`, selective `use` (4.5); embedded stdlib (4.5); package manager later |
| Built-in testing | ❌ | ❌ | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | core `uncle test` |
| Easy, readable syntax | ❌ | 🟡 | 🟡 | 🟡 | 🟡 | ✅ | ✅ | 🟡 | ongoing: everyday features in the core (4.5), operators and generics (5) |

## Systems and tooling

| Capability | asm | C | C++ | Rust | Zig | Go | Python | Erkin | Erkin path |
|---|---|---|---|---|---|---|---|---|---|
| Files and directories | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | library `io` (files); directories when a project needs them |
| Threads | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ❌ | step 6 |
| Lightweight tasks (goroutines / async) | ❌ | ❌ | 🟡 | ✅ | 🟡 | ✅ | ✅ | ❌ | step 6 |
| Sockets and HTTP | 🟡 | 🟡 | 🟡 | 🟡 | ✅ | ✅ | ✅ | ❌ | step 6 (HTTP as a contract) |
| Calling C libraries (FFI) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | optional contract, later (the core stays libc-free) |
| Other CPUs and OSes (ARM, RISC-V…) | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | step 7 |
| WebAssembly | ❌ | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ❌ | a target after step 7 |
| GPU programming | 🟡 | 🟡 | ✅ | 🟡 | 🟡 | ❌ | 🟡 | ❌ | far future (SLM track) |
| Optimiser | — | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ❌ | step 4.8 |
| Debugger support (DWARF) | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ❌ | step 4.8 |

## Rival list (user, 2026-12-19)

Like a racing game's blacklist: from the bottom (#15, the first race) to the top (#1). Each rival holds a throne;
it falls when that rival's rows above are ✅ for Erkin. The order follows the roadmap's work order
(`docs/superpowers/specs/uncle-design/08-roadmap.md`): assembly first, then C.

| # | Rival | Its throne | Erkin today (2026-12-19) | Steps that take it |
|---:|---|---|---|---|
| 15 | Assembly | raw control; smallest and fastest code | size and memory taken; speed and instructions left | 4.6, 4.7, 4.9 |
| 14 | C | runs everywhere; operating systems are written in it | libc-free already; no optimiser, debugger support or other targets | 4.8, 7, FFI contract |
| 13 | Zig | compile-time code; easy cross-compilation | compile-time code via contracts ✅; no cross-compilation | 7 |
| 12 | Ada/SPARK | flight and safety-critical software; provable correctness | design by contract and the aerospace profile; no rule profiles, MC/DC or formal proof | safety-critical track |
| 11 | Fortran | scientific computing, supercomputers | `f64`; no SIMD, `f32` or multi-dimensional arrays | 4.7, 5 |
| 10 | Solidity | smart contracts, Ethereum | `decimal`; no `u256`, no EVM target | 5, EVM target |
| 9 | Go | simple concurrency, servers | none yet | 6 |
| 8 | C++ | game engines, zero-cost abstractions | no generics, classes or operator overloading | 5 |
| 7 | Rust | memory safety without a garbage collector | safe in the `vm` target; no ownership checking in native code | ownership contract |
| 6 | Erlang/Elixir | systems that never go down; hot code reload | none yet (MukanMarket's hot reload belongs here) | 6 and later |
| 5 | Java/C# | enterprise software, reflection, huge ecosystems | reflection at compile time only | 5 and later |
| 4 | Swift/Kotlin | mobile apps | no ARM target, no UI | 7 and later |
| 3 | JavaScript/TypeScript | the web and the browser | no WebAssembly target | after 7 |
| 2 | CUDA | GPUs, AI training | none yet | far future (SLM track) |
| 1 | Python | ease; `eval`/REPL; the AI and data world | easy syntax under way; no `eval`/REPL | 4.5, 5, a REPL on the meta-VM |
