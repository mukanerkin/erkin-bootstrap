# M2 — Çekirdek Tamam — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** Tasarım §5 tablosunun geri kalanını çekirdeğe eklemek ve `uncle check`'i yazmak. Eklenecekler:
- operatörler ve karşılaştırmalar
- `if`/`else`, `label`/`goto`
- `static`, `load*`/`store*`, `&x`
- işaretli ve işaretsiz adlı işlemler
- `argc`/`argv`
- `raw`

Bitiş ölçütü: Fibonacci, faktöriyel ve `cat` çekirdekle yazılır ve testleri geçer. Her ret adıyla teşhis verir.

**Mimari:** M1'deki boru hattı aynen kalır: lexer → parser → AST → `lower` → yığın tabanlı IR → x86-64 kod üretici → ELF. Değişenler:
- AST ve IR yeni yapılarla genişler.
- ELF'e üçüncü bir segment eklenir: BSS, `RW-`.
- `_start`, yalnız `argc`/`argv` kullanılıyorsa başlangıç `rsp`'sini saklar.

**Tasarım belgesi:** [uncle-design/](../../specs/uncle-design/README.md). İlgili bölümler:
- §5 → `05-cekirdek-dil.md`
- §6 → `06-uncle.md`

**Bugünkü dil tanımı:** [docs/spec.md](../../../spec.md). M2'nin sonunda güncellenir.

## Genel Kısıtlar

M1'dekilerin aynısı ([../m1/00-ortak.md](../m1/00-ortak.md) "Genel Kısıtlar"):
- Sıfır dış crate.
- Kod İngilizce; yorum, test ve teşhis Türkçe. Test adları ASCII Türkçe.
- Teşhiste çıkış kodu 2, stdout boş, dosya yazılmaz.
- Teşhis metinleri yalnız `crates/erkin_syntax/src/diag.rs`'te durur. Güncel kod listesinin tek kaynağı o dosyadır.
- W^X.
- Kodlayıcı baytları Intel SDM'den türetilir.
- Commit mesajı Türkçe olur ve `Co-Authored-By` satırıyla biter.

M2'ye özgü:
- **Çekirdek optimizasyon yapmaz.** Sabit katlama yok; `2 + 3` çalışma anında toplanır. (`len("...")` bir istisna değildir: dize sabitinin özelliğidir, M1'den beri böyle.)
- **Anlamlar (tasarım §5):**
  - Tüm aritmetik ve karşılaştırma **işaretsizdir**. İşaretli olanlar adla yazılır: `slt`, `sle`, `sar`, `sdiv`, `srem`.
  - Karşılaştırma 0/1 üretir ve dal yaymaz (`cmp` + `setcc`).
  - Kaydırma miktarı x86 kuralıyla 64'e göre maskelenir, yani `1 << 64 == 1`. Bu belgelenir.
  - Çalışma anında sıfıra bölme CPU tuzağıdır (SIGFPE). `uncle run` bunu 136 (128+8) çıkışıyla raporlar. Bu da belgelenir.
- **Anahtar kelimeler** (M2 sonu): `fn let return if else label goto static raw clobbers`.
- **Yerleşik adlar** (anahtar kelime değil; kullanıcı fonksiyonu ya da değişken olarak tanımlanamaz, `E0008`): `syscall len load8 load16 load32 load64 store8 store16 store32 store64 udiv urem sdiv srem sar slt sle argc argv`.
- **Yeni teşhis kodları.** Bu plan yalnız bunları ekler:

| Kod | Kurucu | Mesaj (öz) |
|---|---|---|
| E0034 | `no_value(name, span)` | `store*` değer üretmez, ifade içinde kullanılamaz |
| E0035 | `unknown_label(name, span)` | tanımsız etiket |
| E0036 | `static_is_address(name, span)` | `static` adı zaten adrestir: atanamaz, `&` alınamaz |
| E0037 | `raw_byte_range(value, span)` | `raw` baytı 0..=255 olmalı |
| E0038 | `bad_clobber(name, span)` | bilinmeyen yazmaç ya da `rsp`/`rbp` (çerçeve onlara dayanır) |
| E0039 | `static_size_zero(name, span)` | `static` boyutu sıfır olamaz |

`/`, `%` ve `!` çekirdekte yoktur. Lexer onları `Other` olarak bırakır, parser `E0006` verir: "çekirdekte yok; bir kontrat gerektirir".

## Kapsam dışı (bilerek)

Bunlar M3'te kontratlarla gelir:
- ulaşılamayan fonksiyonların ayıklanması
- kullanılmayan fonksiyon uyarısı
- uyarı altyapısı
- `while`/`for`

## İnceleme Odağı

1. **İşaretsiz karşılaştırma:** `(0 - 1) < 1` sonucu **0**'dır, `slt(0 - 1, 1)` sonucu **1**'dir. → Görev 6 ve Görev 7 testleri.
2. **Kaydırma maskesi:** `1 << 64` → 1; `1 << 63 >> 63` → 1. → Görev 7 e2e.
3. **Genişlik:** `store64(buf, 0)`, ardından `store8(buf, 0xFF)` yapılınca `load64(buf)` 255 olur. `load8`, 0xFF baytını 255'e sıfırla genişletir, işaretle değil. → Görev 6 ve Görev 7.
4. **Etiket:** ileri `goto` (etiketten önce yazılmış) ve geri `goto` ikisi de çalışır. `if` bloğunun içinden dışarıdaki etikete atlamak serbesttir; etiketler fonksiyon kapsamlıdır. → Görev 4 ve Görev 7.
5. **Sıfıra bölme:** `udiv(1, 0)` derlenir (sabit katlama yok) ve `uncle run` çıkışı 136 olur. → Görev 7.

## Görev dizini ve dalgalar

Her oturum bu dosyayı ve **yalnız kendi görev dosyalarını** okur.

| # | Dosya | Konu | Crate / alan | Bağlı | Dalga |
|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | lexer operatörleri, AST, parser | `erkin_syntax` | — | 1 · oturum A |
| 2 | [gorev-02.md](gorev-02.md) | IR tipleri + geçici kollar | `erkin_core/ir.rs`, `lower.rs`, `erkin_x86_64/codegen.rs` (yalnız geçici kol) | 1 | 1 · oturum A |
| 3 | [gorev-03.md](gorev-03.md) | kodlayıcı ekleri + ELF BSS segmenti | `erkin_x86_64/encode.rs`, `elf.rs` | — | 1 · oturum B |
| 4 | [gorev-04.md](gorev-04.md) | indirme (lower) | `erkin_core/lower.rs` | 1, 2 | 2 · oturum C |
| 5 | [gorev-05.md](gorev-05.md) | `uncle check` | `uncle` | 4 | 2 · oturum C |
| 6 | [gorev-06.md](gorev-06.md) | kod üretici | `erkin_x86_64/codegen.rs`, `lib.rs` | 2, 3 | 2 · oturum D |
| 7 | [gorev-07.md](gorev-07.md) | e2e: fib, fakt, cat, sınır testleri; `docs/spec.md` | `tests/e2e`, `examples/cat`, `docs` | 4, 6 | 3 · oturum E |

Dalga 1'deki A ve B paralel çalışır. Dalga 2'deki C ve D de paralel çalışır: D, kod üreticiyi elle kurulmuş IR ile test eder, `lower`'a ihtiyaç duymaz.
