# M4-3 — `types` kontratı: yapılar, diziler, işaretçiler — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** `types` kontratına `struct`, `[T; N]`, `*T`, `e.f`, `e[i]`, türlü `static` ve değersiz türlü `let` eklemek. Bitiş ölçütü (tasarım §1 madde 1–2): türlerle yazılmış bir SHA-256 `"abc"`'nin özetini doğru basar; `IndexHeader` gibi bir yapı tampondan doğru okunur.

**Tasarım (onaylı, tek kaynak):** [m4-turler.md](../../specs/m4-turler.md) §1, §6.3, §6.4. M4-2 kuralları (`docs/spec.md` "`types` kontratı" bölümü ve [../m4-2/00-ortak.md](../m4-2/00-ortak.md) dalga eklemeleri) aynen geçerli.

**Mimari:**
- Hepsi `contracts/types.erkin`'de. Kontrat `keywords [struct]` kazanır; `parse` kancası üst seviyedeki `struct` bildirimini `Form`'a okur, `program` kancası bildirimleri önce işler (yerleşim), sonra M4-2'deki iki geçişi yapar ve bildirimi siler.
- Rust'a tek ekleme (Görev 1, ayrı commit): `struct` gövdesini okuyabilmek için ayrıştırma araçları (aşağıda).

## Genel Kısıtlar

`CLAUDE.md` aynen geçerli. Bayt özdeşliği ve kanonik biçim değişmezi (M4-2) korunur. Kontratın teşhisleri kontrat dosyasında `meta.error` ile durur.

## Rust eklemesi (Görev 1 yapar, ayrı commit)

```rust
// erkin_syntax::parser — Cursor
pub fn peek_symbol(&self, s: &str) -> bool;   // tüketmez; Op'lar, `=`, ve `{ } ( ) [ ] ,` için
pub fn skip_newlines(&mut self);              // satır sonlarını atlar
// expect_symbol aynı kümeyi tanır: "{", "}", "(", ")", "[", "]", ","
// erkin_core::ir — MetaFn: PeekSymbol "peek_symbol" 2 · SkipNewlines "skip_newlines" 1 (dönüş 0)
```

## Tür kuralları (sözleşme — Görev 1 uygular, Görev 2 test eder)

**Sözdizimi:**
```
struct Ad {
    alan: T,
    alan2: T
}
```
Alanlar `,` ya da satır sonuyla ayrılır; son ayırıcı isteğe bağlı; boş yapı teşhis. Yalnız üst seviyede.

**Türler:** M4-2'ninkiler, artı `*T` (8 bayt, hiza 8), `[T; N]` (N > 0; boyut N × boyut(T), hiza = hiza(T)), `struct` adları. `T` her tür olabilir; yapı kendini değerle içeremez (`*Ad` olur). Yapılar birbirini tanımdan önce de anabilir.

**Yerleşim (C kuralı):** tamsayı boyutu = hizası (1/2/4/8); her alan kendi hizasına yuvarlanır; yapının hizası en büyük alan hizası, boyutu bunun katına yuvarlanır. Örnek: `struct S { a: u8, b: u32, c: u16 }` → a@0, b@4, c@8, boyut 12.

**Yer:**
- `let h: H` (değersiz, H yapı ya da dizi) → `let_buf(h, boyut)`; `h`'nin değeri adresidir.
- Değersiz skaler `let x: u32` → `let x = 0` (türlü).
- `static h: H` (yapı/dizi) → `static_buf(h, boyut)`. Türlü skaler `static s: u32` → `static_buf(s, 8)`; okuma `loadN(s)` (işaretlide işaretle genişletme), atama `s = v` → `storeN(s, v)`.

