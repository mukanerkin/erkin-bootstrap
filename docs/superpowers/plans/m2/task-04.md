### Task 4: Lowering (lower)

**Files:** `crates/erkin_core/src/lower.rs`. Task 2's temporary arms are removed.

**Interfaces:**
- Consumes: Task 1's AST, Task 2's IR, `diag::*` (including E0034–E0039).
- The signature `lower(prog, cfg) -> Result<Module, Diagnostic>` does not change.

**Rules:**
- **Names:**
  - There is a single namespace: functions, statics, built-ins, parameters and locals.
  - Defining the same name twice gives `E0008`. A local cannot shadow a static.
  - Labels have a separate namespace and are function-scoped.
- **Static:**
  - `static name[N]` → `Static { name, size: N }`. If `N == 0` → `E0039`.
  - Reading a static's name is `AddrStatic`.
  - Assigning to a static's name or writing `&static` gives `E0036`.
- **`&name`:** `AddrLocal` for a local, `AddrParam` for a parameter. An undefined name gives `E0007`.
- **Operators** (`ast::BinOp` → `ir::BinOp`): `Lt→Ult`, `Le→Ule`, `Gt→Ugt`, `Ge→Uge`. The others map to the same name.
- **Expression order:** the left side is evaluated first, then the right, then `Bin(op)`. Unary `-` becomes `Neg`, `~` becomes `Not`.
- **Built-ins:** the argument count of each is checked (`E0009`).

| Built-in | Args | IR |
|---|---|---|
| `load8/16/32/64(a)` | 1 | `a`, `Load(W..)` |
| `store8/16/32/64(a, v)` | 2 | `a`, `v`, `Store(W..)`. Can be used **only as an expression statement**; where a value is expected → `E0034`. As an expression statement, no `Drop` is appended after it |
| `udiv urem sdiv srem slt sle sar` | 2 | `a`, `b`, `Bin(..)` |
| `argc()` | 0 | `Argc`, `uses_args = true` |
| `argv(i)` | 1 | `i`, `Argv`, `uses_args = true` |

- **`if`:**
  - with else: `cond, JumpIfZero(Le), then.., Jump(Lend), Label(Le), els.., Label(Lend)`
  - without else: `cond, JumpIfZero(Lend), then.., Label(Lend)`
  - Label ids are given per function in the range `0..labels`.
- **`label` / `goto`:**
  - User labels are taken from the same `LabelId` space.
  - For forward jumps, the whole body is scanned first and the labels collected.
  - An undefined label gives `E0035`. A repeated label in the same function gives `E0008`.
- **`raw`:**
  - A byte > 255 gives `E0037`.
  - Every name in `clobbers` must be in this set: `rax rbx rcx rdx rsi rdi r8 r9 r10 r11 r12 r13 r14 r15`. `rsp`, `rbp` or an unknown name gives `E0038`.
  - The result is `Raw(bytes)`.
- **Implicit `return 0`:** if the last instruction of the body is not `Return`, `PushInt(0), Return` is appended (the M1 rule; even if the last instruction is `Jump` or `Label`).

- [ ] **Step 1: Write the failing tests** (tests that compare the IR sequence directly)

```rust
#[test] fn add_ir()                         // "return 1 + 2" → PushInt(1), PushInt(2), Bin(Add), Return
#[test] fn less_than_unsigned()             // "a < b" → Bin(Ult)
#[test] fn slt_builtin()                    // "slt(a, b)" → Bin(Slt)
#[test] fn if_else_ir()                     // the full labelled sequence (the template above)
#[test] fn forward_goto()                   // "goto end\nlabel end" → Jump(0), Label(0)
#[test] fn undefined_label()                // E0035
#[test] fn duplicate_label()                // E0008
#[test] fn static_read_is_address()         // "static b[8] fn main(){ return b }" → AddrStatic(0)
#[test] fn static_assign_rejected()         // "b = 1" → E0036
#[test] fn static_zero_size()               // E0039
#[test] fn store_inside_expression()        // "let x = store8(b, 1)" → E0034
#[test] fn store_statement_no_drop()        // "store8(b, 1)" → ..., Store(W8) and NO Drop after it
#[test] fn address_of_local()               // "let x = 1\nreturn &x" → AddrLocal(0)
#[test] fn argv_sets_uses_args()            // module.uses_args == true
#[test] fn raw_rsp_rejected()               // E0038
#[test] fn raw_byte_range()                 // "raw [256] clobbers []" → E0037
#[test] fn builtin_name_cannot_be_static()  // "static load8[1]" → E0008
```

- [ ] **Step 2:** FAIL. **Step 3:** Implement. **Step 4:** `cargo test -p erkin_core` → PASS.
- [ ] **Step 5: Commit** ("M2 Task 4: the whole core lowers to IR").

**Notes from wave 1 (PM):**
- `lower.rs` glob-imports both `ast::*` and `ir::*`; both modules have a `BinOp` → qualify as `ast::BinOp` / `ir::BinOp`.
- The parser rejects `static` inside a function body with E0006 (no new code); do not change this.
- Remove Task 2's temporary E0006 arms (including the tests `if_not_lowered_yet` and `new_constructs_not_lowered_yet`); those tests are replaced by this task's real tests.
