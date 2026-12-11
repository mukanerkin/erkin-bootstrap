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
```

Tasarım: [docs/superpowers/specs/2026-12-11-uncle-design.md](docs/superpowers/specs/2026-12-11-uncle-design.md)
