# x86_byte_order — source of the examples

Reference: Book 08, Part 1 mini-project `bayt-duzeni` (byte-order):
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-1/bayt.asm`. The reference program writes nothing
(exit 0); the bytes are looked at with `objdump -s -j .data`. The port writes the same values in the same order into a buffer
(`store32`/`store64`; the machine applies little-endianness) and dumps the buffer itself in objdump's `-s` format.

The expected output is the reference's objdump dump; the only difference is the address column: instead of the `0x402000` `ld` chose, an offset
from the start of the section is written (the address would differ between the two targets). The conversion is mechanical:

```bash
nasm -f elf64 bayt.asm -o bayt.o && ld bayt.o -o bayt
LC_ALL=C objdump -s -j .data bayt | sed -n '/^Contents/,$p' | sed 's/^ 402/ 000/' > basic.out
```

- `basic.out`: the book's program (the same bytes as the dump in the book text).
- `little_ff.out` (`small:0x000000FF`): the book's 🟢 extension; in the copy `sed 's/kucuk:   dd 0xDEADBEEF/kucuk:   dd 0x000000FF/'`.
- `text_abcd.out` (`text:ABCD`): the book's 🔴 extension; in the copy `sed 's/metin:   db "AB", 0/metin:   db "ABCD", 0/'`.
- `text_long.out` (`text:Erkin bayt duzeni`): a dump that overflows to three lines; in the copy `metin:   db "Erkin bayt duzeni", 0`.
  (`kucuk` and `metin` are the data labels of the Turkish reference; the Turkish input text is reference data.)
