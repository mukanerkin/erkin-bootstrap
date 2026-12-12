# x86_bayt_duzeni — örneklerin kaynağı

Başvuru: Kitap 08, Kısım 1 mini-proje `bayt-duzeni`:
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-1/bayt.asm`. Başvuru programı hiçbir şey
yazmaz (çıkış 0); baytlara `objdump -s -j .data` ile bakılır. Port aynı değerleri aynı sırayla bir tampona yazar
(`store32`/`store64`; little-endian'ı makine yapar) ve tamponu objdump'ın `-s` biçiminde kendisi döker.

Beklenen çıktı başvurunun objdump dökümüdür; tek fark adres sütunudur: `ld`'nin seçtiği `0x402000` yerine bölüm
başından ofset yazılır (adres iki hedefte farklı olurdu). Dönüşüm mekaniktir:

```bash
nasm -f elf64 bayt.asm -o bayt.o && ld bayt.o -o bayt
LC_ALL=C objdump -s -j .data bayt | sed -n '/^Contents/,$p' | sed 's/^ 402/ 000/' > temel.cikti
```

- `temel.cikti`: kitaptaki program (kitap metnindeki dökümle aynı baytlar).
- `kucuk_ff.cikti` (`kucuk:0x000000FF`): kitabın 🟢 genişletmesi; kopyada `sed 's/kucuk:   dd 0xDEADBEEF/kucuk:   dd 0x000000FF/'`.
- `metin_abcd.cikti` (`metin:ABCD`): kitabın 🔴 genişletmesi; kopyada `sed 's/metin:   db "AB", 0/metin:   db "ABCD", 0/'`.
- `metin_uzun.cikti` (`metin:Erkin bayt duzeni`): üç satıra taşan döküm; kopyada `metin:   db "Erkin bayt duzeni", 0`.
