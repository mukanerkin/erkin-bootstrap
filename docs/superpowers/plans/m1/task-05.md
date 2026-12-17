### Task 5: AST and parser

**Files:**
- Create: `crates/erkin_syntax/src/ast.rs`, `crates/erkin_syntax/src/parser.rs`

**Interfaces:**
- Consumes: `lex`, `Token`, `Tok`, `diag::*`
- Produces (`ast.rs`):

```rust
pub struct Program { pub layers: Vec<(String, Span)>, pub functions: Vec<FnDef> }
pub struct FnDef { pub name: String, pub params: Vec<String>, pub body: Vec<Stmt>, pub span: Span }
pub enum Stmt {
    Let { name: String, value: Expr, span: Span },
    Assign { name: String, value: Expr, span: Span },
    Return { value: Expr, span: Span },
    Expr(Expr),
}
pub enum Expr {
    Int(u64, Span),
    Str(Vec<u8>, Span),
    Name(String, Span),
    Call { name: String, args: Vec<Expr>, span: Span },
}
```

- Produces: `pub fn parse(src: &str) -> Result<Program, Diagnostic>` (it calls lex itself)
- Rules:
  - Only `@name` and `fn` may appear at the top level. Any other word gives `E0006`. Example: `while`, `if`, `struct` → "not in the core; it needs a contract".
  - Inside a body, statements end with `Newline` or `}`.
  - `let`, `return` and `fn` are M1's only keywords.
  - If `Other(c)` appears inside an expression, `E0006` is given, showing `c` as the word.

- [ ] **Step 1: Write the tests.**

```rust
#[test] fn hello_world_parses()              // the design §5 program → 1 fn, 3 statements, layers=[("metal",..)]
#[test] fn function_with_params()            // "fn f(a, b) { return a }"
#[test] fn missing_close_with_location()     // "fn main() {\n  return 0\n" → E0005, span line 3
#[test] fn while_needs_contract()            // "fn main() {\n while x { }\n}" → E0006, message contains "while"
#[test] fn operator_needs_contract()         // "fn main() { return 1 + 2 }" → E0006
#[test] fn top_level_expression_rejected()   // "let x = 1" at the top level → E0006
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement (recursive descent). **Step 4:** PASS.
- [ ] **Step 5: Commit** ("M1: AST and parser").
