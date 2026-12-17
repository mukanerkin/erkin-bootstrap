# sample_hello — örneklerin kaynağı

Bu proje kitaptan bağımsızdır: kitap koşucusunun (`crates/uncle/tests/books.rs`) kanıtıdır.
Başvuru kodu yoktur; beklenen çıktılar programın tanımından elle yazıldı.

- `hello.out`: `args:Dünya` ile; ad ilk argümandan. Çıkış kodu 6 = "Dünya"nın bayt uzunluğu (`ü` iki bayt).
- `with_stdin.out`: argümansız, stdin `Erkin\nfazla satır\n`; ad ilk satırdan. Çıkış kodu 5.
