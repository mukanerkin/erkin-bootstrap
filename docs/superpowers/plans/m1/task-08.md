### Görev 8: ELF64 yazıcı (W^X)

**Dosyalar:**
- Oluştur: `crates/erkin_x86_64/src/elf.rs`

**Arayüzler:**
- Üretir:
  - `pub const BASE: u64 = 0x400000;`
  - `pub struct Layout { pub text_vaddr: u64, pub rodata_vaddr: u64 }`
  - `pub fn layout(text_len: usize) -> Layout`. Metin, başlıklarla birlikte ilk sayfada başlar. Rodata, metnin bittiği yerden sonraki 0x1000 sınırına hizalanır, hem dosyada hem bellekte.
  - `pub fn write_elf(text: &[u8], rodata: &[u8], entry: u64) -> Vec<u8>`
- Yapı: ELF64, `ET_EXEC`, `EM_X86_64` (0x3E), iki `PT_LOAD`:
  - metin: `PF_R|PF_X` (5)
  - rodata: `PF_R` (4)
  - `p_align` 0x1000
  - section header yok (`e_shnum = 0`)

- [ ] **Adım 1: Testleri yaz.**

```rust
#[test] fn elf_kimligi()       // ilk 4 bayt 7F 45 4C 46, EI_CLASS=2, EI_DATA=1, e_type=2, e_machine=0x3E
#[test] fn iki_segment_wx_yok() // e_phnum=2; bayraklar [5,4]; hiçbir segmentte (flags & 2 != 0 && flags & 1 != 0) yok
#[test] fn rodata_hizali()      // rodata p_offset % 0x1000 == 0 ve p_vaddr - p_offset == BASE
#[test] fn giris_adresi()       // e_entry == verilen entry
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: ELF64 yazıcı, W^X").
