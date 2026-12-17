# x86_cat — örneklerin kaynağı

Başvuru: Kitap 08, Kısım 9 mini-proje `cat`:
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-9/mycat.asm`.

```bash
nasm -f elf64 mycat.asm -o mycat.o && ld mycat.o -o mycat
```

Girdi dosyaları projenin `data/` dizinindedir (kitaptaki `deneme.txt` aynı iki satırla; ötekiler bu port için
üretildi: `empty.txt` boş, `no_newline.txt` satır sonu olmayan tek satır, `large.txt` 300 satır / 11700 bayt — okuma
döngüsü 4096'lık tamponla üç tur döner). Her örnek proje kökünden şu komutla üretildi:

| Örnek | Komut | Çıkış |
|---|---|---|
| `sample.out` | `./mycat data/sample.txt` | 0 |
| `empty.out` | `./mycat data/empty.txt` | 0 |
| `no_newline.out` | `./mycat data/no_newline.txt` | 0 |
| `large.out` | `./mycat data/large.txt` | 0 |
| `no_args.out` | `./mycat` (argümansız; `.hata_arg`) | 1 |
| `missing.out` | `./mycat data/missing.txt` (`open` negatif; `.hata_ac`) | 2 |
| `directory.out` | `./mycat data` (`open` başarılı, `read` `-EISDIR` döner: `jle .kapat`) | 0 |
| `extra_arg.out` | `./mycat data/sample.txt data/empty.txt` (yalnız `argv[1]` okunur) | 0 |

Kitap metni (`kisim-9-sistem/mini-proje-cat.md`, "Çalıştır") `deneme` ve `argsiz` sonuçlarını aynı verir.
