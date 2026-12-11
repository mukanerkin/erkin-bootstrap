# Erkin ve uncle — tasarım belgesi

Tarih: 2026-12-11 · Durum: taslak, kullanıcı onayı bekliyor (bağımsız okuyucu denetiminden geçti)

> **Bu belgede iki tür cümle var.** "Kullanıcı kararı" diye işaretlenenler
> kullanıcının söyledikleridir ve yalnız o değiştirir. "Mühendis önerisi" diye
> işaretlenenler bu belgeyi yazanın kararıdır; gerekçesiyle birlikte yazılmıştır
> ve itiraza açıktır.

---

## 1. Niyet — neden var

Erkin **evrensel** bir programlama dilidir: bootloader'dan uzay roketine,
blockchain'den firewall'a, sunucudan betiğe kadar. Bu genişliği **dilin
çekirdeğini büyüterek değil, projeye göre genişleterek** sağlar.

Temel fikir (kullanıcı kararı):

- **Derleyici primitif ve agnostiktir.** Assembly seviyesinde, optimizasyonsuz,
  bare-metal bir çekirdek. `class`, `interface`, `string`, hatta `while` bile
  çekirdekte yoktur.
- **Hiçbir şey dayatılmaz.** Varsayılan bir standart kütüphane yoktur. Bir roket
  yazılımı ya da bootloader kullanmadığı hiçbir özelliği taşımaz.
- **Kontratlar dile karakter kazandırır.** Kontrat; dilin karakterini projeye
  göre değiştiren, yetenek ekleyen, optimize eden, primitif çekirdeği
  dallandırıp budaklandıran şeydir. Class da olabilir, struct da, spagetti kod da.
  Proje neye ihtiyaç duyuyorsa o kontratı dahil eder.
- **Optimizasyon isteğe bağlıdır.** Blockchain, firewall, sunucu hız ister; roket
  öngörülebilirlik ister. Hangisinin geçerli olduğu **profil dosyaları ve
  `config.erkin`** üzerinden seçilir.

Araç zincirinin adı **uncle** (UNiversal Computer Language Erkin). Cargo gibi
bir İsviçre çakısıdır: derleyici, test koşucusu, proje oluşturucu, belge
üretici — hepsi `uncle`'ın alt komutudur.

### 1.1 Bu bir yeniden başlangıçtır

Önceki deneme (`/projects/erkin`, derleyici adı `kam`) self-host'a ulaştı ama
kod tabanı karmakarışık bir hal aldı. Bu belge o denemeden **fikir** alır,
**kod** almaz. Oradan çıkan dersler tasarımı doğrudan şekillendiriyor:

