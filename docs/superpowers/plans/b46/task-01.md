### Task 1: Operand cache, immediates, compare+branch fusion

**Design:** *What counts as direct translation* items 1, 2, 3, 5 and *Operand cache* / *Fusion* decisions ·
**Files:** `crates/erkin_x86_64/src/codegen.rs` (an operand stack inside `emit_function`), `crates/erkin_x86_64/src/encode.rs`
(new encodings with Intel-manual tests), byte-identity tests that pin old digests (update with a note).

- [ ] **Encoder tests first** (bytes from the Intel manual, SDM Vol. 2): `mov r32, imm32` (B8+rd), `xor r32, r32`,
  `mov r64, [rbp+disp8/32]` already exists — add `add/sub/and/or/xor/cmp r64, [rbp+disp]`, `add/sub/and/or/xor/cmp r64, imm8/imm32`
  (83 /n ib, 81 /n id), `mov qword [rbp+disp], imm32` (C7 /0), `imul r64, r/m64, imm32` (69 /r), `jcc rel32` for every
  `Cond` (0F 8x), `push imm32` (68) if used.
- [ ] **Behaviour tests** in `crates/erkin_x86_64` or `crates/uncle/tests/b46_codegen.rs`: programs exercising every
  `BinOp` with constant/local/param operands on both sides, nested expressions deeper than the scratch registers,
  values live across `&&`/`||`/`if` joins, `while` with `break`/`continue`, division/remainder by locals, `raw`
  between expressions — stdout identical on native and `vm`. A size test: `fib` and `sieve` bench binaries smaller
  than today (822 / 1139 bytes).
- [ ] Implement: pending operands `Imm | Local | Param | Reg`, flush rules from the design, cmp+`JumpIfZero` fusion,
  shortest correct encodings. No change to the IR or `lower.rs`.
- [ ] Shared acceptance (00-shared). **Commit.**
