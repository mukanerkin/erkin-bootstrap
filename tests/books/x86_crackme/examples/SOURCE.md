# x86_crackme — source of the examples

Reference: Book 08, Part 11 mini-project `crackme` (the writing part; the analysis is a gdb/objdump lesson and is not ported):
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-11/crackme.c`.

```bash
gcc -O0 -g -no-pie crackme.c -o crackme
./crackme < <name>.in > <name>.out; echo $?
```

Every `<name>.out` was produced with the `.in` of the same name; the exit code is 0 except for `empty`.
The prompt, the replies and the password are reference data from the (Turkish) book and are kept verbatim.

| Example | Input | Note |
|---|---|---|
| `correct.out` | `Sim_Sala_Bim\n` | the book's correct password |
| `wrong.out` | `deneme\n` | the book's wrong attempt |
| `empty.out` | empty stdin | `fgets` NULL → `return 1` (exit 1); `Parola: ` is still written |
| `empty_line.out` | `\n` | the empty string |
| `no_newline.out` | `Sim_Sala_Bim` (no line end) | correct |
| `extra.out` | `Sim_Sala_Bim\nfazla satir\n` | only the first line |
| `extended.out` | `Sim_Sala_Bimx\n` | a prefix match is not enough |
| `long.out` | 100 × `A` + `\n` | `fgets` takes 63 bytes |
| `truncated.out` | 63 × `B` + `Sim_Sala_Bim\n` | the password after the 64th byte: not read |
| `nul.out` | `Sim_Sala_Bim\0zz\n` | `strcmp` stops at the NUL: correct |
| `crlf.out` | `Sim_Sala_Bim\r\n` | only `\n` is dropped: wrong |
