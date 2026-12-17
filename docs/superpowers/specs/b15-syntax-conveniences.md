# Basamak 1.5 — Yazım kolaylıkları — tasarım

Tarih: 2026-12-12 · Durum: **kullanıcı tarafından onaylandı** (2026-12-12) · **Basamak 1.5 tamam** (2026-12-13, `33957cc`)

> **Durum.** CHIP-8, `ada_hesap`, `c_sayac`, `lib/text`, `lib/args` yeni özelliklerle yeniden yazıldı; davranış
> iki hedefte değişmedi. Önce/sonra ve yetmeyen yerler: [b15-before-after.md](b15-before-after.md).

Üst belgeler: [uncle-design/](uncle-design/README.md) (§8.1 yetenek merdiveni), [b1-today-and-library.md](b1-today-and-library.md),
dilin bugünkü tanımı [docs/spec.md](../../spec.md).

## 1. Neden

Basamak 1'de dört oturum (kütüphane, 13 üst düzey proje, 8 assembly projesi, CHIP-8) bağımsız olarak aynı
eksikleri yazdı: karakter sabiti yok (`':'` yerine `58`), `break`/`continue` yok, adlı sabit yok, `switch`
yok, ilk değer listesi tek satır. Kullanıcı: *"birisi `:` yazmak yerine `58` yazsın… bu gibi şeyleri
kontratlara değil, çekirdek özelliklere eklemek gerekir."*

**Bölüşüm (kullanıcı kararı):** sabit yazılışlar ve temel sözdizimi **çekirdekte**; anlam katan, projeye göre
değişebilecek yapılar **kontratta**.

