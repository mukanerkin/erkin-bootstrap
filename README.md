# Erkin

Erkin, assembly seviyesinden başlayan evrensel bir programlama dilidir. Çekirdeği
primitif ve optimizasyonsuzdur; `class`, `while`, türler ya da optimizasyon gibi
her şey projeye isteğe bağlı eklenen **kontratlarla** gelir. Bir bootloader yalnız
ihtiyacını taşır, bir sunucu hızını profilinden alır. LLVM, assembler, linker ya da
libc kullanılmaz: makine kodu ve çalıştırılabilir dosya doğrudan üretilir.

Araç zinciri tek bir ikilidir: **uncle** (UNiversal Computer Language Erkin).

```bash
cargo build --release
./target/release/uncle help
./target/release/uncle new merhaba
./target/release/uncle run merhaba
./target/release/uncle run examples/cat with args:"README.md"
```

Komutlar isimli yazılır: `to:<dizin>`, `as:<ad>`, `with anahtar:değer and anahtar:değer`
(ör. `uncle compile . to:out as:ornek with layer:sys`). `args:"…"` programın argümanlarıdır ve
yalnız `run`'da verilir.

Tasarım: [docs/superpowers/specs/uncle-design/](docs/superpowers/specs/uncle-design/README.md)

## Lisans

Erkin ve uncle, [Apache License 2.0](LICENSE) ile lisanslanmıştır. Dağıtımlarda
[NOTICE](NOTICE) dosyası korunmalıdır. uncle ile derlediğiniz programlar sizindir;
bu lisansa tabi değildir (ayrıntı NOTICE'ta).

Erkin, Mukan Erkin Törük'ün vizyonu ve girişimiyle başlatılmıştır. Katkı için:
[CONTRIBUTING.md](CONTRIBUTING.md).
