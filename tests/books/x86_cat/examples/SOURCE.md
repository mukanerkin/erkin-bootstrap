# x86_cat — source of the examples

Reference: Book 08, Part 9 mini-project `cat`:
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-9/mycat.asm`.

```bash
nasm -f elf64 mycat.asm -o mycat.o && ld mycat.o -o mycat
```

The input files are in the project's `data/` directory (the book's `deneme.txt` with the same two lines; the others were
produced for this port: `empty.txt` is empty, `no_newline.txt` is a single line with no line end, `large.txt` is 300 lines / 11700 bytes — the read
loop turns three rounds with a 4096-byte buffer). Every example was produced from the project root with this command:

| Example | Command | Exit |
|---|---|---|
| `sample.out` | `./mycat data/sample.txt` | 0 |
| `empty.out` | `./mycat data/empty.txt` | 0 |
| `no_newline.out` | `./mycat data/no_newline.txt` | 0 |
| `large.out` | `./mycat data/large.txt` | 0 |
| `no_args.out` | `./mycat` (no arguments; `.hata_arg`) | 1 |
| `missing.out` | `./mycat data/missing.txt` (`open` is negative; `.hata_ac`) | 2 |
| `directory.out` | `./mycat data` (`open` succeeds, `read` returns `-EISDIR`: `jle .kapat`) | 0 |
| `extra_arg.out` | `./mycat data/sample.txt data/empty.txt` (only `argv[1]` is read) | 0 |

The book text (`kisim-9-sistem/mini-proje-cat.md`, "Çalıştır" ("Run")) gives the same `deneme` and `argsiz` results.
