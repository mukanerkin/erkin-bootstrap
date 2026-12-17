# Erkin dil tanımı (Basamak 0)

Bu belge dilin **bugünkü** halini anlatır. Gerekçeler ve gelecek plan için
[tasarım belgesine](superpowers/specs/uncle-design/README.md) bakın (§5 çekirdek dil: `05-core-language.md`, §6 uncle: `06-uncle.md`).
Burada olmayan her şey **teşhisle reddedilir**; sessizce yok sayılmaz.

## Kaynak ve proje

- Proje: `src/<ad>.erkin` (giriş), öteki `src/**/*.erkin` dosyaları (M5, B1; bkz. **Çok dosyalı projeler**),
  `src/config.erkin`, `src/contracts/` (proje kontratları), `tests/*.erkin`.
- `config.erkin`: `layer`, `target = x86_64-linux-elf | vm` (B0, bkz. **Meta-VM'de koşturma**), `profile = none`, `contracts = [ad, "yol.erkin", ...]` (bkz. Kontratlar).
- Dosyanın başında en fazla bir `@metal | @sys | @app | @script` satırı. Katman **dosya başınadır** (M5).
  Config katmanı, dosyaların (ve kontratların) en yüksek katmanından küçük olamaz (E0011; teşhis o dosyayı
  gösterir). `uncle compile ... with layer:X` config'i ezer.
- Yorum: `//` satır sonuna kadar. Deyimler satır sonuyla biter; aynı satırda iki deyim E0005.

## Sözdizimi (M2 çekirdeği)

Anahtar kelimeler: `fn let return if else label goto static raw clobbers as use pub const break continue`
(son üçü B1.5).

```
static buf[256]            // üst seviye; BSS'te bayt tamponu, ad = adres
static t[4] = [1, 2, 3]    // ilk değerli (M5): veri segmentinde, eksik baytlar sıfır
const W = 64               // adlı sabit (B1.5): derlemede yerine konur; `pub const` de olur
use a, b/c                 // dosya başında (M5; dizinli yol B1), bkz. Çok dosyalı projeler
pub fn f() { ... }         // başka dosyalara açık (M5); `pub static` de olur
fn ad(p1, p2) { ... }      // fonksiyon; main parametresiz olmalı
let x = ifade              // yerel tanımı
x = ifade                  // atama
return ifade
if c { ... }               // c != 0 doğrudur
if c { ... } else { ... }  // `else` kapanan `}` ile aynı satırda
if c { ... } else if d { ... } else { ... }
label top                  // etiket: fonksiyon kapsamlı
goto top                   // ileri ya da geri; if bloğundan dışarı atlamak serbest
raw [0x0f, 0x31] clobbers [rax, rdx]   // ham bayt; clobbers zorunlu
let buf[64]                // yerel tampon (M4-1): yığında 64 bayt, sıfırlı; ad = adres
ifade                      // ifade deyimi
break                      // döngüden çık (B1.5; anlamını `while`/`for` verir)
continue                   // döngünün sonraki turuna geç (B1.5; aynı)
```

Döngü yapısı çekirdekte yoktur; döngüler `label`/`goto`/`if` ile ya da kurulumla gelen `while`/`for`
kontratlarıyla (aşağıda) yazılır. Config'te listelenmemiş bir kontrat kelimesi (`while`, `for` vb.) E0006 ile
reddedilir ve ipucu verir: *config.erkin'deki `contracts` listesine eklemeyi unuttun mu?*

### Çekirdek okur, kontrat anlamlandırır (M4-1)

Çekirdek aşağıdaki biçimleri **okur ve AST'te tutar ama anlamlandırmaz**. Anlamlarını bir kontratın `program`
kancası verir (M4-2'de `types` kontratı). Kancalar bittikten sonra hâlâ duran her biri adıyla, kendi konumunda
reddedilir:

| Biçim | Nerede | Kontrat yoksa |
|---|---|---|
| `ad: T` | `let x: u32 = 1`, `let x: u32` (değersiz), parametre `fn f(a: u32)`, `static s: u64` | E0052 |
| `-> T` | fonksiyon imzası, `)`'dan sonra: `fn f(a) -> u64 { … }` | E0052 |
| `e.ad` | ifade; atama hedefi `e.ad = v` | E0053 (`.` alan erişimi) |
| `e[i]` | ifade; atama hedefi `e[i] = v` | E0053 (`[]` indeks) |
| `e as T` | ifade | E0053 (`as` dönüşümü) |
| `&ad.f`, `&ad[i]`, `&ad.f[i].g` | ifade: alan/eleman adresi (M4-3) | E0053 (`&` alan/indeks adresi) |
| `a / b`, `a % b` | ikili işleç | E0006 |
| üst seviye kontrat kelimesi (`sabit X = 1`) | dosya düzeyi; kontratın `parse` kancası okur | E0054 (kelime ve kontrat) |
| `break`, `continue` (B1.5) | deyim; satır sonu ya da `}` ile biter | E0073 (döngü dışında; `while`/`for` ipucu) |

Tür ifadesi: `T := ad | *T | [T; N]` (N tamsayı literali). Yeni belirteçler `:`, `->`, `;` (yalnız `[T; N]`
içinde), `.`, `[`, `]`. İpuçları *config.erkin'deki `contracts` listesine `types` eklemeyi unuttun mu?* der.
`&` bir ad ya da adla başlayan alan/indeks zinciri alır (`&a.b[2]`); zincirin anlamını kontrat verir, yalnız adlı
`&x` çekirdekte anlamlıdır. `a.f(…)` (yöntem çağrısı) çekirdekte yoktur (E0006). Kontrat dosyasında `meta.x(…)`/`base.x(…)` eskisi gibidir;
`0..10` aralığı (for kontratı) `.` alan erişimi sayılmaz.

### İfadeler ve öncelik

Tamsayı (ondalık, `0x…`, `0b…`; u64 sınırı), karakter sabiti (`'a'`, B1.5; aşağıda), dize (`"…"`;
kaçışlar `\n \t \\ \" \0`), ad, çağrı, `&ad`, parantez. Operatör önceliği, **düşükten yükseğe**:

| Seviye | Operatörler | Not |
|---|---|---|
| 1 | `\|\|` | mantıksal veya, kısa devreli (M4-1b) |
| 2 | `&&` | mantıksal ve, kısa devreli (M4-1b) |
| 3 | `== != < <= > >=` | **zincirlenmez** (`a < b < c` E0005); 0/1 üretir |
| 4 | `\|` | |
| 5 | `^` | |
| 6 | `&` | |
| 7 | `<< >>` | |
| 8 | `+ -` | |
| 9 | `* / %` | `/ %` yalnız okunur (yukarıda) |
| 10 | `e as T` | soldan, tekrarlanabilir: `-x as u32` = `(-x) as u32` |
| 11 | tekli `-` `~` `&ad` | `&ad.f`, `&ad[i]`: bütün zincirin adresi |
| 12 | sonek `e.ad` `e[i]` | en sıkı |

Aynı seviyede soldan birleşir. Bu C'den farklıdır: bit işleçleri karşılaştırmadan sıkıdır, bu yüzden
`a & 1 == 0` ifadesi `(a & 1) == 0` demektir; `a < b && c < d` ise `(a < b) && (c < d)`.
`/` ve `%` okunur ama anlamlarını bir kontrat verir (yoksa E0006). `!` çekirdekte yoktur (E0006); `x == 0` yazılır.

**`&&` ve `||` (M4-1b):** sonuç 0 ya da 1'dir (sıfır olmayan her değer doğrudur). Kısa devrelidir: `a && b`'de
`a` 0 ise, `a || b`'de `a` sıfırdan farklıysa `b` hiç hesaplanmaz (yan etkileri de olmaz). İfadenin her yerinde
geçerlidir (çağrı argümanı, `let`, `return`, iç içe parantez) ve kontrat kodunda da aynı anlamı taşır.
Belirteç en uzun eşleşmeyle okunur: `a&&b` mantıksal ve'dir; bit-ve ile adres almak için boşluk gerekir: `a & &x`.
Çekirdek optimizasyon yapmaz: sabit katlama yoktur, `2 + 3` çalışma anında toplanır
(`len("…")` dize sabitinin özelliğidir, istisna değildir).

### Karakter sabiti, `const`, çok satırlı liste (B1.5)

**Karakter sabiti.** `'x'` bir tamsayı literalidir (`'a'` = 97, `'\n'` = 10); tamsayı literalinin geçtiği her yerde
geçer (`static` ilk değeri, `raw`, `match` deseni, `const` değeri) ve `types` kontratında literal kuralına girer
(`let c: u8 = 'a'`). İçerik tek bir basılabilir ASCII baytıdır (0x20–0x7E) ya da kaçış: dizedekiler
(`\n \t \\ \" \0`) ve `\'`. `\r`, `\v`, `\f`, `\xNN` yoktur (E0003). Boş `''`, kapanmamış, birden fazla
karakter, tek baytı aşan (`'ü'`) ya da basılamayan bayt (sekmenin kendisi) **E0071**, konum açılış tırnağı.
Dizenin içindeki `'` etkilenmez.

**`const`.** Yalnız üst seviyede: `const AD = değer`, `pub const AD = değer`. Değer tamsayı literali, karakter
sabiti, `-literal` ya da başka bir `const` adıdır; işlem yoktur (çekirdek hesap yapmaz). Aksi, `const` döngüsü,
fonksiyon gövdesinde ya da kontrat dosyasında `const` **E0072**.
- Kullanım: ifadede, `static ad[N]`, `let ad[N]` ve tür ifadesinde `[T; N]` boyutu olarak (boyut sıfırdan büyük
  değerli bir `const` olmalı; aksi E0039).
- Çekirdek `const` adlarını **birleştirmede, `program` kancalarından önce** değerleriyle değiştirir ve tanımları
  siler: `program` kancaları `const` görmez, yerinde literal görür (`-literal` `unary` `-` + `int` olarak).
  `parse`/`lower` kancaları kaynak okunurken koştuğu için adı (`name`) görür; değeri sonradan yerine konur.
- Görünürlük M5 kurallarıyla (`pub`, `use`, E0058–E0061); dosyaya özel `const` adları başka dosyadakilerle
  çakışmaz. Yerel ad ile çakışma E0008. Atama ve `&` **E0036** (mesaj `const`'u anar).
- Kullanılmayan `const` ikiliye hiçbir şey eklemez; `const` ile yazılan değer literal ile yazılanla **aynı
  ikiliyi** üretir.

**Çok satırlı liste.** Çekirdeğin okuduğu köşeli parantezli listelerde (`static ad[N] = [...]`, türlü `static`
ilk değeri, `raw [...]`, `clobbers [...]`) `[` ile `]` arasındaki satır sonları ve yorumlar yok sayılır; sondaki
virgül serbesttir. Liste dışında satır sonu deyim bitirmeye devam eder.

```
const FONT_BOYUTU = 80
static FONT: [u8; FONT_BOYUTU] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0,   // 0
    0x20, 0x60, 0x20, 0x20, 0x70,   // 1
    …
]
```

### Anlamlar

- Tek değer türü 64 bit tamsayıdır; dize değeri rodata adresidir (NUL ile biter).
- **İşaretsiz anlam:** `+ - * & | ^ ~ - >> << < <= > >=` hepsi işaretsizdir.
  `(0 - 1) < 1` sonucu **0**'dır (0 - 1 = 2^64 - 1). İşaretli olanlar adla yazılır:
  `slt(a,b)`, `sle(a,b)`, `sar(a,n)`, `sdiv(a,b)`, `srem(a,b)`. `slt(0 - 1, 1)` sonucu **1**'dir.
- Karşılaştırma `cmp` + `setcc` ile 0/1 üretir, dal yaymaz.
- **Kaydırma maskesi:** miktar x86 kuralıyla 64'e göre maskelenir (`n & 63`): `1 << 64 == 1`,
  `1 << 65 == 2`. `>>` mantıksaldır (`(1 << 63) >> 63 == 1`); aritmetik olanı `sar`'dır.
- **Sıfıra bölme:** `udiv urem sdiv srem` çalışma anında 0'a bölünce CPU tuzağı (SIGFPE) olur;
  derleyici denetlemez. `uncle run` bunu **136** (128+8) çıkış koduyla raporlar.
- `load8/16/32/64(adr)` küçük-sonlu okur ve **sıfırla genişletir** (`load8` bir 0xFF baytını 255 yapar).
  `store8/16/32/64(adr, v)` `v`'nin düşük baytlarını yazar ve **değer üretmez**; ifade içinde kullanımı E0034.
- `&x` yerelin (ya da parametrenin) yığın adresidir. `static` adı zaten adrestir: atanamaz, `&` alınamaz (E0036).

### Yerleşik adlar

Anahtar kelime değildir ama kullanıcı fonksiyonu ya da değişken olarak tanımlanamaz (E0008):
`syscall len load8 load16 load32 load64 store8 store16 store32 store64 udiv urem sdiv srem sar slt sle argc argv`.

- `syscall(nr, a0..a5)`: Linux syscall, dönüş `rax` (en çok 6 argüman, E0014).
- `len("…")`: dize sabitinin **bayt** sayısı (`len("ü")` = 2). Yalnız dize sabiti alır (E0013).
- `argc()`: komut satırı argüman sayısı (program adı dahil, boş çağrıda 1).
- `argv(i)`: `i`. argümanın NUL ile biten dizesinin adresi.
- `raw [b, …] clobbers [r, …]`: baytlar olduğu gibi gömülür (0..=255, aksi E0037). Bozulan yazmaçlar
  bildirilir; bilinmeyen ya da `rsp`/`rbp` E0038 (çerçeve onlara dayanır).
- `static ad[N]`: N sıfırdan büyük tamsayı literali (E0039); BSS'te sıfırlı.
- `static ad[N] = [b0, b1, …]` (M5): ilk değerli static. Her öğe 0..=255 tamsayı literali, öğe sayısı N'yi
  aşamaz (ikisi de E0064, konum taşan öğe); eksik kalan baytlar sıfırdır, boş liste `[]` geçerlidir. Değerler
  ikilinin **veri segmentinde** (dosyadan yüklenen `R|W`) durur; yazılabilir, ad yine adrestir. Liste birden
  çok satıra yayılabilir (B1.5, yukarıda). Türlü biçimi `types` kontratı verir (aşağıda).
- `let ad[N]`: yığında ⌈N/8⌉ ardışık yerel yuva; `ad` en düşük adrestir, **8'e hizalıdır**. Bildirim noktasında
  sıfırlanır; döngüde ve her fonksiyon girişinde yeniden. N sıfırdan büyük tamsayı literali ya da `const` olmalı (E0039).
  `static` gibi adı zaten adrestir: atanamaz, `&` alınamaz (E0036). Meta-VM'de de çalışır (kontrat kodunda
  `let t[16]` + `load64`/`store64`).

## Çok dosyalı projeler (M5)

```
// src/nesne.erkin
@sys
use ozet, dosya

pub fn nesne_yaz(yol: *u8) -> i64 {
    let h = ozet_hesapla(yol)          // `ozet` dosyasının pub fonksiyonu
    return yardimci(h)
}

fn yardimci(h: u64) -> i64 { ... }     // yalnız bu dosyada görünür
```

**Proje düzeni.** Proje `src/` altındaki `.erkin` dosyalarından oluşur, **alt dizinler dahil** (B1); kökteki
`src/config.erkin` ve `src/contracts/` bunun dışındadır. **Modül adı = `src/`'ye göreli yol**, uzantısız ve `/`
ayraçlı (`src/nesne.erkin` → `nesne`, `src/third_party/foo/bar.erkin` → `third_party/foo/bar`). Her dosya ve dizin
adı tanımlayıcı kuralına uymalı; `.erkin` dışı dosya ya da adı tanımlayıcı olmayan dosya/dizin E0063 ile reddedilir
(yol mesajda). Giriş dosyası `src/<proje>.erkin`'dir; bu yüzden proje adı da tanımlayıcıdır (`uncle new` başka adı
E0032 ile reddeder ve `-` yerine `_` önerir). Derlemede `src/` altındaki **bütün** dosyalar ayrıştırılır ve denetlenir
(kullanılmayanlar dahil); tek dosyalı proje bayt bayt M4'teki ikiliyi üretir.

