### Task 4: Lexer

**Files:**
- Create: `crates/erkin_syntax/src/lexer.rs`

**Interfaces:**
- Produces:
  - `#[derive(Debug, Clone, PartialEq)] pub enum Tok { Ident(String), Int(u64), Str(Vec<u8>), At, LParen, RParen, LBrace, RBrace, Comma, Eq, Newline, Other(char), Eof }`
  - `pub struct Token { pub tok: Tok, pub span: Span }`
  - `pub fn lex(src: &str) -> Result<Vec<Token>, Diagnostic>`
- `Other(char)`: punctuation M1 does not recognise, such as operator characters. The lexer does not reject these; the parser rejects them by name with `E0006`. This way M2 can add operators without changing the lexer.
- Rules:
  - Consecutive `Newline`s collapse into one.
  - `//` skips to the end of the line.
  - Identifier: `[A-Za-z_][A-Za-z0-9_]*`. A non-ASCII identifier character gives `E0001`.
  - String contents are UTF-8 bytes.

- [ ] **Step 1: Write the tests.** These are Review Focus items 1–3.

```rust
#[test] fn utf8_string_byte_length() { assert_eq!(str_of(r#""hello, wörld\n""#).len(), 14); }
#[test] fn escapes() { assert_eq!(str_of(r#""a\n\t\\\"\0""#), b"a\n\t\\\"\0".to_vec()); }
#[test] fn unknown_escape() { assert_eq!(lex(r#""\q""#).unwrap_err().code, "E0003"); }
#[test] fn unterminated_string_with_location() { let e = lex("\n  \"abc").unwrap_err(); assert_eq!((e.code, e.span), ("E0002", Some(Span{line:2,col:3}))); }
#[test] fn numbers() { /* "42 0x2A 0b101010 0xFFFFFFFFFFFFFFFF" → 42,42,42,u64::MAX */ }
#[test] fn overflowing_number() { assert_eq!(lex("18446744073709551616").unwrap_err().code, "E0004"); }
#[test] fn comment_and_newline() { /* "a // x\n\n\nb" → Ident(a), Newline, Ident(b), Eof */ }
#[test] fn operator_becomes_other() { /* in "a + b", Tok::Other('+') */ }
```

(Translation note: the original test used a Turkish greeting with one two-byte letter, 16 bytes in total. The example above keeps the point of the test, that the length counts UTF-8 bytes: `"hello, wörld\n"` is 12 ASCII bytes + 2 bytes for `ö` = 14.)

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5: Commit** ("M1: lexer").
