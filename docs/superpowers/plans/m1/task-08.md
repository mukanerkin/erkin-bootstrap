### Task 8: ELF64 writer (W^X)

**Files:**
- Create: `crates/erkin_x86_64/src/elf.rs`

**Interfaces:**
- Produces:
  - `pub const BASE: u64 = 0x400000;`
  - `pub struct Layout { pub text_vaddr: u64, pub rodata_vaddr: u64 }`
  - `pub fn layout(text_len: usize) -> Layout`. The text starts on the first page together with the headers. Rodata is aligned to the next 0x1000 boundary after the end of the text, both in the file and in memory.
  - `pub fn write_elf(text: &[u8], rodata: &[u8], entry: u64) -> Vec<u8>`
- Structure: ELF64, `ET_EXEC`, `EM_X86_64` (0x3E), two `PT_LOAD`s:
  - text: `PF_R|PF_X` (5)
  - rodata: `PF_R` (4)
  - `p_align` 0x1000
  - no section headers (`e_shnum = 0`)

- [ ] **Step 1: Write the tests.**

```rust
#[test] fn elf_identity()          // first 4 bytes 7F 45 4C 46, EI_CLASS=2, EI_DATA=1, e_type=2, e_machine=0x3E
#[test] fn two_segments_no_wx()    // e_phnum=2; flags [5,4]; no segment has (flags & 2 != 0 && flags & 1 != 0)
#[test] fn rodata_aligned()        // rodata p_offset % 0x1000 == 0 and p_vaddr - p_offset == BASE
#[test] fn entry_address()         // e_entry == the given entry
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5: Commit** ("M1: ELF64 writer, W^X").
