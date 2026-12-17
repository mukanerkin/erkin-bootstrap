# M4 — Types as a contract — design

Date: 2026-12-11 · Status: **approved by the user** (2026-12-11) · **M4 complete** (2026-12-12)

> **Status (M4 complete).** The items of §1 were met:
> 1. `tests/m43/sha256` (`contracts = [types, while, for]`, `@sys`) prints `ba7816bf…f20015ad` for `"abc"`; the empty
>    input and the 56-byte FIPS example also match `hashlib`.
> 2. `tests/m43/index_header`: `IndexHeader` is read from a buffer; nested struct and array offsets are verified
>    against hand-computed values in `tests/m43/layout` and the m43 basic tests.
> 3. Type errors with the contract's E0045, at the location of the faulty expression (the `m42`, `m43` suites).
> 4. Layer differences: an untyped function passes in `@metal` and is rejected in `@sys`; in `@app` pointer
>    arithmetic and integer ↔ pointer `as` are rejected.
> 5. Byte identity: the `types` byte-identity test, `tests/m42/byte_identical`.
> 6. A type annotation without `types` gives E0052 + a hint (M4-1).
>
> Task directories: [M4-1](../plans/m4/), [M4-1b](../plans/m4-interim/), [M4-2](../plans/m4-2/),
> [M4-3](../plans/m4-3/). What was added during implementation (the `&` postfix chain, `meta.name_text`,
> `peek_symbol`/`skip_newlines`) is in M4-3's `00-shared.md` under "Additions from wave 1"; the language as it is
> today is in `docs/spec.md`.

Parent document: [uncle-design/04-contract-model.md](uncle-design/04-contract-model.md) (§4).
This document makes §4 concrete for M4. If it conflicts with §4, §4 wins; the conflict is written down here.

> What is marked "user decision" was said by the user. What is "engineer's proposal" is written with its rationale
> and is open to objection.

---

## 1. Purpose and completion criterion

Erkin's first big customer is a VCS called **Thomas** (git-like). Thomas asks the language for:
- 32-bit arithmetic that wraps around on overflow, for SHA-256;
- structs with a defined field layout, for file headers and `stat`;
- byte and word arrays.

M4 provides these while **leaving the core untyped**: types are a contract called `types`, and a typed program
lowers to the untyped core. The only things added to the core are the ability to read the new forms and a stack
buffer primitive (§4).

The `types` contract says `uses [while, for]` in its own code.

M4 counts as done if:

1. A SHA-256 implementation written with types, which says `contracts = [types, while, for]`, computes the digest of
   the input `"abc"` correctly:
   `ba7816bf 8f01cfea 414140de 5dae2223 b00361a3 96177a9c b410ff61 f20015ad`.
   The program writes the digest to stdout in hexadecimal.
2. A `struct IndexHeader { magic: u32, version: u32, count: u32 }` is read from a buffer and its fields give the right
   values; a `struct` inside a `struct` and array fields are at the right offsets (the offsets are computed by hand in
   the test).
3. Type errors are rejected with the contract's diagnostic, **at the location of the faulty expression** (e.g.
   assigning a `u64` to a `u32` variable without `as`).
4. Layer differences work: the same untyped function is accepted in `@metal` and rejected in `@sys` with a "the
   parameter type must be written" diagnostic (§6).
5. A program without type annotations produces a byte-identical binary with `contracts = []` and with
   `contracts = [types]`.
