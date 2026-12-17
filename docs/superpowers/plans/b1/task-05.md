### Görev 5: CHIP-8 capstone

**Tasarım:** §5 · **Sözleşme:** 00-ortak

**Başvuru:** `/projects/books/programlama-dilleri/kitap-04-zig/kod/chip8/` (`src/{cpu,ekran,rom,main}.zig`, README'deki çıktı) ve kitabın `kisim-11-capstone/` bölümleri. Zig kurulu değil: beklenen ekran çıktısı README'den (ve bölüm metninden) alınır, `ornekler/KAYNAK.md`'de yazılır.

**Dizin:** `tests/kitap/zig_chip8/`; dosyalar örneğin `src/zig_chip8.erkin` (giriş), `src/cpu.erkin`, `src/ekran.erkin`, `src/rom.erkin` (dizinli `use` serbest).

**Kurallar:**
- Başvurudaki gibi: 4096 bayt bellek, 16 yazmaç, I, PC, yığın, zamanlayıcılar, 35 opcode, font tablosu (ilk değerli `static`), 64×32 ekran, demo ROM. Gizli bellek ayırma yok (sabit tamponlar).
- Rastgele opcode (`CXNN`) için `lib/rand` kullanılabilir; demo ROM onu kullanmıyorsa belirlenimcilik bozulmaz. Kullanıyorsa sabit tohumla çalışıp başvuruyla ayrışan yer raporda.
- Örnekler: demo ROM'un ekran çıktısı (README'deki gibi, bayt bayt). `uncle test` ile opcode testleri (başvurudaki 5 test ve en az 10 ek opcode: `00E0`, `00EE`, `1NNN`, `2NNN`, `3XNN`, `6XNN`, `7XNN`, `8XY4` taşma bayrağı, `ANNN`, `DXYN` çarpışma bayrağı, `FX33` BCD) — beklenen değerler CHIP-8 belirtiminden elle.
- Dil özelliği gerekirse dur ve sor.

- [ ] **Adım 1:** Beklenen çıktıyı dondur, opcode testlerini yaz; kırmızıyı gör.
- [ ] **Adım 2:** Emülatörü yaz; iki hedefte yeşil.
- [ ] **Adım 3:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 4: Elle doğrulama:** `uncle run tests/kitap/zig_chip8` ve `with target:vm` ekran çıktısı commit mesajında.
- [ ] **Adım 5: Commit** ("B1 Görev 5: CHIP-8 capstone").
