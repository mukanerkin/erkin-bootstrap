# rust_kutuphane — örneklerin kaynağı

Başvuru: `/projects/books/programlama-dilleri/kitap-01-rust/kisim-7-modulerlik/mini-proje-kutuphane.md`; dört `rust` bloğu sırayla `src/lib.rs`,
`src/sayim.rs`, `src/donusum.rs`, `src/main.rs` olarak scratchpad'e çıkarıldı. Derleme:
`rustc --edition 2021 --crate-type lib --crate-name metin_araclari src/lib.rs -o libmetin_araclari.rlib`, ardından
`rustc --edition 2021 src/main.rs --extern metin_araclari=libmetin_araclari.rlib -o kutuphane`.

- `kitap.cikti`: `./kutuphane` (kitaptaki `main.rs`). Kitap metnindeki çıktıyla aynı.

Ek örnekler için kitabın kütüphanesi **değişmeden** kullanıldı; yalnız `main.rs` yerine metni `metin:<değer>`
argümanından alan bir kabuk (`harness.rs`, kitaptaki `main` ile aynı beş satır) derlendi:
`rustc --edition 2021 harness.rs --extern metin_araclari=libmetin_araclari.rlib -o harness`. Kabuk argümansız
koşunca `kutuphane` ile bayt bayt aynı çıktıyı verir (denetlendi). Port da aynı `metin:` argümanını okur.

- `turkce.cikti`: `./harness $'metin:  çok   GÜZEL  şehir\tışık '` (baştaki/sondaki boşluk, sekme, Türkçe harfler).
- `noktali_i.cikti`: `./harness 'metin:istanbul İZMİR iĞdır'` (Rust'ın Unicode kuralı: `i` → `I`, kelime içindeki
  `İ` küçülünce `i` + U+0307).
- `bos.cikti`: `./harness 'metin:'`.
- `latin.cikti`: `./harness 'metin:ÇAĞDAŞ öykü Ömer café ÉCOLE'`.
- `latin_tablo.cikti`: `./harness "metin:AA BB … ſſ"`; komut `latin_tablo.args`'taki argümanın aynısıdır. Her kelime aynı
  harfin iki kez yazılışıdır (ilki büyütülür, ikincisi küçültülür); harfler ASCII, `µ`, U+00C0–U+017F (`×` ve `÷`
  hariç). Port'un büyük/küçük harf tablosu bu çıktıyla doğrulanır (`ß` → `SS`, `ŉ` → `ʼN`, `ſ` → `S`, `ÿ` → `Ÿ`, `µ` → `Μ` dahil).
