# M4-1b — Kontrat yazmayı kolaylaştırmak — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** M4-2'deki büyük `types` kontratından önce çekirdeğe `&&`/`||`, meta API'ye `kind`/`op`/`map_keys`/`parent` eklemek; kontrat hata metinlerini `diag.rs`'e toplamak; meta-VM hızını ölçülebilir kılmak.

**Tasarım (onaylı, tek kaynak):** [m4-turler.md](../../specs/m4-turler.md) §12. M4-1'in düğüm ağacı sözleşmesi [../m4/00-ortak.md](../m4/00-ortak.md)'de, dalga notlarıyla birlikte geçerlidir.

## Genel Kısıtlar

M1–M4-1'in kısıtları aynen geçerli (`CLAUDE.md`): sıfır dış crate, `unsafe` yok; kod İngilizce, yorum/test/teşhis Türkçe; teşhis metinleri yalnız `diag.rs`'te; teşhiste çıkış 2, stdout boş, dosya yok; TDD (kırmızı **görülür**); birleştirme öncesi `cargo test -q -- --test-threads=64` en az 5 tur.

Bu aşamaya özgü:
- **Belirlenimcilik:** aynı girdi her derlemede aynı ikiliyi verir. `map_keys` ekleme sırasıyla döner; `HashMap` gezinme sırası hiçbir çıktıya sızmaz.
- Teşhis **kodları** değişmez; yalnız metinlerin durduğu yer değişir (Görev 3).

## Paylaşılan arayüzler (sözleşme)

```rust
// erkin_syntax::ast  (Görev 1)
BinOp::LogAnd, BinOp::LogOr          // `&&`, `||`
// lexer: `&&` → Op("&&"), `||` → Op("||") (en uzun eşleşme; `& &x` boşlukla yazılır)

// erkin_core::ir  (Görev 2) — MetaFn'e eklenenler: ad, arity
Kind "kind" 1 · KindCode "kind_code" 1 · Op "op" 1 · OpCode "op_code" 1 ·
MapKeys "map_keys" 1 · Parent "parent" 1
```

**Düğüm türü kodları** (`kind(h)` / `kind_code("ad")`), M4-1 tablosundaki sırayla:

| Kod | Tür | Kod | Tür | Kod | Tür |
|---|---|---|---|---|---|
| 1 | `program` | 11 | `set` | 21 | `addr` |
| 2 | `fn` | 12 | `return` | 22 | `call` |
| 3 | `param` | 13 | `expr_stmt` | 23 | `unary` |
| 4 | `static` | 14 | `if` | 24 | `binary` |
| 5 | `decl` | 15 | `label` | 25 | `field` |
| 6 | `block` | 16 | `goto` | 26 | `index` |
| 7 | `list` | 17 | `raw` | 27 | `cast` |
| 8 | `let` | 18 | `int` | 28 | `type_name` |
| 9 | `let_buf` | 19 | `str` | 29 | `type_ptr` |
| 10 | `assign` | 20 | `name` | 30 | `type_array` |

**İşleç kodları** (`op(h)` / `op_code("+")`): 1 `+`, 2 `-`, 3 `*`, 4 `&`, 5 `|`, 6 `^`, 7 `<<`, 8 `>>`, 9 `==`, 10 `!=`, 11 `<`, 12 `<=`, 13 `>`, 14 `>=`, 15 `/`, 16 `%`, 17 `&&`, 18 `||`, 19 `~`. Tekli `-` 2 döner.

**Kurallar:**
- `kind(h)`: düğüm değilse E0050. `kind(0)` 0. Kurucuyla yapılmış öğe (`Item::Expr` vb.) de türünün kodunu verir.
- `op(h)`: `unary`/`binary` dışında E0050.
- `kind_code`/`op_code`: bilinmeyen ad E0045.
- `map_keys(m)` → `list` tutamacı: ekleme sırasıyla; `Int` anahtar sayı olarak, `Text` anahtar `Name` tutamacı olarak. Var olan anahtara `map_set` sırayı değiştirmez.
- `parent(h)`: düğümün üst düğümü; kök ve henüz yerleştirilmemiş öğe 0. `replace` sonrası `h`'nin üst düğümü değişmez.
- `kind`, `op`, `kind_code`, `op_code`, `map_keys` iki modda da çalışır; `parent` yalnız program kancasında (`meta_program_only`).

## İnceleme Odağı

1. **Kısa devre gerçekten kısa.** `0 && f()` ve `1 || f()`'de `f` çağrılmaz; yan etkisiyle sınanır. → Görev 1.
2. **İfade ortasında atlama.** `g(1, a && b, 3)` gibi çağrı argümanında, iç içe `(a || b) && c`'de değer yığını derinliği birleşme noktasında tutarlı; hem x86 hem meta-VM. → Görev 1.
3. **`&&` ile adres alma.** `a & &x` (boşluklu) hâlâ bit-ve + adres; `a&&b` mantıksal. → Görev 1.
4. **Belirlenimcilik.** `map_keys` sırası çalıştırmadan çalıştırmaya aynı. → Görev 2.
5. **Metin taşırken anlam kaybı.** Teşhis metinleri kelimesi kelimesine korunur; testler mesaj içeriğini denetlemeye devam eder. → Görev 3.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga |
|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | `&&`/`||`: lexer, parser, `lower`, `meta.binary` ve düğüm ağacı işleç adları | `erkin_syntax`, `erkin_core/lower.rs`, `erkin_meta/{host,program}.rs` (yalnız işleç tabloları) | — | ✅ ana dalda |
| 2 | [gorev-02.md](gorev-02.md) | `kind`/`kind_code`/`op`/`op_code`/`map_keys`/`parent` | `erkin_core/ir.rs`, `erkin_meta/{host,program}.rs` | — | ✅ ana dalda |
| 3 | [gorev-03.md](gorev-03.md) | teşhis metinlerini `diag.rs`'e toplamak, hız ölçümü, `docs/spec.md` | `erkin_syntax/diag.rs`, `erkin_meta`, `erkin_core/lower.rs`, `docs` | 1, 2 | ✅ dalda (inceleme bekliyor) |

Dalga 1'de Görev 1 ve 2 `host.rs`/`program.rs`'te farklı yerlere dokunur (Görev 1 yalnız işleç tablolarına); küçük çakışmayı PM çözer.

**Dalga 1'den not (PM):** `parent(0)` 0 döner (`kind(0)` gibi). Kod tabloları `program.rs`'te `KINDS` ve `OPS`. `kind_code`/`op_code` teşhisleri hâlâ `host.fail(format!(..))` ile kuruluyor; Görev 3 bunları da taşır.
