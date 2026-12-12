### Görev 2: uncle — yeni komut biçimi, program argümanları ve test başlıkları

**Tasarım:** §3 · **Sözleşme:** 00-ortak (uncle)

**Dosyalar:** `crates/uncle/src/{cli,build,test,main,new}.rs`; eski biçimi kullanan bütün testler (`crates/uncle/tests/*.rs`, `cli.rs` birim testleri) ve belgeler (`docs/spec.md` komut tablosu, `README.md`, tasarım `06-uncle.md` komut biçimi satırı); yeni testler `crates/uncle/tests/b0_uncle.rs` (geçici dizinlerde gerçek projeler).

**Kurallar:**
- **Komut biçimi** (tasarım §3, kullanıcı kararı): `uncle <compile|run|check> <kaynak> [to:<dizin>] [as:<ad>] [with k:v (and|,) k:v ...]`.
  - `to:`/`as:` tek token (`to:out`); değer boşsa ya da iki kez verilirse hata. `check`'te `to:`/`as:` hata (bugünkü gibi).
  - `with`'ten sonra öğeler `and` kelimesi ya da `,` ile ayrılır (`target:vm,` gibi token sonundaki virgül de ayırıcıdır). İlk öğeden önce ya da son öğeden sonra ayırıcı, art arda iki öğe arasında ayırıcı eksikliği hata.
  - Anahtarlar: `layer`, `target`, `profile`, `contracts`, `args`. Bilinmeyen anahtar ya da tekrar: hata (mevcut E0021 kurucusu ya da CLI hata metni; yeni teşhis kodu gerekmez, gerekiyorsa ana oturuma sor). Bu görevde değer denetimi bugünküyle aynı: `layer` geçerli katman; `target`/`profile` config'in kabul ettiği değerler (`vm` Görev 3'te eklenir; bu görevde `target:vm` bugünkü gibi E0021); `contracts:"a b"` config'teki listenin yerine geçer (`profil < config < komut`); boş `contracts:""` boş liste.
  - Çok parçalı değer kabuğun tırnağıyla tek token gelir; uncle **virgüllerden** böler, öğelerin baş/son boşluğunu kırpar (`args:"input:girdi.txt, repeat:5"` → iki öğe; `contracts:"while, for"`). Boş öğe hata; `args:""` argümansız. Virgül ya da baş/son boşluk gereken değer `{{ … }}` içinde yazılır, içerik olduğu gibi kalır, süslüler atılır (`args:"title:{{Merhaba, dünya}}, repeat:5"`); kapanmamış `{{` ya da tek `}}` hata; grup içinde `}}` yazılamaz (bilinen sınır). Aynı kural `contracts` ve `// argumanlar:` için.
  - `args` öğeleri programa **olduğu gibi**, her biri bir argv girdisi olarak geçer (`argv(1)` = `input:girdi.txt`); uncle adları çözmez. İsimsiz öğe de olur.
  - `args` yalnız `run`'da; `argv(0)` ikilinin yolu (bugünkü gibi), ardından `args` sırayla. `compile`/`check`'te `args` hata.
  - **Eski biçim kaldırılır:** `to out`, `as ad`, `with -layer:sys` artık hata ve ipucu verir (ör. *"`to:out` biçimini kullan"*). Bütün mevcut testler ve belgeler yeni biçime çevrilir; yardım metni güncellenir.
- `uncle test` başlıkları (mevcut `beklenen-cikis`, `beklenen-stdout` yanında, aynı kaçışlarla):
  - `// argumanlar: input:girdi.txt, repeat:5` → `args` ile aynı kural (virgülle bölünür, kırpılır, öğeler olduğu gibi argv'ye).
  - `// girdi: …` → stdin'e yazılır; yoksa stdin boş kalır (bugün de `Command::output()` stdin'i miras vermez; bu davranış korunur ve testle sabitlenir).
  - `// hedef: x86_64-linux-elf` ya da `vm` → testin koşacağı hedef(ler)i sınırlar. Bu görevde yalnız makine kodu koşar: `hedef: vm` olan test bu görevde **koşmaz ve raporda "vm hedefi Görev 3'te" diye listelenir** (sessizce geçmez). Başka değer: test başarısız, mesaj başlığı anar.
  - Aynı başlık iki kez: test başarısız, mesaj başlığı anar.
- Bu görev VM'e dokunmaz (Görev 1 paralel); `target` config'i de Görev 3'ün.

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
#[test] fn yeni_bicim_ayristirilir()     // cli birim: `run . to:out as:x with target:x86_64-linux-elf and layer:sys, args:"a, b c"` → alanlar doğru (args öğeleri `a`, `b c`)
#[test] fn eski_bicim_ipucu_verir()      // `compile . to out` ve `with -layer:sys` → hata, ipucunda yeni biçim
#[test] fn ayirici_hatalari()            // `with layer:sys target:x` (ayırıcı yok), `with and layer:sys`, `with layer:sys and` → hata
#[test] fn bilinmeyen_ve_tekrar_anahtar() // `with targt:vm` ve iki `layer:` → hata, anahtar mesajda
#[test] fn run_argumanlari_gecer()        // `uncle run p with args:"input:x, bc"` → program argc 3, argv(1) "input:x", argv(2) "bc" (çıkış koduyla doğrula)
#[test] fn run_bos_arguman_listesi()      // `uncle run p with args:""` → argc 1
#[test] fn suslu_grup()                  // `args:"t:{{a, b}}, r:5"` → [`t:a, b`, `r:5`]; `{{ x }}` baş/son boşluğu korur; kapanmamış `{{` ve tek `}}` hata
#[test] fn contracts_ezilir()             // config `contracts = [while]`, `with contracts:""` (ve `contracts:"while, for"` geçer) → `while` kullanan program E0006 ile reddedilir
#[test] fn compile_args_reddedilir()     // `uncle compile p with args:"a"` → hata, çıkış 2
#[test] fn test_argumanlar_basligi()      // `// argumanlar: x yz` + beklenen-cikis argc → geçer
#[test] fn test_girdi_basligi()           // `// girdi: abc\n` + cat benzeri program + beklenen-stdout "abc\n" → geçer
#[test] fn test_girdi_yoksa_stdin_bos()   // read(0, ..) 0 döner → beklenen-cikis 0
#[test] fn test_hedef_basligi()           // `// hedef: x86_64-linux-elf` geçer; `// hedef: arm` başarısız ve mesajda `hedef`
#[test] fn test_hedef_vm_listelenir()     // `// hedef: vm` → koşmaz; test raporunda kullanıcıya dönük not ("vm hedefi henüz yok"), sessiz geçmez
#[test] fn test_cift_baslik()             // iki `// girdi:` → başarısız, mesajda başlık adı
```

- [ ] **Adım 2:** Kırmızıyı gör. **Adım 3:** Uygula. **Adım 4:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 5: Commit** ("B0 Görev 2: isimli komut biçimi, program argümanları ve test başlıkları").
