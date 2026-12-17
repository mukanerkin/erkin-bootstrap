# Step 1.5 — before / after

Date: 2026-12-12 · Design: [b15-syntax-conveniences.md](b15-syntax-conveniences.md) §5 · Language definition: [docs/spec.md](../../spec.md)

Five groups of files written in Step 1 were rewritten with the B1.5 features: `tests/books/zig_chip8`,
`tests/books/ada_calc`, `tests/books/c_counter`, `lib/text.erkin`, `lib/args.erkin`. The fragments below are taken from
these files. "Before" is the state at `e77a4c1`, "after" the state at this step's last commit.

> **Note (2026-12-17).** The code fragments below are shown with English identifiers and comments, as part of the
> English migration of the repository. At the commits named above the identifiers were in ASCII Turkish (e.g.
> `rakam_degeri` for `digit_value`); the structure and the line counts are unchanged. Program output strings such as
> `"Hata: sifira bolme ya da …"` are reference data that must match the Turkish book byte for byte, and stay verbatim.

**Behaviour did not change.** All of the book runner's examples, `zig_chip8`'s 19 `uncle test` tests and the `lib`
tests give the same result on both targets (`x86_64-linux-elf`, `vm`). `uncle run tests/books/zig_chip8` is
byte-identical to the reference `demo.out` on both targets (sha256 `0878b4b7…a641`).

**Binaries.** The binaries of the 78 projects in the repository were compiled before and after and compared. Only the
binaries of the three rewritten projects changed (`match` and `break` generate different code). `lib/text` and
`lib/args` only got character literals and `const`; since these produce the same binary as literals, the binaries of
every project that uses the library stayed byte-identical.

## Character literal

`ada_calc` — the digit value for `Integer'Value` (`ada_calc.erkin`):

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
fn digit_value(c: u8) -> u64 {
    if c >= 48 && c <= 57 {
        return (c - 48) as u64
    }
    if c >= 65 && c <= 70 {
        return (c - 55) as u64
    }
    if c >= 97 && c <= 102 {
        return (c - 87) as u64
    }
    return 99
}
```

</td><td>

```erkin
fn digit_value(c: u8) -> u64 {
    if c >= '0' && c <= '9' {
        return (c - '0') as u64
    }
    if c >= 'A' && c <= 'F' {
        return (c - 'A' + 10) as u64
    }
    if c >= 'a' && c <= 'f' {
        return (c - 'a' + 10) as u64
    }
    return 99
}
```

</td></tr></table>

`lib/args` — the characters of a named argument's name:

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
return (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || c == 95
```

</td><td>

```erkin
return (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || c == '_'
```

</td></tr></table>

`zig_chip8` — the screen's pixel characters (`screen.erkin`): the comments `32 // ' '`, `35 // '#'`, `10 // '\n'` are
gone; `' '`, `'#'`, `'\n'` are written in their place.

## `const`

`ada_calc` — functions that return a constant:

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
// 2^31: the magnitude limit (…).
fn LIMIT() -> u64 {
    return 2147483648
}
…
    if a > (LIMIT() + 1) / b {
        return LIMIT() + 1
    }
```

</td><td>

```erkin
// 2^31: the magnitude limit (…).
const LIMIT = 2147483648
…
    if a > (LIMIT + 1) / b {
        return LIMIT + 1
    }
```

</td></tr></table>

`zig_chip8` — sizes and the VF register (`cpu.erkin`). A `pub const` is visible in other files too: `screen.erkin`
uses `SCREEN_W`/`SCREEN_H` through `use cpu`, and `rom.erkin`'s `DEMO_LENGTH` is both an array size and an argument in
`main`.

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
pub struct Cpu {
    memory: [u8; 4096]
    …
    screen: [u8; 2048]   // 64×32
…
    if n > 4096 - 0x200 { return 0 }
…
        c.v[15] = (t >> 8) as u8
```

</td><td>

```erkin
pub struct Cpu {
    memory: [u8; MEMORY]
    …
    screen: [u8; SCREEN_SIZE]
…
    if n > MEMORY - PROGRAM_START { return 0 }
…
        c.v[VF] = (t >> 8) as u8
```

</td></tr></table>

## Multi-line list

`zig_chip8` — the font table (`cpu.erkin`). Before, the 80 values were on a single line (505 characters); reading the
digit boundaries meant counting.

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
static FONT: [u8; 80] = [0xF0, 0x90, 0x90,
  0x90, 0xF0, 0x20, 0x60, 0x20, 0x20, 0x70,
  0xF0, 0x10, 0xF0, 0x80, 0xF0, 0xF0, …]
// (actually a single line)
```

</td><td>

```erkin
static FONT: [u8; FONT_SIZE] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0,   // 0
    0x20, 0x60, 0x20, 0x20, 0x70,   // 1
    0xF0, 0x10, 0xF0, 0x80, 0xF0,   // 2
    …
    0xF0, 0x80, 0xF0, 0x80, 0x80,   // F
]
```

</td></tr></table>

`zig_chip8` — the demo ROM (`rom.erkin`). Before, the meaning of the instructions was written separately in the
header comment; now each instruction is on its own line, with its comment next to it:

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
//   6C02 VC = 2 (y) · 6B02 VB = 2 (x) · …
pub static DEMO_LENGTH: u64 = 44
pub static DEMO: [u8; 44] = [0x6C, 0x02, 0x6B,
  0x02, 0x6A, 0x00, 0xFA, 0x29, 0xDB, 0xC5, …]
// (actually a single line)
```

