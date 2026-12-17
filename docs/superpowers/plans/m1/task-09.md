### Görev 9: IR → makine kodu ve `_start`

**Dosyalar:**
- Oluştur: `crates/erkin_x86_64/src/codegen.rs`
- Değiştir: `crates/erkin_x86_64/src/lib.rs`. `pub fn compile(module: &Module) -> Vec<u8>` (ELF baytları) burada açılır.

**Arayüzler:**
- Tüketir: `erkin_core::ir::*`, `Asm`, `layout`, `write_elf`
- Arka yüzden not: başlıklar 0xB0 bayt; `layout(text_len).text_vaddr` = `BASE + 0xB0`. `_start` metnin başında olduğundan `write_elf`'e `entry` olarak bu değer verilir. Rodata boş olsa da iki segment yazılır.
- Ön yüzden not: parametreli `main` indirmede E0009 ile reddedilir (`_start` argüman geçirmez).
- Üretir: `pub fn compile(module: &erkin_core::ir::Module) -> Vec<u8>`
- **Çağrı biçimi** (tasarım §5, mühendis önerisi):
  - Argümanlar soldan sağa değerlendirilip push edilir. Çağıran, dönüşten sonra `add rsp, 8*n` ile temizler.
  - Dönüş değeri `rax`'tadır.
  - Parametre `i` (0 tabanlı, n parametre): `[rbp + 16 + 8*(n-1-i)]`.
  - Yerel `j`: `[rbp - 8*(j+1)]`.
  - Çerçeve boyutu `8*locals`, 16'ya yuvarlanır. Sıfırsa `sub` yayılmaz.
- **Yığın modeli:** her `Push*` sonucu `rax`'a koyup `push rax` yapar. `Return` = `pop rax; leave; ret`.
- **Syscall:**
  - k argüman için `pop` sırası: önce `a(k-1)`, …, `a0`, en son `nr → rax`.
  - Argüman yazmaçları sırayla `rdi, rsi, rdx, r10, r8, r9`.
  - Sonra `syscall; push rax`.
- **Dizeler:**
  - Rodata'ya sırayla, her biri NUL ile biterek yazılır.
  - `PushStr` = `lea rax,[rip+d]`. `d`, iki geçişle yamalanır: önce metin, sonra adresler.
- **`_start`** metnin başındadır ve tam olarak şudur:

  ```
  call main
  mov rdi, rax
  mov rax, 60
  syscall
  ```

  Baytları: `E8 rel32` · `48 89 C7` · `48 B8 3C 00 00 00 00 00 00 00` · `0F 05`. `argc`/`argv` saklama M2'ye kalır.

- [ ] **Adım 1: Testleri yaz.** Gerçek çalıştırmalı uçtan uca testlerdir. Kaynaktan `erkin_syntax::parse` → `erkin_core::lower` → `compile` zinciri kurulur. `erkin_syntax`, `erkin_x86_64`'ün `[dev-dependencies]`'ine yol olarak eklenir. Çıktıyı geçici dosyaya yaz, `chmod 755` yap ve çalıştır.

```rust
#[test] fn return_42_cikis_kodu()                // fn main(){return 42} → çıkış 42
#[test] fn merhaba_dunya_stdout()                // tasarım §5 programı → stdout "merhaba, dünya\n", çıkış 0
#[test] fn parametre_sirasi()                    // fn f(a,b){return b} fn main(){return f(3,7)} → 7
#[test] fn yerel_atama()                         // let x = 5 / x = 9 / return x → 9
#[test] fn ic_ice_cagri_yigini_bozmaz()          // fn g(a){return a} fn f(a,b){return g(b)} ve main gövdesi İKİ SATIRDA: `f(1,2)` / `return f(4,5)` → 5 (deyimler satır sonuyla biter; aynı satırda iki deyim E0005)
#[test] fn start_baytlari()                      // ELF'in giriş adresindeki ilk 1 bayt E8, ardından 48 89 C7 48 B8 3C…
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: kod üretici ve _start").
