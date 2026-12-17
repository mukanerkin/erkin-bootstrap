# c_counter — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-05-c/kod/sayac/sayac.c` (Part 5). Build:
`gcc -std=c2x -Wall -Wextra -Werror sayac.c -o sayac`. Every example was produced with `./sayac < <name>.in`.

- `text.out`: text with Turkish letters, an empty line and tabs (character = byte, `ü` is two bytes).
- `empty.out`: empty input.
- `no_newline.out`: a single line with no line end (`fgets` counts that as a line too).
- `long.out`: a 355-byte line + a short line. `fgets(line, 256, …)` splits a long line into pieces of 255:
  every piece is counted as a separate "line", and the word on the boundary is counted twice (3 lines, 53 words). The port carries this behavior.
- `nul.out`: a NUL byte in the first line; `process_line` stops at the NUL, so the rest of the line is not counted.
- `spaces.out`: the six characters of `isspace` (`\t \n \v \f \r` and space).
