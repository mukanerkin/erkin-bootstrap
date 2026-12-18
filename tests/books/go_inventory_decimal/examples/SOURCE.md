# go_inventory_decimal — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-02-go/kod/envanter/main.go` (Go book, Part 2 mini-project).
The same program as `go_inventory`, but prices and values are exact `lib/decimal` money (no integer kuruş, no floats).

- `report.out`: the original built and run with its own toolchain in a scratch directory (the book folder was not touched):
  ```bash
  cp main.go go.mod /scratch/go/ && cd /scratch/go && go build -o envanter . && ./envanter > report.out   # Go 1.27.5, exit 0
  cmp report.out tests/books/go_inventory/examples/report.out                                             # identical to the book text
  ```
  Go map iteration order is random, but `ToplamDeger` is an integer sum and `Rapor` sorts the names, so the output
  is deterministic. The printed texts are reference data from the (Turkish) book.

Deviation: none in the output. Internally the book's `float64(kurus)/100` formatting is replaced by `dec_to_str(d, 2, …)`.