6. `let x: u32 = 1` while `types` is not in the list → a diagnostic + a hint (*"no contract gives meaning to the type
   annotation; did you forget to add `types` to the `contracts` list in config.erkin?"*).

## 2. User decisions (2026-12-11)

- **Syntax:** name first, type after. `let x: u32 = 5`, `fn f(a: u32) -> u64`. Pointer `*T`; taking an address as
  today, `&x`.
- **Strictness:** strict, but the types of local variables are inferred. Parameter and return types are written.
  Widening is automatic; narrowing and changing sign need `as`. Overflow wraps around; there is no run-time check.
- **The core stays untyped;** a project that does not add the type contract works as today.
- **`struct`:** C layout (in written order, natural alignment). Access `h.count`; written the same whether `h` is a
  struct or a pointer.
- **Arrays:** `[u32; 64]`, access `x[i]`, no bounds check.
- **Different behaviour per layer** (the user's idea; the details in §6 are an engineer's proposal).

## 3. Approach — engineer's proposal

**Type checking and typed lowering run in the `program(prog)` hook of the `types` contract, written in Erkin.** The
core only **reads** the new forms (§4); the contract gives them meaning. If a non-core node remains after the hook,
the core rejects it by name.

Rationale: the principle in §4 ("the compiler is agnostic, contracts give the character") and the user's concern
about "imposing a stdlib". If type rules are written in Rust, every project carries them and cannot change them;
written in a contract, a project can change the rules with `types extends types` (e.g. its own layer table).

Eliminated:
- **A type engine in Rust, with the contract only supplying policy.** Fast and easy, but it embeds types in the core;
  against the principle.
- **Table-driven types** (the contract declares tables such as `u32 = 4 bytes, unsigned`, and a Rust engine applies
  them). A middle way; but `struct` and the layer rules do not fit in a table, and the engine grows anyway.

The cost: the type checker is written **in untyped core Erkin** (plus `while`/`for`). It will be a big contract; it
is also the meta-VM's heaviest test.

## 4. Added to the core grammar — engineer's proposal

The core **reads these and keeps them in the AST, but gives them no meaning**. If no `program` hook removes them,
`lower` rejects them by name (§8).

| Form | Where | AST |
|---|---|---|
| `name: T` | `let`, parameter, `static` | a type expression added to the definition |
| `-> T` | function signature, after `)` | `FnDef.ret` |
| `e.name` | expression, assignment target | `Expr::Field` |
| `e[i]` | expression, assignment target | `Expr::Index` |
| `e as T` | expression; `as` becomes a core keyword | `Expr::Cast` |
| `a / b`, `a % b` | binary operator (same precedence as `*`) | `BinOp::Div`, `BinOp::Rem` |
| top-level contract word (`struct ...`) | file level | `Program.decls` |

**Type expression grammar:** `T := name | *T | [T; N]` (N an integer literal).
New tokens: `:`, `->`, `;` (only inside `[T; N]`).

`/` and `%` are rejected today with E0006; from now on they are read and the type contract gives them meaning
(`udiv`/`urem` for unsigned, `sdiv`/`srem` for signed). `!` stays outside the core.

**Top-level contract forms:** in M3 contract words appeared only in statement position. In M4 a contract word can
also be at file level. The contract's `parse` hook reads it; the result enters `Program.decls` as a **declaration**,
and only the `program` hook sees it. The `lower` hook is not called at the top level.

**A new core primitive: `let name[N]`.** A zeroed N-byte buffer on the stack; `name` is its address (the local
counterpart of `static name[N]`). Rationale: local `struct`s and arrays have to fit somewhere; until a heap contract
arrives, the only place is the stack. This adds a new primitive to the core; **it needs the user's approval**.

## 5. The `program` hook and the meta AST API — engineer's proposal

- A contract can write `program(prog)`. It runs after the whole file has been read and the statement expansions are
  finished, before the layer rule and `lower`.
- If several contracts have it, they run in config order; each sees the result of the previous one.
- In an `extends` chain it is inherited like the other hooks; `base.program(p)` can be called.
- Step limit: because a `program` call walks the whole program, **200M steps** (the other hooks stay at 10M).
  Measured and changed in the plan if needed.

Added to the meta API (the names are settled in the plan):

| Group | Functions | Meaning |
|---|---|---|
| Walking | `items(p)` · `is(h, "kind")` · `child_count(h)` · `child(h, i)` | Walk the nodes as a generic tree. `is` returns 1/0; the kind names are written into a table together with the documentation (`fn`, `let`, `field`, `index`, `cast`, `binary`, `type_ptr` …). |
| Reading | `int_value(h)` · `name_eq(h, "name")` · `op_eq(h, "/")` · `type_of(h)` · `span_of(h)` | A literal's value, name and operator comparison, a definition's type expression. |
| Writing | `replace(h, x)` | Replaces a node in place; the type checker's only rewriting tool. |
| Table | `map()` · `map_get(m, k)` · `map_set(m, k, v)` · `map_has(m, k)` | A key can be an integer, a name handle or a string; names are compared as text. For the symbol table and `struct` definitions. |
| Context | `layer()` | The file's layer: 0 `@metal` … 3 `@script`. If no layer is written, the config's. |

The M3 constructors (`int`, `binary`, `call`, `let` …) stay as they are; for loading and storing, the constructors
`load(w, addr)`/`store(w, addr, v)` are added.

## 6. The `types` contract

### 6.1 Types

- **Integers:** `u8 u16 u32 u64 i8 i16 i32 i64`.
- **`word`:** everything whose type is not written. 64 bits, behaves as unsigned. It is the core value itself.
- **Pointer** `*T`, **array** `[T; N]`, **struct** `struct Name { field: T, ... }`.
- No `bool`; a comparison produces `word`, and `if` accepts any integer (as today, `!= 0` is true).

### 6.2 Integer meanings

- **Overflow wraps around:** after an operation `u32` is truncated with `& 0xFFFFFFFF`; `i32` is sign-extended
  (`(x << 32)` then `sar 32`). `u64`/`i64`/`word` are not truncated.
- **Signed comparison** with `slt`/`sle`; `>`/`>=` by swapping the operands.
- **Division:** `udiv`/`urem` for unsigned, `sdiv`/`srem` for signed.
- **Shifts:** the right shift is `sar` for signed. The shift amount is masked by the type's bit width (`& 31` for
  `u32`). This is the same as x86's 32-bit instructions and Rust's `wrapping_shl`.
