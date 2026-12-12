# Basamak 1.5 — Yazım kolaylıkları — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** Çekirdekte karakter sabiti, çok satırlı liste ve `const`; kontratlarda `break`/`continue` (`while`/`for`), `match` ve `enum`. CHIP-8 ve birkaç kitap projesi bunlarla yeniden yazılır, çıktılar değişmez.

**Tasarım (onaylı, tek kaynak):** [b15-yazim-kolayliklari.md](../../specs/b15-yazim-kolayliklari.md). Dilin bugünkü tanımı `docs/spec.md`.

## Genel Kısıtlar

`CLAUDE.md` aynen geçerli (sıfır dış crate, `unsafe` yok, Türkçe yorum/test/teşhis, teşhis metinleri `diag.rs`'te, W^X, TDD, 5 stres turu, `temp_dir`). Ek olarak:
- **Bayt özdeşliği:** yeni özellikleri kullanmayan bütün mevcut programlar (M1–M5, B0, B1 kitap projeleri, `lib/`) bayt bayt aynı ikiliyi üretir; B0 çapraz taraması ve kitap koşucusu yeşil kalır.
- **İki hedef:** her yeni Erkin programı `x86_64-linux-elf` ve `vm` hedeflerinde aynı sonucu verir.
- Sözdizimi tasarım §2–§4'teki gibidir; başka biçim gerekirse dur ve sor.

## Paylaşılan arayüzler (sözleşme)

```text
// Çekirdek (Görev 1)
'a'  '\n'  '\''                 → Expr::Int (tamsayı literali); hata E0071
[ ... ]                         → static/raw/clobbers listelerinde satır sonu ve yorum yok sayılır, sondaki virgül serbest
const AD = <int | 'c' | -int | AD2>,  pub const ...
                                → kancalardan önce çekirdek yerine koyar (ifade, static/let boyutu, [T; N]); tanım silinir
                                  E0072 (değer kuralı, döngü, kontrat dosyasında const), E0036 (atama/& — mesaj const'u anar)
break / continue                → çekirdek AST deyimi (Stmt::Break(Span) / Stmt::Continue(Span)), anlamsız;
                                  kancalardan sonra kalırsa E0073
                                  düğüm ağacında `break` / `continue` türleri (kind kodları 31, 32)

// Meta API (Görev 1 ekler, Görev 2 kullanır)
MetaFn::BindJumps "bind_jumps" 3   // bind_jumps(blok, kir_etiketi, devam_etiketi) → 0; bloktaki (iç içe bloklar dahil)
                                    // bağlanmamış break → goto kir, continue → goto devam; her kancada
```

**Kontratlar (Görev 2):** `contracts/while.erkin` ve `contracts/for.erkin` `bind_jumps` kullanır; yeni `contracts/match.erkin` (`keywords [match]`), `contracts/enum.erkin` (`keywords [enum]`, üst seviye bildirim + `program` kancası; `types`'tan önce listelenir).

**Teşhis kodları (Görev 1 kurucuları yazar):**

| Kod | Anlam |
|---|---|
| E0071 | karakter sabiti: boş, kapanmamış, birden fazla karakter ya da tek baytı aşan (UTF-8) |
| E0072 | `const`: değer tamsayı/karakter/`-tamsayı`/`const` adı değil, döngü, kontrat dosyasında ya da üst seviye dışında |
| E0073 | `break`/`continue` döngü dışında (kancalardan sonra kaldı); ipucu: `while`/`for` config'te mi |

## İnceleme Odağı

1. **İç içe döngü:** iç `while`'ın `break`'i yalnız iç döngüden çıkar; `for` içinde `continue` sayacı artırır; `match` kolundaki `break` dıştaki döngüye bağlanır. → Görev 1, 2.
2. **`const` her yerde aynı:** `const` ile yazılan değer literal ile aynı ikiliyi üretir; çok dosyada `pub const`; dosyaya özel `const` çakışmaz; `[u8; MAX]` `types`'ta doğru boyut. → Görev 1.
3. **Karakter sabiti sınırları:** `'\''`, `'\\'`, `'"'`, `'\0'` geçerli; `'ü'` E0071 ve yerinde; dizedeki `'` etkilenmez. → Görev 1.
4. **Çok satırlı liste yalnız listede:** liste dışında satır sonu hâlâ deyim bitirir; listede yorum satırı ve sondaki virgül. → Görev 1.
5. **`enum` sırası:** `[enum, types]` çalışır; `[types, enum]`'da kullanıcı anlaşılır bir teşhis görür (sessiz yanlış değer değil). → Görev 2.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga | Durum |
|---|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | Çekirdek: karakter sabiti, çok satırlı liste, `const`, `break`/`continue` okuma, `bind_jumps`, E0071–E0073 | `erkin_syntax/{lexer,parser,ast,diag}.rs`, `erkin_core/lower.rs`, `erkin_meta/{program,host,expand}.rs`, `erkin_core/ir.rs` (MetaFn), `uncle/src/sources.rs` (const çözümü) | — | 1 | ✅ `4333b03` |
| 2 | [gorev-02.md](gorev-02.md) | Kontratlar: `while`/`for` `break`/`continue`, `match`, `enum` | `contracts/{while,for,match,enum}.erkin`, testler `crates/uncle/tests/b15_kontrat.rs` | 1 (`bind_jumps`, `break` okuma) | 1* | ✅ `72eb972`, `badd543` |
| 3 | [gorev-03.md](gorev-03.md) | Yeniden yazım: CHIP-8, `ada_hesap`, `c_sayac`, `lib/text`, `lib/args`; önce/sonra belgesi; `docs/spec.md` | `tests/kitap/{zig_chip8,ada_hesap,c_sayac}`, `lib/`, `docs` | 1, 2 | 2 | ✅ "Basamak 1.5 tamam" |

\* Görev 2, Görev 1'in sözleşmedeki `break`/`continue` okuması ve `bind_jumps` arayüzüne dayanır. Görev 1 ile aynı dalgada başlar: önce `match` ve `enum`'u (yalnız tamsayı desenleriyle) yazar; `break`/`continue` kısmını ana oturum Görev 1'i birleştirdikten sonra aynı oturuma bildirir.

**Dalga 1 notu (main `badd543`):** Görev 2 (b) için Görev 1'in dalı main'e alınmadan Görev 2'nin dalına birleştirildi (`ab656ff`). 941 test, 5 stres turu yeşil; 61 projenin ikilisi (kitap dahil) bayt bayt aynı. Görev 2'ye `types.erkin`'e sıra ipucu eklemesi için onay verildi (`[types, enum]` → "enum kontratı types'tan önce listelenmeli").

**Dalga 2 notu (Görev 3):** `zig_chip8` (`match`, `const`, çok satırlı font/ROM, `break`), `ada_hesap` (`enum`,
`match`, `const`, `break`, karakter sabiti), `c_sayac` (`break`, `const`, karakter sabiti), `lib/text` ve `lib/args`
(karakter sabiti, `const`) yeniden yazıldı. 78 projenin ikilisi önce/sonra karşılaştırıldı: yalnız bu üç projeninki
değişti, `lib` kullananlar bayt bayt aynı. Önce/sonra ve yetmeyen yerler:
[b15-once-sonra.md](../../specs/b15-once-sonra.md). `docs/spec.md` B1.5'i anlatıyor. **Basamak 1.5 tamam.**
