# py_micrograd — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-03-python/kod/mikrograd/` (Python book, Part 3 mini-project
`mikrograd`, training script `egit.py`, `random.seed(42)`).

- `train.out` (exit 0, so no `.code`): the original run with CPython 3.12.3 in a scratch directory (the book folder
  was not touched):
  ```bash
  cp -r /projects/books/programlama-dilleri/kitap-03-python/kod/mikrograd/{egit.py,src} /scratch/mg/ && cd /scratch/mg
  PYTHONDONTWRITEBYTECODE=1 PYTHONPATH=src python3 egit.py > train.out; echo $?   # 0
  ```
  output does not depend on the address-ordered `set` iteration of `Value._prev`. The texts ("parametre sayısı",
  "kayıp", "son tahminler") are reference data from the (Turkish) book.

Deviation: none in stdout. `_prev` (a Python set) is the pair of children visited in order; see the comments in the port.
