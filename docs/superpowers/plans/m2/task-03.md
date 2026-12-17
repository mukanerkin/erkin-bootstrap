### Task 3: Encoder additions and the ELF BSS segment

**Files:** `crates/erkin_x86_64/src/encode.rs`, `crates/erkin_x86_64/src/elf.rs`. **Do not touch `codegen.rs`.** Task 6 is working there; only if the `write_elf` / `layout` call needs to match the new signature is a single line changed.

**Interfaces — `Asm` methods added to `encode.rs`.** The expected bytes are derived from the Intel SDM and written out explicitly in the tests:

| Method | Instruction | Bytes |
|---|---|---|
| `add_rr(Rax, Rcx)` | `add rax, rcx` | `48 01 C8` |
| `sub_rr(Rax, Rcx)` | `sub rax, rcx` | `48 29 C8` |
| `imul_rr(Rax, Rcx)` | `imul rax, rcx` | `48 0F AF C1` |
| `and_rr` · `or_rr` · `xor_rr` (Rax, Rcx) | | `48 21 C8` · `48 09 C8` · `48 31 C8` |
| `shl_cl(Rax)` · `shr_cl(Rax)` · `sar_cl(Rax)` | `shl/shr/sar rax, cl` | `48 D3 E0` · `48 D3 E8` · `48 D3 F8` |
| `shl_imm8(Rcx, 3)` | `shl rcx, 3` | `48 C1 E1 03` |
| `neg(Rax)` · `not(Rax)` | | `48 F7 D8` · `48 F7 D0` |
| `cmp_rr(Rax, Rcx)` | `cmp rax, rcx` | `48 39 C8` |
| `setcc(Cond)` | `setCC al` | `0F 9x C0`. `Cond`: `E`=94, `Ne`=95, `B`=92, `Be`=96, `A`=97, `Ae`=93, `L`=9C, `Le`=9E |
| `movzx_eax_al()` | `movzx eax, al` | `0F B6 C0` |
| `xor_edx_edx()` | `xor edx, edx` | `31 D2` |
| `cqo()` | | `48 99` |
| `div(Rcx)` · `idiv(Rcx)` | | `48 F7 F1` · `48 F7 F9` |
| `test_rr(Rax, Rax)` | | `48 85 C0` |
| `jmp_rel32() -> usize` | `jmp rel32` | `E9 00 00 00 00`; returns the disp offset |
| `jz_rel32() -> usize` | `jz rel32` | `0F 84 00 00 00 00`; returns the disp offset |
| `load_rax(W8)` / `W16` / `W32` / `W64` | `movzx rax, byte [rax]` · `movzx rax, word [rax]` · `mov eax, [rax]` · `mov rax, [rax]` | `48 0F B6 00` · `48 0F B7 00` · `8B 00` · `48 8B 00` |
| `store_rax_rcx(W8)` / `W16` / `W32` / `W64` | `mov [rax], cl` / `cx` / `ecx` / `rcx` | `88 08` · `66 89 08` · `89 08` · `48 89 08` |
| `lea_rbp(Rax, d)` | `lea rax, [rbp+d32]` | `48 8D 85 +d(4)` |
| `mov_load_disp8(Rax, Rax, 8)` | `mov rax, [rax+8]` | `48 8B 40 08` |
| `mov_store_mem(Rcx, Rax)` | `mov [rcx], rax` | `48 89 01` |

- `Width` is not copied here. Use `erkin_core::ir::Width`; `erkin_x86_64` already depends on `erkin_core`. If Task 2 has not been merged yet, define the same type temporarily in `encode.rs` and say so in your report. The PM reduces it to a single definition when merging.
- `pub enum Cond { E, Ne, B, Be, A, Ae, L, Le }`
- `mov_rr(Rax, Rsp)` (`48 89 E0`) and `lea_rip(Rcx)` (`48 8D 0D ..`) already exist. If they have no tests, add tests for these two byte sequences.

**Interfaces — change to `elf.rs`:**
- `pub struct Layout { pub text_vaddr: u64, pub rodata_vaddr: u64, pub bss_vaddr: u64 }`
- `pub fn layout(text_len: usize, rodata_len: usize) -> Layout`. BSS is at the next 0x1000 boundary after the end of rodata.
- `pub fn write_elf(text: &[u8], rodata: &[u8], bss_len: u64, entry: u64) -> Vec<u8>`
- Segments:
  - If `bss_len > 0`, a third `PT_LOAD` is added: `PF_R|PF_W` (6), `p_filesz = 0`, `p_memsz = bss_len`.
  - If `bss_len == 0`, there are two segments as in M1, identical byte for byte.
  - `e_phnum` is set accordingly. To keep the header size fixed, **3 slots can always** be reserved for program headers (the text then starts at 0xE8), or the text start can depend on the number of segments. Write in your report which one you chose. Both are correct because the code generator uses `layout().text_vaddr`.

- [ ] **Step 1: Write the failing tests.** One test per row of the encoder table. For ELF:

```rust
#[test] fn no_bss_two_segments()          // write_elf(t, r, 0, e) → e_phnum == 2
#[test] fn bss_third_segment_rw()         // bss_len=64 → e_phnum==3, flags[2]==6, filesz==0, memsz==64, vaddr % 0x1000 == 0
#[test] fn no_segment_is_wx()             // for every segment !(flags&2 != 0 && flags&1 != 0)
#[test] fn bss_writable_runs()            // hand-encoded program: lea rax,[rip→bss] · mov rcx,7 · store_rax_rcx(W64) · load_rax(W64) · mov rdi,rax · mov rax,60 · syscall → exit 7
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** `cargo test -p erkin_x86_64` → PASS. The existing `codegen` tests must pass with the new signature.
- [ ] **Step 5: Commit** ("M2 Task 3: encoder additions and BSS segment").
