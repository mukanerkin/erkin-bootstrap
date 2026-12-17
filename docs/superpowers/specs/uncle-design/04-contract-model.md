# Erkin and uncle — design: §4 Contract model

> A section of the approved design document. Index: [README.md](README.md)

## 4. Contract model

### 4.1 The chosen approach

Three paths were evaluated:

| Path | What | Why it was / was not chosen |
|---|---|---|
| 1. Template | A contract is a pattern → replacement recipe | Cannot do work that needs computation (field offsets, vtables, type checking, optimisation) |
| **2. Erkin code that runs at compile time** | A contract is a set of Erkin functions that take AST/IR and return core AST/IR; uncle runs them in a small interpreter of its own (the meta-VM) | **The user's choice.** It can do everything; it truly meets the "no black box" vision |
| 3. Hybrid | Simple transformations as templates, the rest as functions | Eliminated; it means learning two mechanisms. If templates are needed later, they can be written as a contract themselves |
| (old) Compiler plug-in | A contract writes bytes into the compiler | The model that blocked the old project; eliminated for good |

### 4.2 The three points a contract can attach to

```
source ─► parser ─► generic AST
                      │
                      ▼  [CAPABILITY contracts: syntax → core]
                   core AST ─► core IR
                                  │
                                  ▼  [OPTIMISATION contracts: IR → IR]
                               core IR
                                  │
                                  ▼  [TARGET: architecture + OS + file format]
                               machine code + ELF
```

1. **Capability contract** — lowers a new construct (`while`, `struct`, `class`,
   type annotations) to core constructs.
2. **Optimisation contract** — takes core IR and returns equivalent, faster/smaller
   core IR (constant folding, `/2` → shift, dead code…). Register allocation is the
   target's job (§4.4.1).
3. **Target** — see §4.6; inside uncle at first, opened to contracts later.

### 4.3 What a contract looks like — engineer's proposal

