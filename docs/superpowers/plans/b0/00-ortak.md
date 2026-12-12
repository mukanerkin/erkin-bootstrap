# Basamak 0 — Güvenlik ağı — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** Erkin programını meta-VM'de koşturmak (`target = vm`): bellek erişimi denetimli, sistem çağrıları taklit, hatalar dosya:satır ve fonksiyon adıyla; `uncle test` her programı iki hedefte koşturup karşılaştırır.

**Tasarım (onaylı, tek kaynak):** [b0-guvenlik-agi.md](../../specs/b0-guvenlik-agi.md). Dilin bugünkü tanımı `docs/spec.md`.

**Mimari:**
- `erkin_core/ir.rs` + `lower.rs`: her IR komutuna kaynak konumu (`Function.spans`); kod üretici okumaz.
- `erkin_meta/run.rs` (yeni): VM'in program kipi — `run_program`, `ProgramIo`, `RealIo`.
- `uncle`: yeni komut biçimi (`to:`, `as:`, `with k:v and k:v`, `args:"…"`), `target = vm`, `uncle test`'te `argumanlar`/`girdi`/`hedef` başlıkları ve iki hedefte koşturma.

## Genel Kısıtlar

`CLAUDE.md` aynen geçerli (sıfır dış crate, `unsafe` yok, Türkçe yorum/test/teşhis, teşhis metinleri `diag.rs`'te, W^X, TDD, 5 stres turu, `temp_dir` yardımcısı). Ek olarak:
- **Bayt özdeşliği:** bütün mevcut projeler bayt bayt aynı ikiliyi üretir (`Function.spans` kod üreticiye girmez). Mevcut e2e testleri bunu sınar.
- **Kontrat kipi değişmez:** kontrat kodunda `syscall raw argc argv` hâlâ E0041; adım sınırları aynı.
- **Teşhis kodları:** E0065–E0070 (aşağıda). Kurucuların sahibi Görev 1.

## Paylaşılan arayüzler (sözleşme)

```rust
// erkin_core::ir  (Görev 1)
pub struct Function { .., pub spans: Vec<Span> }   // spans.len() == body.len(); kod üretici okumaz

// erkin_meta::run  (Görev 1, yeni dosya crates/erkin_meta/src/run.rs)
pub trait ProgramIo {
    fn read(&mut self, fd: u64, buf: &mut [u8]) -> i64;            // Linux dönüşü; hata -errno
    fn write(&mut self, fd: u64, data: &[u8]) -> i64;
    fn open(&mut self, path: &[u8], flags: u64, mode: u64) -> i64;  // bayraklar VM'de önceden denetlenir
    fn close(&mut self, fd: u64) -> i64;
    fn lseek(&mut self, fd: u64, off: i64, whence: u64) -> i64;
    fn clock_gettime(&mut self, clock: u64) -> Option<(u64, u64)>;  // (saniye, nanosaniye); bilinmeyen saat None → -EINVAL
    fn getrandom(&mut self, buf: &mut [u8]) -> i64;
}
pub struct RealIo { .. }
impl RealIo {
    pub fn new(stdin: Option<Vec<u8>>, capture_stdout: bool) -> RealIo;  // None: gerçek stdin; capture: stdout belleğe
    pub fn take_stdout(&mut self) -> Vec<u8>;                            // capture kipinde biriken stdout
}
impl ProgramIo for RealIo { .. }
/// Modülü program kipinde koşturur. Ok(çıkış kodu, 0..=255) ya da VM teşhisi (E0065–E0069, konumlu).
pub fn run_program(module: &Module, args: &[Vec<u8>], io: &mut dyn ProgramIo) -> Result<i32, Diagnostic>;

// uncle  (Görev 2: başlıklar ve argümanlar; Görev 3: hedef)
// `uncle <compile|run|check> <kaynak> [to:<dizin>] [as:<ad>] [with k:v (and|,) k:v ...]`; anahtarlar layer target profile contracts args
// tests/*.erkin başlıkları: `// argumanlar: a b`, `// girdi: …`, `// hedef: x86_64-linux-elf|vm`
```

**Teşhis kodları (Görev 1 kurucuları yazar):**

| Kod | Anlam | Konum |
|---|---|---|
| E0065 | `vm` hedefi `raw` çalıştıramaz (yüklemede) | `raw` deyimi |
| E0066 | vm: taklit edilmeyen sistem çağrısı ya da desteklenmeyen biçim (numara/ad, `open` bayrağı, `mmap` biçimi mesajda) | çağrı |
| E0067 | vm: geçersiz bellek erişimi (okuma/yazma, genişlik, adres) | komut + fonksiyon adı |
| E0068 | vm: sıfıra bölme ya da `sdiv` taşması | komut + fonksiyon adı |
| E0069 | vm: yığın taştı (çerçeveler 8 MiB'ı aştı) | çağrı + fonksiyon adı |
| E0070 | `vm` hedefi yalnız `run` ve `test` ile çalışır (`compile`'da) | konumsuz |

Fonksiyon adı mesajda iç önek (`$<modül>$`) gizlenerek, `(`ad` fonksiyonunda)` biçiminde yazılır.

## İnceleme Odağı

1. **Bayt özdeşliği**: `spans` eklenince hiçbir ikili değişmemeli. → Görev 1, 3.
2. **İki hedef aynı sonuç**: işaretsiz/işaretli aritmetik, kaydırma maskesi, `load` sıfır genişletme, `&&`/`||` kısa devre, ilk değerli static, argv — VM makine koduyla aynı. → Görev 1, 3.
3. **Konum doğruluğu**: VM teşhisi doğru dosyayı, satırı ve fonksiyonu gösterir; çok dosyalı projede ve kontrat açılımında. → Görev 1, 3.
4. **Sessizlik yasağı**: taklit edilmeyen her çağrı/bayrak/`raw` adıyla reddedilir; hiçbir test sessizce tek hedefe düşmez. → Görev 1, 2, 3.
5. **Gerçek G/Ç**: VM'de dosya açma/okuma/yazma ve stdin/stdout makine koduyla aynı baytları üretir; testte `girdi` iki hedefe aynı verilir. → Görev 1, 2, 3.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga | Durum |
|---|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | IR konumları, VM program kipi, sistem çağrısı taklidi, E0065–E0070 | `erkin_core/{ir,lower}.rs`, `erkin_meta/{run,lib}.rs` (+ `vm.rs` paylaşımı), `erkin_syntax/diag.rs`; `Function` kurulan yerlerde mekanik `spans` | — | 1 | ✅ `5eb2d74` |
| 2 | [gorev-02.md](gorev-02.md) | yeni komut biçimi (`to:`/`as:`/`with … and …`/`args:"…"`), `uncle test` başlıkları (`argumanlar`, `girdi`, `hedef`) — makine kodunda | `uncle/src/{cli,build,test,main}.rs` | — | 1 | ✅ `81fb04c`, `0ccb82a`, `816bd91` |
| 3 | [gorev-03.md](gorev-03.md) | `target = vm` bütünleşmesi, iki hedefte test, bütün e2e programlarının çapraz taraması, hatalı örnekler, `docs/spec.md` | `erkin_core/config.rs`, `uncle`, `tests/b0/`, `docs` | 1, 2 | 2 | ✅ (commit mesajında) |

**Dalga 1 notu (birleştirme `03c3f16`):** 820 test, 5 stres turu yeşil, 30 projenin ikilisi M5 ile bayt bayt aynı. Komut biçimi kullanıcı kararlarıyla genişledi: tırnak içi değerler virgülden bölünür, `{{ … }}` değişmez grup, `args` öğeleri (`ad:değer`) programa olduğu gibi geçer (adla arama Basamak 1 kütüphanesinde). `target:vm` henüz E0021 — Görev 3 bağlar.

**Dalga 2 notu (Görev 3):** `target = vm` bağlandı (`run` VM'de, `compile` E0070, `uncle test` iki hedefte).
Çapraz tarama 97 programı (54 proje, 8'i `tests/b0`, + 43 vaka) ve 3 projenin 16 `uncle test` testini iki
hedefte koşturdu: **kod üretici ile VM arasında fark çıkmadı.** `raw` kullanan tek program `tests/b0/ham`
(korpusta başka yok). 33 projenin ikilisi `c3b040e` ile bayt bayt aynı, 13 teşhis projesi aynı teşhisi verir.
