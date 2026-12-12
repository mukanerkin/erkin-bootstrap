### Görev 3: `target = vm` bütünleşmesi ve çapraz tarama — Basamak 0 tamam

**Tasarım:** §1 (bitiş ölçütü), §3 · **Sözleşme:** 00-ortak

**Dosyalar:** `crates/erkin_core/src/config.rs` (`target` değerleri), `crates/uncle/src/{build,test,cli,main}.rs`, yeni `crates/uncle/tests/b0.rs`, `tests/b0/<proje>/`, `docs/spec.md`, `docs/superpowers/plans/b0/00-ortak.md` (durum).

**Kurallar:**
- `target = x86_64-linux-elf | vm` (config ve `with -target:`); başka değer bugünkü gibi E0021.
- `run` + `vm`: ön yüz aynı (kancalar, katman, `lower`), sonra `erkin_meta::run::run_program(&module, args, &mut RealIo::new(None, false))`; `Ok(kod)` → uncle o kodla çıkar; `Err(d)` → teşhis doğru dosya yoluyla (`span.file`), çıkış 2. `cache/`'e ikili yazılmaz.
- `compile` + `vm` → E0070.
- `uncle test`: her test iki hedefte (`hedef:` başlığı sınırlamıyorsa). Her hedef beklentiyi tutmalı; rapor hedefi adlandırır (`başarısız (vm): …`). İki hedef farklı sonuç verirse ayrıca `makine kodu ile vm farklı: …`. VM'de `girdi` `RealIo::new(Some(girdi), true)` ile.
- **Çapraz tarama** (`b0.rs`): `tests/e2e`, `tests/m3/*`, `tests/m4/*`, `tests/m42/*`, `tests/m43/*`, `tests/m5/*` altındaki **her** derlenebilen proje ve `tests/*.erkin` programı iki hedefte koşar; çıkış kodu ve stdout aynı olmalı. Stdin isteyen projeler (ör. `cat`) sabit bir girdiyle. `raw` kullananlar **açık bir listede** (dosya yoluyla) ve VM'de E0065 vermeleri ayrıca doğrulanır. Teşhis bekleyen projeler (derlenmeyenler) iki hedefte aynı teşhisi verir. Liste dışı her atlama test hatasıdır.
- **Hatalı örnekler** `tests/b0/`: sınır dışı okuma, sınır dışı yazma, dönen çerçeve adresi, sıfıra bölme, sonsuz özyineleme, çok dosyalı projede başka dosyadaki fonksiyonda hata, `while` kontratı açılımında hata. Her biri `vm`'de doğru kod, **dosya yolu, satır** ve fonksiyon adıyla; makine kodunda çöker (çıkış ≥ 128) — ikisi birlikte doğrulanır.
- `docs/spec.md`: `target = vm`, `run -- args`, test başlıkları, iki hedefte test, VM program kipi (taklit tablosu, bellek kuralı ve bilinen sınır), E0065–E0070, `Function.spans`'ın ikiliye girmediği.

- [ ] **Adım 1:** Testleri yaz, kırmızıyı gör.
- [ ] **Adım 2:** Uygula. Çapraz taramada fark çıkarsa: önce programı/testi şüpheye al; kod üretici ya da VM hatasıysa en küçük düzeltme, önce başarısız birim testiyle, raporda ayrıca (bu tam da basamağın amacı).
- [ ] **Adım 3:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 4: Elle doğrulama:** `uncle run tests/m43/sha256 with -target:vm` üç özeti basar; bir hatalı örneğin VM teşhisi ve makine kodundaki çöküşü commit mesajında.
- [ ] **Adım 5:** `docs/spec.md`, görev dizini durumu.
- [ ] **Adım 6: Commit** ("Basamak 0 tamam: programlar meta-VM'de koşar, iki hedef karşılaştırılır").
