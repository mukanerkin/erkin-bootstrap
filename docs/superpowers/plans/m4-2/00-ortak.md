# M4-2 — `types` kontratı: tamsayı türleri — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** Kurulumla gelen `contracts/types.erkin` kontratının tamsayı kısmı: `u8…u64`, `i8…i64`, `word`, `as`, `/`, `%`, başa saran aritmetik, katman tablosu. Tamamen Erkin ile, `program(p)` kancasında yazılır.

**Tasarım (onaylı, tek kaynak):** [m4-turler.md](../../specs/m4-turler.md) §1 (madde 3–6), §6.1, §6.2, §6.4, §7. Düğüm ağacı ve meta API sözleşmeleri: [../m4/00-ortak.md](../m4/00-ortak.md) ve [../m4-ara/00-ortak.md](../m4-ara/00-ortak.md) (dalga notlarıyla). Güncel dil tanımı: `docs/spec.md`.

**Mimari:**
- Tek dosya: `contracts/types.erkin`, `contract types { uses [while, for] program(p) { .. } fn .. }`. Bu aşamada `keywords` yok (`struct` M4-3'te gelir).
- Kanca iki geçiş yapar: (1) bütün `fn`'lerin imzalarını bir tabloya toplar; (2) her `fn`'yi gezer, her ifadenin türünü hesaplar, denetler ve gerekirse `replace` ile çekirdek koda çevirir; tür işaretlerini `set_type(h, 0)` ile siler.
- Hiçbir Rust kodu değişmez. Kontrat yazılırken meta API'de bir eksik çıkarsa **dur ve PM'e sor** (Rust tarafı ayrı görev olur).

## Genel Kısıtlar

`CLAUDE.md` aynen geçerli: sıfır dış crate, `unsafe` yok, Türkçe yorum/test/teşhis, TDD (kırmızı **görülür**), birleştirme öncesi `cargo test -q -- --test-threads=64` en az 5 tur. Kontratın teşhis metinleri kontrat dosyasında `meta.error(h, "..")` ile durur (Rust'taki "yalnız `diag.rs`" kuralı derleyicinin kendi metinleri içindir).

Bu aşamaya özgü:
- **Bayt özdeşliği:** tür işareti olmayan bir `@metal` program `contracts = [types]` ile `contracts = []` ile aynı ikiliyi verir. Kontrat yalnız türlü değerlere dokunur.
- **Kanonik biçim değişmezi:** her türlü değer 64 bitte kanonik tutulur: işaretsizler sıfırla, işaretliler işaretle genişletilmiş. Bölme, karşılaştırma ve genişletme bu değişmeze dayanır.

## Tür kuralları (sözleşme — Görev 1 uygular, Görev 2 test eder)

Tasarımın bıraktığı ayrıntılar burada kesinleşir.

**Türler:** `u8 u16 u32 u64 i8 i16 i32 i64 word`. Bilinmeyen tür adı (`u33`, `*u8`, `[u8; 4]`) M4-2'de teşhistir (işaretçi ve dizi M4-3'te).

**Örtük dönüşüm `S → T` (atama, argüman, dönüş, ikili işlem birleştirmesi):**
1. `S == T` → olur.
2. Değer kaybolmayan genişletme → olur: `uN → uM` (M > N), `iN → iM` (M > N), `uN → iM` (M > N).
3. Her tür → `word` → olur.
4. `word → T` → yalnız `@metal`'de olur; `@sys`/`@app`/`@script`'te teşhis.
5. **Literal** (tamsayı literali, `-literal`, karşılaştırma, `&&`/`||` sonucu) → değeri `T`'ye sığıyorsa olur; sığmıyorsa teşhis. Bağlam yoksa literal `u64` olur; karşılaştırma ve `&&`/`||` sonucu bağlamsız `u64`'tür. *(Tasarım §6.1 karşılaştırma için `word` der; plan bunu "literal gibi" yapar: değer 0/1 olduğu için her türe sığar ve `@sys`'te `return a < b` `as` istemez.)*
6. Gerisi teşhis; mesaj `as` önerir.

**İkili işlemler:**
- `+ - * & | ^ / %`: iki taraf yukarıdaki kurallarla tek türe birleşir (literal öbür tarafın türünü alır; genişletilebilen taraf geniş türe çıkar; `@metal`'de `word` öbür türe uyar). Birleşemezse teşhis, konum ikili düğüm. Sonuç o türdür.
- `<< >>`: sonuç sol tarafın türü; sağ taraf herhangi bir tamsayı. Miktar türün bit genişliğiyle maskelenir (`& 7/15/31/63`; `u64`/`i64`/`word` için de `& 63` yazılmaz, çekirdek zaten 64'e göre maskeler).
- `== != < <= > >=`: iki taraf birleşir; sonuç literal türü (kural 5).
- `&& ||`: iki taraf herhangi bir tamsayı; sonuç literal türü.

**Çeviri (kanonik biçimi korur):**
| İşlem | `u8/u16/u32` | `i8/i16/i32` | `u64`, `word` | `i64` |
|---|---|---|---|---|
| `+ - *`, tekli `-`, `~`, `<<` | sonuca `& maske` | sonuca işaretle genişletme `sar(x << k, k)`, k = 64 − bit | dokunulmaz | dokunulmaz |
| `/` `%` | `udiv`/`urem` | `sdiv`/`srem` | `udiv`/`urem` | `sdiv`/`srem` |
| `>>` | `>>` | `sar` | `>>` | `sar` |
| `< <= > >=` | çekirdek (işaretsiz) | `slt`/`sle`; `a > b` → `slt(b, a)`, `a >= b` → `sle(b, a)` | çekirdek | `slt`/`sle` |
| `& | ^ == !=` | dokunulmaz | dokunulmaz | dokunulmaz | dokunulmaz |

**`as`:** her tamsayı/`word` ↔ her tamsayı/`word`. Hedef dar işaretsizse `& maske`, dar işaretliyse işaretle genişletme; hedef 64 bitse dokunulmaz. Katman sınırı yok (işaretçiler M4-3).

**Literaller:** `let x: u8 = 256` teşhis; `let y: i8 = -128` olur (tekli `-` literal üstünde birlikte değerlendirilir); `let z: u8 = -1` teşhis. Onaltılık literaller de aynı kurala uyar (`0xFFFFFFFF` `u32`'ye sığar, `i32`'ye sığmaz).

**Yerleşik adların türleri:** `load8/16/32/64(adr) → u8/u16/u32/u64`; `store8..64(adr, v)`: `v` her tamsayı/`word`; `syscall(..) → i64`; `argc() → u64`; `argv(i) → word`; `len("..") → u64`; `udiv urem sdiv srem sar slt sle → word`; `&x` ve dize literali → `word`. Yerleşiklerin argümanları her tamsayı/`word`'ü kabul eder.

**Adlar:** her fonksiyonun kendi tablosu (çekirdekte bir fonksiyonda bir ad bir kez bildirilir). Tür işaretsiz `let x = e` → `e`'nin türü. Bilinmeyen ad (tanımsız) `word` sayılır, teşhis çekirdeğe kalır (E0007). `let ad[N]` tamponu `word`. Kontrat genişletmelerinin ürettiği `$..` adları da aynı kurala uyar.

**Katman tablosu (tasarım §6.4, M4-2 kısmı):** katman `meta.layer()`. `@metal`: parametre ve dönüş türü isteğe bağlı (yazılmazsa `word`), `word → T` örtük. `@sys`/`@app`/`@script`: **her** `fn`'de her parametrenin ve dönüşün türü zorunlu (`main` dahil: `fn main() -> u64`); `word → T` `as` ister.

**Teşhisler** (hepsi E0045, `meta.error` ile; Görev 2 testleri tam metni değil şu parçaları ve konumu denetler):

| Sınıf | Konum | Mesaj içerir |
|---|---|---|
| uyumsuz atama / `let` değeri / argüman / dönüş | değer ifadesi | iki tür adı ve `as` |
| birleşemeyen ikili işlem | ikili düğüm (çekirdek kuralı: sol işlenenin başı) | iki tür adı |
| sığmayan literal | literal (ya da `-literal`) | literal değeri ve tür adı |
| `@sys`+'ta türsüz parametre | parametre | parametre adı ve "tür" |
| `@sys`+'ta türsüz dönüş | fonksiyon | fonksiyon adı ve "dönüş" |
| bilinmeyen tür adı | tür işareti | tür adı |

Kontrat adı mesajda zaten yer alır (E0045 biçimi: "`types` kontratı: …").

### Dalga 1'den eklemeler (PM kararı, Görev 3'te yazıldı)

- **`word` her literali alır** (negatifler ikiye tümleyen: `let w: word = -1`). Bağlamsız literal yine `u64`.
- **`as`'ta literal kaynak `word` sayılır:** `-1 as u8` → 255.
- **Dar işaretli `/`:** `sdiv`'den sonra işaretle genişletilir; `i8 -128 / -1` → −128 (tabloya eklendi).
- **İşaretli `~`** kırpılmaz: kanonik değerin tümleyeni kanoniktir (sonuç tabloyla aynı).
- **`@metal`'de örtük `word → dar T`** kanonik biçim için kırpılır (`& maske` / işaretle genişletme).
- **`meta.error`'da `{ad}`:** mesajdaki `{ad}`, tutamaç adlı bir öğeyse adıyla değişir; adlar mesajlara böyle girer.
- **Parametre konumu:** `param` düğümü parametre adının konumunu taşır (`FnDef.param_spans`); türsüz parametre
  teşhisi `fn f(a)`'da 2:6'yı gösterir. Türsüz dönüş teşhisi parametrelerden önce gelir (konum fonksiyon).
- **İşaretçi/dizi mesajı** yazılan türü anar (`*u8`, `[u8; 4]`); iç ad bilinmiyorsa teşhis o adın kendisindedir.

## İnceleme Odağı

1. **Kanonik biçim** her işlemden sonra korunur: tekli `-`, `~`, `<<`, `as` dahil. (`let x: u8 = 0; x = x - 1` → 255; `let y: i8 = 127; y = y + 1` → −128.) → Görev 1, 2.
2. **İşaretli karşılaştırma ve bölme:** `>`'ın `slt(b, a)`'ya dönüşmesi; `-7 / 2` → −3, `-7 % 2` → −1. → Görev 1, 2.
3. **Literal sınırları:** 255/256, −128/−129, `0xFFFFFFFF` u32/i32. → Görev 1, 2.
4. **Bayt özdeşliği** ve kontratın türsüz koda dokunmaması. → Görev 2.
5. **Konumlar:** her teşhis doğru satır:sütunu gösterir. → Görev 2.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga |
|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | `contracts/types.erkin` (tamsayılar, katman tablosu) ve kendi temel testleri | `contracts/`, `crates/uncle/tests/m42_temel.rs`, `tests/m42/temel/` | — | ✅ dalda |
| 2 | [gorev-02.md](gorev-02.md) | kör test takımı: sözleşmeden türetilmiş uçtan uca testler | `crates/uncle/tests/m42.rs`, `tests/m42/` (temel/ hariç) | — | ✅ dalda |
| 3 | [gorev-03.md](gorev-03.md) | Görev 2'nin takımını geçirmek, adım ölçümü, `docs/spec.md` | Görev 1'in oturumu | 1, 2 | ✅ dalda (inceleme bekliyor) |

Görev 2, kontratı görmeden yalnız bu sözleşmeden test yazar; böylece testler kontratın çıktısından kopyalanmaz. Dalga 1'in birleştirmesinde Görev 2'nin bazı testleri kırmızı kalabilir; PM birleşik dalı `main`'e almadan Görev 3'e (Görev 1'in oturumuna) verir.
