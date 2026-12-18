# Erkin benchmark: speed, size and memory against C, C++, assembly, Rust, Zig and Go

## At a glance (2026-12-18, Intel Core i5-3340)

| | Erkin today | Best of the others |
|---|---|---|
| **Size** | **822 bytes** (fib), **1 139 bytes** (sieve) — the smallest file in every row | hand-written asm 4 496 B; C 14 472 B (needs libc); Zig 146–496 KB; Rust 350 KB; Go 1.5 MB; static C++ 1.8 MB |
| **Peak memory** | **264 KiB** (fib), **9 728 KiB** (sieve) — the lowest in every row (tied with asm) | Zig 384 / 10 240 KiB; static C 452 / 10 228 KiB; dynamic C 1 416 / 11 268 KiB; Go 1 860 / 11 652 KiB; Rust 1 876 / 11 736 KiB |
| **Speed, sieve** (loops + memory) | **≈ 2.4–3.2× slower** than C | C, C++, Rust, Zig, Go within ±13 % of each other |
| **Speed, fib** (function calls) | **≈ 6× slower** than C | C 28 ms, Rust 42 ms, Zig 44 ms, asm 53 ms, Go 59 ms |

Erkin already produces the smallest binaries and uses the least memory, with no libc and no linker. It is slower because `uncle`
has **no optimiser yet** (see *Reading the results*): the gap is the expected cost of a straight
stack-style translation, and it is the target for future optimisation work.

## What is measured

Two small integer programs, written the same way in every language. Each prints only its result, and
`run.sh` refuses to measure if any binary prints something different.

| Program | What it does | What it stresses | Expected output |
|---|---|---|---|
| `sieve/` | Sieve of Eratosthenes, one byte per number, counts the primes below 10 000 000 | tight loops, memory writes | `664579` |
| `fib/` | naive recursive `fib(35)` | function-call overhead | `9227465` |

Each program has one folder per language: `erkin/`, `c/`, `cpp/`, `asm/`, `rust/`, `zig/`, `go/`.
Only integers are used, because floats (`f64`) are not merged into Erkin yet.

## How to run

```bash
bash bench/run.sh
```

From a clean checkout, it builds `uncle` (`cargo build --release`), builds every program, checks the
outputs, measures, and prints the tables below. Binaries go to `bench/out/` (ignored by git).
`RUNS=9 bash bench/run.sh` changes the number of timed runs. A toolchain that is not installed is shown
as *not installed*; the script never installs anything.

## Method

- **Time:** wall clock of the whole process (start-up included), measured with bash's `$EPOCHREALTIME`.
  One warm-up run, then 5 timed runs; the tables show the **best** and the **median**.
  The machine was otherwise idle; the numbers move by a few percent from run to run (more for `fib`).
