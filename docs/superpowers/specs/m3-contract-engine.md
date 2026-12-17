# M3 — Contract engine — design

Date: 2026-12-11 · Status: **approved by the user** (2026-12-11)

Parent document: [uncle-design/04-contract-model.md](uncle-design/04-contract-model.md) (§4).
This document makes §4 concrete for M3; if it conflicts with §4, §4 wins and the conflict is written down here.

> What is marked "user decision" was said by the user; "engineer's proposal" is written with its rationale and is
> open to objection.

---

## 1. Purpose and completion criterion

`while` and `for` leave the core and become **contracts**; the core does not change, the language grows per
project.

M3 counts as done if:

1. `contracts/while.erkin` and `contracts/for.erkin` (shipped with the installation) are written in Erkin, and a
   project that says `contracts = [while, for]` uses them to write `fib` with `while` and a sum with
   `for i in 0..10`, and gets the right result. A `while` inside a nested `for` works. Two separate
   `for i in ...` loops in the same function work (in the core a name is declared once; the `for` contract uses
   `meta.declared(i)` to generate an assignment instead of `let` in the second loop).
2. `while` not listed in config → E0006 + hint: *"no contract recognises the `while` syntax; did you forget to add
   it to the `contracts` list in config.erkin?"*
3. A contract that is listed but not used **adds not a single byte to the binary**: the same program produces a
   byte-identical binary with `contracts = []` and with `contracts = [while, for]`.
4. A project's `while extends while` extends the installation's; `base.lower(form)` calls the lower one; the chain
   is visible in the output of `uncle check`.
5. A contract using `syscall`/`raw`/`argc`/`argv` at compile time, an infinite loop in it, a wrong handle kind —
   each is rejected with the contract's name.

## 2. Approach (user decision)

**The meta-VM interprets the core IR.** Contract code goes the same way as application code: parse → `lower` →
`ir::Module`. A new `erkin_meta` crate executes this IR step by step. `meta.*` calls lower to a single new IR
instruction. Rationale: the language's meaning stays in one place (the code generator + an interpreter of the same
IR), and no second implementation of the language is written; the same VM will later also carry `uncle run`'s
`@script` interpretation mode.

Eliminated: a separate AST-walking interpreter (the meaning would be written in two places — the old project's
debt), compiling the contract natively and running it in a subprocess (carrying handles and sandboxing are complex).

## 3. The contract file — engineer's proposal (the concrete form of §4.3–4.4)

```erkin
// contracts/for.erkin
@metal

contract for {
    keywords [for]
    uses [while]                       // optional: to use while in the contract's code

    parse(cur) {
        let i    = meta.parse_ident(cur)
        meta.expect_word(cur, "in")
        let from = meta.parse_expr(cur)
        meta.expect_symbol(cur, "..")
        let to   = meta.parse_expr(cur)
        let body = meta.parse_block(cur)
        let f = meta.list()
        meta.list_push(f, i)
        meta.list_push(f, from)
        meta.list_push(f, to)
        meta.list_push(f, body)
        return f
    }

    lower(form) { ... }                // returns a block of core statements
    fn helper(x) { ... }               // free helper functions
}
```

- A file has exactly one `contract` declaration; the header:
  `contract <name> [extends <name> | extends "<path>"] { ... }`.
- The order in the body is free: `keywords [..]`, `uses [..]`, `parse(cur) {}`, `lower(form) {}`, `fn name(..) {}`.
  `parse` and `lower` at most once each.
- `contract`, `extends`, `keywords`, `uses`, `meta.`, `base.` are meaningful **only in a contract file**. In
  application code `meta.x(...)`/`base.x(...)` → E0040.
- The lexer produces `Op(".")` / `Op("..")` for `.` and `..` (today `Other('.')`). The parser reads the forms
  `meta.<name>(...)` and `base.<name>(...)` as qualified calls; `<name>` may be a keyword (`meta.return`,
  `meta.let`). In application code `.` carries no meaning anywhere else (E0006).
- If `parse` is not written, the default form: `<word> <expr> { <block> }` → a list `[expr, block]` (`while` fits it).

## 4. Extension (user decision, 2026-12-11)

- No `extends` + the same name → **override**: the lower one is shadowed completely.
- `extends X`:
  - If X is the contract's **own name**, the search starts **one tier below** its own (project → user →
    installation); the chain has at most three rings, and a cycle is impossible.
  - If it is another name, the normal search order; a quoted path → exactly that file.
- A hook that is not written (`parse`, `lower`) is inherited; one that is written replaces it and can call the lower
  one with `base.parse(cur)` / `base.lower(form)`. `keywords` are inherited and new ones can be added. Helper `fn`s
  are not inherited (each contract sees its own helpers).
- If a contract uses its own name with `uses` → E0048 *"cannot use itself; did you mean the lower one? write
  `extends`"*.

## 5. Contract search (user decision + engineer's additions)

Config: `contracts = [while, for, "vendor/x.erkin"]`. A name → searched for; a quoted path → relative to the project
root, exactly that file, no search.

The order for a name:

1. `<project>/src/contracts/<name>.erkin`
2. `$ERKIN_HOME/contracts/<name>.erkin` (otherwise `~/.erkin/contracts/<name>.erkin`; on Windows
   `%USERPROFILE%\.erkin`)
