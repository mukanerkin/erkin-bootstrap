### Görev 6: uncle entegrasyonu, `while` ve `for` kontratları, uçtan uca testler, dil tanımı

**Tasarım:** §1 (bitiş ölçütü), §5 (görünürlük), §9 (açılan kodda hata notu)

**Dosyalar:**
- `crates/uncle/src/{build,main}.rs`, `crates/uncle/Cargo.toml` (`erkin_meta` bağımlılığı)
- Yeni: `contracts/while.erkin`, `contracts/for.erkin` (depo kökünde; kurulum dizini budur)
- Yeni: `crates/uncle/tests/m3.rs`, `tests/m3/` altında test projeleri
- `docs/spec.md`, `docs/superpowers/plans/m3/00-shared.md` (durum sütunu)

**Dalga 2'den notlar (PM):**
- Yükleyici: `SearchPaths::from_env(project_src, exe_dir)` ortamı okur ve saf `SearchPaths::from_values(..)`'a verir; testler `from_values` ya da alt süreç ortamı (`Command::env`) kullanır.
- `HostFactory` için `Expander::new(deps, false)` döndüren bir fabrika yazılır (adı `ExpanderFactory`, `erkin_meta::expand` içinde). `uses` bununla çalışır.
- Tutamaçlar `(1 << 62) | indeks` biçiminde etiketli. Ad ve etiket argümanları hem tutamaç hem dize sabiti olabilir (`meta.let("i", ...)` geçerli).
- **Düzeltilecek (bu görevde):** `foo.erkin` içinde `contract bar` yazılırsa yükleyici bugün sessizce `bar` adını kullanıyor. Bir ad başvurusuyla bulunan dosyada bildirilen ad, aranan adla aynı olmalı. Değilse yeni teşhis **E0051** `contract_name_mismatch(file, expected, found, span)` verilir. Önce başarısız görülen bir testle (`kontrat_adi_dosya_adiyla_ayni`) eklenir. Yol başvurusunda (`"vendor/x.erkin"`) bu kural uygulanmaz.

**Kurallar:**
- **Ön yüz:** `compile`, `run`, `check` ve `test`'in ortak ön yüzü şu sırayı izler:
  1. config okunur
  2. `SearchPaths::from_env(<root>/src, exe_dir)` kurulur
  3. `load_contracts(..., &mut ExpanderFactory)` çağrılır. `ExpanderFactory`, bağımlılıklar için `Expander` üretir; `uses` böyle çalışır.
  4. `Expander::new(&set, true)` kurulur
  5. `parse_with(src, &mut expander)` çağrılır
  6. katman kuralı uygulanır: kaynak `@katman`'ları **ve** kontratların `layers`'ı birlikte değerlendirilir
  7. `lower` çağrılır
- **Açılan kodda hata notu:** `lower` teşhisinin `span`'i `program.expansions`'taki bir kelime konumuna eşitse mesajın sonuna "(`<kontrat>` kontratının açtığı kodda)" eklenir.
- **`uncle check`:** başarıda tasarım §5'teki biçimle her kontratı ve zincirini basar. Yollar proje köküne görelidir; kök dışındakiler mutlak yazılır.
- **`contracts/while.erkin`:**
  - varsayılan biçimi kullanır, `parse` yazmaz;
  - `lower`, tasarım §4.4.1'deki etiket ve atlama dizisini üretir.
- **`contracts/for.erkin`:**
  - biçim `for i in a..b { }`; `a` dahil, `b` hariç;
  - `b` döngü başında **bir kez** değerlendirilir ve `new_name` ile üretilen bir değişkende tutulur;
  - `meta.declared(i)` doğruysa `let` yerine `assign` kullanır.

**`tests/m3/` projeleri.** Her biri bir uncle projesidir; e2e testleri `UNCLE_CONTRACTS_DIR=<repo>/contracts` ve geçici bir `ERKIN_HOME` ile koşar:

| Proje | Sınar | Beklenen |
|---|---|---|
| `dongu` | `while` ile fib(10), `for i in 0..10` toplamı, iç içe `for`+`while` | çıkış kodları 55 / 45 / 50 (`uncle test` ile) |
| `iki_for` | aynı fonksiyonda iki `for i` döngüsü | 90 |
| `liste_yok` | `contracts = []` iken `while` | E0006 + "contracts" ipucu |
| `genislet` | `src/contracts/while.erkin`: `extends while`; `lower`, formdaki gövdenin **başına** `sayac = sayac + 1` ekleyip `base.lower(form)`'u çağırır | 5 tur dönen döngüden sonra `sayac == 5`; `uncle check` zinciri iki halka gösterir |
| `ustune_yaz` | projede `extends`'siz `while` (gövdeyi bir kez koşan) | `check` zinciri tek halka, sonuç farkı |
| `uses_ile` | proje kontratı `uses [while]` ve kendi `lower`'ında `while` kullanır | doğru çıkış |
| `kotu_kontrat` | `lower` içinde `syscall` · sonsuz döngü · `meta.block_push(meta.int(1), 0)` | E0041 · E0042 · E0050, kontrat dosyasının yoluyla |

**Ek test:** `bayt_ozdes`. Aynı program, `contracts = []` ile ve `contracts = [while, for]` ile (kullanılmadan) derlenir; iki ikili `==` olmalı.

- [ ] **Adım 1:** Testleri ve projeleri yaz, çalıştır, başarısız olduklarını gör.
- [ ] **Adım 2:** Entegrasyonu ve kontratları yaz. Bir test beklenmedik sonuç verirse önce kontratı ya da testi şüpheye al. Derleyici hatası bulursan en küçük düzeltmeyi, önce başarısız olduğunu gördüğün bir birim testiyle yap ve raporunda belirt.
- [ ] **Adım 3:** `cargo test` yeşil, sıfır uyarı. `cargo test -q -- --test-threads=64` en az 5 tur.
- [ ] **Adım 4:** `docs/spec.md`'yi güncelle:
  - kontrat dosyası sözdizimi
  - arama sırası ve ortam değişkenleri
  - `extends`/`base`
  - meta API tablosu
  - E0040–E0050
  - E0022'nin kaldırıldığı
  - ELF düzenindeki değişiklik

  Ardından görev dizinini güncelle.
- [ ] **Adım 5: Elle doğrulama.** Çıktıyı commit mesajına yaz.

```bash
cargo build --release
export UNCLE_CONTRACTS_DIR=$PWD/contracts
./target/release/uncle check tests/m3/genislet
./target/release/uncle run tests/m3/dongu; echo "cikis=$?"
```

- [ ] **Adım 6: Commit** ("M3 tamam: while ve for kontrat oldu").
