# The Erkin language definition (Step 0)

This document describes the language **as it is today**. For the rationale and future plans see the
[design document](superpowers/specs/uncle-design/README.md) (§5 core language: `05-core-language.md`, §6 uncle: `06-uncle.md`).
Everything not described here is **rejected with a diagnostic**; it is never silently ignored.

## Source and project

- Project: `src/<name>.erkin` (entry), the other `src/**/*.erkin` files (M5, B1; see **Multi-file projects**),
  `src/config.erkin`, `src/contracts/` (project contracts), `tests/*.erkin`.
- `config.erkin`: `layer`, `target = x86_64-linux-elf | vm` (B0, see **Running in the meta-VM**), `profile = none | <name>` (B2, see **Profiles**), `memory = region | alloc` (Step 4.5, see **Profiles**), `contracts = [name, "path.erkin", ...]` (optional contracts, see Contracts).
- At most one `@metal | @sys | @app | @script` line at the top of a file. The layer is **per file** (M5).
  The config layer cannot be lower than the highest layer of the files (and contracts) (E0011; the diagnostic
  points at that file). `uncle compile ... with layer:X` overrides the config.
- Comment: `//` to the end of the line. Statements end at the end of the line; two statements on one line is E0005.

## Syntax (the M2 core)

Keywords: `fn let return if else label goto static raw clobbers as use pub const break continue`
(the last three are B1.5).

```
static buf[256]            // top level; a byte buffer in BSS, name = address
static t[4] = [1, 2, 3]    // with an initial value (M5): in the data segment, missing bytes zero
const W = 64               // named constant (B1.5): substituted at compile time; `pub const` too
use a, b/c                 // at the top of a file (M5; directory paths B1), see Multi-file projects
pub fn f() { ... }         // visible to other files (M5); `pub static` too
fn name(p1, p2) { ... }    // function; main must have no parameters
let x = expr               // local definition
x = expr                   // assignment
return expr
if c { ... }               // c != 0 is true
if c { ... } else { ... }  // `else` on the same line as the closing `}`
if c { ... } else if d { ... } else { ... }
label top                  // label: function-scoped
goto top                   // forward or backward; jumping out of an if block is allowed
raw [0x0f, 0x31] clobbers [rax, rdx]   // raw bytes; clobbers is mandatory
let buf[64]                // local buffer (M4-1): 64 bytes on the stack, zeroed; name = address
expr                       // expression statement
break                      // leave the loop (B1.5; `while`/`for` give it its meaning)
continue                   // go to the loop's next round (B1.5; same)
```

There is no loop construct in the very bottom of the core; loops are written with `label`/`goto`/`if` or with `while`/`for`,
which since step 4.5 are core features that are always on (below). A word of an optional contract that is not
listed in the config is rejected with E0006 and a hint: *did you forget to add it to the `contracts` list in
config.erkin?* (The type forms and operators of the table below are given meaning by `types`, which is always on
now, so E0052/E0053/E0006 for them appear only if a program hook leaves one standing.)

### The core reads, a contract gives meaning (M4-1)

The core **reads the following forms and keeps them in the AST but gives them no meaning**. Their meaning is
given by a contract's `program` hook (the `types` contract in M4-2). Each one still standing after the hooks
have finished is rejected by name, at its own location:

| Form | Where | Without a contract |
|---|---|---|
| `name: T` | `let x: u32 = 1`, `let x: u32` (no value), parameter `fn f(a: u32)`, `static s: u64` | E0052 |
| `-> T` | function signature, after `)`: `fn f(a) -> u64 { … }` | E0052 |
| `e.name` | expression; assignment target `e.name = v` | E0053 (`.` field access) |
| `e[i]` | expression; assignment target `e[i] = v` | E0053 (`[]` index) |
| `e as T` | expression | E0053 (`as` conversion) |
| `&name.f`, `&name[i]`, `&name.f[i].g` | expression: field/element address (M4-3) | E0053 (`&` field/index address) |
| `a / b`, `a % b` | binary operator | E0006 |
| top-level contract word (`sabit X = 1`) | file level; read by the contract's `parse` hook | E0054 (word and contract) |
| `break`, `continue` (B1.5) | statement; ends at the end of the line or `}` | E0073 (outside a loop; `while`/`for` hint) |

Type expression: `T := name | *T | [T; N]` (N an integer literal). New tokens `:`, `->`, `;` (only inside
`[T; N]`), `.`, `[`, `]`. The hints say *did you forget to add `types` to the `contracts` list in config.erkin?*
`&` takes a name or a field/index chain starting with a name (`&a.b[2]`); a contract gives the chain its meaning;
only the plain `&x` is meaningful in the core. `a.f(…)` (a method call) does not exist in the core (E0006). In a
contract file `meta.x(…)`/`base.x(…)` work as before; the `0..10` range (the for contract) does not count as `.`
field access.

### Expressions and precedence

Integer (decimal, `0x…`, `0b…`; u64 limit), character literal (`'a'`, B1.5; below), string (`"…"`;
escapes `\n \t \\ \" \0`), name, call, `&name`, parentheses. Operator precedence, **lowest to highest**:

| Level | Operators | Note |
|---|---|---|
| 1 | `\|\|` | logical or, short-circuit (M4-1b) |
| 2 | `&&` | logical and, short-circuit (M4-1b) |
| 3 | `== != < <= > >=` | **do not chain** (`a < b < c` is E0005); produce 0/1 |
| 4 | `\|` | |
| 5 | `^` | |
| 6 | `&` | |
| 7 | `<< >>` | |
| 8 | `+ -` | |
| 9 | `* / %` | `/ %` are only read (above) |
| 10 | `e as T` | from the left, repeatable: `-x as u32` = `(-x) as u32` |
| 11 | unary `-` `~` `&name` | `&name.f`, `&name[i]`: the address of the whole chain |
| 12 | postfix `e.name` `e[i]` | tightest |

Operators of the same level associate to the left. This differs from C: the bit operators bind tighter than
comparison, so `a & 1 == 0` means `(a & 1) == 0`; and `a < b && c < d` is `(a < b) && (c < d)`.
`/` and `%` are read but a contract gives them their meaning (otherwise E0006). `!` does not exist in the core
(E0006); write `x == 0`.

**`&&` and `||` (M4-1b):** the result is 0 or 1 (every non-zero value is true). They short-circuit: in `a && b`
if `a` is 0, and in `a || b` if `a` is non-zero, `b` is never evaluated (and has no side effects). They are valid
everywhere in an expression (call argument, `let`, `return`, nested parentheses) and carry the same meaning in
contract code. The token is read by longest match: `a&&b` is logical and; a bitwise and with an address-of needs
a space: `a & &x`.
The core does no optimisation: there is no constant folding, `2 + 3` is added at run time
(`len("…")` is a property of the string literal, not an exception).

### Character literal, `const`, multi-line list (B1.5)

**Character literal.** `'x'` is an integer literal (`'a'` = 97, `'\n'` = 10); it is valid wherever an integer
literal is (a `static` initial value, `raw`, a `match` pattern, a `const` value) and falls under the literal rule
of the `types` contract (`let c: u8 = 'a'`). The content is a single printable ASCII byte (0x20–0x7E) or an
escape: those of strings (`\n \t \\ \" \0`) and `\'`. There is no `\r`, `\v`, `\f`, `\xNN` (E0003). An empty
`''`, an unclosed literal, more than one character, a character beyond one byte (`'ü'`) or a non-printable byte
(a literal tab) is **E0071**, located at the opening quote. A `'` inside a string is not affected.

**`const`.** Top level only: `const NAME = value`, `pub const NAME = value`. The value is an integer literal, a
character literal, `-literal` or the name of another `const`; there are no operations (the core does no
arithmetic). Anything else, a `const` cycle, or `const` in a function body or in a contract file is **E0072**.
- Use: in an expression, and as the size in `static name[N]`, `let name[N]` and the type expression `[T; N]`
  (the size must be a `const` with a value greater than zero; otherwise E0039).
- The core replaces `const` names by their values **while merging, before the `program` hooks**, and deletes the
  definitions: `program` hooks never see a `const`, they see a literal in its place (`-literal` as `unary` `-` +
  `int`). `parse`/`lower` hooks see the name (`name`), because they run while the source is being read; the
  value is substituted afterwards.
- Visibility follows the M5 rules (`pub`, `use`, E0058–E0061); file-private `const` names do not clash with those
  in other files. A clash with a local name is E0008. Assignment and `&` are **E0036** (the message names `const`).
- An unused `const` adds nothing to the binary; a value written with `const` produces **the same binary** as one
  written as a literal.

**Multi-line list.** In the bracketed lists the core reads (`static name[N] = [...]`, a typed `static` initial
value, `raw [...]`, `clobbers [...]`) line breaks and comments between `[` and `]` are ignored; a trailing comma
is allowed. Outside a list, a line break still ends a statement.

```
const FONT_SIZE = 80
static FONT: [u8; FONT_SIZE] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0,   // 0
    0x20, 0x60, 0x20, 0x20, 0x70,   // 1
    …
]
```

### Meanings

- The single value type is a 64-bit integer; a string's value is a rodata address (NUL-terminated).
- **Unsigned meaning:** `+ - * & | ^ ~ - >> << < <= > >=` are all unsigned.
  `(0 - 1) < 1` is **0** (0 - 1 = 2^64 - 1). The signed ones are written by name:
  `slt(a,b)`, `sle(a,b)`, `sar(a,n)`, `sdiv(a,b)`, `srem(a,b)`. `slt(0 - 1, 1)` is **1**.
- A comparison produces 0/1 with `cmp` + `setcc` and emits no branch.
- **Shift mask:** the amount is masked modulo 64 by the x86 rule (`n & 63`): `1 << 64 == 1`,
  `1 << 65 == 2`. `>>` is logical (`(1 << 63) >> 63 == 1`); the arithmetic one is `sar`.
- **Division by zero:** `udiv urem sdiv srem` dividing by 0 at run time is a CPU trap (SIGFPE);
  the compiler does not check. `uncle run` reports it with exit code **136** (128+8).
- `load8/16/32/64(addr)` read little-endian and **zero-extend** (`load8` turns a 0xFF byte into 255).
  `store8/16/32/64(addr, v)` write the low bytes of `v` and **produce no value**; using one inside an
  expression is E0034.
- `&x` is the stack address of a local (or parameter). A `static` name is already an address: it cannot be
  assigned and `&` cannot be taken of it (E0036).

### Built-in names

They are not keywords, but cannot be defined as a user function or variable (E0008):
`syscall len load8 load16 load32 load64 store8 store16 store32 store64 udiv urem sdiv srem sar slt sle argc argv call fadd fsub fmul fdiv fsqrt flt fle feq itof ftoi`.

- `syscall(nr, a0..a5)`: a Linux syscall, returns `rax` (at most 6 arguments, E0014).
- `len("…")`: the **byte** count of a string literal (`len("ü")` = 2). Takes only a string literal (E0013).
- `&f` (B3), where `f` is a function name (own file, or a `pub fn` of a file that was `use`d): the function's
  address (`u64`), not assignable.
- `call(p, a0, …, an)` (B3): an indirect call of the function at address `p` with the arguments; the result is
  the callee's result. At most 6 arguments (E0014), like a direct call. The core is untyped and does not know
  the callee's arity: **native** code with a wrong address or a wrong argument count is undefined (usually exit
  139); on `target = vm` a `call` to an address that is not a function start is **E0076** and one with n
  arguments to a function that takes m is **E0077**. Native code is `call r64` (`FF /2`); W^X is unaffected.
  The `types` contract type-checks it (below).
