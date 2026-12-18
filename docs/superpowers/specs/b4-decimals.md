# Step 4 — Decimals: `f64` in the core, money as a library — design

Date: 2026-12-18 · Status: **draft, waiting for the user's approval.** The direction was approved by the user
(2026-12-18: "both — `f64` in the core as a machine capability, fixed-point decimals for money"). Every detail
below is the main session's call and is open to review.

Parent documents: [uncle-design/08-roadmap.md](uncle-design/08-roadmap.md) (§8.1, step 4),
[inventory-book-projects.md](inventory-book-projects.md) (`FLOAT`: 12 projects; the guidance computer and
`mikrograd`), [b3-identity.md](b3-identity.md), the language today [docs/spec.md](../../spec.md).

## 1. Why

Twelve book projects need decimals. Two kinds of need, which want different answers:

- **Science and simulation** (the C guidance computer: `sqrt`, `atan2`, `sin`, `cos`, `%.2f`; Python
  `mikrograd`: `exp`, `tanh`, a seeded `random.uniform`, `%.6f`; later the SLM track). This is IEEE-754 binary64,
  the CPU's own number. Emulating it in software would be slow and pointless.
- **Money** (MukanMarket, the Go inventory, invoices). Binary floats are wrong here: `0.1 + 0.2 != 0.3`. Money is
  an integer count of a small unit with exact rounding rules.

The core principle decides the split: binary64 arithmetic is a capability of every machine, so its *operations*
are core; everything built on top (types, maths functions, printing, money) is a contract or a library.

## 2. Decisions (main session's calls, open to review)

### 2.1 Core: float literals and `f*` built-ins, nothing else

The core stays untyped: a binary64 number is a 64-bit word holding its IEEE bit pattern, exactly as a signed
number is a word that `sdiv`/`slt` read as signed. Floats travel in the same registers and stack slots as every
other value; the calling convention does not change.

