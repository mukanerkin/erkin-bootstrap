### Task 5: Meta API (host), handle arena and the expander

**Design:** §6 (step 2), §7, §8

**Files:** new `crates/erkin_meta/src/host.rs`, `crates/erkin_meta/src/expand.rs`

**Consumes:**
- `FormHost`, `Cursor`, AST (Tasks 1–2)
- `Vm`, `MetaHost`, `Memory`, `MetaFn`, `ContractSet` (Task 3)

**Produces:**

```rust
// erkin_meta::expand
pub struct Expander<'c> { .. }
impl<'c> Expander<'c> { pub fn new(set: &'c ContractSet, only_exposed: bool) -> Result<Expander<'c>, Diagnostic> }  // Vm::load for each contract
impl FormHost for Expander<'_> { .. }   // owns: set.keywords (if only_exposed, only those with exposed[i]); expand: below
```

**Note from wave 1 (PM):** `FormHost::expand` takes `&self`, because with nested forms `cur.parse_block()` re-enters the same `Expander`'s `expand` **while this call is still running**. The `Expander`'s changing state is kept in `RefCell`/`Cell`: the VMs, the arena, the `new_name` counter. **No `RefCell` borrow may be open while calling `cur` or `vm.call`.** For example, take the VM out of the `RefCell` (`take`) before calling it, and put it back when done. If the rule is broken, the result is a `BorrowMutError` panic. The `nested_expansion` test catches this. `unsafe` is forbidden.

**Rules — expansion (`expand(word, at, cur)`):**
1. The contract that owns the word is found, a **new arena** is opened for that contract, and `cur` is bound to the arena.
2. **Reading:**
   - If there is a `parse_hook`, `vm.call(parse_hook, [cur_handle], host)` is called and a `form` handle is obtained.
   - Otherwise the default form is used: the list `[parse_expr, parse_block]` (design §3).
3. **Lowering:** `vm.call(lower_hook, [form], host)` is called and a block handle is obtained. The block is converted to `Vec<Stmt>` and returned.
4. **Location:** the `Span` of nodes built with meta is `at`, the location of the word. Nodes read with `parse_*` keep their own locations.

**Rules — arena and handles:**
- A handle is a 1-based index; 0 means empty.
- Kinds of arena entry:

```rust
enum Item { Cursor, Expr(Expr), Stmt(Stmt), Block(Vec<Stmt>), Name(String, Span), Label(String), List(Vec<u64>) }
```

- Every meta function checks its argument kind. If the kind is wrong → E0050: contract name + `meta.<fn>` + an explanation such as "expected: block".
- List elements can be any word; they need not be handles.

**Rules — meanings of the meta functions (design §7):**
- **Reading:**
  - `parse_expr`, `parse_block` and `parse_ident` call the corresponding `Cursor` methods.
  - `expect_word` / `expect_symbol` return 0. A parser error propagates upward as it is.
  - `peek_word` and `declared` return 1 or 0.
  - String arguments are read with `mem.read_cstr`.
- **Building:**
  - `int(v)` → `Expr::Int`; `name(n)` → `Expr::Name`.
  - `binary("<", a, b)`: the operator string is converted to `ast::BinOp`. An unknown operator gives E0045.
  - `call("f", list)` → `Expr::Call`.
  - `let(n, e)`, `assign(n, e)` and `expr_stmt(e)` build the corresponding `Stmt`s.
  - `label(l)` / `goto(l)` → `Stmt::Label` / `Stmt::Goto`.
  - `if_not_goto(e, l)` → `If { cond: Binary(Eq, e, Int(0)), then: [Goto(l)], els: None }`.
  - `return(e)` → `Stmt::Return`.
- **Block:** `block()` opens an empty block. In `block_push(b, x)`, `x` can be a `Stmt` or a `Block`; a `Block` is flattened into it.
- **Names:**
  - `new_label()` → `$<contract>$L<n>`
  - `new_name()` → `$<contract>$v<n>`
  - The counter `n` increases **for the life of the expander**; it is not reset per arena. That way the labels of two separate `while` expansions do not clash.
  - The lexer does not accept the `$` character; so there can be no clash with user names.
- **`error(h, "message")`:** gives E0045. The message carries the contract name and the given text; the location is the handle's location.

- [ ] **Step 1: Write the failing tests.**
  - **Host unit tests:** `MetaHost::call` is called directly and the resulting AST is checked.
  - **Expander tests:** the easiest way to build a contract module is hand-written IR. Task 4's `lower_contract` is being written in parallel in this wave, so it cannot be relied on. Build at least two small modules by hand:
    - `while` with the default form;
    - a `for` with a `parse` hook.

```rust
#[test] fn int_and_name()                   // host: Int(5) → Expr::Int(5)
#[test] fn binary_operator()                // "<" → BinOp::Lt; "%" → E0045
#[test] fn wrong_handle_kind()              // block_push(int_handle, ...) → E0050
#[test] fn block_push_flattens()            // inner block of two statements → two statements in the outer block
#[test] fn if_not_goto_form()
#[test] fn new_label_no_clash()             // different names in two expansions, containing `$`
#[test] fn default_form_while()             // hand-IR while: `while x < 3 { x = x + 1 }` → label/if/goto sequence
#[test] fn for_with_parse_hook()            // hand-IR for: `for i in 0..3 { }` → let i, labels
#[test] fn nested_expansion()               // while inside a for body → two expansions, different labels
#[test] fn error_message_with_contract_name() // meta.error → E0045, the message contains the contract name
```

- [ ] **Step 2:** Run the tests and see them fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test` → PASS, zero warnings.
- [ ] **Step 5: Commit** ("M3 Task 5: meta API and the expander").
