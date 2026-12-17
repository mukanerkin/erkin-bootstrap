### Görev 3: Yeniden yazım ve dil tanımı — Basamak 1.5 tamam

**Tasarım:** §5 · **Sözleşme:** 00-ortak

**Dosyalar:** `tests/kitap/{zig_chip8,ada_hesap,c_sayac}/src/*`, `lib/{text,args}.erkin` (+ `lib/README.md`: `enum`/`types` sırası notu), yeni `docs/superpowers/specs/b15-before-after.md`, `docs/spec.md`, `docs/superpowers/plans/b15/00-shared.md` (durum).

**Kurallar:**
- Yeniden yazımda **davranış değişmez**: kitap koşucusunun bütün örnekleri, kitap projelerinin `uncle test`'leri ve `lib` testleri iki hedefte değişmeden geçer. Önce mevcut testlerin yeşil olduğunu kaydet, sonra yeniden yaz.
- Kullanılacaklar: karakter sabiti (sayı yerine), `const` (sabit döndüren fonksiyonlar yerine), çok satırlı liste (font tablosu, ROM), `match` (CHIP-8 opcode dağıtımı, `ada_hesap` işleçleri), `enum` (durumlar/işleç türleri), `break`/`continue` (bayrak değişkenleri yerine). Uymayan yere zorla sokulmaz.
- `b15-before-after.md`: her özellik için en az bir gerçek parça, önce/sonra yan yana; satır sayısı farkı (proje başına `wc -l` önce/sonra).
- `docs/spec.md`: karakter sabiti, çok satırlı liste, `const`, `break`/`continue` (çekirdek okur, `while`/`for` anlamlandırır), `match`, `enum` (sıra notu), E0071–E0073, `bind_jumps`, düğüm türleri 31/32.

- [x] **Adım 1:** Mevcut testlerin yeşilini kaydet.
- [x] **Adım 2:** Yeniden yaz; her adımda testler iki hedefte yeşil.
- [x] **Adım 3:** `cargo test` yeşil, sıfır uyarı, 5 stres turu; yeni özellik kullanmayan eski projelerin ikilileri bayt bayt aynı.
- [x] **Adım 4:** Önce/sonra belgesi, `docs/spec.md`, görev dizini.
- [x] **Adım 5: Elle doğrulama:** `uncle run tests/kitap/zig_chip8` iki hedefte, çıktı başvuruyla aynı; commit mesajında.
- [x] **Adım 6: Commit** ("Basamak 1.5 tamam: yazım kolaylıkları").
