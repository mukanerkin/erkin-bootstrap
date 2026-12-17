### Task 1: Lexer operators, AST and parser

**Files:** `crates/erkin_syntax/src/{lexer,ast,parser,diag}.rs`

**Interfaces:**
- Modify (`lexer.rs`):
  - Three variants are added to `Tok`: `LBracket`, `RBracket`, `Op(&'static str)`.
  - `Op` carries these symbols, longest match first: `== != <= >= << >> + - * & | ^ ~ < >`.
  - `=` stays `Tok::Eq`.
  - `/ % !` stay `Other(char)`.
- Modify (`ast.rs`). The existing variants stay as they are:

```rust
pub struct Program { pub layers: Vec<(String, Span)>, pub statics: Vec<StaticDef>, pub functions: Vec<FnDef> }
pub struct StaticDef { pub name: String, pub size: u64, pub span: Span }
pub enum UnOp { Neg, Not }                       // -x, ~x
pub enum BinOp { Add, Sub, Mul, And, Or, Xor, Shl, Shr, Eq, Ne, Lt, Le, Gt, Ge }
// Added to Stmt:
If { cond: Expr, then: Vec<Stmt>, els: Option<Vec<Stmt>>, span: Span },  // `else if` → els = Some(vec![Stmt::If{..}])
Label { name: String, span: Span },
Goto { name: String, span: Span },
Raw { bytes: Vec<(u64, Span)>, clobbers: Vec<(String, Span)>, span: Span }, // range check during lowering
// Added to Expr:
Unary { op: UnOp, expr: Box<Expr>, span: Span },
Binary { op: BinOp, lhs: Box<Expr>, rhs: Box<Expr>, span: Span },
AddrOf(String, Span),                             // &name
```

All new types get `#[derive(Debug, Clone, PartialEq)]`; `UnOp` and `BinOp` are also `Copy`.

- Modify (`diag.rs`): add the E0034–E0039 constructors from the `00-shared.md` table. Task 4 is the one that uses them.
- **Precedence ladder** (loosest to tightest; every level is left-associative):
  1. `compare`: `== != < <= > >=`. **Not chainable**: `a < b < c` gives E0005.
  2. `|`
  3. `^`
  4. `&`
  5. `<< >>`
  6. `+ -`
  7. `*`
  8. unary `- ~ &name`
  9. primary: number, string, name, call, `( expr )`
- **Syntax:**
  - `if <expr> { ... } [else { ... } | else if ...]`. `else` must be on the same line as the closing `}`.
  - `label name`, `goto name`.
  - `static name[<integer>]` is written only at the top level. The size is an integer literal.
  - `raw [<integer>, ...] clobbers [<name>, ...]` is a statement. The `clobbers` part is required; an empty list `clobbers []` is allowed.
- Unknown keywords such as `while` or `struct` keep giving E0006 as in M1.

- [ ] **Step 1: Write the failing tests** (`parser.rs` / `lexer.rs` tests)

```rust
#[test] fn two_char_operators()              // "a<=b<<c" → Ident, Op("<="), Ident, Op("<<"), Ident
#[test] fn division_needs_contract()         // "fn main() { return 4 / 2 }" → E0006, message contains "/"
#[test] fn precedence_mul_before_add()       // "1 + 2 * 3" → Binary{Add, 1, Binary{Mul,2,3}}
#[test] fn precedence_shift_and_and()        // "a & b << 1" → Binary{And, a, Binary{Shl, b, 1}}
#[test] fn comparison_not_chainable()        // "a < b < c" → E0005
#[test] fn unary_minus_and_not()             // "-~x" → Unary{Neg, Unary{Not, x}}
#[test] fn address_of()                      // "&x" → AddrOf("x")
#[test] fn if_else_if_else()                 // els = Some([If{..., els: Some([...])}])
#[test] fn label_goto()                      // "label top\ngoto top" → Label, Goto
#[test] fn static_at_top_level()             // "static buf[256]\nfn main(){}" → statics[0] == ("buf", 256)
#[test] fn static_in_body_rejected()         // static inside fn → E0006
#[test] fn raw_clobbers_required()           // "raw [0x90]" → E0005, "clobbers" was expected
#[test] fn raw_parses()                      // "raw [0x0f, 0x31] clobbers [rax, rdx]" → bytes [15, 49], clobbers [rax, rdx]
```

- [ ] **Step 2:** `cargo test -p erkin_syntax` → FAIL.
- [ ] **Step 3:** Implement. The earlier M1 tests must keep passing unchanged; if an M1 test such as `operator_needs_contract` is no longer valid, update it to the M2 meaning and say so in the commit message.
- [ ] **Step 4:** `cargo test -p erkin_syntax` → PASS.
- [ ] **Step 5: Commit** ("M2 Task 1: operators, if, label/goto, static, raw syntax"). The rest of the workspace may not compile at this commit; Task 2 fixes it, and the two commits are made back to back.