| Eski projedeki sorun | Bu tasarımdaki karşılığı |
|---|---|
| kam tek geçişliydi, AST yoktu; bayt doğrudan yayılıyordu | Düzgün boru hattı: lexer → parser → AST → kontrat indirme → çekirdek IR → kod üretimi (§5) |
| Sabit BSS tamponları (256 KB kaynak sınırı), global durum | Rust tarafında dinamik yapılar; kapasite sınırı yok |
| Kontrat = derleyicinin içine bayt yazan eklenti (`arch.jmp_back()` çağıran kod) | Kontrat = projenin içinde duran, derleme anında koşan Erkin kodu (§4) |
| Self-host çok erken geldi; her özellik iki kez yazıldı | Self-host en sona (§8) |
| Tür sistemi hiç gelmedi | Türler kontrat olarak, ayrı bir aşamada (M4) |
| Üretilen ikili RWX tek segment (W^X ihlali) | Kod R-X, veri RW- ayrı segmentler (M1'den itibaren) |
| Belge bürokrasisi (6 belge, birbirini düzelten notlar) | Az belge: README, dil tanımı, bu tasarım, kısa CLAUDE.md |

## 2. Hedefler, hedef olmayanlar, anti-hedefler

**Hedefler**

1. `uncle` tek ikili; alt komutları: `new`, `compile`, `run`, `check`, `test`,
   `doc`, `help`.
2. Primitif bir çekirdek dil ve onu x86-64 Linux üzerinde çalışan ELF'e
   doğrudan çeviren bir derleyici — assembler, linker, libc olmadan.
3. Derleme anında koşan kontratlar: yeni sözdizimi/yetenek, tür, optimizasyon.
4. Profil + `config.erkin` ile projenin karakterini seçmek.

**Hedef olmayanlar (şimdilik)**

- Varsayılan stdlib. Örnek kontratlar (`while`, `for`, `struct`…) kurulumla
  gelir ama **hiçbir projeye kendiliğinden girmez.**
- Çekirdekte optimizasyon. Çekirdek her ifadeyi en düz biçimiyle çevirir.
- Self-host, `.e` taşınabilir ikili biçimi, Windows/PE, GPU — sırası gelince.
- C ile birlikte çalışma (FFI) — linker yokluğuyla gerilimli, ayrı karar ister.

**Anti-hedefler — teknik olarak çalışsa bile başarısızlık sayılır**

- Bir projenin istemediği bir özelliği taşıması (gizli runtime, gizli
  başlatma kodu, kendiliğinden eklenen kontrat).
- Derleyicinin kontratın işini kendi içine gömmesi ("bunu hızlı olsun diye
  çekirdeğe koyalım") — kara kutu geri gelir.
- **Sessizlik.** Çözülemeyen ad, sahipsiz sözdizimi, kontratın tanımadığı bir
  şey → adıyla teşhis, sıfırdan farklı çıkış kodu. Hiçbir şey sessizce
  uydurulmaz. (Kullanıcı kararı, eski projeden.)
- Üçüncü taraf derleyici altyapısı: LLVM, Cranelift, assembler, linker, libc.

## 3. Kısıtlar

- **Bootstrap dili Rust** (kullanıcı kararı). Kurulu sürüm: rustc 1.94.
- **Dış bağımlılık yok** (kullanıcı kararı LLVM vb. için). *Mühendis önerisi:*
  bunu tüm crate'lere genişlet — yalnız Rust `std`. CLI ayrıştırma, ELF yazımı,
  komut kodlama elle yazılır. Gerekçe: dilin felsefesiyle tutarlı ve iş küçük.
- **Dil kuralı** (kullanıcı kararı): kod tabanı (tanımlayıcılar, dosya adları)
  İngilizce; yorumlar, belgeler, açıklamalar ve testler Türkçe.
  *Mühendis önerisi:* test fonksiyonlarının adları ASCII Türkçe
  (`bos_main_sifir_ile_cikar`), çünkü Rust tanımlayıcısı; test mesajları ve
  açıklamaları tam Türkçe.
- **Kullanıcıya dönük teşhisler** — *mühendis önerisi:* Türkçe, ama tek bir
  mesaj kataloğunda (`diagnostics` modülü) toplanır, böylece ileride başka dile
  çevrilebilir. Her teşhisin sabit bir kodu olur (`E0001`).
- **İlk hedef:** x86-64, Linux, statik ELF64 (geliştirme makinesi x86-64).
- **Bellek tercihi** (kullanıcı kararı): her şey mümkün olduğunca stack'te; heap
  yalnız boyutu belirsiz veri için — ve heap bir kontrattır, çekirdek değil.

## 4. Kontrat modeli

### 4.1 Seçilen yaklaşım

Değerlendirilen üç yol:

| Yol | Ne | Neden seçildi / seçilmedi |
|---|---|---|
| 1. Şablon | Kontrat bir kalıp → karşılık tarifi | Hesap gerektiren işi (alan ofseti, vtable, tür denetimi, optimizasyon) yapamaz |
| **2. Derleme anında koşan Erkin kodu** | Kontrat, AST/IR alıp çekirdek AST/IR döndüren Erkin fonksiyonlarıdır; uncle bunu kendi içindeki küçük bir yorumlayıcıda (meta-VM) koşturur | **Kullanıcının seçimi.** Her şeyi yapabilir; "kara kutu yok" vizyonunu gerçekten karşılar |
| 3. Karma | Basit dönüşümler şablon, gerisi fonksiyon | Elendi; iki mekanizma öğrenmek gerekir. Şablon gerekirse ileride bir kontratın kendisi olarak yazılabilir |
| (eski) Derleyici eklentisi | Kontrat derleyiciye bayt yazar | Eski projeyi tıkayan model; kesin olarak elendi |

### 4.2 Kontratın takılabildiği üç nokta

```
kaynak ─► parser ─► genel AST
                      │
                      ▼  [YETENEK kontratları: sözdizimi → çekirdek]
                   çekirdek AST ─► çekirdek IR
                                      │
                                      ▼  [OPTİMİZASYON kontratları: IR → IR]
                                   çekirdek IR
                                      │
                                      ▼  [HEDEF: mimari + OS + dosya biçimi]
                                   makine kodu + ELF
```

1. **Yetenek kontratı** — yeni bir yapıyı (`while`, `struct`, `class`, tür
   işaretleri) çekirdek yapılara indirir.
2. **Optimizasyon kontratı** — çekirdek IR'ı alır, eşdeğer ve daha hızlı/küçük
   çekirdek IR döndürür (sabit katlama, `/2` → kaydırma, ölü kod…). Yazmaç
  tahsisi hedefin işidir (§4.4.1).
3. **Hedef** — bkz. §4.6; ilk aşamada uncle'ın içinde, sonra kontrata açılır.

### 4.3 Kontrat neye benzer — mühendis önerisi

Kontrat, projenin `src/contracts/` dizininde (ya da kurulumun ortak
`contracts/` dizininde) duran bir `.erkin` dosyasıdır. Çekirdek Erkin ile
yazılır ve uncle'ın sağladığı **meta API**'yi kullanır:

```erkin
// contracts/while.erkin
// `while koşul { gövde }` yapısını etiket + koşullu atlamaya indirir.
@metal

contract while {
    // Parser `while ... { ... }` biçimini gördüğünde bu fonksiyonu çağırır.
    lower(form) {
        let cond = meta.form_expr(form, 0)
        let body = meta.form_block(form, 0)
        let top  = meta.new_label()
        let end  = meta.new_label()
        return meta.seq(
            meta.label(top),
            meta.if_not_goto(cond, end),
            body,
            meta.goto(top),
            meta.label(end))
    }
}
```

- Çekirdek türsüz olduğu için AST/IR düğümleri meta-VM'de **tutamaç**
  (bir kelime) olarak taşınır; `meta.*` fonksiyonları uncle'ın Rust tarafında
  uygulanan yerleşik çağrılardır. Böylece kontrat yazmak için çekirdeğe yeni bir
  özellik gerekmez.
- Kontrat kodu **derleme anında** koşar; ürettiği şey programa girer, kontratın
  kendi kodu girmez. (Kullanılmayan özellik ikiliyi şişirmez.)
- Bir kontratın **runtime** parçası da olabilir (ör. bir heap ayırıcısı): bu,
  kontratın programa eklediği çekirdek fonksiyonlardır ve yalnız kullanılırsa
  ikiliye girer.

### 4.4 Agnostik parser — mühendis önerisi

Kontratın yeni sözdizimi ekleyebilmesi için parser hiçbir anahtar kelimenin
anlamını bilmez. Deyim başında çekirdeğin tanımadığı bir kelime görünce
**ayrıştırmayı o kelimeyi sahiplenen kontrata devreder**: kontrat bir
**token imleci** alır ve meta API'nin yardımcılarıyla kendi biçimini kendisi
okur:

```erkin
contract for {
    keywords [for]
    parse(cur) {
        let var  = meta.expect_ident(cur)
        meta.expect_word(cur, "in")
        let from = meta.parse_expr(cur)
        meta.expect_symbol(cur, "..")
        let to   = meta.parse_expr(cur)
        let body = meta.parse_block(cur)
        return meta.form(var, from, to, body)
    }
    lower(form) { ... }
}
```

Böylece `} else {`, `catch`, `in`, `..` gibi devam kelimelerini ve ayraçları
parser değil kontrat bilir. Bir ifade ya da blok içindeki çekirdek kod yine
çekirdek parser'la okunur (`meta.parse_expr` / `meta.parse_block` onu çağırır).
Kontrat `parse` yazmazsa varsayılan biçim kullanılır:
`<kelime> <ifade>? { <blok> }` (`while x < 10 { ... }` buna uyar).

Örnek `for` kontratının biçimi `for i in 0..10 { }`'dur — ama bu yalnız
kurulumla gelen örneğin seçimidir; isteyen C biçimli bir `for` kontratı yazar.

Kelime **sahiplenme** kuralı:

- Hiçbir kontrat sahiplenmiyorsa → teşhis: *"`while` sözdizimini tanıyan bir
  kontrat yok; config.erkin'e eklemeyi unuttun mu?"*
- İki kontrat aynı kelimeyi sahipleniyorsa → teşhis, ikisinin adıyla.

İfade içi genişletmeler (`a.b()`, `x[i]`, tür işareti `x: u32`) için çekirdek
dilbilgisi bu biçimleri **okur ama anlamlandırmaz**; anlamı bir kontrat verir,
vermezse teşhis. Bunların ayrıntısı M4'te kesinleşir.

### 4.4.1 Kontratın gördüğü dünya — mühendis önerisi

- **Düğüm düğüm ve program boyu, ikisi birden.** Kontratın üç kancası vardır:
  - `parse(cur)` — biçimi okur;
  - `lower(form)` — bir düğümü indirir;
  - `program(prog)` — indirmeden sonra tüm program üzerinde bir kez koşar.
  
  Tür denetimi ve optimizasyon `program` kancasını kullanır. `lower` da yalnız
  değildir; meta API üzerinden bağlamı sorgulayabilir: kapsamdaki adlar, bir
  adın tanımı, kontratın kendi kayıt tablosu (`meta.state_get/set`, kontrat
  başına ayrı). Bu sayede `struct` kontratı tanımları kaydedip kullanım
  yerlerinde alan ofsetini bulabilir.
- **Çekirdek IR hedeften bağımsızdır.** Optimizasyon kontratları bu IR üzerinde
  koşar. **Yazmaç tahsisi IR işi değildir**: hedef katmanının işidir ve hedef
  kontrata açılana kadar (M6) Rust'taki kod üreticidedir. M5'in örnek
  kontratları hedeften bağımsız olanlardır: sabit katlama, güç azaltma
  (`/2` → kaydırma), ölü kod.
- **Kontrat kodu çekirdek Erkin'dir, ve başka kontratları kullanabilir.** Bir
  kontrat `uses [while]` diyerek kendi kodunda `while` kullanabilir. uncle
  kontratları bağımlılık sırasıyla yükler; döngü varsa teşhis verir.
  Bağımlılığın en altındaki kontratlar (`while` gibi) yalnız çekirdekle
  yazılır.
- **Meta-VM'de ne olur:**
  - `load*`/`store*`, VM'in kendi korumalı belleğinde çalışır. Kontrat başına
    bir bellek alanı vardır, büyüdükçe genişler.
  - Liste ve tablo gibi yapılar meta API'de tutamaç olarak hazır gelir
    (`meta.list_new/push/get/len`, `meta.map_*`). Böylece kontrat yazarının
    kendi heap'ini kurması gerekmez.
  - Derleme anında `syscall` ve `raw` **yasaktır** ve teşhis verir. Kontrat
    dosya sistemine ya da ağa erişemez; derleme tekrarlanabilir kalır.
  - Sonsuz döngüye karşı adım sınırı vardır. Sınır aşılınca kontratın adıyla
    teşhis verilir.

### 4.5 Profil ve config — mühendis önerisi

- **`src/config.erkin`** projenin tek ayar dosyasıdır ve hangi profili, hangi
  kontratları, hangi hedefi kullandığını **açıkça** yazar:

  ```erkin
  layer     = metal
  target    = x86_64-linux-elf
  profile   = none
  contracts = [while, for]
  ```

- **Profil** = hazır bir kontrat demeti + ayarlar. Bir `.erkin` dosyasıdır
  (`profiles/blockchain.erkin`): hangi kontratları getirdiğini, hangi
  optimizasyonları açtığını, neyi yasakladığını (ör. "dinamik bellek yok")
  yazar. `profile = none` hiçbir şey getirmez.
- **Öncelik** (kullanıcı kararı, eski projeden): `profil < config < komut`.
  Komut satırında `with -os:...` hepsini ezer.
- Kontrat arama sırası: `src/contracts/` → kurulumun `contracts/` dizini.
  Bulunamayan kontrat → teşhis.
- **Birleşme:** config'in `contracts` listesi profilinkine **eklenir**;
  profilden gelen bir kontratı çıkarmak için `exclude = [...]`. Tekil ayarlarda
  (`layer`, `target`) config profili ezer.
- **Yasaklar:** her kontrat sağladığı yetenekleri beyan eder
  (`provides [heap]`). Profil `forbid = [heap]` der. Yasaklı bir yeteneği
  sağlayan kontrat projeye girerse (doğrudan ya da `uses` zinciriyle) uncle
  bunu iki adıyla birlikte reddeder: profilin ve kontratın. Denetimi uncle
  yapar ve yasak bir beyana dayanır, kodun içine bakılmaz.

### 4.5.1 Katmanlar (kullanıcı kararı, 2026-12-11)

- Sıra: `@metal < @sys < @app < @script`. Kural:
  `config.layer ≥ ağaçtaki (kaynak + kontratlar) en yüksek @katman`.
- Her katmanın neye izin verip neyi yasakladığı **ayrı bir mekanizma değildir**:
  katman, profildeki `forbid` mekanizmasıyla yasaklarını beyan eder (ör.
  `@app` → `forbid = [raw, syscall]`; `@metal` → hiçbir şey).
- **M1–M2:** yalnız sıralama denetlenir.
- **M3 sonrası:** kontrat mekanizması oturunca katmanların yasak tabloları
  doldurulur.

### 4.6 Hedef katmanı — mühendis önerisi

Kullanıcının vizyonu "yeni mimari = yeni dosya"ydı (eski projede `arch/*.erkin`).
Bu belgede ilk aşamada **komut kodlayıcı ve ELF yazıcı uncle'ın içinde, Rust
ile** yazılır. Gerekçe:

- En hataya açık ve en mekanik katman bu; Rust'ta bayt seviyesinde testle
  sağlam bir referans kurmak ucuz.
- Meta-VM henüz yokken hedefi kontrata koymak, ilk "merhaba dünya"yı M3'ün
  arkasına iter.

Hedefin kontrata açılması (mimari/OS/biçim dosyalarının uncle'ı yeniden
derlemeden takılabilmesi) M6'da ayrı bir karar olarak ele alınır.

## 5. Çekirdek dil — mühendis önerisi

Çekirdek, assembly'nin yapabildiğini daha okunur yazmaya yeter, fazlasına değil.

**Değerler.** Tek değer türü vardır: hedefin **makine kelimesi** (x86-64'te 64
bit). Tür kavramı çekirdekte yoktur; türler kontrattır (M4).

**Yapılar.**

| Yapı | Örnek | Not |
|---|---|---|
| fonksiyon | `fn add(a, b) { return a + b }` | Parametre ve yereller stack'te |
| yerel | `let x = 5` · `x = x + 1` | Stack yuvası |
| global veri | `static buf[256]` | BSS'te bayt tamponu; ad = adres |
| dize sabiti | `"merhaba\n"` | Salt okunur veride; değeri adres. `len("...")` derleme anında |
| koşul | `if c { } else { }` | `c != 0` doğrudur |
| etiket / atlama | `label top` · `goto top` | Döngüler bunun üzerine kontrattır |
| bellek | `load8/16/32/64(adr)` · `store8/16/32/64(adr, v)` · `&x` | Genişlik açıkça yazılır |
| aritmetik | `+ - * & \| ^ << >> ~ -` | İşaretsiz/mantıksal |
| işaretli işlemler | `sdiv srem sar slt sle` + `udiv urem` | Belirsizlik yok: işaret adında yazar |
| karşılaştırma | `== != < <= > >=` | İşaretsiz, 0/1 üretir, dal yaymaz |
| sistem çağrısı | `syscall(n, a0, ..., a5)` | Hedefe özgü; hangi katmanda yasak olduğu §4.5.1 |
| ham bayt | `raw [0x0f, 0x31] clobbers [rax, rdx]` | Ne bozduğunu söylemek zorunlu |
| katman | `@metal` · `@sys` · `@app` · `@script` | Kural: `config.layer ≥ ağaçtaki en yüksek @katman` |
| giriş | `fn main()` | `main` dönerse çıkış kodu dönüş değeridir |

**Sözdizimi kuralları.** Deyimler satır sonuyla biter (noktalı virgül yok),
bloklar `{ }`, yorum `//`. Sayılar ondalık, `0x`, `0b`; kelimeye sığmayan sayı
reddedilir.

**Çağrı biçimi.** Mühendis önerisi: argümanlar soldan sağa değerlendirilir ve
x86-64'te ilk aşamada stack üzerinden geçer (basit, sınırsız argüman). Yazmaçla
argüman geçirme bir optimizasyon kontratının işidir.

**Programın başlangıcı.** Bir başlangıç taslağı hedefin parçasıdır. Linux
x86-64'te `_start` tam olarak şunları yapar:

1. Stack'teki `argc`/`argv`'yi saklar.
2. `main`'i çağırır.
3. Dönüş değeriyle `exit` sistem çağrısını yapar.

Taslak ~20 bayttır ve `docs/spec.md`'de baytı baytına yazılır. Gizli değildir,
belgelenmiş zorunluluktur. Komut satırına çekirdekten `argc()` ve `argv(i)`
ile erişilir; ikincisi NUL ile biten dizenin adresini verir. Çıplak demir
hedefinde taslak yoktur ve `argc`/`argv` reddedilir.

**Ulaşılamayan kod.** uncle ikiliye yalnız `main`'den (ve kontratların açıkça
dışa verdiği girişlerden) **ulaşılabilen** fonksiyonları yazar. Bu bir
optimizasyon sayılmaz, bağlamadır: linker'ların `--gc-sections`'ı gibi.
"Kullanılmayan kontrat bayt eklemez" garantisi buna dayanır. Kullanıcının hiç
çağrılmayan bir fonksiyonu için uyarı verilir. Kural kullanıcının kendi
koduna da uygulanır.

**Merhaba dünya, çekirdekte:**

```erkin
@metal

fn main() {
    let msg = "merhaba, dünya\n"
    syscall(1, 1, msg, len("merhaba, dünya\n"))   // write(stdout, ...)
    return 0
}
```

## 6. uncle — araç zinciri

**Komut biçimi** (kullanıcı kararı, eski projeden):

```
uncle compile <kaynak> [to <dizin>] [as <ad>] [with -anahtar:değer ...]
```

- `<kaynak>` bir proje dizinidir (`.` dahil); giriş noktası
  `<dizin>/src/<dizin-adı>.erkin`, ayarlar `<dizin>/src/config.erkin`.
- Ad = `as` verilmişse o, yoksa proje adı. Uzantıyı hedef OS'un kuralına göre
  uncle ekler.
- Varsayılan çıktı dizini `target/`.

**Alt komutlar ve aşaması**

| Komut | İşi | Aşama |
|---|---|---|
| `uncle help` | yardım | M0 |
| `uncle new <ad>` | proje iskeleti oluşturur | M0 |
| `uncle compile` | derler | M1 |
| `uncle run` | derler (`cache/`), çalıştırır | M1 — *mühendis önerisi:* ilk aşamada native derle-çalıştır; eski projedeki "kaynağı VM'de yorumla" anlamı meta-VM olgunlaşınca (`@script`) eklenir |
| `uncle test` | `tests/` altındaki programları derleyip beklenenle karşılaştırır | M1 |
| `uncle check` | kod üretmeden yalnız teşhis | M2 |
| `uncle doc` | koddaki belge bloklarından Markdown üretir | sonra |

**Proje düzeni** (kullanıcı kararı):

```
proje/
├─ src/
│  ├─ proje.erkin
│  ├─ config.erkin
│  └─ contracts/          projeye özel kontratlar
├─ tests/                 ← uncle test
├─ target/                ← uncle compile
├─ cache/                 ← uncle run
└─ docs/                  ← uncle doc
```

**Kurulum düzeni:** `uncle` ikilisinin yanında (ya da `~/.uncle/`) `contracts/`
ve `profiles/` dizinleri. Örnek kontratlar buradadır, hiçbir projeye
kendiliğinden girmez.

**`uncle test` biçimi — mühendis önerisi:** `tests/` altındaki her `.erkin`
dosyası bir programdır; beklentisini başındaki yorumda yazar:

```erkin
// beklenen-cikis: 0
// beklenen-stdout: merhaba, dünya\n
```

## 7. Depo yapısı — mühendis önerisi

```
erkin-lang/
├─ Cargo.toml              workspace
├─ crates/
│  ├─ uncle/               CLI (bin) — alt komutlar
│  ├─ erkin_syntax/        lexer, parser, genel AST, kaynak konumları
│  ├─ erkin_core/          çekirdek AST + IR, doğrulama, teşhis kataloğu
│  ├─ erkin_meta/          meta-VM + meta API + kontrat yükleme (M3)
│  └─ erkin_x86_64/        komut kodlayıcı, ELF64 yazıcı
├─ contracts/              kurulumla gelen örnek kontratlar (M3+)
├─ profiles/               örnek profiller (M5+)
├─ tests/                  uçtan uca testler (Erkin programları)
└─ docs/
   ├─ spec.md              dilin bugünkü tanımı
   └─ superpowers/specs/   tasarım belgeleri
```

Belge sayısı bilerek az: `README.md`, `docs/spec.md`, tasarım belgeleri ve
kısa bir `CLAUDE.md` (çalışma kuralları). Plan ve durum `git log` ile birlikte
yaşar; ayrı günlük tutulmaz.

## 8. Yol haritası

Her aşamanın bitiş ölçütü **çalıştırılarak** doğrulanır.

| Aşama | Kapsam | Bitti sayılır, eğer |
|---|---|---|
| **M0 — İskelet** | Workspace, `uncle help`, `uncle new`, test altyapısı, git | `uncle new merhaba` geçerli bir proje dizini üretir; `cargo test` yeşil |
| **M1 — Merhaba dünya** | Lexer/parser (çekirdeğin alt kümesi), `fn main`, `return`, dize sabiti, `syscall`, x86-64 kodlayıcı, W^X ayrık ELF64; `uncle compile/run/test` | §5'teki merhaba dünya derlenir, çalışır, doğru çıktıyı ve çıkış kodunu verir; kodlayıcı testleri baytları Intel kılavuzundan türetir |
| **M2 — Çekirdek tamam** | §5 tablosunun tamamı, teşhisler (satır/sütun), `uncle check` | Fibonacci, faktöriyel, `cat` çekirdekle yazılır ve testleri geçer; her ret adıyla teşhis verir |
| **M3 — Kontrat motoru** | Meta-VM, meta API, genel biçim ayrıştırma, `config.contracts`, kontrat arama | `while` ve `for` kontrat olarak yazılır ve çalışır; config'te yoksa adıyla reddedilir; kullanılmayan kontrat ikiliye bayt eklemez |
| **M4 — Türler kontrat olarak** | Tür işareti kancası; `u8…u64`, `i8…i64`, `struct`, dizi kontratları | Türlü bir program türsüz çekirdeğe iner; tür hatası kontratın teşhisiyle reddedilir |
| **M5 — Optimizasyon + profil** | IR→IR kancası, profil dosyaları, örnek `constfold` ve `strength` kontratları | Aynı program `profile = none` ile ve hız profiliyle derlenir; çıktı aynı, ikincisi ölçülebilir hızlı |
| **M6 — İkinci hedef** | arm64 (QEMU ile test); hedefin kontrata açılması kararı | Test takımı iki mimaride geçer |
| Sonra | `class`/`interface` kontratları, heap kontratı, `uncle doc`, `@script` yorumlama, `.e`, Windows/PE, self-host | — |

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
