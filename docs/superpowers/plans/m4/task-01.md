### Task 1: The core reads the new forms; `lower` rejects the remainder; `let name[N]`

**Design:** §4, §8

**Files:** `crates/erkin_syntax/src/{lexer,ast,parser,diag}.rs`, `crates/erkin_core/src/lower.rs` (application path: `lower`). To keep the build working, only new arms are added to exhaustive `match`es such as `expr_span` in `erkin_meta/src/host.rs`.

**Produces:** all the `erkin_syntax::ast` types from `00-shared.md`, `FormHost::expand_decl` (with a default body), `Cursor::parse_type`, `ContractDef.program_hook`, the E0052–E0054 constructors.

**Rules — lexer:**
- `:` → `Op(":")`, `;` → `Op(";")`, `->` → `Op("->")` (longest match), `/` → `Op("/")`, `%` → `Op("%")`. `!` stays `Other`.

**Rules — parser (the same for application and contract files):**
- `let name = e` · `let name: T = e` · `let name: T` · `let name[N]` (N an integer literal; otherwise E0039). `let name` alone is E0005.
- `static name[N]` · `static name: T`.
- `fn f(a: T, b) -> T { }`: `Some`/`None` in `param_types` for each parameter.
- Type expression: `name` · `*T` · `[T; N]`.
- Expression precedence (highest to lowest): primary + suffix (`.name`, `[e]`, call) → unary (`-` `~` `&`) → `as T` (left-associative, repeatable) → `* / %` → `+ -` → shifts → `& ^ |` → comparison (`as` and `/ %` are inserted into the existing order; the existing levels do not change).
- `.`: in a contract file `meta.`/`base.` are `QualCall` as before. Every other `.name` is `Field`. In application code `meta.x(..)` is still E0040.
- Statement: an expression is read; if `=` follows: target `Name` → `Assign`, `Field`/`Index` → `Set`, anything else → E0005. Without `=`, `Stmt::Expr`.
- `as` becomes a core keyword (added to `KEYWORDS`): it cannot be used as a name.
- At the top level, if `host.owns(word)` is true, `host.expand_decl(..)` is called; the returned `Decl` goes into `Program.decls` and `(location, contract)` is added to `expansions`.
- Contract file: `program(p) { }`, the same rules as `parse`/`lower` (one parameter, else E0009; a second one E0008).
- `Cursor::parse_type` reads a type expression; `Cursor::expect_symbol(":")` works with the new tokens.
- `declared` also sees `LetBuf` names.

**Rules — `lower` (application path only; the contract path is in Task 3):** every remaining non-core thing is rejected, the first one met during the walk, with its own location:
- `Let.ty`, `param_types[i]`, `FnDef.ret`, `StaticDef.ty` → **E0052** `type_without_contract(span)`: "no contract gives meaning to the type annotation; did you forget to add `types` to the `contracts` list in config.erkin?"
- `Field`, `Index`, `Cast`, `Set` → **E0053** `form_without_contract(kind, span)`; `kind` ∈ {"`.` field access", "`[]` index", "`as` conversion"}; the same hint.
- `BinOp::Div`/`Rem` → E0006, new constructor `op_without_contract(op, span)`: "no contract gives meaning to the `/` operator; … `types` …".
- If `Program.decls` is not empty → **E0054** `decl_without_program(keyword, contract, span)`: "the `<keyword>` declaration was not handled by the `program` hook of the `<contract>` contract".
- **`LetBuf`:** `k = ⌈N/8⌉` consecutive local slots are reserved (i … i+k−1). The value of `name` is the lowest address, i.e. `AddrLocal(i+k−1)`. At the point of declaration, 0 is written to all k slots. `name = ..` and `&name` → E0036; the E0036 text becomes "`name` is a `static` or a buffer; its name is already an address: it cannot be assigned and `&` cannot be taken".

- [ ] **Step 1: Write the failing tests**

```rust
// lexer
#[test] fn new_tokens()                    // ": ; -> / %" → Op(":"), Op(";"), Op("->"), Op("/"), Op("%"); "a-b" still Op("-")
// parser
#[test] fn let_typed()                     // "let x: u32 = 5" → Let{ty: Some(Name("u32")), value: Some(Int 5)}
#[test] fn let_typed_without_value()       // "let h: Header" → value None
#[test] fn let_buffer()                    // "let b[16]" → LetBuf{size:16}; "let b[n]" → E0039
#[test] fn type_expressions()              // "*u8", "[u32; 64]", "*[u8; 4]"
#[test] fn typed_fn_signature()            // "fn f(a: u32, b) -> u64" → param_types [Some, None], ret Some
#[test] fn typed_static()                  // "static s: u32" → size None, ty Some
#[test] fn field_and_index()               // "h.count", "x[i].a", "p[0][1]"
#[test] fn set_statement()                 // "h.count = 5", "x[i] = v" → Set; "f() = 1" → E0005
#[test] fn as_precedence()                 // "-x as u32 * 2" → Binary(Mul, Cast(Unary Neg x), 2)
#[test] fn division_precedence()           // "a + b / c % d" → Add(a, Rem(Div(b,c), d))
#[test] fn as_cannot_be_name()             // "let as = 1" → E0005
#[test] fn top_level_declaration()         // the test host owns the word "sabit" → Program.decls[0].keyword == "sabit", expansions filled
#[test] fn program_hook_in_contract()      // "program(p) { return 0 }" → program_hook Some; twice → E0008; two params → E0009
#[test] fn meta_still_qualcall_in_contract()
// lower
#[test] fn type_annotation_e0052()         // separately for let, parameter, return, static; location is the annotation's
#[test] fn field_index_as_e0053()          // three forms, message contains the form's name
#[test] fn division_e0006_with_hint()      // message contains "types"
#[test] fn declaration_e0054()
#[test] fn buffer_lowering()               // let b[12] → 2 slots, Name(b) → AddrLocal(i+1), two StoreLocal 0
#[test] fn buffer_not_assignable()         // b = 1 → E0036; &b → E0036
```

Also one end-to-end unit test (with the test helpers in `erkin_x86_64` if that dependency is available, otherwise a small program in `uncle/tests`): in `let b[16]`, `store8(b+15, 7)` and `load8(b+15)` → 7, `load64(b)` → 0.

- [ ] **Step 2:** Run the tests and see them fail.
- [ ] **Step 3:** Implement. List the existing tests that changed in your report (no test should change other than the two exceptions in 00-shared).
- [ ] **Step 4:** `cargo test` (workspace) → PASS, zero warnings; the M2/M3 e2e tests keep passing.
- [ ] **Step 5: Commit** ("M4 Task 1: the core reads type annotations and the new forms").
