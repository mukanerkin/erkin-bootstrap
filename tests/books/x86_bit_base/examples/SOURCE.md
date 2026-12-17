# x86_bit_base — source of the examples

Three reference routines, selected with `routine:`; the number to convert is `number:` (decimal, `0x…` or `0b…`).
For numbers other than the book's constant, **only the constant line** changed with `sed` in a scratchpad copy of the reference
(`$v` in the commands), then it was built and run.

- `routine:popcount` — Book 08, Part 3: `/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-3/popcount.asm`.
  Stdout is empty, the exit code = the number of 1 bits (64-bit `rbx`).
  ```bash
  sed "s/mov rbx, 0b10110101/mov rbx, $v/" popcount.asm > pc.asm
  nasm -f elf64 pc.asm -o pc.o && ld pc.o -o pc && ./pc; echo $?
  ```
  `popcount_b5.out` (`0b10110101`, the book's; 5), `popcount_ff.out` (`0xFF`; 8), `popcount_0.out` (`0x0`; 0),
  `popcount_32.out` (`0xFFFFFFFF`; 32) — three of them the book's 🟢 extension — and `popcount_64.out` (`0xFFFFFFFFFFFFFFFF`; 64).
- `routine:tohex` — Book 08, Part 3: `.../kod/kisim-3/tohex.asm`. Writes the 32-bit `eax` as `0x` + 8 uppercase hex digits.
  ```bash
  sed "s/mov eax, 0xDEADBEEF/mov eax, $v/" tohex.asm > th.asm
  nasm -f elf64 th.asm -o th.o && ld th.o -o th && ./th > tohex.out   # exit 0
  ```
  `tohex_deadbeef.out` (`0xDEADBEEF`, the book's), `tohex_abcd.out` (`0x0000ABCD`; leading zeros).
- `routine:bits` — Book 10, Part 3: `/projects/books/programlama-dilleri/kitap-10-assembly-riscv/kod/kisim-3/bitler.s`.
  The 8-digit binary form of a byte + `\n`; the exit code = the number of 1 bits in that byte.
  ```bash
  sed "s/li   t0, 0xAB /li   t0, $v /" bitler.s > bit.s
  riscv64-linux-gnu-as bit.s -o b.o && riscv64-linux-gnu-ld b.o -o bit && qemu-riscv64 ./bit > bitler.out; echo $?
  ```
  `riscv_bits_ab.out` (`0xAB`, the book's; `10101011`, 5), `riscv_bits_5.out` (`0x5`; `00000101`, 2).
