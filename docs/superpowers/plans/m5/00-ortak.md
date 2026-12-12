# M5 — Thomas hazırlığı — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** Çok dosyalı projeler (`use`, `pub`, dosyaya özel adlar, dosya başına katman, dosya yollu teşhisler) ve ilk değerli `static`.

**Tasarım (onaylı, tek kaynak):** [m5-thomas-hazirlik.md](../../specs/m5-thomas-hazirlik.md). Dilin bugünkü tanımı `docs/spec.md`.

**Mimari:**
- `erkin_syntax`: `Span`'e dosya kimliği; `use`/`pub`/`static ad[N] = [..]` sözdizimi.
- `erkin_x86_64` + `erkin_meta/vm.rs`: ilk değerli static için RW veri segmenti / VM belleği.
- `uncle`: dosyaları bulur, her birini ayrı ayrıştırır, birleştirir (özel adları `$<dosya>$<ad>` yapar, görünürlüğü denetler), sonra `program` kancaları → `lower`.
- `erkin_meta` + `contracts/types.erkin`: dosya başına katman, kullanıcıya iç önek göstermemek, türlü ilk değerli static, `pub struct`.

## Genel Kısıtlar

`CLAUDE.md` aynen geçerli (sıfır dış crate, `unsafe` yok, Türkçe yorum/test/teşhis, teşhis metinleri `diag.rs`'te, W^X, TDD, 5 stres turu). Ek olarak:
- **Bayt özdeşliği:** tek dosyalı, ilk değerli static'i olmayan her mevcut proje bayt bayt aynı ikiliyi üretir. Mevcut e2e testleri bunu sınar; değişen ikili = hata.
- **Teşhis kodları:** E0055–E0064 (aşağıda). Kurucuların sahibi Görev 1.

## Paylaşılan arayüzler (sözleşme)

```rust
// erkin_syntax::span  (Görev 1)
pub struct Span { pub line: u32, pub col: u32, pub file: u32 }   // file 0 = tek dosya / giriş
impl Span { pub fn new(line: u32, col: u32) -> Span }            // file 0
// Diagnostic::render(path) değişmez; uncle doğru yolu `span.file` ile seçer.

// erkin_syntax::ast  (Görev 1)
pub struct Program { .., pub uses: Vec<(String, Span)>,          // `use a, b`
                         pub files: Vec<FileInfo> }               // birleşik programda dosya tablosu; tek dosyada boş
pub struct FileInfo { pub module: String, pub path: String, pub layer: Option<String> }
FnDef.public: bool · StaticDef.public: bool · Decl.public: bool
StaticDef.init: Option<Vec<(u64, Span)>>                         // `static ad[N] = [b0, ..]`, öğeler henüz denetlenmemiş
StaticDef.init_expr: Option<StaticInit>                           // türlü `static K: T = ..`; types kontratı indirir
pub enum StaticInit { Scalar(Expr), List(Vec<Expr>, Span) }       // `= 5` · `= [a, b, c]` (yalnız static ilk değerinde)
// Düğüm ağacında `static` düğümünün 0. çocuğu ilk değer: Scalar → ifade düğümü, List → `list` düğümü.
// `use` ve `pub` çekirdek anahtar kelimesi; `parse_with_file(src, host, file: u32)` her Span'e dosya kimliğini koyar.

// erkin_core::ir  (Görev 2)
pub struct Static { pub name: String, pub size: u64, pub init: Option<Vec<u8>> }

// uncle  (Görev 3)
pub fn load_project_sources(root: &Path, entry_module: &str, test_file: Option<&Path>)
    -> Result<(Program, Vec<PathBuf>), (PathBuf, Diagnostic)>    // birleşik program + dosya tablosu (indeks = Span.file)

// erkin_core::ir::MetaFn  (Görev 4)
LayerOf "layer_of" 1                                              // düğümün dosyasının katmanı (0..3)
StaticData "static_data" 3                                        // static_data(ad, n, bayt_listesi) → ilk değerli `static` düğümü (program modunda)
```

**Teşhis kodları (Görev 1 kurucuları yazar, Görev 3 kullanır):**

| Kod | Anlam |
|---|---|
| E0055 | `use` sözdizimi ya da yeri (dosya başında, `@katman`'dan sonra, en fazla bir) |
| E0056 | `use` edilen dosya yok (aranan yol mesajda) |
| E0057 | dosya kendini `use` ediyor |
| E0058 | `use` edilmemiş dosyanın `pub` adı; ipucu "`use <dosya>` ekle" |
| E0059 | başka dosyanın özel adı; "`<ad>` `<dosya>` dosyasına özel" |
| E0060 | iki dosyada aynı `pub` ad; iki konum |
| E0061 | belirsiz ad (kendi özel adı ile `use` edilen dosyanın `pub` adı aynı) |
| E0062 | `main` giriş dosyası dışında ya da `pub main` |
| E0063 | `src/` altında tanınmayan dosya ya da alt dizin (`contracts/` ve `config.erkin` hariç) |
| E0064 | ilk değerli static: öğe 0..=255 dışında ya da öğe sayısı N'den fazla |

## İnceleme Odağı

1. **Bayt özdeşliği** tek dosyalı projelerde (M1–M4 e2e testleri). → Görev 1, 2, 3.
2. **Konumlar:** her teşhis doğru dosyayı gösterir; kontrat genişletmesinden ve `program` kancasından gelen teşhisler dahil. → Görev 1, 3, 5.
3. **Özel ad yeniden adlandırma:** iki dosyada aynı adlı özel fonksiyon ve `static`; `program` kancası ikisini ayırt eder; kullanıcı mesajda kendi adını görür. → Görev 3, 4.
4. **Dosya başına katman:** `@sys` dosyası türsüz parametreyi reddeder, aynı projedeki `@metal` dosyası kabul eder; config katmanı en yüksek dosya katmanından düşükse E0011. → Görev 3, 4.
5. **Veri segmenti:** ilk değerli static yazılabilir, çalıştırılamaz; BSS ve rodata adresleri bozulmaz; meta-VM'de de ilk değerler doğru. → Görev 2.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga | Durum |
|---|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | `Span.file`, `use`/`pub`/ilk değerli static sözdizimi, E0055–E0064 kurucuları | `erkin_syntax` (+ diğer crate'lerde mekanik `Span` uyarlaması) | — | 1 | ✅ `31f4f0b` |
| 2 | [gorev-02.md](gorev-02.md) | IR `Static.init`, ELF veri segmenti, meta-VM ilk değerleri | `erkin_core/ir.rs`, `erkin_x86_64`, `erkin_meta/vm.rs` | — | 1 | ✅ `b48c3ae` |
| 3 | [gorev-03.md](gorev-03.md) | uncle: dosya bulma, birleştirme, görünürlük, dosya yollu teşhis, `uncle test` ile `use`, ilk değerli static'in indirilmesi | `uncle` | 1, 2 | 2 | ✅ `1ea0ebe` |
| 4 | [gorev-04.md](gorev-04.md) | meta: `layer_of`, iç önek gizleme; `types`: dosya başına katman, türlü ilk değer, `pub struct` | `erkin_meta/{program,host}.rs`, `erkin_core/ir.rs` (MetaFn), `contracts/types.erkin` | 1, 2 | 2 | ✅ `e0fd159`, `38b6fc5`, `dea060f` |
| 5 | [gorev-05.md](gorev-05.md) | uçtan uca: üç dosyalı proje, bölünmüş SHA-256, teşhisler, `tests/` + `use`, `docs/spec.md` | `crates/uncle/tests/m5.rs`, `tests/m5/`, `docs`; ek: `uses_file`, `types` yapı `use` denetimi | 3, 4 | 3 | ✅ (bu commit) |

**Dalga 1 notu (birleştirme `4c69104`):** `StaticDef.init` → `ir::Static.init` aktarımı birleştirmede yapıldı (sessiz kayıp hatası); Görev 3 bunu yeniden yapmaz, yalnız uçtan uca testini yazar. Görev 2'nin ELF düzeni ayrıntıları (veri segmenti varken giriş 0x400120, 4 program başlığı yuvası) Görev 5'in `docs/spec.md` işine girer.

**Dalga 2 notu (birleştirme `7dec9f1`):**
- **Karar (ana oturum):** kontrat bildirimlerinin (`Decl`, ör. `struct`) adları `$<modül>$` ile yeniden adlandırılmaz; bildirimin sahibi kontrattır. uncle yalnız `fn`/`static` adlarını yeniden adlandırır ve E0058–E0062'yi onlar için verir. Yapı görünürlüğünü, aynı adlı özel yapıları ve iki dosyada aynı `pub struct`'ı `types` kontratı (dosya, ad) anahtarıyla çözer (E0045).
- **Yeni meta API (yalnız program kancasında; genişletmede E0045):** `layer_of(h)`, `static_data(ad, n, baytlar)`, `file_of(h)`, `is_pub(h)`, `file_text(i, adr, max)`. `layer_of` planda "iki modda" yazıyordu; genişletme modunda katman ve dosya tablosu olmadığı için yalnız program modunda.
- **Sözleşme sapması:** `load_project_sources`'a kontrat genişletici için `host: &dyn FormHost` parametresi eklendi (yalnız uncle kullanır).
- **Açık kalan:** (1) `use` edilmemiş dosyanın `pub struct`'ı görünür; yapılar için E0058 karşılığı yok (`types` `use` ilişkisini bilmiyor) → Görev 5. (2) Adı `v3`/`L3` biçiminde olan özel fonksiyonun iç öneki teşhiste görünebilir (kontrat üretimi adlarla ayırt edilemiyor); bilinen sınır, spec'e yazılır.

**Dalga 3 notu (Görev 5):**
- Altıncı meta API `uses_file(i, j)` (ana oturum onayıyla): 1/0, `i == j` ya da i. dosyada `use <j>`; yalnız program kancasında; tablo dışı indeks E0050; tek dosyada (0, 0) → 1. `types` bununla `use` edilmemiş dosyanın `pub struct`'ını E0045 ile reddeder, ipucu modül adıyla ("`use nokta` ekle"); test dosyasının yapısı `src`'den görünmez, ipucusuz.
- Görev 4'ün `m5_types.rs` yardımcısı `cok_dosya` dosyaların `uses`'ını birleştirmiyordu ve `cok_dosya_pub_struct_baska_dosyada` `use`'suz yazılmıştı; yeni kurala göre düzeltildi (test programı hatası, derleyici değil).
- İlk değerli static listesi tek satırda yazılır (lexer satır sonunu deyim sonu sayar); `sha256_bolunmus`'ta K tek satır.
