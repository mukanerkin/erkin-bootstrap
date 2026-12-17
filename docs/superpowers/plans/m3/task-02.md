### Task 2: Handing parsing over (FormHost, Cursor) and contract references in the config

**Design:** §5, §6 (step 2), §7 (`declared`)

**Files:**
- `crates/erkin_syntax/src/parser.rs`
- `crates/erkin_core/src/config.rs`

**Produces:** `FormHost`, `Cursor`, `NoForms`, `parse_with` and `ContractRef` from `00-shared.md`.

**Rules — parser:**
- **Hand-over:**
  - If an `Ident(w)` is seen at the start of a statement and `host.owns(w)` returns `Some(contract)`, the word is consumed.
  - Then `host.expand(w, word_span, &mut Cursor)` is called. The returned `Vec<Stmt>` is inserted **in place** into the enclosing statement list.
  - A `(word_span, contract)` entry is added to `Program.expansions`.
- **Unowned word:**
  - If `owns` returns `None`, and the word is not a core keyword, and what follows it is not an assignment or a call, `no_contract_for` (E0006, with hint) is given.
  - Example: `while x {` → E0006 + hint.
- **Name ban:** names in the keyword table cannot be `let`, `fn` or `static` names (E0008). The check is done with `owns`.
- **`Cursor`:**
  - It wraps `&mut` access to the parser. Its methods are in the shared contract.
  - `parse_block` reads a `{ ... }` block with the **same** `FormHost`. That way inner forms are expanded too; this is what makes nested expansion work.
  - `expect_symbol("..")` expects an `Op("..")` token.
- **`declared(name)`:** returns true for names seen **up to that point** in the function being expanded:
  - parameters;
  - `let`s read by the parser;
  - `let`s in the statements returned from expansions; scanned recursively, including `if` bodies.
- **Hand-over in `parse_contract`:** `parse_contract(src, host)` reads the bodies of hooks and helpers with the same `host`. This is needed for `uses [while]`.

**Rules — config:**
- `contracts = [while, for, "vendor/x.erkin"]` → `Vec<ContractRef>`. A bare name becomes `Name`, a quoted value becomes `Path`.
- Repeating the same reference gives E0008.
- E0022 is removed: both its constructor and the code that uses it. The old `contract_list_must_be_empty` test is updated to the new meaning; say so in the commit message.

- [ ] **Step 1: Write the failing tests.** The tests use a fake `FormHost` that owns the word `while` and turns the body into an `if`.

```rust
#[test] fn unowned_while_with_hint()           // parse("fn main() {\n while 1 { }\n}") → E0006, message contains "contracts"
#[test] fn hand_over_expands_in_place()        // fake host: `while c { B }` → [If{cond:c, then:B}]; surrounding statements keep their order
#[test] fn nested_hand_over()                  // `while a { while b { return 1 } }` → nested If
#[test] fn expansions_entry()                  // program.expansions == [(span_of_while, "while")]
#[test] fn declared_param_and_let()            // inside host expand, cur.declared("x") → true for `fn f(x)`; y false before `let y`, true after
#[test] fn declared_let_from_expansion()       // the first expansion returns `let i = 0` → in the second expansion declared("i") == true
#[test] fn keyword_table_name_cannot_be_let()  // `let while = 1` (host owns while) → E0008
#[test] fn expect_symbol_double_dot()          // cur.expect_symbol("..") succeeds on "0..10"
#[test] fn config_contract_name_and_path()     // `contracts = [while, "v/x.erkin"]` → [Name("while"), Path("v/x.erkin")]
#[test] fn config_contract_repeated()          // E0008
```

- [ ] **Step 2:** Run the tests and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` (workspace) → PASS, zero warnings.
- [ ] **Step 5: Commit** ("M3 Task 2: handing parsing to contracts and config references").
