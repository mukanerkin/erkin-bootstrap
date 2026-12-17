# Step 0 — Safety net: running the program in the meta-VM — design

Date: 2026-12-12 · Status: **approved by the user** (2026-12-12) · **Step 0 complete** (2026-12-12, `2fa12ee`)

> **Status.** The completion criterion was met: the cross sweep ran 97 programs and 16 `uncle test` tests on both
> targets, and no difference came up between the code generator and the VM; the faulty examples under `tests/b0/`
> are diagnosed in the VM with E0067/E0068/E0069, with file:line and function name, and crash in machine code
> (136/139). `uncle run tests/m43/sha256 with target:vm` prints the three correct digests. 848 tests, 5 stress
> rounds green; the M1–M5 binaries byte-identical. The command form became named by user decisions (§3).

Parent documents: [uncle-design/](uncle-design/README.md) (§4.5 profile and config, §8.1 capability ladder),
[m5-thomas-preparation.md](m5-thomas-preparation.md), the language as it is today [docs/spec.md](../../spec.md).
If they conflict, the parent document wins; the conflict is written down here.

## 1. Purpose and why

The user's earlier language attempts (cyberlang, cw-lang, kam) drowned in segfaults of the programs they produced;
in kam the self-hosting fixed point (the compiler built with Rust = the compiler that compiles itself) was taken
for correctness, but the compiler could not compile other programs. So the first step of the capability ladder is
a safety net:

1. **A diagnostic instead of a segfault.** An Erkin program can be run in uncle's meta-VM instead of as machine
   code; the VM checks every memory access and reports an invalid access **with file:line:column and function
   name**.
2. **Measuring the compiler with an independent executor.** The same program is run as machine code and in the
   VM, and the outputs are compared. A difference is a bug in the code generator (or the VM). This measures the
   compiler not against itself but against a second implementation.
3. **A layout for book projects.** The acceptance tests of later steps (the reference outputs of the book
   projects) run with `uncle test`, on both targets at once.

**Completion criterion:**
- Every existing end-to-end program (`tests/e2e`, `tests/m3`…`tests/m5`; SHA-256 included) gives the same exit
  code and stdout on the `x86_64-linux-elf` and `vm` targets. Programs that use `raw` are in an explicit list and
  are rejected in the VM with E0065 (they are not silently skipped).
- Deliberately faulty programs (out-of-bounds read/write, division by zero, infinite recursion) are diagnosed by
  name on the `vm` target instead of segfaulting; in machine code they crash (128+signal).

**Out of scope:** a crash report (the name of the function that crashed in machine code) is not part of this
step; because it needs the function-address capability, it comes **in step 3 as a contract** (an unlisted contract
adds no bytes to the binary, normal binaries do not change). Per-object bounds checking (overflowing into a
neighbouring local in the same frame) is not included; see §4.

## 2. Approaches

| | Path | Why it was not / was chosen |
|---|---|---|
| A | **Running the program in the meta-VM** | **Chosen.** The VM already interprets the same IR for contracts and checks memory; in addition it becomes a second, independent executor. |
| B | Adding bounds checks to machine code | Grows and slows every binary, breaks byte identity; does not catch the compiler's own bugs. |
| C | A crash report only | Shows the place, not the cause; does not catch compiler bugs. Moved to step 3 (as a contract). |

