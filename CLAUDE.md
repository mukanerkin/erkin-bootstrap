# Erkin / uncle — çalışma kuralları

Erkin, assembly seviyesinden başlayan ve kontratlarla genişleyen evrensel bir dil.
`uncle` (UNiversal Computer Language Erkin) onun tek ikililik araç zinciri.
Bootstrap dili Rust.

## Belgeler
- Tasarım (onaylı): `docs/superpowers/specs/uncle-design/`. `README.md` bölüm dizinidir;
  yalnız işinin gerektirdiği bölüm dosyasını oku (`05-cekirdek-dil.md` gibi).
- Uygulama planları: `docs/superpowers/plans/<aşama>/`. Önce `00-ortak.md`, sonra
  yalnız kendi `gorev-NN.md` dosyaların. Bir görev alan oturum **yalnız
  kendi görevlerini** uygular.
- Dilin bugünkü tanımı: `docs/spec.md` (M1 sonunda oluşur)

## Değişmez kurallar
- **Dil:** tanımlayıcılar, dosya ve crate adları İngilizce. Yorumlar, `///`/`//!`
  belge yorumları, teşhis metinleri ve commit mesajları Türkçe. Test fonksiyonu
  adları ASCII Türkçe (`bos_main_sifir_ile_cikar`), assert mesajları tam Türkçe.
- **`unsafe` yok.** Gerekli görünürse dur ve ana oturuma sor; önce güvenli bir imza aranır.
- **Sıfır dış crate.** Yalnız `std` ve workspace içi yollar. LLVM, assembler,
  linker, libc yok.
- **Sessizlik yasağı:** tanınmayan her şey adıyla teşhis edilir, çıkış kodu 2,
  stdout boş, çıktı dosyası yazılmaz. Hiçbir şey sessizce yok sayılmaz.
- Teşhis metinleri yalnız `crates/erkin_syntax/src/diag.rs`'teki kurucularda durur.
- Üretilen ikilide hiçbir segment hem yazılabilir hem çalıştırılabilir olamaz (W^X).
- Kodlayıcı testlerinde beklenen baytlar Intel kılavuzundan türetilir, kodun
  çıktısından kopyalanmaz.
- Tasarım kararı (yeni sözdizimi, yeni dosya ekseni, kuralı gevşetmek) sormadan
  alınmaz. Planda olmayan bir karar gerekirse **dur ve ana oturuma/kullanıcıya sor.**

## Ritüel
- **TDD:** önce test yazılır, başarısız olduğu görülür, sonra kod yazılır.
- Her değişiklikten sonra `cargo test` hepsi yeşil olmalı ve `cargo build`
  sıfır uyarı vermeli.
- Birleştirmeden önce testler paralel yükte de koşturulur:
  `cargo test -q -- --test-threads=64` en az 5 tur. Tek tur aralıklı hatayı
  kaçırır (M2'de geçici dizin çakışması böyle yakalandı).
- Testlerdeki geçici dizinler `temp_dir` yardımcısından alınır, elle ad uydurulmaz.
- **Ölçmeden "çalışıyor" denmez:** her iddianın arkasında çalıştırılmış bir
  komut ve çıktısı olur.
- Her plan görevi kendi commit'iyle biter. Commit mesajı Türkçe ve gerekçeli olur,
  sonuna `Co-Authored-By` satırı eklenir.

## Çalışma düzeni
Ana oturum proje yöneticisidir: görevleri alt oturumlara brifingle verir, sonuçları
inceler ve birleştirir. Alt oturum işini bitirince kısa bir rapor yazar:
- **Yaptım:** neler yapıldı
- **Ölçtüm:** hangi komutlar çalıştırıldı, sonuçları ne oldu
- **Atladım/Sordum:** neler atlandı, neler soruldu, ve sebebi
