### Görev 2: Meta API eklemeleri, adım sınırı, kontrat alanları

**Tasarım:** §5

**Dosyalar:** `crates/erkin_core/src/ir.rs`, `crates/erkin_meta/src/{vm,host,contract,expand,load}.rs`, `crates/erkin_syntax/src/diag.rs` (yalnız bir kurucu)

**Tüketir:** M3'ün mevcut AST'i. **Görev 1'in AST eklemelerine dokunmaz**; paralel yazılıyor.

**Üretir:** `00-shared.md`'deki `MetaFn` eklemeleri, `PROGRAM_STEP_LIMIT`, `Vm::call_limited`, `LoadedContract.lower_hook: Option<FuncId>`, `LoadedContract.program_hook: Option<FuncId>`.

**Kurallar:**
- **`MetaFn`:** 19 yeni değişken, `from_name` adları ve `arity` değerleri 00-ortak'taki tablodan.
- **`call_limited`:** adım sayacı limitle karşılaştırılır; aşılırsa E0042 (mevcut kurucu). `call` = `call_limited(.., STEP_LIMIT)`.
- **`LoadedContract`:**
  - `lower_hook` `Option` olur. Yükleyici bugün `lower` yoksa E0045 veriyor; bu davranış Görev 3'e kadar **aynen** kalır, yalnız alan `Some(..)` ile doldurulur.
  - `program_hook` eklenir; yükleyici şimdilik hep `None` yazar (Görev 3 doldurur).
  - Genişletici `lower_hook == None` olan kontratın kelimesi deyim olarak kullanılırsa E0045 verir: "`<kontrat>` kontratının `lower` kancası yok; bu kelime deyim olarak kullanılamaz". Konum kelimenin konumu.
- **`Host` (genişletme modu):**
  - `Item::Map(HashMap<MapKey, u64>)` eklenir. `map()` boş tablo; `map_set(m, k, v)` 0 döner; `map_get(m, k)` yoksa 0; `map_has` 1/0.
  - Anahtar `MapKey::Int(u64)` ya da `MapKey::Text(String)`: `Name`/`Label` tutamacı → `Text` (metni), öbür tutamaçlar → E0050, tutamaç olmayan her sayı → `Int`. Dize sabitleri de tutamaç olmayan sayılar (adresler) olduğundan **metin olarak yorumlanmaz**; dizeyle metin anahtarı isteyen kontrat önce `meta.name("ad")` ile ad tutamacı kurar. Program kancasında `name`, `call`, `let` … düğümleri de adlarıyla `Text` anahtar olur (Görev 4).
  - `load(w, adr)` → `Expr::Call { name: "load<w>" }`; `store(w, adr, v)` → `Stmt::Expr(Call "store<w>")`. `w` ∈ {8,16,32,64}, değilse E0045.
  - Yalnız program kancasına ait fonksiyonlar (`is`, `child_count`, `child`, `int_value`, `name_eq`, `op_eq`, `type_of`, `set_type`, `replace`, `layer`) genişletme modunda E0045 verir: yeni kurucu `meta_program_only(contract, fn, span)`: "`meta.<fn>` yalnız `program` kancasında kullanılabilir".
  - `parse_type`, `let_buf`, `static_buf` bu görevde E0045 ile "henüz uygulanmadı" der; Görev 4 değiştirir. Bunu kodda `// Görev 4` yorumuyla işaretle.

- [ ] **Adım 1: Başarısız testleri yaz**

```rust
// ir.rs
#[test] fn yeni_metafn_adlari()        // from_name("child_count") == Some(ChildCount), arity 1; "map_set" arity 3; "layer" arity 0
// vm.rs
#[test] fn call_limited_siniri()       // sonsuz döngü, limit 1000 → E0042, hızlı
#[test] fn call_varsayilan_sinir()     // call ile STEP_LIMIT geçerli (mevcut adim_siniri testi korunur)
// host.rs
#[test] fn map_temel()                 // set/get/has; olmayan anahtar 0
#[test] fn map_ad_anahtari()           // iki ayrı name("x") tutamacı aynı anahtar
#[test] fn map_yanlis_anahtar()        // block tutamacı anahtar → E0050
#[test] fn load_store_kurucu()         // load(32, a) → Call "load32"; store(8, a, v) → Stmt::Expr(Call "store8"); load(12, a) → E0045
#[test] fn program_fonksiyonu_genislemede_yasak() // is(..) → E0045, mesaj "program"
// expand.rs
#[test] fn lower_yoksa_deyim_e0045()   // elle kurulmuş, lower_hook None olan kontrat → E0045
```

- [ ] **Adım 2:** Testleri çalıştır, başarısız olduklarını gör.
- [ ] **Adım 3:** Uygula.
- [ ] **Adım 4:** `cargo test` → PASS, sıfır uyarı.
- [ ] **Adım 5: Commit** ("M4 Görev 2: meta API eklemeleri ve program kancası adım sınırı").