A contract is a `.erkin` file that lives in the project's `src/contracts/`
directory (or in the installation's shared `contracts/` directory). It is written
in core Erkin and uses the **meta API** that uncle provides:

```erkin
// contracts/while.erkin
// Lowers `while cond { body }` to a label + conditional jump.
@metal

contract while {
    // The parser calls this function when it sees the form `while ... { ... }`.
    lower(form) {
        let cond = meta.form_expr(form, 0)
        let body = meta.form_block(form, 0)
        let top  = meta.new_label()
        let end  = meta.new_label()
        return meta.seq(
            meta.label(top),
            meta.if_not_goto(cond, end),
            body,
            meta.goto(top),
            meta.label(end))
    }
}
```

- Because the core is untyped, AST/IR nodes are carried in the meta-VM as
  **handles** (one word); the `meta.*` functions are built-in calls implemented on
  uncle's Rust side. So writing a contract needs no new feature in the core.
- Contract code runs **at compile time**; what it produces goes into the program,
  the contract's own code does not. (An unused feature does not bloat the binary.)
- A contract can also have a **runtime** part (e.g. a heap allocator): these are
  core functions the contract adds to the program, and they enter the binary only
  if used.

### 4.4 An agnostic parser — engineer's proposal

So that a contract can add new syntax, the parser knows the meaning of no keyword.
When it sees a word the core does not recognise at the start of a statement, it
**hands parsing over to the contract that owns that word**: the contract receives
a **token cursor** and reads its own form itself with the meta API's helpers:

```erkin
contract for {
    keywords [for]
    parse(cur) {
        let var  = meta.expect_ident(cur)
        meta.expect_word(cur, "in")
        let from = meta.parse_expr(cur)
        meta.expect_symbol(cur, "..")
        let to   = meta.parse_expr(cur)
        let body = meta.parse_block(cur)
        return meta.form(var, from, to, body)
    }
    lower(form) { ... }
}
```

So continuation words and delimiters such as `} else {`, `catch`, `in`, `..` are
known by the contract, not the parser. Core code inside an expression or block is
still read by the core parser (`meta.parse_expr` / `meta.parse_block` call it).
If a contract does not write `parse`, the default form is used:
`<word> <expr>? { <block> }` (`while x < 10 { ... }` fits it).

The example `for` contract's form is `for i in 0..10 { }` — but this is only the
choice of the example that ships with the installation; anyone can write a C-style
`for` contract.

The word **ownership** rule:

- If no contract owns it → diagnostic: *"no contract recognises the `while` syntax;
  did you forget to add it to config.erkin?"*
- If two contracts own the same word → diagnostic, naming both.

For extensions inside expressions (`a.b()`, `x[i]`, the type annotation `x: u32`)
the core grammar **reads these forms but does not give them meaning**; a contract
gives the meaning, and if none does, a diagnostic. Their details are settled in M4.

### 4.4.1 The world a contract sees — engineer's proposal

- **Node by node and program-wide, both.** A contract has three hooks:
  - `parse(cur)` — reads the form;
  - `lower(form)` — lowers one node;
  - `program(prog)` — runs once over the whole program after lowering.

  Type checking and optimisation use the `program` hook. `lower` is not alone
  either; through the meta API it can query the context: the names in scope, a
  name's definition, the contract's own record table (`meta.state_get/set`,
  separate per contract). This lets the `struct` contract record definitions and
  find field offsets at use sites.
- **The core IR is target-independent.** Optimisation contracts run on this IR.
  **Register allocation is not an IR job**: it belongs to the target layer and,
  until the target is opened to contracts (M6), lives in the Rust code generator.
  M5's example contracts are the target-independent ones: constant folding,
  strength reduction (`/2` → shift), dead code.
- **Contract code is core Erkin, and it can use other contracts.** A contract can
  say `uses [while]` and use `while` in its own code. uncle loads contracts in
  dependency order; a cycle is diagnosed. The contracts at the bottom of the
  dependencies (such as `while`) are written in the core alone.
- **What happens in the meta-VM:**
  - `load*`/`store*` work in the VM's own protected memory. There is one memory
    area per contract, which grows as needed.
  - Structures such as lists and tables come ready-made as handles in the meta API
    (`meta.list_new/push/get/len`, `meta.map_*`). So a contract author does not
    need to build their own heap.
  - `syscall` and `raw` are **forbidden** at compile time and are diagnosed. A
    contract cannot reach the file system or the network; builds stay reproducible.
  - There is a step limit against infinite loops. When the limit is exceeded, a
    diagnostic names the contract.

### 4.5 Profile and config — engineer's proposal

- **`src/config.erkin`** is the project's single settings file, and it states
  **explicitly** which profile, which contracts and which target it uses:

  ```erkin
  layer     = metal
  target    = x86_64-linux-elf
  profile   = none
  contracts = [while, for]
  ```

- **Profile** = a ready-made bundle of contracts + settings. It is a `.erkin` file
  (`profiles/blockchain.erkin`) that states which contracts it brings, which
  optimisations it enables and what it forbids (e.g. "no dynamic memory").
  `profile = none` brings nothing.
- **Precedence** (user decision, carried over from the old project):
  `profile < config < command`. `with key:value` on the command line overrides all
  of them (the B0 form).
- Contract search order: `src/contracts/` → the installation's `contracts/`
  directory. A contract that cannot be found → diagnostic.
- **Merging:** config's `contracts` list is **added** to the profile's; to remove a
  contract that comes from the profile, use `exclude = [...]`. For single-valued
  settings (`layer`, `target`) config overrides the profile.
- **Prohibitions:** every contract declares the capabilities it provides
  (`provides [heap]`). A profile says `forbid = [heap]`. If a contract that
  provides a forbidden capability enters the project (directly or through a `uses`
  chain), uncle rejects it, naming both: the profile and the contract. uncle does
  the checking, and the prohibition rests on a declaration; the code is not
  inspected.

### 4.5.1 Layers (user decision, 2026-12-11)

- Order: `@metal < @sys < @app < @script`. Rule:
  `config.layer ≥ the highest @layer in the tree (source + contracts)`.
- What each layer allows and forbids is **not a separate mechanism**: a layer
  declares its prohibitions through the profile's `forbid` mechanism (e.g.
  `@app` → `forbid = [raw, syscall]`; `@metal` → nothing).
- **M1–M2:** only the ordering is checked.
- **After M3:** once the contract mechanism has settled, the layers' prohibition
  tables are filled in.

### 4.6 The target layer — engineer's proposal

The user's vision was "a new architecture = a new file" (`arch/*.erkin` in the old
project). In this document, at first, **the instruction encoder and the ELF writer
are written inside uncle, in Rust**. Rationale:

- This is the most error-prone and most mechanical layer; building a solid
  reference in Rust with byte-level tests is cheap.
- Putting the target in a contract while there is no meta-VM yet would push the
  first "hello world" behind M3.

Opening the target to contracts (so architecture/OS/format files can be plugged in
without recompiling uncle) is handled in M6 as a separate decision.
