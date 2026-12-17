### Görev 11: `uncle run`

**Dosyalar:**
- Değiştir: `crates/uncle/src/build.rs`, `crates/uncle/src/main.rs`

**Arayüzler:**
- Üretir: `pub fn run(args: &BuildArgs) -> i32`. Dönen değer, çalıştırılan programın çıkış kodudur.
- Kurallar:
  - Tasarım §6'ya göre derleme çıktısı `<root>/cache/<ad>`'a gider. `to` verilirse `E0021` ("run çıktı dizini almaz").
  - Program stdin/stdout/stderr devralınarak çalıştırılır.
  - uncle'ın çıkış kodu, programın çıkış kodudur. Program sinyalle ölürse `128 + sinyal`.
  - Derleme teşhisinde 2 döner ve program çalıştırılmaz.

- [ ] **Adım 1: Testleri yaz.**

```rust
#[test] fn run_stdout_ve_cikis()     // uncle run p → stdout "merhaba, dünya\n", çıkış 0, p/cache/p var, p/target yok
#[test] fn run_cikis_kodunu_tasir()  // main return 7 → uncle çıkışı 7
#[test] fn run_hatada_calistirmaz()  // bozuk kaynak → çıkış 2, stdout boş
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: uncle run").
