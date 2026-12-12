# Basamak 1 — Bugünkü Erkin, dizinli modüller ve küçük kütüphane — tasarım

Tarih: 2026-12-12 · Durum: **kullanıcı tarafından onaylandı** (2026-12-12) · **Basamak 1 tamam** (2026-12-12, `a9d77e0`)

> **Durum.** 21 kitap projesi ve CHIP-8 `tests/kitap/` altında; ~100 örnek çalıştırma iki hedefte başvuru
> çıktısıyla bayt bayt aynı. Dizinli `use` ve `lib/` kütüphanesi gerçek kullanımda sınandı. Ayrıntı ve
> bulgular: plan `b1/00-ortak.md` dalga notları.

Üst belgeler: [uncle-design/](uncle-design/README.md) (§8.1 yetenek merdiveni),
[envanter-kitap-projeleri.md](envanter-kitap-projeleri.md), [b0-guvenlik-agi.md](b0-guvenlik-agi.md),
[m5-thomas-hazirlik.md](m5-thomas-hazirlik.md), dilin bugünkü tanımı [docs/spec.md](../../spec.md).

## 1. Amaç

Erkin'in, dilde yeni bir özellik eklemeden, gerçek küçük programlar yazabildiğini **dış ölçüyle** göstermek:
kitap serisinden bugünkü Erkin'le yazılabilen 21 proje ve **CHIP-8** capstone'u, başvuru kodunun çıktısıyla
bayt bayt aynı çıktıyı, iki hedefte de (`x86_64-linux-elf`, `vm`) vermeli. Bunun için iki altyapı gelir:
**dizinli modüller** (kütüphane paylaşımı) ve uncle ile gelen **Erkin ile yazılmış küçük bir kütüphane**.

**Bitiş ölçütü:**
- Envanterin `BUGUN` listesindeki 21 proje (`envanter-kitap-projeleri.md`, "`BUGUN` ile yapılabilecekler")
  ve CHIP-8 `tests/kitap/` altında; her örnek çalıştırma iki hedefte başvuru çıktısıyla aynı stdout ve çıkış
  kodunu verir.
- `use third_party/foo/bar` ve `use text` (kurulum kütüphanesi) çalışır; bulunamayan modül aranan bütün
  yollarla reddedilir.
- M1–M5 ve Basamak 0 ikilileri bayt bayt aynı; Basamak 0'ın çapraz taraması yeşil.

## 2. Dizinli modüller — "CI4'teki gibi" (kullanıcı kararı, 2026-12-12)

Kullanıcının tarifi: `use` yol gösterir, dosya o yoldadır; neyin nerede olduğu belli, karmaşadan uzak.
CodeIgniter 4'teki gibi: **modül adı = dizin yolu** (namespace = dizin) ve **önce uygulamaya, sonra sisteme
bakılır** (`helper('text')` önce `app/Helpers`, yoksa `system/Helpers`).

```
use text, third_party/foo/bar
```

- `use` öğesi tanımlayıcı ya da `/` ile ayrılmış tanımlayıcı dizisidir: `a/b/c` → `a/b/c.erkin`.
  `..`, boş parça, `/` ile başlayan ya da biten yol E0055.
- Yol **her zaman projenin `src/` köküne göre** çözülür (yazan dosyanın dizinine göre değil; ana oturum
  kararı: aynı `use` satırı her dosyada aynı dosyayı gösterir).
- **Arama sırası** (ilk bulunan kazanır; kontrat aramasıyla aynı düzen):
  1. `<proje>/src/<yol>.erkin`
  2. `$ERKIN_HOME/lib/<yol>.erkin` (yoksa `~/.erkin/lib/<yol>.erkin`)
  3. `$UNCLE_LIB_DIR/<yol>.erkin` (yoksa `<uncle ikilisinin dizini>/lib/<yol>.erkin`)

  Hiçbirinde yoksa E0056; mesaj aranan bütün yolları listeler.
