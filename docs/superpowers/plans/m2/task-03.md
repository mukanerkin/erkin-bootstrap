### Görev 3: Kodlayıcı ekleri ve ELF BSS segmenti

**Dosyalar:** `crates/erkin_x86_64/src/encode.rs`, `crates/erkin_x86_64/src/elf.rs`. **`codegen.rs`'e dokunma.** Görev 6 orada çalışıyor; yalnız `write_elf` / `layout` çağrısını yeni imzaya uydurmak gerekirse tek satır değiştirilir.

**Arayüzler — `encode.rs`'e eklenen `Asm` metotları.** Beklenen baytlar Intel SDM'den türetilmiştir ve testte açıkça yazılır:

| Metot | Komut | Bayt |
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
| `jmp_rel32() -> usize` | `jmp rel32` | `E9 00 00 00 00`; disp ofseti döner |
| `jz_rel32() -> usize` | `jz rel32` | `0F 84 00 00 00 00`; disp ofseti döner |
| `load_rax(W8)` / `W16` / `W32` / `W64` | `movzx rax, byte [rax]` · `movzx rax, word [rax]` · `mov eax, [rax]` · `mov rax, [rax]` | `48 0F B6 00` · `48 0F B7 00` · `8B 00` · `48 8B 00` |
| `store_rax_rcx(W8)` / `W16` / `W32` / `W64` | `mov [rax], cl` / `cx` / `ecx` / `rcx` | `88 08` · `66 89 08` · `89 08` · `48 89 08` |
| `lea_rbp(Rax, d)` | `lea rax, [rbp+d32]` | `48 8D 85 +d(4)` |
| `mov_load_disp8(Rax, Rax, 8)` | `mov rax, [rax+8]` | `48 8B 40 08` |
| `mov_store_mem(Rcx, Rax)` | `mov [rcx], rax` | `48 89 01` |

- `Width` buraya kopyalanmaz. `erkin_core::ir::Width` kullanılır; `erkin_x86_64` zaten `erkin_core`'a bağlı. Görev 2 henüz birleşmemişse aynı tanımı `encode.rs`'te geçici olarak tanımla ve raporunda söyle. PM birleştirirken tek tanıma indirir.
- `pub enum Cond { E, Ne, B, Be, A, Ae, L, Le }`
- `mov_rr(Rax, Rsp)` (`48 89 E0`) ve `lea_rip(Rcx)` (`48 8D 0D ..`) zaten var. Testleri yoksa bu iki bayt dizisi için test eklenir.

**Arayüzler — `elf.rs` değişikliği:**
- `pub struct Layout { pub text_vaddr: u64, pub rodata_vaddr: u64, pub bss_vaddr: u64 }`
- `pub fn layout(text_len: usize, rodata_len: usize) -> Layout`. BSS, rodatanın bittiği yerden sonraki 0x1000 sınırındadır.
- `pub fn write_elf(text: &[u8], rodata: &[u8], bss_len: u64, entry: u64) -> Vec<u8>`
- Segmentler:
  - `bss_len > 0` ise üçüncü bir `PT_LOAD` eklenir: `PF_R|PF_W` (6), `p_filesz = 0`, `p_memsz = bss_len`.
  - `bss_len == 0` ise M1'deki gibi iki segment olur, bayt bayt aynı.
  - `e_phnum` buna göre ayarlanır. Başlık boyutu sabit kalsın diye program başlıkları için **her zaman 3 yuva** ayrılabilir (metin başlangıcı 0xE8 olur), ya da metin başlangıcı segment sayısına göre değişir. Hangisini seçtiğini raporuna yaz. Kod üretici `layout().text_vaddr`'ı kullandığı için ikisi de doğrudur.

- [ ] **Adım 1: Başarısız testleri yaz.** Kodlayıcı tablosunun her satırı için bir test. ELF için:

```rust
#[test] fn bss_yoksa_iki_segment()          // write_elf(t, r, 0, e) → e_phnum == 2
#[test] fn bss_ucuncu_segment_rw()           // bss_len=64 → e_phnum==3, flags[2]==6, filesz==0, memsz==64, vaddr % 0x1000 == 0
#[test] fn hicbir_segment_wx_degil()          // her segmentte !(flags&2 != 0 && flags&1 != 0)
#[test] fn bss_yazilabilir_calisir()         // elle kodlanmış program: lea rax,[rip→bss] · mov rcx,7 · store_rax_rcx(W64) · load_rax(W64) · mov rdi,rax · mov rax,60 · syscall → çıkış 7
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** `cargo test -p erkin_x86_64` → PASS. Var olan `codegen` testleri yeni imzayla geçmeli.
- [ ] **Adım 5: Commit** ("M2 Görev 3: kodlayıcı ekleri ve BSS segmenti").
