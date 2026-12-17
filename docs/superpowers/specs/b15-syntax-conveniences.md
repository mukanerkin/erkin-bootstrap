# Step 1.5 — Syntax conveniences — design

Date: 2026-12-12 · Status: **approved by the user** (2026-12-12) · **Step 1.5 complete** (2026-12-13, `33957cc`)

> **Status.** CHIP-8, `ada_calc`, `c_counter`, `lib/text`, `lib/args` were rewritten with the new features; the
> behaviour did not change on either target. Before/after and the places where it is not enough:
> [b15-before-after.md](b15-before-after.md).

Parent documents: [uncle-design/](uncle-design/README.md) (§8.1 capability ladder), [b1-today-and-library.md](b1-today-and-library.md),
the language as it is today [docs/spec.md](../../spec.md).

## 1. Why

In Step 1, four sessions (the library, 13 high-level projects, 8 assembly projects, CHIP-8) independently wrote
down the same gaps: no character literal (`58` instead of `':'`), no `break`/`continue`, no named constant, no
`switch`, initial-value lists on a single line. The user (verbatim quote, in Turkish):
*"birisi `:` yazmak yerine `58` yazsın… bu gibi şeyleri kontratlara değil, çekirdek özelliklere eklemek gerekir."*
— "someone writing `58` instead of `:`… things like this need to be added to core features, not to contracts."

**Division (user decision):** literal spellings and basic syntax go **in the core**; constructs that add meaning and
may vary per project go **in contracts**.

| Feature | Where |
|---|---|
| Character literal `'a'` | core |
| Multi-line list | core |
| `const NAME = value` | core |
| `break` / `continue` | the `while`/`for` contracts (loops have been contracts since M3) |
| `match` | new contract |
| `enum` | new contract |

Out of scope: namespaces (`io.print`; it clashes with `e.field`, a separate design round), copying/returning structs
(step 2), compile-time computation (step 5), UTF-8 character literals.

## 2. The approved syntax

```erkin
const W = 64
pub const SIZE = 2048

static font: [u8; 10] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0,
    0x20, 0x60, 0x20, 0x20, 0x70,
]

enum Colour { Red, Green, Blue = 5 }

fn class_of(c: u8) -> u64 {
    match c {
        'a', 'e' => { return 1 }
        '0' => { return 2 }
        _ => { return 0 }
    }
}

fn find(p: *u8) -> u64 {
    let i: u64 = 0
    while i < SIZE {
        if p[i] == '\n' { break }
        i = i + 1
    }
    return i + Colour.Blue
}
```

## 3. Core

**Character literal.** `'x'` is an integer constant (`'a'` = 97); it is valid wherever an integer literal is and
falls under the literal rule of the `types` contract (`let c: u8 = 'a'`). The content is a single ASCII byte
(0x20–0x7E) or an escape: those of strings (`\n \t \\ \" \0`) and `\'`. An empty `''`, an unclosed literal, more
than one character and a character beyond one byte (multi-byte UTF-8, e.g. `'ü'`) are **E0071**; an unknown escape
is the existing E0003.

**Multi-line list.** In the bracketed lists the core reads — `static name[N] = [...]`, a typed `static` initial
value, `raw [...]`, `clobbers [...]` — line breaks and comments between `[` and `]` are ignored; a trailing comma is
allowed. The rule that a line break ends a statement still applies outside a list.

**`const`.**
- Top level only: `const NAME = value`, `pub const NAME = value`. Value: an integer literal, a character literal,
  `-literal` or the name of another `const` (a cycle is E0072). No operations (the core does no arithmetic).
- Can be used in expressions, and as the size in `static name[N]`, `let name[N]` and the type expression `[T; N]`.
- The core replaces `const` names by their values **before the hooks** and deletes the definitions: contracts never
  see a `const`, they see an integer literal in its place (so the `types` literal rule just works).
- Visibility follows the M5 rules (`pub`, `use`, E0058–E0061); file-private `const` names do not clash.
- Assignment and `&`: E0036 (the message names `const` too). Breaking the value rule, and `const` in a contract file:
  E0072.
- An unused `const` adds nothing to the binary; a value written with `const` produces the same binary as one
  written as a literal.

## 4. Contracts

**`break` / `continue`** — *the core reads, a contract gives meaning* (the `/`, `%` pattern from M4-1). The core
reads the `break` and `continue` statements and keeps them in the AST without giving them meaning. The `lower` hook
of the `while` and `for` contracts replaces the `break`/`continue` statements still standing in its own body with a
`goto` to its own labels (the inner loop is expanded first, so it has already taken its own statements). For this, a
single meta function: `meta.bind_jumps(block, break_label, continue_label)` (binds the `break`/`continue`s left in the
block to the labels; works in every hook). In `for`, `continue` returns to the condition after incrementing the
counter. A `break`/`continue` still standing after the hooks is **E0073** (outside a loop; hint: is the loop
contract in config?).

**`match`** (`contracts/match.erkin`):
- `match <expr> { <arm>… }`; arm: `pattern, pattern => { block }`; the default arm `_ => { block }` (at most one, at
  the end). Pattern: an integer literal, a character literal, `-literal`, a name (a `const` becomes a literal before
  the hooks) or `Name.Member` (an enum value).
- The expression is evaluated once and kept in a generated variable; the arms are checked in order with `==`; the
  first matching arm runs, no fall-through. Without `_`, nothing happens when nothing matches. For now only a
  statement.
- The same pattern written twice, `_` not at the end, or an empty `match` is E0045 (a contract diagnostic).

**`enum`** (`contracts/enum.erkin`):
- A top-level declaration: `enum Name { A, B, C = 5 }` (may be multi-line; `,` or a line break separates). Values
  start at 0; `= N` continues the next one from N+1. `N` is an integer literal or a character literal.
- Access `Name.A`: the `program` hook replaces `Name.A` field nodes with an integer literal. A `pub enum` is visible
  in other files (with `use`); a private enum belongs to its file (`file_of`/`is_pub`/`uses_file`, like structs in
  `types`).
- For now an `enum` name is not a type name. An unknown member, the same member twice or the same value twice is
  E0045.
- **Order:** `enum`'s hook must run before `types`: `contracts = [enum, types, …]` (otherwise `types` takes `Name.A`
  for a struct field). `lib/README.md` and `docs/spec.md` say so.

## 5. Completion criterion

- `tests/books/zig_chip8`, `tests/books/ada_calc`, `tests/books/c_counter` (and `lib/text.erkin`, `lib/args.erkin`)
  are rewritten with these features; every book example and test passes unchanged on both targets.
- `docs/superpowers/specs/b15-before-after.md`: the same code fragments before and after, side by side.
- Every existing program that does not use these features produces a byte-identical binary.

## 6. Left to the implementer

- The internal walk of `bind_jumps`; rule: statements bound by an inner loop are not bound again.
- The variable and label names `match` generates (`new_name`/`new_label`).
- The exact wording of diagnostic texts.
