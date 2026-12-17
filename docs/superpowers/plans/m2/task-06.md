### Görev 6: Kod üretici

**Dosyalar:** `crates/erkin_x86_64/src/codegen.rs`. Gerekirse `lib.rs`. Görev 2'nin geçici kolu kaldırılır.

**Arayüzler:**
- Tüketir: Görev 2'nin IR'ı, Görev 3'ün `Asm` metotları ve `layout` / `write_elf`.
- `pub fn compile(module: &Module) -> Vec<u8>` imzası değişmez.

**Kurallar.** M1'in yığın modeli aynen sürer: her değer `push rax` ile yığına konur.

| IR | Yayılan |
|---|---|
| `Bin(op)` | `pop rcx` (b), `pop rax` (a), işlem, `push rax` |
| `Add Sub Mul And Or Xor` | `add/sub/imul/and/or/xor rax, rcx` |
| `Shl Shr Sar` | `shl/shr/sar rax, cl` |
| `Eq Ne Ult Ule Ugt Uge Slt Sle` | `cmp rax, rcx` · `setcc` (E, Ne, B, Be, A, Ae, L, Le) · `movzx eax, al` |
| `Udiv` / `Urem` | `xor edx, edx` · `div rcx` · sonuç `rax` / `rdx`'te (`Urem` için `mov rax, rdx`) |
| `Sdiv` / `Srem` | `cqo` · `idiv rcx` · aynı |
| `Neg` / `Not` | `pop rax` · `neg` / `not` · `push rax` |
| `Load(w)` | `pop rax` · `load_rax(w)` · `push rax` |
| `Store(w)` | `pop rcx` (v) · `pop rax` (adr) · `store_rax_rcx(w)` |
| `AddrLocal(j)` / `AddrParam(i)` | `lea rax, [rbp + M1'deki ofset]` · `push rax` |
| `AddrStatic(s)` | `lea rax, [rip + d]` (bss yaması) · `push rax` |
| `Label(l)` | o fonksiyonun etiket tablosuna `l → mevcut ofset` |
| `Jump(l)` / `JumpIfZero(l)` | `jmp rel32` / `pop rax; test rax, rax; jz rel32`. Fonksiyon sonunda yamalanır |
| `Argc` | `lea rax, [rip + saklanan_rsp]` · `mov rax, [rax]` · `mov rax, [rax]` · `push rax` |
| `Argv` | `pop rcx` · `shl rcx, 3` · `lea rax, [rip + saklanan_rsp]` · `mov rax, [rax]` · `add rax, rcx` · `mov rax, [rax+8]` · `push rax` |
| `Raw(b)` | baytlar olduğu gibi |

- **BSS düzeni:**
  - Static'ler sırayla, her biri 8'e hizalı yerleştirilir.
  - `uses_args` ise en sona 8 baytlık `saklanan_rsp` yuvası eklenir.
  - `bss_len` = toplam. `write_elf`'e verilir.
- **`_start`:**
  - `uses_args` ise başına `mov rax, rsp` · `lea rcx, [rip + saklanan_rsp]` · `mov [rcx], rax` eklenir, sonra M1'deki dört komut gelir.
  - `uses_args` değilse M1'deki `_start` **bayt bayt aynı** kalır.
- **`main` için hizalama:** M1'deki gibi; `_start`'ta ek bir hizalama yok.

- [ ] **Adım 1: Başarısız testleri yaz.** IR elle kurulur, `lower` kullanılmaz; bu görev Görev 4 ile paralel yürüyor. Testler M1'deki `calistir` yardımcısıyla gerçekten çalıştırılır.

```rust
fn tek_main(body: Vec<Inst>, locals: u32, labels: u32) -> Module   // yardımcı
#[test] fn toplama()          // PushInt(2), PushInt(3), Bin(Add), Return → çıkış 5
#[test] fn cikarma_sirasi()   // 10 - 3 → 7  (a ve b sırası)
#[test] fn isaretsiz_kucuk()  // PushInt(u64::MAX) < PushInt(1) → 0
#[test] fn isaretli_kucuk()   // Slt(u64::MAX, 1) → 1
#[test] fn bolme_ve_kalan()   // Udiv(17,5)=3, Urem(17,5)=2, Sdiv(-17,5) → -3 (çıkış 253)
#[test] fn kaydirma_maske()   // Shl(1, 64) → 1
#[test] fn sayac_dongusu()    // Label/JumpIfZero/Jump ile 0'dan 10'a sayan döngü → 10
#[test] fn bss_yaz_oku()      // statics=[8]; Store(W64) 300, sonra Store(W8) 0xFF ilk bayta, Load(W64) → 256+255=511 → çıkış 511&255=255; ve Load(W8) → 255
#[test] fn argc_bir()         // uses_args; Argc → çıkış 1
#[test] fn argv_sifir_ilk_bayt() // Argv(0)'ın ilk baytı '/' ya da '.' değil — Load(W8) sıfırdan farklı → çıkış != 0
#[test] fn raw_nop()          // Raw([0x90]) arada → davranış değişmez
#[test] fn args_yoksa_start_m1_ile_ayni() // start baytları M1 testindeki dizinin aynısı
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** `cargo test -p erkin_x86_64` → PASS.
- [ ] **Adım 5: Commit** ("M2 Görev 6: çekirdeğin tamamı için kod üretimi").
