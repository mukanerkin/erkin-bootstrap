# zig_chip8 — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-04-zig/kod/chip8/` (book 4, the Part 11 capstone).
Zig is not installed; the reference folder holds a previously built `zig-out/bin/chip8` binary.

- `demo.out`: the 64×32 display of the demo ROM (`src/rom.zig`) after running 200 steps; every pixel is
  two characters (`##` lit, two spaces unlit), and `\n` at the end of every row: 32 rows × 129 bytes = 4128 bytes.
  Taken from the reference binary's output:

  ```bash
  /projects/books/programlama-dilleri/kitap-04-zig/kod/chip8/zig-out/bin/chip8 > demo.out
  sha256sum demo.out   # 0878b4b723e864f4dba3f9177222525465e3a9989d5869d96c5b5a64e09da641
  ```

  The "Çıktı:" ("Output:") block in the README (and the same block in `kisim-11-capstone/05-zamanlama-test.md`) is lines
  3–7 of this output, with trailing spaces trimmed (the README does not show empty lines and trailing
  spaces). Verification, by extracting the README block and comparing:

  ```bash
  R=/projects/books/programlama-dilleri/kitap-04-zig/kod/chip8
  awk '/^Çıktı:/{f=1;next} f&&/^```$/{if(i){exit}else{i=1;next}} i{print}' $R/README.md > readme_block.txt
  sed -n 3,7p demo.out | sed 's/ *$//' | cmp - readme_block.txt && echo README_SAME
  ```

  A hand check: the digits start at `y = 2` (row 3), at the pixels `x = 2, 8, 14, 20, 26`
  (character columns 4, 16, 28, 40, 52); every digit is the upper 4 bits of the 5 bytes in the font table
  (`0`: F0 90 90 90 F0 → `########`, `##    ##` …). The sprites do not overlap, so XOR drawing gives the same result as
  plain drawing.
