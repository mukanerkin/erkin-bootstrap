### Görev 1: Workspace iskeleti ve `uncle help`

**Dosyalar:**
- Oluştur: `Cargo.toml` (workspace, `members = ["crates/*"]`, `resolver = "2"`)
- Oluştur: `crates/erkin_syntax/{Cargo.toml,src/lib.rs}`
- Oluştur: `crates/erkin_core/{Cargo.toml,src/lib.rs}`
- Oluştur: `crates/erkin_x86_64/{Cargo.toml,src/lib.rs}`
- Oluştur: `crates/uncle/{Cargo.toml,src/main.rs,src/cli.rs}`
- Oluştur: `crates/uncle/tests/cli.rs`
- Oluştur: `.gitignore` (`target/`, `cache/` — her seviyede)
- Oluştur: `README.md` (iki paragraf: ne olduğu, nasıl derlenip çalıştırılacağı)
- Oluştur: `CLAUDE.md` (≤40 satır: dil kuralı, teşhis kuralı, "ölçmeden çalışıyor denmez", `cargo test` ritüeli, belgelerin yeri)

**Arayüzler:**
- Üretir:
  - `uncle::cli::Command` enum: `Help`, `New { name: String }`, `Compile(BuildArgs)`, `Run(BuildArgs)`, `Test { source: PathBuf }`
  - `BuildArgs { source: PathBuf, to: Option<PathBuf>, as_name: Option<String>, with: Vec<(String, String)> }`
  - `pub fn parse_args(args: &[String]) -> Result<Command, String>`
- Komut biçimi tasarım §6'dakiyle aynı: `compile <kaynak> [to <dizin>] [as <ad>] [with -k:v ...]`. `to`, `as` ve `with` herhangi bir sırada gelebilir, her biri en fazla bir kez. `with`'ten sonraki her kelime `-anahtar:değer` biçiminde olmalı.

- [ ] **Adım 1: Başarısız testleri yaz** (`crates/uncle/src/cli.rs` içinde `#[cfg(test)]`)

```rust
#[test] fn compile_dort_bicim() {
    assert_eq!(parse_args(&s(&["compile","x"])), Ok(Command::Compile(BuildArgs{source:"x".into(),to:None,as_name:None,with:vec![]})));
    // "compile x to y as z with -os:linux" → to=Some("y"), as_name=Some("z"), with=[("os","linux")]
    // "compile x as z" → yalnız as_name
}
#[test] fn bilinmeyen_komut_reddedilir() { assert!(parse_args(&s(&["derle","x"])).unwrap_err().contains("derle")); }
#[test] fn with_bicimsiz_deger_reddedilir() { assert!(parse_args(&s(&["compile","x","with","os"])).is_err()); }
#[test] fn bos_arguman_help_dir() { assert_eq!(parse_args(&[]), Ok(Command::Help)); }
```

`crates/uncle/tests/cli.rs`:

```rust
#[test] fn help_cikis_sifir_ve_komutlari_listeler() {
    let o = Command::new(env!("CARGO_BIN_EXE_uncle")).arg("help").output().unwrap();
    assert!(o.status.success());
    let out = String::from_utf8(o.stdout).unwrap();
    for k in ["new","compile","run","test","help"] { assert!(out.contains(k)); }
}
#[test] fn bilinmeyen_komut_cikis_iki() { /* "uncle derle" → status.code()==Some(2), stderr "derle" içerir */ }
```

- [ ] **Adım 2: Çalıştır, başarısız olduğunu gör.** `cargo test -p uncle` → derleme hatası ya da FAIL.
- [ ] **Adım 3: Uygula.**
  - `parse_args` elle yazılır.
  - `main.rs`, `Help` için Türkçe yardım metnini stdout'a basar.
  - Ayrıştırma hatasında `hata: <mesaj>` stderr'e gider, çıkış kodu 2 olur.
  - Diğer komutlar bu görevde `todo!()` değil, `hata: '<komut>' henüz uygulanmadı` + çıkış 2 verir. Sessizlik yasağı.
- [ ] **Adım 4:** `cargo test` → hepsi PASS, `cargo build` sıfır uyarı.
- [ ] **Adım 5: Commit** — `git add -A && git commit` (mesaj: "M0: workspace iskeleti ve uncle help").
