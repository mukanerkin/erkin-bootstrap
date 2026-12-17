### Task 7: x86-64 instruction encoder

**Files:**
- Create: `crates/erkin_x86_64/src/encode.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy)] pub enum Reg { Rax, Rcx, Rdx, Rbx, Rsp, Rbp, Rsi, Rdi, R8, R9, R10, R11 }` (in hardware-number order)
  - `pub struct Asm { pub code: Vec<u8> }` and the methods below. Each emits a single instruction:

| Method | Instruction | Expected bytes (Intel SDM) |
|---|---|---|
| `mov_imm64(Rax, v)` | `mov r64, imm64` | `48 B8 +v(8)` · for R8 `49 B8` |
| `mov_rr(Rdi, Rax)` | `mov rdi, rax` | `48 89 C7` |
| `push(Rax)` / `push(Rbp)` / `push(R8)` | `push r64` | `50` / `55` / `41 50` |
| `pop(Rdi)` / `pop(R10)` | `pop r64` | `5F` / `41 5A` |
| `mov_load_rbp(Rax, d)` | `mov rax, [rbp+d32]` | `48 8B 85 +d(4)` |
| `mov_store_rbp(d, Rax)` | `mov [rbp+d32], rax` | `48 89 85 +d(4)` |
| `lea_rip(Rax) -> usize` | `lea rax, [rip+d32]` | `48 8D 05 00 00 00 00`; returns the offset of the disp32 field |
| `call_rel32() -> usize` | `call rel32` | `E8 00 00 00 00`; returns the disp offset |
| `sub_rsp_imm32(n)` | `sub rsp, imm32` | `48 81 EC +n(4)` |
| `add_rsp_imm32(n)` | `add rsp, imm32` | `48 81 C4 +n(4)` |
| `mov_rr(Rbp, Rsp)` | `mov rbp, rsp` | `48 89 E5` |
| `leave()` · `ret()` · `syscall()` | | `C9` · `C3` · `0F 05` |
| `patch_rel32(at, target)` | disp = target − (at+4) | — |

- [ ] **Step 1: Write the tests.** One test per table row. The expected bytes come from the table, that is from the manual; they are not copied from the encoder's output.

```rust
#[test] fn mov_imm64_rax() { let mut a = Asm::new(); a.mov_imm64(Reg::Rax, 0x1122334455667788); assert_eq!(a.code, [0x48,0xB8,0x88,0x77,0x66,0x55,0x44,0x33,0x22,0x11]); }
#[test] fn pop_r10_rex_b() { /* [0x41,0x5A] */ }
#[test] fn patch_rel32_backward_jump() { /* at=1, target=0 → disp = -5 → FB FF FF FF */ }
// ... the rest of the table
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement (REX.W + REX.B computation, ModRM). **Step 4:** PASS.
- [ ] **Step 5: Commit** ("M1: x86-64 encoder").
