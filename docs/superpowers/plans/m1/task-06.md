### Task 6: Core IR and lowering (name resolution, layer check)

**Files:**
- Create: `crates/erkin_core/src/ir.rs`, `crates/erkin_core/src/lower.rs`

**Interfaces:**
- Consumes: `erkin_syntax::ast::*`, `Config`, `Layer`
- Produces (`ir.rs`). It is stack-based and target-independent; each instruction changes the value stack with the meaning given in design §5:

```rust
pub type FuncId = usize;
pub type StrId = usize;
pub struct Module { pub functions: Vec<Function>, pub strings: Vec<Vec<u8>>, pub main: FuncId }
pub struct Function { pub name: String, pub params: u32, pub locals: u32, pub body: Vec<Inst> }
pub enum Inst {
    PushInt(u64),              // → v
    PushStr(StrId),            // → address
    LoadLocal(u32),            // → v
    StoreLocal(u32),           // v →
    LoadParam(u32),            // → v
    StoreParam(u32),           // v →
    Call { func: FuncId, args: u32 },  // a0..an-1 → return value
    Syscall { args: u8 },      // nr a0..ak-1 → return value   (args = k, 0..=6)
    Drop,                      // v →
    Return,                    // v → (leaves the function)
}
```

- Produces: `pub fn lower(prog: &Program, cfg: &Config) -> Result<Module, Diagnostic>`
- Rules:
  - Layer check: for each `@name`, if `Layer::parse` fails → `E0012`. If `cfg.layer < highest` → `E0011`.
  - Name resolution: parameters first, then locals. A second `let x` in the same function, or a `let` with the same name as a parameter → `E0008`. Two functions with the same name are also `E0008`.
  - `syscall` and `len` are built in and cannot be defined as user functions (`E0008`).
  - `len("...")` becomes `PushInt(byte count)` at lowering time. If the argument is not a string literal → `E0013`.
  - Strings with the same contents share one `StrId`.
  - If a function body does not end with `Return`, `PushInt(0), Return` is appended.

- [ ] **Step 1: Write the tests.**

```rust
#[test] fn hello_ir()                  // main body: PushStr(0), StoreLocal(0), PushInt(1), PushInt(1), LoadLocal(0), PushInt(16), Syscall{args:3}, Drop, PushInt(0), Return
#[test] fn undefined_name()            // E0007
#[test] fn undefined_function()        // E0007
#[test] fn arity()                     // "fn f(a){return a} fn main(){return f(1,2)}" → E0009
#[test] fn duplicate_let()             // E0008
#[test] fn no_main()                   // E0010
#[test] fn layer_too_low()             // config Metal, @sys in the source → E0011
#[test] fn unknown_layer()             // @kernel → E0012
#[test] fn syscall_seven_args()        // E0014
#[test] fn implicit_return_zero()      // "fn main() { }" → [PushInt(0), Return]
#[test] fn same_string_one_entry()     // two "a" → strings.len()==1
```

(Translation note: `PushInt(16)` in `hello_ir` is the byte length of the hello-world string of that time.)

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** PASS.
- [ ] **Step 5: Commit** ("M1: core IR and lowering").