- **Floats (B4).** A float literal is `digits.digits[e|E[+|-]digits]` (`1.5`, `6.02e23`, `1.0e-3`); its value is
  the correctly rounded binary64 bit pattern, held in an ordinary 64-bit word (the core stays untyped). `1.`,
  `.5`, `1e5`, `1.e5` and a literal that overflows to infinity are **E0080**; a float literal in `raw`, a byte
  `static` initializer or a `match` pattern is **E0081** (`match` reports it through `meta.error`, so it shows as
  E0045 with `E0081:` at the start of the message). It is valid in expressions and as a `const` value; contracts
  see it as node kind `float` (code 34, `int_value` is the bit pattern). The built-ins work on such words:
  `fadd fsub fmul fdiv(a, b)`, `fsqrt(a)` (IEEE, round to nearest even), `flt fle feq(a, b)` (1 or 0; a NaN
  operand gives 0; `feq(0.0, -0.0)` is 1), `itof(i)` (signed 64-bit integer → binary64) and `ftoi(x)` (truncates
  toward zero; NaN or out of range gives `0x8000000000000000`). Native code uses SSE2 (`movq`, `addsd`, `subsd`,
  `mulsd`, `divsd`, `sqrtsd`, `ucomisd`, `cvtsi2sd`, `cvttsd2si`) with the default MXCSR, so division by zero
  gives ±infinity and never traps. `target = vm` gives the same bits, NaNs included: a NaN made from non-NaN
  operands is `0xFFF8000000000000`, and a NaN operand is returned quieted (first NaN operand first). `-1.5` is
  the core's unary minus on a word, so it is only meaningful with the `f64` type of the `types` contract.
- `argc()`: the number of command-line arguments (including the program name; 1 for an empty call).
- `argv(i)`: the address of the NUL-terminated string of argument `i`.
- `raw [b, …] clobbers [r, …]`: the bytes are embedded as they are (0..=255, otherwise E0037). The clobbered
  registers are declared; an unknown one, or `rsp`/`rbp`, is E0038 (the frame relies on them).
  `raw` code must not rely on where parameters or locals live: the native target passes the first six arguments of an
  Erkin call in registers (`rdi rsi rdx rcx r8 r9`) and keeps them in the callee's frame, and that layout may change.
- `static name[N]`: N an integer literal greater than zero (E0039); zeroed in BSS.
- `static name[N] = [b0, b1, …]` (M5): a static with an initial value. Each element is an integer literal
  0..=255, and the element count cannot exceed N (both E0064, located at the overflowing element); missing bytes
  are zero, and the empty list `[]` is valid. The values live in the binary's **data segment** (loaded from the
  file, `R|W`); it is writable, and the name is still an address. The list can span several lines (B1.5, above).
  The typed form is given by the `types` contract (below).
- `let name[N]`: ⌈N/8⌉ consecutive local slots on the stack; `name` is the lowest address and **8-aligned**. It is
  zeroed at the point of declaration; again in a loop and on every function entry. N must be an integer literal
  greater than zero or a `const` (E0039). Like `static`, the name is already an address: it cannot be assigned
  and `&` cannot be taken of it (E0036). It works in the meta-VM too (`let t[16]` + `load64`/`store64` in
  contract code).

## Multi-file projects (M5)

```
// src/object.erkin
@sys
use digest, file

pub fn object_write(path: *u8) -> i64 {
    let h = digest_compute(path)       // a pub function of the `digest` file
    return helper(h)
}

fn helper(h: u64) -> i64 { ... }       // visible only in this file
```

**Project layout.** A project consists of the `.erkin` files under `src/`, **subdirectories included** (B1);
`src/config.erkin` and `src/contracts/` at the root are excluded. **Module name = the path relative to `src/`**,
without the extension and separated by `/` (`src/object.erkin` → `object`, `src/third_party/foo/bar.erkin` →
`third_party/foo/bar`). Every file and directory name must follow the identifier rule; a non-`.erkin` file, or a
file/directory whose name is not an identifier, is rejected with E0063 (the path is in the message). The entry
file is `src/<project>.erkin`, so the project name is an identifier too (`uncle new` rejects any other name with
E0032 and suggests `_` instead of `-`). When compiling, **every** file under `src/` is parsed and checked (unused
ones included); a single-file project produces, byte for byte, the same binary as in M4.

**`use a, b/c`.** At the top of the file, after the `@layer` lines, at most one line (otherwise E0055; inside a
function, E0055 too). An item has the form `name ('/' name)*`, with `/` written directly against the parts; `..`,
an empty part (`a//b`), a leading or trailing `/`, and spaces between parts are E0055. The path is **always**
resolved relative to the project's `src/` root (not the directory of the file that wrote it): the same `use`
line points at the same file in every file. A file that `use`s itself is E0057. Cycles are allowed (`a` can use
`b` and `b` can use `a`; recursion across files works).

**Selective `use` (Step 4.5).** `use math { sqrt, sin }` makes only the listed names of `math` visible from this
file (naming hygiene: a reader sees where a name comes from, and two libraries may export the same name; output
size does not depend on it, because only reachable code is emitted). `use math` still makes every `pub` name
visible. Items are separated by commas as before and may be mixed on one line: `use io, math { sqrt }`. A listed
name that the module does not export (`pub`) is **E0083** (the name and the module are in the message, the position
is the name in the list); an empty list `use math { }` is **E0084**; a `pub` name of `math` that was not listed is
the unknown-name diagnostic **E0058** with the hint "`math` exports it, but the `use math { … }` line does not list
it". The list is on one line; paths (`use a/b { x }`) take the same form.

**Qualified names (Step 4.5).** The library's name may prefix any of its `pub` names: `math.sqrt(x)`, `math.PI`,
`math.counter`, `&math.sqrt`, `math.counter = 5`, and in type positions `let p: geom.Point`, `*geom.Point`,
`e as geom.T`. A reader sees where a name comes from, and two libraries may export the same name.

- `use math` makes both `sqrt(x)` and `math.sqrt(x)` valid. `use math { sqrt }` makes `sqrt` and `math.sqrt` valid and
  nothing else of `math`: `math.sin` is the same E0058 as bare `sin` (with the hint that `math` exports it).
- `lib.name` where `lib` exports no such `pub` name is **E0085**; a private name of `lib` is E0059 as before. `lib` must
  be a single-segment module name from this file's own `use` line (a library brought in only by another library is
  not qualifiable, and neither is a `use a/b` path: there `x.f(..)` is the ordinary E0006 and `x.n` an unknown name).
- **Ambiguity:** two files that do not `use` each other may both export `pub fn f`. A file that `use`s both and writes
  the bare `f` gets **E0086**, naming both libraries and suggesting `a.f` / `b.f`; the qualified forms work. (Two
  `pub` names in files that `use` each other stay E0060.) A name exported by two files has no bare form in the merged
  program, like a private name.
- **Collision with field access:** a local, parameter, static, function or constant with the same name as a library
  the file `use`s is **E0087**, so `x.y` is never ambiguous between a library and a struct value; struct field access
  `p.x` is unchanged.
- Qualified names are resolved while the files are merged, before any contract sees the program, so a program written
  with `math.sqrt` compiles to exactly the same bytes as the one written with `sqrt`. `lib.Type` names a `pub`
  contract declaration (`pub struct`) of `lib`; the contract applies its own visibility rules to the bare name.
  `const` values (`const K = lib.N`) and array sizes (`[T; lib.N]`) are not qualified yet.

**Library search (B1, "like in CI4").** A `use` path is searched in order; the first match wins:

1. `<project>/src/<path>.erkin`
2. `$ERKIN_HOME/lib/<path>.erkin` (otherwise `~/.erkin/lib/<path>.erkin`)
3. `$UNCLE_LIB_DIR/<path>.erkin` (otherwise `<directory of the uncle binary>/lib/<path>.erkin`)
4. the standard library embedded in the `uncle` binary

The standard library (the files of `erkin-contracts/lib`: `text`, `io`, `args`, `rand`, `time`, `math`, …) **ships
inside `uncle`** (step 4.5): `use math` works with no copying and no `~/.erkin/lib`. A file of the same name at tiers
1–3 shadows the embedded one on purpose; `uncle check` shows an embedded file as `<stdlib>/<name>.erkin`. An embedded
library costs a program nothing unless it calls into it (dead-code elimination). `erkin-contracts` stays the source of
truth: its `lib/` is what gets embedded, and a test fails if the two differ.

If it is in none of them, E0056; the message lists every place searched, in order, the embedded standard library last. **The project wins:** if the
same path exists both in the project and in a library, the project's is chosen. So that this is not silent,
`uncle check` prints a `module <path> → <file>` line for every module that comes from a library or that overrides
one in a library (after the contract lines; a project file relative to the root, a library file absolute). Files
outside the project enter the build **only when reached through `use`**: unused files in a library (even broken
or non-`.erkin` ones) are neither compiled nor checked. A library file's own `use` is resolved in the same order
(project first). Visibility, private names and the per-file layer are as for project files; a diagnostic in a
library file shows the file's absolute path.

**Visibility.** A file sees its own names and only the `pub` names of the files it `use`s. `pub` comes before
`fn` and `static`, and also before a top-level contract declaration (`pub struct`). `pub` inside a statement is
E0005.

| Situation | Diagnostic | Location |
|---|---|---|
| a `pub` name of a file that was not `use`d | E0058, hint *"add `use b`"* | the use |
| another file's private name | E0059, *"`hidden` is private to file `b`"* | the use |
| the same `pub` name in two files, one of which `use`s the other | E0060, two locations (the second in the message as `src/a.erkin:1:5`); two files that do not `use` each other may export the same name (see *Qualified names*) | the second definition |
| a file's own private name equal to a `pub` name of a `use`d file | E0061 (ambiguous) | the private definition |
| `main` outside the entry file, or `pub main` | E0062 | the definition |

**Private names** belong to their file: a private `fn` or `static` with the same name in two files does not
clash. While merging, uncle internally renames private names to `$<module>$<name>` (the lexer does not accept
`$`, so this never clashes with any user name); this happens **before** the `program` hooks, so hooks can tell
two private functions of the same name apart. The user never sees the internal prefix: diagnostics, `{name}` and
`name_text` show the name as written. `pub` names and the entry file's `main` do not change. **The names of
contract declarations (`struct` …) are not renamed**: the declaration is owned by its contract, which applies
visibility through file identity (`file_of`, `is_pub`, `uses_file`). In the `types` contract a private struct is
visible only in its own file; a `pub struct` name is unique across the project and visible only in the files that
`use` it (see the `types` diagnostics).

**Per-file layer.** Each file's `@layer` line binds its own code: in the same project an `@metal` file can write
untyped parameters and an `@sys` file cannot (`types` checks every function against its own file's layer, with
`layer_of`). A file without an `@layer` line is at the config layer. `meta.layer()` still gives the entry file's
layer.

**Diagnostics with file paths.** Every location carries its own file; a diagnostic shows the right file in the
form `--> <project>/src/object.erkin:4:9` — including parse, contract expansion, `program` hook and `lower`
diagnostics.

**`uncle test` and `use`.** `tests/x.erkin` is a test program and can `use` `src/` files (`use digest` points at
`src/digest.erkin`; the test file's internal module name is `tests:x`, and because it contains `:` no `use` path
finds it; `use tests/x` points at `src/tests/x.erkin`). A test file's `use`s go through the library search as
well. The entry function is the test file's `main`; the entry file's `main` does not enter the build. In test
mode only the files reached from the test file through `use` are parsed. The visibility rules are the same.

**Known limit.** For a private `fn` or `static` whose name has the form `p?[Lv][0-9]+` (`v3`, `L3`, `pv3`,
`pL12`), the internal prefix (`$<module>$`) is not hidden at the meta level (`{name}`, `name_text`): these names
cannot be told apart, as text, from the names contracts generate with `new_name`/`new_label` (`$while$L3`,
`$types$pv7`). For every name of any other form the prefix is hidden.

## Contracts (M3)

A contract is **Erkin code that runs at compile time**: it defines new words of the core language. The meta-VM
interprets the contract as core IR that goes through the same path as application code. Contract code never
enters the binary.

