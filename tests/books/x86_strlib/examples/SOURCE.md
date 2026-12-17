# x86_strlib — source of the examples

Reference: Book 08, Part 6 mini-project `strlib`:
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-6/strlib.asm` (a hand-written `strlen`, `strcpy`,
`memcmp`; the test driver makes `strlen(source)` the exit code). The book's `memcpy` comes from Book 09's `metinisle.s`.
(`kaynak`, `hedef`, `esit1`, `esit2` below are the data labels of the Turkish reference; in the port they are the arguments
`source`, `dest`, `equal1`, `equal2`. The strings "Merhaba, dunya!" and "ARM64 metin isleme" are reference data.)

- `basic.out` (15): `nasm -f elf64 -g -F dwarf strlib.asm -o sl.o && ld sl.o -o strlib && ./strlib; echo $?` → stdout empty, 15.
- `empty.out` (0, `source:`) and `single.out` (1, `source:X`): the book's 🟢 extension. In the scratchpad copy only the
  `kaynak:` line changed: `sed 's/kaynak: db "Merhaba, dunya!", 0/kaynak: db 0/'` (and `db "X", 0`); exit codes 0 and 1.
- the `show` examples: the book's "verify the other two in gdb" step. With the `show` argument the port writes `dest` (the strcpy
  result) and the `memcmp` result (`r15`) line by line. The expected output was taken from the reference's gdb, stopping at the last
  `mov rax, 60` line (strlib.asm:26):
  ```bash
  gdb -q -batch -ex 'break strlib.asm:26' -ex run -ex 'printf "%s\n", (char*)&hedef' -ex 'printf "%d\n", $r15' ./strlib | tail -2
  ```
  - `show.out` (15): the book's program → `Merhaba, dunya!`, `-1`.
  - `show_single.out` (1, `show, source:X`): a copy with `kaynak: db "X", 0` → `X`, `-1`.
  - `show_equal.out` (15, `show, equal2:abc`): `sed 's/esit2:  db "abd", 0/esit2:  db "abc", 0/'` → `0`.
  - `show_sign.out` (15, `show, equal1:abA, equal2:abç`): a copy with `esit1: db "abA", 0`, `esit2: db "abç", 0` →
    `126`. `'A'` (0x41) − the byte 0xC3 becomes 0x7E with `sub al, bl` in 8 bits, and `movsx` makes it +126 (a 32-bit difference would be −130).
- `arm64_text.out` (0, `text`): Book 09, Part 6 —
  `/projects/books/programlama-dilleri/kitap-09-assembly-arm64/kod/kisim-6/metinisle.s` (strlen + memcpy, writes the copy)
  ```bash
  aarch64-linux-gnu-as metinisle.s -o m.o && aarch64-linux-gnu-ld m.o -o metin && qemu-aarch64 ./metin > arm64_text.out   # exit 0
  ```
