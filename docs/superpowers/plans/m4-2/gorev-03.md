### Görev 3: Takımı geçirmek, ölçüm, dil tanımı

**Kim:** Görev 1'in oturumu (kontratın bağlamı onda). PM, dalga 1'in birleşik dalını bu oturuma verir.

**Tüketir:** Görev 1'in kontratı, Görev 2'nin takımı (aynı dalda).

**Kurallar:**
- Görev 2'nin düşen her testi için önce **kimin yanlış olduğuna** karar ver: kontrat mı, test mi? Ölçüt 00-ortak'taki sözleşmedir. Testi değiştirmek gerekirse gerekçesini raporda tek tek yaz (sözleşmeye aykırı beklenti, hesap hatası …). Sözleşmenin kendisi belirsiz ya da yanlış görünürse dur ve PM'e sor.
- Kontratta düzeltme yaparken TDD: düşen test zaten kırmızı kanıttır.
- **Ölçüm:** takımdaki en büyük programda `types` kancasının adım sayısı ve debug/release süresi. Debug'da tüm `m42` testlerinin toplam süresi.
- **`docs/spec.md`:** "Kurulumla gelen kontratlar" bölümüne `types`: tür listesi, örtük dönüşüm kuralları, çeviri tablosu, literal kuralı, yerleşiklerin türleri, katman tablosu, teşhis sınıfları. Görev dizinini güncelle.

- [ ] **Adım 1:** Birleşik dalda `cargo test` koştur; düşenleri listele.
- [ ] **Adım 2:** Her birini çöz (kontrat ya da gerekçeli test düzeltmesi).
- [ ] **Adım 3:** `cargo test` yeşil, sıfır uyarı; `cargo test -q -- --test-threads=64` en az 5 tur.
- [ ] **Adım 4:** Ölçümleri yap, `docs/spec.md`'yi güncelle.
- [ ] **Adım 5: Elle doğrulama:** `@sys` katmanında, `fn main() -> u64`, `u32` döndürme ve işaretli bölme içeren bir programı `uncle run` ile koştur; çıktıyı commit mesajına yaz.
- [ ] **Adım 6: Commit** ("M4-2 tamam: types kontratı tamsayı türleriyle çalışıyor").
