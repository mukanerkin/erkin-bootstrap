# Erkin ve uncle — tasarım: §8 Yol haritası · §9 Test stratejisi · §10 Kurucuya bırakılanlar

> Onaylı tasarım belgesinin bir bölümü. Dizin: [README.md](README.md)

## 8. Yol haritası

> 2026-12-12 (kullanıcı kararı): Thomas'a hazırlık için yeni bir M5 eklendi; optimizasyon M6'ya, arm64 M7'ye kaydı.
> 2026-12-12 (kullanıcı kararı, M5 sonrası): M6/M7 yerine yetenek merdiveni (§8.1).
> 2026-12-12 (kullanıcı kararı, B1 sonrası): basamak 1.5 "yazım kolaylıkları" eklendi; temel yazılışlar (karakter sabiti, çok satırlı liste, `const`) çekirdekte.

Her aşamanın bitiş ölçütü **çalıştırılarak** doğrulanır.

| Aşama | Kapsam | Bitti sayılır, eğer |
|---|---|---|
| **M0 — İskelet** | Workspace, `uncle help`, `uncle new`, test altyapısı, git | `uncle new merhaba` geçerli bir proje dizini üretir; `cargo test` yeşil |
| **M1 — Merhaba dünya** | Lexer/parser (çekirdeğin alt kümesi), `fn main`, `return`, dize sabiti, `syscall`, x86-64 kodlayıcı, W^X ayrık ELF64; `uncle compile/run/test` | §5'teki merhaba dünya derlenir, çalışır, doğru çıktıyı ve çıkış kodunu verir; kodlayıcı testleri baytları Intel kılavuzundan türetir |
| **M2 — Çekirdek tamam** | §5 tablosunun tamamı, teşhisler (satır/sütun), `uncle check` | Fibonacci, faktöriyel, `cat` çekirdekle yazılır ve testleri geçer; her ret adıyla teşhis verir |
| **M3 — Kontrat motoru** | Meta-VM, meta API, genel biçim ayrıştırma, `config.contracts`, kontrat arama | `while` ve `for` kontrat olarak yazılır ve çalışır; config'te yoksa adıyla reddedilir; kullanılmayan kontrat ikiliye bayt eklemez |
| **M4 — Türler kontrat olarak** | Tür işareti kancası; `u8…u64`, `i8…i64`, `struct`, dizi kontratları | Türlü bir program türsüz çekirdeğe iner; tür hatası kontratın teşhisiyle reddedilir |
| **M5 — Thomas hazırlığı** | Çok dosyalı projeler (`use`, `pub`), ilk değerli `static` ([m5-thomas-preparation.md](../m5-thomas-preparation.md)) | Üç dosyalı proje ve üç dosyaya bölünmüş SHA-256 çalışır; görünürlük hataları dosya yoluyla reddedilir |
| **M6 → ayrı yol** | Optimizasyon + profil (IR→IR kancası, `constfold`, `strength`) | Performans projeleri (kitapların "ölç-hızlandır" ailesi) isteyince açılır |
| **M7 → Basamak 7** | arm64 (QEMU); hedefin kontrata açılması kararı | Basamak 7'nin kabul testleriyle |

### 8.1 Yetenek merdiveni (M5'ten sonra)

> 2026-12-12 (kullanıcı kararı): M5'ten sonra Erkin, kullanıcının Türkçe programlama dilleri kitap
> serisindeki (`/projects/books/programlama-dilleri`) mini projeler ve capstone'lar yazılarak büyür.
> Girdi: [inventory-book-projects.md](../inventory-book-projects.md). Ürünler (Thomas, scbot,
> Ekmekçi, ERP …) acele değildir; "bu dille şu yapılabiliyor" vitrini ve piyasa ihtiyacını görmek
> içindir, uygun basamakta devreye girer.

**İlkeler**
- **Çekirdek temiz** (kullanıcı, 2026-12-13): çekirdeğe yalnız her türlü projenin ortak ihtiyacı girer; gerisi (ör. HTTP) kontrat.
- **Çekirdek ilkel kalır.** Yeni yetenek önce kontrat ya da Erkin ile yazılmış `use`'lanabilir
  dosya olarak aranır. Çekirdeğe (sözdizimi, IR, kodlayıcı) dokunmak ancak kontratla yapılamadığı
  gösterilirse ve kullanıcı onayıyla olur.
- **Her basamak bir capstone ile kapanır.** Kabul testi: kitap projelerinin Erkin sürümü, başvuru
  kodunun bir kez üretilip dondurulmuş çıktısıyla aynı çıktıyı verir.
- **Doğruluk dış ölçüyle:** başvuru çıktıları, Intel kılavuzu, bağımsız uygulamalar. Self-host sabit
  noktası tek başına doğruluk kanıtı sayılmaz.
