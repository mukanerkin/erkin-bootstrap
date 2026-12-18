### Task 3: Bench round

**Needs:** Tasks 1–2 · **Files:** `crates/erkin_x86_64/src/codegen.rs` (only rewrites allowed by the design),
`bench/README.md`, `docs/universality.md` (speed rows / rival #15 status).

- [ ] Run `MODE=O0` and `MODE=O2` `bench/run.sh` (RUNS=9). Compare with the step's targets (fastest row in `MODE=O0`
  for `fib` and `sieve`, asm included; `MODE=O2` ratio not worse).
- [ ] Inspect the generated `fib` and `sieve` (`objdump -D -b binary -m i386:x86-64`); fix remaining waste that stays
  inside one straight run of instructions. Anything needing cross-statement analysis is written down for step 4.8,
  not done here.
- [ ] Update `bench/README.md` (both modes, what changed, the generated `fib` before/after) and the matrix.
  If the target is not met, say by how much and why. Shared acceptance. **Commit.**
