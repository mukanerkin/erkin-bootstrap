### Görev 5: Uçtan uca ve dil tanımı — M5 tamam

**Tasarım:** §1 (bitiş ölçütü)

**Dosyalar:** yeni `crates/uncle/tests/m5.rs`, `tests/m5/<proje>/`; `docs/spec.md`; `docs/superpowers/plans/m5/00-shared.md` (durum sütunu).

**Projeler:**

| Proje | Sınar | Beklenen |
|---|---|---|
| `uc_dosya` | `use`, `pub`, iki dosyada aynı adlı özel `fn` ve `static`, `@metal` + `@sys` dosyaları, `pub struct` başka dosyada kullanılır | doğru çıkış |
| `sha256_bolunmus` | M4'teki `tests/m43/sha256` üç dosyaya: `ozet.erkin` (`@sys`, SHA çekirdeği, `pub static K: [u32; 64] = [...]` ilk değerli), `onaltilik.erkin` (yazım), giriş (`main`) | aynı üç özet satırı, çıkış 0 |
| `gorunurluk` | E0056–E0063'ün her biri ayrı kaynakla | kod, **dosya yolu**, konum |
| `test_use` | `tests/ozet_test.erkin` `use ozet` ile `pub` fonksiyonları sınar | `uncle test` geçer |
| `tip_katman` | `@sys` dosyasında türsüz parametre teşhis, aynı projedeki `@metal` dosyasında kabul | teşhis doğru dosyada |

**Ek:** M1–M4'ün bütün e2e testleri değişmeden geçer (bayt özdeşliği).

**Dalga 2'den gelen ek iş (00-ortak dalga 2 notu):**
- **Yapılar için `use` denetimi:** `use` edilmemiş dosyanın `pub struct`'ına başvuru teşhis olmalı (E0045, ipucu "`use <dosya>` ekle"). `types` dosyalar arası `use` ilişkisini bilmiyor; gereken en küçük meta API'yi (ör. `uses_file(i, j)` → 0/1, yalnız program kancasında) öner, ana oturumun onayıyla ekle, önce başarısız testle.
- `docs/spec.md`'ye beş (+ eklenirse altıncı) meta API'yi, bildirim adlarının yeniden adlandırılmadığını ve `v3`/`L3` biçimli özel adların bilinen sınırını yaz.

- [ ] **Adım 1:** Testleri yaz, kırmızıyı gör (Görev 3–4 dalda değilse) ya da doğrudan koştur.
- [ ] **Adım 2:** Düşenleri çöz: önce test/programı şüpheye al; derleyici hatasıysa en küçük düzeltme, önce başarısız birim testiyle, raporda ayrıca.
- [ ] **Adım 3:** `cargo test` yeşil, sıfır uyarı, 5 stres turu.
- [ ] **Adım 4:** `docs/spec.md`: proje düzeni (`src/*.erkin`, modül = dosya adı), `use`/`pub`/görünürlük/özel adlar, dosya başına katman, `uncle test` ve `use`, ilk değerli static (çekirdek ve türlü), ELF veri segmenti, `layer_of`, E0055–E0064. Görev dizinini güncelle.
- [ ] **Adım 5: Elle doğrulama:** `uncle run tests/m5/sha256_bolunmus` çıktısı commit mesajında.
- [ ] **Adım 6: Commit** ("M5 tamam: çok dosyalı projeler ve ilk değerli static").