**`use a, b/c`.** Dosyanın başında, `@katman` satırlarından sonra, en fazla bir satır (aksi E0055; fonksiyon içinde de
E0055). Öğe `ad ('/' ad)*` biçimindedir, `/` parçalara bitişik yazılır; `..`, boş parça (`a//b`), baştaki ya da
sondaki `/` ve parçalar arasında boşluk E0055. Yol **her zaman projenin `src/` köküne göre** çözülür (yazan dosyanın
dizinine göre değil): aynı `use` satırı her dosyada aynı dosyayı gösterir. Dosya kendini `use` ederse E0057. Döngü
serbesttir (`a` `b`'yi, `b` `a`'yı kullanabilir; dosyalar arası özyineleme olur).

**Kütüphane araması (B1, "CI4'teki gibi").** `use` yolu sırayla aranır, ilk bulunan kazanır:

1. `<proje>/src/<yol>.erkin`
2. `$ERKIN_HOME/lib/<yol>.erkin` (yoksa `~/.erkin/lib/<yol>.erkin`)
3. `$UNCLE_LIB_DIR/<yol>.erkin` (yoksa `<uncle ikilisinin dizini>/lib/<yol>.erkin`)

Resmi kütüphane (`text`, `io`, `args`, `rand`, `time`) uncle ile gelmez; `erkin-contracts` deposundadır ve
`~/.erkin`'e (ya da `$ERKIN_HOME`'a) klonlanınca 2. kademeden bulunur (bkz. **Resmi paketler**).

Hiçbirinde yoksa E0056; mesaj aranan bütün yolları sırayla listeler. **Proje kazanır:** aynı yol hem projede hem
kütüphanede varsa projedeki seçilir. Sessiz kalmasın diye `uncle check` kütüphaneden gelen ve kütüphanedekini ezen
her modül için `module <yol> → <dosya>` satırı basar (kontrat satırlarından sonra; proje dosyası köke göreli,
kütüphane dosyası mutlak). Proje dışındaki dosyalar **yalnız `use` ile ulaşılınca** derlemeye girer: kütüphanedeki
kullanılmayan (hatta bozuk ya da `.erkin` olmayan) dosyalar ne derlenir ne denetlenir. Kütüphane dosyasının kendi
`use`'u aynı sırayla çözülür (önce proje). Görünürlük, özel adlar ve dosya başına katman proje dosyalarındaki gibidir;
kütüphane dosyasındaki teşhis dosyanın mutlak yolunu gösterir.

**Görünürlük.** Bir dosya kendi adlarını ve yalnız `use` ettiği dosyaların `pub` adlarını görür. `pub`
`fn` ve `static` önüne, ayrıca üst seviye kontrat bildiriminin önüne (`pub struct`) gelir. `pub` deyim
içinde E0005'tir.

| Durum | Teşhis | Konum |
|---|---|---|
| `use` edilmemiş dosyanın `pub` adı | E0058, ipucu *"`use b` ekle"* | kullanım |
| başka dosyanın özel adı | E0059, *"`gizli` `b` dosyasına özel"* | kullanım |
| iki dosyada aynı `pub` ad | E0060, iki konum (ikincisi mesajda `src/a.erkin:1:5`) | ikinci tanım |
| kendi özel adı, `use` edilen dosyanın `pub` adıyla aynı | E0061 (belirsiz) | özel tanım |
| `main` giriş dosyası dışında ya da `pub main` | E0062 | tanım |

**Özel adlar** dosyaya aittir: iki dosyada aynı adlı özel `fn` ya da `static` çakışmaz. uncle birleştirmede
özel adları içte `$<modül>$<ad>` yapar (lexer `$` kabul etmediği için kullanıcının hiçbir adıyla çakışmaz);
bu, `program` kancalarından **önce** olur, böylece kancalar iki aynı adlı özel fonksiyonu ayırt eder. Kullanıcı
iç öneki görmez: teşhislerde, `{ad}`'da ve `name_text`'te kendi yazdığı ad görünür. `pub` adlar ve giriş
dosyasının `main`'i değişmez. **Kontrat bildirimlerinin adları (`struct` …) yeniden adlandırılmaz**: bildirimin
sahibi kontrattır; görünürlüğünü kontrat dosya kimliğiyle (`file_of`, `is_pub`, `uses_file`) uygular. `types`
kontratında özel yapı yalnız kendi dosyasında görünür, `pub struct` adı proje genelinde tektir ve yalnız onu
`use` eden dosyalarda görünür (bkz. `types` teşhisleri).

