### Görev 4: Lexer

**Dosyalar:**
- Oluştur: `crates/erkin_syntax/src/lexer.rs`

**Arayüzler:**
- Üretir:
  - `#[derive(Debug, Clone, PartialEq)] pub enum Tok { Ident(String), Int(u64), Str(Vec<u8>), At, LParen, RParen, LBrace, RBrace, Comma, Eq, Newline, Other(char), Eof }`
  - `pub struct Token { pub tok: Tok, pub span: Span }`
  - `pub fn lex(src: &str) -> Result<Vec<Token>, Diagnostic>`
- `Other(char)`: operatör karakterleri gibi M1'in tanımadığı noktalama. Lexer bunları reddetmez; parser `E0006` ile adıyla reddeder. Böylece M2'de lexer değişmeden operatör eklenir.
- Kurallar:
  - Ardışık `Newline`'lar teke indirilir.
  - `//` satır sonuna kadar atlanır.
  - Tanımlayıcı `[A-Za-z_][A-Za-z0-9_]*`. ASCII dışı tanımlayıcı karakteri `E0001` verir.
  - Dize içeriği UTF-8 baytlarıdır.

- [ ] **Adım 1: Testleri yaz.** İnceleme Odağı 1–3 bunlardır.

```rust
#[test] fn utf8_dize_bayt_uzunlugu() { assert_eq!(str_of(r#""merhaba, dünya\n""#).len(), 16); }
#[test] fn kacislar() { assert_eq!(str_of(r#""a\n\t\\\"\0""#), b"a\n\t\\\"\0".to_vec()); }
#[test] fn bilinmeyen_kacis() { assert_eq!(lex(r#""\q""#).unwrap_err().code, "E0003"); }
#[test] fn kapanmamis_dize_konumlu() { let e = lex("\n  \"abc").unwrap_err(); assert_eq!((e.code, e.span), ("E0002", Some(Span{line:2,col:3}))); }
#[test] fn sayilar() { /* "42 0x2A 0b101010 0xFFFFFFFFFFFFFFFF" → 42,42,42,u64::MAX */ }
#[test] fn tasan_sayi() { assert_eq!(lex("18446744073709551616").unwrap_err().code, "E0004"); }
#[test] fn yorum_ve_satir_sonu() { /* "a // x\n\n\nb" → Ident(a), Newline, Ident(b), Eof */ }
#[test] fn operator_other_olur() { /* "a + b" içinde Tok::Other('+') */ }
```

- [ ] **Adım 2:** FAIL. **Adım 3:** Uygula. **Adım 4:** PASS.
- [ ] **Adım 5: Commit** ("M1: lexer").
