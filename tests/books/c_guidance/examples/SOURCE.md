# c_guidance — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-05-c/kod/gudum/` (C book, Part 5 mini-project `gudum`).

- `run.out` (exit 0, so no `.code`): the original built and run with its own Makefile in a scratch directory
  (the book folder was not touched):
  ```bash
  cp /projects/books/programlama-dilleri/kitap-05-c/kod/gudum/* /scratch/gudum/ && cd /scratch/gudum
  make gudum        # gcc -std=c2x -Wall -Wextra -Werror -O2 vec2.c gudum.c gorsel.c main.c -lm -o gudum
  ./gudum > run.out; echo $?   # 0
  ```
  The texts ("ates-unut gudum simulasyonu", "HEDEF VURULDU", …) are reference data from the (Turkish) book.

Deviation: none in stdout (the CSV is also byte-identical to the original's when checked by hand with `cmp`). The program also writes `yorunge.csv` (the book does the same); the port writes the same
file with `open`/`write` system calls into the project directory of the temporary copy, and the test compares stdout only.
