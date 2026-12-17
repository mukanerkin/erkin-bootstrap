# x86_array_sum — source of the examples

In all of these examples stdout is empty. The result is in the exit code (the low 8 bits of the sum or of the element read).
The unnamed arguments give the array; with no arguments the book's `dd 10, 20, 30, 40, 50` is used.

- `x86.out` (150): Book 08, Part 2 — `/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-2/topla.asm`
  ```bash
  nasm -f elf64 topla.asm -o t.o && ld t.o -o topla && ./topla; echo $?   # 150
  ```
- `x86_seven.out` (24): the book's 🟢 extension ("add two more elements to the array"). In the scratchpad copy of `topla.asm`
  only the data line changed:
  ```bash
  sed 's/dd 10, 20, 30, 40, 50/dd 10, 20, 30, 40, 50, 60, 70/' topla.asm > topla7.asm
  nasm -f elf64 topla7.asm -o t7.o && ld t7.o -o topla7 && ./topla7; echo $?   # 24 (= 280 mod 256)
  ```
- `riscv_index.out` (165): Book 10, Part 2 — `/projects/books/programlama-dilleri/kitap-10-assembly-riscv/kod/kisim-2/indeksleme.s`
  ```bash
  riscv64-linux-gnu-as indeksleme.s -o ix.o && riscv64-linux-gnu-ld ix.o -o indeks && qemu-riscv64 ./indeks; echo $?   # 165
  ```
- `riscv_walk.out` (150, `method:pointer`): Book 10, Part 1 — `/projects/books/programlama-dilleri/kitap-10-assembly-riscv/kod/kisim-1/yolculuk.s`
  (advancing a pointer instead of an index)
  ```bash
  riscv64-linux-gnu-as yolculuk.s -o y.o && riscv64-linux-gnu-ld y.o -o yolculuk && qemu-riscv64 ./yolculuk; echo $?   # 150
  ```
- `arm64_copy.out` (144, `op:copy`): Book 09, Part 2 — `/projects/books/programlama-dilleri/kitap-09-assembly-arm64/kod/kisim-2/kopya.s`
  (copies 4 `quad`s, reads `dest[3]` back and makes it the exit code: 400 mod 256)
  ```bash
  aarch64-linux-gnu-as kopya.s -o k.o && aarch64-linux-gnu-ld k.o -o kopya && qemu-aarch64 ./kopya; echo $?   # 144
  ```