- **Size:** bytes of the final file after `strip` (Erkin output has no symbols to strip).
- **Peak memory:** maximum resident set size (`/usr/bin/time -f %M`, GNU time, KiB), the smallest of 3 runs.
  The sieve needs its 10 000 000-byte table (≈ 9 766 KiB) in every language, so that row shows how little
  each runtime adds on top of the data; `fib` uses almost no data, so it shows the runtime alone. Linux
  counts resident pages in batches, so the figure can be up to a few hundred KiB off (that is why Erkin's
  and asm's sieve rows read slightly below the table size); differences of 1 MB and more are real.
- **"Median vs C -O2"**: the median divided by the median of `gcc -O2`; below 1.00× is faster than C.

### Build commands (normal optimised release builds)

| Column | Command |
|---|---|
| Erkin | `uncle compile <project> to:bench/out/<p> as:erkin` — `config.erkin`: `layer = metal`, `target = x86_64-linux-elf`, `contracts = []` (the core features need no entry) |
| C | `gcc -O2` (dynamic, against glibc) and `gcc -O2 -static`, then `strip` |
| C++ | `g++ -O2` (dynamic) and `g++ -O2 -static`, then `strip` |
| Assembly | `nasm -f elf64` + `ld`, then `strip`; raw Linux syscalls, no libc (the same model as Erkin) |
| Rust | `rustc --edition 2021 -C opt-level=3`, then `strip` |
| Zig | `zig build-exe -O ReleaseFast` and `-O ReleaseSmall`, then `strip` (Zig 0.16: output through `std.process.Init`'s `Io`) |
| Go | `go build -ldflags="-s -w"` (symbols stripped; Go links its runtime statically) |

The Erkin, C and assembly versions keep the sieve array in zeroed static memory (BSS); C++ and Rust use a
heap vector (`std::vector`, `vec!`), the normal idiom there. All versions print with one `write`
(Erkin, asm) or the language's normal output (`printf`, `std::cout`, `println!`, Zig's writer, `fmt.Println`).

## Latest results

Machine: Intel(R) Core(TM) i5-3340 CPU @ 3.10GHz, Ubuntu 24.04, Linux 7.0. uncle at `6ddf8c7`, `RUNS=5 bash bench/run.sh`.

### sieve: primes below 10 000 000 (memory and loops)

| Language (build) | Size (bytes) | Peak memory (KiB) | Best (ms) | Median (ms) | Median vs C -O2 |
|---|---:|---:|---:|---:|---:|
| Erkin (uncle) | 1139 | 9728 | 297.7 | 304.2 | 3.20x |
| C (gcc -O2) | 14472 | 11268 | 93.4 | 95.0 | 1.00x |
| C (gcc -O2 -static) | 706584 | 10228 | 99.8 | 103.9 | 1.09x |
| C++ (g++ -O2) | 14568 | 12844 | 100.6 | 102.2 | 1.08x |
| C++ (g++ -O2 -static) | 1862288 | 11196 | 97.3 | 100.0 | 1.05x |
| Assembly (nasm + ld) | 4512 | 9728 | 100.8 | 123.3 | 1.30x |
| Rust (rustc -C opt-level=3) | 350648 | 11736 | 98.4 | 101.3 | 1.07x |
| Zig (ReleaseFast) | 495720 | 10260 | 96.8 | 100.5 | 1.06x |
| Zig (ReleaseSmall) | 146232 | 10240 | 110.1 | 114.1 | 1.20x |
| Go (go build, stripped) | 1515680 | 11652 | 103.8 | 107.1 | 1.13x |

### fib: naive recursive fib(35) (call overhead)

| Language (build) | Size (bytes) | Peak memory (KiB) | Best (ms) | Median (ms) | Median vs C -O2 |
|---|---:|---:|---:|---:|---:|
| Erkin (uncle) | 822 | 264 | 155.8 | 162.7 | 5.79x |
| C (gcc -O2) | 14472 | 1416 | 24.3 | 28.1 | 1.00x |
| C (gcc -O2 -static) | 706584 | 452 | 24.8 | 28.6 | 1.02x |
| C++ (g++ -O2) | 14472 | 3384 | 24.6 | 28.2 | 1.00x |
| C++ (g++ -O2 -static) | 1862288 | 1580 | 23.8 | 27.1 | 0.96x |
| Assembly (nasm + ld) | 4496 | 264 | 52.3 | 52.7 | 1.88x |
| Rust (rustc -C opt-level=3) | 350520 | 1876 | 36.2 | 42.4 | 1.51x |
| Zig (ReleaseFast) | 495768 | 520 | 37.7 | 43.6 | 1.55x |
| Zig (ReleaseSmall) | 146272 | 384 | 50.0 | 56.8 | 2.02x |
| Go (go build, stripped) | 1515680 | 1860 | 58.6 | 59.0 | 2.10x |

The machine's clock speed varies between runs (this run's C sieve took 95 ms, the previous one 197 ms), so
compare ratios within one run, not milliseconds across runs. Erkin's sieve ratio has read 2.15×–3.2× of C
across runs; fib stays at 5.8–6.9×. Sizes and peak memory are stable.

Toolchains: gcc/g++ 13.3.0 (Ubuntu 13.3.0-6ubuntu2~24.04.2); NASM 2.16.01; GNU ld 2.42; rustc 1.94.0
(4a4ef493e 2026-03-02); zig 0.16.0; go 1.27.5. Zig's files are large for two lines of output because the
0.16 `std.process.Init` entry sets up an allocator and the `Io` implementation; Go always links its runtime
and garbage collector.

## Unoptimised builds (`MODE=O0`)

`uncle` has no optimiser yet, so the fair second comparison is every compiler with optimisation off:
`gcc -O0`, `g++ -O0`, `rustc -C opt-level=0`, `zig build-exe -O Debug`, `go build -gcflags=all=-N -l`.
Erkin and assembly are built exactly as above. Same machine, uncle at `0c6088c`,
`MODE=O0 RUNS=5 bash bench/run.sh`.

### sieve, unoptimised

| Language (build) | Size (bytes) | Peak memory (KiB) | Best (ms) | Median (ms) | Median vs C -O0 |
|---|---:|---:|---:|---:|---:|
| Erkin (uncle) | 1139 | 9600 | 404.3 | 559.5 | 2.06x |
| C (gcc -O0) | 14472 | 11124 | 250.0 | 271.7 | 1.00x |
| C++ (g++ -O0) | 14568 | 12788 | 305.4 | 330.9 | 1.22x |
| Assembly (nasm + ld) | 4512 | 9600 | 191.5 | 225.8 | 0.83x |
| Rust (rustc -C opt-level=0) | 355520 | 11440 | 535.6 | 569.2 | 2.09x |
| Zig (Debug) | 2678576 | 13480 | 369.7 | 442.2 | 1.63x |
| Go (go build -gcflags=all=-N -l) | 1560736 | 11692 | 311.6 | 412.0 | 1.52x |

