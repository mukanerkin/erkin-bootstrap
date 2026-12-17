# Erkin and uncle — design: §5 Core language

> A section of the approved design document. Index: [README.md](README.md)

## 5. Core language — engineer's proposal

The core is enough to write what assembly can do, more readably — and no more.

**Values.** There is a single value type: the target's **machine word** (64 bits on
x86-64). The core has no notion of type; types are a contract (M4).

**Constructs.**

| Construct | Example | Note |
|---|---|---|
| function | `fn add(a, b) { return a + b }` | Parameters and locals on the stack |
| local | `let x = 5` · `x = x + 1` | A stack slot |
| global data | `static buf[256]` | A byte buffer in BSS; name = address |
| string literal | `"hello\n"` | In read-only data; its value is an address. `len("...")` at compile time |
| condition | `if c { } else { }` | `c != 0` is true |
| label / jump | `label top` · `goto top` | Loops are contracts built on this |
| memory | `load8/16/32/64(addr)` · `store8/16/32/64(addr, v)` · `&x` | The width is written explicitly |
| arithmetic | `+ - * & \| ^ << >> ~ -` | Unsigned/logical |
| signed operations | `sdiv srem sar slt sle` + `udiv urem` | No ambiguity: the sign is in the name |
| comparison | `== != < <= > >=` | Unsigned, produce 0/1, emit no branch |
| system call | `syscall(n, a0, ..., a5)` | Target-specific; which layers forbid it: §4.5.1 |
| raw bytes | `raw [0x0f, 0x31] clobbers [rax, rdx]` | Stating what it clobbers is mandatory |
| layer | `@metal` · `@sys` · `@app` · `@script` | Rule: `config.layer ≥ the highest @layer in the tree` |
| entry | `fn main()` | If `main` returns, the exit code is its return value |

**Syntax rules.** Statements end at the end of a line (no semicolons), blocks are
`{ }`, comments `//`. Numbers are decimal, `0x`, `0b`; a number that does not fit
in a word is rejected.

**Calling convention.** Engineer's proposal: arguments are evaluated left to right
and, at first, are passed on the stack on x86-64 (simple, unlimited arguments).
Passing arguments in registers is the job of an optimisation contract.

**Program start-up.** A start-up stub is part of the target. On Linux x86-64,
`_start` does exactly this:

1. Saves `argc`/`argv` from the stack.
2. Calls `main`.
3. Makes the `exit` system call with the return value.

The stub is ~20 bytes and is written out byte by byte in `docs/spec.md`. It is not
hidden; it is a documented necessity. The command line is reached from the core
with `argc()` and `argv(i)`; the latter gives the address of a NUL-terminated
string. A bare-metal target has no stub, and `argc`/`argv` are rejected there.

**Unreachable code.** uncle writes into the binary only the functions **reachable**
from `main` (and from entries that contracts explicitly export). This does not
count as an optimisation; it is linking, like a linker's `--gc-sections`. The
guarantee "an unused contract adds no bytes" rests on it. A warning is given for a
user function that is never called. The rule applies to the user's own code too.

**Hello world, in the core:**

```erkin
@metal

fn main() {
    let msg = "hello, world\n"
    syscall(1, 1, msg, len("hello, world\n"))   // write(stdout, ...)
    return 0
}
```