| Özellik | Yer |
|---|---|
| Karakter sabiti `'a'` | çekirdek |
| Çok satırlı liste | çekirdek |
| `const AD = değer` | çekirdek |
| `break` / `continue` | `while`/`for` kontratları (döngüler M3'ten beri kontrat) |
| `match` | yeni kontrat |
| `enum` | yeni kontrat |

Kapsam dışı: ad alanı (`io.print`; `e.alan` ile çakışır, ayrı tasarım turu), yapı kopyalama/döndürme
(basamak 2), derleme anı hesabı (basamak 5), UTF-8 karakter sabiti.

## 2. Onaylanan sözdizimi

```erkin
const W = 64
pub const BOYUT = 2048

static font: [u8; 10] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0,
    0x20, 0x60, 0x20, 0x20, 0x70,
]

enum Renk { Kirmizi, Yesil, Mavi = 5 }

fn sinif(c: u8) -> u64 {
    match c {
        'a', 'e' => { return 1 }
        '0' => { return 2 }
        _ => { return 0 }
    }
}

fn ara(p: *u8) -> u64 {
    let i: u64 = 0
    while i < BOYUT {
        if p[i] == '\n' { break }
        i = i + 1
    }
    return i + Renk.Mavi
}
```

## 3. Çekirdek

**Karakter sabiti.** `'x'` bir tamsayı sabitidir (`'a'` = 97); tamsayı literalinin geçtiği her yerde geçer ve
`types` kontratında literal kuralına girer (`let c: u8 = 'a'`). İçerik tek bir ASCII baytıdır (0x20–0x7E) ya
da kaçış: dizelerdekiler (`\n \t \\ \" \0`) ve `\'`. Boş `''`, kapanmamış, birden fazla karakter ve tek
baytı aşan (UTF-8 çok baytlı, ör. `'ü'`) karakter **E0071**; bilinmeyen kaçış mevcut E0003.

**Çok satırlı liste.** Çekirdeğin okuduğu köşeli parantezli listelerde — `static ad[N] = [...]`, türlü
`static` ilk değeri, `raw [...]`, `clobbers [...]` — `[` ile `]` arasındaki satır sonları ve yorumlar yok
sayılır; sondaki virgül serbesttir. Satır sonunun deyim bitirmesi kuralı listenin dışında aynen geçerli.

**`const`.**
- Yalnız üst seviyede: `const AD = değer`, `pub const AD = değer`. Değer: tamsayı literali, karakter sabiti,
  `-literal` ya da başka bir `const` adı (döngü E0072). İşlem yok (çekirdek hesap yapmaz).
- İfadelerde, `static ad[N]`, `let ad[N]` ve tür ifadesinde `[T; N]` boyutu olarak kullanılabilir.
- Çekirdek `const` adlarını **kancalardan önce** değerleriyle değiştirir ve tanımları siler: kontratlar
  `const` görmez, yerinde tamsayı literali görür (böylece `types` literal kuralı kendiliğinden işler).
- Görünürlük M5 kurallarıyla (`pub`, `use`, E0058–E0061); dosyaya özel `const` adları çakışmaz.
- Atama ve `&`: E0036 (mesaj `const`'u da anar). Değer kuralı ihlali ve kontrat dosyasında `const`: E0072.
- Kullanılmayan `const` ikiliye hiçbir şey eklemez; `const` ile yazılan değer literal ile yazılanla aynı
  ikiliyi üretir.

## 4. Kontratlar

**`break` / `continue`** — *çekirdek okur, kontrat anlamlandırır* (M4-1'deki `/`, `%` deseni). Çekirdek
`break` ve `continue` deyimlerini okur ve AST'te tutar, anlam vermez. `while` ve `for` kontratlarının
`lower` kancası, kendi gövdesinde hâlâ duran `break`/`continue` deyimlerini kendi etiketlerine `goto` ile
değiştirir (iç döngü önce açıldığı için kendi deyimlerini almış olur). Bunun için tek bir meta işlevi:
`meta.bind_jumps(blok, kir_etiketi, devam_etiketi)` (blokta kalan `break`/`continue`'ları etiketlere bağlar;
her kancada çalışır). `for`'da `continue` sayacı artırdıktan sonra koşula döner. Kancalardan sonra hâlâ duran
`break`/`continue` **E0073** (döngü dışında; ipucu: döngü kontratı config'te mi?).

**`match`** (`contracts/match.erkin`):
- `match <ifade> { <kol>… }`; kol: `desen, desen => { blok }`; varsayılan kol `_ => { blok }` (en fazla bir,
  sonda). Desen: tamsayı literali, karakter sabiti, `-literal`, ad (`const` kancadan önce literal olur) ya
  da `Ad.Uye` (enum değeri).
- İfade bir kez hesaplanıp üretilmiş bir değişkende tutulur; kollar sırayla `==` ile denetlenir; ilk eşleşen
  kol koşar, düşme yok. `_` yoksa eşleşmeyen durumda hiçbir şey olmaz. Şimdilik yalnız deyim.
- Aynı desenin iki kez yazılması, `_`'nin sonda olmaması, boş `match` E0045 (kontrat teşhisi).

**`enum`** (`contracts/enum.erkin`):
- Üst seviye bildirim: `enum Ad { A, B, C = 5 }` (çok satırlı olabilir; `,` ya da satır sonu ayırır). Değerler
  0'dan başlar, `= N` sonrakini N+1'den sürdürür. `N` tamsayı literali ya da karakter sabiti.
- Erişim `Ad.A`: `program` kancası `Ad.A` alan düğümlerini tamsayı literaliyle değiştirir. `pub enum` başka
  dosyalarda (`use` ile) görünür; özel enum dosyaya aittir (`file_of`/`is_pub`/`uses_file`, `types`'taki
  yapılar gibi).
- `enum` adı şimdilik tür adı değildir. Bilinmeyen üye, aynı üye iki kez, aynı değer iki kez E0045.
- **Sıra:** `enum`'un kancası `types`'tan önce koşmalı: `contracts = [enum, types, …]` (yoksa `types` `Ad.A`'yı
  yapı alanı sanar). `lib/README.md` ve `docs/spec.md` bunu yazar.

## 5. Bitiş ölçütü

- `tests/kitap/zig_chip8`, `tests/kitap/ada_hesap`, `tests/kitap/c_sayac` (ve `lib/text.erkin`, `lib/args.erkin`)
  bu özelliklerle yeniden yazılır; bütün kitap örnekleri ve testleri iki hedefte değişmeden geçer.
- `docs/superpowers/specs/b15-before-after.md`: aynı kod parçalarının önce/sonra hali yan yana.
- Bu özellikleri kullanmayan bütün mevcut programlar bayt bayt aynı ikiliyi üretir.

## 6. Kurucuya bırakılanlar

- `bind_jumps`'ın iç gezinmesi; kural: iç döngünün bağladığı deyimler bir daha bağlanmaz.
- `match`'in ürettiği değişken ve etiket adları (`new_name`/`new_label`).
- Teşhis metinlerinin kelimesi kelimesine hali.