### fib, unoptimised

| Language (build) | Size (bytes) | Peak memory (KiB) | Best (ms) | Median (ms) | Median vs C -O0 |
|---|---:|---:|---:|---:|---:|
| Erkin (uncle) | 822 | 264 | 175.7 | 183.6 | 1.61x |
| C (gcc -O0) | 14472 | 1408 | 113.3 | 114.1 | 1.00x |
| C++ (g++ -O0) | 14472 | 3220 | 93.0 | 94.5 | 0.83x |
| Assembly (nasm + ld) | 4496 | 264 | 56.9 | 61.6 | 0.54x |
| Rust (rustc -C opt-level=0) | 351536 | 1812 | 122.6 | 133.1 | 1.17x |
| Zig (Debug) | 2674448 | 4136 | 168.6 | 172.3 | 1.51x |
| Go (go build -gcflags=all=-N -l) | 1560736 | 1872 | 92.2 | 95.2 | 0.83x |

Without optimisation the gap shrinks from 3–6× to 1.6–2×: Erkin's fib is as fast as Zig Debug, its sieve
as fast as Rust's debug build (by best time it is ahead of Rust and level with Zig). C, C++ and Go at `-O0`
are still faster because even their unoptimised code keeps values in registers within an expression and
compares with flags directly, which `uncle`'s stack translation does not (see below). Rust's and Zig's
debug builds also check array bounds and overflow, which Erkin's native code does not — Erkin does its
checking in the `vm` target instead. Size and memory stay Erkin's in both modes: Zig Debug is 2.6 MB and
needs 13 MB for the sieve. This run had more timing noise than the optimised one (Erkin's sieve best 404 ms
against a median of 560 ms).

## Reading the results

**Size — Erkin wins.** `uncle` writes the ELF file itself: a header, one program header per segment, the
code and the data, packed back to back, with no libc, no dynamic loader and no section headers. Earlier the
file was padded with zeros to a 4 096-byte page; the loader only needs `p_offset ≡ p_vaddr (mod 0x1000)`, so
each segment now sits directly after the previous one in the file and gets its own page in memory (W^X is
kept). The files are now exactly the loaded content: 822 bytes for `fib` and 1 139 bytes for the sieve.
Hand-written assembly linked with `ld` is slightly larger (ELF sections and page alignment). Dynamic C and
C++ are about 14 KB but need the system's libc (≈2 MB) at run time; their static builds are 0.7–1.8 MB.
Rust carries its standard library (350 KB).

**Memory — Erkin uses the least.** An Erkin program is only its code, its data and a small stack: no
libc, no dynamic loader, no runtime start-up. On `fib` it needs 264 KiB, the same as hand-written assembly
and far below dynamic C (1 416 KiB, which maps glibc and `ld.so`), Rust (1 876 KiB) or Go (1 860 KiB,
its runtime and garbage collector). On the sieve every
language must hold the 10 MB table; Erkin adds the least on top of it (9 728 KiB in total, the same as asm;
C 10 228–11 268, Zig 10 240, Go 11 652, Rust 11 736). The optimiser will not change this; dynamic memory programs will depend on the
chosen memory model contract.

**Speed — Erkin is 2–3× (loops) to 7× (calls) slower, as expected without an optimiser.** `uncle` translates
each expression straight to stack-machine code. Looking at the generated `fib` (`objdump -D -b binary
-m i386:x86-64 bench/out/fib/erkin`):

- every intermediate value goes through the stack (`push rax` … `pop rcx` / `pop rax`), even when the
  next instruction uses it straight away;
- every variable and parameter lives in memory (`[rbp+16]`) and is reloaded at each use, never kept in
  a register;
- constants are loaded with a 10-byte `movabs` and pushed, where C uses `cmp rdi, 1` directly;
- arguments are passed on the stack and the caller cleans up with `add rsp, 8` after each call;
- a comparison builds a 0/1 value (`setb`, `movzx`, `push`, `pop`, `test`) before the branch, instead of
  branching on the flags.

The sieve suffers less (3×) because much of its time is spent waiting for memory, which costs every
language the same. `fib` is pure call overhead, so every extra instruction per call shows (7×).

**Why C beats hand-written assembly on fib.** gcc rewrote `fib`: only one of the two recursive calls is
still a call, the other became a loop (`objdump -d bench/out/fib/c` shows a single self-call). The
assembly version keeps the plain two-call recursion of the source. This is the kind of transformation an
optimiser brings; it is not something Erkin should copy by hand in the benchmark.

**What would close the gap.** The first steps are standard and do not change the language: keep values in
registers instead of push/pop pairs, fold `push rax; pop rax` and similar pairs away, use short immediate
forms, branch on flags directly, and pass the first arguments in registers. Any such change should be
judged by re-running this benchmark (speed **and** size), as the project rules require.
