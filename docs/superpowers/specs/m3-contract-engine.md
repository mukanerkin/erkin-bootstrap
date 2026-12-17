# M3 — Kontrat motoru — tasarım

Tarih: 2026-12-11 · Durum: **kullanıcı tarafından onaylandı** (2026-12-11)

Üst belge: [uncle-design/04-contract-model.md](uncle-design/04-contract-model.md) (§4).
Bu belge §4'ü M3 için somutlaştırır; §4 ile çelişirse §4 kazanır, çelişki buraya
yazılır.

> "Kullanıcı kararı" diye işaretli olanları kullanıcı söyledi; "mühendis
> önerisi" gerekçesiyle yazıldı ve itiraza açıktır.

---

## 1. Amaç ve bitiş ölçütü

`while` ve `for` çekirdekten çıkıp **kontrat** olur; çekirdek değişmez, dil
projeye göre genişler.

M3 bitti sayılır, eğer:

1. `contracts/while.erkin` ve `contracts/for.erkin` (kurulumla gelen) Erkin ile
   yazılmıştır ve `contracts = [while, for]` diyen bir proje onları kullanarak
   `fib`'i `while` ile, bir toplamı `for i in 0..10` ile yazıp doğru sonuç alır.
   İç içe `for` içinde `while` çalışır. Aynı fonksiyonda iki ayrı
   `for i in ...` döngüsü çalışır (çekirdekte bir ad bir kez bildirilir; `for`
   kontratı `meta.declared(i)` ile ikinci döngüde `let` yerine atama üretir).
2. Config'te listelenmemiş `while` → E0006 + ipucu: *"`while` sözdizimini
   tanıyan bir kontrat yok; config.erkin'deki `contracts` listesine eklemeyi
   unuttun mu?"*
3. Listelenmiş ama kullanılmayan bir kontrat **ikiliye tek bayt eklemez**:
   aynı program `contracts = []` ve `contracts = [while, for]` ile bayt bayt aynı
   ikiliyi üretir.
4. Projedeki `while extends while` kurulumdakini genişletir; `base.lower(form)`
   alttakini çağırır; zincir `uncle check` çıktısında görünür.
5. Kontratın derleme anında `syscall`/`raw`/`argc`/`argv` kullanması, sonsuz
   döngüsü, yanlış tutamaç türü — her biri kontratın adıyla reddedilir.

## 2. Yaklaşım (kullanıcı kararı)