### The contract file

```
@metal
contract for [extends name | extends "path.erkin"] {
    keywords [for]               // the words it owns (inherited, can be added to)
    uses [while]                 // other contracts used in the contract's code (optional)
    provides [heap]              // capabilities it provides (optional, B2; see Profiles)
    libs [mem]                   // library modules its expanded code relies on (optional, B2)
    parse(cur) { ... }           // optional; otherwise the default form: `<word> <expr> { <block> }` → [expr, block]
    lower(form) { ... }          // returns a block of core statements
    fn helper(x) { ... }         // free helpers (not inherited)
}
```

- `program(p) { ... }` (M4-1): see the `program` hook. A contract must have at least one of the `lower` and
  `program` hooks (E0045).
- The order in the body is free; `parse`, `lower` and `program` at most once each. A file contains exactly one
  `contract`; the file name must equal the contract name (when referenced by name; E0051).
- `contract extends keywords uses meta. base.` are meaningful only in a contract file; in an application, E0040.
- Contract code is the core language; it cannot use `syscall raw argc argv` (E0041). A single hook call is limited
  to 10 000 000 steps (the `program` hook 200 000 000) (E0042).
- Names in the word table cannot be variable or function names in an application (E0008). A core keyword cannot be
  owned (E0043); two contracts cannot own the same word (E0044).
- A contract's `@layer` lines take part in the layer rule together with the source's (E0011).

### Search order and environment variables

`contracts = [dbc, "vendor/x.erkin"]`: a bare name is searched for; a quoted value is an exact path
relative to the project root. The order for a name (the first match wins; `uses` is resolved in the same order):

1. `<project>/src/contracts/<name>.erkin`
2. `$ERKIN_HOME/contracts/<name>.erkin` (otherwise `~/.erkin/contracts/<name>.erkin`)
3. installation: `$UNCLE_CONTRACTS_DIR/<name>.erkin` (otherwise `<directory of the uncle binary>/contracts/<name>.erkin`)
4. the official optional contracts embedded in uncle (`dbc`, `region`, `alloc`; shown as `<embedded>/contracts/<name>.erkin`)

An embedded contract runs only when a `contracts` list, a profile or the `memory` key names it, so it costs nothing
otherwise. If not found, E0046 lists the paths searched. An `extends`/`uses` cycle is E0049; a contract that `uses` itself is E0048.

### `extends` and `base`

- No `extends` + the same name → **override**: the lower one is shadowed completely.
- `extends X`: if X is the contract's own name, the search starts one tier below its own (at most three rings);
  if it is another name, the normal search; a quoted path is exactly that file (if not found, E0047).
- A hook that is not written is inherited; one that is written replaces it and can call the lower one with
  `base.parse(cur)` / `base.lower(form)`. `keywords` are inherited and can be added to; helper `fn`s are not inherited.

### The `program` hook (M4-1)

```
contract div {
    program(p) { ... }           // a single parameter: the program's root node
}
```

- Runs after the whole file has been read and the statement expansions are finished, **before the layer rule
  and `lower`**. Of the contracts listed in config, those with the hook run in config order; each sees the result
  of the previous one. The hook of a contract that came in through `uses` does not run.
- The program is given as a **node tree** (the table below); the hook walks it with `child`/`is` and changes it
  with `replace`. When the hook returns, the tree is turned back into a program.
- In an `extends` chain it is inherited like the other hooks; `base.program(p)` can be called.
- Step limit **200 000 000** (the other hooks 10 000 000; exceeding it is E0042).
- `meta.layer()`: the number of the entry file's `@layer` line if it has one, otherwise of the config's (or
  `with layer:X`) layer: 0 `@metal`, 1 `@sys`, 2 `@app`, 3 `@script`. The layer of a node's own file is
  `meta.layer_of(h)` (M5).
- In a multi-file project (M5) the hooks run once on the **merged** program: the root carries the declarations,
  `static`s and `fn`s of all files; each node's file is read with `file_of(h)`.
- A `lower` error that arises in code built by the hook points at the location of the node it replaced (the built
  node takes that location). Declarations count as expansions too: if a `lower` diagnostic is at a declaration's
  location, *(in code expanded by the `<contract>` contract)* is appended.

#### The node tree

`is(h, "kind")` returns 1/0 (`is(0, …)` is 0; a handle that is not a node is E0050; an unknown kind name is
E0045). The "name" column is read with `name_eq`, "number" with `int_value`, "operator" with `op_eq`; "type" is
read with `type_of` (0 if none) and changed with `set_type` (0 removes it; giving a `static` a type removes its
size).

| Kind name | Source | Children | name / number / operator / type |
|---|---|---|---|
| `program` | file | declarations, then `static`s, then `fn`s | — |
| `fn` | function | 0: `list` (params), 1: `block` (body) | name; type = return |
| `param` | parameter | — | name; type (location: the parameter name, M4-2) |
| `static` | `static` | 0: initial value (M5; no child if none): in the sized form a `list` of `int` children, in the typed form an expression or a `list` | name; number = size (0 if typed); type |
| `decl` | top-level declaration | 0: form | name = word |
| `block` · `list` | block, form list | elements | — |
| `let` | `let` | 0: value (no child if none) | name; type |
| `let_buf` | `let name[N]` | — | name; number = size |
| `assign` | `x = e` | 0: value | name |
| `set` | `e.f = v`, `e[i] = v` | 0: place, 1: value | — |
| `return` · `expr_stmt` | | 0: expression | — |
| `if` | `if` | 0: condition, 1: `block`, 2: `block` (if there is an else) | — |
| `label` · `goto` | | — | name |
| `break` · `continue` | B1.5 | — | — |
| `raw` | `raw` | — (opaque) | — |
| `int` · `str` · `name` · `addr` | | — (`&name.f`/`&name[i]`: `addr` without a name, 0: the chain) | number / — / name / name |
| `call` | call | arguments | name |
| `unary` · `binary` | | 0 (,1): operands | operator (`-` `~` / `+` … `/` `%`) |
| `field` | `e.name` | 0: base | name = field |
| `index` | `e[i]` | 0: base, 1: index | — |
| `cast` | `e as T` | 0: expression | type = target |
| `type_name` · `type_ptr` · `type_array` | type expression | ptr/array: 0: element | name / — / number = N |

A declaration form (the one a `parse` hook returns) is turned into nodes like this: integer → `int`, name →
`name`, expression → expression node, type → type node, list → `list`, block → `block`.

**`replace(h, x)`:**
- `x` can be a node handle or an item made with a constructor. An item made with a constructor takes `h`'s
  location; a node taken with `child` keeps its own location. The placed node is deep-copied every time (the
  same node can be placed in two places).
- After `replace`, `h` points at the new node (e.g. a `binary` becomes a `call`).
- `x = 0`: a statement, `decl`, `static` or `fn` is deleted. Deleting and replacing with a `block` **do not shift
  indices while the hook is running**: the node becomes an empty/filled `block`; flattening is done when the tree
  is turned back into a program.
- A kind mismatch (a statement in place of an expression, deleting an expression, replacing the root …) is E0050.
- The hook's `new_name`/`new_label` names get the prefix `$<contract>$p…`.

Example (`tests/m4/division`): `a / b` → `udiv(a, b)`:

```
fn walk(h) {
    let n = meta.child_count(h)
    let i = 0
    label top
    if i < n {
        walk(meta.child(h, i))
        i = i + 1
        goto top
    }
    if meta.is(h, "binary") {
        if meta.op_eq(h, "/") {
            let args = meta.list()
            meta.list_push(args, meta.child(h, 0))
            meta.list_push(args, meta.child(h, 1))
            meta.replace(h, meta.call("udiv", args))
        }
    }
    return 0
}
```

### Meta API (v1)

All values are words; AST pieces are **handles** (`(1 << 62) | index`, 0 = empty). Name and label arguments can
be either a handle or a string literal. A wrong handle kind is E0050.

