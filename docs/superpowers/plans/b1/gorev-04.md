### Görev 4: Kitap portları — assembly kitapları (8 proje)

**Tasarım:** §4 · **Sözleşme:** 00-ortak

**Projeler** (envanter "`BUGUN` ile yapılabilecekler" madde numarası):

| # | Proje | Dizin |
|---|---|---|
| 2 | İki satır + çıkış kodu (x86 `mini-proje-selam`) | `tests/kitap/x86_selam` |
| 3 | libc'siz `cat` (x86 `mini-proje-cat`) | `tests/kitap/x86_cat` |
| 4 | FizzBuzz (x86 `fizzbuzz`, 1–15; ARM/RISC-V 1–20 ayrı örnek olarak `args` ile) | `tests/kitap/x86_fizzbuzz` |
| 5 | Dizi toplama/kopyalama (x86 `dizi-topla`) | `tests/kitap/x86_dizi_topla` |
| 7 | popcount + taban çevirme (x86 `bit-taban`) | `tests/kitap/x86_bit_taban` |
| 9 | Elle `strlen`/`strcpy`/`memcmp`/`memcpy` (x86 `strlib`) | `tests/kitap/x86_strlib` (kütüphane kullanmadan, elle) |
| 19 | Bayt düzeni dökümü (x86 `bayt-duzeni`) | `tests/kitap/x86_bayt_duzeni` |
| 21 | Crackme (x86 `crackme`, yazma kısmı) | `tests/kitap/x86_crackme` |

**Kurallar:** Görev 3'ün kurallarıyla aynı. Başvuru çıktıları NASM/`as` + `ld` ile derlenip çalıştırılarak (x86) ya da QEMU ile (ARM/RISC-V çeşitleri) üretilir; makinede `nasm`, `as`, `qemu-aarch64`, `qemu-riscv64` var. Başvurunun kendisi `raw`/assembly ise port Erkin'in çekirdeğiyle (`syscall`, `load`/`store`, bit işleçleri) aynı davranışı yazar; `raw` kullanılmaz (VM'de çalışmaz).

- [ ] **Adım 1:** Başvuru çıktılarını üret ve dondur; koşucunun kırmızı olduğunu gör.
- [ ] **Adım 2:** Portları yaz; her örnek iki hedefte yeşil.
- [ ] **Adım 3:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 4: Commit** ("B1 Görev 4: assembly kitap projelerinin Erkin sürümleri").
