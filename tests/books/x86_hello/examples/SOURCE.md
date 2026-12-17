# x86_hello — source of the examples

Reference: Book 08 (x86-64 assembly), Part 0 mini-project `selam` (hello).
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-0/selam_intel.asm` and `selam_att.s`.
The build outputs are in a scratchpad; the book folder was not touched. The printed texts are reference data from the (Turkish) book.

- `hello.out`, `hello.code` (42):
  ```bash
  nasm -f elf64 selam_intel.asm -o si.o && ld si.o -o selam_intel && ./selam_intel > hello.out; echo $?   # 42
  as selam_att.s -o sa.o && ld sa.o -o selam_att && ./selam_att > att.out; echo $?                          # 42
  cmp hello.out att.out                                                                                    # identical
  ```
  The NASM/Intel and GNU as/AT&T versions gave byte for byte identical stdout and the same exit code; a single example stands for both.