**Meta-VM çekirdek IR'ı yorumlar.** Kontrat kodu uygulama kodunun yolundan
geçer: parse → `lower` → `ir::Module`. Yeni `erkin_meta` crate'i bu IR'ı adım
adım çalıştırır. `meta.*` çağrıları tek bir yeni IR komutuna iner. Gerekçe: dilin
anlamı tek yerde kalır (kod üretici + aynı IR'ın yorumlayıcısı), ikinci bir
dil uygulaması yazılmaz; aynı VM ileride `uncle run`'ın `@script` yorumlama
modunu da taşır.

Elenenler: AST yürüten ayrı yorumlayıcı (anlam iki yerde yazılır — eski
projenin borcu), kontratı native derleyip alt süreçte koşturmak (tutamaç
taşıma ve korumalı alan karmaşık).

## 3. Kontrat dosyası — mühendis önerisi (§4.3–4.4'ün somut hali)

```erkin
// contracts/for.erkin
@metal

contract for {
    keywords [for]
    uses [while]                       // isteğe bağlı: kontrat kodunda while kullanmak için

    parse(cur) {
        let i    = meta.parse_ident(cur)
        meta.expect_word(cur, "in")
        let from = meta.parse_expr(cur)
        meta.expect_symbol(cur, "..")
        let to   = meta.parse_expr(cur)
        let body = meta.parse_block(cur)
        let f = meta.list()
        meta.list_push(f, i)
        meta.list_push(f, from)
        meta.list_push(f, to)
        meta.list_push(f, body)
        return f
    }

    lower(form) { ... }                // çekirdek deyim bloğu döndürür
    fn yardimci(x) { ... }             // serbest yardımcı fonksiyonlar
}
```

- Dosyada tam bir `contract` bildirimi olur; başlık:
  `contract <ad> [extends <ad> | extends "<yol>"] { ... }`.
- Gövdede sırası serbest: `keywords [..]`, `uses [..]`, `parse(cur) {}`,
  `lower(form) {}`, `fn ad(..) {}`. `parse` ve `lower` en fazla birer kez.
- `contract`, `extends`, `keywords`, `uses`, `meta.`, `base.` **yalnız kontrat
  dosyasında** anlamlıdır. Uygulama kodunda `meta.x(...)`/`base.x(...)` → E0040.
- Lexer `.` ve `..` için `Op(".")` / `Op("..")` üretir (bugün `Other('.')`).
  Parser `meta.<ad>(...)` ve `base.<ad>(...)` biçimini nitelikli çağrı olarak
  okur; `<ad>` bir anahtar kelime olabilir (`meta.return`, `meta.let`).
  Uygulama kodunda `.` başka hiçbir yerde anlam taşımaz (E0006).
- `parse` yazılmazsa varsayılan biçim: `<kelime> <ifade> { <blok> }` →
  `[expr, block]` listesi (`while` buna uyar).

## 4. Genişletme (kullanıcı kararı, 2026-12-11)

- `extends` yok + aynı ad → **üzerine yazma**: alttaki tamamen gölgelenir.
- `extends X`:
  - X kontratın **kendi adıysa** arama kendi kademesinin **bir altından**
    başlar (proje → kullanıcı → kurulum); zincir en fazla üç halka, döngü
    imkânsız.
  - Başka bir adsa normal arama sırasıyla; tırnaklı yol → tam o dosya.
- Yazılmayan kanca (`parse`, `lower`) kalıtılır; yazılan yerini alır ve
  alttakini `base.parse(cur)` / `base.lower(form)` ile çağırabilir.
  `keywords` kalıtılır, yenileri eklenebilir. Yardımcı `fn`'ler kalıtılmaz
  (her kontrat kendi yardımcılarını görür).
- Kontrat kendi adını `uses` ile kullanırsa → E0048 *"kendini kullanamaz;
  alttakini mi kastettin? `extends` yaz"*.

## 5. Kontrat arama (kullanıcı kararı + mühendis ekleri)

Config: `contracts = [while, for, "vendor/x.erkin"]`. Ad → aranır; tırnaklı yol
→ proje köküne göreli, tam o dosya, arama yok.

Ad için sıra:

1. `<proje>/src/contracts/<ad>.erkin`
2. `$ERKIN_HOME/contracts/<ad>.erkin` (yoksa `~/.erkin/contracts/<ad>.erkin`;
   Windows'ta `%USERPROFILE%\.erkin`)
3. kurulum: `$UNCLE_CONTRACTS_DIR` (testler ve geliştirme için) yoksa
   `<uncle ikilisinin dizini>/contracts/<ad>.erkin`

Bulunamazsa E0046, aranan üç yol listelenir. `uses` aynı sırayla çözülür.
Bağımlılık döngüsü E0049. Kontrat dosyalarının `@katman`ları katman kuralına
dahildir (§4.5.1: ağaç = kaynak + kontratlar).

**Görünürlük:** `uncle check` başarıda çözülen kontratları zincirleriyle basar:

```
sorun yok: p
kontrat while → src/contracts/while.erkin ⟶ /usr/local/uncle/contracts/while.erkin
kontrat for   → /usr/local/uncle/contracts/for.erkin
```

## 6. Akış

1. Config okunur, kontrat listesi çözülür (zincir + `uses`), her kontrat dosyası
   parse edilip **kontrat modülü** olarak IR'a indirilir. Kelime tablosu kurulur
   (kalıtılanlar dahil). Çekirdek kelimesi sahiplenilirse E0043; iki kontrat
   aynı kelimeyi sahiplenirse E0044 (ikisinin adıyla).
2. Uygulama kaynağı parse edilir. Deyim başında **kelime tablosundaki** bir ad
   görülürse parser ayrıştırmayı devreder: VM `parse(cur)`'u koşturur, sonra
   hemen `lower(form)`'u. Dönen çekirdek deyim bloğu çevreleyen deyim listesine
   **yerinde açılır**. `meta.parse_block` gövdeyi çekirdek parser'la okur; gövde
   içindeki başka kontrat biçimleri de aynı yoldan açılır (iç içe çalışır).
3. Sonuç tamamen çekirdek AST'dir; `lower` ve kod üretimi M2'deki gibi devam
   eder. **Kontrat kodu ikiliye hiç girmez.**

Kelime tablosundaki adlar uygulamada değişken/fonksiyon adı olamaz (E0008).

## 7. Meta API v1 — mühendis önerisi

Tüm değerler kelimedir; AST parçaları **tutamaçtır** (0 = boş). Her çağrı
argüman türlerini çalışma anında denetler; yanlış tür → E0050 (kontrat adı +
`meta.` fonksiyonu + beklenen tür). Dize argümanları çekirdek dize sabitleridir
(VM belleğinde NUL ile biter).

| Grup | Çağrı | Döndürür |
|---|---|---|
| okuma | `parse_expr(cur)` · `parse_block(cur)` · `parse_ident(cur)` | ifade · blok · ad |
| | `expect_word(cur, "in")` · `expect_symbol(cur, "..")` | 0 (uymazsa E0005, kullanıcının kaynağında) |
| | `peek_word(cur, "else")` | 1/0, tüketmez |
| bağlam | `declared(ad)` | 1/0: bu ad, açılmakta olan fonksiyonda **daha önce** parametre ya da `let` olarak bildirildi mi |
| kurma | `int(v)` · `name(ad)` · `binary("<", a, b)` · `call("f", liste)` | ifade |
| | `let(ad, ifade)` · `assign(ad, ifade)` · `expr_stmt(ifade)` · `label(etiket)` · `goto(etiket)` · `if_not_goto(ifade, etiket)` · `return(ifade)` | deyim |
| | `block()` · `block_push(blok, deyim_ya_da_blok)` | blok (iç bloklar düzleşir) |
| adlar | `new_label()` · `new_name()` | etiket · ad (kullanıcının yazamayacağı `$` içerir; çakışmaz) |
| liste | `list()` · `list_push(l, x)` · `list_get(l, i)` · `list_len(l)` | — |
| hata | `error(tutamaç, "mesaj")` | dönmez; E0045, tutamacın kaynak konumuyla |

`binary`'nin işleç dizesi çekirdeğin işleçleridir (`+ - * & | ^ << >> == != < <= > >=`).

## 8. Meta-VM — mühendis önerisi

- Yeni crate `erkin_meta` (`erkin_core`'a bağlı). `ir::Inst`'e tek komut eklenir:
  `Meta { func: MetaFn, args: u32 }`. Kod üretici bu komutu asla görmez
  (uygulama kodunda `meta.` E0040); kod üreticide `unreachable!` kolu.
- Bellek: kontrat başına doğrusal ve büyüyebilen bayt dizisi — dizeler,
  static'ler ve çağrı çerçeveleri orada; `&x` ve `load/store` çalışır.
- **Yükleme anında** kontrat modülü taranır: `Syscall`, `Raw`, `Argc`, `Argv` →
  E0041 (konumuyla, kontrat dosyasında). Çalışma anında bu kontrol tekrarlanmaz.
- Adım sınırı: tek bir kanca çağrısı başına 10 000 000 IR komutu → E0042.
- Sıfıra bölme → E0045 benzeri teşhis (kontrat adıyla), çökme değil.

## 9. Teşhis kodları (yeni)

| Kod | Ne |
|---|---|
| E0040 | `meta.`/`base.`/`contract` kontrat dosyası dışında |
| E0041 | kontrat derleme anında `syscall`/`raw`/`argc`/`argv` kullanamaz |
| E0042 | kontrat adım sınırını aştı |
| E0043 | çekirdek kelimesi sahiplenilemez |
| E0044 | kelimeyi iki kontrat sahipleniyor |
| E0045 | kontratın kendi hatası (`meta.error`, VM'de sıfıra bölme) |
| E0046 | kontrat bulunamadı (aranan yollar) |
| E0047 | `extends` hedefi bulunamadı |
| E0048 | kontrat kendini `uses` ile kullanıyor |
| E0049 | `uses` döngüsü |
| E0050 | meta çağrısında yanlış tutamaç türü |

Bir kontratın açtığı kodda doğan çekirdek hatası (ör. tanımsız ad) kullanıcının
kaynağındaki konumu gösterir ve mesajına *"(`while` kontratının açtığı kodda)"*
eklenir. E0022 kalkar.

## 10. Ek küçük iş

Rodata boşken ELF'e sıfır boyutlu `PT_LOAD` yazılmaz (M2 kapanışında görülen
pürüz).

## 11. M3 dışında (bilerek)

- `program(prog)` kancası → M4 (ilk müşterisi tür denetimi).
- İfade içi genişletmeler (`x[i]`, `a.b()`, `x: u32`) → M4.
- `provides` / `forbid`, profiller, katman yasak tabloları → M5.
- Ulaşılamayan fonksiyon ayıklama → çalışma anı kodu taşıyan ilk kontratla.
- `@script` yorumlama modu (`uncle run`'ın VM ile çalışması) → ayrı iş.

## 12. Kurucuya bırakılanlar

Meta-VM'in iç yapısı (yorumlama döngüsü, çerçeve düzeni), tutamaç arenasının
yapısı, kontrat modülü ile `base.` çağrılarının nasıl bağlanacağı, teşhis
metinlerinin kelimesi kelimesine hali.