- **Büyük dil kararları sırası gelince**, ayrı tasarım turuyla, seçenekli sorulur.
- Dile özgü projeler (sahiplik, Makefile, gas …) atlanır.

| Basamak | Erkin'e eklenen | Kabul (kitaplardan) | Karar | Vitrin |
|---|---|---|---|---|
| **0 — Güvenlik ağı** ✅ ([b0-safety-net.md](../b0-safety-net.md), `2fa12ee`) | Kullanıcı programını meta-VM'de koşturma (bellek erişimi denetimli, sistem çağrıları taklit); makine kodu ↔ VM çıktı karşılaştırması; kitap çıktısı karşılaştırma düzeni | Mevcut bütün e2e programları iki yolda aynı sonucu verir; sınır dışı erişim adıyla teşhis | Küçük | — |
| **1 — Bugün + küçük kütüphane** ✅ ([b1-today-and-library.md](../b1-today-and-library.md), `a9d77e0`) | Erkin ile yazılmış ortak yardımcılar (sayı↔metin, satır okuma, rastgele, zaman); projeler arası kütüphane paylaşımı | Envanterin `BUGUN` listesi (21) + **CHIP-8** | Kütüphanenin yeri | scbot backtest çekirdeği |
| **1.5 — Yazım kolaylıkları** ✅ ([b15-syntax-conveniences.md](../b15-syntax-conveniences.md), `33957cc`) | Çekirdek: karakter sabiti, çok satırlı liste, `const`; kontrat: `break`/`continue`, `match`, `enum` | CHIP-8 + `ada_hesap` + `c_sayac` yeniden yazılır, çıktılar aynı | Kullanıcı kararı: temel yazılışlar çekirdekte | — |
| **2 — Bellek ve veri yapıları** ([b2-memory-and-data-structures.md](../b2-memory-and-data-structures.md); bellek modeli profille seçilir, varsayılan `region`) | Ayırıcı, dinamik dize, büyüyen liste, sözlük | Kelime sayaçları, vektör, log analizi, ADT'ler | **Büyük:** serbest bırakma modeli | Thomas (Rust sürümü ölçü) |
| **3 — Kimlik** | Fonksiyon işaretçisi / dolaylı çağrı; kontratla ön/son koşul, değişmez | Ada sözleşmeli projeler + **raykilit** | Orta | — |
| **4 — Ondalık** | `f64` ya da kontratla sabit nokta | **Güdüm** + **mikrograd** | **Büyük** | SLM yolu |
| **5 — Dil yazmak** | Generic (kontratla şablon açma), zengin metin işleme | **minicw** | Büyük | Self-host provası |
| **6 — Eşzamanlılık ve ağ** | İş parçacığı, soket, HTTP | İşçi havuzu + **goping** | Büyük | Ekmekçi |
| **7 — Hedefler** | arm64 (eski M7), RISC-V, çıplak donanım, en son 16 bit | ARM/RISC-V projeleri + çekirdek capstone'ları | Orta | — |
| Ayrı yollar | Optimizasyon (eski M6) — **benchmark takımıyla ölçülür** (kullanıcı, 2026-12-13: küçük programlarla Erkin vs assembly vs C vs Rust vs Zig; ikili boyutu ve hız), C ABI, EVM | İsteyen proje çıkınca | Sırası gelince | — |
| Sonra | `class`/`interface` kontratları, `uncle doc`, `@script` yorumlama, `.e`, Windows/PE, **self-host** (ölçüt: kendini derleyen derleyici bütün testleri ve kitap projelerini aynı ikiliyle derler) | — | — | — |

## 9. Test stratejisi

- **Kodlayıcı:** her komut için bayt seviyesinde birim testi; beklenen baytlar
  kılavuzdan türetilir, çıktıdan değil (yoksa test totolojidir).
- **Uçtan uca:** `tests/` altındaki Erkin programları derlenir, çalıştırılır,
  stdout ve çıkış kodu beklentiyle karşılaştırılır. Aynı takım `uncle test`'in
  de ilk müşterisidir.
- **Teşhis:** her ret durumu için "bu program şu kodla reddedilmeli" testi.
- **Kontratlar (M3+):** kontrat çıkışı (indirilmiş çekirdek AST) metin olarak
  basılabilir ve altın dosyayla karşılaştırılır.

## 10. Kurucuya bırakılanlar

- Crate içi modül düzeni, AST/IR veri yapılarının ayrıntısı.
- Lexer'ın Unicode politikası (tanımlayıcılar ASCII, dizeler UTF-8 — öneri).
- ELF ayrıntıları (segment hizalaması, başlangıç adresi) — W^X şartıyla.
- Meta-VM'in iç tasarımı (ağaç yürüten mi, IR yorumlayıcısı mı); dışarıya
  görünen tek şey meta API.
- Teşhis metinlerinin kelimesi kelimesine hali.
