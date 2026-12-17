### Görev 5: uncle entegrasyonu, uçtan uca testler, dil tanımı

**Tasarım:** §5, §8, §9 (M4-1 ölçütü)

**Dosyalar:** `crates/uncle/src/build.rs`, yeni `crates/uncle/tests/m4.rs`, yeni `tests/m4/` projeleri, `docs/spec.md`, `docs/superpowers/plans/m4/00-shared.md` (durum sütunu)

**Kurallar — ön yüz:** M3 sırasına bir adım eklenir:
1. config → 2. arama yolları → 3. `load_contracts` → 4. `Expander` → 5. `parse_with`
6. **`run_program_hooks(&set, prog, katman)`**: katman, dosyanın `@katman` satırı varsa o, yoksa config'teki (0 `@metal` … 3 `@script`)
7. katman kuralı → 8. `lower`

`lower` teşhisinin konumu `expansions`'taki bir kelimeye eşitse M3'teki "(`<kontrat>` kontratının açtığı kodda)" notu eklenir (decl'ler de `expansions`'ta).

**`tests/m4/` projeleri** (M3'teki gibi `UNCLE_CONTRACTS_DIR` ve geçici `ERKIN_HOME` ile koşar):

| Proje | Sınar | Beklenen |
|---|---|---|
| `bolme` | proje kontratı `src/contracts/div.erkin`: `program` kancası `/` → `udiv`, `%` → `urem`; kanca gezinmede `let t[16]` ve `map` kullanır. `main`: `100 / 7 + 100 % 7` | çıkış 16 |
| `sabit` | proje kontratı `sabit`: üst seviye `sabit X = 42` (parse kancası), program kancası decl'i siler ve `X` adlarını `int(42)` yapar; `main` `X` döndürür | çıkış 42 |
| `katman` | program kancası `katman()` çağrısını `int(meta.layer())` yapar; dosya `@sys` | çıkış 1 |
| `tampon` | kontratsız: `let b[32]`, döngüsüz doldur/oku, bir fonksiyon iki kez çağrılır ve tamponun her girişte sıfır olduğu görülür | beklenen toplam |
| `isaretsiz` | `contracts = []` iken ayrı kaynaklar: `let x: u32 = 1` · `a / b` · `h.f` · kontratı program kancasız `sabit` bildirimi | E0052 · E0006 · E0053 · E0054, ipuçları ve konumlarla |
| `kotu_program` | program kancasında sonsuz döngü · `meta.replace` ile ifade yerine deyim · genişletmede `meta.is` | E0042 · E0050 · E0045 |

**Ek test `bayt_ozdes_m4`:** aynı program `contracts = []` ve hiçbir şeyi değiştirmeyen bir program kancalı kontratla derlenir; ikililer `==`.

- [ ] **Adım 1:** Testleri ve projeleri yaz, çalıştır, başarısız olduklarını gör.
- [ ] **Adım 2:** Entegrasyonu yaz. Beklenmedik sonuçta önce kontratı ya da testi şüpheye al. Derleyici hatası bulursan en küçük düzeltmeyi, önce başarısız gördüğün bir birim testiyle yap ve raporda belirt.
- [ ] **Adım 3:** `cargo test` yeşil, sıfır uyarı; `cargo test -q -- --test-threads=64` en az 5 tur.
- [ ] **Adım 4:** `docs/spec.md`'yi güncelle: yeni sözdizimi (tür işaretleri, `->`, `.`, `[]`, `as`, `/ %`, `let ad[N]`, üst seviye bildirimler) ve "çekirdek okur, kontrat anlamlandırır" kuralı; `program` kancası; düğüm ağacı tablosu ve yeni meta fonksiyonları; E0052–E0054, E0006/E0036 metin değişiklikleri. Görev dizinini güncelle.
- [ ] **Adım 5: Elle doğrulama.** Çıktıyı commit mesajına yaz.

```bash
cargo build --release
export UNCLE_CONTRACTS_DIR=$PWD/contracts
./target/release/uncle run tests/m4/bolme; echo "cikis=$?"
./target/release/uncle run tests/m4/sabit; echo "cikis=$?"
```

- [ ] **Adım 6: Commit** ("M4-1 tamam: çekirdek tür işaretlerini okur, program kancası çalışır").
