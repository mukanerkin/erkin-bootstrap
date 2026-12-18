# Step 4.6 — Lean code generation (top of the bench without an optimiser)

**Status:** design accepted (user decision 2026-12-18); plan in `docs/superpowers/plans/b46/` (written 2026-12-19 while the user was away — the decisions marked *main session's call* are open to review).

## Why

The user's goal is that Erkin leads the benchmark **with and without optimisation**. `bench/` has two modes:
`MODE=O2` (every compiler optimising) and `MODE=O0` (every compiler with optimisation off). Erkin already has
the smallest files and the lowest peak memory in both. In speed it is 1.6× (fib) and 2.1× (sieve) of
`gcc -O0` (`bench/README.md`, uncle `0c6088c`), behind C, C++ -O0 and Go's `-N -l` build.

The gap is not an optimiser's job. Even unoptimised C keeps an expression's intermediate values in registers
and branches on the flags; `uncle` pushes every intermediate value to the stack, reloads every variable from
memory at each use, loads small constants with a 10-byte `movabs`, and turns every comparison into a 0/1 value
before testing it (see *Reading the results* in `bench/README.md`). Step 4.6 makes the **direct translation**
itself lean, so the default output is fast before step 4.8's optimiser exists.

## Goal and measure

- **Target:** in `MODE=O0`, Erkin's median is the fastest row of the table in both `fib` and `sieve` —
  **every** language is a rival, hand-written assembly included (user, 2026-12-18: "all languages are our
  rivals, even the one we use as a reference"). Today's `MODE=O0` medians to beat: fib asm 61.6 ms, C++ -O0
  94.5 ms, Go 95.2 ms (Erkin 183.6 ms); sieve asm 225.8 ms, C -O0 271.7 ms (Erkin 559.5 ms). In `MODE=O2`
  the ratio to C must not get worse.
- Size and peak memory stay the smallest in every row; each bench binary may not grow.
- Every existing program's output stays identical (books, examples, tests); the `vm` target is unaffected.

## What counts as "direct translation" (allowed in 4.6)

Only rewrites that look at one expression or one statement at a time, with no analysis across statements:

1. Intermediate values of one expression in registers (a simple register stack, spilling only when it runs
   out), instead of `push`/`pop` for every operand.
2. Immediate operands: `cmp reg, imm32`, `add reg, imm32`, `mov reg, imm32` where the constant fits.
3. Conditions branch on the flags (`cmp` + `jcc`) when a comparison is used directly by `if`/`while`.
4. Arguments passed in registers inside Erkin-to-Erkin calls, if the calling convention can change without
   touching contracts or `raw` code (otherwise left for 4.8 — decided when the plan is written).
5. Shorter encodings of the same instructions (e.g. `xor eax, eax`, 32-bit forms).

Not in 4.6 (these are step 4.8, the optimiser): keeping variables in registers across statements, inlining,
loop rewrites, constant folding across statements, dead-store removal.

## Constraints

Zero external crates, no `unsafe`, W^X, encoder tests derived from the Intel manual, every claim measured with
`bench/run.sh` in both modes.

## Decisions taken for the plan (main session's call, 2026-12-19, open to review)

- **Operand cache.** The code generator keeps the top values of the IR stack as *pending operands* (an
  immediate, a local or parameter slot, or a scratch register) and writes them to the machine stack only when it
  must. It **flushes** (materialises every pending value onto the machine stack, in order) at every `Label`, `Jump`,
  `Call`, `CallIndirect`, `Syscall`, `Return`, `Raw`, `Argc`/`Argv`, and when it runs out of scratch registers. Flushing
  at labels keeps the machine stack identical at every join point, so the rewrite never looks past one straight run
  of instructions — it stays a direct translation (no cross-statement analysis).
- **Fusion.** A comparison `Bin(Eq|Ne|Ult|…|Sle)` immediately followed by `JumpIfZero` becomes `cmp` + `jcc` with
  the inverse condition (no 0/1 value). Floating comparisons keep today's code in this step.
- **Calls.** Erkin-to-Erkin calls (direct and indirect) pass the first six arguments in `rdi rsi rdx rcx r8 r9`;
  the callee stores them in its own frame at entry, so `&param` keeps working. Arguments past six stay on the stack.
  `raw` code is not allowed to rely on where parameters live (only `tests/b0/raw` uses `raw`, and it does not); the
  spec says so. Syscalls are unchanged.
- **Acceptance per task:** stdout and exit code of every program (books, examples, bench, tests) identical on both
  targets; the `vm` target untouched; every bench binary not larger than before; encoder tests derived from the
  Intel manual for every new encoding. Binaries are no longer byte-identical to the old ones — that is the point of
  the step — so byte-identity tests that pin old digests are updated with a note.