3. installation: `$UNCLE_CONTRACTS_DIR` (for tests and development), otherwise
   `<directory of the uncle binary>/contracts/<name>.erkin`

If not found, E0046, listing the three paths searched. `uses` is resolved in the same order. A dependency cycle is
E0049. The `@layer`s of contract files take part in the layer rule (§4.5.1: the tree = source + contracts).

**Visibility:** on success `uncle check` prints the resolved contracts with their chains:

```
ok: p
contract while → src/contracts/while.erkin ⟶ /usr/local/uncle/contracts/while.erkin
contract for   → /usr/local/uncle/contracts/for.erkin
```

## 6. Flow

1. The config is read and the contract list is resolved (chains + `uses`); each contract file is parsed and lowered
   to IR as a **contract module**. The word table is built (inherited words included). If a core keyword is owned,
   E0043; if two contracts own the same word, E0044 (naming both).
2. The application source is parsed. When a name **from the word table** is seen at the start of a statement, the
   parser hands parsing over: the VM runs `parse(cur)`, then immediately `lower(form)`. The returned block of core
   statements is **expanded in place** into the surrounding statement list. `meta.parse_block` reads the body with the
   core parser; other contract forms inside the body are expanded the same way (nesting works).
3. The result is entirely core AST; `lower` and code generation continue as in M2. **Contract code never enters the
   binary.**

Names in the word table cannot be variable/function names in an application (E0008).

## 7. Meta API v1 — engineer's proposal

All values are words; AST pieces are **handles** (0 = empty). Every call checks its argument kinds at run time; a
wrong kind → E0050 (contract name + `meta.` function + expected kind). String arguments are core string literals
(NUL-terminated in VM memory).

| Group | Call | Returns |
|---|---|---|
| reading | `parse_expr(cur)` · `parse_block(cur)` · `parse_ident(cur)` | expression · block · name |
| | `expect_word(cur, "in")` · `expect_symbol(cur, "..")` | 0 (on mismatch E0005, in the user's source) |
| | `peek_word(cur, "else")` | 1/0, does not consume |
| context | `declared(name)` | 1/0: whether this name was declared **earlier** in the function being expanded, as a parameter or `let` |
| building | `int(v)` · `name(name)` · `binary("<", a, b)` · `call("f", list)` | expression |
| | `let(name, expr)` · `assign(name, expr)` · `expr_stmt(expr)` · `label(label)` · `goto(label)` · `if_not_goto(expr, label)` · `return(expr)` | statement |
| | `block()` · `block_push(block, stmt_or_block)` | block (inner blocks are flattened) |
| names | `new_label()` · `new_name()` | label · name (contains `$`, which the user cannot write; no clashes) |
| list | `list()` · `list_push(l, x)` · `list_get(l, i)` · `list_len(l)` | — |
| error | `error(handle, "message")` | does not return; E0045, with the handle's source location |

`binary`'s operator string is one of the core's operators (`+ - * & | ^ << >> == != < <= > >=`).

## 8. Meta-VM — engineer's proposal

- A new crate `erkin_meta` (depending on `erkin_core`). One instruction is added to `ir::Inst`:
  `Meta { func: MetaFn, args: u32 }`. The code generator never sees this instruction (in application code `meta.`
  is E0040); an `unreachable!` arm in the code generator.
- Memory: a linear, growable byte array per contract — strings, statics and call frames live there; `&x` and
  `load/store` work.
- **At load time** the contract module is scanned: `Syscall`, `Raw`, `Argc`, `Argv` → E0041 (with the location, in
  the contract file). This check is not repeated at run time.
- Step limit: 10 000 000 IR instructions per single hook call → E0042.
- Division by zero → an E0045-like diagnostic (with the contract's name), not a crash.

## 9. Diagnostic codes (new)

| Code | What |
|---|---|
| E0040 | `meta.`/`base.`/`contract` outside a contract file |
| E0041 | a contract cannot use `syscall`/`raw`/`argc`/`argv` at compile time |
| E0042 | a contract exceeded the step limit |
| E0043 | a core keyword cannot be owned |
| E0044 | two contracts own the word |
| E0045 | the contract's own error (`meta.error`, division by zero in the VM) |
| E0046 | contract not found (the paths searched) |
| E0047 | `extends` target not found |
| E0048 | a contract `uses` itself |
| E0049 | `uses` cycle |
| E0050 | wrong handle kind in a meta call |

A core error arising in code expanded by a contract (e.g. an undefined name) points at the location in the user's
source, and *"(in code expanded by the `while` contract)"* is appended to its message. E0022 goes away.

## 10. A small extra job

When rodata is empty, no zero-sized `PT_LOAD` is written to the ELF (a wrinkle seen while closing M2).

## 11. Outside M3 (deliberately)

- The `program(prog)` hook → M4 (its first customer is type checking).
- Extensions inside expressions (`x[i]`, `a.b()`, `x: u32`) → M4.
- `provides` / `forbid`, profiles, the layers' prohibition tables → M5.
- Stripping unreachable functions → with the first contract that carries run-time code.
- The `@script` interpretation mode (`uncle run` working with the VM) → a separate job.

## 12. Left to the implementer

The meta-VM's internal structure (interpretation loop, frame layout), the structure of the handle arena, how the
contract module and `base.` calls are linked, the exact wording of diagnostic texts.