**Dosya başına katman.** Her dosyanın `@katman` satırı kendi kodunu bağlar: aynı projede `@metal` dosyası türsüz
parametre yazabilir, `@sys` dosyası yazamaz (`types` her fonksiyonu kendi dosyasının katmanıyla, `layer_of`
ile denetler). `@katman` satırı olmayan dosya config katmanındadır. `meta.layer()` giriş dosyasının
katmanını vermeye devam eder.

**Dosya yollu teşhisler.** Her konum kendi dosyasını taşır; teşhis `--> <proje>/src/nesne.erkin:4:9`
biçiminde doğru dosyayı gösterir — ayrıştırma, kontrat genişletmesi, `program` kancası ve `lower` teşhisleri
dahil.

**`uncle test` ve `use`.** `tests/x.erkin` bir test programıdır ve `src/` dosyalarını `use` edebilir (`use ozet`
`src/ozet.erkin`'i gösterir; test dosyasının iç modül adı `tests:x`'tir, `:` içerdiği için hiçbir `use` yolu onu bulmaz; `use tests/x`
`src/tests/x.erkin`'i gösterir). Test dosyasının `use`'ları da kütüphane aramasından geçer. Giriş
fonksiyonu test dosyasının `main`'idir; giriş dosyasının `main`'i derlemeye girmez. Test modunda yalnız test
dosyasından `use` ile ulaşılan dosyalar ayrıştırılır. Görünürlük kuralları aynıdır.

**Bilinen sınır.** Adı `p?[Lv][0-9]+` biçiminde (`v3`, `L3`, `pv3`, `pL12`) olan özel bir `fn` ya da `static`in
iç öneki (`$<modül>$`) meta katmanında (`{ad}`, `name_text`) gizlenmez: bu adlar kontratların `new_name`/`new_label`
ile ürettiği adlarla (`$while$L3`, `$types$pv7`) metin olarak ayırt edilemiyor. Başka biçimdeki her adda önek
gizlenir.

## Kontratlar (M3)

Bir kontrat, **derleme anında koşan Erkin kodudur**: çekirdek dilin yeni kelimelerini tanımlar. Meta-VM, kontratı
uygulama koduyla aynı yoldan geçen çekirdek IR'ı olarak yorumlar. Kontrat kodu ikiliye hiç girmez.

### Kontrat dosyası

```
@metal
contract for [extends ad | extends "yol.erkin"] {
    keywords [for]               // sahiplenilen kelimeler (kalıtılır, eklenebilir)
    uses [while]                 // kontrat kodunda kullanılacak başka kontratlar (isteğe bağlı)
    parse(cur) { ... }           // isteğe bağlı; yoksa varsayılan biçim: `<kelime> <ifade> { <blok> }` → [ifade, blok]
    lower(form) { ... }          // çekirdek deyim bloğu döndürür
    fn yardimci(x) { ... }       // serbest yardımcılar (kalıtılmaz)
}
```

- `program(p) { ... }` (M4-1): bkz. `program` kancası. Bir kontratın `lower` ya da `program` kancasından en az
  biri olmalıdır (E0045).
- Gövdede sıra serbest; `parse`, `lower` ve `program` en fazla birer kez. Dosya tam bir `contract` içerir; dosya adı kontrat adıyla
  aynı olmalıdır (ad başvurusunda; E0051).
- `contract extends keywords uses meta. base.` yalnız kontrat dosyasında anlamlıdır; uygulamada E0040.
- Kontrat kodu çekirdek dildir; `syscall raw argc argv` kullanamaz (E0041). Tek kanca çağrısı 10 000 000 adımla
  (`program` kancası 200 000 000) sınırlıdır (E0042).
- Kelime tablosundaki adlar uygulamada değişken ya da fonksiyon adı olamaz (E0008). Çekirdek kelimesi sahiplenilemez
  (E0043); bir kelimeyi iki kontrat sahiplenemez (E0044).
- Kontratın `@katman`'ları kaynaktakilerle birlikte katman kuralına girer (E0011).

### Arama sırası ve ortam değişkenleri

`contracts = [while, for, "vendor/x.erkin"]`: çıplak ad aranır, tırnaklı değer proje köküne göreli tam yoldur.
Ad için sıra (ilk bulunan kazanır; `uses` de aynı sırayla çözülür):

1. `<proje>/src/contracts/<ad>.erkin`
2. `$ERKIN_HOME/contracts/<ad>.erkin` (yoksa `~/.erkin/contracts/<ad>.erkin`)
3. kurulum: `$UNCLE_CONTRACTS_DIR/<ad>.erkin` (yoksa `<uncle ikilisinin dizini>/contracts/<ad>.erkin`)

Bulunamazsa E0046 aranan yolları listeler. `extends`/`uses` döngüsü E0049; kontratın kendini `uses` etmesi E0048.

### `extends` ve `base`

- `extends` yok + aynı ad → **üzerine yazma**: alttaki tamamen gölgelenir.
- `extends X`, X kontratın kendi adıysa arama kendi kademesinin bir altından başlar (en çok üç halka); başka adsa normal
  arama; tırnaklı yol tam o dosyadır (bulunamazsa E0047).
- Yazılmayan kanca kalıtılır; yazılan yerini alır ve alttakini `base.parse(cur)` / `base.lower(form)` ile çağırabilir.
  `keywords` kalıtılır ve eklenebilir; yardımcı `fn`'ler kalıtılmaz.

### `program` kancası (M4-1)

```
contract div {
    program(p) { ... }           // tek parametre: programın kök düğümü
}
```

- Bütün dosya okunup deyim genişletmeleri bittikten sonra, **katman kuralından ve `lower`'dan önce** koşar.
  Config'te listelenen kontratlardan kancası olanlar config sırasıyla koşar; her biri öncekinin sonucunu görür.
  `uses` ile gelen kontratın kancası koşmaz.
- Program bir **düğüm ağacı** olarak verilir (aşağıdaki tablo); kanca onu `child`/`is` ile gezip `replace` ile
  değiştirir. Kanca dönünce ağaç yeniden programa çevrilir.
- `extends` zincirinde öbür kancalar gibi kalıtılır; `base.program(p)` çağrılabilir.
- Adım sınırı **200 000 000** (öbür kancalar 10 000 000; aşılırsa E0042).
- `meta.layer()`: giriş dosyasının `@katman` satırı varsa onun, yoksa config'teki (ya da `with layer:X`)
  katmanın numarası: 0 `@metal`, 1 `@sys`, 2 `@app`, 3 `@script`. Bir düğümün kendi dosyasının katmanı
  `meta.layer_of(h)`'dir (M5).
- Çok dosyalı projede (M5) kancalar **birleşik** programda bir kez koşar: kök bütün dosyaların bildirimlerini,
  `static`'lerini ve `fn`'lerini taşır; her düğümün dosyası `file_of(h)` ile okunur.
- Kancanın kurduğu kodda doğan `lower` hatası, değiştirdiği düğümün konumunu gösterir (kurulan düğüm o konumu
  alır). Bildirimler de genişletme sayılır: `lower` teşhisi bir bildirimin konumundaysa *(`<kontrat>` kontratının
  açtığı kodda)* eklenir.

#### Düğüm ağacı

`is(h, "tür")` 1/0 döner (`is(0, …)` 0; düğüm olmayan tutamaç E0050; bilinmeyen tür adı E0045). "ad" sütunu
`name_eq` ile, "sayı" `int_value` ile, "işleç" `op_eq` ile okunur; "tür" `type_of` ile okunur (yoksa 0),
`set_type` ile değişir (0 siler; `static`'e tür vermek boyutu kaldırır).

| Tür adı | Kaynak | Çocuklar | ad / sayı / işleç / tür |
|---|---|---|---|
| `program` | dosya | bildirimler, sonra `static`'ler, sonra `fn`'ler | — |
| `fn` | fonksiyon | 0: `list` (param'lar), 1: `block` (gövde) | ad; tür = dönüş |
| `param` | parametre | — | ad; tür (konum: parametre adı, M4-2) |
| `static` | `static` | 0: ilk değer (M5, yoksa çocuk yok): boyutlu biçimde `int` çocuklu `list`, türlüde ifade ya da `list` | ad; sayı = boyut (türlüyse 0); tür |
| `decl` | üst seviye bildirim | 0: biçim | ad = kelime |
| `block` · `list` | blok, biçim listesi | öğeler | — |
| `let` | `let` | 0: değer (yoksa çocuk yok) | ad; tür |
| `let_buf` | `let ad[N]` | — | ad; sayı = boyut |
| `assign` | `x = e` | 0: değer | ad |
| `set` | `e.f = v`, `e[i] = v` | 0: yer, 1: değer | — |
| `return` · `expr_stmt` | | 0: ifade | — |
| `if` | `if` | 0: koşul, 1: `block`, 2: `block` (else varsa) | — |
| `label` · `goto` | | — | ad |
| `break` · `continue` | B1.5 | — | — |
| `raw` | `raw` | — (opak) | — |
| `int` · `str` · `name` · `addr` | | — (`&ad.f`/`&ad[i]`: `addr` adsız, 0: zincir) | sayı / — / ad / ad |
| `call` | çağrı | argümanlar | ad |
| `unary` · `binary` | | 0 (,1): işlenenler | işleç (`-` `~` / `+` … `/` `%`) |
| `field` | `e.ad` | 0: taban | ad = alan |
| `index` | `e[i]` | 0: taban, 1: indeks | — |
| `cast` | `e as T` | 0: ifade | tür = hedef |
| `type_name` · `type_ptr` · `type_array` | tür ifadesi | ptr/array: 0: eleman | ad / — / sayı = N |

Bildirim biçimi (`parse` kancasının döndürdüğü) düğüme şöyle çevrilir: tamsayı → `int`, ad → `name`, ifade →
ifade düğümü, tür → tür düğümü, liste → `list`, blok → `block`.

**`replace(h, x)`:**
- `x` bir düğüm tutamacı ya da kurucuyla yapılmış bir öğe olabilir. Kurucuyla yapılan öğe `h`'nin konumunu alır;
  `child` ile alınan düğüm kendi konumunu korur. Yerleştirilen düğüm her seferinde derin kopyalanır (aynı düğüm
  iki yere konabilir).
- `replace`'ten sonra `h` yeni düğümü gösterir (örn. `binary` iken `call` olur).
- `x = 0`: deyim, `decl`, `static`, `fn` silinir. Silme ve `block` ile değiştirme **kanca sürerken indeks
  kaydırmaz**: düğüm boş/dolu bir `block` olur; düzleştirme ağaç programa dönerken yapılır.
- Tür uyuşmazlığı (ifade yerine deyim, ifadeyi silmek, kökü değiştirmek …) E0050.
- Kancanın `new_name`/`new_label` adları `$<kontrat>$p…` önekini alır.

Örnek (`tests/m4/division`): `a / b` → `udiv(a, b)`:

```
fn walk(h) {
    let n = meta.child_count(h)
    let i = 0
    label top
    if i < n {
        walk(meta.child(h, i))
        i = i + 1
        goto top
    }
    if meta.is(h, "binary") {
        if meta.op_eq(h, "/") {
            let args = meta.list()
            meta.list_push(args, meta.child(h, 0))
            meta.list_push(args, meta.child(h, 1))
            meta.replace(h, meta.call("udiv", args))
        }
    }
    return 0
}
```

### Meta API (v1)

Tüm değerler kelimedir; AST parçaları **tutamaçtır** (`(1 << 62) | indeks`, 0 = boş). Ad ve etiket argümanları hem
tutamaç hem dize sabiti olabilir. Yanlış tutamaç türü E0050.

| Grup | Çağrı | Döndürür |
|---|---|---|
| okuma | `parse_expr(cur)` `parse_block(cur)` `parse_ident(cur)` | ifade · blok · ad |
| | `expect_word(cur, "in")` `expect_symbol(cur, "..")` | 0 (uymazsa E0005, kullanıcının kaynağında). Semboller: işleçler, `=`, `{ } ( ) [ ] ,` (M4-3) |
| | `peek_word(cur, "else")` | 1/0, tüketmez |
| okuma (M4-3) | `peek_symbol(cur, "}")` | 1/0, tüketmez; `expect_symbol` ile aynı küme |
| | `skip_newlines(cur)` | 0; satır sonlarını atlar (çok satırlı gövdeler) |
| bağlam | `declared(ad)` | 1/0: ad, açılmakta olan fonksiyonda daha önce parametre ya da `let` olarak (genişletmeden dönenler dahil) bildirildi mi |
| kurma | `int(v)` `name(ad)` `binary("<", a, b)` `call("f", liste)` | ifade |
| | `let(ad, e)` `assign(ad, e)` `expr_stmt(e)` `label(l)` `goto(l)` `if_not_goto(e, l)` `return(e)` | deyim |
| | `block()` `block_push(blok, deyim_ya_da_blok)` | blok (iç bloklar düzleşir) |
| adlar | `new_label()` `new_name()` | kullanıcının yazamayacağı `$` içeren etiket · ad |
| liste | `list()` `list_push(l, x)` `list_get(l, i)` `list_len(l)` | — |
| hata | `error(tutamaç, "mesaj")` | dönmez; E0045 (konum düğümün konumu). Mesajdaki her `{ad}`, tutamaç adı olan bir öğeyse (ad, etiket, ad ifadesi, adlı düğüm) onun adıyla değişir; adsızda olduğu gibi kalır (M4-2). Mesaj dize sabiti ya da kontratın kurduğu NUL'lu bir tampon olabilir |
| tablo (M4-1) | `map()` `map_get(m, k)` `map_set(m, k, v)` `map_has(m, k)` | anahtar tamsayı, ad tutamacı ya da dize (adlar metinle karşılaştırılır); olmayan anahtar 0 |
| bellek (M4-1) | `load(w, adr)` `store(w, adr, v)` | `loadW(adr)` ifadesi · `storeW(adr, v)` deyimi; w ∈ 8 16 32 64 |
| | `let_buf(ad, n)` | `let ad[n]` deyimi |
| okuma (M4-1) | `parse_type(cur)` | tür ifadesi (`parse` kancasında) |
| yalnız `program` | `is(h, "tür")` `child_count(h)` `child(h, i)` | 1/0 · sayı · düğüm (sınır dışı E0050) |
| | `int_value(h)` `name_eq(h, ad)` `op_eq(h, "/")` `type_of(h)` | sayı · 1/0 · 1/0 · tür düğümü ya da 0 |
| | `set_type(h, T)` `replace(h, x)` `layer()` `static_buf(ad, n)` | 0 · 0 · 0..3 · `static ad[n]` düğümü |
| | `parent(h)` (M4-1b) | üst düğüm; kök, henüz yerleştirilmemiş öğe ve `parent(0)` 0 |
| sayı kodları (M4-1b) | `kind(h)` `kind_code("ad")` | düğüm türü kodu (aşağıda); `kind(0)` 0, düğüm olmayan tutamaç E0050, bilinmeyen ad E0045 |
| | `op(h)` `op_code("+")` | işleç kodu (aşağıda); `unary`/`binary` dışı E0050, bilinmeyen işleç E0045 |
| ad (M4-3) | `name_text(h, adr, max)` | adlı öğenin (ad, etiket, ad ifadesi, adlı düğüm) metnini `adr`'ye NUL ile yazar, `max − 1` baytta keser; yazılan uzunluk. Adsız öğe E0050, geçersiz adres E0045. Her kancada çalışır |
| tablo (M4-1b) | `map_keys(m)` | anahtarların `list`'i, **ekleme sırasıyla**; tamsayı anahtar sayı, metin anahtar `name` tutamacı olarak; var olan anahtara `map_set` sırayı değiştirmez |
| yalnız `program` (M5) | `layer_of(h)` | düğümün dosyasının katmanı 0..3; dosya katmansızsa (ya da tek dosyada) `layer()` |
| | `file_of(h)` | düğümün dosya indeksi (`Span.file`; 0 giriş dosyası ya da `uncle test`'te test dosyası; tek dosyada 0) |
| | `is_pub(h)` | 1/0: `fn`, `static` ya da `decl` düğümü `pub` mu (başka düğüm E0050) |
| | `uses_file(i, j)` | 1/0: `i`. dosya `j`. dosyayı görür mü (`i == j` ya da `i`'de `use <j'nin modülü>`); tek dosyada `uses_file(0, 0)` 1; tablo dışı indeks E0050 |
| | `file_text(i, adr, max)` | `i`. dosyanın köke göreli yolunu (`src/nesne.erkin`) `adr`'ye NUL ile yazar (`name_text` gibi keser), yazılan uzunluk; tek dosyada 0. dosya boş dize; tablo dışı indeks E0050 |
| döngü (B1.5) | `bind_jumps(blok, kir, devam)` | 0. Bloktaki (iç içe `if` gövdeleri dahil, ifadelere inmez) bağlanmamış her `break`'i `goto kir`, `continue`'yu `goto devam` yapar; konum `break`'inki. `kir`/`devam` etiket tutamacı ya da dize sabiti. `blok` genişletme kipinde blok ya da tek deyim, program kipinde deyim/`block` düğümü (aksi E0050). Her kancada çalışır. İç döngünün `lower`'ı önce koştuğu için onun deyimleri zaten `goto`'dur; dış döngü yalnız kalanları bağlar |
| | `static_data(ad, n, baytlar)` | ilk değerli `static ad[n] = baytlar` düğümü (`baytlar` sayıların `list`'i, her biri 0..=255, sayısı ≤ `n`, `n` > 0; aksi E0050) |

"Yalnız `program`" satırlarındaki işlevler `parse`/`lower` kancasında çağrılırsa E0045. Sayı kodu işlevleri ve
`map_keys` her kancada çalışır. `kind(h)` kurucuyla yapılmış öğeler (`int(1)`, `call(…)` …) için de türünün kodunu
verir. `replace`'ten sonra `h`'nin üst düğümü değişmez.

`binary` işleç dizesi çekirdeğin işleçleridir (`+ - * & | ^ << >> == != < <= > >= && ||`).

**Düğüm türü kodları** (`kind`/`kind_code`; düğüm ağacı tablosundaki sırayla):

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
| | | | | 31 | `break` (B1.5) |
| | | | | 32 | `continue` (B1.5) |

**İşleç kodları** (`op`/`op_code`): 1 `+`, 2 `-`, 3 `*`, 4 `&`, 5 `|`, 6 `^`, 7 `<<`, 8 `>>`, 9 `==`, 10 `!=`,
11 `<`, 12 `<=`, 13 `>`, 14 `>=`, 15 `/`, 16 `%`, 17 `&&`, 18 `||`, 19 `~`. Tekli `-` 2 döner.

### Meta-VM hızı

Kontrat kancaları adım sınırlı bir sanal makinede çalışır (kanca başına 10M adım, `program` kancasında 200M).
Saniyedeki adım sayısını ölçen sınama isteğe bağlıdır (`#[ignore]`) ve şöyle koşturulur:

```bash
cargo test --release -p erkin_meta olcum_adim_hizi -- --ignored --nocapture
```

Çıktısı `meta-VM: N adım, T sn, S milyon adım/sn` satırıdır.

### Kurulumla gelen kontratlar

uncle ile yalnız temel döngü ve tür kontratları gelir: `while`, `for`, `types` (depoda `contracts/`, kurulum
kademesi). Çekirdek dışı resmi kontratlar (`match`, `enum`) ve Erkin ile yazılmış kütüphane (`lib/`) ayrı bir depodadır;
bkz. **Resmi paketler** aşağıda.

- `contracts/while.erkin`: `while <koşul> { <gövde> }` (varsayılan biçim; etiket + `if_not_goto` + `goto`).
- `contracts/for.erkin`: `for i in a..b { <gövde> }`; `a` dahil, `b` hariç; `b` döngü başında **bir kez** değerlendirilip
  üretilmiş bir değişkende tutulur. `i` aynı fonksiyonda daha önce bildirilmişse (`declared`) `let` yerine atama üretilir,
  yani art arda iki `for i` döngüsü yazılabilir.
- **`break` / `continue` (B1.5)** — *çekirdek okur, kontrat anlamlandırır.* `while` ve `for`'un `lower` kancası
  gövdeyi `bind_jumps(govde, bitis, devam)` ile bağlar: `break` döngünün sonuna, `continue` `while`'da koşula,
  `for`'da sayacı artıran adıma (sonra koşula) gider. İç döngü önce açıldığı için `break` yalnız en içteki döngüden
  çıkar; `match` kolundaki `break` dıştaki döngüye bağlanır. Döngü dışında kalan `break`/`continue` E0073.
  `break` kullanmayan döngünün ikilisi B1.5 öncesiyle bayt bayt aynıdır.
- `contracts/types.erkin` (M4-2, M4-3): tamsayı türleri, yapılar, diziler, işaretçiler; aşağıda **`types` kontratı**.

Listelenmiş ama kullanılmayan kontrat ikiliye tek bayt eklemez; hiçbir şeyi değiştirmeyen bir `program` kancası da
(bkz. `bayt_ozdes_m4`) (aynı program `contracts = []` ve `contracts = [while, for]`
ile bayt bayt aynı ikiliyi üretir).

### Resmi paketler (`erkin-contracts`)

`match` ve `enum` kontratları ile kütüphane (`text`, `io`, `args`, `rand`, `time`) uncle ile gelmez;
[`erkin-contracts`](https://github.com/mukanerkin/erkin-contracts) deposundadır. Depo `contracts/` ve `lib/`
dizinleriyle uncle'ın kullanıcı kademesinin düzenindedir, bu yüzden kurulum tek klondur:

```bash
git clone https://github.com/mukanerkin/erkin-contracts.git ~/.erkin
```

Başka yere klonlanırsa `ERKIN_HOME` klonun yoluna ayarlanır. uncle paketleri `$ERKIN_HOME/contracts/<ad>.erkin` ve
`$ERKIN_HOME/lib/<yol>.erkin`'de bulur (arama sıraları yukarıda); bunun için uncle'da hiçbir özel durum yoktur.
`match` ve `enum` `uses [while]` der; `while` kurulumdan gelir. Bu depoda paketler `packages/erkin-contracts` git
submodule'üdür; testler onu `ERKIN_HOME` olarak verir (klonlanmamışsa `git submodule update --init` öneren
hatayla düşerler).

- `contracts/match.erkin` (B1.5, `keywords [match]`): tamsayı eşleme deyimi.

  ```
  match op & 0xF000 {
      0x1000 => { c.pc = nnn }
      '+', '-' => { … }          // birden çok desen
      Sonuc.Tamam => { … }       // enum üyesi
      _ => { … }                 // isteğe bağlı varsayılan; en fazla bir, sonda
  }
  ```

  Desen: tamsayı literali, karakter sabiti, `-literal`, `const` adı ya da `Ad.Uye` (enum). İfade bir kez hesaplanıp
  üretilmiş bir değişkende tutulur; kollar sırayla `==` ile denetlenir, ilk eşleşen kol koşar, düşme yoktur. `_`
  yoksa eşleşmeyen durumda hiçbir şey olmaz. Şimdilik yalnız deyim (değer üretmez). Boş `match`, aynı desen iki
  kez (`const` ile aynı değerli literal de çakışır), `_`'nin sonda olmaması, `_`'nin başka desenle yazılması ya da
  sabit olmayan desen E0045. `types` ile kullanılırsa `match` `types`'tan önce listelenir.
- `contracts/enum.erkin` (B1.5, `keywords [enum]`): adlı tamsayı sabitleri, üst seviye bildirim.

  ```
  pub enum Sonuc { Tamam, ConstraintError, GecersizIslem }   // 0, 1, 2
  enum Renk {
      Kirmizi            // 0
      Yesil = 10,        // 10
      Mavi               // 11
  }
  ```

  Üyeler `,` ya da satır sonuyla ayrılır. Değerler 0'dan başlar, `= N` (tamsayı literali ya da karakter sabiti)
  sonrakini N+1'den sürdürür. `Ad.Uye` erişimini `program` kancası tamsayı literaline çevirir, bildirimi siler.
  Görünürlük `types`'taki yapılar gibi: özel enum kendi dosyasında, `pub enum` onu `use` eden dosyalarda. `enum`
  adı şimdilik tür adı değildir (değişken `u64` ya da başka tamsayı türüyle bildirilir); yerel ad, parametre ya
  da `static` enum adını gölgeler. Bilinmeyen üye, aynı üye ya da aynı değer iki kez E0045.

  **Sıra:** `enum`'un kancası `types`'tan önce koşmalıdır, yoksa `types` `Ad.Uye`'yi yapı alanı sanar. `[types,
  enum]` sırası sessiz yanlış değer vermez: `types` E0045 ile *"`enum` kontratı `types`'tan önce listelenmeli"*
  der. İkisini de kullanan projede önerilen sıra:

  ```
  contracts = [enum, match, types, while, for]
  ```

### `types` kontratı (M4-2, M4-3)

`contracts = [types]` tür işaretlerini (`: T`, `-> T`, `e as T`), `/` `%`'yi, `struct` bildirimini, `e.f`, `e[i]` ve
`&e.f`/`&e[i]`'yi anlamlandırır; türlü programı
türsüz çekirdeğe çevirir ve işaretleri siler. Tamamen Erkin ile, `program` kancasında yazılmıştır
(`uses [while, for]`). Tür işareti olmayan bir `@metal` program `contracts = []` ve `[types]` ile bayt bayt aynı
ikiliyi verir.

**Türler:** `u8 u16 u32 u64 i8 i16 i32 i64 word`, işaretçi `*T`, dizi `[T; N]` (N > 0) ve `struct` adları. `word`
türü yazılmamış her şeydir (64 bit, işaretsiz davranır). `T` her tür olabilir. Bilinmeyen ad teşhistir.

**Kanonik biçim:** her türlü değer 64 bitte tutulur; işaretsizler sıfırla, işaretliler işaretle genişletilmiş.

**Örtük dönüşüm `S → T`** (atama, `let` değeri, argüman, dönüş, ikili işlemin birleştirmesi):

1. `S == T`;
2. değer kaybolmayan genişletme: `uN → uM`, `iN → iM`, `uN → iM` (M > N);
3. her tür → `word`;
4. `word → T` yalnız `@metal`'de; orada dar `T`'ye kanonik biçim için kırpılır (`& maske` / işaretle genişletme);
5. **literal** (tamsayı literali, `-literal`, karşılaştırma ve `&&`/`||` sonucu) değeri `T`'ye sığıyorsa.
   `word` her literali alır (negatifler ikiye tümleyen). Bağlam yoksa literal `u64`'tür (`let x = -1` teşhis);
6. gerisi teşhis (mesaj `as T` önerir).

**İkili işlemler:** `+ - * & | ^ / %` iki tarafı tek türe birleştirir (literal öbür tarafın türünü alır,
genişletilebilen taraf geniş türe çıkar, `@metal`'de `word` öbür türe uyar); sonuç o türdür. `<< >>`'nin sonucu
sol tarafın türüdür, sağ taraf herhangi bir tamsayı. `== != < <= > >=` iki tarafı birleştirir, sonuç literaldir;
`&& ||` her tamsayıyı alır, sonuç literaldir.

**Çeviri:**

| İşlem | `u8/u16/u32` | `i8/i16/i32` | `u64`, `word` | `i64` |
|---|---|---|---|---|
| `+ - *`, tekli `-`, `<<` | sonuca `& maske` | sonuca `sar(x << k, k)`, k = 64 − bit | dokunulmaz | dokunulmaz |
| `~` | `& maske` | dokunulmaz (kanonik kalır) | dokunulmaz | dokunulmaz |
| `/` | `udiv` | `sdiv`, sonra `sar(x << k, k)` (`-128 / -1` → −128) | `udiv` | `sdiv` |
| `%` | `urem` | `srem` | `urem` | `srem` |
| `>>` | `>>` | `sar` | `>>` | `sar` |
| `< <= > >=` | çekirdek | `slt`/`sle`; `a > b` → `slt(b, a)`, `a >= b` → `sle(b, a)` | çekirdek | `slt`/`sle` |
| `& \| ^ == !=` | dokunulmaz | dokunulmaz | dokunulmaz | dokunulmaz |

Kaydırma miktarı türün bit genişliğiyle maskelenir (`& 7/15/31`; 64 bitte çekirdek zaten `& 63`).

**`e as T`:** her tamsayı/`word` ↔ her tamsayı/`word`. Kaynak kendi türünde hesaplanır (literal kaynak `word`
sayılır: `-1 as u8` → 255), hedef dar işaretsizse `& maske`, dar işaretliyse işaretle genişletme.

**Literal sınırları:** `let x: u8 = 256` teşhis, `let y: i8 = -128` olur (`-literal` birlikte değerlendirilir),
`let z: u8 = -1` teşhis; `0xFFFFFFFF` `u32`'ye sığar, `i32`'ye sığmaz.

**Yerleşiklerin türleri:** `load8/16/32/64 → u8/u16/u32/u64`; `syscall → i64`; `argc → u64`; `argv → word`;
`len → u64`; `udiv urem sdiv srem sar slt sle → word`; dize literali ve `argv → *u8` (M4-3; `*u8 → word` örtük
olduğundan `load8("..")` bozulmaz). Yerleşiklerin argümanları her tamsayıyı ve işaretçiyi alır. Tanımsız ad `word` sayılır (teşhis çekirdekte, E0007). Türsüz `let x = e`, `e`'nin türünü alır;
`let ad[N]` `word`'dür.

**Yapılar (M4-3):**

```
struct IndexHeader {
    magic: u32,
    version: u32
    count: u32
}
```

Yalnız üst seviyede. Alanlar `,` ya da satır sonuyla ayrılır, son ayırıcı isteğe bağlıdır. Yapılar birbirini
tanımdan önce anabilir; kendini değerle içeremez (`*Ad` olur). Kontratın `parse` kancası bildirimi
`[ad, [[alan, tür], …]]` biçimine okur, `program` kancası yerleşimi hesaplayıp bildirimi siler.

**Yerleşim (C kuralı):** tamsayının boyutu hizasıdır (1/2/4/8); `*T` 8/8; `[T; N]` boyutu N × boyut(T), hizası
hiza(T). Her alan kendi hizasına yuvarlanır; yapının hizası en büyük alan hizası, boyutu bunun katı. Örnek:
`struct S { a: u8, b: u32, c: u16 }` → a@0, b@4, c@8, boyut 12.

**Yer:**
- `let h: H` (değersiz, H yapı ya da dizi) → `let h[boyut]`: yığında sıfırlı tampon, `h`'nin değeri adresidir.
- Değersiz skaler `let x: u32` → `let x = 0`.
- `static h: H` → `static h[boyut]`. Türlü skaler `static s: u32` → `static s[8]`; okuma `loadN(s)` (işaretlide
  işaretle genişletme), atama `s = v` → `storeN(s, v)`.

**İlk değerli türlü static (M5):**

```
pub static K: [u32; 64] = [0x428a2f98, 0x71374491, ...]
static sayac: u64 = 1
static fark: i8 = -1
```

- Skaler `static s: T = <literal>`; dizi `static a: [T; N] = [<literal>, …]` (T tamsayı ya da `word`; öğe sayısı
  ≤ N, eksikler sıfır). Literal `5`, `-1`, `0xFF` biçimindedir; her biri literal kuralıyla (sığma) T'ye denetlenir.
- Değer küçük sonlu baytlara çevrilir ve çekirdeğin `static ad[boyut] = [...]` biçimine (`static_data`) iner;
  skaler 8 baytlık yuvanın düşük baytlarını doldurur (negatif değer ikiye tümleyen, `T`'nin genişliğinde).
- Teşhis (E0045, konum ilk değer ya da öğe): ifade ya da ad ilk değer (*"ilk değer literal olmalı"*), dize ilk
  değeri, yapı ilk değeri ya da yapı dizisi, skalerde liste, dizide liste olmayan değer, N'den fazla öğe (konum ilk
  fazla öğe), sığmayan literal.

**`pub struct` (M5):** yapılar dosya başınadır. Özel yapı yalnız kendi dosyasında görünür; iki dosyada aynı adlı
özel yapı çakışmaz. `pub struct` yalnız kendi dosyasında ve onu `use` eden dosyalarda görünür; adı proje genelinde
tektir.

**Erişim:**
- `e.f`: `e` yapı (yerel, static, iç içe alan) ya da yapıya işaretçi (otomatik). Adres = taban + ofset.
- `e[i]`: `e` dizi, `*T` ya da `*[T; N]` (eleman indekslenir: `pa[i]` ile `a[i]` aynı adres). Adres =
  taban + i × boyut(eleman); `i` her tamsayı; sınır denetimi yok.
- Sonuç skalerse okumada `loadN` (u8/u16/u32 sıfırla, i8/i16/i32 işaretle genişletilir), atamada (`e.f = v`,
  `e[i] = v`) `storeN` kullanılır; yapı ya da diziyse sonuç adresin kendisidir (zincir: `a.b[3].c`).
- `&h` (yapı/dizi yerel ya da static, türlü skaler static) → `*H`, adın kendisine çevrilir. `&x` (skaler yerel
  ya da parametre) → `*T`. `&e.f`, `&e[i]` → alan/eleman işaretçisi.

**İşaretçiler:**
- Örtük: `*[T; N] → *T`; her işaretçi → `word`; literal `0` → her işaretçi (başka literal ve karşılaştırma
  sonucu dönüşmez); `@metal`'de `word → *T`.
- `p + n`, `p - n` (n tamsayı) n × boyut(T) ilerler (`*[T; N]`'de bütün dizi). `== != < <= > >=` aynı türden iki
  işaretçi arasında (işaretsiz). Başka aritmetik (`n + p`, `p - q`, `p * 2`, kaydırma, tekli işleç) teşhis.
- `as`: işaretçi ↔ işaretçi, işaretçi ↔ tamsayı/`word`; dar hedefte kırpılır.

**Katmanlar** (`meta.layer()`, dosyanın `@katman`'ı):

| | `@metal` | `@sys`, `@app`, `@script` |
|---|---|---|
| parametre ve dönüş türü | isteğe bağlı (yazılmazsa `word`) | **her** `fn`'de zorunlu (`fn main() -> u64` dahil) |
| `word → T` | örtük (dar türe kırpılır) | `as` ister |
| işaretçi aritmetiği (`p + n`), tamsayı ↔ işaretçi `as` | serbest | `@sys` serbest; `@app`, `@script` yasak (`p[i]` serbest) |

**Teşhisler** (hepsi E0045, *"`types` kontratı: …"*):

| Sınıf | Konum | Mesaj |
|---|---|---|
| uyumsuz atama / `let` / argüman / dönüş | değer ifadesi | *"`u64` değeri `u32` türüne örtük dönüşmez; `as u32` yaz"* |
| birleşemeyen ikili işlem | ikili düğüm (sol işlenenin başı) | *"`u32` ile `i32` birleşemez; birini `as` ile dönüştür"* |
| sığmayan literal | literal ya da `-literal` | *"`256` literali `u8` türüne sığmıyor"* |
| `@sys`+'ta türsüz parametre | parametre adı | *"`a` parametresinin türü yazılmalı …"* |
| `@sys`+'ta türsüz dönüş | fonksiyon | *"`f` fonksiyonunun dönüş türü yazılmalı …"* (dönüş, parametrelerden önce denetlenir) |
| bilinmeyen tür adı | tür adı (`*u33`'te `u33`) | *"bilinmeyen tür adı `u33` …"* |
| bilinmeyen alan | `field` düğümü | *"`yok` alanı `H` yapısında yok"* |
| alan erişimi yapı olmayan değerde | `field` düğümü | *"`.f` alan erişimi yapı olmayan değerde: türü `u32` …"* |
| indeks dizi/işaretçi olmayan değerde | `index` düğümü | *"indeks dizi ya da işaretçi olmayan değerde: türü `u32`"* |
| indeks tamsayı değil | indeks ifadesi | *"indeks tamsayı olmalı; türü `*u8`"* |
| aynı alan iki kez / boş yapı / yapı adı tekrarı (ya da yerleşik tür adı) | bildirim (`struct` kelimesi) | adı anar |
| kendini değerle içeren yapı | bildirim | *"`S` yapısı kendini değerle içeriyor …; alanı işaretçi yap: `*S`"* |
| `struct` içinde `fn` | bildirim | *"`struct` içinde metot yok …"* |
| `[T; 0]` | tür işareti | *"dizi uzunluğu sıfırdan büyük olmalı"* |
| yapı/dizi kopyalama, değerle argüman (türsüz parametre ve yerleşik dahil) | değer ifadesi | *"`S` değeri kopyalanamaz ve değerle geçirilemez; işaretçi kullan (`&ad`, `*S`)"* |
| yapı/dizi parametre / dönüş türü | parametre / fonksiyon | *"`s` parametresi `S` değeriyle geçirilemez …; işaretçi kullan: `s: *S`"* |
| yapı/diziyle aritmetik, karşılaştırma; yapı/dizi `as` | ikili / `cast` düğümü | türü anar, işaretçi önerir |
| işaretçiyle izinsiz işlem (`p * 2`, `n + p`, `p - q`, kaydırma) | ikili düğüm | *"… işaretçide yalnız `p + n`, `p - n` ve aynı türden karşılaştırma var"* |
| `@app`/`@script`'te işaretçi aritmetiği | ikili düğüm | *"işaretçi aritmetiği `@app` ve `@script` katmanında yasak; `p[i]` indeksini kullan"* |
| `@app`/`@script`'te tamsayı ↔ işaretçi `as` | `cast` düğümü | *"tamsayı ↔ işaretçi `as` dönüşümü `@app` ve `@script` katmanında yasak"* |
| uyumsuz işaretçiler | değer ifadesi | *"`*[u32; 4]` değeri `*u8` türüne örtük dönüşmez; `as *u8` yaz"* |
| başka dosyanın özel yapısı (M5) | tür adı | *"`S` yapısı `src/a.erkin` dosyasına özel; o dosyada `pub struct S` yaz"* |
| `use` edilmemiş dosyanın `pub struct`'ı (M5) | tür adı | *"`Nokta` yapısı `src/nokta.erkin` dosyasında `pub`; `use nokta` ekle"* |
| `src` dosyasından test dosyasının `pub struct`'ı (M5) | tür adı | *"`G` yapısı `tests/t.erkin` dosyasında `pub` ama bu dosya onu göremez"* (test dosyası `use` edilemez) |
| iki dosyada aynı `pub struct` (M5) | bildirim | *"`S` `src/a.erkin` dosyasında da `pub struct` olarak tanımlı …"* |

Tür adları mesajlarda yazıldığı gibi görünür: `*u8`, `[u32; 64]`, `*[u8; 4]`, `IndexHeader`.

M4'te **yok** (teşhis): bütün yapıyı/diziyi atama ya da kopyalama, yapı/diziyi değerle parametre ya da dönüş
olarak geçirme, yapı/diziyle aritmetik, `struct` içinde metot. İlk değerli `static` M5'te geldi (yukarıda);
yapı ve dize ilk değerleri hâlâ yok.



**Hız:** `tests/m43/sha256` (207 satır, `contracts = [types, while, for]`) üzerinde kanca 266 373 adım koşar;
`uncle check` debug'da ≈65 ms, release'te ≈10 ms (süreç başlatma dahil). `tests/m42/conversion` (49 satır) M4-2'de
40 268, M4-3'te 57 212 adımdır (bileşik tür denetimleri). `m43` takımı (81 test) debug'da ≈0,7 sn.

### Açılan kodda hata

Bir kontratın açtığı kodda doğan çekirdek hatası, kullanıcının kaynağında kelimenin konumunu gösterir ve mesajına
*(`while` kontratının açtığı kodda)* eklenir. Konumu olmayan kontrat teşhislerine (E0041) kontrat dosyası mesajda yazılır.

## Üretilen kod (x86-64 Linux, ELF64)

- Çağrı biçimi: argümanlar soldan sağa push edilir, çağıran `add rsp, 8*n` ile temizler, dönüş `rax`.
  Parametre `i` (n parametre): `[rbp + 16 + 8*(n-1-i)]`; yerel `j`: `[rbp - 8*(j+1)]`.
  Çerçeve `8*locals`, 16'ya yuvarlanır.
- Syscall: argümanlar sırayla `rdi, rsi, rdx, r10, r8, r9`; numara `rax`.
- **`_start`'ın iki biçimi** (metnin başı). `main`'in dönüşü çıkış kodudur.
  - Argümansız (`argc`/`argv` kullanılmıyorsa; 20 bayt):
    `call main; mov rdi, rax; mov rax, 60; syscall`
    = `E8 rel32` `48 89 C7` `48 B8 3C 00 00 00 00 00 00 00` `0F 05`.
  - Argümanlı (`argc`/`argv` kullanılıyorsa; başa 13 bayt eklenir, toplam 33): önce başlangıç `rsp`'yi
    BSS'teki 8 baytlık yuvaya saklar:
    `mov rax, rsp` = `48 89 E0`; `lea rcx, [rip+disp32]` = `48 8D 0D disp32`; `mov [rcx], rax` = `48 89 01`;
    ardından yukarıdaki dört komut (`E8 rel32` …). `argc()` yuvadan `rsp`'yi okuyup `[rsp]`'yi,
    `argv(i)` `[rsp + 8 + 8*i]`'yi alır.
- **ELF:** 64 baytlık başlık + 3 program başlığı yuvası (0xE8 bayt; ilk değerli `static` varsa 4, aşağıda), metin giriş adresi `0x4000E8`
  (BSS yokken üçüncü yuva boştur: metnin adresi BSS'e bağlı olmasın diye). Metin `R|X`, rodata `R`
  sayfa sınırında. `static` ya da `argc`/`argv` varsa üçüncü segment **BSS** (`R|W`, dosyada yer tutmaz,
  bellekte sıfırlı); rodatanın bittiği yerden sonraki 0x1000 sınırında başlar. **Rodata boşsa sıfır boyutlu
  `PT_LOAD` yazılmaz** (program başlığı sayısı buna göre azalır; BSS adresi değişmez).
  **Hiçbir segment hem yazılabilir hem çalıştırılabilir değildir (W^X).** Section header yoktur.
- **BSS düzeni:** ilk değersiz `static`'ler tanım sırasıyla, her biri 8'e yukarı yuvarlanmış boyutla art arda;
  `argc`/`argv` kullanılıyorsa en sonda 8 baytlık `rsp` yuvası. Boyut `0x1000`'e yuvarlanmadan
  `p_memsz` olarak yazılır.
- **Veri segmenti (M5):** ilk değerli `static` varsa ELF'te **4 program başlığı yuvası** (0x120 bayt) ayrılır ve
  metin giriş adresi **`0x400120`** olur. Veri segmenti `R|W` (çalıştırılamaz, W^X), rodatadan sonraki 0x1000
  sınırında başlar ve dosyadan yüklenir (`p_filesz` = `p_memsz` = veri boyu). İçinde ilk değerli `static`'ler
  tanım sırasıyla, her biri 8'e yuvarlanmış boyutla; ilk değer baytları başa, kalanı sıfır. BSS bu durumda
  veriden sonraki 0x1000 sınırına kayar. Segment sırası: metin, rodata (boşsa yok), veri, BSS (yoksa yok).
  İlk değerli `static` yoksa düzen yukarıdakiyle (3 yuva, `0x4000E8`) **bayt bayt aynıdır**. Meta-VM'de de ilk
  değerler belleğe yazılır (kontrat kodu aynı biçimi kullanabilir).

## Meta-VM'de koşturma (B0, `target = vm`)

`uncle run <kaynak> with target:vm` (ya da config'te `target = vm`; `with` config'i ezer) programı makine kodu
yerine uncle'ın meta-VM'inde koşturur. Ön yüz aynıdır (kontratlar, kancalar, katman, `lower`); VM, kod
üreticinin okuduğu IR'ı yorumlar. Amaç iki yönlüdür: segfault yerine adıyla teşhis, ve derleyiciyi bağımsız bir
çalıştırıcıyla ölçmek (`uncle test` her programı iki hedefte koşturur, aşağıda). `vm` yalnız `run` ve `test` ile
çalışır; `compile`'da E0070. `check` iki hedefi de kabul eder.

**Komutlar.** Kontrat kipindeki IR komutları aynı anlamla (aritmetik kod üreticiyle aynı: işaretsiz/işaretli,
kaydırma maskesi, `load` sıfır genişletme, `&&`/`||` kısa devre). `argc`/`argv`: argümanlar VM belleğine
NUL'lu dizeler olarak yazılır, `argv(0)` program adı. `raw` yorumlanamaz: modül yüklenirken, hiç çalışmasa da
**E0065** (konum `raw` deyimi). Adım sınırı yoktur (makine kodu gibi).

**Taklit edilen sistem çağrıları** (x86-64 Linux numaraları; dönüşler Linux gibi, hata `-errno`). Başka numara
**E0066** (numara ve bilinen ad mesajda).

| No | Ad | VM'deki karşılığı |
|---|---|---|
| 0 | `read` | fd 0 → gerçek stdin (testte `girdi`); açılmış dosya → gerçek dosya |
| 1 | `write` | fd 1/2 → gerçek stdout/stderr; açılmış dosya |
| 2 | `open` | gerçek dosya; bayraklar `O_RDONLY`, `O_WRONLY`, `O_RDWR`, `O_CREAT`, `O_TRUNC`, `O_APPEND`; başka bayrak E0066; fd'ler 3'ten başlar |
| 3 | `close` | |
| 8 | `lseek` | |
| 9 | `mmap` | yalnız `mmap(0, n, 3, 0x22, -1, 0)` (okunur-yazılır, özel, anonim); yeni sıfırlı bölge; başka biçim E0066; toplam 1 GiB üstü `-ENOMEM` |
| 11 | `munmap` | bölgeyi bütün olarak geçersizleştirir (bir kısmı E0066) |
| 60, 231 | `exit`, `exit_group` | programı bitirir, çıkış kodu düşük 8 bit |
| 228 | `clock_gettime` | gerçek saat (`CLOCK_REALTIME`, `CLOCK_MONOTONIC`; başkası `-EINVAL`) |
| 318 | `getrandom` | gerçek rastgelelik |

**Bellek kuralı.** Bellek ayrı bölgelerdir: rodata (dizeler, salt okunur), veri (`static`'ler; ilk değerler
kopyalı), argümanlar, yığın çerçeveleri ve her `mmap` için bir bölge. Her erişim (sistem çağrısı tamponları
dahil) tek bir canlı bölgenin içinde kalmalıdır; değilse **E0067** (genişlik, okuma/yazma, adres). Dönen
çerçevenin belleği ve `munmap` edilen bölge geçersizleşir; 0 ve düşük adresler hiçbir bölgeye düşmez. Çerçeve
belleği 8 MiB'ı aşarsa **E0069** (yığın taştı). Sıfıra bölme ve `sdiv(en küçük, -1)` **E0068** (makine
kodunda SIGFPE, 136). Adresler makine kodundakinden farklıdır: adres yazdıran program iki hedefte farklı sonuç
verir.

**Bilinen sınır.** Denetim bölge düzeyindedir: bir yerel tamponun ya da `static`'in taşması aynı
çerçevedeki/veri bölgesindeki komşuya yazıyorsa yakalanmaz (makine kodunda da sessizdir). Dönmüş bir çerçevenin
adresi, aynı yerde yeni bir çerçeve açıldıysa yeniden geçerlidir (`tests/b0/dangling_frame`: yazma yakalanmaz,
çerçeve kapandıktan sonraki okuma yakalanır).

**Teşhis.** Program o ana kadar yazdığını yazmış olabilir; teşhis stderr'e, çıkış kodu **2**. Konum hatayı
doğuran IR komutunun konumudur ve kendi dosyasını gösterir (çok dosyalı projede başka dosya da); mesaj fonksiyon
adını iç önek (`$<modül>$`) gizlenmiş olarak taşır. Konum bir kontrat kelimesinin kendisiyse **Açılan kodda
hata** kuralı geçerlidir.

```
error[E0067]: vm: geçersiz bellek erişimi: 8 bayt okuma, adres 0x140000000 (`eleman` fonksiyonunda)
  --> cok_dosya/src/dizi.erkin:7:12
```

**IR konumları.** `ir::Function.spans` her komutun kaynak konumunu taşır (`body` ile aynı uzunlukta). Kod
üretici bu alanı okumaz: **ikililer bayt bayt değişmez.**

**İki hedefte test.** `uncle test` her test programını makine kodunda ve VM'de koşturur; ikisi de beklentiyi
tutmalıdır. VM'e `stdin` aynı baytlarla verilir (yoksa stdin boş), `args` aynı argv olur. Rapor hedefi
adlandırır: `ok   ad (x86_64-linux-elf, vm)`, `FAIL ad: failed (vm): …`; iki hedef farklı sonuç verirse
ayrıca `machine code and vm differ: exit code 1 / 0` (yalnız farklı alanlar; teşhiste ikisinin tamamı).
`// target:` başlığı testi tek hedefe bağlar (ör. `raw` kullanan test `// target: x86_64-linux-elf`).

**Çapraz tarama** (`crates/uncle/tests/b0.rs`): `tests/**` altındaki her proje (ve `cases/` programları)
iki hedefte koşar, çıkış kodu, stdout ve stderr aynı olmalıdır; `tests/*.erkin` programları `uncle test` ile.
`raw` kullananlar (`tests/b0/raw`) ve bilerek hatalı örnekler (`tests/b0/`: sınır dışı okuma/yazma, dönen
çerçeve, sıfıra bölme, sonsuz özyineleme, çok dosyalı proje, `while` açılımı) açık listelerdedir: VM'de doğru
kod, dosya, satır ve fonksiyonla teşhis, makine kodunda çöküş (≥128) doğrulanır. Liste dışında hiçbir proje
atlanamaz.

## uncle komutları

| Komut | Davranış |
|---|---|
| `uncle new <ad>` | Proje iskeleti (`hello, world` + test); ad `[a-z_][a-z0-9_]*` (B1), aksi E0032 ve hiçbir dosya oluşmaz |
| `uncle compile <kaynak> [to:<dizin>] [as:<ad>] [with k:v (and\|,) k:v ...]` | `target/<ad>` (ya da `to:`); hedef `vm` ise (config ya da `with target:vm`) konumsuz E0070, hiçbir şey yazılmaz |
| `uncle run <kaynak> [as:<ad>] [with ... and args:"a, b"]` | `cache/<ad>`'a derler, `args` öğeleriyle çalıştırır (her öğe olduğu gibi bir argv girdisi; `argv(0)` ikilinin yolu); çıkış kodu programınki (sinyal: 128+sinyal). Hedef `vm` ise ikili yazılmaz, program meta-VM'de koşar (`argv(0)` yine `cache/<ad>` yolu); VM teşhisi stderr'e, çıkış 2 |
| `uncle check <kaynak> [with ...]` | Derler ama çıktı yazmaz; başarıda `ok: <ad>` ve config'teki her kontrat için `contract <ad> → <yol> ⟶ <alttaki yol>` satırı (proje içi yollar köke göreli, dışarıdakiler mutlak), ardından kütüphaneden gelen ya da onu ezen her modül için `module <yol> → <dosya>` satırı (B1); çıkış 0 |
| `uncle test <kaynak>` | `tests/*.erkin`; başlıklar `// expected-exit: N` (zorunlu), `// expected-stdout: …`, `// args: input:a.txt, repeat:5` (virgüllerden bölünür, `args` ile aynı kural), `// stdin: …` (yoksa stdin boş), `// target: x86_64-linux-elf\|vm` (testi yalnız o hedefte koşar; başka değer testi düşürür). Başlıksız her test **iki hedefte** koşar (bkz. **Meta-VM'de koşturma**); kaçışlar `\n` `\t` `\\`; aynı başlık iki kez ya da eski (Türkçe) başlık adı testi düşürür; test dosyası `src/` dosyalarını `use` edebilir (M5) |

**Komut biçimi (B0):** `to:` ve `as:` tek token, `with`'ten önce, her biri bir kez (`check` almaz,
`run` `to:` almaz). `with`'ten sonra `anahtar:değer` öğeleri; aralarında `and` ya da `,` (ayrı token ya da
öğenin sonunda: `layer:sys,`). Anahtarlar `layer`, `target`, `profile`, `contracts` (config'i ezer;
`contracts:"while, for"` listenin yerine geçer, `contracts:""` boş liste) ve `args` (yalnız `run`; öğeler
programa olduğu gibi geçer, uncle isimleri çözmez: `args:"input:a.txt, repeat:5"` → `argv(1)` =
`input:a.txt`, `argv(2)` = `repeat:5`). Çok parçalı değer kabuğun tırnağıyla gelir; uncle onu virgüllerden
böler ve öğelerin kenar boşluklarını kırpar (öğe içinde boşluk olabilir). Değer tırnak içinde yazılır
(tırnaksız `{{…}}`'yi kabuk açabilir). `{{ … }}` değişmez bir gruptur: içi virgül, boşluk ve baş/son
boşluklarıyla olduğu gibi kalır, `{{` ve `}}` atılır; öğenin herhangi bir yerinde, birden çok kez olabilir
(`args:"title:{{Merhaba, dünya}}, repeat:5"` → `title:Merhaba, dünya` ve `repeat:5`). Bilinen sınırlar:
grup dışında öğe içinde virgül, grubun içinde `}}` olamaz. Boş öğe (`a,,b`, `a, `), kapanmamış `{{` ve eşi
olmayan `}}` hatadır; boş değer (`args:""`) boş listedir. Aynı kural `contracts` ve `// args:` için
geçerlidir. Bilinmeyen ya da
tekrarlanan anahtar, eksik/fazla ayırıcı ve eski biçim (`to out`, `with -layer:sys`) CLI hatasıdır
(`error: …`, ipuçlu); geçersiz değer konumsuz E0021.

Çıkış kodları: teşhis 2; `uncle test`'te başarısız test 1. Teşhiste stdout boş kalır ve çıktı dosyası
yazılmaz (eski çıktı da korunur). Çıktı geçici dosyaya yazılıp `rename` edilir.

## Teşhis kodları

Tek kaynak: `crates/erkin_syntax/src/diag.rs`. Biçim: `error[KOD]: mesaj` + `  --> yol:satır:sütun`.

| Kod | Anlamı |
|---|---|
| E0001 | beklenmeyen karakter |
| E0002 | kapanmamış dize |
| E0003 | bilinmeyen kaçış |
| E0004 | sayı 64 bite sığmıyor |
| E0005 | sözdizimi: beklenen ≠ bulunan |
| E0006 | çekirdekte olmayan sözcük ya da sahipsiz `/` `%` (kontrat gerektirir; `/ %` için `types` ipucu) |
| E0007 | tanımsız ad |
| E0008 | ad zaten tanımlı |
| E0009 | argüman sayısı uyuşmuyor |
| E0010 | `main` yok |
| E0011 | config katmanı kaynaktan düşük |
| E0012 | tanınmayan katman |
| E0013 | `len` dize sabiti dışında |
| E0014 | syscall'a 6'dan fazla argüman |
| E0020 | bilinmeyen config anahtarı |
| E0021 | geçersiz config değeri / `with` seçeneği / `run`'a `to` |
| E0030 | G/Ç hatası |
| E0031 | giriş dosyası yok |
| E0032 | geçersiz proje adı |
| E0033 | yol zaten var |
| E0034 | `store*` değer üretmez, ifadede kullanılamaz |
| E0035 | tanımsız etiket |
| E0036 | `static`, tampon (`let ad[N]`) ya da `const` adı atanamaz ve `&` alınamaz |
| E0037 | `raw` baytı 0..=255 olmalı |
| E0038 | `clobbers`'ta bilinmeyen yazmaç ya da `rsp`/`rbp` |
| E0039 | `static` boyutu sıfır olamaz; `let ad[N]`'de N sıfırdan büyük tamsayı literali olmalı; boyut adı sıfırdan büyük değerli bir `const` olmalı |
| E0040 | `meta.`/`base.`/`contract` kontrat dosyası dışında |
| E0041 | kontrat derleme anında `syscall`/`raw`/`argc`/`argv` kullanamaz |
| E0042 | kontrat adım sınırını aştı |
| E0043 | çekirdek kelimesi sahiplenilemez |
| E0044 | kelimeyi iki kontrat sahipleniyor |
| E0045 | kontratın kendi hatası (`meta.error`, VM'de sıfıra bölme ya da taşma, geçersiz adres, eksik kanca, meta işlevinin yanlış kullanımı) |
| E0046 | kontrat bulunamadı (aranan yollar listelenir) |
| E0047 | `extends` hedefi ya da `base.` kancası yok |
| E0048 | kontrat kendini `uses` ile kullanıyor |
| E0049 | `uses`/`extends` döngüsü |
| E0050 | meta çağrısında yanlış tutamaç türü |
| E0051 | ad başvurusuyla bulunan dosyada başka bir kontrat adı bildirilmiş |
| E0052 | kancalardan sonra hâlâ duran tür işareti (`: T`, `-> T`); `types` ipucu |
| E0053 | kancalardan sonra hâlâ duran `.` alan erişimi, `[]` indeks ya da `as` dönüşümü; `types` ipucu |
| E0054 | üst seviye bildirim hiçbir `program` kancasınca işlenmedi (kelime ve kontrat) |
| E0055 | `use` sözdizimi ya da yeri (dosya başında, `@katman`'dan sonra, en fazla bir; deyim olarak değil) |
| E0056 | `use` edilen dosya yok (aranan yol mesajda) |
| E0057 | dosya kendini `use` ediyor |
| E0058 | `use` edilmemiş dosyanın `pub` adı; ipucu "`use <dosya>` ekle" |
| E0059 | başka dosyanın özel adı: "`<ad>` `<dosya>` dosyasına özel" |
| E0060 | iki dosyada aynı `pub` ad; iki konum |
| E0061 | belirsiz ad: kendi özel adı ile `use` edilen dosyanın `pub` adı aynı |
| E0062 | `main` giriş dosyası dışında ya da `pub main` |
| E0063 | `src/` altında tanınmayan dosya ya da dizin (`contracts/` ve `config.erkin` hariç); konumsuz, yol mesajda |
| E0064 | ilk değerli static: öğe 0..=255 dışında ya da öğe sayısı N'den fazla |
| E0065 | `vm` hedefi `raw` çalıştıramaz (yüklemede; konum `raw` deyimi) |
| E0066 | vm: taklit edilmeyen sistem çağrısı ya da desteklenmeyen biçim (`open` bayrağı, `mmap` biçimi, kısmi `munmap`) |
| E0067 | vm: geçersiz bellek erişimi (genişlik, okuma/yazma, adres; fonksiyon adı) |
| E0068 | vm: sıfıra bölme ya da işaretli bölme taşması |
| E0069 | vm: yığın taştı (çerçeveler 8 MiB'ı aştı) |
| E0070 | `vm` hedefi yalnız `run` ve `test` ile çalışır (`compile`'da; konumsuz) |
| E0071 | karakter sabiti: boş, kapanmamış, birden fazla karakter, tek baytı aşan (`'ü'`) ya da basılamayan bayt (B1.5) |
| E0072 | `const`: değer tamsayı/karakter/`-literal`/`const` adı değil, `const` döngüsü, fonksiyon gövdesinde ya da kontrat dosyasında (B1.5) |
| E0073 | `break`/`continue` döngü dışında (kancalardan sonra kaldı); ipucu: `while`/`for` config'te mi (B1.5) |

Teşhisin konumu her zaman kendi dosyasını gösterir (M5): `--> <proje>/src/<dosya>.erkin:satır:sütun`.

E0022 (M2'deki "`contracts` boş olmalı") M3'te **kaldırıldı**.
