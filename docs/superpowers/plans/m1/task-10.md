### Görev 10: `uncle compile` — boru hattını bağla

**Dosyalar:**
- Oluştur: `crates/uncle/src/build.rs`
- Değiştir: `crates/uncle/src/main.rs`

**Arayüzler:**
- Tüketir: `parse`, `parse_config`, `lower`, `erkin_x86_64::compile`, `BuildArgs`
- Üretir:
  - `pub struct Project { pub root: PathBuf, pub name: String }`
  - `pub fn resolve_project(source: &Path) -> Result<Project, Diagnostic>`. `canonicalize` yapar; ad = son yol bileşeni.
  - `pub fn build_file(entry: &Path, config: &Path) -> Result<Vec<u8>, (PathBuf, Diagnostic)>`. Teşhisle birlikte, teşhisin ait olduğu dosyanın yolunu döndürür.
  - `pub fn compile(args: &BuildArgs) -> Result<PathBuf, ()>`. Teşhisi kendisi stderr'e basar.
- Kurallar:
  - Giriş `<root>/src/<name>.erkin`. Yoksa `E0031`.
  - Çıktı `to` ya da `<root>/target/`, ad `as` ya da `<name>`. Linux'ta uzantı yok, izin 0755.
  - `with` anahtarları M1'de: `-layer:X` config'i ezer. Başka herhangi bir anahtar `E0021` verir.
  - **Çıktı yalnız başarıda yazılır.** Önce geçici `.<ad>.tmp` dosyasına yazılır, sonra `rename` edilir.
  - Teşhiste yol, kullanıcının verdiği köke göreli basılır.

- [ ] **Adım 1: Testleri yaz** (`crates/uncle/tests/cli.rs`). İnceleme Odağı 4–5 bunlardır.

```rust
#[test] fn new_sonra_compile_sonra_calistir()  // uncle new p; uncle compile p → p/target/p var, çalışınca stdout "merhaba, dünya\n"
#[test] fn nokta_ile_derleme()                  // current_dir(p) ile "compile ." → p/target/p
#[test] fn sonda_egik_cizgi()                   // "compile p/" → ad "p"
#[test] fn to_ve_as()                           // "compile p to <tmp>/out as z" → <tmp>/out/z
#[test] fn hatali_kaynakta_cikti_yok()          // src'ye kapanmamış dize yaz → çıkış 2, stderr "E0002" ve ":satır:sütun", target/p yok
#[test] fn hatali_kaynak_eski_ciktiyi_ezmez()   // önce başarılı derle, sonra boz, tekrar derle → eski dosya baytları aynı
#[test] fn with_layer_ezer()                    // kaynakta @sys, config metal → E0011; "with -layer:sys" ile başarılı
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: uncle compile").
