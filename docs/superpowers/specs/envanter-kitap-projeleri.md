# Envanter: kitap serisi projelerinin Erkin yetenek tablosu

Durum: girdi belgesi (karar değil). Tarih: 2026-12-12.
Kaynak: `/projects/books/programlama-dilleri` (10 kitap, 117 mini proje, 10 capstone). Kaynağa
dokunulmadı; yalnız okundu.

Bu belge, "kitap projelerini Erkin'de yazarak dili büyütme" kararının girdisidir. Her mini projenin
Erkin'den ne istediğini, bugünkü Erkin'le (M5 sonu, `docs/spec.md`) karşılaştırarak listeler.
Basamak sırası ve dil kararları **taslaktır**; karar ana oturumundur.

## Okuma yöntemi ve güven

- 117 mini proje dosyasının her birinin başlığı, giriş paragrafı ve "Hedef/Amaç" bölümü okundu; kod
  bloklarında kullanılan kütüphane ve kavramlar (`rand`, `HashMap`, `f64`, `thread`, `printf`, `svc`
  vb.) dosya içinde arandı. Belirsiz olanlarda başvuru kodu açıldı (ör. Go `envanter` fiyatları
  kuruş tamsayısıyla tutuyor, `float64` yalnız yazdırmada; Rust `minicw` sayıları `f64`).
- 10 capstone'un bütün alt bölüm dosyalarının girişi okundu; başvuru kodlarının dosya listesi ve
  kritik yerleri (CHIP-8 rastgele opcode'u, RISC-V çekirdeğin komut listesi, güdüm `math.h` kullanımı)
  kontrol edildi.
- Dosyaların tamamı satır satır okunmadı. Gövdeden çıkarılan ama doğrulanmayan yargılar
  **(tahmin)** diye işaretli.

## Bugünkü Erkin (özet, ölçüt olarak)

Var: x86-64 Linux ELF, libc yok; `syscall` ile her sistem çağrısı (`read`, `write`, `open`, `mmap`,
`getrandom`, `clock_gettime`, `clone` … hepsi ham olarak çağrılabilir); `argc()`/`argv(i)`;
tamsayılar (`types`: u8…u64, i8…i64, `word`), işaretçi `*T`, `struct`, sabit dizi `[T; N]`, yığında
tampon `let ad[N]`, `static` (ilk değerli dahil), çok dosyalı proje (`use`/`pub`), `while`/`for`
kontratları, katmanlar, `raw` bayt gömme (ör. `rdtsc`, `rdrand`), `uncle test` (çıkış kodu + stdout).

Yok: heap/ayırıcı, dinamik dize, büyüyen liste, sözlük, ondalıklı sayı, iş parçacığı soyutlaması, ağ
soyutlaması, biçimli yazdırma kütüphanesi, fonksiyon işaretçisi / dolaylı çağrı (tahmin: spec'te
geçmiyor), generic, C ABI'si (Erkin çağrı biçimi yığına push'lu, System V değil), arm64/riscv/16 bit
hedef, SIMD, düz ikili (flat binary) çıktı.

## Etiketler

Görev brifingindeki sabit etiketler ve bu belgenin eklediği beş etiket (**yeni** diye işaretli).