| Group | Call | Returns |
|---|---|---|
| reading | `parse_expr(cur)` `parse_block(cur)` `parse_ident(cur)` | expression · block · name |
| | `expect_word(cur, "in")` `expect_symbol(cur, "..")` | 0 (on mismatch E0005, in the user's source). Symbols: operators, `=`, `{ } ( ) [ ] ,` (M4-3) |
| | `peek_word(cur, "else")` | 1/0, does not consume |
| reading (M4-3) | `peek_symbol(cur, "}")` | 1/0, does not consume; the same set as `expect_symbol` |
| | `skip_newlines(cur)` | 0; skips line breaks (multi-line bodies) |
| context | `declared(name)` | 1/0: whether the name was declared earlier in the function being expanded, as a parameter or `let` (including those returned from expansions) |
| building | `int(v)` `name(name)` `binary("<", a, b)` `call("f", list)` | expression |
| | `let(name, e)` `assign(name, e)` `expr_stmt(e)` `label(l)` `goto(l)` `if_not_goto(e, l)` `return(e)` | statement |
| | `block()` `block_push(block, stmt_or_block)` | block (inner blocks are flattened) |
| names | `new_label()` `new_name()` | a label · name containing `$`, which the user cannot write |
| list | `list()` `list_push(l, x)` `list_get(l, i)` `list_len(l)` | — |
| error | `error(handle, "message")` | does not return; E0045 (location: the node's location). Every `{name}` in the message is replaced by the handle's name if it is an item with a name (name, label, name expression, named node); for one without a name it stays as is (M4-2). The message can be a string literal or a NUL-terminated buffer the contract built |
| table (M4-1) | `map()` `map_get(m, k)` `map_set(m, k, v)` `map_has(m, k)` | key an integer, a name handle or a string (names are compared as text); a missing key is 0 |
| memory (M4-1) | `load(w, addr)` `store(w, addr, v)` | the expression `loadW(addr)` · the statement `storeW(addr, v)`; w ∈ 8 16 32 64 |
| | `let_buf(name, n)` | the statement `let name[n]` |
| reading (M4-1) | `parse_type(cur)` | a type expression (in a `parse` hook) |
| `program` only | `is(h, "kind")` `child_count(h)` `child(h, i)` | 1/0 · number · node (out of range E0050) |
| | `int_value(h)` `name_eq(h, name)` `op_eq(h, "/")` `type_of(h)` | number · 1/0 · 1/0 · type node or 0 |
| | `set_type(h, T)` `replace(h, x)` `layer()` `static_buf(name, n)` | 0 · 0 · 0..3 · a `static name[n]` node |
| | `parent(h)` (M4-1b) | the parent node; for the root, an item not yet placed, and `parent(0)`: 0 |
| number codes (M4-1b) | `kind(h)` `kind_code("name")` | node kind code (below); `kind(0)` 0, a handle that is not a node E0050, an unknown name E0045 |
| | `op(h)` `op_code("+")` | operator code (below); outside `unary`/`binary` E0050, an unknown operator E0045 |
| name (M4-3) | `name_text(h, addr, max)` | writes the text of a named item (name, label, name expression, named node) to `addr` with a NUL, truncated at `max − 1` bytes; returns the length written. An item without a name E0050, an invalid address E0045. Works in every hook |
| source (B3) | `line(h)` | the 1-based source line of an expression read with `parse_expr` (in a `program` hook also of any node that came from source); 0 for `0` and for anything a contract built. Works in every hook |
| | `source_text(h, addr, max)` | writes the source text of an expression read with `parse_expr` (a trailing `//` comment dropped) to `addr` with a NUL, truncated at `max − 1` bytes like `name_text` (nothing written for `max` 0); returns the length written; empty for anything else (built items, program nodes). Given the `parse` hook's cursor it writes the word that opened the form, so a contract with several keywords can tell them apart. Works in every hook |
| table (M4-1b) | `map_keys(m)` | a `list` of the keys, **in insertion order**; an integer key as a number, a text key as a `name` handle; `map_set` on an existing key does not change the order |
| `program` only (M5) | `layer_of(h)` | the layer of the node's file, 0..3; if the file has no layer (or in a single file), `layer()` |
| | `file_of(h)` | the node's file index (`Span.file`; 0 is the entry file, or the test file in `uncle test`; 0 in a single file) |
| | `is_pub(h)` | 1/0: whether a `fn`, `static` or `decl` node is `pub` (any other node E0050) |
| | `uses_file(i, j)` | 1/0: whether file `i` sees file `j` (`i == j`, or `use <j's module>` in `i`); in a single file `uses_file(0, 0)` is 1; an index outside the table E0050 |
| | `file_text(i, addr, max)` | writes the root-relative path of file `i` (`src/object.erkin`) to `addr` with a NUL (truncated like `name_text`), returns the length written; in a single file, file 0 is the empty string; an index outside the table E0050 |
| loop (B1.5) | `bind_jumps(block, brk, cont)` | 0. Turns every unbound `break` in the block (including nested `if` bodies; it does not descend into expressions) into `goto brk` and every `continue` into `goto cont`; the location is the `break`'s. `brk`/`cont` are label handles or string literals. `block` is a block or a single statement in expansion mode, a statement/`block` node in program mode (otherwise E0050). Works in every hook. Because an inner loop's `lower` runs first, its statements are already `goto`s; the outer loop binds only those that remain |
| region (B2) | `before_returns(block, stmt)` | 0. Turns every `return e` in `block` (nested `if` bodies included) into `let t = e`, `stmt`, `return t`, so the value is computed before `stmt`; in program mode it does not enter inner `fn`s. `stmt` is a statement or a block. Works in every hook; this is how a `region` closes on every path |
| | `static_data(name, n, bytes)` | a `static name[n] = bytes` node with an initial value (`bytes` a `list` of numbers, each 0..=255, count ≤ `n`, `n` > 0; otherwise E0050) |

Calling a function from a "`program` only" row in a `parse`/`lower` hook is E0045. The number-code functions and
`map_keys` work in every hook. `kind(h)` also gives the kind code for items made with constructors (`int(1)`,
`call(…)` …). After `replace`, `h`'s parent does not change.

A `binary` operator string is one of the core's operators (`+ - * & | ^ << >> == != < <= > >= && ||`).

**Node kind codes** (`kind`/`kind_code`; in the order of the node tree table):

| Code | Kind | Code | Kind | Code | Kind |
|---|---|---|---|---|---|
| 1 | `program` | 11 | `set` | 21 | `addr` |
| 2 | `fn` | 12 | `return` | 22 | `call` |
| 3 | `param` | 13 | `expr_stmt` | 23 | `unary` |
| 4 | `static` | 14 | `if` | 24 | `binary` |
| 5 | `decl` | 15 | `label` | 25 | `field` |
| 6 | `block` | 16 | `goto` | 26 | `index` |
| 7 | `list` | 17 | `raw` | 27 | `cast` |
| 8 | `let` | 18 | `int` | 28 | `type_name` |
| 9 | `let_buf` | 19 | `str` | 29 | `type_ptr` |
| 10 | `assign` | 20 | `name` | 30 | `type_array` |
| | | | | 31 | `break` (B1.5) |
| | | | | 32 | `continue` (B1.5) |

**Operator codes** (`op`/`op_code`): 1 `+`, 2 `-`, 3 `*`, 4 `&`, 5 `|`, 6 `^`, 7 `<<`, 8 `>>`, 9 `==`, 10 `!=`,
11 `<`, 12 `<=`, 13 `>`, 14 `>=`, 15 `/`, 16 `%`, 17 `&&`, 18 `||`, 19 `~`. Unary `-` returns 2.

### Meta-VM speed

Contract hooks run in a step-limited virtual machine (10M steps per hook, 200M in a `program` hook). The test that
measures steps per second is optional (`#[ignore]`) and is run like this:

```bash
cargo test --release -p erkin_meta olcum_adim_hizi -- --ignored --nocapture
```

Its output is the line `meta-VM: N steps, T s, S million steps/s`.

### Core features: `while`, `for`, `break`/`continue`, `match`, `enum`, `types` (Step 4.5)

These everyday features are part of the **core**: always on in every project and every layer, with no entry in
`config.erkin` and no search path. A new project needs no `contracts` line. They are written in Erkin
(`contracts/{while,for,types,enum,match}.erkin` in the repository) and embedded in the `uncle` binary; uncle applies
them in a fixed order: `while`, `for`, then the contracts listed by the project and its profile (in the order
described under **Profiles**), then `enum`, `match` and `types`. So a user contract that must see the program before
`types` rewrites it (`dbc`) is simply listed alone: `contracts = [dbc]`.

- Naming one of `types while for match enum` in a `contracts` list, in a profile's `contracts [...]` or in
  `with contracts:…` is **E0082**: the feature is part of the core since step 4.5 and the entry should be removed.
  Nothing is ignored silently.
- `match` and `enum` are reserved words everywhere (as `while`/`for` are): they cannot be used as names.
- `@metal` code without annotations compiles to the same binary as before; the type system also reads unannotated
  code (an unannotated value is `word`), so code that mixes widths without a conversion needs the annotation
  `let n: word = …` (or `as`) that `types` asks for. At `@sys` and above `types` also asks for written return
  types, as before.
- Contracts remain the extension mechanism for what is not common to every project: `dbc`, the memory models
  (`region`, `alloc`), profiles, project contracts.

Only these five ship with uncle; the other official contracts and the library written in Erkin (`lib/`) live in a
separate repository; see **Official packages** below.

- `contracts/while.erkin`: `while <cond> { <body> }` (the default form; label + `if_not_goto` + `goto`).
- `contracts/for.erkin`: `for i in a..b { <body> }`; `a` inclusive, `b` exclusive; `b` is evaluated **once** at the
  start of the loop and kept in a generated variable. If `i` was declared earlier in the same function
  (`declared`), an assignment is generated instead of `let`, so two `for i` loops can be written one after another.
- **`break` / `continue` (B1.5)** — *the core reads, a contract gives meaning.* The `lower` hook of `while` and
  `for` binds the body with `bind_jumps(body, end, cont)`: `break` goes to the end of the loop, `continue` goes to
  the condition in `while` and, in `for`, to the step that increments the counter (then the condition). Because
  the inner loop is expanded first, `break` leaves only the innermost loop; a `break` in a `match` arm is bound to
  the enclosing loop. A `break`/`continue` left outside a loop is E0073. The binary of a loop that does not use
  `break` is byte-identical to the one before B1.5.
- `contracts/types.erkin` (M4-2, M4-3): integer types, structs, arrays, pointers; see **The `types` contract** below.
- `contracts/match.erkin` (B1.5, `keywords [match]`): an integer matching statement.

  ```
  match op & 0xF000 {
      0x1000 => { c.pc = nnn }
      '+', '-' => { … }          // several patterns
      Result.Ok => { … }         // an enum member
      _ => { … }                 // optional default; at most one, at the end
  }
  ```

  Pattern: an integer literal, a character literal, `-literal`, a `const` name or `Name.Member` (enum). The
  expression is evaluated once and kept in a generated variable; the arms are checked in order with `==`, the
  first matching arm runs, there is no fall-through. Without `_`, nothing happens when nothing matches. For now
  only a statement (it produces no value). An empty `match`, the same pattern twice (a literal with the same value
  as a `const` clashes too), `_` not at the end, `_` written together with another pattern, or a non-constant
  pattern is E0045. `match` always runs before `types`.
- `contracts/enum.erkin` (B1.5, `keywords [enum]`): named integer constants, a top-level declaration.

  ```
  pub enum Result { Ok, ConstraintError, InvalidOperation }   // 0, 1, 2
  enum Colour {
      Red                // 0
      Green = 10,        // 10
      Blue               // 11
  }
  ```

  Members are separated by `,` or a line break. Values start at 0; `= N` (an integer literal or a character
  literal) continues the next one from N+1. The `program` hook turns a `Name.Member` access into an integer literal
  and deletes the declaration. Visibility is like that of structs in `types`: a private enum in its own file, a
  `pub enum` in the files that `use` it. For now an `enum` name is not a type name (the variable is declared as
  `u64` or another integer type); a local name, parameter or `static` shadows the enum name. An unknown member, the
  same member twice or the same value twice is E0045.

  **Order:** `enum`'s hook runs before `types` (otherwise `types` would take `Name.Member` for a struct field); uncle
  always applies `enum` and `match` before `types`, so there is nothing to order in `config.erkin`.

A contract that is listed but not used adds not a single byte to the binary; neither does a `program` hook that
changes nothing (see `byte_identical_m4`). The same holds for the core features: a program that does not use them
produces the binary it produced before they were always on.

### Profiles (B2)

`profile = <name>` in `config.erkin` (or `with profile:<name>`) selects a **profile**: a named bundle of
contracts plus prohibitions. `profile = none` brings nothing; a project that uses it produces the same binary as
before profiles existed.

```erkin
// profiles/web.erkin
profile web {
    contracts [region]
}

// profiles/aerospace.erkin
profile aerospace {
    contracts [dbc]
    forbid [heap]
}
```

- **File:** `profile <name> { contracts [...]  forbid [...]  target <name>  layer <name>  memory <name>  rules [...] }`,
  one profile per file, file name = profile name; every key is optional and written at most once.
  Any other key, a syntax error, a value that is not valid (`target`: `x86_64-linux-elf` or `vm`; `layer`: `metal`,
  `sys`, `app`, `script`; `memory`: `region` or `alloc`), or a file whose profile name differs from its file name is **E0075**.
  `rules` accepts only the empty list `rules []` for now; a name in it is **E0088** (rule sets are not defined yet).
- **Keys and precedence** (Step 4.5): `target`, `layer` and `memory` are defaults. **`with` > `config.erkin` > profile**:
  a `target`, `layer` or `memory` line in the config (or a `with` item) wins over the profile's. `memory region` /
  `memory alloc` is exactly listing the contract of that name (placed right after the profile's `contracts`), so the
  binary is the same; `memory = region | alloc` and `with memory:region` exist for the config and the command line.
  `contracts` keep the merge below. **`forbid` cannot be overridden:** whatever brings in a contract that provides a
  forbidden capability — the config's `contracts` or `memory`, `with`, the profile itself — is E0074.
- **Search order** (as for contracts): `<project>/src/profiles/<name>.erkin`, then `$ERKIN_HOME/profiles/` (else
  `~/.erkin/profiles`), then uncle's install directory `profiles/` (`UNCLE_PROFILES_DIR`), then the copy **embedded
  in `uncle`** (shown as `<embedded>/profiles/<name>.erkin`). Not found is **E0075** with the paths searched. The
  official profiles (`web`, `aerospace`) live in `erkin-contracts/profiles/` (embedded from there; a test fails when
  the two differ), each with a `<name>.md` next to it (what it is for, what it brings, what it forbids, an example
  config). A project's or user's file of the same name shadows the embedded one. The optional *contracts* a profile
  names (`region`, `dbc`, …) are not embedded: they are found as for any contract.
- **Merging:** the profile's contracts come first, then `config.erkin`'s `contracts` list (profile < config); a
  contract written twice counts once, order preserved. `with profile:<name>` overrides the config's profile.
- **Capabilities:** a contract header may say `provides [heap]` (words). If a contract that provides a capability
  in the profile's `forbid` list enters the project — directly, from the profile, or through a `uses`/`extends`
  chain — it is **E0074**; the message names the profile, the contract and the capability. The check rests on
  the declaration, the code is not inspected.
- `uncle check` prints a line `profile <name> → <file>` before the contract lines (`<embedded>/profiles/…` when the
  profile came from the binary).

### Libraries a contract relies on: `libs` (B2)

`libs [mem]` in a contract header names library modules (searched as for `use`) that the contract's expanded code
calls. uncle adds them to the project and makes their `pub` names visible **only in the code that contract
expands to**; a user file does not see them unless it says `use` itself.

### `before_returns` and memory models (B2)

Memory models are packages, not core. The core only supplies `meta.before_returns` (see the Meta API table), which a
contract uses to run a statement on every `return` path of a block.

| Package (`erkin-contracts`) | What |
|---|---|
| `contracts/region.erkin` (`provides [heap]`, `libs [mem]`) | `region { … }`: `mem_region_open()` on entry, `mem_region_close(r)` at the end of the block and at every `return` inside it. Regions nest; `mem_alloc` takes from the innermost. A `break`/`continue` leaving the region towards an outer loop, or a `goto` out of it, is E0045 |
| `contracts/alloc.erkin` (`provides [heap]`, `libs [mem]`) | the manual model: `mem_alloc(n)` / `mem_free(p)` outside regions |
| `lib/mem.erkin` | `mem_alloc` (zeroed, 8-aligned; from the active region if any), `mem_free`, `mem_grow`, `mem_region_open/close`; built on `mmap`/`munmap`, no libc |
| `lib/buf.erkin`, `lib/list.erkin`, `lib/map.erkin` | containers: growable text/bytes, list of 8-byte items, dictionary with text or number keys (insertion order, SipHash-1-3 with a random key) |
| `lib/math.erkin`, `lib/fmt_f64.erkin`, `lib/mt19937.erkin`, `lib/decimal.erkin` (B4) | `f64` maths (`sqrt floor ceil trunc fmod sin cos tan atan atan2 exp log tanh pow_int`, `PI`; pure Erkin, at most 1 ulp), exact fixed-point text (`f64_to_fixed` = `printf("%.*f")`), and CPython's `random.seed(n)` / `random()` / `uniform()`, and exact money (`decimal`: an `i64` count of 1/10 000, half-away-from-zero rounding, no floats); each is its own file, so a program that does not `use` it keeps a byte-identical binary. See `f64` (B4) below |

Memory misuse stops the program **by name on stderr with exit 134**, identically on both targets: allocating with no
model (no `region` and no `alloc`), a double free, freeing region memory, closing a region that is not the innermost,
a list index out of bounds. On the `vm` target, wild accesses are E0067. Full signatures and the profile pages:
[`erkin-contracts`](https://github.com/mukanerkin/erkin-contracts) (`lib/README.md`, `profiles/*.md`). Book ports that
use the heap with `profile = web`: `tests/books/{c_vector,py_word_counter,rust_log_analysis}`.

### Official packages (`erkin-contracts`)

The optional contracts (`dbc`, `region`, `alloc`), the profiles and the library (`text`, `io`, `args`, `rand`,
`time`, …) live in the [`erkin-contracts`](https://github.com/mukanerkin/erkin-contracts) repository, and uncle
embeds all three (search orders above, **Library search**), so nothing has to be installed; a clone is needed
only to shadow or extend them. The repository
follows the layout of uncle's user tier, with `contracts/` and `lib/` directories, so installing is a single clone:

```bash
git clone https://github.com/mukanerkin/erkin-contracts.git ~/.erkin
```

If cloned elsewhere, `ERKIN_HOME` is set to the clone's path. uncle finds the packages in
`$ERKIN_HOME/contracts/<name>.erkin` and `$ERKIN_HOME/lib/<path>.erkin` (search orders above); uncle has no
special case for this. A contract may say `uses [while]`; the core features are always found. In this
repository the packages are the `packages/erkin-contracts` git submodule; the tests pass it as `ERKIN_HOME` (if it
has not been cloned they fail with an error suggesting `git submodule update --init`).

- `contracts/dbc.erkin` (B3, `keywords [pre, post, assert, invariant]`): design by contract, checked at run time.

  ```
  fn find(a: *u64, n: u64, x: u64) -> u64 {
      pre n > 0                              // on entry, in the order written
      post result == n || a[result] == x     // before every return and on falling off the end
      let i: u64 = 0
      while i < n {
          invariant i <= n                   // checked where it stands, on every iteration
          if a[i] == x { return i }
          i = i + 1
      }
      assert i == n                          // checked where it stands
      return n
  }
  ```

  `pre` and `post` must come at the very start of the function body (**E0078**). Inside `post`, `result` is
  the value being returned; in a function with no result, or with a local or parameter named `result`, it is
  **E0079**. Both codes come from `dbc` through `meta.error`, so the engine reports them as E0045 with the code
  at the start of the message. A **violation** writes `contract violation: <pre|post|assert|invariant> failed in
  <function> at <file>:<line>: <source text of the condition>` to stderr and exits **134**, the same on both
  targets (`input` stands for the file in a single-file program). `invariant` is checked wherever it stands;
  once `while` is lowered it is no longer visible, so "inside a loop" is a convention. Ada's `Type_Invariant`
  is written as `post`/`assert` on the functions that change the type. `dbc` uses the meta functions `line` and
  `source_text`. `dbc` always runs before `types` (a core feature), so `contracts = [dbc]` is enough. The `aerospace` profile
  includes it. Checks are always on; switching them off and static proof are later work.
- `lib/memmodel.erkin` (B3): the memory-model record `MemModel { alloc: fn(u64) -> *u8, grow: fn(*u8, u64,
  u64) -> *u8, free: fn(*u8) -> u64 }`, built from function pointers. `mem_use_model(m)` makes the containers
  allocate through it; `mem_region_model()` and `mem_manual_model()` are ready records, and a user's own
  record makes the ready-made containers work on a custom memory model. It is a separate file (not in
  `lib/mem`) because uncle does not drop unused functions, and adding it to `mem` would change the binary of
  programs that only use `mem`.

### The `types` contract (M4-2, M4-3)

The `types` core feature gives meaning to type annotations (`: T`, `-> T`, `e as T`), to `/` `%`, to the `struct`
declaration, and to `e.f`, `e[i]` and `&e.f`/`&e[i]`; it turns the typed program into the untyped core and removes
the annotations. It is written entirely in Erkin, in the `program` hook (`uses [while, for]`). An `@metal` program
without type annotations gives the same binary it gave before `types` was always on.

**Written types are obeyed, missing ones are inferred (step 4.5).** `@metal` is the layer of "I know what I am doing":
every unannotated integer name, parameter, result and static is `word` (raw 64 bits, no width rules, no checks:
registers, bytes, syscalls, device addresses); width rules and range checks apply only to names with a written type.
An unannotated `@metal` program therefore compiles to exactly the binary it did before the type system was always on.
(A `let` whose value is a pointer, a function pointer or an `f64` keeps that type in `@metal` as well: those are not
widths, and `p.field`, `p[i]` and float arithmetic need them.) In `@sys` and above, **local variables and function
results are inferred**; **parameters and struct fields keep written types** (they are the interface, and the
diagnostic for an unwritten one stays). `word` may be written in `@sys` to opt one name out of width checks (any
type goes into `word`; coming back to a narrower type needs `as`). The rules are under *Inference*, below.

**Types:** `u8 u16 u32 u64 i8 i16 i32 i64 word`, `f64` (B4, below), pointer `*T`, array `[T; N]` (N > 0) and `struct` names. The
`word` type is everything left unannotated (64 bits, behaves as unsigned). `T` can be any type. An unknown name is
a diagnostic.

**Canonical form:** every typed value is kept in 64 bits; unsigned ones zero-extended, signed ones sign-extended.

**Implicit conversion `S → T`** (assignment, `let` value, argument, return, unifying a binary operation):

1. `S == T`;
2. a widening that loses no value: `uN → uM`, `iN → iM`, `uN → iM` (M > N);
3. any type → `word`;
4. `word → T` only in `@metal`; there it is truncated for the canonical form of a narrow `T` (`& mask` / sign
   extension);
5. a **literal** (an integer literal, `-literal`, the result of a comparison and of `&&`/`||`) if its value fits
   in `T`. `word` takes any literal (negatives as two's complement). Without context a literal is `u64`
   (`let x = -1` is a diagnostic);
6. anything else is a diagnostic (the message suggests `as T`).

**Binary operations:** `+ - * & | ^ / %` unify both sides to one type (a literal takes the other side's type, the
side that can be widened goes up to the wider type, in `@metal` `word` adapts to the other type); the result is
that type. The result of `<< >>` is the type of the left side; the right side is any integer. `== != < <= > >=`
unify both sides, and the result is a literal; `&& ||` take any integer, and the result is a literal.

**Translation:**

| Operation | `u8/u16/u32` | `i8/i16/i32` | `u64`, `word` | `i64` |
|---|---|---|---|---|
| `+ - *`, unary `-`, `<<` | `& mask` on the result | `sar(x << k, k)` on the result, k = 64 − bits | untouched | untouched |
| `~` | `& mask` | untouched (stays canonical) | untouched | untouched |
| `/` | `udiv` | `sdiv`, then `sar(x << k, k)` (`-128 / -1` → −128) | `udiv` | `sdiv` |
| `%` | `urem` | `srem` | `urem` | `srem` |
| `>>` | `>>` | `sar` | `>>` | `sar` |
| `< <= > >=` | core | `slt`/`sle`; `a > b` → `slt(b, a)`, `a >= b` → `sle(b, a)` | core | `slt`/`sle` |
| `& \| ^ == !=` | untouched | untouched | untouched | untouched |

The shift amount is masked with the type's bit width (`& 7/15/31`; at 64 bits the core already does `& 63`).

**`e as T`:** any integer/`word` ↔ any integer/`word`. The source is computed in its own type (a literal source
counts as `word`: `-1 as u8` → 255); if the target is narrow unsigned, `& mask`, if narrow signed, sign extension.

**Literal limits:** `let x: u8 = 256` is a diagnostic, `let y: i8 = -128` is fine (`-literal` is evaluated as a
whole), `let z: u8 = -1` is a diagnostic; `0xFFFFFFFF` fits in `u32` but not in `i32`.

**Types of the built-ins:** `load8/16/32/64 → u8/u16/u32/u64`; `syscall → i64`; `argc → u64`; `argv → word`;
`len → u64`; `udiv urem sdiv srem sar slt sle → word`; a string literal and `argv → *u8` (M4-3; since `*u8 → word`
is implicit, `load8("..")` does not break). The built-ins' arguments take any integer and pointer. An undefined name
counts as `word` (the diagnostic is in the core, E0007). An untyped `let x = e` takes the type of `e` in `@sys`
and above (a bare integer literal: see *Inference*) and is `word` for an integer `e` in `@metal`; `let name[N]` is `word`.

**Structs (M4-3):**

```
struct IndexHeader {
    magic: u32,
    version: u32
    count: u32
}
```

Top level only. Fields are separated by `,` or a line break; the last separator is optional. Structs can refer to
each other before their definition; a struct cannot contain itself by value (`*Name` is fine). The contract's
`parse` hook reads the declaration into the form `[name, [[field, type], …]]`; the `program` hook computes the
layout and deletes the declaration.

**Layout (the C rule):** an integer's size is its alignment (1/2/4/8); `*T` 8/8; `[T; N]` has size N × size(T)
and alignment align(T). Each field is rounded up to its own alignment; the struct's alignment is the largest field
alignment, and its size is a multiple of it. Example: `struct S { a: u8, b: u32, c: u16 }` → a@0, b@4, c@8, size 12.

**Placement:**
- `let h: H` (without a value, H a struct or an array) → `let h[size]`: a zeroed buffer on the stack; the value of
  `h` is its address.
- An unvalued scalar `let x: u32` → `let x = 0`.
- `static h: H` → `static h[size]`. A typed scalar `static s: u32` → `static s[8]`; reading is `loadN(s)` (with sign
  extension if signed), assignment `s = v` → `storeN(s, v)`.

**Typed static with an initial value (M5):**

```
pub static K: [u32; 64] = [0x428a2f98, 0x71374491, ...]
static counter: u64 = 1
static diff: i8 = -1
```

- Scalar `static s: T = <literal>`; array `static a: [T; N] = [<literal>, …]` (T an integer type or `word`; element
  count ≤ N, missing ones zero). A literal has the form `5`, `-1`, `0xFF`; each is checked against T with the
  literal rule (it must fit).
- The value is turned into little-endian bytes and lowers to the core's `static name[size] = [...]` form
  (`static_data`); a scalar fills the low bytes of an 8-byte slot (a negative value as two's complement, in the
  width of `T`).
- Diagnostics (E0045, located at the initial value or the element): an expression or a name as the initial value
  (*"the initial value must be a literal"*), a string initial value, a struct initial value or an array of
  structs, a list for a scalar, a non-list value for an array, more than N elements (located at the first extra
  element), a literal that does not fit.

**`pub struct` (M5):** structs are per file. A private struct is visible only in its own file; private structs of
the same name in two files do not clash. A `pub struct` is visible only in its own file and in the files that `use`
it; its name is unique across the project.

**Access:**
- `e.f`: `e` is a struct (local, static, nested field) or a pointer to a struct (automatic). Address = base + offset.
- `e[i]`: `e` is an array, `*T` or `*[T; N]` (the element is indexed: `pa[i]` and `a[i]` are the same address).
  Address = base + i × size(element); `i` any integer; no bounds check.
- If the result is a scalar, reading uses `loadN` (u8/u16/u32 zero-extended, i8/i16/i32 sign-extended) and
  assignment (`e.f = v`, `e[i] = v`) uses `storeN`; if it is a struct or array, the result is the address itself
  (chains: `a.b[3].c`).
- `&h` (a struct/array local or static, a typed scalar static) → `*H`, translated to the name itself. `&x` (a scalar
  local or parameter) → `*T`. `&e.f`, `&e[i]` → a field/element pointer.

**Pointers:**
- Implicit: `*[T; N] → *T`; any pointer → `word`; the literal `0` → any pointer (other literals and comparison
  results do not convert); `word → *T` in `@metal`.
- `p + n`, `p - n` (n an integer) advance by n × size(T) (for `*[T; N]`, the whole array). `== != < <= > >=`
  between two pointers of the same type (unsigned). Any other arithmetic (`n + p`, `p - q`, `p * 2`, shifts,
  unary operators) is a diagnostic.
- `as`: pointer ↔ pointer, pointer ↔ integer/`word`; truncated for a narrow target.

**Layers** (`meta.layer()`, the file's `@layer`):

| | `@metal` | `@sys`, `@app`, `@script` |
|---|---|---|
| parameter and return types | optional (`word` if not written) | parameters mandatory on **every** `fn`; the result is inferred when not written (below) |
| `word → T` | implicit (truncated to a narrow type) | requires `as` |
| pointer arithmetic (`p + n`), integer ↔ pointer `as` | allowed | `@sys` allowed; `@app`, `@script` forbidden (`p[i]` allowed) |

**Inference (`@sys` and above, step 4.5).**

- **A function result that is not written** is inferred from the `return`s: none with a value, no result (`word`,
  as an unwritten result always was; `fn main()` is the usual case); otherwise the type of the first `return` (a bare
  literal means `u64`), and every other `return` must convert to it or, if a later value has a type the first
  converts to without loss (`u32` then `u64`), the wider type is the result; anything else is a diagnostic naming both
  types and suggesting `-> T`. A function is walked when the first call needs its result, so call order does not
  matter; a function that calls itself before its first `return` (or two that call each other) has no type to go on
  there, and the call is a diagnostic that suggests writing the result. A written result is obeyed as always.
- **A local `let` without a type** takes the type of its value. For a bare integer literal (`let i = 0`) the later uses
  of the name are read: a use that pairs the name with a signed type (`i < n` with `n: i32`, `x = m` with `m: i64`,
  an argument or `return` of a signed type) makes it the widest such type; with no signed use it is `u64`, the type a
  contextless literal always had, so a program that compiled before does not change meaning (pairing with `u8`, `u32`
  and the like keeps `u64`). A signed use together with an unsigned one that does not convert to it
  (`i < a` with `a: u64` and `i < b` with `b: i32`) is a diagnostic naming both, as is `let x = -1` with no signed use:
  an annotation is suggested, never a silent guess. Writing the type always works.
- Deeper inference (generic parameters, closures) belongs to step 5.

**Diagnostics** (all E0045, *"`types` contract: …"*):

| Class | Location | Message |
|---|---|---|
| incompatible assignment / `let` / argument / return | the value expression | *"a `u64` value does not convert implicitly to `u32`; write `as u32`"* |
| binary operation that cannot be unified | the binary node (start of the left operand) | *"`u32` and `i32` cannot be unified; convert one with `as`"* |
| literal that does not fit | the literal or `-literal` | *"the literal `256` does not fit in `u8`"* |
| untyped parameter in `@sys`+ | the parameter name | *"the type of parameter `a` must be written …"* |
| two returns of an inferred result that have no common type | the second `return`'s value | *"function `f` returns values of types `u64` and `i64`, which have no common type; … write the result type: `-> T`"* |
| a call to a function whose inferred result is not known yet (it calls itself before its first `return`) | the call | *"the result type of function `f` is not known at this call … write the result type"* |
| a literal local used with types that have no common one (`@sys`+) | the `let` | *"the type of `i` cannot be decided: it is used with `u64` and with `i32` … write it: `let i: T = ..`"* |
| `let x = -1` with no signed use (`@sys`+) | the `let` | *"the type of `x` cannot be decided from `-literal` … write it: `let x: i64 = -1`"* |
| unknown type name | the type name (`u33` in `*u33`) | *"unknown type name `u33` …"* |
| unknown field | the `field` node | *"struct `H` has no field `missing`"* |
| field access on a non-struct value | the `field` node | *"`.f` field access on a value that is not a struct: its type is `u32` …"* |
| index on a value that is not an array/pointer | the `index` node | *"index on a value that is not an array or pointer: its type is `u32`"* |
| index not an integer | the index expression | *"the index must be an integer; its type is `*u8`"* |
| the same field twice / empty struct / repeated struct name (or a built-in type name) | the declaration (the `struct` word) | names it |
| struct containing itself by value | the declaration | *"struct `S` contains itself by value …; make the field a pointer: `*S`"* |
| `fn` inside `struct` | the declaration | *"there are no methods inside `struct` …"* |
| `[T; 0]` | the type annotation | *"the array length must be greater than zero"* |
| copying a struct/array, passing one by value as an argument (untyped parameters and built-ins included) | the value expression | *"an `S` value cannot be copied or passed by value; use a pointer (`&name`, `*S`)"* |
| struct/array parameter / return type | the parameter / function | *"parameter `s` cannot be passed as an `S` value …; use a pointer: `s: *S`"* |
| arithmetic or comparison with a struct/array; `as` on a struct/array | the binary / `cast` node | names the type, suggests a pointer |
| an operation not allowed on pointers (`p * 2`, `n + p`, `p - q`, shifts) | the binary node | *"… pointers only have `p + n`, `p - n` and comparison with the same type"* |
| pointer arithmetic in `@app`/`@script` | the binary node | *"pointer arithmetic is forbidden in the `@app` and `@script` layers; use the index `p[i]`"* |
| integer ↔ pointer `as` in `@app`/`@script` | the `cast` node | *"integer ↔ pointer `as` conversion is forbidden in the `@app` and `@script` layers"* |
| incompatible pointers | the value expression | *"a `*[u32; 4]` value does not convert implicitly to `*u8`; write `as *u8`"* |
| another file's private struct (M5) | the type name | *"struct `S` is private to file `src/a.erkin`; write `pub struct S` in that file"* |
| a `pub struct` of a file that was not `use`d (M5) | the type name | *"struct `Point` is `pub` in file `src/point.erkin`; add `use point`"* |
| a test file's `pub struct` from a `src` file (M5) | the type name | *"struct `G` is `pub` in file `tests/t.erkin`, but this file cannot see it"* (a test file cannot be `use`d) |
| the same `pub struct` in two files (M5) | the declaration | *"`S` is also defined as a `pub struct` in file `src/a.erkin` …"* |

Type names appear in messages as written: `*u8`, `[u32; 64]`, `*[u8; 4]`, `IndexHeader`.

**Not** in M4 (a diagnostic): assigning or copying a whole struct/array, passing a struct/array by value as a
parameter or return, arithmetic with structs/arrays, methods inside `struct`. `static` with an initial value
arrived in M5 (above); struct and string initial values still do not exist.



**Speed:** on `tests/m43/sha256` (207 lines, `contracts = []`) the hook runs 266 373 steps;
`uncle check` takes ≈65 ms in debug and ≈10 ms in release (process start-up included). `tests/m42/conversion`
(49 lines) is 40 268 steps in M4-2 and 57 212 in M4-3 (compound type checks). The `m43` suite (81 tests) takes
≈0.7 s in debug.

#### Function types (B3)

`types` gives function pointers a type: `fn(T1, …, Tn) -> R`, or `fn(T1, …, Tn)` for a function with no
result. It is used for locals, parameters, struct fields and array elements.

- `&f` has the type of `f`'s signature; `let p = &f` takes it. A mismatch (count or types of parameters,
  result) is an error naming both types: `fn(u64, u64) -> u64` against `fn(u64) -> u64`.
- `call(p, …)` is checked like a direct call: the argument count and each argument's type against `p`'s type;
  the result has `p`'s result type.
- Sugar: when `p` is a **local or parameter** of function type, `p(x)` is `call(p, x)`. A field or an element
  is called with `call(s.f, x)` / `call(t[i], x)`; `s.f(x)` would need a call on an arbitrary expression in the
  core, which is new syntax and is not added. Without `types`, `p(x)` stays an unknown function.

#### `f64` (B4)

`types` gives binary64 a type: `f64` (8 bytes; locals, parameters, results, struct fields, arrays, pointers, typed
scalar statics). The core stays untyped: an `f64` value is the 64-bit word holding its IEEE bits, and the contract
turns every operation into the core's `f*` built-ins (SSE2 natively, bit-identical on `vm`).

- **Literals.** A float literal (`1.5`) has type `f64`; it does not convert to an integer type (`let n: u64 = 1.5`
  names `f64` and `u64`). An integer literal or `-literal` in an `f64` context is converted at compile time when
  `|v| <= 2^53` (`let x: f64 = 2` is `2.0`, `x + 1` is `x + 1.0`); a larger one is a diagnostic. Only literals
  convert: `2 + 3`, a comparison or a `&&` result in an `f64` context is a diagnostic (write `2.0 + 3.0` or `as f64`).
- **No implicit integer ↔ `f64`.** `u64`, `i32`, … never convert to `f64` or back, and `n + x`, `n < x` are not
  unified (the message suggests `as f64`). `f64 → word` is implicit like every type (that is how a library reads
  the bits: `let w: word = x`); `word → f64` only in `@metal`. A static with an `f64` initial value (`static k: f64
  = 2`) is a diagnostic (assign at run time); `static g: f64` without a value works.
- **Translation:**

| Operation on `f64` | Becomes |
|---|---|
| `a + b`, `a - b`, `a * b`, `a / b` | `fadd`, `fsub`, `fmul`, `fdiv` |
| unary `-x` | `x ^ 0x8000000000000000` (exact on `-0.0` and NaN; a literal is folded) |
| `a < b`, `a <= b` | `flt(a, b)`, `fle(a, b)` |
| `a > b`, `a >= b` | `flt(b, a)`, `fle(b, a)` |
| `a == b`, `a != b` | `feq(a, b)`, `feq(a, b) == 0` (so `NaN != NaN` is 1, `NaN == NaN` is 0) |

  `% & | ^ ~ << >> && ||` on `f64` are diagnostics naming the operator and the operand types.
- **`e as T`.** Integer → `f64`: `itof`, correctly rounded; a `u64`/`word` source is converted so that values ≥ 2^63
  are still correctly rounded (the shifted-out bit is folded in as a sticky bit, then the exact scale by 2.0). That
  form reads its source several times, so a source that calls a function (other than `load8/16/32/64`) is a
  diagnostic: store it in a `let` first. `f64` → integer: `ftoi` (truncates toward zero; NaN or out of range gives
  `0x8000000000000000`), then the usual narrowing (`300.7 as u8` is 44). A program that must catch the out-of-range
  case checks first (with `dbc`). `as` between a pointer or function type and `f64` is a diagnostic.
- **Types of the `f` built-ins.** `fadd fsub fmul fdiv fsqrt` take `f64` arguments and give `f64`; `flt fle feq`
  take `f64` and give a 0/1 result (like a comparison); `ftoi` takes `f64` and gives `i64`; `itof` takes an integer
  (not `f64`) and gives `f64`. An argument of another type is the usual "does not convert implicitly" diagnostic.
- `const PI = 3.141592653589793` works through the core's `const` and has type `f64` where it is used.
- **Conditions.** An `if` or `while` condition of type `f64` is a diagnostic suggesting `x != 0.0`:
  "non-zero" is not what a float test means (NaN is non-zero, `-0.0` is zero), so it is written out. A comparison, an
  integer or a pointer is still a condition. (`&&`, `||` and `!` on `f64` were already diagnostics; there is no `!`.)
- **Libraries (`erkin-contracts`, B4).** `use math` gives `PI`, `sqrt` (= `fsqrt`), `f64_abs floor ceil trunc fmod sin cos
  tan atan atan2 exp log tanh pow_int(x: f64, n: i64)` and the bit helpers `f64_to_bits`/`f64_from_bits`: the fdlibm
  algorithms in Erkin, no libm, no x87; `fmod floor ceil trunc` are exact, `sqrt` is correctly rounded, the others are
  below 1 ulp (checked at 1 ulp against CPython/glibc on thousands of points). `sin cos tan` return NaN for
  `|x| >= 2^20 * pi/2` (about 1.65e6): the Cody-Waite reduction ends there and Payne-Hanek is not implemented. `use
  fmt_f64` gives `f64_to_fixed(x, digits, buf) -> u64`, the exact decimal value rounded ties-to-even, byte for byte
  `printf("%.*f")` and Python `format(x, ".Nf")` (`-0.00`, `inf`, `-inf`, `nan`, 1e21 and 1.8e308 included), plus
  `f64_to_fixed_plus` (`%+.*f`), `f64_pad_left(buf, n, width)` and `f64_fmt(x, digits, width, plus, buf)` (`%+W.Nf`).
  `use mt19937` gives `struct Mt`, `mt_seed_u32(m, seed)` (= `random.seed(seed)` for 0 <= seed < 2^32), `mt_random(m)`
  (53-bit, as `random.random()`), `mt_uniform(m, a, b)` and `mt_next32(m)`. Signatures and accuracy per function:
  `lib/README.md` of `erkin-contracts`; tests: `crates/uncle/tests/b4_libs.rs`.
- **Money (`erkin-contracts`, B4).** `use io, text, decimal` gives exact fixed-point money with no floats: a `Dec` is an
  `i64` count of 1/10 000 (12.5 is `125000`). `dec_parse(s, n, out) -> u64` (0 or an error code 1..4), `dec_to_str(d,
  places, buf) -> u64`, `dec_add dec_sub dec_mul dec_div dec_cmp dec_round(d, places)`. Rounding is half away from
  zero, applied once to the exact result (`dec_mul` uses a 128-bit product). Overflow and division by zero print
  `decimal error: <op> overflow|division by zero` and exit 134. Scope: today four places and an `i64` range; a chosen scale (8 for satoshi, 18 for wei…) and a wider range (up to `u256`) come with generics in step 5, so the same `decimal` also serves blockchain work, with today's form as the default. Operators (`a + b`) wait for user-defined operators
  (step 5). Tests: `crates/uncle/tests/b4_decimal.rs`.
- **Book ports of Stage 4.** `tests/books/c_guidance` (C `gudum`: `f64`, `math`, `fmt_f64`), `tests/books/py_micrograd` (Python
  `mikrograd`: `math`, `mt19937`, function pointers for `backward`) and `tests/books/go_inventory_decimal` (Go `envanter`:
  `decimal`) print byte for byte the output of the originals built with their own toolchains (gcc, CPython 3.12, Go 1.27),
  on both targets; the commands are in each project's `examples/SOURCE.md`.

### Errors in expanded code

A core error arising in code expanded by a contract points at the location of the word in the user's source,
and *(in code expanded by the `while` contract)* is appended to its message. For contract diagnostics without a
location (E0041), the contract file is written in the message.

## Generated code (x86-64 Linux, ELF64)

- Calling convention: arguments are pushed left to right, the caller cleans up with `add rsp, 8*n`, the return is
  in `rax`. Parameter `i` (of n parameters): `[rbp + 16 + 8*(n-1-i)]`; local `j`: `[rbp - 8*(j+1)]`.
  The frame is `8*locals`, rounded up to 16.
- Syscall: arguments in order `rdi, rsi, rdx, r10, r8, r9`; the number in `rax`.
- **The two forms of `_start`** (at the start of the text). `main`'s return value is the exit code.
  - Without arguments (if `argc`/`argv` are not used; 20 bytes):
    `call main; mov rdi, rax; mov rax, 60; syscall`
    = `E8 rel32` `48 89 C7` `48 B8 3C 00 00 00 00 00 00 00` `0F 05`.
  - With arguments (if `argc`/`argv` are used; 13 bytes are prepended, 33 in total): first it saves the initial
    `rsp` into an 8-byte slot in BSS:
    `mov rax, rsp` = `48 89 E0`; `lea rcx, [rip+disp32]` = `48 8D 0D disp32`; `mov [rcx], rax` = `48 89 01`;
    then the four instructions above (`E8 rel32` …). `argc()` reads `rsp` from the slot and takes `[rsp]`;
    `argv(i)` takes `[rsp + 8 + 8*i]`.
- **ELF (compact):** a 64-byte header + one 56-byte program header per segment (`e_phnum` of them), then the
  text (entry address = `0x400000 + 64 + 56 * e_phnum`, e.g. `0x400078` for a text-only program), then rodata,
  then data, then nothing: **the file has no padding the loader does not need** and ends at the last byte of
  the last segment with file content (data is 8-aligned in the file; rodata and text are not aligned). Segments
  are `PT_LOAD` with `p_align = 0x1000`. Text `R|X` (it also covers the headers), rodata `R`, data `R|W`,
  BSS `R|W` (takes no room in the file, zeroed in memory). **If rodata is empty, no zero-sized `PT_LOAD` is
  written** and the program header count drops accordingly; without BSS there is no BSS header either.
  **Addresses:** Linux requires only `p_offset ≡ p_vaddr (mod 0x1000)`, so each segment's `p_vaddr` is the first
  page after the previous segment's last byte, plus its file offset within a page
  (`p_vaddr = 0x400000 + page_up(previous end) + p_offset % 0x1000`). A page never holds two segments, so
  **no page is both writable and executable (W^X)**. There are no section headers.
- **BSS layout:** the `static`s without an initial value in definition order, one after another, each with its size
  rounded up to 8; if `argc`/`argv` are used, the 8-byte `rsp` slot at the very end. The size is written as
  `p_memsz` without rounding to `0x1000`. The BSS file offset is the 8-aligned end of the file content, so its
  address is 8-aligned.
- **Data segment (M5):** if there is a `static` with an initial value, a data segment (`R|W`, not executable, W^X)
  is loaded from the file (`p_filesz` = `p_memsz` = data size) directly after rodata (8-aligned). It holds the
  `static`s with initial values in definition order, each with its size rounded to 8; the initial value bytes at
  the start, the rest zero. BSS then follows on the next page. Segment order: text, rodata (absent if empty),
  data (absent if none), BSS (absent if none). In the meta-VM the initial values are written to memory as well
  (contract code can use the same form).

### What goes into the output (Step 4.5)

The binary (and the program the `vm` target runs) holds only what is **reachable from the entry** `main`, on both
targets, whichever file the code came from (the project's files, `use`d libraries, code produced by contracts):

- a function is kept if reachable code calls it directly or takes its address (`&f`, wherever the `&f` is: in a
  function, stored into a `static` table at run time, passed along);
- a `static` and a string literal are kept if kept code mentions them;
- everything else is **not emitted**: an unused function, the statics and strings only it used, and what only
  such code reaches. `use math` for one `sqrt` therefore costs a few hundred bytes, not the whole library.
- `argc()`/`argv()` make `_start` save `rsp` only if kept code reads them.

Kept items keep their order, so a program with no dead code is byte-identical to what it was before the pass.
Nothing else is optimised (no merging, no removal of parts of a function). Dead code is not type-checked any less:
diagnostics are given for every function as before; only the output is pruned. (On `vm`, `raw` is still E0065 even
in a function that is never reached.) Contract (meta-VM) code is never part of the user binary and is unaffected.

## Running in the meta-VM (B0, `target = vm`)

`uncle run <source> with target:vm` (or `target = vm` in config; `with` overrides config) runs the program in
uncle's meta-VM instead of as machine code. The front end is the same (contracts, hooks, layers, `lower`); the VM
interprets the IR the code generator reads. The purpose is twofold: a diagnostic by name instead of a segfault, and
measuring the compiler with an independent executor (`uncle test` runs every program on both targets, below).
`vm` works only with `run` and `test`; with `compile` it is E0070. `check` accepts both targets.

**Instructions.** The IR instructions have the same meaning as in contract mode (arithmetic is the same as the
code generator's: unsigned/signed, shift mask, `load` zero extension, `&&`/`||` short-circuit). `argc`/`argv`: the
arguments are written into VM memory as NUL-terminated strings; `argv(0)` is the program name. `raw` cannot be
interpreted: **E0065** while loading the module, even if it never runs (located at the `raw` statement). There is no
step limit (as with machine code).

**Emulated system calls** (x86-64 Linux numbers; returns as in Linux, errors as `-errno`). Any other number is
**E0066** (the number and the known name are in the message).

| No | Name | What it does in the VM |
|---|---|---|
| 0 | `read` | fd 0 → the real stdin (`stdin` in a test); an opened file → the real file |
| 1 | `write` | fd 1/2 → the real stdout/stderr; an opened file |
| 2 | `open` | a real file; flags `O_RDONLY`, `O_WRONLY`, `O_RDWR`, `O_CREAT`, `O_TRUNC`, `O_APPEND`; any other flag E0066; fds start at 3 |
| 3 | `close` | |
| 8 | `lseek` | |
| 9 | `mmap` | only `mmap(0, n, 3, 0x22, -1, 0)` (read-write, private, anonymous); a new zeroed region; any other form E0066; above 1 GiB in total `-ENOMEM` |
| 11 | `munmap` | invalidates the region as a whole (part of one is E0066) |
| 60, 231 | `exit`, `exit_group` | ends the program; the exit code is the low 8 bits |
| 228 | `clock_gettime` | the real clock (`CLOCK_REALTIME`, `CLOCK_MONOTONIC`; anything else `-EINVAL`) |
| 318 | `getrandom` | real randomness |

**The memory rule.** Memory consists of separate regions: rodata (strings, read-only), data (`static`s; initial
values copied), arguments, stack frames, and one region per `mmap`. Every access (system call buffers included) must
stay inside a single live region; otherwise **E0067** (width, read/write, address). The memory of a returned frame
and a `munmap`ped region become invalid; 0 and low addresses fall in no region. If frame memory exceeds 8 MiB,
**E0069** (stack overflow). Division by zero and `sdiv(minimum, -1)` are **E0068** (SIGFPE in machine code, 136).
Addresses differ from those in machine code: a program that prints addresses gives different results on the two
targets.

**Known limit.** The check is at region level: an overflow of a local buffer or of a `static` that writes into a
neighbour in the same frame/data region is not caught (it is silent in machine code too). The address of a returned
frame becomes valid again if a new frame was opened at the same place (`tests/b0/dangling_frame`: the write is not
caught, the read after the frame has closed is).

**Diagnostic.** The program may already have written what it wrote up to that point; the diagnostic goes to
stderr, exit code **2**. The location is that of the IR instruction that caused the error and shows its own file
(another file, too, in a multi-file project); the message carries the function name with the internal prefix
(`$<module>$`) hidden. If the location is a contract word itself, the **Errors in expanded code** rule applies.
```
error[E0067]: vm: invalid memory access: 8-byte read, address 0x140000000 (in function `element`)
  --> multi_file/src/array.erkin:7:12
```

**IR locations.** `ir::Function.spans` carries the source location of every instruction (the same length as
`body`). The code generator does not read this field: **binaries do not change by a single byte.**

**Testing on two targets.** `uncle test` runs every test program as machine code and in the VM; both must meet
the expectation. The VM gets the same bytes as `stdin` (stdin is empty if there are none), and `args` becomes the
same argv. The report names the target: `ok   name (x86_64-linux-elf, vm)`, `FAIL name: failed (vm): …`; if the
two targets give different results, also `machine code and vm differ: exit code 1 / 0` (only the fields that
differ; for a diagnostic, both in full). The `// target:` header ties a test to a single target (e.g. a test that
uses `raw`: `// target: x86_64-linux-elf`).

**Cross sweep** (`crates/uncle/tests/b0.rs`): every project under `tests/**` (and the `cases/` programs) runs on
both targets, and the exit code, stdout and stderr must be identical; the `tests/*.erkin` programs through
`uncle test`. Those that use `raw` (`tests/b0/raw`) and the deliberately faulty examples (`tests/b0/`:
out-of-bounds read/write, dangling frame, division by zero, infinite recursion, multi-file project, `while`
expansion) are in explicit lists: in the VM a diagnostic with the right code, file, line and function is checked,
and in machine code a crash (≥128). No project outside the lists can be skipped.

## uncle commands

| Command | Behaviour |
|---|---|
| `uncle new <name>` | Project skeleton (`hello, world` + a test); the name is `[a-z_][a-z0-9_]*` (B1), otherwise E0032 and no file is created |
| `uncle compile <source> [to:<dir>] [as:<name>] [with k:v (and\|,) k:v ...]` | `target/<name>` (or `to:`); if the target is `vm` (config or `with target:vm`), E0070 without a location, and nothing is written |
| `uncle run <source> [as:<name>] [with ... and args:"a, b"]` | Compiles to `cache/<name>` and runs it with the `args` items (each item is one argv entry as it is; `argv(0)` is the binary's path); the exit code is the program's (signal: 128+signal). If the target is `vm`, no binary is written and the program runs in the meta-VM (`argv(0)` is still the `cache/<name>` path); a VM diagnostic goes to stderr, exit 2 |
| `uncle check <source> [with ...]` | Compiles but writes no output; on success `ok: <name>` and, for each contract in config, a line `contract <name> → <path> ⟶ <lower path>` (paths inside the project relative to the root, outside ones absolute), then a `module <path> → <file>` line for every module that comes from a library or overrides one (B1); exit 0 |
| `uncle test <source>` | `tests/*.erkin`; headers `// expected-exit: N` (mandatory), `// expected-stdout: …`, `// args: input:a.txt, repeat:5` (split at commas, the same rule as `args`), `// stdin: …` (stdin is empty if absent), `// target: x86_64-linux-elf\|vm` (runs the test only on that target; any other value fails the test). Every test without that header runs **on both targets** (see **Running in the meta-VM**); escapes `\n` `\t` `\\`; the same header twice, or an old (Turkish) header name, fails the test; a test file can `use` `src/` files (M5) |

**Command form (B0):** `to:` and `as:` are single tokens, before `with`, each at most once (`check` takes neither,
`run` does not take `to:`). After `with` come `key:value` items, separated by `and` or `,` (a separate token or at
the end of an item: `layer:sys,`). The keys are `layer`, `target`, `profile`, `contracts`, `memory` (override config;
`contracts:"dbc, region"` replaces the list, `contracts:""` is the empty list) and `args` (only `run`; the items are
passed to the program as they are, uncle does not interpret names: `args:"input:a.txt, repeat:5"` → `argv(1)` =
`input:a.txt`, `argv(2)` = `repeat:5`). A multi-part value comes in the shell's quotes; uncle splits it at commas
and trims the whitespace around items (an item can contain spaces). The value is written in quotes (the shell may
expand an unquoted `{{…}}`). `{{ … }}` is a literal group: its contents stay as they are, with commas, spaces and
leading/trailing whitespace, and `{{` and `}}` are dropped; it can appear anywhere in an item, more than once
(`args:"title:{{Hello, world}}, repeat:5"` → `title:Hello, world` and `repeat:5`). Known limits: a comma inside an
item outside a group, and `}}` inside a group, are not possible. An empty item (`a,,b`, `a, `), an unclosed `{{`
and an unmatched `}}` are errors; an empty value (`args:""`) is the empty list. The same rule applies to
`contracts` and `// args:`. An unknown or repeated key, a missing/extra separator and the old form (`to out`,
`with -layer:sys`) are CLI errors (`error: …`, with a hint); an invalid value is E0021 without a location.

Exit codes: diagnostic 2; a failed test in `uncle test` 1. On a diagnostic stdout stays empty and no output file
is written (the old output is kept as well). Output is written to a temporary file and then `rename`d.

## Diagnostic codes

Single source: `crates/erkin_syntax/src/diag.rs`. Form: `error[CODE]: message` + `  --> path:line:column`.

| Code | Meaning |
|---|---|
| E0001 | unexpected character |
| E0002 | unterminated string |
| E0003 | unknown escape |
| E0004 | number does not fit in 64 bits |
| E0005 | syntax: expected ≠ found |
| E0006 | a word not in the core, or an unowned `/` `%` (needs a contract; `types` hint for `/ %`) |
| E0007 | undefined name |
| E0008 | name already defined |
| E0009 | argument count mismatch |
| E0010 | no `main` |
| E0011 | config layer lower than the source's |
| E0012 | unrecognised layer |
| E0013 | `len` outside a string literal |
| E0014 | more than 6 arguments to syscall |
| E0020 | unknown config key |
| E0021 | invalid config value / `with` option / `to` given to `run` |
| E0030 | I/O error |
| E0031 | no entry file |
| E0032 | invalid project name |
| E0033 | path already exists |
| E0034 | `store*` produces no value and cannot be used in an expression |
| E0035 | undefined label |
| E0036 | a `static`, buffer (`let name[N]`) or `const` name cannot be assigned and `&` cannot be taken of it |
| E0037 | a `raw` byte must be 0..=255 |
| E0038 | unknown register in `clobbers`, or `rsp`/`rbp` |
| E0039 | a `static` size cannot be zero; in `let name[N]` N must be an integer literal greater than zero; a size name must be a `const` with a value greater than zero |
| E0040 | `meta.`/`base.`/`contract` outside a contract file |
| E0041 | a contract cannot use `syscall`/`raw`/`argc`/`argv` at compile time |
| E0042 | a contract exceeded the step limit |
| E0043 | a core keyword cannot be owned |
| E0044 | two contracts own the word |
| E0045 | the contract's own error (`meta.error`, division by zero or overflow in the VM, invalid address, missing hook, misuse of a meta function) |
| E0046 | contract not found (the paths searched are listed) |
| E0047 | no `extends` target, or no `base.` hook |
| E0048 | a contract `uses` itself |
| E0049 | `uses`/`extends` cycle |
| E0050 | wrong handle kind in a meta call |
| E0051 | a file found by name reference declares a different contract name |
| E0052 | a type annotation (`: T`, `-> T`) still standing after the hooks; `types` hint |
| E0053 | a `.` field access, `[]` index or `as` conversion still standing after the hooks; `types` hint |
| E0054 | a top-level declaration was handled by no `program` hook (word and contract) |
| E0055 | `use` syntax or position (at the top of the file, after `@layer`, at most one; not as a statement) |
| E0056 | the `use`d file does not exist (the paths searched are in the message) |
| E0057 | a file `use`s itself |
| E0058 | a `pub` name of a file that was not `use`d; hint "add `use <file>`"; or, with `use lib { … }`, a `pub` name that the list does not name |
| E0059 | another file's private name: "`<name>` is private to file `<file>`" |
| E0060 | the same `pub` name in two files that `use` each other; two locations (unrelated files may share a `pub` name since step 4.5) |
| E0061 | ambiguous name: a file's own private name equals a `pub` name of a `use`d file |
| E0062 | `main` outside the entry file, or `pub main` |
| E0063 | an unrecognised file or directory under `src/` (except `contracts/` and `config.erkin`); no location, the path is in the message |
| E0064 | static with an initial value: an element outside 0..=255, or more elements than N |
| E0065 | the `vm` target cannot run `raw` (at load time; located at the `raw` statement) |
| E0066 | vm: a system call that is not emulated, or an unsupported form (`open` flag, `mmap` form, partial `munmap`) |
| E0067 | vm: invalid memory access (width, read/write, address; function name) |
| E0068 | vm: division by zero or signed division overflow |
| E0069 | vm: stack overflow (frames exceeded 8 MiB) |
| E0070 | the `vm` target works only with `run` and `test` (with `compile`; no location) |
| E0071 | character literal: empty, unclosed, more than one character, beyond one byte (`'ü'`) or a non-printable byte (B1.5) |
| E0072 | `const`: the value is not an integer/character/`-literal`/`const` name, a `const` cycle, in a function body or in a contract file (B1.5) |
| E0073 | `break`/`continue` outside a loop (left over after the hooks); hint: is `while`/`for` in config (B1.5) |
| E0074 | a contract that `provides` a capability the profile `forbid`s entered the project (profile, contract and capability named) (B2) |
| E0075 | profile not found (searched paths listed), or a syntax error / name mismatch in the profile file (B2) |
| E0076 | vm: `call` to an address that is not the start of a function (the address is in the message) (B3) |
| E0077 | vm: `call` passes n arguments to a function that takes m (function name, n and m in the message) (B3) |
| E0078 | `dbc`: `pre`/`post` is not at the start of the function body (reported as E0045 with `E0078` at the start of the message) (B3) |
| E0079 | `dbc`: `result` in a function with no result, or a local/parameter named `result` hides it (same reporting) (B3) |
| E0080 | malformed or out-of-range float literal (`1.` `.5` `1e5` `1.e5` `1e999`) (B4) |
| E0081 | float literal where only integers are allowed: `raw`, a byte `static` initializer, a `match` pattern (B4) |
| E0082 | a core feature (`types while for match enum`) named in a `contracts` list or a profile; remove the entry (Step 4.5) |
| E0083 | a name listed in `use lib { … }` that `lib` does not export (`pub`) (Step 4.5) |
| E0084 | an empty list in `use lib { }` (Step 4.5) |
| E0085 | `lib.name` where the used file `lib` has no `pub` function, static, constant or type `name` (Step 4.5) |
| E0086 | a bare name exported by two or more used libraries; the message names them and suggests `a.name` / `b.name` (Step 4.5) |
| E0087 | a local, parameter, static, function or constant named like a library the file `use`s (Step 4.5) |
| E0088 | a profile's `rules` list is not empty; only `rules []` is accepted until rule sets are defined (Step 4.5) |

A diagnostic's location always shows its own file (M5): `--> <project>/src/<file>.erkin:line:column`.

E0022 (M2's "`contracts` must be empty") was **removed** in M3.
