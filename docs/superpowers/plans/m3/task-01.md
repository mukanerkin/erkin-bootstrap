### Task 1: Dot operators, qualified calls, contract file parser, diagnostics

**Design:** §3, §9

**Files:** `crates/erkin_syntax/src/{lexer,ast,parser,diag}.rs`

**Produces:**
- The `Expr::QualCall`, `ContractFile`, `ContractDef`, `ExtendsTarget` types from `00-shared.md`.
- `parse_contract`. In this task there is no hand-over of in-body forms yet; the `host` parameter is taken, but until Task 2 it only sits in the signature.
- The `Program.expansions` field. In this task it always stays empty.

**Rules:**
- **Lexer:**
  - `..` → `Op("..")`, a single `.` → `Op(".")`. Longest match first.
  - The expression `0..10` is read as `Int(0)`, `Op("..")`, `Int(10)`.
- **Application code (`parse` / `parse_with`):**
  - If `meta.x(...)` or `base.x(...)` is seen → E0040.
  - Any other `.` in application code gives E0006.
  - If `contract` is seen at the top level → E0040.
- **Contract file (`parse_contract`):**
  - Allowed constructs: `@layer` lines, followed by **exactly one** `contract <name> [extends <name> | extends "<path>"] { ... }` declaration. More or fewer gives E0005.
  - Items in the body can come in any order:
    - `keywords [a, b]`
    - `uses [a, b]`
    - `parse(p) { }`
    - `lower(p) { }`
    - `fn name(..) { }`
  - `parse` and `lower` take exactly **one** parameter, otherwise E0009. Each can be written at most once, otherwise E0008.
  - Inside an expression, `meta.<name>(...)` and `base.<name>(...)` are read as `QualCall`. `<name>` can also be a keyword (`meta.return`, `meta.let`).
  - A qualifier other than `meta.`/`base.` (`foo.bar()`) gives E0006.
- **Diagnostics:**
  - Constructors are added for E0040, E0043, E0044, E0046–E0050. Their texts are taken from design §9.
  - The constructor `no_contract_for(word, span)` is added. Its code is E0006. Message: "no contract recognises the syntax `<w>`; did you forget to add it to the `contracts` list in config.erkin?"
  - The E0046 constructor takes the list of searched paths: `contract_not_found(name, &[String], span)`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn double_dot_operator()              // "0..10" → Int(0), Op(".."), Int(10)
#[test] fn meta_rejected_in_application()     // parse("fn main() { meta.int(1) }") → E0040
#[test] fn dot_rejected_in_application()      // "a.b" → E0006
#[test] fn contract_full_form()               // the for example from design §3 (without comments) → name "for", keywords [for], uses [while], parse_hook Some, lower_hook Some
#[test] fn contract_extends_name_and_path()   // `extends while` → Name; `extends "v/x.erkin"` → Path
#[test] fn contract_meta_return_keyword()     // in the lower body, `return meta.return(meta.int(0))` → QualCall{ns:"meta", name:"return"}
#[test] fn contract_two_lowers()              // E0008
#[test] fn contract_hook_two_params()         // `lower(a, b) {}` → E0009
#[test] fn two_contracts_in_contract_file()   // E0005
#[test] fn contract_foreign_qualifier()       // `foo.bar()` → E0006
```

- [ ] **Step 2:** Run the tests and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test -p erkin_syntax` → PASS. The M1 and M2 tests must pass unchanged.
- [ ] **Step 5: Commit** ("M3 Task 1: dot operators and contract file syntax").