</td><td>

```erkin
pub const DEMO_LENGTH = 44
pub static DEMO: [u8; DEMO_LENGTH] = [
    0x6C, 0x02,     // VC = 2 (y)
    0x6B, 0x02,     // VB = 2 (x)
    0x6A, 0x00,     // VA = 0 (digit)
    0xFA, 0x29,     // I = font(VA)
    …
    0x12, 0x2A,     // 0x22A: jump to self (halt)
]
```

</td></tr></table>

## `match`

`zig_chip8` — opcode dispatch (`execute`, shortened). Each of the 16 groups is an arm; the former final `else` is now
an explicit `0xF000` arm. Nested `match`es (the `0x0000`, `0xE000` groups) follow the same form.

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
let group: u64 = op & 0xF000
if group == 0x0000 {
    if nn == 0xE0 {
        mem_set(&c.screen, 0, 2048)
    } else if nn == 0xEE {
        c.sp = c.sp - 1
        c.pc = c.stack[c.sp]
    }
} else if group == 0x1000 {
    c.pc = nnn as u16
} else if group == 0x3000 {
    if c.v[x] == nn { skip(c) }
…
} else {
    f_instructions(c, x, nn)
}
```

</td><td>

```erkin
match op & 0xF000 {
    0x0000 => {
        match nn {
            0xE0 => { mem_set(&c.screen, 0, SCREEN_SIZE) }
            0xEE => {
                c.sp = c.sp - 1
                c.pc = c.stack[c.sp]
            }
        }
    }
    0x1000 => { c.pc = nnn as u16 }
    0x3000 => { if c.v[x] == nn { skip(c) } }
    …
    0xF000 => { f_instructions(c, x, nn) }
}
```

</td></tr></table>

`ada_calc` — the operators (`calculate`):

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
if op == 43 {
    v = a + b
} else if op == 45 {
    v = a - b
} else if op == 42 {
    v = a * b
} else if op == 47 {
    if b == 0 {
        return CONSTRAINT_ERROR()
    }
    v = a / b
} else {
    return INVALID_OPERATION()
}
```

</td><td>

```erkin
match op {
    '+' => { v = a + b }
    '-' => { v = a - b }
    '*' => { v = a * b }
    '/' => {
        if b == 0 {
            return Result.ConstraintError
        }
        v = a / b
    }
    _ => { return Result.InvalidOperation }
}
```

</td></tr></table>

## `enum`

`ada_calc` — `calculate`'s result codes (the two exceptions in Ada, and success). Before: three constant functions and
an `if h == …` chain; now an `enum` and a `match`. Config: `contracts = [enum, match, types, while, for]`.

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
fn OK() -> u64 {
    return 0
}
fn CONSTRAINT_ERROR() -> u64 {
    return 1
}
fn INVALID_OPERATION() -> u64 {
    return 2
}
…
let h: u64 = calculate(a, op, b, &result)
if h == CONSTRAINT_ERROR() {
    print("Hata: sifira bolme ya da …")
    return 0
}
if h == INVALID_OPERATION() {
    …
}
```

</td><td>

```erkin
enum Result { Ok, ConstraintError, InvalidOperation }
…
match calculate(a, op, b, &result) {
    Result.ConstraintError => {
        print("Hata: sifira bolme ya da …")
        return 0
    }
    Result.InvalidOperation => {
        …
    }
}
```

</td></tr></table>

## `break` / `continue`

`c_counter` — the counterpart of `fgets` (`read_chunk`): the `more` flag and the `else` indentation are gone.

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
let i: u64 = 0
let more: u64 = 1
while more && i + 1 < size {
    if fill(g) == 0 {
        more = 0
    } else {
        let c: u8 = g.buf[g.head]
        g.head = g.head + 1
        out[i] = c
        i = i + 1
        if c == 10 {
            more = 0
        }
    }
}
```

</td><td>

```erkin
let i: u64 = 0
while i + 1 < size {
    if fill(g) == 0 {
        break
    }
    let c: u8 = g.buf[g.head]
    g.head = g.head + 1
    out[i] = c
    i = i + 1
    if c == '\n' {
        break
    }
}
```

</td></tr></table>

