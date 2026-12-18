# Step 4.6 — Lean code generation (top of the bench without an optimiser)

**Status:** design accepted (user decision 2026-12-18), plan to be written when the step starts.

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
