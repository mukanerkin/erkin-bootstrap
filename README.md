# Erkin

Erkin is a universal programming language that starts at the assembly level. Its core
is primitive and does no optimisation; everything else — `class`, `while`, types or
optimisation — comes through **contracts** that a project adds when it wants them. A
bootloader carries only what it needs; a server gets its speed from its profile. No
LLVM, assembler, linker or libc is used: machine code and the executable are produced
directly.

The toolchain is a single binary: **uncle** (UNiversal Computer Language Erkin).

```bash
cargo build --release
./target/release/uncle help
./target/release/uncle new hello
./target/release/uncle run hello
./target/release/uncle run examples/cat with args:"README.md"
```

## Installation

Only the basic loop and type contracts ship with uncle (`while`, `for`, `types`). `match`, `enum`
and the library written in Erkin (`text`, `io`, `args`, `rand`, `time`) live in the official
package repository [erkin-contracts](https://github.com/mukanerkin/erkin-contracts); uncle looks
for them under `~/.erkin` (or `$ERKIN_HOME`):

```bash
git clone https://github.com/mukanerkin/erkin-contracts.git ~/.erkin
```

While developing this repository, the packages are the `packages/erkin-contracts` submodule;
before running the tests:

```bash
git submodule update --init
```

## Usage

Commands are written with named parts: `to:<dir>`, `as:<name>`, `with key:value and key:value`
(e.g. `uncle compile . to:out as:example with layer:sys`). `args:"…"` are the program's
arguments and are given only to `run`.

Design: [docs/superpowers/specs/uncle-design/](docs/superpowers/specs/uncle-design/README.md)

## License

Erkin and uncle are licensed under the [Apache License 2.0](LICENSE). The [NOTICE](NOTICE)
file must be preserved in distributions. Programs you compile with uncle are yours; they are
not subject to this license (details in NOTICE).

Erkin was started through the vision and initiative of Mukan Erkin Törük. To contribute:
[CONTRIBUTING.md](CONTRIBUTING.md).
