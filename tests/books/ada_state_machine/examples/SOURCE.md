# ada_state_machine — source of the examples

Reference: `/projects/books/programlama-dilleri/kitap-06-ada/kod/durummakinesi/` (`sinyal.ads`, `sinyal.adb`, `main.adb`), copied to a scratchpad and built with
`gprbuild -q -P durummakinesi.gpr` (`-gnat2022 -gnata -gnatwa`: contracts enabled).

- `signal.out`: stdout of `./main`, frozen from the reference build (reference data from the (Turkish) book, kept verbatim). The program ends on
  purpose with a violated precondition (Red → Yellow): GNAT raises `ADA.ASSERTIONS.ASSERTION_ERROR : failed precondition from sinyal.ads:18`
  and the process exits with 1. In Erkin the `dbc` `pre` stops with exit **134** (the contract-violation exit of design §3, the same on both
  targets) and its message goes to stderr, so `signal.code` is 134, not 1. Stdout is identical.
