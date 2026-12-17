# Basamak 0 — Güvenlik ağı: programı meta-VM'de koşturmak — tasarım

Tarih: 2026-12-12 · Durum: **kullanıcı tarafından onaylandı** (2026-12-12) · **Basamak 0 tamam** (2026-12-12, `2fa12ee`)

> **Durum.** Bitiş ölçütü karşılandı: çapraz tarama 97 programı ve 16 `uncle test` testini iki hedefte
> koşturdu, kod üretici ile VM arasında fark çıkmadı; `tests/b0/` altındaki hatalı örnekler VM'de E0067/
> E0068/E0069 ile dosya:satır ve fonksiyon adıyla teşhis edilir, makine kodunda çöker (136/139).
> `uncle run tests/m43/sha256 with target:vm` üç doğru özeti basar. 848 test, 5 stres turu yeşil; M1–M5
> ikilileri bayt bayt aynı. Komut biçimi kullanıcı kararlarıyla isimli oldu (§3).

Üst belgeler: [uncle-design/](uncle-design/README.md) (§4.5 profil ve config, §8.1 yetenek merdiveni),
[m5-thomas-preparation.md](m5-thomas-preparation.md), dilin bugünkü tanımı [docs/spec.md](../../spec.md).
Çelişirse üst belge kazanır; çelişki buraya yazılır.

## 1. Amaç ve neden

Kullanıcının önceki dil denemeleri (cyberlang, cw-lang, kam) üretilen programların segfault'larında
boğuldu; kam'da self-host sabit noktası (Rust ile derlenen derleyici = kendini derleyen derleyici)
doğruluk sanıldı ama derleyici başka programları derleyemedi. Yetenek merdiveninin ilk basamağı bu
yüzden bir güvenlik ağıdır:

1. **Segfault yerine teşhis.** Erkin programı makine kodu yerine uncle'ın meta-VM'inde koşturulabilir;
   VM her bellek erişimini denetler, geçersiz erişimi **dosya:satır:sütun ve fonksiyon adıyla** bildirir.
2. **Derleyiciyi bağımsız bir çalıştırıcıyla ölçmek.** Aynı program makine kodu ve VM ile koşturulur,
   çıktılar karşılaştırılır. Fark, kod üreticinin (ya da VM'in) hatasıdır. Bu, derleyiciyi kendisiyle
   değil, ikinci bir uygulamayla ölçer.
3. **Kitap projeleri için düzen.** Sonraki basamakların kabul testleri (kitap projelerinin başvuru
   çıktıları) `uncle test` ile, iki hedefte birden koşar.

**Bitiş ölçütü:**
- Mevcut bütün uçtan uca programlar (`tests/e2e`, `tests/m3`…`tests/m5`; SHA-256 dahil) `x86_64-linux-elf`
  ve `vm` hedeflerinde aynı çıkış kodunu ve stdout'u verir. `raw` kullanan programlar açık bir listede
  ve VM'de E0065 ile reddedilir (sessizce atlanmaz).
- Bilerek yazılmış hatalı programlar (sınır dışı okuma/yazma, sıfıra bölme, sonsuz özyineleme) `vm`
  hedefinde segfault yerine adıyla teşhis edilir; makine kodunda çöker (128+sinyal).

**Hedef dışı:** çökme raporu (makine kodunda çöken fonksiyonun adı) bu basamakta yok; fonksiyon adresi
yeteneği gerektirdiği için **basamak 3'te bir kontrat** olarak gelir (listelenmeyen kontrat ikiliye bayt
eklemez, normal ikililer değişmez). Nesne başına sınır denetimi (aynı çerçevedeki komşu yerele taşma) yok;
§4'e bakın.

## 2. Yaklaşımlar

| | Yol | Neden seçilmedi / seçildi |
|---|---|---|
| A | **Programı meta-VM'de koşturmak** | **Seçildi.** VM kontratlar için zaten aynı IR'ı yorumluyor ve belleği denetliyor; ek olarak ikinci bağımsız çalıştırıcı olur. |
| B | Makine koduna sınır denetimi eklemek | Her ikiliyi büyütür, yavaşlatır, bayt özdeşliğini bozar; derleyicinin kendi hatalarını yakalamaz. |
| C | Yalnız çökme raporu | Yeri gösterir, nedeni göstermez; derleyici hatası yakalamaz. Basamak 3'e (kontrat). |

**Kullanıcı düzeltmesi (2026-12-12):** profil bir derleme kipi değildir (tasarım §4.5: profil = projenin
karakterini seçen kontrat demeti + ayarlar). Bu yüzden `profile = debug` yok; VM yeni bir ayar ekseni de
değildir, **bir hedeftir**: `target = vm`.

## 3. Kullanıcıya görünen