**User correction (2026-12-12):** a profile is not a build mode (design §4.5: profile = a bundle of contracts +
settings that chooses the project's character). So there is no `profile = debug`; nor is the VM a new settings
axis — **it is a target**: `target = vm`.

## 3. What the user sees

- **Command form (user decision, 2026-12-12; replaces today's form `to d` / `as name` / `with -key:value`):**

  ```
  uncle run . to:out as:example with target:vm and profile:aerospace and args:"input:input.txt, repeat:5"
  ```

  - `to:<dir>`, `as:<name>`; after `with`, `key:value` items separated by `and` or `,`
    (`with target:vm, layer:sys` works too). Named, so that it reads like natural speech and it is clear what is
    what.
  - Keys: the config keys (`layer`, `target`, `profile`, `contracts`) and `args`. An unknown key, the same key
    given twice, or a missing or extra `and`/`,` is a CLI error (it is not passed over silently).
  - A multi-part value is grouped with double quotes: `args:"input:input.txt, repeat:5"`, `contracts:"while, for"`.
    The shell removes the quotes; uncle splits the value **at commas** and trims leading/trailing whitespace from
    items (an item may contain spaces). A value containing a comma or leading/trailing whitespace is written inside
    `{{ … }}` and stays as it is (user decision): `args:"title:{{Hello, world}}, repeat:5"` → `title:Hello, world`,
    `repeat:5`. An unclosed `{{` or a lone `}}` is an error; `}}` cannot be written inside a group (known limit).
    The value is written in quotes (bash expands an unquoted `{…,…}`). An empty item is an error; `args:""` means
    no arguments. `&` is not used: in the shell it is a command separator.
  - **Named program arguments (user decision):** `args` items are given in the form `name:value`, so the program
    finds a value by its name, not its position. uncle passes the items **as they are**, each as one argv entry
    (`argv(1)` = `input:input.txt`); looking up by name is the program's job and comes with a helper in Step 1's
    Erkin library. So the same form also works when the compiled binary is run directly:
    `./example input:input.txt repeat:5`. Unnamed items (`args:"input.txt"`) work too.
  - `args` only for `run` (on both targets); `argv(0)` is the program name. `args` in `compile`/`check` is an error.
  - Only the new form is valid; the old form (`to out`, `with -layer:sys`) is removed from uncle, the tests and the
    documents.
- `uncle run <source> with target:vm`: runs the program in the VM. `target = vm` can also be written in
  `config.erkin` (`with` overrides config, `profile < config < command`).
- `uncle compile … with target:vm` and `compile` with `target = vm` in config: **E0070** ("the `vm` target works
  only with `run` and `test`"). In the future the portable `.e` format could be this target's build output.
- `uncle test`: every test program runs **on both targets**; both must meet the expectation. New headers:
  - `// args: input:input.txt, repeat:5` (the same rule as `args`: separated by commas; the same escapes),
  - `// stdin: …` (stdin; the same escapes). If absent, stdin is empty.
  - `// target: x86_64-linux-elf` → only on that target (e.g. a test that uses `raw`). Any other value is E0021.
  The test report names the target: `failed (vm): stdout …`. If machine code and the VM give different results it
  says `machine code and vm differ: …`.
- VM diagnostics (the program may already have written what it wrote up to that point; the diagnostic goes to
  stderr, exit code **2**):

  ```
  error[E0067]: vm: invalid memory access: 8-byte read, address 0x1f40
    --> project/src/array.erkin:12:9  (in function `sum`)
  ```

## 4. The VM's program mode

- **Instructions:** all IR instructions of contract mode, with the same meaning. In addition:
  - `Syscall`: emulated per the table below; any other number is **E0066** (the number and the known name in the
    message).
  - `Argc`/`Argv`: the arguments are written into VM memory as NUL-terminated strings; `argv(0)` is the program name.
  - `Raw`: cannot be interpreted. **E0065** while loading the module (before running), located at the `raw` statement.
  - `Meta`: in program mode not an E0065-like error but an **internal error** (lower does not produce it).
- **Memory:** data (strings, `static`s; initial values copied) + stack frames + `mmap` regions in separate ranges.
  Every access must be inside the live range it belongs to; otherwise **E0067** (width, read/write, address). The
  memory of a returned frame becomes invalid. A `munmap`ped region becomes invalid.
- **Limits:** if the total frame memory exceeds 8 MiB, **E0069** (stack overflow; emulates the default 8 MiB stack
  of machine code). There is no step limit in program mode (as with machine code).
- **Arithmetic errors:** division by zero and `sdiv(i64::MIN, -1)` are **E0068** (SIGFPE in machine code, 136).
- **Location:** every IR instruction carries a source location (§5). The diagnostic's location is that of the
  instruction that caused the error; the function name is written with the internal prefix (`$<module>$`) hidden.
  For a location coming from a contract expansion the M3 rule applies: *(in code expanded by the `while` contract)*.
- **Known limit:** the check is at range level. An overflow of a local buffer (`let name[N]`) or a `static` that
  writes into a neighbour in the same frame/data region is not caught (it is silent in machine code too).
  Per-object checking is treated later as an improvement.

**Emulated system calls** (x86-64 Linux numbers; return values as in Linux, errors as `-errno`):

| No | Name | What it does in the VM |
|---|---|---|
| 0 | `read` | fd 0 → the real stdin (`stdin` in a test); an opened file → the real file |
| 1 | `write` | fd 1/2 → the real stdout/stderr; an opened file |
| 2 | `open` | a real file; flags `O_RDONLY`, `O_WRONLY`, `O_RDWR`, `O_CREAT`, `O_TRUNC`, `O_APPEND`; any other flag E0066 (the flag in the message); fds start at 3 |
| 3 | `close` | |
| 8 | `lseek` | |
| 9 | `mmap` | only anonymous + private (`MAP_PRIVATE|MAP_ANONYMOUS`, fd −1); a new zeroed region; any other form E0066 |
| 11 | `munmap` | invalidates the region |
| 60, 231 | `exit`, `exit_group` | ends the program; the exit code is the low 8 bits |
| 228 | `clock_gettime` | the real clock (`CLOCK_REALTIME`, `CLOCK_MONOTONIC`) |
| 318 | `getrandom` | real randomness (with std; no external crate) |

Because the real file and clock accesses happen at run time, not at compile time, they do not break the rule of
design §4 that "a contract cannot reach the file system at compile time": contract mode does not change, and
`syscall` is still E0041 there.

## 5. Internal structure

- **IR locations:** `spans: Vec<Span>` is added to `ir::Function`, the same length as `body`; `lower` writes into
  each instruction the location of the expression/statement that produced it. The code generator does not read
  this field: **binaries do not change by a single byte.** Contract IR carries locations too (contract diagnostics
  may use them later; nothing changes in this step).
- **VM:** a program mode in `erkin_meta`; system calls go through an interface (`ProgramIo`), so unit tests run
  with fake I/O and uncle supplies real I/O. Contract-mode behaviour does not change.
- **uncle:** `target` values `x86_64-linux-elf | vm`; `run` and `test` use machine code or the VM depending on the
  target.
- **Diagnostic codes:** E0065–E0070 (§3, §4), constructors in `diag.rs`.

## 6. Later (user note, 2026-12-12)

`args` does the basic job for now. It will be strengthened as needed: dynamic parameters, JSON values, escape
sequences (`\n`, `\{` …). Not done in this step; a separate decision when the need arises.

## 7. Left to the implementer

- The internal layout of the VM's memory ranges and the starting addresses (only 0 and below `GUARD` stay invalid).
- The details of the `ProgramIo` interface; addressing of `mmap` regions.
- Which IR instruction carries which location (rule: an instruction that can cause an error carries the location
  where the user wrote that operation).
- The exact wording of diagnostic texts (the examples above show the direction).
