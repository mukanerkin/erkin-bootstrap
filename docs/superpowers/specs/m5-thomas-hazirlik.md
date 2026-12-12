# M5 — Thomas hazırlığı: çok dosyalı projeler ve ilk değerli tablolar — tasarım

Tarih: 2026-12-12 · Durum: **kullanıcı tarafından onaylandı** (2026-12-12) · **M5 tamam** (2026-12-12)

> **Durum (M5 tamam).** Bitiş ölçütü karşılandı (`80fc061`):
> 1. `tests/m5/sha256_bolunmus` üç dosyada (`ozet` `@sys` + `pub static K: [u32; 64]` ilk değerli,
>    `onaltilik`, giriş) tek dosyalı M4 sürümüyle aynı üç özeti basar, 0 ile çıkar; RW veri segmenti
>    çalıştırılamaz (W^X), giriş 0x400120.
> 2. `tests/m5/uc_dosya`: aynı adlı özel `fn`/`static` üç dosyada çakışmaz; `@metal` + `@sys` bir arada.
> 3. Görünürlük hataları (E0055–E0064 ve yapılar için `use` denetimi) kod, dosya yolu ve konumla.
> 4. M1–M4'ün 26 projesi bayt bayt aynı ikiliyi üretir; 767 test, 5 stres turu yeşil.
>
> **Tasarımdan sapmalar (ana oturum kararı):** bildirim (`Decl`) adları yeniden adlandırılmaz,
> yapı görünürlüğünü `types` çözer; altı yeni meta API (`layer_of`, `static_data`, `file_of`,
> `is_pub`, `file_text`, `uses_file`) yalnız `program` kancasında.
> **Açık soru (Thomas tasarım turuna):** ilk değer listesi tek satırda olmak zorunda (satır sonu
> deyimi bitirir); çok satırlı liste bir sözdizimi kararıdır.

Üst belgeler: [uncle-design/](uncle-design/README.md) (§5 çekirdek dil, §6 uncle, §8 yol haritası),
[m4-turler.md](m4-turler.md). Çelişirse üst belge kazanır; çelişki buraya yazılır.

> "Kullanıcı kararı" diye işaretli olanları kullanıcı söyledi; "mühendis önerisi" gerekçesiyle yazıldı ve
> itiraza açıktır.

---

## 1. Amaç ve bitiş ölçütü

Erkin'in ilk büyük müşterisi **Thomas** (git benzeri VCS) onlarca dosyadan oluşacak. M4 sonunda dil türlü
kod yazmaya hazır ama tek dosyayı derliyor. M5, Thomas'ın ilk sürümünü (`thomas init`, bir dosyanın özetini
alıp saklamak, geri okumak) yazılabilir kılar.

**Yol haritası değişikliği (kullanıcı kararı, 2026-12-12):** eski M5 (optimizasyon + profil) M6'ya, eski M6
(arm64) M7'ye kayar. Gerekçe: optimizasyonu ölçecek gerçek bir program (Thomas) yokken yazmamak.

M5 bitti sayılır, eğer:

1. Üç dosyalı bir proje (`use`, `pub`, aynı adlı iki özel fonksiyon, iki farklı `@katman`) derlenir ve
   çalışır.
2. M4'teki SHA-256 programı üç dosyaya bölünür (özet çekirdeği, onaltılık yazım, `main`) ve K tablosu ilk
   değerli `static` olur; aynı üç özeti basar.
3. Görünürlük hataları adıyla ve **dosya yoluyla** reddedilir: `use` edilmemiş dosyanın fonksiyonu, `pub`
   olmayan ad, iki dosyada aynı `pub` ad (iki konum), olmayan dosyayı `use` etmek.
4. `tests/` altındaki bir test dosyası `src/` dosyalarını `use` edip onların `pub` fonksiyonlarını sınar.
5. Tek dosyalı eski projeler bayt bayt aynı ikiliyi üretmeye devam eder.

## 2. Çok dosyalı projeler (kullanıcı kararı: B, eksiksiz)

```
// src/nesne.erkin
@sys
use ozet, dosya

pub fn nesne_yaz(yol: *u8) -> i64 {
    let h = ozet_hesapla(yol)          // `ozet` dosyasının pub fonksiyonu
    return yardimci(h)
}

fn yardimci(h: u64) -> i64 {           // yalnız bu dosyada görünür
    ...
}
```

**Kurallar:**
- Proje `src/*.erkin` dosyalarından oluşur (`config.erkin` ve `src/contracts/` hariç). Alt dizinler şimdilik
  yok; `src/` altında `.erkin` dışı dosya ya da alt dizin (contracts dışında) yok sayılmaz, adıyla teşhis
  edilir. *(Mühendis önerisi: sessizlik yasağı.)*
- **Dosya adı = modül adı:** `src/nesne.erkin` → `nesne`. Ad tanımlayıcı kuralına uymalı.
- `use a, b`: dosyanın başında, `@katman`'dan sonra, en fazla bir satır *(mühendis önerisi)*. Kendini `use`
  etmek ve olmayan dosya teşhis. Döngü serbesttir (`a` `b`'yi, `b` `a`'yı kullanabilir).
- **Görünürlük:** bir dosya kendi adlarını ve yalnız `use` ettiği dosyaların `pub` adlarını görür.
  - `use` edilmemiş dosyanın `pub` adı → teşhis, ipucu: "`use nesne` ekle".
  - `pub` olmayan ad başka dosyadan → teşhis: "`yardimci` `nesne` dosyasına özel".