- **Komut biçimi (kullanıcı kararı, 2026-12-12; bugünkü `to d` / `as ad` / `with -anahtar:değer` biçiminin yerini alır):**

  ```
  uncle run . to:out as:ornek with target:vm and profile:aerospace and args:"input:girdi.txt, repeat:5"
  ```

  - `to:<dizin>`, `as:<ad>`; `with`'ten sonra `anahtar:değer` öğeleri, aralarında `and` ya da `,`
    (`with target:vm, layer:sys` da olur). İsimli olsun ki hem doğal konuşma gibi dursun hem neyin ne olduğu
    belli olsun.
  - Anahtarlar: config anahtarları (`layer`, `target`, `profile`, `contracts`) ve `args`. Bilinmeyen anahtar,
    aynı anahtarın iki kez verilmesi, `and`/`,` eksikliği ya da fazlalığı CLI hatası (sessizce geçmez).
  - Çok parçalı değer çift tırnakla gruplanır: `args:"input:girdi.txt, repeat:5"`, `contracts:"while, for"`.
    Kabuk tırnağı kaldırır, uncle değeri **virgüllerden** böler, öğelerin baş/son boşluğunu kırpar (öğe içinde
    boşluk olabilir). Virgül ya da baş/son boşluk içeren değer `{{ … }}` içinde yazılır ve olduğu gibi kalır
    (kullanıcı kararı): `args:"title:{{Merhaba, dünya}}, repeat:5"` → `title:Merhaba, dünya`, `repeat:5`.
    Kapanmamış `{{` ya da tek başına `}}` hata; grup içinde `}}` yazılamaz (bilinen sınır). Değer tırnak içinde
    yazılır (tırnaksız `{…,…}`'yi bash açar). Boş öğe hata; `args:""` argümansız. `&` kullanılmaz: kabukta
    komut ayırıcıdır.
  - **İsimli program argümanları (kullanıcı kararı):** `args` öğeleri `ad:değer` biçiminde verilir, böylece
    program değeri sıraya göre değil adına göre bulur. uncle öğeleri **olduğu gibi**, her biri bir argv girdisi
    olarak geçirir (`argv(1)` = `input:girdi.txt`); adla arama programın işidir ve Basamak 1'in Erkin
    kütüphanesinde bir yardımcıyla gelir. Böylece derlenmiş ikili doğrudan çalıştırıldığında da aynı biçim
    geçerlidir: `./ornek input:girdi.txt repeat:5`. İsimsiz öğe (`args:"girdi.txt"`) de olur.
  - `args` yalnız `run`'da (iki hedefte de); `argv(0)` program adıdır. `compile`/`check`'te `args` hata.
  - Yalnız yeni biçim geçerlidir; eski biçim (`to out`, `with -layer:sys`) uncle'dan, testlerden ve belgelerden
    kaldırılır.
- `uncle run <kaynak> with target:vm`: programı VM'de koşturur. `config.erkin`'de `target = vm` de yazılabilir
  (`with` config'i ezer, `profil < config < komut`).
- `uncle compile … with target:vm` ve config'te `target = vm` ile `compile`: **E0070** ("`vm` hedefi yalnız
  `run` ve `test` ile çalışır"). İleride taşınabilir `.e` biçimi bu hedefin derleme çıktısı olabilir.
- `uncle test`: her test programı **iki hedefte** koşar; ikisi de beklentiyi tutmalı. Yeni başlıklar:
  - `// argumanlar: input:girdi.txt, repeat:5` (`args` ile aynı kural: virgülle ayrılır; aynı kaçışlar),
  - `// girdi: …` (stdin; kaçışlar aynı). Yoksa stdin boştur.
  - `// hedef: x86_64-linux-elf` → yalnız o hedefte (ör. `raw` kullanan test). Başka değer E0021.
  Test raporu hedefi adlandırır: `başarısız (vm): stdout …`. Makine kodu ve VM farklı sonuç verirse
  `makine kodu ile vm farklı: …` der.
- VM teşhisleri (program o ana kadar yazdığını yazmış olabilir; teşhis stderr'e, çıkış kodu **2**):

  ```
  hata[E0067]: vm: geçersiz bellek erişimi: 8 bayt okuma, adres 0x1f40
    --> proje/src/dizi.erkin:12:9  (`topla` fonksiyonunda)
  ```

## 4. VM'in program kipi

- **Komutlar:** kontrat kipindeki bütün IR komutları aynı anlamla. Ek olarak:
  - `Syscall`: aşağıdaki tabloda taklit edilir; başka numara **E0066** (numara ve bilinen ad mesajda).
  - `Argc`/`Argv`: argümanlar VM belleğine NUL'lu dizeler olarak yazılır; `argv(0)` program adıdır.
  - `Raw`: yorumlanamaz. Modül yüklenirken (çalışmadan önce) **E0065**, konum `raw` deyimi.
  - `Meta`: program kipinde E0065 benzeri bir hata değil, **iç hata** (lower bunu üretmez).
- **Bellek:** veri (dizeler, `static`'ler; ilk değerler kopyalı) + yığın çerçeveleri + `mmap` bölgeleri
  ayrı aralıklarda. Her erişim ait olduğu canlı aralıkta olmalı; değilse **E0067** (genişlik, okuma/yazma,
  adres). Dönen çerçevenin belleği geçersizleşir. `munmap` edilen bölge geçersizleşir.
- **Sınırlar:** çerçeve belleği toplamı 8 MiB'ı aşarsa **E0069** (yığın taştı; makine kodundaki varsayılan
  8 MiB yığını taklit eder). Program kipinde adım sınırı yoktur (makine kodu gibi).
- **Aritmetik hatalar:** sıfıra bölme ve `sdiv(i64::MIN, -1)` **E0068** (makine kodunda SIGFPE, 136).
- **Konum:** her IR komutu kaynak konumunu taşır (§5). Teşhis konumu hatayı doğuran komutun konumudur;
  fonksiyon adı iç önek (`$<modül>$`) gizlenerek yazılır. Kontrat açılımından gelen konumda M3 kuralı
  geçerli: *(`while` kontratının açtığı kodda)*.
- **Bilinen sınır:** denetim aralık düzeyindedir. Bir yerel tamponun (`let ad[N]`) ya da `static`'in
  taşması aynı çerçevedeki/veri bölgesindeki komşuya yazıyorsa yakalanmaz (makine kodunda da sessizdir).
  Nesne başına denetim ileride bir iyileştirme olarak ele alınır.

**Taklit edilen sistem çağrıları** (x86-64 Linux numaraları; dönüş değerleri Linux gibi, hata `-errno`):

| No | Ad | VM'deki karşılığı |
|---|---|---|
| 0 | `read` | fd 0 → gerçek stdin (testte `girdi`); açılmış dosya → gerçek dosya |
| 1 | `write` | fd 1/2 → gerçek stdout/stderr; açılmış dosya |
| 2 | `open` | gerçek dosya; bayraklar `O_RDONLY`, `O_WRONLY`, `O_RDWR`, `O_CREAT`, `O_TRUNC`, `O_APPEND`; başka bayrak E0066 (bayrak mesajda); fd'ler 3'ten başlar |
| 3 | `close` | |
| 8 | `lseek` | |
| 9 | `mmap` | yalnız anonim + özel (`MAP_PRIVATE|MAP_ANONYMOUS`, fd −1); yeni sıfırlı bölge; başka biçim E0066 |
| 11 | `munmap` | bölgeyi geçersizleştirir |
| 60, 231 | `exit`, `exit_group` | programı bitirir, çıkış kodu düşük 8 bit |
| 228 | `clock_gettime` | gerçek saat (`CLOCK_REALTIME`, `CLOCK_MONOTONIC`) |
| 318 | `getrandom` | gerçek rastgelelik (std ile; dış crate yok) |

Gerçek dosya ve saat erişimi derleme anında değil çalışma anında olduğu için tasarım §4'teki "kontrat
derleme anında dosya sistemine erişemez" kuralını bozmaz: kontrat kipi değişmez, `syscall` orada hâlâ E0041.

## 5. İç yapı

- **IR konumları:** `ir::Function`'a `spans: Vec<Span>` eklenir, `body` ile aynı uzunlukta; `lower` her
  komuta onu doğuran ifade/deyimin konumunu yazar. Kod üretici bu alanı okumaz: **ikililer bayt bayt
  değişmez.** Kontrat IR'ı da konum taşır (kontrat teşhisleri ileride bundan yararlanabilir; bu basamakta
  değişmez).
- **VM:** `erkin_meta`'da program kipi; sistem çağrıları bir arayüz (`ProgramIo`) üstünden, böylece birim
  testleri sahte G/Ç ile koşar, uncle gerçek G/Ç verir. Kontrat kipi davranışı değişmez.
- **uncle:** `target` değerleri `x86_64-linux-elf | vm`; `run` ve `test` hedefe göre makine kodu ya da VM.
- **Teşhis kodları:** E0065–E0070 (§3, §4), kurucular `diag.rs`'te.

## 6. İleride (kullanıcı notu, 2026-12-12)

`args` şimdilik temel işi görür. Gerektikçe güçlendirilecek: dinamik parametreler, JSON değerler, kaçış
ifadeleri (`\n`, `\{` …). Bu basamakta yapılmaz; ihtiyaç doğunca ayrı bir karar.

## 7. Kurucuya bırakılanlar

- VM bellek aralıklarının iç düzeni ve adres başlangıçları (yalnız 0 ve `GUARD` altı geçersiz kalır).
- `ProgramIo` arayüzünün ayrıntısı; `mmap` bölgelerinin adreslenmesi.
- Hangi IR komutunun hangi konumu taşıdığı (kural: hatayı doğurabilecek komut, kullanıcının o işi yazdığı
  yerin konumunu taşır).
- Teşhis metinlerinin kelimesi kelimesine hali (yukarıdaki örnekler yön gösterir).