- **Proje kazanır:** aynı yol hem projede hem kütüphanede varsa projedeki seçilir (kontratlardaki "üzerine
  yazma" gibi; kullanıcı kütüphaneyi kendi projesinde değiştirip kullanabilir). Sessiz kalmasın diye
  `uncle check` her dış modül için `modül <yol> → <dosya>` satırı basar (kontrat satırları gibi).
- `src/` altında **alt dizin serbest** (M5'teki dizin için E0063 kalkar). `src/` altındaki her `.erkin`
  dosyası, alt dizinler dahil, M5'teki gibi derlemeye ve denetime girer. `src/contracts/` kontratlara
  ayrılmış kalır. `.erkin` dışı dosya ya da adı tanımlayıcı olmayan dosya/dizin hâlâ E0063.
- Projenin dışındaki (2. ve 3. kademe) dosyalar **yalnız `use` ile ulaşılınca** derlemeye girer; dışarıdan
  hiçbir şey kendiliğinden eklenmez. Bir kütüphane dosyasının kendi `use`'ları aynı arama sırasıyla çözülür.
- Görünürlük, özel adlar, dosya başına katman ve teşhis yolları M5'teki gibidir; modül adı artık yoldur
  (`third_party/foo/bar`). Teşhis kütüphane dosyasını mutlak yoluyla gösterir.
- **İleride (not):** CI4'ün `$psr4` eşlemesi gibi config'te bir öneki başka bir dizine bağlamak. Bu
  basamakta yok.

## 3. Kütüphane: `lib/`

- uncle ile birlikte, `contracts/`'ın yanında `lib/` dizininde gelir. Hiçbir projeye kendiliğinden girmez;
  `use text` yazan kullanır.
- **Erkin ile yazılır**, `@sys`, `types`/`while`/`for` kontratlarıyla. Kütüphaneyi kullanan proje bu
  kontratları `contracts` listesine yazar (yazmazsa mevcut E0006/E0052 ipuçları çıkar; dosya başına
  belgede yazılı).
- Modüller ve adlar (ana oturum kararı: yerleşiklerle — `load8`, `syscall`, `argc` — uyumlu olsun diye
  İngilizce; ad alanı olmadığı için fonksiyon adları önekli):
  - `text` — uzunluk, karşılaştırma, bellek kopyalama/doldurma, sayı ↔ metin (ondalık, taban 2–16),
    sabit noktalı yazım (`45000`, 2 basamak → `450.00`).
  - `io` — stdout/stderr'e yazma, sayı yazma, hizalı yazma, satır satır okuma (`LineReader`), dosya açma.
  - `args` — isimli argüman (`arg("input")` → `input:girdi.txt`'teki `girdi.txt`), isimsiz argümanlar
    (B0 §3: uncle `args` öğelerini olduğu gibi argv'ye geçirir; adla arama burada).
  - `rand` — işletim sisteminden tohum (`getrandom`) ve küçük bir PRNG.
  - `time` — monoton saat, duvar saati.
- Kütüphanenin kendi testleri iki hedefte koşar.

## 4. Kitap projeleri

- Her proje bir uncle projesidir: `tests/kitap/<kitap>_<proje>/` (ör. `tests/kitap/c_sayac`).
- **Örnek çalıştırmalar** `tests/kitap/<…>/ornekler/<ad>.*`: `.args` (isteğe bağlı, `args:` değeri),
  `.girdi` (isteğe bağlı stdin), `.cikti` (beklenen stdout), `.kod` (beklenen çıkış kodu). Ortak bir cargo
  testi bütün örnekleri iki hedefte koşturur.
- **Başvuru çıktısı:** başvuru kodu bir kez çalıştırılıp dondurulur (makinede C, Python, Rust, Ada, NASM,
  QEMU var). Go ve Zig kurulu değil; onların çıktısı kitap metnindeki örnek çıktılardan alınır.
  `ornekler/KAYNAK.md` her çıktının nereden ve hangi komutla geldiğini yazar.
- Port, başvurunun **davranışını** taşır; dile özgü süsü (Rust sahipliği, Ada sözleşmesi sözdizimi) Erkin'de
  karşılığıyla ya da elle denetimle yazar.

## 5. CHIP-8 capstone

Kitap 4'teki (Zig) emülatör: 4096 bayt bellek, 16 yazmaç, yığın, 35 opcode, font tablosu, 64×32 ekran, demo
ROM (0–4 rakamlarını çizer). Klavye ve gerçek zamanlama yok; çıktı belirlenimci. Bitiş: demo ROM'un terminal
çıktısı README'deki çıktıyla bayt bayt aynı (iki hedefte), opcode testleri `uncle test` ile.

## 6. Yaklaşımlar (kütüphane paylaşımı)

| | Yol | Karar |
|---|---|---|
| A | `use` yolu dosyayı gösterir, önce proje sonra kullanıcı ve kurulum `lib/` (CI4'teki gibi) | **Kullanıcı seçti**, dizinli yollarla genişletti |
| B | `config.erkin`'de `libs = [...]` + `use` | Bağımlılık iki yerde yazılır |
| C | Kütüphaneyi her projeye kopyalamak | Kopyalar ayrışır |

## 7. Kurucuya bırakılanlar

- Kütüphane fonksiyonlarının iç yazımı; plandaki imzalar sabittir.
- Örnek çalıştırmaların sayısı ve seçimi (başvurunun kitapta gösterdiği her çalıştırma en az bir örnek).
- Hangi tekrar ailesinden hangi temsilcinin yazılacağı envanterde seçilidir; diğerleri isteğe bağlı.
