# Basamak 1 — Bugünkü Erkin, dizinli modüller, küçük kütüphane — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** Dizinli `use` (CI4'teki gibi), uncle ile gelen Erkin kütüphanesi (`lib/`), ve kitap serisinden 21 proje + CHIP-8'in Erkin sürümleri — başvuru çıktısıyla iki hedefte bayt bayt aynı.

**Tasarım (onaylı, tek kaynak):** [b1-bugun-ve-kutuphane.md](../../specs/b1-bugun-ve-kutuphane.md). Proje listesi: [envanter](../../specs/envanter-kitap-projeleri.md) "`BUGUN` ile yapılabilecekler". Dilin bugünkü tanımı `docs/spec.md`.

## Genel Kısıtlar

`CLAUDE.md` aynen geçerli (sıfır dış crate, `unsafe` yok, Türkçe yorum/test/teşhis, teşhis metinleri `diag.rs`'te, W^X, TDD, 5 stres turu, `temp_dir`). Ek olarak:
- **Bayt özdeşliği:** M1–M5 ve Basamak 0 projeleri bayt bayt aynı ikiliyi üretir; Basamak 0 çapraz taraması (`crates/uncle/tests/b0.rs`) yeşil kalır.
- **İki hedef:** her yeni Erkin programı (kütüphane testleri, kitap projeleri, CHIP-8) `x86_64-linux-elf` ve `vm` hedeflerinde aynı sonucu verir.
- **Dil özelliği eklenmez.** Kitap projeleri bugünkü Erkin'le yazılır. Bir port bugünkü Erkin'le yazılamıyorsa (ör. VM'de taklit edilmeyen bir sistem çağrısı) dur ve ana oturuma sor.
- **Başvuru kitap klasörü yalnız okunur:** `/projects/books/programlama-dilleri` altında hiçbir şey değiştirilmez; başvuru kodunu derlemek gerekirse çıktılar scratchpad'e.

**Dizin adları alt çizgilidir** (`c_sayac`, `zig_chip8`): proje adı = giriş dosyası adı ve M5'ten beri tanımlayıcı olmak zorunda (E0063). `uncle new` tanımlayıcı olmayan adı E0032 ile reddeder (Görev 1, ana oturum kararı).

## Paylaşılan arayüzler (sözleşme)

```text
// Dizinli modüller (Görev 1)
use text, third_party/foo/bar          // öğe: tanımlayıcı ('/' tanımlayıcı)*
arama: <proje>/src/<yol>.erkin → $ERKIN_HOME/lib (yoksa ~/.erkin/lib) → $UNCLE_LIB_DIR (yoksa <uncle dizini>/lib)
uncle check: dış modül başına `modül <yol> → <dosya>` satırı

// Kitap örnek düzeni (Görev 1 koşucuyu yazar; Görev 3–5 doldurur)
tests/kitap/<kitap>_<proje>/            // uncle projesi (src/config.erkin, src/<kitap>_<proje>.erkin)
tests/kitap/<…>/ornekler/<ad>.args      // isteğe bağlı: `args:` değeri, ör. input:girdi.txt, repeat:5
tests/kitap/<…>/ornekler/<ad>.girdi     // isteğe bağlı: stdin
tests/kitap/<…>/ornekler/<ad>.cikti     // zorunlu: beklenen stdout (bayt bayt)
tests/kitap/<…>/ornekler/<ad>.kod       // isteğe bağlı: beklenen çıkış kodu (yoksa 0)
tests/kitap/<…>/ornekler/KAYNAK.md      // her .cikti'nin kaynağı: başvuru yolu + komut ya da kitap metni yeri
crates/uncle/tests/kitap.rs             // her örneği iki hedefte `uncle run` ile koşturur (UNCLE_LIB_DIR=<kök>/lib, UNCLE_CONTRACTS_DIR=<kök>/contracts)
```

```erkin
// lib/ (Görev 2) — hepsi @sys, contracts = [types, while, for] ister
// text.erkin
pub fn str_len(s: *u8) -> u64
pub fn str_eq(a: *u8, b: *u8) -> u64                      // 1/0
pub fn str_cmp(a: *u8, b: *u8) -> i64                     // <0, 0, >0 (bayt karşılaştırma)
pub fn mem_copy(dst: *u8, src: *u8, n: u64) -> u64        // n döner
pub fn mem_set(dst: *u8, v: u8, n: u64) -> u64
pub fn mem_eq(a: *u8, b: *u8, n: u64) -> u64              // 1/0
pub fn u64_to_dec(v: u64, buf: *u8) -> u64                // NUL'lu yazar, uzunluk döner; buf ≥ 21
pub fn i64_to_dec(v: i64, buf: *u8) -> u64                // buf ≥ 21
pub fn u64_to_base(v: u64, base: u64, buf: *u8) -> u64    // base 2..16, küçük harf; buf ≥ 65
pub fn dec_to_u64(s: *u8, n: u64, out: *u64) -> u64       // 1 geçerli, 0 geçersiz/taşma
pub fn dec_to_i64(s: *u8, n: u64, out: *i64) -> u64       // baştaki '-' kabul
pub fn fixed_to_dec(v: i64, digits: u64, buf: *u8) -> u64 // (45000, 2) → "450.00"; (-5, 2) → "-0.05"
// io.erkin  (use text)
pub fn print(s: *u8) -> u64                               // NUL'lu dize, stdout
pub fn print_n(s: *u8, n: u64) -> u64
pub fn eprint(s: *u8) -> u64                              // stderr
pub fn print_u64(v: u64) -> u64
pub fn print_i64(v: i64) -> u64
pub fn print_padded(s: *u8, width: u64, right: u64) -> u64 // right=1 sağa yaslar; boşlukla doldurur
pub fn newline() -> u64
pub struct LineReader { fd: u64, start: u64, end: u64, eof: u64, buf: [u8; 4096] }
pub fn line_init(r: *LineReader, fd: u64) -> u64
pub fn line_next(r: *LineReader, out: *u8, max: u64) -> i64 // satır uzunluğu (\n hariç, NUL'lu yazar); -1 EOF; -2 satır max-1'den uzun
pub fn file_open_read(path: *u8) -> i64                   // fd ya da -errno
pub fn file_close(fd: u64) -> u64
// args.erkin  (use text)
pub fn arg(name: *u8) -> *u8                              // `name:değer` argümanının değeri, yoksa 0
pub fn arg_has(name: *u8) -> u64
pub fn arg_pos(i: u64) -> *u8                             // i. isimsiz argüman (0'dan), yoksa 0
pub fn arg_pos_count() -> u64
// rand.erkin
pub struct Rng { s: u64 }
pub fn rng_init(r: *Rng, seed: u64) -> u64                // seed 0 ise sabit sıfır olmayan tohum
pub fn rng_seed_os() -> u64                               // getrandom
pub fn rng_next(r: *Rng) -> u64                           // xorshift64*
pub fn rng_below(r: *Rng, n: u64) -> u64                  // [0, n)
// time.erkin
pub fn now_ns() -> u64                                    // CLOCK_MONOTONIC
pub fn wall_secs() -> u64                                 // CLOCK_REALTIME saniye
```

Kitap portları (Görev 3–5) kütüphanede olmayan bir yardımcıya ihtiyaç duyarsa onu **kendi projesinde** yazar, `lib/`'e dokunmaz ve raporda listeler (kütüphaneye taşımayı ana oturum toplu yapar).

**Teşhis kodları:** yeni kod gerekmez. E0055 (`use` sözdizimi: yol kuralları), E0056 (bulunamayan modül: aranan bütün yollar), E0063 (dizin artık serbest; `.erkin` dışı dosya ve tanımlayıcı olmayan ad kalır) genişler. Yeni kod gerekirse ana oturuma sor.

## İnceleme Odağı

1. **Proje kazanır, sessiz değil:** aynı yol projede ve `lib/`'de varken proje seçilir ve `uncle check` bunu gösterir. → Görev 1.
2. **Dış dosya yalnız `use` ile:** `lib/`'deki kullanılmayan dosyalar derlemeye ve teşhise girmez; kütüphane dosyasının kendi `use`'u da aynı aramayla çözülür. → Görev 1, 2.
3. **Teşhis yolu:** kütüphane dosyasındaki hata o dosyanın mutlak yolunu, alt dizindeki proje dosyasındaki hata `src/a/b.erkin`'i gösterir. → Görev 1.
4. **Kütüphane sınırları:** `u64_to_dec(0)`, `u64::MAX`, `i64::MIN`, `dec_to_u64` taşması, boş satır, EOF'ta satır sonu olmayan son satır, 4096'dan uzun satır. → Görev 2.
5. **Örnek düzeni sessiz değil:** `.cikti`'si olmayan örnek, tanınmayan uzantılı dosya, iki hedeften birinde fark → test hatası. → Görev 1.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga | Durum |
|---|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | Dizinli modüller, kütüphane araması, kitap örnek koşucusu | `erkin_syntax/parser.rs` (`use` yolu), `uncle/src/{sources,build,main}.rs`, `crates/uncle/tests/{b1_moduller,kitap}.rs`, `b0.rs` (tests/kitap'ı kitap koşucusuna bırakma), `docs/spec.md` (modüller) | — | 1 | ✅ `7f57f4b` |
| 2 | [gorev-02.md](gorev-02.md) | `lib/`: text, io, args, rand, time | `lib/*.erkin`, `lib/README.md`, `crates/uncle/tests/b1_lib.rs` | — | 1 | ✅ `408aa66` |
| 3 | [gorev-03.md](gorev-03.md) | Kitap portları: üst düzey diller (13 proje) | `tests/kitap/` (yalnız kendi dizinleri) | 1, 2 | 2 | ✅ `c204fad` |
| 4 | [gorev-04.md](gorev-04.md) | Kitap portları: assembly kitapları (8 proje) | `tests/kitap/` (yalnız kendi dizinleri) | 1, 2 | 2 | ✅ `38cc2d2` |
| 5 | [gorev-05.md](gorev-05.md) | CHIP-8 capstone | `tests/kitap/zig_chip8/` | 1, 2 | 2 | ✅ `b2c445c` |

**Dalga 1 notu (birleştirme `2dca8e1`):** 895 test, 5 stres turu yeşil; 38 projenin ikilisi bayt bayt aynı. `uncle new` tanımlayıcı olmayan adı E0032 ile reddeder; kitap dizinleri alt çizgili. Kütüphane testleri birleştirmeden sonra kopyalama yerine `UNCLE_LIB_DIR` ile gerçek `use` aramasından geçer. Görev 2'nin "Erkin'in zorlandığı yerler" notu (sonraki basamaklara girdi): `break`/`continue` yok, karakter sabiti yok (`':'` yerine `58`), ad alanı yok (önekli adlar; `use io` yapan program kendi `print`'ini tanımlayamaz), birden fazla değer döndürülemez (`out: *u64` deseni).

**Dalga 2 notu (birleştirme `a9d77e0`):** 21 proje + CHIP-8, ~100 örnek, iki hedefte başvuru çıktısıyla bayt bayt aynı; 896 test, 5 stres turu yeşil; 38 eski projenin ikilisi aynı. Birleştirmede kitap projelerinin `uncle test` testleri (`c_aralik`, `zig_chip8`) koşucuya bağlandı (`kitap_projelerinin_uncle_testleri`). Dört oturumun ortak "zorluk" bulguları: `break`/`continue`, karakter sabiti, ad alanı, sabit/enum/`switch`, çok satırlı ilk değer listesi, yapı kopyalama/döndürme, derleme anı hesabı. `lib/`'e aday yardımcılar: rune sayan hizalama, UTF-8, `fgets` gibi parçalayan okuyucu, `0x`/`0b` ayrıştırma, dolgulu/büyük harfli hex, sağa yaslı sayı, hex döküm, taşmalı toplama.