- **Float literal:** `digits . digits [e|E [+|-] digits]` (`1.5`, `0.25`, `6.02e23`, `1.0e-3`). Its value is the
  correctly rounded binary64 bit pattern (round to nearest, ties to even — what Rust's `f64::from_str` gives).
  `1.`, `.5`, `1e5` (no dot), `1.e5` and a literal that overflows to infinity are **E0080** (malformed or out of
  range float literal). A float literal is valid in expressions and as a `const` value; in `raw`, in a byte
  `static` initializer and as a `match` pattern it is **E0081** (float literal not allowed here). `-1.5` is the
  unary minus of the core applied to a word, so it is only meaningful with the `types` contract (below), which
  rewrites it.
- **Built-ins** (reserved names, E0008), all on words holding binary64 bits:

  | Built-in | Meaning | x86-64 (SSE2, bytes from the Intel manual) |
  |---|---|---|
  | `fadd(a,b) fsub(a,b) fmul(a,b) fdiv(a,b)` | IEEE add/sub/mul/div, round to nearest even | `addsd subsd mulsd divsd` |
  | `fsqrt(a)` | IEEE square root (exact, correctly rounded) | `sqrtsd` |
  | `flt(a,b) fle(a,b) feq(a,b)` | 1 or 0; any NaN operand gives 0 | `ucomisd` + `setcc` |
  | `itof(i)` | signed 64-bit integer → binary64, correctly rounded | `cvtsi2sd` |
  | `ftoi(x)` | binary64 → signed 64-bit, truncating toward zero; NaN or out of range gives `0x8000000000000000` (the x86 "integer indefinite") | `cvttsd2si` |

  Values move between general registers and XMM with `movq`. MXCSR stays at its default: round to nearest,
  all exceptions masked — division by zero gives ±infinity, never a trap.
- **`target = vm`** computes the same bits as native, including NaN results: an operation on non-NaN inputs
  that produces NaN gives `0xFFF8000000000000` (x86's default NaN), and an operation with a NaN input returns the
  first NaN operand quieted, as SSE2 does. `ftoi` follows x86, not Rust's saturating `as`.
- **Rejected:** (a) an `f64` type in the core — the core has no types, and adding the first one for floats would
  split the core in two; (b) x87 — 80-bit intermediates break bit-identity between targets; (c) passing floats in
  XMM registers — only needed for a C ABI, which Erkin does not have.

### 2.2 The `types` contract: the `f64` type

- New type `f64` (8 bytes, usable in locals, parameters, results, struct fields, arrays, pointers).
- A float literal has type `f64`. An integer literal in an `f64` context is converted at compile time when it is
  exactly representable (|v| ≤ 2^53): `let x: f64 = 2` is `2.0`; otherwise a diagnostic. A float literal in an
  integer context is a diagnostic.
- No implicit conversion between integer types and `f64`. `f64 → word` is implicit like every type (rule 3);
  `word → f64` only in `@metal` (so a library can reinterpret bits).
- **Translation:** `+ - * /` → `fadd fsub fmul fdiv`; unary `-` → `x ^ 0x8000000000000000` (sign flip, exact,
  also on `-0.0` and NaN); `< <=` → `flt fle`, `a > b` → `flt(b, a)`, `a >= b` → `fle(b, a)`; `==` → `feq`,
  `!=` → `feq(a, b) == 0` (so `NaN != NaN` is 1, as IEEE says). `% & | ^ ~ << >>` on `f64` are diagnostics.
- **`as`:** integer → `f64` correctly rounded (`itof`; `u64` values ≥ 2^63 are handled so the result is still
  correctly rounded); `f64` → integer truncates toward zero (`ftoi`, then the usual narrowing). An out-of-range
  or NaN source gives the x86 indefinite value before narrowing; a program that must catch that checks with
  `dbc` (`pre x == x && x < 9.2e18 …`).
- `const PI = 3.141592653589793` works through the core's `const`.

### 2.3 Libraries in `erkin-contracts` (Erkin code, no libm, no external code)

Each in its own file, so that programs that do not use it keep byte-identical binaries (the step 3 lesson:
uncle does not drop unused functions).

- **`lib/math.erkin`:** `f64_abs floor ceil trunc fmod sin cos tan atan atan2 exp log tanh pow_int` and `PI`.
  `sqrt` is a one-line wrapper over `fsqrt`. Accuracy goal: correctly rounded where a known algorithm does it
  cheaply, at most 1 ulp everywhere; documented per function and checked by tests against values the builder
  derives independently (not copied from the implementation's own output).
- **`lib/fmt_f64.erkin`:** `f64_to_fixed(x, digits, buf) -> u64` — the exact decimal expansion of the binary
  value rounded to `digits` places, ties to even, with `-`, `inf`, `nan` — byte for byte what C `printf("%.*f")`
  and Python `format(x, ".Nf")` print. Helpers for a sign flag (`%+.3f`) and width padding. Parsing (`dec → f64`)
  is not in this step (no target program needs it).
- **`lib/mt19937.erkin`:** the Mersenne Twister with Python's seeding (`init_by_array`), `random()` (53-bit) and
  `uniform(a, b)`, so `random.seed(42)` programs reproduce Python's sequence exactly. The existing `lib/rand`
  (xorshift) is unchanged.
- **`lib/decimal.erkin` — money:** `Dec` is an `i64` count of 1/10 000 units (four decimal places, like SQL
  `money`), so ±922 337 203 685 477.5807 is the range. Functions: `dec_parse(s, n, out)`, `dec_to_str(d, places,
  buf)`, `dec_add dec_sub dec_mul dec_div dec_cmp dec_round(d, places)`. Rounding is **half away from zero**
  (the commercial rule used in Turkish invoicing) and is applied in `dec_mul`, `dec_div` and `dec_round`.
  Overflow and division by zero stop the program with `decimal error: <op> overflow|division by zero` on stderr
  and exit 134 (the same exit as memory misuse and contract violations). No `f64` is involved anywhere.
  Scope (2026-12-18, user decision): today four places and an `i64` range; a chosen scale (8 for satoshi, 18 for wei…) and a wider range (up to `u256`) come with generics in step 5, so the same `decimal` also serves blockchain work, with today's form as the default.
  Operator syntax for `Dec` (`a + b`) needs user-defined operators and waits for step 5; until then money is
  written with function calls.

## 3. Acceptance (from the books)

| Project | Book | Proves |
|---|---|---|
| **`gudum`** (guidance computer: interceptor simulation with proportional navigation and PID) | C | `f64`, `sqrt atan2 sin cos fabs`, `%.2f` |
| **`mikrograd`** (autograd + MLP training, `random.seed(42)`) | Python | `exp`/`tanh`, MT19937, `%.6f` / `%+.3f`, indirect calls for backward |
| `mini-proje-envanter` (inventory, total value as an aligned table) | Go | `lib/decimal` |

Stdout is byte for byte the frozen reference output (built with the book's own toolchain) on both targets. If a
port differs only because a maths function is off by an ulp, the fix is a more accurate function, not a looser
test; a tolerance needs the main session's approval and a note in `SOURCE.md`. Every existing program and book
port stays byte-identical.

## 4. Left to the builder

The exact register sequences for each built-in; how the VM represents NaN propagation internally (it must only
match the bits); the algorithms in `lib/math` (argument reduction for `sin`/`cos` must be good enough for the
guidance computer's angles; Payne–Hanek is not required); the big-integer method inside `f64_to_fixed`;
whether `gudum`'s CSV file is also compared (if the book runner can compare an output file, do so; otherwise say
so in `SOURCE.md`).
