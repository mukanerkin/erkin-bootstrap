### Görev 3: Takımı geçirmek, ölçüm, dil tanımı — M4 tamam

**Kim:** Görev 1'in oturumu. PM yönlendirir; oturum Görev 2'nin dalını kendi dalına birleştirir.

**Kurallar:**
- M4-2 Görev 3'teki gibi: düşen her test için kontrat mı test mi yanlış, sözleşmeye göre karar ver; test değişikliklerini tek tek gerekçelendir; sözleşme belirsizse dur ve PM'e sor.
- **SHA-256 özel kuralı:** `sha256` testi düşerse önce Erkin programının kendisini şüpheye al (FIPS 180-4 ile karşılaştır); kontrat hatası olduğu kanıtlanmadan kontratı değiştirme.
- **Ölçüm:** `sha256` programında kancanın adım sayısı; `uncle check sha256` debug/release süresi; tüm `m43` takımının debug süresi.
- **`docs/spec.md`:** `types` bölümüne yapılar (sözdizimi, yerleşim), diziler, işaretçiler, erişim, türlü `static`, değersiz `let`, katman kuralları, yeni teşhisler; meta API tablosuna `peek_symbol`/`skip_newlines`; "M4-2'de yok" notlarını kaldır. `docs/superpowers/specs/m4-turler.md`'de §1 maddelerinin karşılandığını gösteren kısa bir "Durum" notu ve M4 görev dizinleri.

- [ ] **Adım 1:** Birleşik dalda `cargo test`; düşenleri listele.
- [ ] **Adım 2:** Çöz.
- [ ] **Adım 3:** `cargo test` yeşil, sıfır uyarı; `cargo test -q -- --test-threads=64` en az 5 tur.
- [ ] **Adım 4:** Ölç, belgeleri güncelle.
- [ ] **Adım 5: Elle doğrulama:** `uncle run tests/m43/sha256` çıktısını (özet satırı) commit mesajına yaz.
- [ ] **Adım 6: Commit** ("M4 tamam: SHA-256 türlü Erkin ile doğru özeti veriyor").