- **Literals** take their type from the context (`let x: u32 = 5` → `u32`); without context, `u64`. A literal that
  does not fit the type is a diagnostic.
- **Calls:** arguments are checked against the parameter types, and the `return` value against the return type, with
  the same rules. A call of an untyped function (returning `word`) produces `word`.
- **Implicit widening:** only in the direction that loses no value (`u8 → u32`, `i8 → i32`, `u8 → i16`). Every other
  conversion needs `as`.
- **`as`:** truncates or widens between integers; integer ↔ pointer (depending on the layer, §6.4).

### 6.3 Structs, arrays, pointers

- **Layout:** the C rule. Each field is rounded up to its own alignment; the struct's size is a multiple of the
  largest alignment. An array's alignment is the element's alignment, its size `N × element`.
- **Placement:** `let h: IndexHeader` → `let h$[size]` (§4); `static h: H` → `static h[size]`. A typed scalar
  `static counter: u32` works too: reading and writing lower to `load`/`store`.
- **Access:** `e.f` (e a struct or a pointer to a struct) and `e[i]` (e an array or a pointer) lower to an address
  computation: `base + offset`, `base + i × size`.
  - If the field is a scalar, `loadN`/`storeN`; if it is a struct or array, the address is returned (that is how
    nested access chains).
  - Reading zero-extends for `u8/u16/u32` and sign-extends for `i8/i16/i32`.
- **`&h`:** returns `*H` if `h` is a struct or an array.
- **Pointer arithmetic:** `p + n` advances by `n × size(T)` (the C rule).
- **Not** in M4: copying/assigning a whole struct, passing a struct by value as a parameter or return (a pointer is
  passed), methods inside a struct.

### 6.4 Behaviour per layer — engineer's proposal

| | `@metal` | `@sys` | `@app`, `@script` |
|---|---|---|---|
| Parameter and return types | optional; `word` if not written | mandatory | mandatory |
| `word` → typed value | implicit | with `as` | with `as` |
| Integer ↔ pointer `as` | allowed | allowed | forbidden |
| Pointer arithmetic (`p + n`) | allowed | allowed | forbidden; use `p[i]` |
| Overflow, bounds | wraps, no check | same | same (checked by profile in M5) |

Rationale: `@metal` is the layer closest to assembly and must live side by side with old untyped code. `@app` is the
application layer; making up addresses and raw pointer arithmetic are a source of bugs there. The table is a
function inside the contract; a project can write its own table with `types extends types`.

