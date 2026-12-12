# zig_chip8 — örneklerin kaynağı

Başvuru: `/projects/books/programlama-dilleri/kitap-04-zig/kod/chip8/` (kitap 4, Kısım 11 capstone).
Zig kurulu değil; başvuru klasöründe daha önce derlenmiş `zig-out/bin/chip8` ikilisi duruyor.

- `demo.cikti`: demo ROM'un (`src/rom.zig`) 200 adım çalıştıktan sonraki 64×32 ekranı; her piksel
  iki karakter (`##` açık, iki boşluk kapalı), her satırın sonunda `\n`: 32 satır × 129 bayt = 4128 bayt.
  Başvuru ikilisinin çıktısından alındı:

  ```bash
  /projects/books/programlama-dilleri/kitap-04-zig/kod/chip8/zig-out/bin/chip8 > demo.cikti
  sha256sum demo.cikti   # 0878b4b723e864f4dba3f9177222525465e3a9989d5869d96c5b5a64e09da641
  ```

  README'deki "Çıktı:" bloğu (ve `kisim-11-capstone/05-zamanlama-test.md`'deki aynı blok) bu çıktının
  3–7. satırlarıdır, satır sonu boşlukları kırpılmış olarak (README boş satırları ve sondaki boşlukları
  göstermez). Doğrulama, README bloğunu ayıklayıp karşılaştırarak:

  ```bash
  R=/projects/books/programlama-dilleri/kitap-04-zig/kod/chip8
  awk '/^Çıktı:/{f=1;next} f&&/^```$/{if(i){exit}else{i=1;next}} i{print}' $R/README.md > readme_blok.txt
  sed -n 3,7p demo.cikti | sed 's/ *$//' | cmp - readme_blok.txt && echo README_AYNI
  ```

  Elle sağlama: rakamlar `y = 2`'den başlar (3. satır), `x = 2, 8, 14, 20, 26` piksellerinde
  (karakter sütunu 4, 16, 28, 40, 52); her rakam font tablosundaki 5 baytın üst 4 bitidir
  (`0`: F0 90 90 90 F0 → `########`, `##    ##` …). Sprite'lar çakışmaz, bu yüzden XOR çizimi düz
  çizimle aynı sonucu verir.
