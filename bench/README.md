# Erkin benchmark: speed and size against C, C++, assembly, Rust and Zig

## At a glance (2026-12-18, Intel Core i5-3340)

| | Erkin today | Best of the others |
|---|---|---|
| **Size** | **4 096 bytes** — the smallest file in every row | hand-written asm 4 496 B; C 14 472 B (needs libc); Rust 350 KB; static C++ 1.8 MB |
| **Speed, sieve** (loops + memory) | **≈ 3× slower** than C | C, C++, asm, Rust all within ±10 % of each other |
| **Speed, fib** (function calls) | **≈ 7× slower** than C | C 23 ms, Rust 37 ms, asm 53 ms |

Erkin already produces the smallest binaries, with no libc and no linker. It is slower because `uncle`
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
- **"Median vs C -O2"**: the median divided by the median of `gcc -O2`; below 1.00× is faster than C.

### Build commands (normal optimised release builds)

| Column | Command |
|---|---|
| Erkin | `uncle compile <project> to:bench/out/<p> as:erkin` — `config.erkin`: `layer = sys`, `target = x86_64-linux-elf`, `contracts = [types, while]` |
| C | `gcc -O2` (dynamic, against glibc) and `gcc -O2 -static`, then `strip` |
| C++ | `g++ -O2` (dynamic) and `g++ -O2 -static`, then `strip` |
| Assembly | `nasm -f elf64` + `ld`, then `strip`; raw Linux syscalls, no libc (the same model as Erkin) |
| Rust | `rustc --edition 2021 -C opt-level=3`, then `strip` |
| Zig | `zig build-exe -O ReleaseFast` and `-O ReleaseSmall`, then `strip` |

The Erkin, C and assembly versions keep the sieve array in zeroed static memory (BSS); C++ and Rust use a
heap vector (`std::vector`, `vec!`), the normal idiom there. All versions print with one `write`
(Erkin, asm) or the language's normal output (`printf`, `std::cout`, `println!`, Zig's writer).

## Latest results

Machine: Intel(R) Core(TM) i5-3340 CPU @ 3.10GHz, Ubuntu 24.04, Linux 7.0. uncle at `fe65ab7`.

### sieve: primes below 10 000 000 (memory and loops)

| Language (build) | Size (bytes) | Best (ms) | Median (ms) | Median vs C -O2 |
|---|---:|---:|---:|---:|
| Erkin (uncle) | 4096 | 306.1 | 313.0 | 2.76x |
| C (gcc -O2) | 14472 | 107.2 | 113.4 | 1.00x |
| C (gcc -O2 -static) | 706584 | 99.2 | 101.6 | 0.90x |
| C++ (g++ -O2) | 14568 | 103.9 | 112.4 | 0.99x |
| C++ (g++ -O2 -static) | 1862288 | 103.3 | 108.7 | 0.96x |
| Assembly (nasm + ld) | 4512 | 115.6 | 118.1 | 1.04x |
| Rust (rustc -C opt-level=3) | 350648 | 106.2 | 108.6 | 0.96x |
| Zig (ReleaseFast) | not installed | - | - | - |
| Zig (ReleaseSmall) | not installed | - | - | - |

### fib: naive recursive fib(35) (call overhead)

| Language (build) | Size (bytes) | Best (ms) | Median (ms) | Median vs C -O2 |
|---|---:|---:|---:|---:|
| Erkin (uncle) | 4096 | 157.1 | 159.4 | 6.93x |
| C (gcc -O2) | 14472 | 22.8 | 23.0 | 1.00x |
| C (gcc -O2 -static) | 706584 | 22.7 | 22.8 | 0.99x |
| C++ (g++ -O2) | 14472 | 22.6 | 22.9 | 1.00x |
| C++ (g++ -O2 -static) | 1862288 | 22.1 | 22.3 | 0.97x |
| Assembly (nasm + ld) | 4496 | 52.3 | 53.0 | 2.30x |
| Rust (rustc -C opt-level=3) | 350520 | 36.4 | 36.5 | 1.59x |
| Zig (ReleaseFast) | not installed | - | - | - |
| Zig (ReleaseSmall) | not installed | - | - | - |

A second run on the same machine gave Erkin 3.2× on the sieve and 7–9× on fib (best 169 ms, median
213 ms); the others moved by a few percent.

Toolchains: gcc/g++ 13.3.0 (Ubuntu 13.3.0-6ubuntu2~24.04.2); NASM 2.16.01; GNU ld 2.42; rustc 1.94.0
(4a4ef493e 2026-03-02); **zig: not installed** on this machine, so its rows are empty. The Zig sources are
in place (written against Zig 0.13's standard library) and `run.sh` measures them where `zig` is on `PATH`.

## Reading the results

**Size — Erkin wins.** `uncle` writes the ELF file itself: a header, the code and nothing else, with no libc,
no dynamic loader and no section headers. The 4 096 bytes are mostly padding: the part that is loaded
(ELF header plus code) is 934 bytes for `fib` and 1 195 bytes for the sieve (`readelf -l`), and the file is
padded up to one 4 096-byte page.
Hand-written assembly linked with `ld` is slightly larger (ELF sections and page alignment). Dynamic C and
C++ are about 14 KB but need the system's libc (≈2 MB) at run time; their static builds are 0.7–1.8 MB.
Rust carries its standard library (350 KB).

**Speed — Erkin is 3× (loops) to 7× (calls) slower, as expected without an optimiser.** `uncle` translates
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
