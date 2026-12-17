# x86_fizzbuzz — source of the examples

The FizzBuzz of three books in one port; `last:` is the upper bound, `method:counter` selects RISC-V's division-free method.

- `x86_15.out`: Book 08, Part 4 —
  `/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-4/fizzbuzz.asm`
  ```bash
  nasm -f elf64 fizzbuzz.asm -o fb.o && ld fb.o -o fizzbuzz && ./fizzbuzz > x86_15.out   # exit 0
  ```
- `arm64_20.out` (`last:20`): Book 09, Part 4 —
  `/projects/books/programlama-dilleri/kitap-09-assembly-arm64/kod/kisim-4/fizzbuzz.s`
  ```bash
  aarch64-linux-gnu-as fizzbuzz.s -o fba.o && aarch64-linux-gnu-ld fba.o -o fb_arm && qemu-aarch64 ./fb_arm > arm64_20.out   # exit 0
  ```
- `riscv_20.out` (`last:20, method:counter`): Book 10, Part 4 (without the M extension, with counters) —
  `/projects/books/programlama-dilleri/kitap-10-assembly-riscv/kod/kisim-4/fizzbuzz.s`
  ```bash
  riscv64-linux-gnu-as fizzbuzz.s -o fbr.o && riscv64-linux-gnu-ld fbr.o -o fb_rv && qemu-riscv64 ./fb_rv > riscv_20.out   # exit 0
  ```
  The ARM64 and RISC-V outputs are byte for byte identical (`cmp`).
