# Erkin ve uncle — tasarım: §8 Yol haritası · §9 Test stratejisi · §10 Kurucuya bırakılanlar

> Onaylı tasarım belgesinin bir bölümü. Dizin: [README.md](README.md)

## 8. Yol haritası

> 2026-12-12 (kullanıcı kararı): Thomas'a hazırlık için yeni bir M5 eklendi; optimizasyon M6'ya, arm64 M7'ye kaydı.

Her aşamanın bitiş ölçütü **çalıştırılarak** doğrulanır.

| Aşama | Kapsam | Bitti sayılır, eğer |
|---|---|---|
| **M0 — İskelet** | Workspace, `uncle help`, `uncle new`, test altyapısı, git | `uncle new merhaba` geçerli bir proje dizini üretir; `cargo test` yeşil |
| **M1 — Merhaba dünya** | Lexer/parser (çekirdeğin alt kümesi), `fn main`, `return`, dize sabiti, `syscall`, x86-64 kodlayıcı, W^X ayrık ELF64; `uncle compile/run/test` | §5'teki merhaba dünya derlenir, çalışır, doğru çıktıyı ve çıkış kodunu verir; kodlayıcı testleri baytları Intel kılavuzundan türetir |
| **M2 — Çekirdek tamam** | §5 tablosunun tamamı, teşhisler (satır/sütun), `uncle check` | Fibonacci, faktöriyel, `cat` çekirdekle yazılır ve testleri geçer; her ret adıyla teşhis verir |
| **M3 — Kontrat motoru** | Meta-VM, meta API, genel biçim ayrıştırma, `config.contracts`, kontrat arama | `while` ve `for` kontrat olarak yazılır ve çalışır; config'te yoksa adıyla reddedilir; kullanılmayan kontrat ikiliye bayt eklemez |
| **M4 — Türler kontrat olarak** | Tür işareti kancası; `u8…u64`, `i8…i64`, `struct`, dizi kontratları | Türlü bir program türsüz çekirdeğe iner; tür hatası kontratın teşhisiyle reddedilir |
| **M5 — Thomas hazırlığı** | Çok dosyalı projeler (`use`, `pub`), ilk değerli `static` ([m5-thomas-hazirlik.md](../m5-thomas-hazirlik.md)) | Üç dosyalı proje ve üç dosyaya bölünmüş SHA-256 çalışır; görünürlük hataları dosya yoluyla reddedilir |
| **M6 — Optimizasyon + profil** | IR→IR kancası, profil dosyaları, örnek `constfold` ve `strength` kontratları | Aynı program `profile = none` ile ve hız profiliyle derlenir; çıktı aynı, ikincisi ölçülebilir hızlı |
| **M7 — İkinci hedef** | arm64 (QEMU ile test); hedefin kontrata açılması kararı | Test takımı iki mimaride geçer |
| Sonra | `class`/`interface` kontratları, heap kontratı, `uncle doc`, `@script` yorumlama, `.e`, Windows/PE, self-host | — |

## 9. Test stratejisi

- **Kodlayıcı:** her komut için bayt seviyesinde birim testi; beklenen baytlar
  kılavuzdan türetilir, çıktıdan değil (yoksa test totolojidir).
- **Uçtan uca:** `tests/` altındaki Erkin programları derlenir, çalıştırılır,
  stdout ve çıkış kodu beklentiyle karşılaştırılır. Aynı takım `uncle test`'in
  de ilk müşterisidir.
- **Teşhis:** her ret durumu için "bu program şu kodla reddedilmeli" testi.
- **Kontratlar (M3+):** kontrat çıkışı (indirilmiş çekirdek AST) metin olarak
  basılabilir ve altın dosyayla karşılaştırılır.

## 10. Kurucuya bırakılanlar

- Crate içi modül düzeni, AST/IR veri yapılarının ayrıntısı.
- Lexer'ın Unicode politikası (tanımlayıcılar ASCII, dizeler UTF-8 — öneri).
- ELF ayrıntıları (segment hizalaması, başlangıç adresi) — W^X şartıyla.
- Meta-VM'in iç tasarımı (ağaç yürüten mi, IR yorumlayıcısı mı); dışarıya
  görünen tek şey meta API.
- Teşhis metinlerinin kelimesi kelimesine hali.
