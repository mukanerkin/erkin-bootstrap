# Erkin ve uncle — tasarım: §4 Kontrat modeli

> Onaylı tasarım belgesinin bir bölümü. Dizin: [README.md](README.md)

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
  Komut satırında `with anahtar:değer` hepsini ezer (B0 biçimi).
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
