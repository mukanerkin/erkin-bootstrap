### Görev 4: Kitap heap projeleri ve dil tanımı — Basamak 2 tamam

**Tasarım:** §7 · **Sözleşme:** 00-ortak

**Projeler:** C `vektor`, kelime sayacı (Python `kelime-sayaci` ya da Zig `kelimeler`), Rust `log-analiz` (envanterde başvuru yolları). `tests/kitap/<kitap>_<proje>/`, `profile = web`, iki hedefte başvuru çıktısıyla bayt bayt aynı (B1 düzeni, `KAYNAK.md`).

**Ek:** Görev 3'ün kapları gerçek `mem` ile (sahte değil) sınanır; `kaplar_bellek_modelsiz` testi; `docs/spec.md`: profiller (dosya, arama, birleşme, `forbid`/`provides`, E0074–E0075), `libs`, `before_returns`, bellek modelleri ve kaplar (erkin-contracts'a işaretle), görev dizini durumu. erkin-contracts README güncel.

- [ ] Başvuru çıktılarını dondur → kırmızı → portlar → yeşil; `cargo test` yeşil, sıfır uyarı, 5 stres turu; `profile = none` ikilileri aynı.
- [ ] **Commit** ("Basamak 2 tamam: bellek ve veri yapıları, profiller"), iki depoda gerekiyorsa.