| Etiket | Anlamı (bu belgedeki ölçüt) |
|---|---|
| `BUGUN` | Bugünkü Erkin yeter. Tamsayıyı metne/metinden çevirmek (itoa/atoi), stdin/dosyayı ham `read` ile okumak, `rdtsc`/`getrandom` gibi tek bir ham çağrı **BUGUN** sayılır: kullanıcı elle yazar (`tests/m43/sha256`'daki gibi). |
| `HEAP` | Çalışma anında boyutu bilinmeyen bellek (ayırıcı, `malloc`/`Box`/`Vec`). Ham `mmap` ile elle yazılabilir ama dil desteği/kütüphane yok. |
| `DIZE` | Dinamik dize: birleştirme, bölme, büyük/küçük harf, UTF-8 karakter işleme, dize anahtarlı arama. |
| `SOZLUK` | Hash tablo / küme (`HashMap`, `map`, `dict`, `set`, `mapping`). |
| `ONDALIK` | Kayan noktalı sayı (`f32/f64/float/double`) ya da `sqrt/atan2/tanh` gibi matematik. |
| `BICIM` | Basit itoa'nın ötesinde biçimleme: hizalı tablo, sabit genişlik, ondalık nokta, JSON üretme/ayrıştırma. |
| `RASTGELE` | Rastgele sayı (PRNG ya da işletim sistemi kaynağı). |
| `ZAMAN` | Saat, süre ölçümü, zaman aşımı, tarih. |
| `DOSYA-DIZIN` | Dosya/dizin soyutlaması: yol işleme, dizin gezme, satır satır okuyan tamponlu girdi kütüphanesi. Ham `open/read/write/close` **BUGUN** sayılır. |
| `SUREC` | Süreç başlatma/bekleme, sinyal. |
| `ISPARCACIGI` | İş parçacığı, kanal, mutex, async, görev (task), korunan nesne. |
| `AG` | Soket, HTTP sunucu/istemci. |
| `SIMD` | Vektör komutları (SSE/AVX, NEON). |
| `FFI` | C ile birlikte çalışma (C'den çağrılmak ya da C çağırmak, System V/AAPCS ABI). |
| `CIPLAK` | İşletim sistemsiz çalışma: önyükleme, linker script, MMIO/UART, düz ikili. |
| `HEDEF-ARM64` | arm64 komut kümesi ya da qemu-aarch64 gerekir. |
| `HEDEF-RISCV` | RISC-V komut kümesi ya da qemu-riscv gerekir. |
| `HEDEF-16BIT` | x86 gerçek kip (16 bit) ve 32 bit korumalı kip kodu. |
| `DILE-OZGU` | O dilin kendine has özelliği ya da aracı (sahiplik, `unsafe`, makro, Makefile, sanitizer, cargo/pip paketleme, gdb gözlemi, EVM gas'ı). Erkin'de karşılığı yok ya da anlamsız. |
| `GENERIC` (**yeni**) | Parametrik tip (`Stack<T>`, `Stack(T)`, Ada generic, Python `[T]`). Erkin'de tek tür (`u64`/`word`) ile uyarlanabilir ama özelliğin kendisi büyük bir dil kararıdır. |
| `DOLAYLI-CAGRI` (**yeni**) | Fonksiyon işaretçisi, closure, trait nesnesi, dinamik dağıtım. Bugünkü Erkin'de yok (tahmin: spec'te dolaylı `call` biçimi tanımlı değil). |
| `TEST-ARACI` (**yeni**) | Projenin asıl konusu test altyapısı: kapsam ölçümü, tablo testi, fuzz/özellik testi, benchmark. `uncle test` yalnız çıkış kodu + stdout karşılaştırır. |
| `KANIT` (**yeni**) | Ön/son koşul, döngü değişmezi, biçimsel kanıt (SPARK, Ada `Pre/Post`). Erkin'in kontrat fikriyle doğrudan ilgili. |
| `EVM` (**yeni**) | Ethereum sanal makinesi hedefi ve zincir ortamı (`msg.value`, `payable`, depolama, gas). L1 blockchain yol haritasıyla ilgili. |

## Benzer proje aileleri

"Benzerleri" sütununda aile harfi kullanılır.

| Aile | İçerik |
|---|---|
| A | Selamlama / argüman alan ilk CLI |
| B | Sayı tahmin oyunu |
| C | Kelime / metin sayacı (`wc` benzeri, en sık kelime) |
| D | Sayı listesi istatistiği (dosya/stdin/argv'den sayı oku, bozuk satırı atla) |
| E | Yığın / kuyruk / halka tampon ADT |
| F | Durum makinesi |
| G | Tam test edilmiş küçük kütüphane |
| H | İşçi havuzu / üretici-tüketici / eşzamanlı denetleyici |
| I | Ölç-hızlandır-tekrar ölç (performans) |
| J | Asm ilk program (iki satır + çıkış kodu) |
| K | Diziyi gez ve topla / kopyala |
| L | Bit işlemleri: popcount, taban çevirme, bayrak maskesi |
| M | FizzBuzz |
| N | C'den çağrılan asm kütüphanesi |
| O | Elle `strlen` / `memcpy` / `strcpy` / `memcmp` |
| P | Sıcak fonksiyonu elle yeniden yaz ve ölç |
| Q | Nokta çarpımı, skaler ve SIMD |
| R | libc'siz `cat` |
| S | Çıplak donanımda UART'a yazan program |
| T | Çok dosyalı modül / paket / kütüphane |
| U | Generic koleksiyon |
| V | Boru hattı / eklenti zinciri |
| W | Register↔bellek "yolculuğu", bayt düzeni gözlemi |
| X | Solidity kasa / token / sahiplik ailesi |

## Mini projeler

Sütun kısaltmaları: **Uygunluk** = Erkin'e uygunluk; **Ölçüm** = başvuru kodu (yol `kitap-*/` köküne
göreli) + çıktının belirlenimci olup olmadığı + Erkin sürümüyle aynı çıktının karşılaştırılıp
karşılaştırılamayacağı. "md içi" = kod yalnız bölüm dosyasında, ayrı `kod/` dizini yok.

### Kitap 01 — Rust

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-selamlama | Rastgele bir "günün sözü" ile selamlar. | `RASTGELE` `DILE-OZGU` | uyarlanır: sözler `static`'te, rastgelelik `getrandom`/`rdrand` ile; cargo bağımlılığı dersi anlamsız | md içi; belirlenimci değil; tohum sabitlenirse karşılaştırılır | A |
| mini-proje-sayi-tahmin | 1–100 arası sayıyı tahmin ettirir. | `RASTGELE` | uyarlanır: stdin `read` + atoi BUGUN, rastgelelik ham çağrı | md içi; belirlenimci değil; sabit tohum ve hazır girdiyle karşılaştırılır | B |
| mini-proje-kelime-sayaci | Metnin karakter, kelime, satır sayısını ve en uzun kelimesini verir. | `BUGUN` `DILE-OZGU` | uygun: sabit metin/stdin üzerinde bayt taraması; UTF-8 karakter sayımı elle (devam baytlarını atla); sahiplik dersi Erkin'de yok | md içi; belirlenimci; evet | C |
| mini-proje-durum-makinesi | Turnike durum makinesi; jeton/geçiş istatistiği tutar. | `BUGUN` | uygun: durumlar sabit, `struct` ve `if` zinciri yeter | md içi; belirlenimci; evet | F |
| mini-proje-dosya-araci | Dosyadaki sayıların adet/toplam/ortalama/min/maks'ını verir, hataları adıyla bildirir. | `ONDALIK` `DILE-OZGU` | uyarlanır: ortalama tamsayı + kalan ya da sabit noktalı; `thiserror` yok | md içi; belirlenimci; ortalama biçimi değişirse kısmen | D |
| mini-proje-log-analiz | Log dosyasında seviye başına satır sayar, en sık hata mesajını bulur. | `SOZLUK` `DIZE` `HEAP` | uyarlanır: sabit boyutlu hash tablo `static`'te elle; asıl istediği sözlük | md içi; belirlenimci (eşitlikte sıra tahmin); evet | C |
| mini-proje-generic-kutuphane | Generic `Yigin<T>` (push/pop/peek, trait sınırı, lifetime). | `GENERIC` `HEAP` `DILE-OZGU` | uyarlanır: `u64` yığını sabit dizide; generic ve lifetime dersi kaybolur | md içi; belirlenimci; evet | E, U |
| mini-proje-kutuphane | Kelime sayacını `sayim`/`donusum` modüllü kütüphaneye çevirir. | `BUGUN` `DIZE` | uyarlanır: M5 çok dosya + `pub` yeter; büyük harf dönüşümü ASCII'de BUGUN, Türkçe harflerde UTF-8 gerekir (tahmin) | md içi; belirlenimci; evet | T, C |
| mini-proje-plugin | Trait nesneleri ve closure'larla metin dönüştürücü hattı. | `DOLAYLI-CAGRI` `HEAP` `DIZE` | uygun değil (bugün): dönüştürücü kimliği + `if` zinciriyle taklit edilir ama projenin konusu dinamik dağıtım | md içi; belirlenimci; evet | V |
| mini-proje-test-kapsamli | Ortalama/medyan/standart sapma kütüphanesi; birim+entegrasyon+doc test, benchmark. | `ONDALIK` `TEST-ARACI` `DILE-OZGU` | uyarlanır: sabit noktalı + tamsayı karekök; testler `uncle test` ile, benchmark yok | md içi; belirlenimci; ondalık gösterim farkıyla kısmen | G, D |
| mini-proje-is-kuyrugu | İşleri işçi thread'lere dağıtır, kanal ve `Arc<Mutex>` ile toplar. | `ISPARCACIGI` | uygun değil: ham `clone`+`futex` ile mümkün ama dil/kütüphane desteği yok | md içi; sonuç toplamı belirlenimci, sıra değil; toplam karşılaştırılır | H |
| mini-proje-performans | Sınır kontrollü ve `unsafe` toplamı kendi ölçüm makrosuyla karşılaştırır. | `ZAMAN` `DILE-OZGU` | uyarlanır: `rdtsc` `raw` ile BUGUN; "denetimli vs denetimsiz döngü" Erkin'de iki fonksiyon | md içi; zaman belirlenimci değil; toplam karşılaştırılır | I |

### Kitap 02 — Go

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-selamlama | `-isim` bayrağıyla ayarlanan selamlama aracı. | `BUGUN` | uygun: `argv` tarama ve dize karşılaştırma elle | `kod/selamla/`; belirlenimci; evet | A |
| mini-proje-sayi-tahmin | 1–100 sayı tahmin oyunu. | `RASTGELE` | uyarlanır | `kod/tahmin/`; belirlenimci değil; sabit tohumla | B |
| mini-proje-envanter | Ürün ekler/çıkarır, toplam değeri hizalı tabloyla raporlar. | `BICIM` `BUGUN` | uygun: fiyatlar kodda kuruş tamsayısı (`float64` yalnız yazdırmada, kod okundu); hizalı tablo + "450.00" biçimi elle | `kod/envanter/`; belirlenimci; evet | — |
| mini-proje-generic | Generic `Filtrele/Donustur/Indirge` ve generic `Kume`. | `GENERIC` `DOLAYLI-CAGRI` `SOZLUK` `HEAP` | uygun değil (bugün): üç eksik dil özelliğinin toplamı | `kod/koleksiyon/`; belirlenimci; evet | U |
| mini-proje-arac | Dosya/stdin'den sayı okur, bozuk satırı atlayıp türüne göre hata bildirir. | `ONDALIK` `DILE-OZGU` | uyarlanır: tamsayıya indirgenirse BUGUN; `errors.Is/As` Go'ya özgü | `kod/sayisal/`; belirlenimci; evet (tamsayı girdiyle) | D |
| mini-proje-worker-pool | Sabit işçi goroutine'li havuz, `context` ile süre sınırı. | `ISPARCACIGI` `ZAMAN` | uygun değil | `kod/havuz/`; sıra belirlenimci değil | H |
| mini-proje-json-cli | JSON görev listesini okuyup tarihe göre sıralı rapor üretir. | `BICIM` `DIZE` `HEAP` `ZAMAN` | uygun değil (yakın vadede): JSON ayrıştırıcı + tarih + sıralama kütüphanesi ister | `kod/gorev/`; belirlenimci (bugüne göre "gecikti" hesabı varsa değil, tahmin) | — |
| mini-proje-test-paketi | Cüzdan kütüphanesi; tablo testi, hata testi, örnek test, benchmark, %100 kapsam. | `TEST-ARACI` `BUGUN` | uyarlanır: cüzdan çekirdeği BUGUN, testler `uncle test` ile; kapsam ve benchmark yok | `kod/cuzdan/`; belirlenimci; evet | G, X |
| mini-proje-rest | JSON REST not servisi (HTTP, middleware, temiz kapanış). | `AG` `ISPARCACIGI` `BICIM` `DIZE` `HEAP` | uygun değil | `kod/notservis/`; istek/yanıt belirlenimci; ağ testi gerekir | — |
| mini-proje-profil | Yavaş kelime sayacını pprof ile bulup hızlandırır. | `SOZLUK` `DIZE` `ZAMAN` `DILE-OZGU` | uyarlanır: sözlük gelince; pprof yerine `rdtsc` | `kod/hizlandir/`; sayım belirlenimci, süre değil | I, C |

### Kitap 03 — Python

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-cli | İsim ve yaş sorar, kişisel yanıt verir (`datetime`). | `ZAMAN` | uyarlanır: `clock_gettime` + yıl hesabı elle ya da yılı sor | `kod/selamla/selamla.py`; yıla bağlı, belirlenimci değil | A |
| mini-proje-sayi-tahmin | Sayı tahmin, deneme sayısını söyler. | `RASTGELE` | uyarlanır | `kod/tahmin/tahmin.py`; sabit tohumla | B |
| mini-proje-kelime-sayaci | Kelimeleri sayar, en sık üçünü verir. | `SOZLUK` `DIZE` `HEAP` | uyarlanır: sözlük gelince | `kod/kelimeler/kelime_say.py`; belirlenimci (eşitlik sırası tahmin); evet | C |
| mini-proje-kesir | Sadeleşen, toplanan/çarpılan/karşılaştırılan `Kesir` tipi. | `BUGUN` `DILE-OZGU` | uygun: `struct {pay, payda}` + gcd fonksiyonları; işleç aşırı yükleme ve `__float__` yok | `kod/kesir/`; belirlenimci; evet | — |
| mini-proje-pipeline | Generator'larla tembel veri işleme hattı. | `DILE-OZGU` `DOLAYLI-CAGRI` | uyarlanır: tek döngüde adım adım işleme; tembellik dersi kaybolur | `kod/pipeline/pipeline.py`; belirlenimci; evet | V |
| mini-proje-arac | Kirli CSV'yi okur, bozuk satırları atlayıp raporlar, doğru çıkış kodu verir. | `DIZE` `ONDALIK` | uyarlanır: CSV bölme elle; tutarlar ondalıksa sabit noktalı (tahmin) | `kod/satirisle/satirisle.py` + `satislar.csv`; belirlenimci; evet | D |
| mini-proje-paket | Kelime sayacını kurulabilir, çok modüllü pakete çevirir. | `DILE-OZGU` `SOZLUK` | uyarlanır: M5 çok dosya yeter; `pyproject`/`uv` anlamsız | `kod/arac/`; belirlenimci; evet | T, C |
| mini-proje-tipli-modul | Protocol kısıtlı generic depo, `mypy --strict` temiz. | `GENERIC` `SOZLUK` `DILE-OZGU` | uygun değil (bugün) | `kod/tipli/depo.py`; belirlenimci | U |
| mini-proje-async | Kaynakları asyncio ile eşzamanlı denetler, zaman aşımı ve semafor. | `ISPARCACIGI` `ZAMAN` | uygun değil | `kod/eszamanli/denetle.py`; süreler belirlenimci değil | H |
| mini-proje-test | Tipli çekirdek, %100 kapsam, özellik tabanlı test (hypothesis). | `TEST-ARACI` `DIZE` `DILE-OZGU` | uyarlanır: çekirdek (metin kısaltma, tahmin) + `uncle test` | `kod/dogrula/`; belirlenimci | G |
| mini-proje-hizlandir | Büyük listede tekrar edenleri bulur; naif vs küme, ölçer. | `SOZLUK` `RASTGELE` `ZAMAN` | uyarlanır: küme elle ya da sıralayarak | `kod/hizlandir/hizlandir.py`; veri rastgele, süre değişken | I |

### Kitap 04 — Zig

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-cli | Argümanla gelen her ismi selamlar, yoksa "Merhaba, dünya!". | `BUGUN` | uygun | `kod/selamla/selamla.zig`; belirlenimci; evet | A |
| mini-proje-sayi-tahmin | Sayı tahmin oyunu. | `RASTGELE` | uyarlanır | `kod/tahmin/tahmin.zig`; sabit tohumla | B |
| mini-proje-eval | `(3 + 4) * 2` ifade ağacını yazdırır ve hesaplar. | `ONDALIK` `BUGUN` | uyarlanır: düğümler `struct` + işaretçi, yığında; değer `f64` yerine tamsayı | `kod/eval/eval.zig`; belirlenimci; tamsayı örneklerde evet | — (minicw provası) |
| mini-proje-kelime-sayaci | stdin'de kelime sıklığı, en sık 10'u sıralı yazar (arena, HashMap). | `HEAP` `SOZLUK` `DIZE` | uyarlanır: sözlük + ayırıcı gelince | `kod/kelimeler/kelimeler.zig`; belirlenimci; evet | C |
| mini-proje-arac | stdin'den satır satır sayı toplar, bozukları atlayıp raporlar. | `BUGUN` | uygun: tamsayı, `read` + atoi | `kod/satirisle/satirisle.zig`; belirlenimci; evet | D |
| mini-proje-generic-stack | comptime ile generic `Stack(T)`. | `GENERIC` `HEAP` | uyarlanır: `u64` yığını | `kod/genericstack/stack.zig`; belirlenimci | E, U |
| mini-proje-proje | `build.zig`'li çok dosyalı istatistik aracı (argv'den sayılar). | `ONDALIK` `BUGUN` `DILE-OZGU` | uyarlanır: M5 çok dosya + `uncle test`; `parseFloat` yerine tamsayı | `kod/arac/`; belirlenimci; evet | T, D |
| mini-proje-c-cagir | Kendi C kodunu `@cImport` ile Zig'den çağırır. | `FFI` | uygun değil (bağlayıcı ve C ABI yok) | `kod/cinterop/`; belirlenimci | N |
| mini-proje-test | Büyüyen metin tamponu `Metin`, sızıntı denetimli testler. | `HEAP` `DIZE` `TEST-ARACI` | uygun değil (bugün); HEAP ile birlikte ilk dinamik dize provası | `kod/dogrula/metin.zig`; belirlenimci | G |
| mini-proje-hizlandir | Büyük `f32` dizisi toplamını skaler ve SIMD ile ölçer. | `SIMD` `ONDALIK` `ZAMAN` | uygun değil | `kod/hizlandir/hizlandir.zig`; süre değişken | I, Q |
| mini-proje-kutuphane | Sabit kapasiteli generic halka tampon `Halka(T)`. | `GENERIC` | uyarlanır: `u64` halka `static`'te | `kod/idiomatik/halka.zig`; belirlenimci | E |

### Kitap 05 — C

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-cli | Argümanla gelen isimleri selamlar. | `BUGUN` | uygun | `kod/selamla/selamla.c`; belirlenimci; evet | A |
| mini-proje-sayi-tahmin | Sayı tahmin, eksik/hatalı girdiye savunma. | `RASTGELE` | uyarlanır (`rand`+`time` tohumu yerine ham kaynak) | `kod/tahmin/tahmin.c`; sabit tohumla | B |
| mini-proje-ters-cevir | Tamsayı dizisini yerinde ters çevirir; işaretsiz taşma tuzağı. | `BUGUN` | uygun (Erkin'de karşılaştırma zaten işaretsiz: aynı tuzak öğretilebilir) | `kod/tersle/tersle.c`; belirlenimci; evet | K |
| mini-proje-vektor | `malloc/realloc` ile iki katına büyüyen tamsayı vektörü. | `HEAP` | uyarlanır: `mmap`'la elle ayırıcı; asıl istediği heap | `kod/vektor/vektor.c`; belirlenimci; evet | — |
| mini-proje-bayraklar | Bir bayttaki cihaz durum bayraklarını maskelerle yönetir. | `BUGUN` | uygun | `kod/bayraklar/bayraklar.c`; belirlenimci; evet | L |
| mini-proje-sayac | stdin'de satır/kelime/karakter sayar (`wc` kardeşi). | `BUGUN` | uygun: gerçek `wc` ile karşılaştırma hazır | `kod/sayac/sayac.c`; belirlenimci; evet, `wc` ile de | C |
| mini-proje-ub-avi | 5 kasıtlı tanımsız davranışı sanitizer'la bulup düzeltir. | `DILE-OZGU` | uygun değil: Erkin'de UB yok (her işlemin anlamı tanımlı, taşma sarar); ders "Erkin neden UB'siz" belgesine dönüşebilir | `kod/ubavi/`; düzeltilmiş sürüm belirlenimci | — |
| mini-proje-adt | Opaque işaretçili, çok dosyalı yığın ADT kütüphanesi. | `BUGUN` `HEAP` | uyarlanır: M5 `pub` ile gizleme var; kapasite sabitlenirse BUGUN | `kod/yigin/`; belirlenimci; evet | E, T |
| mini-proje-make | Makefile'lı, sanitizer hedefli çok dosyalı proje iskeleti. | `DILE-OZGU` `BUGUN` | uyarlanır: Erkin'de iskeleti `uncle new` + çok dosya verir; Makefile anlamsız | `kod/arac/`; belirlenimci | T |
| mini-proje-test | Taşma güvenli `aralik` modülü (kenetleme, güvenli ortalama), %100 kapsam. | `BUGUN` `TEST-ARACI` | uygun: çekirdek + `uncle test`; kapsam ölçümü yok | `kod/dogrula/`; belirlenimci; evet | G |
| mini-proje-hizlandir | Parçacık sisteminde AoS ve SoA yerleşimini ölçer. | `ONDALIK` `ZAMAN` | uyarlanır: tamsayı parçacık + `rdtsc`; yerleşim dersi Erkin `struct`'ıyla geçerli | `kod/hizlandir/hizlandir.c`; süre değişken | I |
| mini-proje-ring-buffer | Dinamik belleksiz, sabit kapasiteli FIFO halka tampon. | `BUGUN` | uygun | `kod/ringbuffer/`; belirlenimci; evet | E |

### Kitap 06 — Ada

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-cli | İsim alıp selamlar, yoksa kullanım talimatı. | `BUGUN` | uygun | `kod/selamla/`; belirlenimci; evet | A |
| mini-proje-sayi-tahmin | Sayı tahmin, deneme sayısı. | `RASTGELE` | uyarlanır | `kod/tahmin/`; sabit tohumla | B |
| mini-proje-birim-donusum | km↔mil, °C↔°F dönüştürücü, birim güvenli tiplerle. | `ONDALIK` `DILE-OZGU` | uyarlanır: sabit noktalı; "ayrık birim tipi" fikri `types` kontratıyla ilginç bir genişleme olur (tahmin) | `kod/birimler/`; belirlenimci; ondalık biçimiyle kısmen | — |
| mini-proje-adt | Private tipli, 10 elemanlı tamsayı yığını. | `BUGUN` | uygun | `kod/yigin/`; belirlenimci; evet | E |
| mini-proje-sekiller | Daire/dikdörtgen/üçgen alan ve çevresi. | `ONDALIK` `BICIM` | uyarlanır: π ve bilimsel gösterim (`2.82743E+01`) gerekir | `kod/sekiller/`; belirlenimci; bayt bayt değil | — |
| mini-proje-hesap | `hesap 10 + 5` CLI hesap makinesi, sıfıra bölme istisnası. | `BUGUN` `DILE-OZGU` | uygun: istisna yerine hata kodu/mesaj; sıfır denetimi elle | `kod/hesap/`; belirlenimci; evet | — |
| mini-proje-kuyruk | Generic sınırlı FIFO kuyruk, doluluk/boşlukta istisna. | `GENERIC` `DILE-OZGU` | uyarlanır: `u64` kuyruk | `kod/kuyruk/`; belirlenimci | E, U |
| mini-proje-uretici-tuketici | Görev + protected nesneyle üretici-tüketici, toplam 210 doğrulanır. | `ISPARCACIGI` | uygun değil | `kod/ureticituketici/`; toplam belirlenimci | H |
| mini-proje-siralama | `Pre/Post` sözleşmeli sıralama ve ikili arama. | `BUGUN` `KANIT` | uygun: algoritma BUGUN; sözleşmeler çalışma anı denetimi olarak elle | `kod/siralama/`; belirlenimci; evet | — |
| mini-proje-aorte | SPARK ile çalışma anı hatası yokluğu kanıtlanmış tamsayı hesap kütüphanesi. | `KANIT` `DILE-OZGU` | uyarlanır: hesaplar BUGUN; kanıt yok | `kod/aorte/`; çıktı belirlenimci; kanıt sonucu karşılaştırılamaz | — |
| mini-proje-ikili-arama | Döngü değişmeziyle kanıtlanmış ikili arama. | `KANIT` `BUGUN` | uyarlanır: arama BUGUN, kanıt yok | `kod/ikiliarama/`; belirlenimci; çıktı evet | — |
| mini-proje-cift-dogrulama | Aynı modülü gnattest ve gnatprove ile çift doğrular. | `KANIT` `TEST-ARACI` `DILE-OZGU` | uyarlanır: test yarısı `uncle test`'le | `kod/ciftdogrulama/`; belirlenimci | G |
| mini-proje-durum-makinesi | Önkoşullu trafik sinyali durum makinesi, geçersiz geçişi reddeder. | `BUGUN` `KANIT` | uygun | `kod/durummakinesi/`; belirlenimci; evet | F |

### Kitap 07 — Solidity

Bütün Solidity projeleri EVM'de çalışır ve Foundry/Hardhat ile test edilir. Bugünkü Erkin'de anlamları
yok; "mantık simülasyonu" (bakiye defteri, oylama kuralları) x86'da tamsayı + sözlükle yazılabilir ama
gerçek ders (gas, `payable`, reentrancy, proxy) EVM hedefi ister.

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-sayac | Sıfırda azaltmayı reddeden zincir üstü sayaç, Foundry testleri. | `EVM` `BUGUN` | uyarlanır: mantık BUGUN, zincir yok | `kod/sayac/`; belirlenimci | X |
| mini-proje-cuzdan | ETH yatırıp çekilen basit cüzdan (`mapping`, `payable`). | `EVM` `SOZLUK` | uygun değil (EVM yok) | `kod/mini-cuzdan/`; belirlenimci | X |
| mini-proje-gas-optimizasyon | Kayıt defterinin paketsiz ve paketli sürümlerinin gas farkını ölçer. | `EVM` `DILE-OZGU` | uygun değil (gas EVM'ye özgü; bit paketleme kısmı BUGUN) | `kod/gas-optimizasyon/`; gas sayıları belirlenimci | — |
| mini-proje-oylama | `struct` dizisi, `mapping`, aşama `enum`'lu oylama. | `EVM` `SOZLUK` | uyarlanır (simülasyon olarak) | `kod/oylama/`; belirlenimci | X |
| mini-proje-token-transfer | Toplu token dağıtımı; custom error, event, `try/catch`. | `EVM` `SOZLUK` `DILE-OZGU` | uygun değil | `kod/token-transfer/`; belirlenimci | X |
| mini-proje-ownable-pausable | Sahiplik + duraklatma desenlerini kalıtımla kasaya uygular. | `EVM` `SOZLUK` `DILE-OZGU` | uygun değil | `kod/ownable-pausable/`; belirlenimci | X |
| mini-proje-kendi-token | ERC-20 token'ı anvil'e deploy edip `cast` ile transfer eder. | `EVM` `SOZLUK` | uygun değil | `kod/kendi-token/`; belirlenimci | X |
| mini-proje-bul-duzelt | `SavunmasizStaking`'te iki güvenlik açığını bulup düzeltir. | `EVM` `DILE-OZGU` | uygun değil | `kod/bul-duzelt/`; belirlenimci | X |
| mini-proje-kasa-taslak | Arz/çekim kasası, fuzz ve invariant testleri. | `EVM` `SOZLUK` `TEST-ARACI` | uygun değil | `kod/kasa-taslak/`; fuzz rastgele | X |
| mini-proje-uups | UUPS proxy ile kasayı v1'den v2'ye yükseltir. | `EVM` `DILE-OZGU` | uygun değil | `kod/uups-proxy/`; belirlenimci | X |
| mini-proje-hardhat-deploy | Foundry döngüsünü Hardhat ile tekrarlar. | `EVM` `DILE-OZGU` | uygun değil (araç dersi) | `kod/hardhat-ornek/`; belirlenimci | — |
| mini-proje-mini-audit | Verilen kontrata denetim listesini uygular. | `EVM` `DILE-OZGU` | uygun değil (okuma/denetim alıştırması) | **ayrı kod yok** (kontrat md içinde) | X |

### Kitap 08 — x86-64 assembly

Başvuru kodları kısım dizinlerinde; proje↔dosya eşleşmesi dosya adından çıkarıldı **(tahmin)**.

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-selam | İki satır yazıp seçilen çıkış koduyla biter (NASM ve AT&T). | `BUGUN` | uygun: stdout + çıkış kodu aynı; iki sözdizimi dersi yok | `kod/kisim-0/selam_intel.asm`, `selam_att.s`; belirlenimci; evet | J |
| mini-proje-bayt-duzeni | Farklı boyutlu değerlerin bellekteki baytlarını objdump/gdb ile gözler. | `BUGUN` `DILE-OZGU` | uyarlanır: ilk değerli `static` + `load8` ile baytları programın kendisi döker | `kod/kisim-1/bayt.asm` vb.; belirlenimci; evet (döküm biçimi seçilirse) | W |
| mini-proje-dizi-topla | Tamsayı dizisini `taban+indeks×ölçek` ile toplar. | `BUGUN` | uygun | `kod/kisim-2/topla.asm`; belirlenimci; evet (çıkış kodu) | K |
| mini-proje-bit-taban | popcount ve sayıyı hex metne çevirme. | `BUGUN` | uygun | `kod/kisim-3/popcount.asm`, `tohex.asm`; belirlenimci; evet | L |
| mini-proje-fizzbuzz | 1–15 FizzBuzz, `div` ile kalan, ondalık yazdırma. | `BUGUN` | uygun | `kod/kisim-4/fizzbuzz.asm`; belirlenimci; evet | M |
| mini-proje-c-kutuphane | System V ABI'ye uyan asm kütüphanesini C'den çağırır. | `FFI` | uygun değil (Erkin çağrı biçimi System V değil, bağlayıcı yok) | `kod/kisim-5/mathlib.asm`, `main.c`; belirlenimci | N |
| mini-proje-strlib | Elle `strlen`, `strcpy`, `memcmp`. | `BUGUN` `FFI` | uygun: Erkin fonksiyonu olarak BUGUN; C'den test sürücüsü kısmı FFI | `kod/kisim-6/strlib.asm`; belirlenimci; evet | O |
| mini-proje-optimize-et | Sıcak C fonksiyonunu asm'de yeniden yazıp ölçer. | `FFI` `ZAMAN` | uyarlanır: Erkin sürümüyle `raw` sürümü karşılaştırılır | `kod/kisim-7/topla_c.c`, `topla_asm.asm`, `surucu.c`; sonuç belirlenimci, süre değil | P, I |
| mini-proje-nokta-carpimi | `float` nokta çarpımı, skaler vs SSE. | `SIMD` `ONDALIK` `FFI` | uygun değil | `kod/kisim-8/dot_scalar.asm`, `dot_simd.asm`, `dotdrv.c`; sonuç belirlenimci (yuvarlama sırası farkıyla) | Q |
| mini-proje-cat | libc'siz `cat`: argv'den dosya adı, `open/read/write/close`. | `BUGUN` | uygun: Erkin'in bugünkü en doğal projesi | `kod/kisim-9/mycat.asm`; belirlenimci; evet (`cat` ile de) | R |
| mini-proje-sicak-dongu | Dallanma sınırlı döngüyü dalsız yapıp `rdtsc` ile ölçer. | `ZAMAN` `FFI` | uyarlanır: Erkin karşılaştırmaları zaten `setcc` ile dalsız; `rdtsc` `raw` ile | `kod/kisim-10/branch.c`, `branchless.c`, `rdtsc.asm`; süre değişken | I |
| mini-proje-crackme | Kendi yazdığı crackme'yi gdb ile çözer (beyaz şapka). | `BUGUN` `DILE-OZGU` | uyarlanır: crackme Erkin'de yazılabilir; analiz gdb ile | `kod/kisim-11/crackme.c`; belirlenimci | — |

### Kitap 09 — ARM64 assembly

Kullanıcı kipindeki projelerin hepsi Erkin x86-64'te "aynı çıktı" olarak yazılabilir (**uyarlanır**);
arm64'e özgü ders (barrel shifter, `ldp/stp`, `madd`) M7 arm64 hedefini bekler.

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-selam | İki satır yazıp temiz çıkan ilk ARM64 programı. | `HEDEF-ARM64` | uyarlanır (x86'da BUGUN) | `kod/kisim-0/selam.s`; belirlenimci; evet | J |
| mini-proje-yolculuk | Değeri register→bellek→register taşıyıp qemu'da adım adım izler. | `HEDEF-ARM64` `DILE-OZGU` | uyarlanır | `kod/kisim-1/yolculuk.s`; belirlenimci | W |
| mini-proje-dizi | Diziyi `ldp/stp` ile ikişer ikişer kopyalar. | `HEDEF-ARM64` `DILE-OZGU` | uyarlanır (kopya BUGUN) | `kod/kisim-2/kopya.s`; belirlenimci | K |
| mini-proje-barrel | Kaydırmayı komut içine katarak indeksleme ve çarpma. | `HEDEF-ARM64` `DILE-OZGU` | uyarlanır (anlam BUGUN, ders arm64'e özgü) | `kod/kisim-3/barrel.s`; belirlenimci | L |
| mini-proje-fizzbuzz | 1–20 FizzBuzz, `write` ile. | `HEDEF-ARM64` | uyarlanır (x86'da BUGUN) | `kod/kisim-4/fizzbuzz.s`; belirlenimci; evet | M |
| mini-proje-c-kutuphane | AAPCS64'e uyan `kare` ve `ebob`'u C'den çağırır. | `HEDEF-ARM64` `FFI` | uygun değil (ebob çekirdeği BUGUN) | `kod/kisim-5/matematik.s`, `main.c`; belirlenimci | N |
| mini-proje-metin | Elle `strlen` ve `memcpy`, metni kopyalayıp basar. | `HEDEF-ARM64` | uyarlanır (x86'da BUGUN) | `kod/kisim-6/strlen.s`, `metinisle.s`; belirlenimci; evet | O |
| mini-proje-sicak-fonksiyon | Kareler toplamını `madd` ile asm'de yazar, C'ye diker. | `HEDEF-ARM64` `FFI` | uyarlanır (kareler toplamı BUGUN) | `kod/kisim-7/hizli.s`, `anamain.c`; belirlenimci | P |
| mini-proje-nokta-carpim | Nokta çarpımı skaler vs NEON, qemu ölçüm sınırı açık. | `HEDEF-ARM64` `SIMD` `ONDALIK` `FFI` | uygun değil | `kod/kisim-8/nokta.s`, `noktamain.c`; sonuç belirlenimci | Q |
| mini-proje-cat | libc'siz `cat`. | `HEDEF-ARM64` | uyarlanır (x86'da BUGUN) | `kod/kisim-9/cat.s`; belirlenimci; evet | R |
| mini-proje-olcum | Dizi toplamını tek ve dört biriktiriciyle ölçer. | `HEDEF-ARM64` `ZAMAN` `FFI` | uyarlanır | `kod/kisim-10/dongu.s`, `main.c`; toplam belirlenimci, süre değil | I |
| mini-proje-baremetal | Linker script + yığın kurup UART'a tek satır basan çıplak program. | `HEDEF-ARM64` `CIPLAK` | uygun değil | `kod/kisim-11/boot.s`, `link.ld`; belirlenimci (qemu çıktısı) | S |

### Kitap 10 — RISC-V assembly

| Proje | Ne yapar | Etiketler | Uygunluk | Ölçüm | Benzer |
|---|---|---|---|---|---|
| mini-proje-merhaba | İki satır yazıp temiz çıkan ilk RISC-V programı. | `HEDEF-RISCV` | uyarlanır (x86'da BUGUN) | `kod/kisim-0/merhaba.s`; belirlenimci; evet | J |
| mini-proje-yolculuk | Bellekteki diziyi register'a taşıyıp toplar (işaretçi ilerleterek). | `HEDEF-RISCV` | uyarlanır (x86'da BUGUN) | `kod/kisim-1/yolculuk.s`; belirlenimci; evet | K, W |
| mini-proje-indeksleme | Aynı diziyi sabit taban + indeksle gezip toplar. | `HEDEF-RISCV` | uyarlanır (x86'da BUGUN) | `kod/kisim-2/indeksleme.s`; belirlenimci; evet | K |
| mini-proje-bitler | popcount + sayının ikilik gösterimi. | `HEDEF-RISCV` | uyarlanır (x86'da BUGUN) | `kod/kisim-3/bitler.s`; belirlenimci; evet | L |
| mini-proje-fizzbuzz | 1–20 FizzBuzz, M genişletmesi (donanım bölme) olmadan. | `HEDEF-RISCV` | uyarlanır: bölmesiz kalan hesabı Erkin'de de ilginç alıştırma | `kod/kisim-4/fizzbuzz.s`; belirlenimci; evet | M |
| mini-proje-kutuphane | Çağrı sözleşmesine uyan üç asm fonksiyonunu C'den çağırır. | `HEDEF-RISCV` `FFI` | uygun değil | `kod/kisim-5/kutuphane.s`, `ana.c`; belirlenimci | N |
| mini-proje-strlen-memcpy | Elle `strlen`/`memcpy` ve struct ofsetli kayıt işleme. | `HEDEF-RISCV` | uyarlanır (x86'da BUGUN: `struct` + `load/store`) | `kod/kisim-6/` (`mini_kayit.s`, `blok_kopya.s` tahmin); belirlenimci | O |
| mini-proje-sicak-fonksiyon | Tamsayı nokta çarpımını C'de ve asm'de yazıp karşılaştırır. | `HEDEF-RISCV` `FFI` | uyarlanır (tamsayı nokta çarpımı BUGUN) | `kod/kisim-7/nokta.c`, `nokta_asm.s`; belirlenimci; evet | P, Q |
| mini-proje-rv64i-vs-rv64gc | Çarpmayı RV64I (kaydır-topla) ve M (`mul`) ile yazıp kodu karşılaştırır. | `HEDEF-RISCV` `DILE-OZGU` | uyarlanır: kaydır-topla çarpma Erkin'de BUGUN; genişletme karşılaştırması RISC-V'ye özgü | `kod/kisim-8/carpim_i.s`, `carpim_gc.s`; belirlenimci | — |
| mini-proje-cat | libc'siz `cat` (`openat`). | `HEDEF-RISCV` | uyarlanır (x86'da BUGUN) | `kod/kisim-9/cat.s`; belirlenimci; evet | R |
| mini-proje-olcum | İndeksli vs işaretçi yürüyüşlü toplamı komut sayısı ve süreyle ölçer. | `HEDEF-RISCV` `ZAMAN` | uyarlanır | `kod/kisim-10/topla_v1.s`, `topla_v2.s`; toplam belirlenimci | I |
| mini-proje-uart-satir | Sıfırlama vektörü, hart seçimi, yığın, UART'a banner basan çıplak program. | `HEDEF-RISCV` `CIPLAK` | uygun değil | `kod/kisim-11/banner.s`, `boot.s`, `link.ld`; belirlenimci | S |

## Capstone'lar

### Kitap 01 Rust — `minicw`: kendi dilimizin yorumlayıcısı

Değişken, aritmetik, `if`/`while`, özyinelemeli fonksiyon ve `print` olan küçük bir dilin ağaç
yürüten yorumlayıcısı; REPL ve dosyadan çalıştırma. Kod: `kod/minicw/` (`src/main.rs` 492 satır,
`ornek.cw`). Değer türü `Number(f64) | Str | Bool | Null`.

| Parça | Etiketler | Not |
|---|---|---|
| 01-proje-secimi | — | tasarım |
| 02-lexer-parser | `DIZE` `HEAP` `DILE-OZGU` | özyinelemeli AST (`Box`, `enum`); Erkin'de düğüm havuzu `static` dizide uyarlanır |
| 03-evaluator | `SOZLUK` `HEAP` `ONDALIK` `DIZE` | değişken ve fonksiyon tablosu `HashMap<String,_>`; sayılar `f64` (tamsayıya indirgenebilir) |
| 04-test-paketleme | `TEST-ARACI` `DILE-OZGU` | REPL (stdin satır okuma BUGUN), dosyadan çalıştırma BUGUN |

Yol haritası: **self-host** provasının en doğrudan karşılığı (lexer/parser/değerlendirici Erkin'de);
Erkin'in kendi meta-VM'iyle karşılaştırmalı. Thomas için dolaylı (komut ayrıştırma). Belirlenimci,
`ornek.cw` çıktısı ölçüt olur.

### Kitap 02 Go — `goping`: eşzamanlı URL denetleyici

Yüzlerce URL'i işçi havuzuyla eşzamanlı yoklayan, CLI ve HTTP servisi olarak çalışan araç. Kod:
`kod/goping/` (`checker/`, `main.go`, testler `httptest` ile).

| Parça | Etiketler | Not |
|---|---|---|
| 01-tasarim | — | |
| 02-cekirdek-motor | `ISPARCACIGI` `AG` `ZAMAN` | işçi havuzu + zaman aşımı + HTTP GET |
| 03-cli-http | `AG` `BICIM` `DIZE` `DOSYA-DIZIN` | URL'leri argüman/dosya/stdin'den toplar, JSON API |
| 04-test-paketleme | `TEST-ARACI` `AG` `DILE-OZGU` | sahte sunucularla test, çapraz derleme |

Yol haritası: ERP/IRP'nin servis katmanı ve Thomas'ın uzak depo (push/pull) tarafı için ağ +
eşzamanlılık provası. Bugün uygun değil; en uzak basamaklardan.

### Kitap 03 Python — `mikrograd`: otomatik türev motoru ve sinir ağı

Skaler `Value` üzerinde hesap grafiği ve geri yayılım; `Neuron → Layer → MLP`; 4 örnekli küçük
veriyle gradyan inişi. Kod: `kod/mikrograd/`.

| Parça | Etiketler | Not |
|---|---|---|
| 01-tasarim | — | |
| 02-value-autograd | `ONDALIK` `HEAP` `DOLAYLI-CAGRI` `DILE-OZGU` | `math.tanh/exp`, düğüm başına geri yayılım closure'ı, işleç aşırı yükleme |
| 03-sinir-agi | `ONDALIK` `RASTGELE` `HEAP` | ağırlıklar rastgele başlar |
| 04-egitim | `ONDALIK` `RASTGELE` `BICIM` | kayıp değerleri ondalık yazdırılır |
| 05-test-paketleme | `TEST-ARACI` `DILE-OZGU` | türev testleri |

Yol haritası: **ANN/SLM** basamağının çekirdeği (otomatik türev + MLP). En büyük ön koşul ondalık
sayı; sabit noktalı (Q16.16 vb.) sürüm mümkün ama `tanh`/`exp` için yaklaşık fonksiyon gerekir
(tahmin). Sabit tohumla belirlenimci, ama kayan nokta çıktısı bayt bayt karşılaştırılamaz; tolerans
gerekir.

### Kitap 04 Zig — CHIP-8 emülatörü

Sabit bellekli, 16 bitlik opcode'ları bit bit çözen CHIP-8 yorumlayıcısı; 64×32 ekranı terminale
ANSI kaçışlarıyla çizer, kendi yazdığı demo ROM'u (0–4 rakamları) çalıştırır. Kod: `kod/chip8/src/`
(`cpu.zig`, `ekran.zig`, `rom.zig`, `main.zig`); kodda ondalık yok.

| Parça | Etiketler | Not |
|---|---|---|
| 01-tasarim | — | |
| 02-cpu-cekirdek | `BUGUN` | `struct Cpu { bellek[4096], v[16], i, pc, yığın }`: tam Erkin biçimi |
| 03-opcodelar | `BUGUN` `RASTGELE` | bit ayıklama + dağıtım; `CXNN` rastgele bayt ister |
| 04-ekran-giris | `BUGUN` `BICIM` | XOR çizim BUGUN; terminal çizimi ANSI dizeleriyle; klavye girişi (tahmin: bloklamasız okuma için `termios`/`ioctl` ham çağrı) |
| 05-zamanlama-test | `ZAMAN` `TEST-ARACI` | 60 Hz zamanlayıcılar (tahmin), ROM çalıştırma testi |

Yol haritası: Erkin'e **en uygun capstone**; neredeyse tamamı bugün yazılabilir. Meta-VM/yorumlayıcı
deneyimi self-host'a, opcode dağıtımı M6 optimizasyon ölçümüne iyi bir kıyas yükü olur. Demo ROM'un
ekran çıktısı belirlenimci (rastgele opcode kullanılmıyorsa) ve karşılaştırılabilir.

### Kitap 05 C — güdüm bilgisayarı

Hareketli hedefi oransal seyrüsefer + PID otopilotla kesen 2B önleyici simülasyonu; dinamik belleksiz,
100 Hz sabit adımlı, terminal görselleştirmeli, testli. Kod: `kod/gudum/` (`vec2`, `gudum`, `gorsel`,
`test_gudum.c`, Makefile).

| Parça | Etiketler | Not |
|---|---|---|
| 01-tasarim | — | |
| 02-sim-cekirdek | `ONDALIK` | 2B vektör, `sqrt` |
| 03-oransal-seyrusefer | `ONDALIK` | `atan2`, görüş hattı açısı türevi |
| 04-pid-otopilot | `ONDALIK` | PID, `fabs`, doyum sınırı |
| 05-dongu-gorsel-test | `ONDALIK` `BICIM` `TEST-ARACI` | sınırlı döngü, ASCII çizim, testler |

Yol haritası: doğrudan bir yol haritası maddesine bağlanmıyor; **ondalık sayı** kararının en temiz
sınav yükü (`sqrt`/`atan2`/`sin`/`cos`). "Dinamik belleksiz, belirlenimci" ruhu Erkin'e çok uygun.
Belirlenimci (sabit adım), ama kayan nokta çıktısı toleransla karşılaştırılır.

### Kitap 06 Ada — `raykilit`: ray kilitleme

Dört rotalı bir istasyonda çakışan rotaların aynı anda kurulmasını reddeden kilitleme mantığı; emniyet
özelliği SPARK/GNATprove ile kanıtlanır. Kod: `kod/raykilit/` (ondalık yok).

| Parça | Etiketler | Not |
|---|---|---|
| 01-tasarim | — | |
| 02-veri-modeli | `BUGUN` `DILE-OZGU` | enum rotalar, çakışma tablosu (sabit dizi), kayıtlar |
| 03-kilitleme-mantigi | `BUGUN` | `Rota_Kur/Birak`: döngü + tablo denetimi |
| 04-spark-kaniti | `KANIT` `DILE-OZGU` | önkoşul, sonkoşul, değişmez; gnatprove |
| 05-bitirme-rapor | `BUGUN` | tam senaryo çıktısı |

Yol haritası: çalışan kısmı **bugün yazılabilir**; kanıt kısmı Erkin'in kontrat vizyonunun (ön/son
koşul kontratı, belki statik denetim) somut hedefi olur. Senaryo çıktısı belirlenimci,
karşılaştırılabilir.

### Kitap 07 Solidity — `kasa`: arz/borç protokolü

Basitleştirilmiş DeFi kasası (yatır, çek, borç al, öde); v1'de bilinçli reentrancy açığı, saldırı
PoC'si, v2'de checks-effects-interactions + ReentrancyGuard, 128 000 çağrılı invariant testi. Kod:
`kod/kasa/`.

| Parça | Etiketler | Not |
|---|---|---|
| 01-tasarim | `EVM` | |
| 02-v1-fonksiyonel | `EVM` `SOZLUK` | `mapping` bakiyeler, `payable` |
| 03-poc-saldiri | `EVM` `DOLAYLI-CAGRI` `DILE-OZGU` | saldırgan kontratın geri çağrısı |
| 04-v2-duzeltme | `EVM` `SOZLUK` | |
| 05-invariant-bitirme | `EVM` `TEST-ARACI` `RASTGELE` | invariant/fuzz |

Yol haritası: **L1 blockchain** basamağının ilgili parçası (akıllı sözleşme semantiği, reentrancy
dersi). Erkin bir EVM hedefi mi yoksa kendi zincir VM'i mi üretecek, büyük karar. Bugün uygun değil.

### Kitap 08 x86-64 — önyükleyici ve minik çekirdek

BIOS MBR'den gerçek kipte boot eden, `int 0x10` ve VGA belleğiyle yazan, A20/GDT/`cr0` ile korumalı
kipe geçen, ikinci aşama çekirdeği diskten yükleyen program. Kod: `kod/cekirdek/` (`boot1.asm`,
`boot_pm.asm`, `boot_serial.asm`, `stage1.asm`, `kernel.asm`, `disk.img`, Makefile).

| Parça | Etiketler | Not |
|---|---|---|
| 01-boot-sureci | `CIPLAK` `HEDEF-16BIT` | 512 baytlık MBR, `0x55AA` imzası, düz ikili |
| 02-ekrana-yazmak | `CIPLAK` `HEDEF-16BIT` | BIOS kesmesi, VGA `0xB8000` |
| 03-korumali-mod | `CIPLAK` `HEDEF-16BIT` | GDT, A20, uzak atlama; 32 bit kod |
| 04-cekirdek-yukleme | `CIPLAK` `HEDEF-16BIT` | `int 0x13` disk okuma |
| 05-butunlestirme | `CIPLAK` | qemu ile boot doğrulama, seri port çıktısı |

Yol haritası: doğrudan bir maddeye bağlı değil; Erkin'in `@metal` katmanının gerçek "metal" anlamını
kazanması (düz ikili çıktı, 16/32 bit kodlayıcı). `raw` ile bayt bayt yazılabilir ama derleyici
yardımı olmadan anlamsız. Seri çıktı belirlenimci, karşılaştırılabilir.

### Kitap 09 ARM64 — minik ARM64 çekirdeği

QEMU virt kartında boot eden, PL011 UART sürücülü, satır okuyup komutlara yanıt veren kabuk. Kod:
`kod/cekirdek-arm/` (`cekirdek.s`, `echo.s`, `link.ld`, Makefile).

| Parça | Etiketler | Not |
|---|---|---|
| 01-tasarim | `HEDEF-ARM64` `CIPLAK` | |
| 02-uart-surucu | `HEDEF-ARM64` `CIPLAK` | MMIO `0x09000000`, bayrak register'ı |
| 03-komut-dongusu | `HEDEF-ARM64` | `str_esit`, dallanma: mantık BUGUN |
| 04-butunlestirme | `HEDEF-ARM64` `CIPLAK` | qemu-system-aarch64 |

Yol haritası: **M7 arm64** hedefinin doğal kabul testi (önce kullanıcı kipi mini projeleri, sonra bu).

### Kitap 10 RISC-V — `CW-Çekirdek`

QEMU virt'te makine kipinde boot eden, NS16550A UART'tan `selam/yardim/misa/hart/cik` komutlarını
yanıtlayan kabuk. Kod: `kod/cekirdek-riscv/` (`cekirdek.s`, `link.ld`, Makefile).

| Parça | Etiketler | Not |
|---|---|---|
| 01-tasarim | `HEDEF-RISCV` `CIPLAK` | |
| 02-uart-surucusu | `HEDEF-RISCV` `CIPLAK` | MMIO `0x10000000` |
| 03-komut-dongusu | `HEDEF-RISCV` | `readline`, `strcmp`: mantık BUGUN |
| 04-butunlestirme | `HEDEF-RISCV` `CIPLAK` | CSR okuma (`misa`) |

Yol haritası: yol haritasında RISC-V hedefi yok; M7 arm64'ten sonra aynı kalıpla gelebilir (tahmin).
ARM64 çekirdeğiyle neredeyse aynı tasarım: biri yapılınca öteki ucuzlar.

## Özet

### Etiket başına proje sayısı (117 mini proje)

Bir proje birden çok etiket taşıyabilir. Sayılar bu belgedeki mini proje satırlarının (117) etiket sütunundan betikle sayıldı.

| Etiket | Proje |
|---|---|
| `BUGUN` | 34 (16'sı yalnız `BUGUN`; ötekiler `BUGUN` + küçük ek) |
| `DILE-OZGU` | 34 |
| `SOZLUK` | 14 |
| `ZAMAN` | 13 |
| `ONDALIK` | 12 |
| `HEAP` | 12 |
| `FFI` | 12 |
| `HEDEF-ARM64` | 12 |
| `HEDEF-RISCV` | 12 |
| `EVM` | 12 |
| `DIZE` | 11 |
| `RASTGELE` | 8 |
| `TEST-ARACI` | 7 |
| `GENERIC` | 6 |
| `KANIT` | 5 |
| `ISPARCACIGI` | 5 |
| `BICIM` | 4 |
| `SIMD` | 3 |
| `DOLAYLI-CAGRI` | 3 |
| `CIPLAK` | 2 |
| `AG` | 1 |
| `DOSYA-DIZIN` | 0 |
| `SUREC` | 0 |
| `HEDEF-16BIT` | 0 (yalnız x86 capstone'unda) |

Uygunluk dağılımı: **uygun 24**, **uyarlanır 63**, **uygun değil 30**. HEAP, DIZE ya da SOZLUK'tan en az birini isteyen proje: 25.

Not: `DOSYA-DIZIN` ve `SUREC` hiçbir mini projede çıkmadı: dosya işleyen projelerin hepsi ham
`open/read/write` ile yetiniyor; dizin gezme ve süreç başlatma seride yok. Thomas (VCS) ikisini de
isteyecek (dizin ağacını gezmek, belki `$EDITOR` açmak), ama bu kitaplardan gelmeyecek.

### `BUGUN` ile yapılabilecekler (tekrarlar ayıklanmış)

Tamamen bugünkü Erkin'le yazılabilir ve çıktısı başvuru koduyla karşılaştırılabilir. Aynı ailenin
tekrarları tek satırda; seçilen temsilci ilk sırada.

1. **Selamlama CLI** (argv): C `mini-proje-cli`; aynısı Go `selamlama`, Zig `cli`, Ada `cli`.
2. **İki satır + çıkış kodu**: x86 `mini-proje-selam` (ARM `selam`, RISC-V `merhaba` aynı çıktıyla).
3. **libc'siz `cat`**: x86 `mini-proje-cat` (ARM/RISC-V `cat` aynı).
4. **FizzBuzz**: x86 `fizzbuzz` (1–15); ARM/RISC-V 1–20 sürümleri; RISC-V'nin "bölmesiz" çeşidi ayrı bir alıştırma.
5. **Dizi toplama/kopyalama**: x86 `dizi-topla` (RISC-V `yolculuk`, `indeksleme`, ARM `dizi` aynı iş).
6. **Diziyi yerinde ters çevirme**: C `ters-cevir`.
7. **popcount + taban çevirme**: x86 `bit-taban` (RISC-V `bitler` ikilik sürümü).
8. **Bayrak maskesi**: C `bayraklar`.
9. **Elle `strlen`/`strcpy`/`memcmp`/`memcpy`**: x86 `strlib` (ARM `metin`, RISC-V `strlen-memcpy` + struct kayıt).
10. **`wc` benzeri sayaç**: C `sayac` (Rust `kelime-sayaci` aynı ailede, + en uzun kelime).
11. **Durum makinesi**: Rust `durum-makinesi` (turnike); Ada `durum-makinesi` (sinyal, önkoşullu).
12. **Sayı satırı toplayıcı (tamsayı)**: Zig `arac` (Rust `dosya-araci`, Go `arac`, Py `arac` ondalıksız sürümleriyle).
13. **Sabit kapasiteli yığın / halka tampon**: C `ring-buffer`, Ada `adt` (yığın); C `adt` sabit kapasiteyle.
14. **Kesir tipi**: Python `kesir` (işleç aşırı yükleme yerine fonksiyonlar).
15. **Hesap makinesi CLI**: Ada `hesap`.
16. **Sözleşmeli sıralama + ikili arama**: Ada `siralama` (sözleşme elle denetim; `ikili-arama` aynı çekirdek).
17. **Taşma güvenli `aralik` modülü + testler**: C `test` (`uncle test` ile).
18. **Envanter raporu (kuruş tamsayı)**: Go `envanter` (hizalı tablo ve "450.00" biçimi elle).
19. **Bayt düzeni dökümü**: x86 `bayt-duzeni` (gdb yerine programın kendisi döker).
20. **Çok dosyalı metin kütüphanesi (ASCII)**: Rust `kutuphane`.
21. **Crackme**: x86 `crackme` (yazma kısmı).

Capstone tarafında **CHIP-8** (Zig) ve **raykilit**'in çalışan kısmı (Ada) bugün büyük ölçüde
yazılabilir; ikisinin de tek eksiği küçüktür (CHIP-8'de rastgele/zaman ham çağrıyla, raykilit'te
kanıt yok).

### Önerilen kaba basamak sırası (taslak; karar ana oturumun)

Her basamak bir önceki üzerinde durur; parantez içinde o basamağın açtığı proje sayısı tahmindir.

0. **Basamak 0 — bugün:** yukarıdaki 21 madde. Ortak ihtiyaç olarak küçük bir **standart yardımcı
   kütüphane** (itoa/atoi, `puts`, satır okuma, dize karşılaştırma) çıkar; dil değişikliği değil,
   Erkin ile yazılmış `use`'lanabilir dosyalar. Kabul: her projenin çıktısı başvuru koduyla aynı.
1. **Basamak 1 — rastgele + zaman (kütüphane):** `getrandom`/`clock_gettime`/`rdtsc` sarmalayıcıları.
   Açtıkları: bütün sayı tahminleri (6), selamlama-sözü, ölçüm projelerinin x86 sürümleri (sicak-dongu,
   olcum ×2, performans), CHIP-8'in tamamı. Dil kararı gerektirmez.
2. **Basamak 2 — heap + dinamik dize + büyüyen liste:** `mmap` üstünde ayırıcı. Açtıkları: C `vektor`,
   Zig `test` (Metin), C `adt` tam sürüm, minicw'nin AST'si. **Dil kararı:** ayırıcı dilde mi
   kütüphanede mi, serbest bırakma kuralı.
3. **Basamak 3 — sözlük:** Açtıkları: bütün kelime sayaçları (Py, Zig, Go profil), Rust `log-analiz`,
   Py `hizlandir`, minicw evaluator, Solidity mantık simülasyonları. Thomas'ın nesne deposu da buna
   dayanır.
4. **Basamak 4 — dolaylı çağrı (fonksiyon işaretçisi):** Açtıkları: Rust `plugin`, Py `pipeline`,
   CHIP-8'de tablo dağıtımı (isteğe bağlı), mikrograd geri yayılımı. **Dil kararı.**
5. **Basamak 5 — ondalık sayı:** Açtıkları: güdüm capstone'u, mikrograd, Ada `birim-donusum`/`sekiller`,
   istatistik projelerinin tam sürümleri, C/Zig `hizlandir`. **Büyük dil kararı** (aşağıda).
6. **Basamak 6 — generic:** Açtıkları: 6 generic proje. **Büyük dil kararı;** kontrat sistemiyle
   (kod üreten kontrat) çözülebilir mi sorusu (tahmin).
7. **Basamak 7 — kontrat olarak `Pre/Post`/değişmez:** Ada `siralama`, `aorte`, `ikili-arama`,
   `cift-dogrulama`, raykilit kanıtı. Erkin'in kimliğine en yakın basamak; erken de alınabilir.
8. **Basamak 8 — iş parçacığı + ağ:** 5 eşzamanlılık projesi, Go `rest`, `goping`. En pahalı basamak.
9. **Basamak 9 — hedefler:** M7 arm64 (ARM kullanıcı kipi 11 proje + çekirdek), sonra RISC-V (11 +
   çekirdek), `CIPLAK`/düz ikili çıktı, en son `HEDEF-16BIT` (x86 önyükleyici). SIMD bu basamağa ya da
   M6'ya bağlanır.
10. **Ayrı yol — FFI ve EVM:** C ABI'si (12 proje) ve EVM (12 Solidity projesi) diğer basamaklardan
    bağımsız; yol haritasındaki yerleri (FFI: ekosistem; EVM: L1 blockchain) ana oturumun kararı.

### Dikkat çeken büyük dil kararları

- **Ondalık sayı.** 12 mini proje + 2 capstone (güdüm, mikrograd) ister; ANN/SLM ve SNN bunsuz
  yürümez. Seçenekler: (a) IEEE `f64` (SSE2 kodlayıcısı, yeni değer türü; "tek değer türü 64 bit
  tamsayı" ilkesini bozar), (b) kontratla sabit noktalı tür (dil çekirdeği değişmez, `sqrt/atan2/tanh`
  kütüphane), (c) ikisi birden. Kayan noktada çıktı karşılaştırması tolerans ister; "ölçmeden çalışıyor
  denmez" ritüeli için test biçimi gerekir.
- **Heap ve sahiplik modeli.** HEAP, DIZE ya da SOZLUK 25 projenin önünde. Serbest bırakmanın
  kuralı (elle, arena, bölge) bir kez seçilir ve her şeyi etkiler. Seri, C (elle), Zig (ayırıcı
  parametresi), Rust (sahiplik) olarak üç modeli de gösteriyor: karşılaştırma için hazır malzeme.
- **Dolaylı çağrı.** Küçük görünüyor ama çekirdek dile yeni bir ifade biçimi (adres alınan fonksiyon,
  dolaylı `call`) ekler; W^X ve teşhis kurallarıyla etkileşir.
- **Generic.** Erkin'de `types` kontratı zaten Erkin'le yazılmış bir kod dönüştürücüsü: generic'in
  kontratla (şablon açma) yapılıp yapılamayacağı ayrı bir tasarım sorusu.
- **İş parçacığı.** `clone` + `futex` ham çağrıyla mümkün, ama bellek modeli, atomikler (`lock` önekli
  komutlar) ve yığın ayırma (HEAP'e bağlı) birlikte gelir. En pahalısı; yol haritasında ERP/IRP'den önce
  gerekmeyebilir (tahmin).
- **16 bit ve düz ikili.** Yalnız x86 capstone'u ister. `@metal` katmanının adını hak etmesi için
  çekici ama tek projelik; ELF'siz çıktı biçimi ve 16/32 bit kodlayıcı demek.
- **C ABI'si (FFI).** Erkin'in çağrı biçimi (push tabanlı) System V değil. FFI istenirse ya ikinci bir
  çağrı biçimi (öznitelikle) ya da çağrı biçiminin değişmesi gerekir; M6 optimizasyonla (register'da
  argüman) birlikte düşünülmeli (tahmin).
- **EVM hedefi.** 12 proje + 1 capstone. L1 blockchain için Erkin EVM bayt kodu mu üretecek, yoksa kendi
  zincir VM'ini mi tanımlayacak, ayrı bir yol haritası kararı.
- **Sözleşme/kanıt.** Ada'nın `Pre/Post` ve SPARK projeleri Erkin'in "kontratlarla genişleyen dil"
  adına en çok benzeyen malzeme. Ad çakışmasına dikkat: Erkin'de "kontrat" bugün sözdizimi/anlam
  genişletmesi demek, Ada'da ön/son koşul.

## Okunamayan ya da kodu olmayan projeler

- **Ayrı başvuru kodu yok (kod md içinde):** Rust'ın 12 mini projesinin hepsi (`kitap-01-rust/kod/`
  altında yalnız `minicw` var); Solidity `mini-proje-mini-audit` (kontrat bölüm dosyasında, `kod/`
  karşılığı yok).
- **Kod var ama proje↔dosya eşleşmesi tahmin:** x86-64, ARM64, RISC-V mini projeleri. Kodlar
  `kod/kisim-N/` altında, bölüm dosyaları yolu açıkça yazmıyor; eşleşme dosya adından çıkarıldı.
  Özellikle RISC-V `strlen-memcpy` (`kod/kisim-6/` içindeki hangi dosya) belirsiz.
- **Gövdesi tam okunmayan yargılar:** Go `json-cli`'nin "bugüne göre gecikti" hesabı, Py `arac`'taki
  tutarların ondalık olup olmadığı, Py `test`'teki `kisalt` fonksiyonunun işi, CHIP-8'in klavye girişi
  ve zamanlayıcıları; tabloda "tahmin" diye işaretli.
- Okunamayan dosya yok.