`ada_calc` — reading a digit sequence (`digits`): the flag is gone, and the `i[0] + 1` step shared by both arms is
written once.

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
let more: u64 = 1
while more {
    let d: u64 = digit_value(s[i[0]])
    if d < base {
        …
        i[0] = i[0] + 1
    } else if s[i[0]] == 95 && digit_value(s[i[0] + 1]) < base {
        i[0] = i[0] + 1
    } else {
        more = 0
    }
}
```

</td><td>

```erkin
while 1 {
    let d: u64 = digit_value(s[i[0]])
    if d < base {
        …
    } else if s[i[0]] != '_' || digit_value(s[i[0] + 1]) >= base {
        break
    }
    i[0] = i[0] + 1
}
```

</td></tr></table>

`zig_chip8` — sprite drawing (`draw`): the clipping conditions moved out of the loop condition and the inner `if` and
became `break`s; the outer loop became a `for` (the counter is no longer incremented by hand). The inner `break`
leaves only the inner `for`.

<table><tr><th>Before</th><th>After</th></tr><tr><td>

```erkin
let row: u64 = 0
while row < n && py + row < 32 {
    …
    for col in 0..8 {
        let ex: u64 = px + col
        if ex < 64 && ((byte >> (7 - col)) & 1) == 1 {
            …
        }
    }
    row = row + 1
}
```

</td><td>

```erkin
for row in 0..n {
    if py + row >= SCREEN_H { break }
    …
    for col in 0..8 {
        let ex: u64 = px + col
        if ex >= SCREEN_W { break }
        if ((byte >> (7 - col)) & 1) == 1 {
            …
        }
    }
}
```

</td></tr></table>

`continue` found no place in these five files: no loop had a "skip this round" pattern, and it was not forced in.

## Line counts

`wc -l` (total) and code lines (excluding blank lines and comment-only lines), before → after:

| File | `wc -l` | Code lines | Note |
|---|---|---|---|
| `zig_chip8/src/cpu.erkin` | 235 → 255 (+20) | 202 → 217 (+15) | font 1 → 18 lines; 8 `const`s; `execute` 57 → 48 lines |
| `zig_chip8/src/screen.erkin` | 26 → 27 (+1) | 20 → 21 (+1) | `FRAME_SIZE` const |
| `zig_chip8/src/rom.erkin` | 8 → 29 (+21) | 3 → 26 (+23) | ROM 1 → 24 lines, one line per instruction |
| `zig_chip8` total (5 files) | 293 → 335 (+42) | | |
| `ada_calc/src/ada_calc.erkin` | 243 → 230 (−13) | 205 → 191 (−14) | 4 constant functions → 1 `enum` + 1 `const` |
| `c_counter/src/c_counter.erkin` | 103 → 106 (+3) | 83 → 83 (0) | 2 `const`s added, the `more` flag and `else` gone |
| `lib/text.erkin` | 198 → 201 (+3) | 156 → 157 (+1) | the `A_MINUS_TEN` const and its comment |
| `lib/args.erkin` | 81 → 81 (0) | 60 → 60 (0) | character literals only |
| **total** (9 files) | 918 → 953 (+35) | | |

The line count is not a measure of gain: 38 of CHIP-8's +42 lines are the unfolding of two lists squeezed onto a
single line (font +17, `rom.erkin` +21). Apart from those, the total is −3 lines. The real gain is in reading: most
magic numbers got names (`'0'`, `VF`, `MEMORY`), dispatch tables can be seen at a glance, and flag-driven loops read
straight.

## Where the new features are not enough (input for later steps)

1. **Missing escapes:** no `\r`, `\v`, `\f` (and `\xNN`). `c_counter`'s `isspace` writes `c >= '\t' && c <= 13`.
2. **`const` does no arithmetic:** derived values are computed by hand and written separately, and their link to the
   source is lost: `SCREEN_SIZE = 2048` (`SCREEN_W * SCREEN_H`), `FRAME_SIZE = 4128` (`SCREEN_H * (SCREEN_W * 2 + 1)`),
   `A_MINUS_TEN = 87` in `lib/text` (`'a' - 10`; written as an expression it would be added at run time and the binary
   would change), `mem_set(&c.stack as *u8, 0, 32)` (16 × 2). Compile-time computation is in step 5 of the design.
3. **No array size query:** `FONT` and `FONT_SIZE`, `DEMO` and `DEMO_LENGTH` are kept separately; with something like
   `len(FONT)` the second name would not be needed. The `FONT_ADDR` table (digit × 5) is still written by hand.
4. **`match` is only a statement:** there is no value-producing `match`. That is why there is
   `let ch: u8 = ' '; if … { ch = '#' }` in `screen_draw` and a `v = …` assignment in every arm of `calculate`.
5. **No range patterns:** `digit_value`, `is_space`, `is_letter` would naturally be a `match` of the form
   `'0'..'9' => …`; they stayed as `if` chains.
6. **`enum` is not a type, and there is no exhaustiveness check:** `calculate` returns `-> u64`; the compiler does not
   say whether all 16 CHIP-8 groups have an arm, or whether every member of `Result` is handled.
7. **`{ }` even for a single statement in an arm:** `0x1000 => { c.pc = nnn as u16 }`. Small, but it repeats in 16 arms.
8. **Infinite loop:** written as `while 1 { … break … }`; there is no separate `loop`. Enough for now.
9. **Left out of scope:** `zig_chip8/tests/*.erkin` (19 tests) were not rewritten in this task; they still contain
   single-line ROM lists and numbers such as `2048`, `15`.
