# M4 — Türler kontrat olarak — tasarım

Tarih: 2026-12-11 · Durum: **kullanıcı tarafından onaylandı** (2026-12-11) · **M4 tamam** (2026-12-12)

> **Durum (M4 tamam).** §1 maddeleri karşılandı:
> 1. `tests/m43/sha256` (`contracts = [types, while, for]`, `@sys`) `"abc"` için
>    `ba7816bf…f20015ad` basar; boş girdi ve 56 baytlık FIPS örneği de `hashlib` ile aynı.
> 2. `tests/m43/index_header`: `IndexHeader` bir tampondan okunur; iç içe yapı ve dizi
>    ofsetleri `tests/m43/yerlesim` ve `m43_temel` testlerinde elle hesaplanmış değerlerle doğrulanır.
> 3. Tür hataları kontratın E0045'iyle, hatalı ifadenin konumunda (`m42`, `m43` takımları).
> 4. Katman farkları: türsüz fonksiyon `@metal`'de geçer, `@sys`'te reddedilir; `@app`'te işaretçi
>    aritmetiği ve tamsayı ↔ işaretçi `as` reddedilir.
> 5. Bayt özdeşliği: `bayt_ozdes_types`, `tests/m42/bayt_ozdes`.
> 6. `types` yokken tür işareti E0052 + ipucu (M4-1).
>
> Görev dizinleri: [M4-1](../plans/m4/), [M4-1b](../plans/m4-interim/), [M4-2](../plans/m4-2/),
> [M4-3](../plans/m4-3/). Uygulamada eklenenler (`&` sonek zinciri, `meta.name_text`,
> `peek_symbol`/`skip_newlines`) M4-3 `00-shared.md` "Dalga 1'den eklemeler"de; dilin bugünkü
> tanımı `docs/spec.md`.

Üst belge: [uncle-design/04-contract-model.md](uncle-design/04-contract-model.md) (§4).
Bu belge §4'ü M4 için somutlaştırır. §4 ile çelişirse §4 kazanır; çelişki buraya
yazılır.

> "Kullanıcı kararı" diye işaretli olanları kullanıcı söyledi. "Mühendis
> önerisi" olanlar gerekçeleriyle yazıldı ve itiraza açıktır.

---

## 1. Amaç ve bitiş ölçütü

Erkin'in ilk büyük müşterisi **Thomas** adlı bir VCS'tir (git benzeri). Thomas
dilden şunları ister:
- SHA-256 için 32 bitlik, taşınca başa saran aritmetik;
- dosya başlıkları ve `stat` için alan yerleşimi belli yapılar;
- bayt ve sözcük dizileri.

M4 bunları verirken **çekirdeği türsüz bırakır**: türler `types` adlı bir
kontrattır, türlü program türsüz çekirdeğe iner. Çekirdeğe eklenen tek şey,
yeni biçimleri okuyabilmesi ve bir yığın tamponu ilkelidir (§4).

`types` kontratı kendi kodunda `uses [while, for]` der.

M4 bitti sayılır, eğer:

1. `contracts = [types, while, for]` diyen, türlerle yazılmış bir SHA-256
   uygulaması `"abc"` girdisinin özetini doğru hesaplar:
   `ba7816bf 8f01cfea 414140de 5dae2223 b00361a3 96177a9c b410ff61 f20015ad`.
   Program özeti stdout'a onaltılık yazar.
2. Bir `struct IndexHeader { magic: u32, version: u32, count: u32 }` bir
   tampondan okunur, alanları doğru değerleri verir; `struct` içinde `struct`
   ve dizi alanları doğru ofsetlerdedir (ofsetler testte elle hesaplanır).
3. Tür hataları kontratın teşhisiyle, **hatalı ifadenin konumuyla** reddedilir
   (ör. `u64`'ü `u32` değişkene `as`'sız atamak).
4. Katman farkları çalışır: aynı türsüz fonksiyon `@metal`'de kabul edilir,
   `@sys`'te "parametre türü yazılmalı" teşhisiyle reddedilir (§6).
5. Tür işareti olmayan bir program, `contracts = []` ile ve
   `contracts = [types]` ile bayt bayt aynı ikiliyi üretir.
