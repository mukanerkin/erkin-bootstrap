### Görev 4: Kontratı IR'a indirme ve kontrat yükleme

**Tasarım:** §3, §4, §5, §6 (adım 1), §9

**Dosyalar:**
- `crates/erkin_core/src/lower.rs`: `lower_contract`
- Yeni: `crates/erkin_meta/src/load.rs`

**Tüketir:**
- `parse_contract`, `ContractFile` (Görev 1)
- `ContractRef` (Görev 2)
- `Inst::Meta`, `MetaFn`, `LoadedContract`, `ContractSet` (Görev 3)

**Üretir:**

```rust
// erkin_core::lower
pub struct ContractIr { pub module: Module, pub parse_hook: Option<FuncId>, pub lower_hook: Option<FuncId> }
pub fn lower_contract(file: &ContractFile, base: Option<&ContractIr>) -> Result<ContractIr, Diagnostic>

// erkin_meta::load
pub struct SearchPaths { pub project_src: PathBuf, pub user: Option<PathBuf>, pub install: Option<PathBuf> }
impl SearchPaths { pub fn from_env(project_src: &Path, exe_dir: Option<&Path>) -> SearchPaths }
pub trait HostFactory { fn host_for(&mut self, deps: &ContractSet) -> Box<dyn FormHost + '_>; }
pub struct NoFormsFactory;   // her zaman NoForms
pub fn load_contracts(refs: &[ContractRef], paths: &SearchPaths, project_root: &Path, f: &mut dyn HostFactory)
    -> Result<ContractSet, (PathBuf, Diagnostic)>
```

**Kurallar — `lower_contract`:**
- Kancalar ve yardımcılar M2 kurallarıyla indirilir: tek ad alanı, etiketler, `static` yok.
- `meta.x(args)` → argümanlar, ardından `Meta { func, args }`.
  - Bilinmeyen `x` E0007 verir. Argüman sayısı `MetaFn::arity` ile uyuşmazsa E0009.
- `base.parse(a)` / `base.lower(a)` → `base` modülünün ilgili fonksiyonuna çağrı.
  - `base`'in fonksiyonları, ad çakışmasın diye `base$parse`, `base$lower` ve `base$<yardımcı>` adlarıyla modüle eklenir.
  - `base` yoksa ya da ilgili kanca yoksa E0047.
- Kalıtım: kanca yazılmamışsa `base`'inki kullanılır. Zincirin hiçbir yerinde `lower` yoksa E0045: "kontratın `lower` kancası yok".
- `Module.main` kontrat modülünde anlamsızdır, 0 bırakılır.

**Kurallar — `load_contracts`:**
- **Arama:** tasarım §5'teki sıra.
  - `SearchPaths::from_env`, `ERKIN_HOME` (yoksa `HOME`/`USERPROFILE` + `.erkin`) ve `UNCLE_CONTRACTS_DIR`'ı (yoksa `exe_dir/contracts`) okur.
  - Ad bulunamazsa E0046, aranan yollar listelenir. Yol bulunamazsa da E0046.
- **Zincir:**
  - `extends <kendi adı>` için arama, dosyanın bulunduğu kademenin **bir altından** başlar.
  - Başka bir ad normal sırayla aranır. Bir yol verilmişse tam o dosya kullanılır.
  - `chain` `[kendisi, alttaki, …]` sırasıyla tutulur.
- **`uses`:**
  - Önce bağımlılıklar yüklenir, sonra kontratın kendisi `parse_contract(src, f.host_for(&şimdiye_kadarki_set))` ile okunur.
  - Döngü E0049. Kendi adını kullanmak E0048.
  - Bağımlılıklar `ContractSet`'e girer. `exposed[i]` yalnız config'te listelenen kontratlar için `true` olur; uygulama yalnız bunların kelimelerini görür (`Expander::new(set, true)`). Kontrat okurken `host_for` tüm bağımlılıkları görür (`only_exposed = false`).
- **Kelime tablosu:**
  - Çekirdek kelimesi sahiplenilirse E0043. Çekirdek kelimeleri: `fn let return if else label goto static raw clobbers` ve yerleşik adlar.
  - İki kontrat aynı kelimeyi sahiplenirse E0044, iki kontratın adıyla birlikte.
- **Teşhis yolu:** hata dönerken `(PathBuf, Diagnostic)`'teki yol, teşhisin ait olduğu kontrat dosyasıdır.

- [ ] **Adım 1: Başarısız testleri yaz.** Testler geçici dizinlerde gerçek kontrat dosyaları kurar. `SearchPaths` elle verilir; ortam değişkenine dokunulmaz.

```rust
#[test] fn meta_cagrisi_ir()               // lower { return meta.int(5) } → [PushInt(5), Meta{Int,1}, Return]
#[test] fn bilinmeyen_meta()               // meta.yok() → E0007
#[test] fn meta_arity()                    // meta.int(1, 2) → E0009
#[test] fn arama_sirasi_proje_once()       // aynı ad üç kademede → chain[0] proje dosyası, chain.len()==1 (extends yok)
#[test] fn arama_kullanici_sonra_kurulum() // projede yok → kullanıcıdaki
#[test] fn bulunamadi_yollari_listeler()   // E0046, mesajda üç yol
#[test] fn extends_bir_alt_kademe()        // proje `extends while` + kullanıcı `extends while` + kurulum → chain.len()==3
#[test] fn extends_hedef_yok()             // E0047
#[test] fn kanca_kalitimi()                // proje yalnız lower yazar → parse_hook alttakinden (Some)
#[test] fn base_lower_cagrisi()            // `base.lower(f)` → modülde `base$lower` fonksiyonu ve ona Call
#[test] fn lower_hic_yok()                 // E0045
#[test] fn uses_dongusu()                  // a uses b, b uses a → E0049
#[test] fn kendini_kullanma()              // E0048
#[test] fn cekirdek_kelime_sahiplenilemez() // keywords [if] → E0043
#[test] fn kelime_iki_kontratta()          // E0044, mesajda iki ad
#[test] fn yol_ile_kontrat()               // ContractRef::Path → arama yapılmaz
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula.
- [ ] **Adım 4:** `cargo test` → PASS, sıfır uyarı.
- [ ] **Adım 5: Commit** ("M3 Görev 4: kontrat yükleme, extends zinciri ve kontratın IR'ı").
