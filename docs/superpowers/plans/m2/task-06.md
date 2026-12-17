### Task 6: Code generator

**Files:** `crates/erkin_x86_64/src/codegen.rs`. `lib.rs` if needed. Task 2's temporary arm is removed.

**Interfaces:**
- Consumes: Task 2's IR, Task 3's `Asm` methods and `layout` / `write_elf`.
- The signature `pub fn compile(module: &Module) -> Vec<u8>` does not change.

**Rules.** M1's stack model carries on as it is: every value is put on the stack with `push rax`.

| IR | Emitted |
|---|---|
| `Bin(op)` | `pop rcx` (b), `pop rax` (a), the operation, `push rax` |
| `Add Sub Mul And Or Xor` | `add/sub/imul/and/or/xor rax, rcx` |
| `Shl Shr Sar` | `shl/shr/sar rax, cl` |
| `Eq Ne Ult Ule Ugt Uge Slt Sle` | `cmp rax, rcx` · `setcc` (E, Ne, B, Be, A, Ae, L, Le) · `movzx eax, al` |
| `Udiv` / `Urem` | `xor edx, edx` · `div rcx` · result in `rax` / `rdx` (`mov rax, rdx` for `Urem`) |
| `Sdiv` / `Srem` | `cqo` · `idiv rcx` · the same |
| `Neg` / `Not` | `pop rax` · `neg` / `not` · `push rax` |
| `Load(w)` | `pop rax` · `load_rax(w)` · `push rax` |
| `Store(w)` | `pop rcx` (v) · `pop rax` (addr) · `store_rax_rcx(w)` |
| `AddrLocal(j)` / `AddrParam(i)` | `lea rax, [rbp + the M1 offset]` · `push rax` |
| `AddrStatic(s)` | `lea rax, [rip + d]` (bss patch) · `push rax` |
| `Label(l)` | `l → current offset` in that function's label table |
| `Jump(l)` / `JumpIfZero(l)` | `jmp rel32` / `pop rax; test rax, rax; jz rel32`. Patched at the end of the function |
| `Argc` | `lea rax, [rip + saved_rsp]` · `mov rax, [rax]` · `mov rax, [rax]` · `push rax` |
| `Argv` | `pop rcx` · `shl rcx, 3` · `lea rax, [rip + saved_rsp]` · `mov rax, [rax]` · `add rax, rcx` · `mov rax, [rax+8]` · `push rax` |
| `Raw(b)` | the bytes as they are |

- **BSS layout:**
  - Statics are placed in order, each aligned to 8.
  - If `uses_args`, an 8-byte `saved_rsp` slot is added at the end.
  - `bss_len` = the total. It is passed to `write_elf`.
- **`_start`:**
  - If `uses_args`, `mov rax, rsp` · `lea rcx, [rip + saved_rsp]` · `mov [rcx], rax` is added at the start, followed by M1's four instructions.
  - If not `uses_args`, M1's `_start` stays **identical byte for byte**.
- **Alignment for `main`:** as in M1; no extra alignment in `_start`.

- [ ] **Step 1: Write the failing tests.** The IR is built by hand, `lower` is not used; this task runs in parallel with Task 4. The tests really run the programs, using M1's `run` helper.

```rust
fn single_main(body: Vec<Inst>, locals: u32, labels: u32) -> Module   // helper
#[test] fn addition()                    // PushInt(2), PushInt(3), Bin(Add), Return → exit 5
#[test] fn subtraction_order()           // 10 - 3 → 7  (order of a and b)
#[test] fn unsigned_less()               // PushInt(u64::MAX) < PushInt(1) → 0
#[test] fn signed_less()                 // Slt(u64::MAX, 1) → 1
#[test] fn division_and_remainder()      // Udiv(17,5)=3, Urem(17,5)=2, Sdiv(-17,5) → -3 (exit 253)
#[test] fn shift_mask()                  // Shl(1, 64) → 1
#[test] fn counter_loop()                // a loop counting from 0 to 10 with Label/JumpIfZero/Jump → 10
#[test] fn bss_write_read()              // statics=[8]; Store(W64) 300, then Store(W8) 0xFF to the first byte, Load(W64) → 256+255=511 → exit 511&255=255; and Load(W8) → 255
#[test] fn argc_one()                    // uses_args; Argc → exit 1
#[test] fn argv_zero_first_byte()        // the first byte of Argv(0) is not '/' or '.' — Load(W8) nonzero → exit != 0
#[test] fn raw_nop()                     // Raw([0x90]) in between → behaviour unchanged
#[test] fn start_same_as_m1_without_args() // start bytes identical to the sequence in the M1 test
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** `cargo test -p erkin_x86_64` → PASS.
- [ ] **Step 5: Commit** ("M2 Task 6: code generation for the whole core").