- **Özel adlar** dosyaya aittir; iki dosyada aynı özel ad çakışmaz. **`pub` adlar** proje genelinde tektir;
  çakışırsa iki konumu gösteren teşhis. Bir dosyanın özel adı başka bir dosyanın `pub` adıyla aynıysa ve o
  dosya `use` edilmişse: teşhis (belirsizlik) *(mühendis önerisi)*.
- `pub` `fn` ve `static` önünde kullanılır. `struct` adları (types kontratı) aynı kurala uyar: `pub struct`.
- **`main`** yalnız giriş dosyasında (`src/<proje>.erkin`); `pub` olamaz. Giriş dosyası da `use` edilebilir
  (ama `main` görünmez).
- **Katman dosya başınadır.** Config katmanı, dosyaların en yüksek katmanından düşük olamaz (E0011 kuralı
  dosya başına uygulanır).
- `uncle test`: `tests/x.erkin` bir test programıdır; `src/` dosyalarını `use` edebilir; giriş fonksiyonu
  test dosyasının `main`'idir, giriş dosyasının `main`'i derlemeye girmez.

**Mimari (mühendis önerisi):**
- `use` ve `pub` çekirdek anahtar kelimesi olur; parser okur.
- Dosyaları bulmak, okumak, ayrıştırmak ve birleştirmek `uncle`'ın işidir. Birleştirme özel adları içte
  `$<dosya>$<ad>` biçiminde yeniden adlandırır (lexer `$` kabul etmediği için kullanıcı adıyla çakışmaz) ve
  görünürlüğü denetler. Kontratlar (deyim genişletmeleri) dosya başına ayrıştırmada, `program` kancaları
  birleşik program üzerinde koşar.
- **Konumda dosya:** `Span`'e dosya kimliği eklenir; teşhisler `--> src/nesne.erkin:4:9` biçiminde doğru
  dosyayı gösterir. Düğüm ağacında her `fn`, `static` ve `decl` kendi dosyasının katmanını taşır; meta API'ye
  `layer_of(h)` eklenir (`layer()` giriş dosyasının katmanını vermeye devam eder). `types` kontratı her
  fonksiyonu kendi dosyasının katmanıyla denetler.
- Yeniden adlandırma `program` kancalarından **önce** yapılır (kancalar birleşik programda iki aynı adlı özel
  fonksiyonu ayırt edebilsin). Kullanıcıya görünen her yerde (teşhisler, `{ad}`, `name_text`) iç önek
  gösterilmez; kullanıcı kendi yazdığı adı görür.
- `pub struct`: `pub` üst seviye kontrat bildiriminin önüne de gelebilir; `Decl` bunu taşır, kontrat
  görünürlüğü uygular.
- Tek dosyalı projede birleştirme hiçbir adı değiştirmez: ikili bayt bayt aynı kalır.

**Elenenler:** A (yalnız birleştirme, `use` yok) — kullanıcı görünürlüğün açık olmasını istedi; C (modül ad
alanları `nesne.yaz(x)`) — `a.b` alan erişimiyle çakışır; ileride bir `module` kontratı olarak eklenebilir.

## 3. İlk değerli tablolar (mühendis önerisi)

```
static K: [u32; 64] = [0x428a2f98, 0x71374491, ...]
static sayac: u64 = 1
```

- **Çekirdek ilkeli:** `static ad[N] = [b0, b1, ...]` — N bayt, her öğe 0..=255 tamsayı literali, öğe sayısı
  N'yi aşamaz (eksik kalan baytlar sıfır). Değerler ikilide dosyadan yüklenen **RW** bir veri segmentinde durur
  (W^X korunur: yazılabilir, çalıştırılamaz). İlk değerli static yoksa ELF düzeni bugünküyle aynı.
- **`types` kontratı:** türlü biçimi (`[T; N] = [...]`, skaler `= literal`) denetler (sığma, öğe sayısı) ve
  küçük sonlu baytlara çevirip çekirdek ilkeline indirir. Yapı ilk değerleri ve dize ilk değerleri bu aşamada
  yok.

## 4. Dil özelliği olmayanlar (mühendis önerisi)

- **Heap:** Thomas'ın içinde Erkin ile yazılır (işletim sisteminden `mmap` ile blok isteyen basit bir
  ayırıcı). Dil ve `uncle` heap dayatmaz; ileride paylaşılabilir bir paket olabilir.
- **Hata işleme:** Linux geleneği — negatif dönüş hata kodudur (`-2` dosya yok). `syscall`'ın `i64` türü bunu
  taşır. Daha düzenli bir yapı (`Result` benzeri) ileride kontrat olabilir.
- **Paket/kütüphane arama yolu** (`~/.erkin`'den Erkin kodu paylaşmak): sonra.

## 5. Teşhisler

Yeni çekirdek teşhis kodları E0055'ten başlar (numaralar planda): `use` sözdizimi/konumu, olmayan dosya,
kendini `use`, `use` edilmemiş dosyanın adı (ipuçlu), özel ada erişim, `pub` çakışması (iki konum), belirsiz
ad, `main` yanlış yerde ya da `pub`, `src/` altında tanınmayan dosya, ilk değerli static'te aralık/sayı hatası.
Hepsi dosya yoluyla.

## 6. Kurucuya bırakılanlar

- `Span`'deki dosya kimliğinin temsili ve teşhis biçimine yansıması.
- Birleştirmenin `uncle` içindeki yeri ve veri yapıları.
- Veri segmentinin ELF'teki yeri (BSS'ten önce, sayfa hizalı).
- Teşhis metinlerinin kelimesi kelimesine hali.
