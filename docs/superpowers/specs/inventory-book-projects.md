# Inventory: Erkin capability table for the book series projects

Status: input document (not a decision). Date: 2026-12-12.
Source: `/projects/books/programlama-dilleri` (10 books, 117 mini projects, 10 capstones). The source was not
touched; it was only read.

This document is the input to the decision to "grow the language by writing the book projects in Erkin". For each
mini project it lists what the project asks of Erkin, compared with today's Erkin (end of M5, `docs/spec.md`). The
order of steps and the language decisions are a **draft**; the decision belongs to the main session.

The books are in Turkish. Project names (`mini-proje-…`) and reference code paths (`kod/…`) are file names in that
external source and are kept verbatim so they can be found; their meaning is in the "What it does" column.

## Reading method and confidence

- For each of the 117 mini project files the title, the introductory paragraph and the "Goal/Purpose" section were
  read; libraries and concepts used in the code blocks (`rand`, `HashMap`, `f64`, `thread`, `printf`, `svc` etc.)
  were searched for in the file. Where unclear, the reference code was opened (e.g. Go `envanter` keeps prices as
  integer cents, `float64` only for printing; Rust `minicw` numbers are `f64`).
- The introductions of all sub-section files of the 10 capstones were read; the file lists of the reference code and
  critical places (the CHIP-8 random opcode, the RISC-V kernel's instruction list, the guidance `math.h` usage) were
  checked.
- Not every file was read line by line. Judgements drawn from the body but not verified are marked **(guess)**.

## Today's Erkin (summary, as the yardstick)

Present: x86-64 Linux ELF, no libc; every system call through `syscall` (`read`, `write`, `open`, `mmap`,
`getrandom`, `clock_gettime`, `clone` … all can be called raw); `argc()`/`argv(i)`; integers (`types`: u8…u64,
i8…i64, `word`), pointer `*T`, `struct`, fixed array `[T; N]`, stack buffer `let name[N]`, `static` (initialised
included), multi-file projects (`use`/`pub`), the `while`/`for` contracts, layers, `raw` byte embedding (e.g.
`rdtsc`, `rdrand`), `uncle test` (exit code + stdout).

Absent: heap/allocator, dynamic strings, growable lists, dictionaries, floating-point numbers, a thread abstraction,
a network abstraction, a formatted printing library, function pointers / indirect calls (guess: not in the spec),
generics, a C ABI (Erkin's calling convention pushes onto the stack, not System V), arm64/riscv/16-bit targets, SIMD,
flat binary output.

## Tags

The fixed tags from the task brief and five tags this document adds (marked **new**).

| Tag | Meaning (the yardstick in this document) |
|---|---|
| `TODAY` | Today's Erkin is enough. Converting an integer to/from text (itoa/atoi), reading stdin/a file with a raw `read`, a single raw call such as `rdtsc`/`getrandom` counts as **TODAY**: the user writes it by hand (as in `tests/m43/sha256`). |
| `HEAP` | Memory whose size is unknown at run time (allocator, `malloc`/`Box`/`Vec`). Can be written by hand with a raw `mmap`, but there is no language support/library. |
| `STRING` | Dynamic strings: concatenation, splitting, upper/lower case, UTF-8 character handling, string-keyed lookup. |
| `DICT` | Hash table / set (`HashMap`, `map`, `dict`, `set`, `mapping`). |
| `FLOAT` | Floating-point numbers (`f32/f64/float/double`) or maths such as `sqrt/atan2/tanh`. |
| `FORMAT` | Formatting beyond simple itoa: aligned tables, fixed width, decimal point, producing/parsing JSON. |
| `RANDOM` | Random numbers (a PRNG or an operating-system source). |
| `TIME` | Clocks, measuring durations, timeouts, dates. |
| `FILE-DIR` | A file/directory abstraction: path handling, walking directories, a buffered input library that reads line by line. Raw `open/read/write/close` counts as **TODAY**. |
| `PROCESS` | Starting/waiting for processes, signals. |
| `THREAD` | Threads, channels, mutexes, async, tasks, protected objects. |
| `NET` | Sockets, HTTP server/client. |
| `SIMD` | Vector instructions (SSE/AVX, NEON). |
| `FFI` | Interoperating with C (being called from C or calling C, the System V/AAPCS ABI). |
| `BARE` | Running without an operating system: booting, linker scripts, MMIO/UART, flat binaries. |
| `TARGET-ARM64` | Needs the arm64 instruction set or qemu-aarch64. |
| `TARGET-RISCV` | Needs the RISC-V instruction set or qemu-riscv. |
| `TARGET-16BIT` | x86 real mode (16-bit) and 32-bit protected mode code. |
| `LANG-SPECIFIC` | A feature or tool peculiar to that language (ownership, `unsafe`, macros, Makefile, sanitizers, cargo/pip packaging, observing with gdb, EVM gas). It has no counterpart in Erkin, or none that makes sense. |
| `GENERIC` (**new**) | Parametric types (`Stack<T>`, `Stack(T)`, Ada generics, Python `[T]`). Can be adapted in Erkin with a single type (`u64`/`word`), but the feature itself is a big language decision. |
| `INDIRECT-CALL` (**new**) | Function pointers, closures, trait objects, dynamic dispatch. Absent in today's Erkin (guess: no indirect `call` form is defined in the spec). |
| `TEST-TOOL` (**new**) | The project's real subject is test infrastructure: coverage measurement, table tests, fuzz/property tests, benchmarks. `uncle test` only compares exit code + stdout. |
| `PROOF` (**new**) | Pre/postconditions, loop invariants, formal proof (SPARK, Ada `Pre/Post`). Directly related to Erkin's contract idea. |
| `EVM` (**new**) | The Ethereum virtual machine target and the chain environment (`msg.value`, `payable`, storage, gas). Related to the L1 blockchain roadmap. |

## Families of similar projects

The "Similar" column uses the family letter.

| Family | Content |
|---|---|
| A | Greeting / a first CLI that takes arguments |
| B | Number-guessing game |
| C | Word / text counter (`wc`-like, most frequent word) |
| D | Statistics over a list of numbers (read numbers from a file/stdin/argv, skip bad lines) |
| E | Stack / queue / ring buffer ADT |
| F | State machine |
| G | A fully tested small library |
| H | Worker pool / producer-consumer / concurrent checker |
| I | Measure-speed-up-measure-again (performance) |
| J | First asm program (two lines + exit code) |
| K | Walk an array and sum / copy |
| L | Bit operations: popcount, base conversion, flag masks |
| M | FizzBuzz |
| N | An asm library called from C |
| O | Hand-written `strlen` / `memcpy` / `strcpy` / `memcmp` |
| P | Rewrite a hot function by hand and measure |
| Q | Dot product, scalar and SIMD |
| R | `cat` without libc |
| S | A program on bare hardware that writes to a UART |
| T | Multi-file module / package / library |
| U | Generic collection |
| V | Pipeline / plug-in chain |
| W | The register↔memory "journey", observing byte order |
| X | The Solidity vault / token / ownership family |

## Mini projects

Column abbreviations: **Fit** = fit for Erkin; **Measurement** = reference code (path relative to the `kitap-*/`
root) + whether the output is deterministic + whether the same output from the Erkin version can be compared. "in
md" = the code is only in the chapter file, there is no separate `kod/` directory.

### Book 01 — Rust

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-selamlama | Greets with a random "quote of the day". | `RANDOM` `LANG-SPECIFIC` | adaptable: quotes in a `static`, randomness with `getrandom`/`rdrand`; the cargo dependency lesson is meaningless | in md; not deterministic; comparable if the seed is fixed | A |
| mini-proje-sayi-tahmin | Has the user guess a number between 1 and 100. | `RANDOM` | adaptable: stdin `read` + atoi is TODAY, randomness is a raw call | in md; not deterministic; comparable with a fixed seed and canned input | B |
| mini-proje-kelime-sayaci | Gives the character, word and line counts of a text and its longest word. | `TODAY` `LANG-SPECIFIC` | fits: a byte scan over fixed text/stdin; UTF-8 character counting by hand (skip continuation bytes); the ownership lesson does not exist in Erkin | in md; deterministic; yes | C |
| mini-proje-durum-makinesi | A turnstile state machine; keeps coin/pass statistics. | `TODAY` | fits: states are constants, `struct` and an `if` chain are enough | in md; deterministic; yes | F |
| mini-proje-dosya-araci | Gives count/sum/mean/min/max of the numbers in a file, reports errors by name. | `FLOAT` `LANG-SPECIFIC` | adaptable: the mean as integer + remainder or fixed point; no `thiserror` | in md; deterministic; partly, if the mean's format changes | D |
| mini-proje-log-analiz | Counts lines per level in a log file, finds the most frequent error message. | `DICT` `STRING` `HEAP` | adaptable: a fixed-size hash table in a `static`, by hand; what it really wants is a dictionary | in md; deterministic (order on ties is a guess); yes | C |
| mini-proje-generic-kutuphane | A generic `Yigin<T>` (stack: push/pop/peek, trait bounds, lifetimes). | `GENERIC` `HEAP` `LANG-SPECIFIC` | adaptable: a `u64` stack in a fixed array; the generics and lifetime lesson is lost | in md; deterministic; yes | E, U |
| mini-proje-kutuphane | Turns the word counter into a library with `sayim`/`donusum` (counting/conversion) modules. | `TODAY` `STRING` | adaptable: M5 multi-file + `pub` is enough; upper-casing is TODAY in ASCII, needs UTF-8 for Turkish letters (guess) | in md; deterministic; yes | T, C |
| mini-proje-plugin | A pipeline of text transformers with trait objects and closures. | `INDIRECT-CALL` `HEAP` `STRING` | does not fit (today): can be imitated with a transformer id + an `if` chain, but the project's subject is dynamic dispatch | in md; deterministic; yes | V |
| mini-proje-test-kapsamli | A mean/median/standard deviation library; unit + integration + doc tests, benchmarks. | `FLOAT` `TEST-TOOL` `LANG-SPECIFIC` | adaptable: fixed point + integer square root; tests with `uncle test`, no benchmarks | in md; deterministic; partly, given the decimal display difference | G, D |
| mini-proje-is-kuyrugu | Distributes jobs to worker threads, collects with a channel and `Arc<Mutex>`. | `THREAD` | does not fit: possible with raw `clone`+`futex`, but no language/library support | in md; the sum of results is deterministic, the order is not; the sum is compared | H |
| mini-proje-performans | Compares a bounds-checked and an `unsafe` sum with its own measuring macro. | `TIME` `LANG-SPECIFIC` | adaptable: `rdtsc` with `raw` is TODAY; "checked vs unchecked loop" is two functions in Erkin | in md; time is not deterministic; the sum is compared | I |

### Book 02 — Go

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-selamlama | A greeting tool configured with an `-isim` (name) flag. | `TODAY` | fits: scanning `argv` and string comparison by hand | `kod/selamla/`; deterministic; yes | A |
| mini-proje-sayi-tahmin | A 1–100 number-guessing game. | `RANDOM` | adaptable | `kod/tahmin/`; not deterministic; with a fixed seed | B |
| mini-proje-envanter | Adds/removes products, reports the total value as an aligned table. | `FORMAT` `TODAY` | fits: prices in the code are integer cents (`float64` only for printing, the code was read); the aligned table + the "450.00" format by hand | `kod/envanter/`; deterministic; yes | — |
| mini-proje-generic | Generic `Filtrele/Donustur/Indirge` (filter/map/reduce) and a generic `Kume` (set). | `GENERIC` `INDIRECT-CALL` `DICT` `HEAP` | does not fit (today): the sum of three missing language features | `kod/koleksiyon/`; deterministic; yes | U |
| mini-proje-arac | Reads numbers from a file/stdin, skips bad lines and reports errors by kind. | `FLOAT` `LANG-SPECIFIC` | adaptable: TODAY if reduced to integers; `errors.Is/As` is Go-specific | `kod/sayisal/`; deterministic; yes (with integer input) | D |
| mini-proje-worker-pool | A pool with a fixed number of worker goroutines, a time limit with `context`. | `THREAD` `TIME` | does not fit | `kod/havuz/`; order not deterministic | H |
| mini-proje-json-cli | Reads a JSON task list and produces a report sorted by date. | `FORMAT` `STRING` `HEAP` `TIME` | does not fit (in the near term): needs a JSON parser + dates + a sorting library | `kod/gorev/`; deterministic (not if there is an "overdue" computation relative to today, guess) | — |
| mini-proje-test-paketi | A wallet library; table tests, error tests, example tests, benchmarks, 100% coverage. | `TEST-TOOL` `TODAY` | adaptable: the wallet core is TODAY, tests with `uncle test`; no coverage or benchmarks | `kod/cuzdan/`; deterministic; yes | G, X |
| mini-proje-rest | A JSON REST note service (HTTP, middleware, clean shutdown). | `NET` `THREAD` `FORMAT` `STRING` `HEAP` | does not fit | `kod/notservis/`; request/response deterministic; needs a network test | — |
| mini-proje-profil | Finds a slow word counter with pprof and speeds it up. | `DICT` `STRING` `TIME` `LANG-SPECIFIC` | adaptable: once dictionaries arrive; `rdtsc` instead of pprof | `kod/hizlandir/`; counts deterministic, time not | I, C |

### Book 03 — Python

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-cli | Asks for name and age, gives a personal reply (`datetime`). | `TIME` | adaptable: `clock_gettime` + computing the year by hand, or ask for the year | `kod/selamla/selamla.py`; depends on the year, not deterministic | A |
| mini-proje-sayi-tahmin | Number guessing, tells the number of tries. | `RANDOM` | adaptable | `kod/tahmin/tahmin.py`; with a fixed seed | B |
| mini-proje-kelime-sayaci | Counts words, gives the three most frequent. | `DICT` `STRING` `HEAP` | adaptable: once dictionaries arrive | `kod/kelimeler/kelime_say.py`; deterministic (tie order a guess); yes | C |
| mini-proje-kesir | A `Kesir` (fraction) type that reduces, adds/multiplies and compares. | `TODAY` `LANG-SPECIFIC` | fits: `struct {num, den}` + gcd functions; no operator overloading and no `__float__` | `kod/kesir/`; deterministic; yes | — |
| mini-proje-pipeline | A lazy data-processing pipeline with generators. | `LANG-SPECIFIC` `INDIRECT-CALL` | adaptable: step-by-step processing in a single loop; the laziness lesson is lost | `kod/pipeline/pipeline.py`; deterministic; yes | V |
| mini-proje-arac | Reads a dirty CSV, skips and reports bad lines, gives the right exit code. | `STRING` `FLOAT` | adaptable: CSV splitting by hand; fixed point if amounts are decimal (guess) | `kod/satirisle/satirisle.py` + `satislar.csv`; deterministic; yes | D |
| mini-proje-paket | Turns the word counter into an installable, multi-module package. | `LANG-SPECIFIC` `DICT` | adaptable: M5 multi-file is enough; `pyproject`/`uv` are meaningless | `kod/arac/`; deterministic; yes | T, C |
| mini-proje-tipli-modul | A Protocol-constrained generic repository, clean under `mypy --strict`. | `GENERIC` `DICT` `LANG-SPECIFIC` | does not fit (today) | `kod/tipli/depo.py`; deterministic | U |
| mini-proje-async | Checks resources concurrently with asyncio, timeouts and a semaphore. | `THREAD` `TIME` | does not fit | `kod/eszamanli/denetle.py`; durations not deterministic | H |
| mini-proje-test | A typed core, 100% coverage, property-based tests (hypothesis). | `TEST-TOOL` `STRING` `LANG-SPECIFIC` | adaptable: the core (text shortening, estimation) + `uncle test` | `kod/dogrula/`; deterministic | G |
| mini-proje-hizlandir | Finds duplicates in a large list; naive vs set, measured. | `DICT` `RANDOM` `TIME` | adaptable: a set by hand or by sorting | `kod/hizlandir/hizlandir.py`; data random, time variable | I |

### Book 04 — Zig

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-cli | Greets every name given as an argument, otherwise "Merhaba, dünya!" (Hello, world!). | `TODAY` | fits | `kod/selamla/selamla.zig`; deterministic; yes | A |
| mini-proje-sayi-tahmin | A number-guessing game. | `RANDOM` | adaptable | `kod/tahmin/tahmin.zig`; with a fixed seed | B |
| mini-proje-eval | Prints and evaluates the expression tree of `(3 + 4) * 2`. | `FLOAT` `TODAY` | adaptable: nodes as `struct` + pointers, on the stack; integer values instead of `f64` | `kod/eval/eval.zig`; deterministic; yes for integer examples | — (rehearsal for minicw) |
| mini-proje-kelime-sayaci | Word frequency on stdin, prints the top 10 sorted (arena, HashMap). | `HEAP` `DICT` `STRING` | adaptable: once a dictionary + allocator arrive | `kod/kelimeler/kelimeler.zig`; deterministic; yes | C |
| mini-proje-arac | Sums numbers from stdin line by line, skips and reports bad ones. | `TODAY` | fits: integers, `read` + atoi | `kod/satirisle/satirisle.zig`; deterministic; yes | D |
| mini-proje-generic-stack | A generic `Stack(T)` with comptime. | `GENERIC` `HEAP` | adaptable: a `u64` stack | `kod/genericstack/stack.zig`; deterministic | E, U |
| mini-proje-proje | A multi-file statistics tool with `build.zig` (numbers from argv). | `FLOAT` `TODAY` `LANG-SPECIFIC` | adaptable: M5 multi-file + `uncle test`; integers instead of `parseFloat` | `kod/arac/`; deterministic; yes | T, D |
| mini-proje-c-cagir | Calls its own C code from Zig with `@cImport`. | `FFI` | does not fit (no linker and no C ABI) | `kod/cinterop/`; deterministic | N |
| mini-proje-test | A growable text buffer `Metin` (text), tests with leak checking. | `HEAP` `STRING` `TEST-TOOL` | does not fit (today); together with HEAP, the first rehearsal for dynamic strings | `kod/dogrula/metin.zig`; deterministic | G |
| mini-proje-hizlandir | Measures the sum of a large `f32` array with scalar code and SIMD. | `SIMD` `FLOAT` `TIME` | does not fit | `kod/hizlandir/hizlandir.zig`; time variable | I, Q |
| mini-proje-kutuphane | A fixed-capacity generic ring buffer `Halka(T)` (ring). | `GENERIC` | adaptable: a `u64` ring in a `static` | `kod/idiomatik/halka.zig`; deterministic | E |

### Book 05 — C

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-cli | Greets the names given as arguments. | `TODAY` | fits | `kod/selamla/selamla.c`; deterministic; yes | A |
| mini-proje-sayi-tahmin | Number guessing, defending against missing/bad input. | `RANDOM` | adaptable (a raw source instead of a `rand`+`time` seed) | `kod/tahmin/tahmin.c`; with a fixed seed | B |
| mini-proje-ters-cevir | Reverses an integer array in place; the unsigned overflow trap. | `TODAY` | fits (in Erkin comparison is already unsigned: the same trap can be taught) | `kod/tersle/tersle.c`; deterministic; yes | K |
| mini-proje-vektor | An integer vector that doubles in size with `malloc/realloc`. | `HEAP` | adaptable: a hand-written allocator over `mmap`; what it really wants is a heap | `kod/vektor/vektor.c`; deterministic; yes | — |
| mini-proje-bayraklar | Manages the device status flags in a byte with masks. | `TODAY` | fits | `kod/bayraklar/bayraklar.c`; deterministic; yes | L |
| mini-proje-sayac | Counts lines/words/characters on stdin (a sibling of `wc`). | `TODAY` | fits: comparison with the real `wc` is ready | `kod/sayac/sayac.c`; deterministic; yes, against `wc` too | C |
| mini-proje-ub-avi | Finds and fixes 5 deliberate pieces of undefined behaviour with sanitizers. | `LANG-SPECIFIC` | does not fit: Erkin has no UB (every operation's meaning is defined, overflow wraps); the lesson could become a "why Erkin has no UB" document | `kod/ubavi/`; the fixed version is deterministic | — |
| mini-proje-adt | A multi-file stack ADT library with opaque pointers. | `TODAY` `HEAP` | adaptable: M5 `pub` gives hiding; TODAY if the capacity is fixed | `kod/yigin/`; deterministic; yes | E, T |
| mini-proje-make | A multi-file project skeleton with a Makefile and sanitizer targets. | `LANG-SPECIFIC` `TODAY` | adaptable: in Erkin `uncle new` + multi-file give the skeleton; a Makefile is meaningless | `kod/arac/`; deterministic | T |
| mini-proje-test | An overflow-safe `aralik` (range) module (clamping, safe mean), 100% coverage. | `TODAY` `TEST-TOOL` | fits: the core + `uncle test`; no coverage measurement | `kod/dogrula/`; deterministic; yes | G |
| mini-proje-hizlandir | Measures AoS and SoA layouts in a particle system. | `FLOAT` `TIME` | adaptable: integer particles + `rdtsc`; the layout lesson holds with Erkin `struct`s | `kod/hizlandir/hizlandir.c`; time variable | I |
| mini-proje-ring-buffer | A fixed-capacity FIFO ring buffer without dynamic memory. | `TODAY` | fits | `kod/ringbuffer/`; deterministic; yes | E |

### Book 06 — Ada

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-cli | Takes a name and greets, otherwise usage instructions. | `TODAY` | fits | `kod/selamla/`; deterministic; yes | A |
| mini-proje-sayi-tahmin | Number guessing, number of tries. | `RANDOM` | adaptable | `kod/tahmin/`; with a fixed seed | B |
| mini-proje-birim-donusum | km↔mile, °C↔°F converter with unit-safe types. | `FLOAT` `LANG-SPECIFIC` | adaptable: fixed point; the "distinct unit type" idea would be an interesting extension with the `types` contract (guess) | `kod/birimler/`; deterministic; partly, given the decimal format | — |
| mini-proje-adt | A 10-element integer stack with a private type. | `TODAY` | fits | `kod/yigin/`; deterministic; yes | E |
| mini-proje-sekiller | Area and perimeter of circle/rectangle/triangle. | `FLOAT` `FORMAT` | adaptable: needs π and scientific notation (`2.82743E+01`) | `kod/sekiller/`; deterministic; not byte for byte | — |
| mini-proje-hesap | A CLI calculator `hesap 10 + 5`, a division-by-zero exception. | `TODAY` `LANG-SPECIFIC` | fits: an error code/message instead of an exception; the zero check by hand | `kod/hesap/`; deterministic; yes | — |
| mini-proje-kuyruk | A generic bounded FIFO queue, exceptions when full/empty. | `GENERIC` `LANG-SPECIFIC` | adaptable: a `u64` queue | `kod/kuyruk/`; deterministic | E, U |
| mini-proje-uretici-tuketici | Producer-consumer with a task + a protected object, the total 210 is verified. | `THREAD` | does not fit | `kod/ureticituketici/`; the total is deterministic | H |
| mini-proje-siralama | Sorting and binary search with `Pre/Post` contracts. | `TODAY` `PROOF` | fits: the algorithm is TODAY; contracts by hand as run-time checks | `kod/siralama/`; deterministic; yes | — |
| mini-proje-aorte | An integer arithmetic library proven free of run-time errors with SPARK. | `PROOF` `LANG-SPECIFIC` | adaptable: the computations are TODAY; no proof | `kod/aorte/`; output deterministic; the proof result cannot be compared | — |
| mini-proje-ikili-arama | Binary search proven with a loop invariant. | `PROOF` `TODAY` | adaptable: the search is TODAY, no proof | `kod/ikiliarama/`; deterministic; output yes | — |
| mini-proje-cift-dogrulama | Verifies the same module twice with gnattest and gnatprove. | `PROOF` `TEST-TOOL` `LANG-SPECIFIC` | adaptable: the test half with `uncle test` | `kod/ciftdogrulama/`; deterministic | G |
| mini-proje-durum-makinesi | A traffic-signal state machine with preconditions, rejects invalid transitions. | `TODAY` `PROOF` | fits | `kod/durummakinesi/`; deterministic; yes | F |

### Book 07 — Solidity

All Solidity projects run on the EVM and are tested with Foundry/Hardhat. They have no meaning in today's Erkin; a
"logic simulation" (a balance ledger, voting rules) can be written on x86 with integers + a dictionary, but the real
lesson (gas, `payable`, reentrancy, proxies) needs an EVM target.

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-sayac | An on-chain counter that refuses to decrement at zero, Foundry tests. | `EVM` `TODAY` | adaptable: the logic is TODAY, no chain | `kod/sayac/`; deterministic | X |
| mini-proje-cuzdan | A simple wallet for depositing and withdrawing ETH (`mapping`, `payable`). | `EVM` `DICT` | does not fit (no EVM) | `kod/mini-cuzdan/`; deterministic | X |
| mini-proje-gas-optimizasyon | Measures the gas difference between unpacked and packed versions of a registry. | `EVM` `LANG-SPECIFIC` | does not fit (gas is EVM-specific; the bit-packing part is TODAY) | `kod/gas-optimizasyon/`; gas numbers deterministic | — |
| mini-proje-oylama | Voting with an array of `struct`s, a `mapping` and a phase `enum`. | `EVM` `DICT` | adaptable (as a simulation) | `kod/oylama/`; deterministic | X |
| mini-proje-token-transfer | Bulk token distribution; custom errors, events, `try/catch`. | `EVM` `DICT` `LANG-SPECIFIC` | does not fit | `kod/token-transfer/`; deterministic | X |
| mini-proje-ownable-pausable | Applies the ownership + pausing patterns to a vault through inheritance. | `EVM` `DICT` `LANG-SPECIFIC` | does not fit | `kod/ownable-pausable/`; deterministic | X |
| mini-proje-kendi-token | Deploys an ERC-20 token to anvil and transfers it with `cast`. | `EVM` `DICT` | does not fit | `kod/kendi-token/`; deterministic | X |
| mini-proje-bul-duzelt | Finds and fixes two security holes in `SavunmasizStaking` (vulnerable staking). | `EVM` `LANG-SPECIFIC` | does not fit | `kod/bul-duzelt/`; deterministic | X |
| mini-proje-kasa-taslak | A deposit/withdrawal vault, fuzz and invariant tests. | `EVM` `DICT` `TEST-TOOL` | does not fit | `kod/kasa-taslak/`; fuzz is random | X |
| mini-proje-uups | Upgrades the vault from v1 to v2 with a UUPS proxy. | `EVM` `LANG-SPECIFIC` | does not fit | `kod/uups-proxy/`; deterministic | X |
| mini-proje-hardhat-deploy | Repeats the Foundry cycle with Hardhat. | `EVM` `LANG-SPECIFIC` | does not fit (a tooling lesson) | `kod/hardhat-ornek/`; deterministic | — |
| mini-proje-mini-audit | Applies an audit checklist to a given contract. | `EVM` `LANG-SPECIFIC` | does not fit (a reading/auditing exercise) | **no separate code** (the contract is in the md) | X |

### Book 08 — x86-64 assembly

The reference code is in per-part directories; the project↔file mapping was derived from the file names **(guess)**.

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-selam | Writes two lines and ends with a chosen exit code (NASM and AT&T). | `TODAY` | fits: stdout + exit code identical; no two-syntax lesson | `kod/kisim-0/selam_intel.asm`, `selam_att.s`; deterministic; yes | J |
| mini-proje-bayt-duzeni | Observes the in-memory bytes of values of different sizes with objdump/gdb. | `TODAY` `LANG-SPECIFIC` | adaptable: the program dumps the bytes itself with an initialised `static` + `load8` | `kod/kisim-1/bayt.asm` etc.; deterministic; yes (if a dump format is chosen) | W |
| mini-proje-dizi-topla | Sums an integer array with `base+index×scale`. | `TODAY` | fits | `kod/kisim-2/topla.asm`; deterministic; yes (exit code) | K |
| mini-proje-bit-taban | popcount and converting a number to hex text. | `TODAY` | fits | `kod/kisim-3/popcount.asm`, `tohex.asm`; deterministic; yes | L |
| mini-proje-fizzbuzz | FizzBuzz 1–15, remainder with `div`, decimal printing. | `TODAY` | fits | `kod/kisim-4/fizzbuzz.asm`; deterministic; yes | M |
| mini-proje-c-kutuphane | Calls an asm library that follows the System V ABI from C. | `FFI` | does not fit (Erkin's calling convention is not System V, no linker) | `kod/kisim-5/mathlib.asm`, `main.c`; deterministic | N |
| mini-proje-strlib | Hand-written `strlen`, `strcpy`, `memcmp`. | `TODAY` `FFI` | fits: TODAY as Erkin functions; the test driver from C is the FFI part | `kod/kisim-6/strlib.asm`; deterministic; yes | O |
| mini-proje-optimize-et | Rewrites a hot C function in asm and measures it. | `FFI` `TIME` | adaptable: the Erkin version is compared with a `raw` version | `kod/kisim-7/topla_c.c`, `topla_asm.asm`, `surucu.c`; result deterministic, time not | P, I |
| mini-proje-nokta-carpimi | `float` dot product, scalar vs SSE. | `SIMD` `FLOAT` `FFI` | does not fit | `kod/kisim-8/dot_scalar.asm`, `dot_simd.asm`, `dotdrv.c`; result deterministic (up to rounding-order differences) | Q |
| mini-proje-cat | `cat` without libc: file name from argv, `open/read/write/close`. | `TODAY` | fits: the most natural project for today's Erkin | `kod/kisim-9/mycat.asm`; deterministic; yes (against `cat` too) | R |
| mini-proje-sicak-dongu | Makes a branch-bound loop branchless and measures it with `rdtsc`. | `TIME` `FFI` | adaptable: Erkin comparisons are already branchless with `setcc`; `rdtsc` with `raw` | `kod/kisim-10/branch.c`, `branchless.c`, `rdtsc.asm`; time variable | I |
| mini-proje-crackme | Solves its own crackme with gdb (white hat). | `TODAY` `LANG-SPECIFIC` | adaptable: the crackme can be written in Erkin; the analysis with gdb | `kod/kisim-11/crackme.c`; deterministic | — |

### Book 09 — ARM64 assembly

All the user-mode projects can be written in Erkin on x86-64 as "the same output" (**adaptable**); the
arm64-specific lesson (barrel shifter, `ldp/stp`, `madd`) waits for the M7 arm64 target.

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-selam | A first ARM64 program that writes two lines and exits cleanly. | `TARGET-ARM64` | adaptable (TODAY on x86) | `kod/kisim-0/selam.s`; deterministic; yes | J |
| mini-proje-yolculuk | Moves a value register→memory→register and traces it step by step in qemu. | `TARGET-ARM64` `LANG-SPECIFIC` | adaptable | `kod/kisim-1/yolculuk.s`; deterministic | W |
| mini-proje-dizi | Copies an array two elements at a time with `ldp/stp`. | `TARGET-ARM64` `LANG-SPECIFIC` | adaptable (the copy is TODAY) | `kod/kisim-2/kopya.s`; deterministic | K |
| mini-proje-barrel | Indexing and multiplication by folding the shift into the instruction. | `TARGET-ARM64` `LANG-SPECIFIC` | adaptable (the meaning is TODAY, the lesson is arm64-specific) | `kod/kisim-3/barrel.s`; deterministic | L |
| mini-proje-fizzbuzz | FizzBuzz 1–20, with `write`. | `TARGET-ARM64` | adaptable (TODAY on x86) | `kod/kisim-4/fizzbuzz.s`; deterministic; yes | M |
| mini-proje-c-kutuphane | Calls AAPCS64-conforming `kare` (square) and `ebob` (gcd) from C. | `TARGET-ARM64` `FFI` | does not fit (the gcd core is TODAY) | `kod/kisim-5/matematik.s`, `main.c`; deterministic | N |
| mini-proje-metin | Hand-written `strlen` and `memcpy`, copies a text and prints it. | `TARGET-ARM64` | adaptable (TODAY on x86) | `kod/kisim-6/strlen.s`, `metinisle.s`; deterministic; yes | O |
| mini-proje-sicak-fonksiyon | Writes a sum of squares in asm with `madd` and stitches it into C. | `TARGET-ARM64` `FFI` | adaptable (the sum of squares is TODAY) | `kod/kisim-7/hizli.s`, `anamain.c`; deterministic | P |
| mini-proje-nokta-carpim | Dot product scalar vs NEON, with the qemu measurement limit stated. | `TARGET-ARM64` `SIMD` `FLOAT` `FFI` | does not fit | `kod/kisim-8/nokta.s`, `noktamain.c`; result deterministic | Q |
| mini-proje-cat | `cat` without libc. | `TARGET-ARM64` | adaptable (TODAY on x86) | `kod/kisim-9/cat.s`; deterministic; yes | R |
| mini-proje-olcum | Measures an array sum with one and with four accumulators. | `TARGET-ARM64` `TIME` `FFI` | adaptable | `kod/kisim-10/dongu.s`, `main.c`; sum deterministic, time not | I |
| mini-proje-baremetal | A bare program that sets up a linker script + stack and prints one line to the UART. | `TARGET-ARM64` `BARE` | does not fit | `kod/kisim-11/boot.s`, `link.ld`; deterministic (qemu output) | S |

### Book 10 — RISC-V assembly

| Project | What it does | Tags | Fit | Measurement | Similar |
|---|---|---|---|---|---|
| mini-proje-merhaba | A first RISC-V program that writes two lines and exits cleanly. | `TARGET-RISCV` | adaptable (TODAY on x86) | `kod/kisim-0/merhaba.s`; deterministic; yes | J |
| mini-proje-yolculuk | Moves an array in memory into registers and sums it (advancing a pointer). | `TARGET-RISCV` | adaptable (TODAY on x86) | `kod/kisim-1/yolculuk.s`; deterministic; yes | K, W |
| mini-proje-indeksleme | Walks and sums the same array with a fixed base + index. | `TARGET-RISCV` | adaptable (TODAY on x86) | `kod/kisim-2/indeksleme.s`; deterministic; yes | K |
| mini-proje-bitler | popcount + a number's binary representation. | `TARGET-RISCV` | adaptable (TODAY on x86) | `kod/kisim-3/bitler.s`; deterministic; yes | L |
| mini-proje-fizzbuzz | FizzBuzz 1–20, without the M extension (hardware division). | `TARGET-RISCV` | adaptable: computing the remainder without division is an interesting exercise in Erkin too | `kod/kisim-4/fizzbuzz.s`; deterministic; yes | M |
| mini-proje-kutuphane | Calls three asm functions that follow the calling convention from C. | `TARGET-RISCV` `FFI` | does not fit | `kod/kisim-5/kutuphane.s`, `ana.c`; deterministic | N |
| mini-proje-strlen-memcpy | Hand-written `strlen`/`memcpy` and record processing with struct offsets. | `TARGET-RISCV` | adaptable (TODAY on x86: `struct` + `load/store`) | `kod/kisim-6/` (`mini_kayit.s`, `blok_kopya.s` a guess); deterministic | O |
| mini-proje-sicak-fonksiyon | Writes an integer dot product in C and in asm and compares them. | `TARGET-RISCV` `FFI` | adaptable (the integer dot product is TODAY) | `kod/kisim-7/nokta.c`, `nokta_asm.s`; deterministic; yes | P, Q |
| mini-proje-rv64i-vs-rv64gc | Writes multiplication with RV64I (shift-and-add) and with M (`mul`) and compares the code. | `TARGET-RISCV` `LANG-SPECIFIC` | adaptable: shift-and-add multiplication is TODAY in Erkin; the extension comparison is RISC-V-specific | `kod/kisim-8/carpim_i.s`, `carpim_gc.s`; deterministic | — |
| mini-proje-cat | `cat` without libc (`openat`). | `TARGET-RISCV` | adaptable (TODAY on x86) | `kod/kisim-9/cat.s`; deterministic; yes | R |
| mini-proje-olcum | Measures an indexed vs a pointer-walking sum by instruction count and time. | `TARGET-RISCV` `TIME` | adaptable | `kod/kisim-10/topla_v1.s`, `topla_v2.s`; sum deterministic | I |
| mini-proje-uart-satir | A bare program with a reset vector, hart selection, a stack, that prints a banner to the UART. | `TARGET-RISCV` `BARE` | does not fit | `kod/kisim-11/banner.s`, `boot.s`, `link.ld`; deterministic | S |

## Capstones

### Book 01 Rust — `minicw`: an interpreter for our own language

A tree-walking interpreter for a small language with variables, arithmetic, `if`/`while`, recursive functions and
`print`; a REPL and running from a file. Code: `kod/minicw/` (`src/main.rs` 492 lines, `ornek.cw`). Value type
`Number(f64) | Str | Bool | Null`.

| Part | Tags | Note |
|---|---|---|
| 01-proje-secimi | — | design |
| 02-lexer-parser | `STRING` `HEAP` `LANG-SPECIFIC` | a recursive AST (`Box`, `enum`); adaptable in Erkin with a node pool in a `static` array |
| 03-evaluator | `DICT` `HEAP` `FLOAT` `STRING` | the variable and function table is a `HashMap<String,_>`; numbers are `f64` (can be reduced to integers) |
| 04-test-paketleme | `TEST-TOOL` `LANG-SPECIFIC` | the REPL (reading stdin lines is TODAY), running from a file is TODAY |

Roadmap: the most direct counterpart of the **self-hosting** rehearsal (lexer/parser/evaluator in Erkin);
comparable with Erkin's own meta-VM. Indirect for Thomas (command parsing). Deterministic; the output of `ornek.cw`
becomes the yardstick.

### Book 02 Go — `goping`: a concurrent URL checker

A tool that polls hundreds of URLs concurrently with a worker pool, running as a CLI and as an HTTP service. Code:
`kod/goping/` (`checker/`, `main.go`, tests with `httptest`).

| Part | Tags | Note |
|---|---|---|
| 01-tasarim | — | |
| 02-cekirdek-motor | `THREAD` `NET` `TIME` | worker pool + timeouts + HTTP GET |
| 03-cli-http | `NET` `FORMAT` `STRING` `FILE-DIR` | collects URLs from arguments/a file/stdin, a JSON API |
| 04-test-paketleme | `TEST-TOOL` `NET` `LANG-SPECIFIC` | tests with fake servers, cross compilation |

Roadmap: a networking + concurrency rehearsal for the service layer of the ERP/IRP and for Thomas's remote
repository (push/pull) side. Does not fit today; one of the furthest steps.

### Book 03 Python — `mikrograd`: an automatic differentiation engine and neural network

A computation graph and backpropagation over a scalar `Value`; `Neuron → Layer → MLP`; gradient descent on a small
dataset of 4 examples. Code: `kod/mikrograd/`.

| Part | Tags | Note |
|---|---|---|
| 01-tasarim | — | |
| 02-value-autograd | `FLOAT` `HEAP` `INDIRECT-CALL` `LANG-SPECIFIC` | `math.tanh/exp`, a backpropagation closure per node, operator overloading |
| 03-sinir-agi | `FLOAT` `RANDOM` `HEAP` | weights start random |
| 04-egitim | `FLOAT` `RANDOM` `FORMAT` | loss values are printed as decimals |
| 05-test-paketleme | `TEST-TOOL` `LANG-SPECIFIC` | derivative tests |

Roadmap: the core of the **ANN/SLM** step (automatic differentiation + MLP). The biggest prerequisite is
floating-point numbers; a fixed-point version (Q16.16 etc.) is possible but needs approximate functions for
`tanh`/`exp` (guess). Deterministic with a fixed seed, but floating-point output cannot be compared byte for byte; a
tolerance is needed.

### Book 04 Zig — a CHIP-8 emulator

A CHIP-8 interpreter with fixed memory that decodes 16-bit opcodes bit by bit; draws the 64×32 screen to the
terminal with ANSI escapes and runs its own demo ROM (the digits 0–4). Code: `kod/chip8/src/` (`cpu.zig`,
`ekran.zig`, `rom.zig`, `main.zig`); no decimals in the code.

| Part | Tags | Note |
|---|---|---|
| 01-tasarim | — | |
| 02-cpu-cekirdek | `TODAY` | `struct Cpu { memory[4096], v[16], i, pc, stack }`: exactly Erkin's form |
| 03-opcodelar | `TODAY` `RANDOM` | bit extraction + dispatch; `CXNN` needs a random byte |
| 04-ekran-giris | `TODAY` `FORMAT` | XOR drawing is TODAY; terminal drawing with ANSI strings; keyboard input (guess: a raw `termios`/`ioctl` call for non-blocking reads) |
| 05-zamanlama-test | `TIME` `TEST-TOOL` | 60 Hz timers (guess), a ROM-running test |

Roadmap: the **best-fitting capstone** for Erkin; almost all of it can be written today. The meta-VM/interpreter
experience feeds self-hosting, and the opcode dispatch is a good benchmark load for measuring M6 optimisation. The
demo ROM's screen output is deterministic (if the random opcode is not used) and comparable.

### Book 05 C — a guidance computer

A 2D interceptor simulation that intercepts a moving target with proportional navigation + a PID autopilot; no
dynamic memory, 100 Hz fixed step, terminal visualisation, tested. Code: `kod/gudum/` (`vec2`, `gudum`, `gorsel`,
`test_gudum.c`, Makefile).

| Part | Tags | Note |
|---|---|---|
| 01-tasarim | — | |
| 02-sim-cekirdek | `FLOAT` | 2D vectors, `sqrt` |
| 03-oransal-seyrusefer | `FLOAT` | `atan2`, the derivative of the line-of-sight angle |
| 04-pid-otopilot | `FLOAT` | PID, `fabs`, saturation limit |
| 05-dongu-gorsel-test | `FLOAT` `FORMAT` `TEST-TOOL` | bounded loop, ASCII drawing, tests |

Roadmap: not tied directly to a roadmap item; the cleanest test load for the **floating-point** decision
(`sqrt`/`atan2`/`sin`/`cos`). Its "no dynamic memory, deterministic" spirit suits Erkin very well. Deterministic
(fixed step), but floating-point output is compared with a tolerance.

### Book 06 Ada — `raykilit`: railway interlocking

Interlocking logic that refuses to set conflicting routes at the same time in a four-route station; the safety
property is proven with SPARK/GNATprove. Code: `kod/raykilit/` (no decimals).

| Part | Tags | Note |
|---|---|---|
| 01-tasarim | — | |
| 02-veri-modeli | `TODAY` `LANG-SPECIFIC` | enum routes, a conflict table (a fixed array), records |
| 03-kilitleme-mantigi | `TODAY` | `Rota_Kur/Birak` (set/release route): a loop + table check |
| 04-spark-kaniti | `PROOF` `LANG-SPECIFIC` | preconditions, postconditions, invariants; gnatprove |
| 05-bitirme-rapor | `TODAY` | full scenario output |

Roadmap: the working part **can be written today**; the proof part becomes a concrete target for Erkin's contract
vision (a pre/postcondition contract, perhaps static checking). The scenario output is deterministic and comparable.

### Book 07 Solidity — `kasa`: a lending/borrowing protocol

A simplified DeFi vault (deposit, withdraw, borrow, repay); a deliberate reentrancy hole in v1, an attack PoC,
checks-effects-interactions + ReentrancyGuard in v2, an invariant test with 128 000 calls. Code: `kod/kasa/`.

| Part | Tags | Note |
|---|---|---|
| 01-tasarim | `EVM` | |
| 02-v1-fonksiyonel | `EVM` `DICT` | balances in a `mapping`, `payable` |
| 03-poc-saldiri | `EVM` `INDIRECT-CALL` `LANG-SPECIFIC` | the attacker contract's callback |
| 04-v2-duzeltme | `EVM` `DICT` | |
| 05-invariant-bitirme | `EVM` `TEST-TOOL` `RANDOM` | invariant/fuzz |

Roadmap: the relevant piece of the **L1 blockchain** step (smart contract semantics, the reentrancy lesson). Whether
Erkin will produce an EVM target or its own chain VM is a big decision. Does not fit today.
### Book 08 x86-64 — a bootloader and a tiny kernel

A program that boots from the BIOS MBR in real mode, writes with `int 0x10` and VGA memory, switches to protected
mode with A20/GDT/`cr0`, and loads a second-stage kernel from disk. Code: `kod/cekirdek/` (`boot1.asm`,
`boot_pm.asm`, `boot_serial.asm`, `stage1.asm`, `kernel.asm`, `disk.img`, Makefile).

| Part | Tags | Note |
|---|---|---|
| 01-boot-sureci | `BARE` `TARGET-16BIT` | a 512-byte MBR, the `0x55AA` signature, a flat binary |
| 02-ekrana-yazmak | `BARE` `TARGET-16BIT` | BIOS interrupt, VGA `0xB8000` |
| 03-korumali-mod | `BARE` `TARGET-16BIT` | GDT, A20, far jump; 32-bit code |
| 04-cekirdek-yukleme | `BARE` `TARGET-16BIT` | disk reads with `int 0x13` |
| 05-butunlestirme | `BARE` | boot verification with qemu, serial port output |

Roadmap: not tied directly to an item; it would let Erkin's `@metal` layer earn its real "metal" meaning (flat
binary output, a 16/32-bit encoder). It can be written byte by byte with `raw`, but without help from the compiler
that is pointless. The serial output is deterministic and comparable.

### Book 09 ARM64 — a tiny ARM64 kernel

A shell that boots on the QEMU virt board, has a PL011 UART driver, reads lines and responds to commands. Code:
`kod/cekirdek-arm/` (`cekirdek.s`, `echo.s`, `link.ld`, Makefile).

| Part | Tags | Note |
|---|---|---|
| 01-tasarim | `TARGET-ARM64` `BARE` | |
| 02-uart-surucu | `TARGET-ARM64` `BARE` | MMIO `0x09000000`, the flag register |
| 03-komut-dongusu | `TARGET-ARM64` | `str_esit` (string equality), branching: the logic is TODAY |
| 04-butunlestirme | `TARGET-ARM64` `BARE` | qemu-system-aarch64 |

Roadmap: the natural acceptance test of the **M7 arm64** target (first the user-mode mini projects, then this).

### Book 10 RISC-V — `CW-Çekirdek` (CW kernel)

A shell that boots in machine mode on QEMU virt and answers the commands `selam/yardim/misa/hart/cik`
(hello/help/misa/hart/quit) over an NS16550A UART. Code: `kod/cekirdek-riscv/` (`cekirdek.s`, `link.ld`, Makefile).

| Part | Tags | Note |
|---|---|---|
| 01-tasarim | `TARGET-RISCV` `BARE` | |
| 02-uart-surucusu | `TARGET-RISCV` `BARE` | MMIO `0x10000000` |
| 03-komut-dongusu | `TARGET-RISCV` | `readline`, `strcmp`: the logic is TODAY |
| 04-butunlestirme | `TARGET-RISCV` `BARE` | reading a CSR (`misa`) |

Roadmap: there is no RISC-V target in the roadmap; it could come after M7 arm64 with the same pattern (guess).
Almost the same design as the ARM64 kernel: once one is done, the other becomes cheap.

## Summary

### Projects per tag (117 mini projects)

A project can carry several tags. The numbers were counted by a script from the tag column of the mini project rows
(117) in this document.

| Tag | Projects |
|---|---|
| `TODAY` | 34 (16 only `TODAY`; the others `TODAY` + a small addition) |
| `LANG-SPECIFIC` | 34 |
| `DICT` | 14 |
| `TIME` | 13 |
| `FLOAT` | 12 |
| `HEAP` | 12 |
| `FFI` | 12 |
| `TARGET-ARM64` | 12 |
| `TARGET-RISCV` | 12 |
| `EVM` | 12 |
| `STRING` | 11 |
| `RANDOM` | 8 |
| `TEST-TOOL` | 7 |
| `GENERIC` | 6 |
| `PROOF` | 5 |
| `THREAD` | 5 |
| `FORMAT` | 4 |
| `SIMD` | 3 |
| `INDIRECT-CALL` | 3 |
| `BARE` | 2 |
| `NET` | 1 |
| `FILE-DIR` | 0 |
| `PROCESS` | 0 |
| `TARGET-16BIT` | 0 (only in the x86 capstone) |

Fit distribution: **fits 24**, **adaptable 63**, **does not fit 30**. Projects that need at least one of HEAP,
STRING or DICT: 25.

Note: `FILE-DIR` and `PROCESS` came up in no mini project: every project that handles files makes do with raw
`open/read/write`; walking directories and starting processes are not in the series. Thomas (the VCS) will want both
(walking the directory tree, perhaps opening `$EDITOR`), but that will not come from these books.

### What can be done with `TODAY` (duplicates removed)

Can be written entirely in today's Erkin, and its output can be compared with the reference code. Duplicates of the
same family are on one line; the chosen representative comes first.

1. **Greeting CLI** (argv): C `mini-proje-cli`; the same in Go `selamlama`, Zig `cli`, Ada `cli`.
2. **Two lines + exit code**: x86 `mini-proje-selam` (ARM `selam`, RISC-V `merhaba` with the same output).
3. **`cat` without libc**: x86 `mini-proje-cat` (ARM/RISC-V `cat` the same).
4. **FizzBuzz**: x86 `fizzbuzz` (1–15); the ARM/RISC-V 1–20 versions; RISC-V's "division-free" variant is a separate exercise.
5. **Array sum/copy**: x86 `dizi-topla` (RISC-V `yolculuk`, `indeksleme`, ARM `dizi` do the same job).
6. **Reversing an array in place**: C `ters-cevir`.
7. **popcount + base conversion**: x86 `bit-taban` (RISC-V `bitler`, the binary version).
8. **Flag masks**: C `bayraklar`.
9. **Hand-written `strlen`/`strcpy`/`memcmp`/`memcpy`**: x86 `strlib` (ARM `metin`, RISC-V `strlen-memcpy` + struct records).
10. **A `wc`-like counter**: C `sayac` (Rust `kelime-sayaci` is in the same family, + the longest word).
11. **State machine**: Rust `durum-makinesi` (turnstile); Ada `durum-makinesi` (signal, with preconditions).
12. **Number-line summer (integer)**: Zig `arac` (with the decimal-free versions of Rust `dosya-araci`, Go `arac`, Py `arac`).
13. **Fixed-capacity stack / ring buffer**: C `ring-buffer`, Ada `adt` (stack); C `adt` with a fixed capacity.
14. **Fraction type**: Python `kesir` (functions instead of operator overloading).
15. **Calculator CLI**: Ada `hesap`.
16. **Sorting + binary search with contracts**: Ada `siralama` (contracts as manual checks; `ikili-arama` has the same core).
17. **Overflow-safe `aralik` (range) module + tests**: C `test` (with `uncle test`).
18. **Inventory report (integer cents)**: Go `envanter` (the aligned table and the "450.00" format by hand).
19. **Byte-order dump**: x86 `bayt-duzeni` (the program dumps itself instead of gdb).
20. **Multi-file text library (ASCII)**: Rust `kutuphane`.
21. **Crackme**: x86 `crackme` (the writing part).

On the capstone side, **CHIP-8** (Zig) and the working part of **raykilit** (Ada) can largely be written today; each
has only a small gap (in CHIP-8 randomness/time through a raw call, in raykilit no proof).

### Proposed rough order of steps (a draft; the decision is the main session's)

Each step stands on the previous one; the number in parentheses is an estimate of the projects that step opens up.

0. **Step 0 — today:** the 21 items above. As a shared need, a small **standard helper library** emerges (itoa/atoi,
   `puts`, line reading, string comparison); not a language change, but `use`-able files written in Erkin.
   Acceptance: every project's output is identical to the reference code's.
1. **Step 1 — random + time (library):** wrappers for `getrandom`/`clock_gettime`/`rdtsc`. They open up: every
   number-guessing game (6), the greeting-quote, the x86 versions of the measurement projects (sicak-dongu,
   olcum ×2, performans), all of CHIP-8. Needs no language decision.
2. **Step 2 — heap + dynamic strings + growable lists:** an allocator on top of `mmap`. They open up: C `vektor`,
   Zig `test` (Metin), the full version of C `adt`, minicw's AST. **Language decision:** whether the allocator is in
   the language or in a library, and the freeing rule.
3. **Step 3 — dictionaries:** they open up: every word counter (Py, Zig, Go profil), Rust `log-analiz`, Py
   `hizlandir`, the minicw evaluator, the Solidity logic simulations. Thomas's object store rests on this too.
4. **Step 4 — indirect calls (function pointers):** they open up: Rust `plugin`, Py `pipeline`, table dispatch in
   CHIP-8 (optional), mikrograd's backpropagation. **A language decision.**
5. **Step 5 — floating-point numbers:** they open up: the guidance capstone, mikrograd, Ada
   `birim-donusum`/`sekiller`, the full versions of the statistics projects, C/Zig `hizlandir`. **A big language
   decision** (below).
6. **Step 6 — generics:** they open up: the 6 generic projects. **A big language decision;** the question of whether
   it can be solved with the contract system (a code-generating contract) (guess).
7. **Step 7 — `Pre/Post`/invariants as contracts:** Ada `siralama`, `aorte`, `ikili-arama`, `cift-dogrulama`, the
   raykilit proof. The step closest to Erkin's identity; it could also be taken early.
8. **Step 8 — threads + networking:** 5 concurrency projects, Go `rest`, `goping`. The most expensive step.
9. **Step 9 — targets:** M7 arm64 (11 ARM user-mode projects + the kernel), then RISC-V (11 + the kernel),
   `BARE`/flat binary output, `TARGET-16BIT` (the x86 bootloader) last. SIMD is tied to this step or to M6.
10. **Separate track — FFI and EVM:** the C ABI (12 projects) and the EVM (12 Solidity projects) are independent of
    the other steps; their place in the roadmap (FFI: the ecosystem; EVM: L1 blockchain) is the main session's
    decision.

### Notable big language decisions

- **Floating-point numbers.** 12 mini projects + 2 capstones (guidance, mikrograd) want them; ANN/SLM and SNN cannot
  proceed without them. Options: (a) IEEE `f64` (an SSE2 encoder, a new value type; breaks the principle "the single
  value type is a 64-bit integer"), (b) a fixed-point type by contract (the language core does not change,
  `sqrt/atan2/tanh` in a library), (c) both. With floating point, comparing outputs needs a tolerance; a test format
  is needed for the "never claim it works without measuring" ritual.
- **Heap and the ownership model.** HEAP, STRING or DICT stand in front of 25 projects. The rule for freeing (manual,
  arena, region) is chosen once and affects everything. The series shows all three models, as C (manual), Zig (an
  allocator parameter), Rust (ownership): ready-made material for a comparison.
- **Indirect calls.** It looks small, but it adds a new expression form to the core language (a function whose address
  is taken, an indirect `call`); it interacts with W^X and the diagnostic rules.
- **Generics.** In Erkin the `types` contract is already a code transformer written in Erkin: whether generics can be
  done with a contract (template instantiation) is a separate design question.
- **Threads.** Possible with raw `clone` + `futex` calls, but the memory model, atomics (`lock`-prefixed
  instructions) and stack allocation (dependent on HEAP) come together. The most expensive; in the roadmap it may not
  be needed before the ERP/IRP (guess).
- **16-bit and flat binaries.** Only the x86 capstone wants them. Attractive for letting the `@metal` layer deserve its
  name, but a single project; it means an ELF-less output format and a 16/32-bit encoder.
- **The C ABI (FFI).** Erkin's calling convention (push-based) is not System V. If FFI is wanted, either a second
  calling convention (with an attribute) or a change of the calling convention is needed; it should be thought about
  together with M6 optimisation (arguments in registers) (guess).
- **An EVM target.** 12 projects + 1 capstone. For L1 blockchain, whether Erkin will produce EVM bytecode or define its
  own chain VM is a separate roadmap decision.
- **Contracts/proof.** Ada's `Pre/Post` and SPARK projects are the material that most resembles Erkin's "a language
  that grows through contracts". Beware the name clash: in Erkin "contract" today means a syntax/meaning extension, in
  Ada a pre/postcondition.

## Projects that could not be read or have no code

- **No separate reference code (the code is in the md):** all 12 of Rust's mini projects (only `minicw` exists under
  `kitap-01-rust/kod/`); Solidity `mini-proje-mini-audit` (the contract is in the chapter file, no `kod/` counterpart).
- **Code exists but the project↔file mapping is a guess:** the x86-64, ARM64, RISC-V mini projects. The code is under
  `kod/kisim-N/`, the chapter files do not state the path explicitly; the mapping was derived from the file names. In
  particular RISC-V `strlen-memcpy` (which file inside `kod/kisim-6/`) is unclear.
- **Judgements whose body was not fully read:** Go `json-cli`'s "overdue relative to today" computation, whether the
  amounts in Py `arac` are decimals, the job of the `kisalt` function in Py `test`, CHIP-8's keyboard input and
  timers; marked "guess" in the table.
- No file was unreadable.
