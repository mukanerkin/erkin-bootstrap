# x86_cat — örneklerin kaynağı

Başvuru: Kitap 08, Kısım 9 mini-proje `cat`:
`/projects/books/programlama-dilleri/kitap-08-assembly-x86-64/kod/kisim-9/mycat.asm`.

```bash
nasm -f elf64 mycat.asm -o mycat.o && ld mycat.o -o mycat
```

Girdi dosyaları projenin `veri/` dizinindedir (kitaptaki `deneme.txt` aynı iki satırla; ötekiler bu port için
üretildi: `bos.txt` boş, `sonsuz.txt` satır sonu olmayan tek satır, `buyuk.txt` 300 satır / 11700 bayt — okuma
döngüsü 4096'lık tamponla üç tur döner). Her örnek proje kökünden şu komutla üretildi:

| Örnek | Komut | Çıkış |
|---|---|---|
| `deneme.cikti` | `./mycat veri/deneme.txt` | 0 |
| `bos.cikti` | `./mycat veri/bos.txt` | 0 |
| `sonsuz.cikti` | `./mycat veri/sonsuz.txt` | 0 |
| `buyuk.cikti` | `./mycat veri/buyuk.txt` | 0 |
| `argsiz.cikti` | `./mycat` (argümansız; `.hata_arg`) | 1 |
| `yok.cikti` | `./mycat veri/yok.txt` (`open` negatif; `.hata_ac`) | 2 |
| `dizin.cikti` | `./mycat veri` (`open` başarılı, `read` `-EISDIR` döner: `jle .kapat`) | 0 |
| `fazla_arg.cikti` | `./mycat veri/deneme.txt veri/bos.txt` (yalnız `argv[1]` okunur) | 0 |

Kitap metni (`kisim-9-sistem/mini-proje-cat.md`, "Çalıştır") `deneme` ve `argsiz` sonuçlarını aynı verir.
