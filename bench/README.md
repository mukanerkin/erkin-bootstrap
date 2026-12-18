# Erkin benchmark: speed, size and memory against C, C++, assembly, Rust and Zig

## At a glance (2026-12-18, Intel Core i5-3340)

| | Erkin today | Best of the others |
|---|---|---|
| **Size** | **822 bytes** (fib), **1 139 bytes** (sieve) — the smallest file in every row | hand-written asm 4 496 B; C 14 472 B (needs libc); Rust 350 KB; static C++ 1.8 MB |
| **Peak memory** | **264 KiB** (fib), **9 600 KiB** (sieve) — the lowest in every row (tied with asm on fib) | asm 264 / 9 728 KiB; static C 444 / 10 092 KiB; dynamic C 1 476 / 11 272 KiB; Rust 1 828 / 11 516 KiB |
| **Speed, sieve** (loops + memory) | **≈ 2.4× slower** than C | C, C++, asm, Rust all within ±8 % of each other |
| **Speed, fib** (function calls) | **≈ 6.6× slower** than C | C 25 ms, Rust 42 ms, asm 60 ms |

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

Each program has one folder per language: `erkin/`, `c/`, `cpp/`, `asm/`, `rust/`, `zig/`.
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
| Zig | `zig build-exe -O ReleaseFast` and `-O ReleaseSmall`, then `strip` |

The Erkin, C and assembly versions keep the sieve array in zeroed static memory (BSS); C++ and Rust use a
heap vector (`std::vector`, `vec!`), the normal idiom there. All versions print with one `write`
(Erkin, asm) or the language's normal output (`printf`, `std::cout`, `println!`, Zig's writer).

## Latest results

Machine: Intel(R) Core(TM) i5-3340 CPU @ 3.10GHz, Ubuntu 24.04, Linux 7.0. uncle at `0ae6c75` (step 4.5 task 2), `RUNS=5 bash bench/run.sh`.

### sieve: primes below 10 000 000 (memory and loops)

| Language (build) | Size (bytes) | Peak memory (KiB) | Best (ms) | Median (ms) | Median vs C -O2 |
|---|---:|---:|---:|---:|---:|
| Erkin (uncle) | 1139 | 9600 | 405.9 | 466.1 | 2.37x |
| C (gcc -O2) | 14472 | 11272 | 171.9 | 196.9 | 1.00x |
| C (gcc -O2 -static) | 706584 | 10092 | 177.6 | 186.4 | 0.95x |
| C++ (g++ -O2) | 14568 | 12724 | 170.7 | 181.2 | 0.92x |
| C++ (g++ -O2 -static) | 1862288 | 11052 | 175.6 | 186.7 | 0.95x |
| Assembly (nasm + ld) | 4512 | 9728 | 157.2 | 181.9 | 0.92x |
| Rust (rustc -C opt-level=3) | 350648 | 11516 | 178.4 | 182.3 | 0.93x |
| Zig (ReleaseFast) | not installed | - | - | - | - |
| Zig (ReleaseSmall) | not installed | - | - | - | - |

### fib: naive recursive fib(35) (call overhead)

| Language (build) | Size (bytes) | Peak memory (KiB) | Best (ms) | Median (ms) | Median vs C -O2 |
|---|---:|---:|---:|---:|---:|
| Erkin (uncle) | 822 | 264 | 163.2 | 163.9 | 6.64x |
| C (gcc -O2) | 14472 | 1476 | 24.3 | 24.7 | 1.00x |
| C (gcc -O2 -static) | 706584 | 444 | 25.5 | 26.1 | 1.06x |
| C++ (g++ -O2) | 14472 | 3344 | 28.1 | 33.0 | 1.34x |
| C++ (g++ -O2 -static) | 1862288 | 1344 | 23.7 | 25.0 | 1.01x |
| Assembly (nasm + ld) | 4496 | 264 | 57.4 | 59.9 | 2.43x |
| Rust (rustc -C opt-level=3) | 350520 | 1828 | 40.8 | 42.2 | 1.71x |
| Zig (ReleaseFast) | not installed | - | - | - | - |
| Zig (ReleaseSmall) | not installed | - | - | - | - |

Speed numbers move between runs by a few percent (the sieve's Erkin median was 2.15× and 2.8× of C in
earlier runs; fib stays at 6.6–6.9×). Sizes and peak memory are stable from run to run.

Toolchains: gcc/g++ 13.3.0 (Ubuntu 13.3.0-6ubuntu2~24.04.2); NASM 2.16.01; GNU ld 2.42; rustc 1.94.0
(4a4ef493e 2026-03-02); **zig: not installed** on this machine, so its rows are empty. The Zig sources are
in place (written against Zig 0.13's standard library) and `run.sh` measures them where `zig` is on `PATH`.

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
and far below dynamic C (1 476 KiB, which maps glibc and `ld.so`) or Rust (1 828 KiB). On the sieve every
language must hold the 10 MB table; Erkin adds the least on top of it (9 600 KiB in total, asm 9 728,
C 10 092–11 272, Rust 11 516). The optimiser will not change this; dynamic memory programs will depend on the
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