**Erişim:**
- `e.f`: `e` yapı (yerel/static/iç içe alan) ya da yapıya işaretçi (Go gibi otomatik). Adres = taban + ofset.
- `e[i]`: `e` dizi ya da `*T` ya da `*[T; N]`. Adres = taban + i × boyut(eleman). `i` her tamsayı. Sınır denetimi yok.
- Sonuç skalerse okuma `loadN` (u8/u16/u32 sıfırla, i8/i16/i32 işaretle genişletilir), atama hedefiyse `storeN`; yapı ya da diziyse adresin kendisi (zincir: `a.b[3].c`).
- `&h`: `h` yapı/dizi yerel ya da static → `*H` (çekirdek E0036'yı önlemek için `&h` adın kendisine çevrilir). `&x` skaler yerel → `*T`. `&e.f`, `&e[i]` → alan/eleman işaretçisi.

**İşaretçi kuralları:**
- Örtük: `*[T; N] → *T`; her işaretçi → `word`; literal `0` → her işaretçi; `@metal`'de `word → *T`.
- `p + n` / `p - n` (n tamsayı): `n × boyut(T)` ilerler. `==`, `!=`, `<`… aynı türden iki işaretçi arasında (işaretsiz). Başka aritmetik teşhis.
- `as`: işaretçi ↔ işaretçi, işaretçi ↔ tamsayı/`word`.
- **Katman:** `@app`/`@script`'te işaretçi aritmetiği ve tamsayı ↔ işaretçi `as` teşhis (`p[i]` serbest). `@metal`/`@sys` serbest.

**Yerleşiklerin türleri (M4-2'den değişen):** dize literali `*u8`; `argv(i) → *u8`. (`*u8 → word` örtük olduğundan `load8("..")` gibi eski kullanımlar bozulmaz.)

**M4-3'te de yok (teşhis):** bütün yapı/diziyi atama ya da kopyalama (`a = b`, `let c = h`), yapı/diziyi değerle parametre ya da dönüş olarak geçirme, yapı ya da diziyle aritmetik/karşılaştırma, `struct` içinde metot, ilk değerli `static`.

**Teşhisler** (E0045; Görev 2 mesajın parçalarını ve konumu denetler):

| Sınıf | Konum | Mesaj içerir |
|---|---|---|
| bilinmeyen alan | `field` düğümü | alan adı ve yapı adı |
| alan erişimi yapı olmayan değerde | `field` düğümü | tür adı |
| indeks dizi/işaretçi olmayan değerde | `index` düğümü | tür adı |
| aynı alan iki kez / boş yapı / yapı adı tekrarı | bildirim | ad |
| kendini değerle içeren yapı | bildirim | yapı adı |
| yapı/dizi kopyalama, değerle geçirme | değer ya da parametre | "işaretçi" (öneri) |
| `@app`'te işaretçi aritmetiği / tamsayı↔işaretçi `as` | ikili ya da `cast` düğümü | "`@app`" |
| uyumsuz işaretçiler (`*u8` ↔ `*u32`) | değer | iki tür adı (`*u8`, `*u32` biçiminde) |

Tür adları mesajlarda yazıldığı gibi görünür: `*u8`, `[u32; 64]`, `*[u8; 4]`, `IndexHeader`.

### Dalga 1'den eklemeler (PM kararı, Görev 3'te yazıldı)

**Rust ekleri** (sözleşme Rust olmadan karşılanamıyordu; PM onayıyla ayrı commit'ler):
- **`&` sonek zinciri:** çekirdek `&ad(.f|[i])*` okur (`Expr::AddrOfPlace`). Düğüm ağacında adsız `addr`,
  0. çocuğu sonek zinciri (`field`/`index`). Kancalardan sonra kalırsa E0053 "`&` alan/indeks adresi"
  (`types` ipucuyla). Adlı `&x` değişmedi.
- **`meta.name_text(h, adr, max) → uzunluk`:** adlı öğenin metnini `adr`'ye yazar, NUL ile bitirir,
  `max − 1` baytta keser. Adsız öğe E0050, geçersiz adres E0045. Yapı ve tür adları mesajlara böyle girer
  (`{ad}` yalnız hata düğümünün kendi adını verir).

**Tür kuralları** (Görev 1'in kararları, Görev 2'nin belirsizlik notlarıyla uyuşuyor):
- `*[T; N]` indekslenince elemana iner (`pa[i]` ile `a[i]` aynı adres); `pa + 1` ise C kuralıyla bütün diziyi
  (N × boyut(T)) atlar.
- İşaretçi aritmetiği yalnız `p + n` ve `p − n`; `n + p` ve `p − q` teşhis.
- İşaretçiye yalnız `0` **literali** örtük dönüşür. Başka literal "sığmıyor" teşhisi verir; karşılaştırma
  sonucu da dönüşmez.
- `@app`/`@script`'te tamsayı (`word` dahil) ↔ işaretçi `as` yasak; işaretçi ↔ işaretçi serbest. Mesaj
  ikisini birlikte anar: "`@app` ve `@script` katmanında".
- `&x` (skaler yerel ya da parametre) `*T`'dir (M4-2'de `word`). `&s` (türlü skaler static) `*T`'dir ve adın
  kendisine çevrilir. `@metal`'de `fn f(p: u64)` + `f(&x)` artık `as` ister.
- Yerleşiklerin argümanları her tamsayıyı ve işaretçiyi alır (`syscall(1, 1, &yazi, n)`); yapı ya da dizi
  değeri hiçbir yere değerle geçmez, türsüz (`word`) parametreye de (kopyalama teşhisi, konum argüman).
- Yapı/diziyle aritmetik ve karşılaştırma ikili düğümde teşhis; mesaj türü yazıldığı gibi anar ve
  "işaretçi" önerir. Yapı/dizi dönüş türü fonksiyonda teşhis (konum fonksiyon).
- Yapı adı tekrarı ikinci bildirimde teşhis; yerleşik tür adıyla (`struct u8`) yapı da aynı teşhisi alır.
  Bütün bildirim teşhislerinin konumu `struct` kelimesidir; `struct` içinde `fn` de öyle.
- Alanlar arasında ayırıcı olmasa da (`a: u8 b: u32` aynı satırda) kabul edilir; meta API satır sonunu
  ayrıca göremez.
- **M4-2 testleri:** `yerlesik_argv_word`, `yerlesik_adres_word`, `yerlesik_dize_word` mesajda `word`
  yerine `*u8`/`*u64` arar (sözleşme yerleşik türlerini değiştirdi); `bilinmeyen_tur_isaretci/dizi` iç adı
  `u33` olan türle denetlenir; `m42_temel`'in iki "M4-3'te gelecek" testi başarı testine döndü.

## İnceleme Odağı

1. **Yerleşim:** iç içe yapı ve dizi alanlarında ofset ve dolgu; dizi hizası eleman hizasıdır. → Görev 1, 2.
2. **İşaretli okuma:** `i8/i16/i32` alan ve eleman okuması işaretle genişler; yazma düşük baytları yazar. → Görev 1, 2.
3. **Otomatik işaretçi:** `p.f` ile `h.f`, `p[i]` ile `a[i]` aynı adresi üretir; `*[T; N]` indekslenir. → Görev 1, 2.
4. **Türlü `static`:** skaler static okuma/yazma `load/store`'a iner; static yapı/dizi `static_buf`'a. → Görev 1, 2.
5. **Bayt özdeşliği ve M4-2 takımı** bozulmaz. → Görev 2, 3.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga |
|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | Rust ayrıştırma ekleri + kontrata yapı/dizi/işaretçi | `erkin_syntax/parser.rs`, `erkin_core/ir.rs`, `erkin_meta/host.rs`; `contracts/types.erkin`; `crates/uncle/tests/m43_temel.rs`, `tests/m43/temel/` | — | ✅ dalda |
| 2 | [gorev-02.md](gorev-02.md) | kör test takımı, SHA-256 ve `IndexHeader` dahil | `crates/uncle/tests/m43.rs`, `tests/m43/` (temel/ hariç) | — | ✅ dalda |
| 3 | [gorev-03.md](gorev-03.md) | takımı geçirmek, ölçüm, `docs/spec.md` | Görev 1'in oturumu | 1, 2 | ✅ dalda (inceleme bekliyor) |

M4-2'deki düzen: Görev 2 kontratı görmeden yalnız bu sözleşmeden yazar; birleşik dal Görev 1'in oturumuna verilir; `main`'e her şey yeşilken girer.