Because Thomas uses files and system calls, it is written in the `@sys` layer.

## 7. Locations and diagnostics

- Type errors are given with `meta.error(h, ...)`, **at the location of the faulty node** (E0045, with the contract's
  name — the M3 rule). The messages are concrete (at the time: in Turkish):
  *"a `u64` value cannot be assigned to a `u32` variable; to narrow it, write `as u32`"*.
- A node built with `replace` takes the location of the node it replaced; so `lower` diagnostics point at the right
  line too.

## 8. New core diagnostics

The numbers are given in the plan (starting at E0052).

- If a type annotation, `->`, `as`, `/`, `%`, `.` or `[]` is still standing after the `program` hooks: which one, and
  a **hint** (did you forget to add the `types` contract to the list?).
- If a top-level declaration remains: the word and the contract that owns it.
- `let name[N]`: if N is not an integer literal greater than zero (the local counterpart of E0039).
- If a `program` hook exceeds the step limit: E0042 (existing).

## 9. Stages — engineer's proposal

M4 is big; it is split into three sub-stages, each with its own waves:

1. **M4-1 Core infrastructure:** the §4 grammar and AST, `let name[N]`, the `program` hook, the §5 meta API, the §8
   diagnostics. Criterion: a small hand-written `program` contract turns `a / b` into `udiv(a, b)` and the program
   runs.
2. **M4-2 Integer types:** the integer, `word`, `as`, `/`, `%` and layer parts of the `types` contract. Criterion:
   §1 items 3, 4, 5, 6.
3. **M4-3 Struct, array, pointer:** `struct`, `[T; N]`, `*T`, `e.f`, `e[i]`. Criterion: §1 items 1 and 2 (SHA-256
   and `IndexHeader`).

## 10. Not in M4

- **Heap**, buffers of changing length and slices (a separate contract, later).
- **`static` with an initial value** (`static K: [u32; 64] = [...]`). The SHA-256 test fills the K table with 64
  assignments at the start. Initialised data needs a new segment in the ELF; handled as Thomas progresses.
- `bool`, copying `struct`s, passing a `struct` by value, methods (`a.b()`), generics, `packed` layout.
- Overflow and bounds checks (M5 profiles).
- Big-endian reading helpers: written in Thomas as library functions, not a language feature.

## 11. Left to the implementer

- The data structure of type expressions and declarations in the AST.
- The full list of kind names in the meta API and the final form of the function names (preserving the meaning of the
  §5 table).
- The internal layout of the `types` contract (helper functions, how tables are kept).
- The exact wording of diagnostic texts.

## 12. Interim stage M4-1b: making contracts easier to write (2026-12-11)

In M4-1's end-to-end task, contracts were really written in Erkin, and gaps in the meta API were seen that would make
the big `types` contract needlessly hard. Before M4-2 the following are added:

- **`&&` and `||` enter the core (user decision, 2026-12-11; it changes M2's "not in the core" decision for these two
  operators).** Short-circuit: if the left side decides the result, the right side is not evaluated. The result is 0
  or 1. Precedence: `||` lowest, `&&` one above it, both below comparison. Valid in contract code too. `!` stays
  outside the core (write `x == 0`). Eliminated: the core only reads and a contract gives the meaning — because
  program-hook contracts do not run inside contract code, that would be of no use when writing the `types` contract.
- **Meta API (engineer's proposal):** `kind(h)`/`op(h)`, which read a node's kind and operator as numbers (and, for
  readability, `kind_code("name")`/`op_code("+")`), `map_keys(m)`, which gives a table's keys in insertion order, and
  `parent(h)`, which gives the parent node.
- **Diagnostic clean-up:** the detail texts of contract errors move from inside `erkin_meta` and `erkin_core` to named
  constructors in `diag.rs` (the CLAUDE.md rule). The codes do not change.
- **Speed measurement:** a repeatable, optionally run test that measures the meta-VM's steps per second.

**Not** in this stage: deriving names by string concatenation (`new_name` is enough; if a real need is seen in M4-2),
a contract with only a `parse` hook (writing an empty `lower` is enough), `replace` returning a new handle (`h` already
points at the new node; written in the documentation).
