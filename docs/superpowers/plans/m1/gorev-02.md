### Görev 2: Konum, teşhis kataloğu ve config

**Dosyalar:**
- Oluştur: `crates/erkin_syntax/src/span.rs`, `crates/erkin_syntax/src/diag.rs`
- Oluştur: `crates/erkin_core/src/config.rs`

**Arayüzler:**
- Üretir (`erkin_syntax::span`):
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub struct Span { pub line: u32, pub col: u32 }`
  - Satır ve sütun 1 tabanlıdır. Sütun **karakter** sayar, bayt değil.
- Üretir (`erkin_syntax::diag`):
  - `pub struct Diagnostic { pub code: &'static str, pub message: String, pub span: Option<Span> }`
  - `impl Diagnostic { pub fn render(&self, path: &str) -> String }`
  - Katalog = bu modüldeki `pub fn` kurucular. Her biri tek bir kod döndürür. Bu planın kullandığı kodlar şunlar; sonraki görevler yalnız bunları çağırır, yenisini eklerse buraya ekler:

| Kod | Kurucu | Mesaj (Türkçe, öz) |
|---|---|---|
| E0001 | `unexpected_char(c, span)` | beklenmeyen karakter `c` |
| E0002 | `unterminated_string(span)` | kapanmamış dize |
| E0003 | `unknown_escape(c, span)` | bilinmeyen kaçış `\c` |
| E0004 | `number_overflow(text, span)` | sayı 64 bite sığmıyor |
| E0005 | `expected(what, found, span)` | `what` bekleniyordu, `found` bulundu |
| E0006 | `not_in_core_yet(word, span)` | `word` çekirdekte yok; bir kontrat gerektirir |
| E0007 | `unknown_name(name, span)` | tanımsız ad |
| E0008 | `duplicate_name(name, span)` | ad zaten tanımlı |
| E0009 | `arity(name, expected, found, span)` | argüman sayısı uymuyor |
| E0010 | `missing_main()` | `main` fonksiyonu yok |
| E0011 | `layer_too_low(config, found, span)` | config katmanı kaynaktakinden düşük |
| E0012 | `unknown_layer(name, span)` | tanınmayan katman |
| E0013 | `len_needs_string(span)` | `len` yalnız dize sabiti alır |
| E0014 | `too_many_syscall_args(n, span)` | syscall en fazla 6 argüman alır |
| E0020 | `config_unknown_key(key, span)` | bilinmeyen config anahtarı |
| E0021 | `config_bad_value(key, value, span)` | geçersiz değer |
| E0022 | `contracts_not_yet(span)` | kontrat motoru M3'te gelecek; `contracts` boş olmalı |
| E0030 | `io(path, err)` | dosya okunamadı/yazılamadı |
| E0031 | `project_entry_missing(path)` | giriş dosyası yok |

- Üretir (`erkin_core::config`):
  - `#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)] pub enum Layer { Metal, Sys, App, Script }`. Sıra tasarım §4.5.1'deki gibi.
  - `impl Layer { pub fn parse(s: &str) -> Option<Layer> }`
  - `pub struct Config { pub layer: Layer, pub target: String, pub profile: String, pub contracts: Vec<String> }`
  - Varsayılanlar: `Metal`, `"x86_64-linux-elf"`, `"none"`, boş.
  - `pub fn parse_config(text: &str) -> Result<Config, Diagnostic>`

- [ ] **Adım 1: Başarısız testleri yaz.**

```rust
// diag.rs
#[test] fn render_konumlu() {
    let d = unknown_name("x", Span{line:3,col:7});
    assert_eq!(d.render("src/a.erkin"), "hata[E0007]: tanımsız ad: `x`\n  --> src/a.erkin:3:7\n");
}
// config.rs
#[test] fn tam_config() {
    let c = parse_config("layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n// yorum\n").unwrap();
    assert_eq!(c.layer, Layer::Sys);
}
#[test] fn bos_config_varsayilanlar() { assert_eq!(parse_config("").unwrap().layer, Layer::Metal); }
#[test] fn bilinmeyen_anahtar() { assert_eq!(parse_config("arch = x").unwrap_err().code, "E0020"); }
#[test] fn hedef_yalniz_x86_64_linux_elf() { assert_eq!(parse_config("target = arm64").unwrap_err().code, "E0021"); }
#[test] fn profil_yalniz_none() { assert_eq!(parse_config("profile = rocket").unwrap_err().code, "E0021"); }
#[test] fn kontrat_listesi_bos_olmali() { assert_eq!(parse_config("contracts = [while]").unwrap_err().code, "E0022"); }
#[test] fn katman_sirasi() { assert!(Layer::Metal < Layer::Sys && Layer::App < Layer::Script); }
```

- [ ] **Adım 2:** `cargo test -p erkin_syntax -p erkin_core` → FAIL.
- [ ] **Adım 3: Uygula.**
  - Config dilbilgisi satır tabanlıdır: `anahtar = değer`, `anahtar = [a, b]`, `//` yorumu, boş satır.
  - Bu ayrıştırıcı lexer'dan bağımsız, küçük ve elle yazılır. Config M3'te tam Erkin olunca lexer'a taşınır.
- [ ] **Adım 4:** testler PASS.
- [ ] **Adım 5: Commit** ("M0: teşhis kataloğu ve config").
