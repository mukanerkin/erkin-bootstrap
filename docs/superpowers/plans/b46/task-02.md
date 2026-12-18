### Task 2: Register arguments for Erkin calls

**Design:** *Calls* decision · **Needs:** Task 1 · **Files:** `crates/erkin_x86_64/src/codegen.rs` (call sites, prologue,
`CallIndirect`, `param` offsets), `crates/erkin_x86_64/src/encode.rs` (tests for any new encoding), `docs/spec.md`
(one sentence: `raw` code must not rely on where parameters live).

- [ ] **Tests first:** functions with 0, 1, 6, 7 and 9 parameters (direct and through `&f`), `&param` reads and writes,
  recursion (fib), mutual recursion, a parameter assigned inside the callee, calls nested inside argument lists
  (`f(g(1), h(2, 3))`) — stdout identical on native and `vm`.
- [ ] Implement: first six arguments in `rdi rsi rdx rcx r8 r9` (evaluate all arguments first, then move them into
  the registers, so nested calls cannot clobber them), the rest on the stack as today; the callee stores register
  arguments into frame slots at entry; the caller no longer pops register arguments. Syscalls unchanged.
- [ ] Shared acceptance (00-shared). **Commit.**