6. `types` listede yokken `let x: u32 = 1` → teşhis + ipucu
   (*"tür işaretini anlamlandıran bir kontrat yok; config.erkin'deki
   `contracts` listesine `types` eklemeyi unuttun mu?"*).

## 2. Kullanıcı kararları (2026-12-11)

- **Sözdizimi:** ad önce, tür sonra. `let x: u32 = 5`, `fn f(a: u32) -> u64`.
  İşaretçi `*T`, adres alma bugünkü gibi `&x`.
- **Katılık:** katı, ama yerel değişkenlerin türü çıkarılır. Parametre ve dönüş
  türü yazılır. Genişletme otomatiktir; daraltma ve işaret değişimi `as` ister.
  Taşma başa sarar, çalışma anı denetimi yoktur.
- **Çekirdek türsüz kalır;** tür kontratını eklemeyen proje bugünkü gibi çalışır.
- **`struct`:** C yerleşimi (yazıldığı sıra, doğal hizalama). Erişim `h.count`;
  `h` yapı da olsa işaretçi de olsa aynı yazılır.
- **Diziler:** `[u32; 64]`, erişim `x[i]`, sınır denetimi yok.
- **Katmana göre farklı davranış** (kullanıcı fikri, ayrıntısı §6'da mühendis
  önerisi).

## 3. Yaklaşım — mühendis önerisi

**Tür denetimi ve türlü indirme, Erkin ile yazılmış `types` kontratının
`program(prog)` kancasında koşar.** Çekirdek yeni biçimleri yalnız **okur**
(§4); anlamını kontrat verir. Kancadan sonra çekirdek dışı bir düğüm kalırsa
çekirdek onu adıyla reddeder.

Gerekçe: §4'teki ilke ("derleyici agnostik, karakteri kontrat verir") ve
kullanıcının "stdlib dayatma" kaygısı. Tür kuralları Rust'ta yazılırsa her
proje onları taşır ve değiştiremez; kontratta yazılırsa bir proje
`types extends types` ile kuralları değiştirebilir (ör. kendi katman tablosu).

Elenenler:
- **Rust'ta tür motoru, kontrat yalnız politika verir.** Hızlı ve kolay ama
  türleri çekirdeğe gömer; ilkeye ters.
- **Tablo güdümlü türler** (kontrat `u32 = 4 bayt, işaretsiz` gibi tablolar
  bildirir, Rust motoru uygular). Ara yol; ama `struct` ve katman kuralları
  tabloya sığmaz, motor yine büyür.

Bedeli: tür denetleyicisi **türsüz çekirdek Erkin ile** (artı `while`/`for`)
yazılır. Büyük bir kontrat olacak; aynı zamanda meta-VM'in en ağır sınavıdır.

## 4. Çekirdek dilbilgisine eklenenler — mühendis önerisi

Çekirdek bunları **okur ve AST'te tutar, anlamlandırmaz**. Hiçbir `program`
kancası onları kaldırmazsa `lower` adıyla reddeder (§8).

| Biçim | Nerede | AST |
|---|---|---|
| `ad: T` | `let`, parametre, `static` | tanıma eklenen tür ifadesi |
| `-> T` | fonksiyon imzası, `)`'dan sonra | `FnDef.ret` |
| `e.ad` | ifade, atama hedefi | `Expr::Field` |
| `e[i]` | ifade, atama hedefi | `Expr::Index` |
| `e as T` | ifade; `as` çekirdek anahtar kelimesi olur | `Expr::Cast` |
| `a / b`, `a % b` | ikili işleç (`*` ile aynı öncelik) | `BinOp::Div`, `BinOp::Rem` |
| üst seviye kontrat kelimesi (`struct ...`) | dosya düzeyi | `Program.decls` |

**Tür ifadesi dilbilgisi:** `T := ad | *T | [T; N]` (N tamsayı literali).
Yeni belirteçler: `:`, `->`, `;` (yalnız `[T; N]` içinde).

`/` ve `%` bugün E0006 ile reddediliyor; artık okunur ve tür kontratı
anlamlandırır (işaretsizde `udiv`/`urem`, işaretlide `sdiv`/`srem`). `!`
çekirdek dışında kalır.

**Üst seviye kontrat biçimleri:** M3'te kontrat kelimeleri yalnız deyim
konumundaydı. M4'te kontrat kelimesi dosya düzeyinde de olabilir. Kontratın
`parse` kancası okur; sonuç bir **bildirim** olarak `Program.decls`'e girer ve
yalnız `program` kancası görür. `lower` kancası üst seviyede çağrılmaz.

**Yeni çekirdek ilkeli: `let ad[N]`.** Yığında N baytlık sıfırlı tampon; `ad`
adresidir (`static ad[N]`'nin yerel eşi). Gerekçe: yerel `struct` ve diziler
bir yere sığmalı; heap kontratı gelene kadar tek yer yığındır. Bu çekirdeğe
yeni bir ilkel ekler; **kullanıcı onayı gerekir**.

## 5. `program` kancası ve meta AST API'si — mühendis önerisi

- Kontrat `program(prog)` yazabilir. Bütün dosya okunup deyim genişletmeleri
  bittikten sonra, katman kuralından ve `lower`'dan önce koşar.
- Birden çok kontratta varsa config'teki sırayla koşar; her biri öncekinin
  sonucunu görür.
- `extends` zincirinde öbür kancalar gibi kalıtılır; `base.program(p)`
  çağrılabilir.
- Adım sınırı: bir `program` çağrısı tüm programı dolaştığı için **200M adım**
  (öbür kancalar 10M kalır). Ölçülüp gerekirse planda değişir.

Meta API'ye eklenenler (adlar plan aşamasında kesinleşir):

| Grup | Fonksiyonlar | Anlam |
|---|---|---|
| Gezinme | `items(p)` · `is(h, "tür")` · `child_count(h)` · `child(h, i)` | Düğümleri genel bir ağaç olarak dolaşır. `is` 1/0 döner; tür adları belge ile birlikte tabloya yazılır (`fn`, `let`, `field`, `index`, `cast`, `binary`, `type_ptr` …). |
| Okuma | `int_value(h)` · `name_eq(h, "ad")` · `op_eq(h, "/")` · `type_of(h)` · `span_of(h)` | Literal değeri, ad ve işleç karşılaştırması, tanımın tür ifadesi. |
| Yazma | `replace(h, x)` | Düğümü yerinde değiştirir; tür denetleyicisinin tek yeniden yazma aracı. |
| Tablo | `map()` · `map_get(m, k)` · `map_set(m, k, v)` · `map_has(m, k)` | Anahtar tamsayı, ad tutamacı ya da dize olabilir; adlar metinle karşılaştırılır. Sembol tablosu ve `struct` tanımları için. |
| Bağlam | `layer()` | Dosyanın katmanı: 0 `@metal` … 3 `@script`. Katman yazılmamışsa config'teki. |

M3'teki kurucular (`int`, `binary`, `call`, `let` …) aynen kalır; yükleme ve
saklama için `load(w, adr)`/`store(w, adr, v)` kurucuları eklenir.

## 6. `types` kontratı

### 6.1 Türler

- **Tamsayılar:** `u8 u16 u32 u64 i8 i16 i32 i64`.
- **`word`:** türü yazılmamış her şey. 64 bit, işaretsiz davranır. Çekirdek
  değerinin kendisidir.
- **İşaretçi** `*T`, **dizi** `[T; N]`, **yapı** `struct Ad { alan: T, ... }`.
- `bool` yok; karşılaştırma `word` üretir, `if` her tamsayıyı kabul eder
  (bugünkü gibi `!= 0` doğrudur).

### 6.2 Tamsayı anlamları

- **Taşma başa sarar:** `u32` işlemden sonra `& 0xFFFFFFFF` ile kırpılır;
  `i32` işaretle genişletilir (`(x << 32)` sonra `sar 32`). `u64`/`i64`/`word`
  kırpılmaz.
- **İşaretli karşılaştırma** `slt`/`sle` ile; `>`/`>=` işlenenleri çevirerek.
- **Bölme:** işaretsizde `udiv`/`urem`, işaretlide `sdiv`/`srem`.
- **Kaydırma:** sağa kaydırma işaretlide `sar`. Kaydırma miktarı türün bit
  genişliğine göre maskelenir (`u32`'de `& 31`). Bu, x86'nın 32 bit
  komutlarıyla ve Rust'ın `wrapping_shl`'iyle aynıdır.
- **Literaller** bağlamdan tür alır (`let x: u32 = 5` → `u32`); bağlam yoksa
  `u64`. Türe sığmayan literal teşhistir.
- **Çağrılar:** argümanlar parametre türüne, `return` değeri dönüş türüne
  aynı kurallarla denetlenir. Türsüz (`word` dönen) fonksiyon çağrısı `word`
  üretir.
- **Örtük genişletme:** yalnız değer kaybolmayan yönde (`u8 → u32`,
  `i8 → i32`, `u8 → i16`). Öbür her geçiş `as` ister.
- **`as`:** tamsayılar arasında kırpar ya da genişletir; tamsayı ↔ işaretçi
  (katmana bağlı, §6.4).

### 6.3 Yapılar, diziler, işaretçiler

- **Yerleşim:** C kuralı. Her alan kendi hizasına yuvarlanır; yapının boyutu
  en büyük hizanın katıdır. Dizinin hizası eleman hizası, boyutu `N × eleman`.
- **Yer:** `let h: IndexHeader` → `let h$[boyut]` (§4); `static h: H` →
  `static h[boyut]`. Türlü skaler `static sayac: u32` da olur: okuma ve yazma
  `load`/`store`'a iner.
- **Erişim:** `e.f` (e yapı ya da yapıya işaretçi) ve `e[i]` (e dizi ya da
  işaretçi) adres hesabına iner: `taban + ofset`, `taban + i × boyut`.
  - Alan skalerse `loadN`/`storeN`; yapı ya da diziyse adres döner (iç içe
    erişim böyle zincirlenir).
  - Okuma `u8/u16/u32` için sıfırla, `i8/i16/i32` için işaretle genişletir.
- **`&h`:** `h` yapı ya da diziyse `*H` döner.
- **İşaretçi aritmetiği:** `p + n`, `n × boyut(T)` kadar ilerler (C kuralı).
- M4'te **yok:** bütün yapıyı kopyalama/atama, yapıyı değerle parametre ya da
  dönüş olarak geçirme (işaretçi geçirilir), yapı içinde metot.

### 6.4 Katmanlara göre davranış — mühendis önerisi

| | `@metal` | `@sys` | `@app`, `@script` |
|---|---|---|---|
| Parametre ve dönüş türü | isteğe bağlı; yazılmazsa `word` | zorunlu | zorunlu |
| `word` → türlü değer | örtük | `as` ile | `as` ile |
| Tamsayı ↔ işaretçi `as` | serbest | serbest | yasak |
| İşaretçi aritmetiği (`p + n`) | serbest | serbest | yasak; `p[i]` kullanılır |
| Taşma, sınır | sarar, denetim yok | aynı | aynı (M5'te profille denetim) |

Gerekçe: `@metal` assembly'ye en yakın katmandır, türsüz eski kodla yan yana
yaşamalı. `@app` uygulama katmanıdır; adres uydurma ve ham işaretçi
aritmetiği orada hata kaynağıdır. Tablo kontratın içinde bir fonksiyondur;
bir proje `types extends types` ile kendi tablosunu yazabilir.

Thomas dosya ve sistem çağrısı kullandığı için `@sys` katmanında yazılır.

## 7. Konumlar ve teşhisler

- Tür hataları `meta.error(h, ...)` ile, **hatalı düğümün konumuyla** verilir
  (E0045, kontrat adıyla — M3 kuralı). Mesajlar Türkçe ve somut:
  *"`u64` değeri `u32` değişkene atanamaz; daraltmak için `as u32` yaz"*.
- `replace` ile kurulan düğüm, değiştirdiği düğümün konumunu alır; böylece
  `lower` teşhisleri de doğru satırı gösterir.

## 8. Yeni çekirdek teşhisleri

Numaralar plan aşamasında verilir (E0052'den başlar).

- Tür işareti, `->`, `as`, `/`, `%`, `.`, `[]` `program` kancalarından sonra
  hâlâ duruyorsa: hangisi olduğu ve **ipucu** (`types` kontratını listeye
  eklemeyi unuttun mu?).
- Üst seviye bildirim kaldıysa: kelime ve sahibi kontrat.
- `let ad[N]`: N sıfırdan büyük tamsayı literali değilse (E0039'un yerel eşi).
- `program` kancası adım sınırını aşarsa: E0042 (mevcut).

## 9. Aşamalar — mühendis önerisi

M4 büyük; üç alt aşamaya bölünür, her biri kendi dalgalarıyla:

1. **M4-1 Çekirdek altyapı:** §4 dilbilgisi ve AST, `let ad[N]`, `program`
   kancası, §5 meta API'si, §8 teşhisleri. Ölçüt: elle yazılmış küçük bir
   `program` kontratı `a / b`'yi `udiv(a, b)`'ye çevirir ve program çalışır.
2. **M4-2 Tamsayı türleri:** `types` kontratının tamsayı, `word`, `as`, `/`,
   `%` ve katman kısmı. Ölçüt: §1 madde 3, 4, 5, 6.
3. **M4-3 Yapı, dizi, işaretçi:** `struct`, `[T; N]`, `*T`, `e.f`, `e[i]`.
   Ölçüt: §1 madde 1 ve 2 (SHA-256 ve `IndexHeader`).

## 10. M4'te olmayanlar

- **Heap**, uzunluğu değişen tamponlar ve dilimler (ayrı kontrat, sonra).
- **İlk değerli `static`** (`static K: [u32; 64] = [...]`). SHA-256 testi K
  tablosunu başta 64 atamayla doldurur. İlk değerli veri ELF'te yeni bir
  segment ister; Thomas ilerledikçe ele alınır.
- `bool`, `struct` kopyalama, değerle `struct` geçirme, metotlar (`a.b()`),
  generics, `packed` yerleşim.
- Taşma ve sınır denetimi (M5 profilleri).
- Büyük sonlu (big-endian) okuma yardımcıları: kütüphane fonksiyonu olarak
  Thomas'ta yazılır, dil özelliği değildir.

## 11. Kurucuya bırakılanlar

- AST'te tür ifadesinin ve bildirimin veri yapısı.
- Meta API'deki tür adlarının tam listesi ve fonksiyon adlarının son hali
  (§5 tablosunun anlamını koruyarak).
- `types` kontratının iç düzeni (yardımcı fonksiyonlar, tabloların tutuluşu).
- Teşhis metinlerinin kelimesi kelimesine hali.

## 12. Ara aşama M4-1b: kontrat yazmayı kolaylaştırmak (2026-12-11)

M4-1'in uçtan uca görevinde kontratlar gerçekten Erkin ile yazıldı ve meta
API'nin büyük `types` kontratını gereksiz zorlaştıracak eksikleri görüldü.
M4-2'den önce şunlar eklenir:

- **`&&` ve `||` çekirdeğe girer (kullanıcı kararı, 2026-12-11; M2'deki
  "çekirdekte yok" kararını bu iki işleç için değiştirir).** Kısa devreli:
  sol taraf sonucu belirlerse sağ taraf hesaplanmaz. Sonuç 0 ya da 1.
  Öncelik: `||` en düşük, `&&` ondan bir yüksek, ikisi de karşılaştırmanın
  altında. Kontrat kodunda da geçerlidir. `!` çekirdek dışında kalır
  (`x == 0` yazılır). Elenen: çekirdek yalnız okur, kontrat anlamlandırır —
  program kancası kontratları kontrat kodunun içinde çalışmadığı için
  `types` kontratını yazarken işe yaramazdı.
- **Meta API (mühendis önerisi):** düğüm türünü ve işlecini sayı olarak
  okuyan `kind(h)`/`op(h)` (ve okunabilirlik için `kind_code("ad")`/
  `op_code("+")`), tablonun anahtarlarını ekleme sırasıyla veren
  `map_keys(m)`, üst düğümü veren `parent(h)`.
- **Teşhis temizliği:** kontrat hatalarının ayrıntı metinleri `erkin_meta`
  ve `erkin_core` içinden `diag.rs`'teki adlı kuruculara taşınır (CLAUDE.md
  kuralı). Kodlar değişmez.
- **Hız ölçümü:** meta-VM'in saniyedeki adım sayısını ölçen, isteğe bağlı
  koşan tekrarlanabilir bir sınama.

Bu aşamada **olmayanlar:** dize birleştirme ile ad türetme (`new_name`
yetiyor; M4-2'de gerçek ihtiyaç görülürse), yalnız `parse` kancalı kontrat
(boş `lower` yazmak yetiyor), `replace`'in yeni tutamaç döndürmesi (`h` zaten
yeni düğümü gösterir; belgede yazılı).
