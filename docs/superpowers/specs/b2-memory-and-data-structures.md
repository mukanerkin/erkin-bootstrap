# Basamak 2 — Bellek ve veri yapıları, profiller — tasarım

Tarih: 2026-12-13 · Durum: **kullanıcı tarafından onaylandı** (2026-12-13)

Üst belgeler: [uncle-design/](uncle-design/README.md) (§4.5 profil ve config, §8.1 yetenek merdiveni),
[b15-syntax-conveniences.md](b15-syntax-conveniences.md), dilin bugünkü tanımı [docs/spec.md](../../spec.md).

## 1. Neden

Erkin programları çalışma anında boyutu bilinmeyen veriyle çalışamıyor: büyüyen metin, liste, sözlük yok.
Kitaplardaki 12 "heap" projesi bunu bekliyor; asıl müşteri **MukanMarket**'in ilk adımı (kullanıcı ve oturum:
HTTP başlıkları sözlük, gövde metin, kullanıcı listesi) bunlarsız yazılamaz.

**Geçmiş:** eski Erkin (`/projects/erkin`, `kam`) hiç dinamik bellek kullanmadı; her şey sabit BSS dizileriydi
(kaynak 256 KB sınırı), "şeytanın avukatı" belgesi bunu temel kusur saydı. Kullanıcının o projedeki tercihi
(`Talepler.md` §10): *"Kullanıcı input'u gibi boyutu belirsiz veriler için heap kullanabiliriz ama ne var ne
yok her şeyin stack üzerinde olmasını istiyorum."* Profiller için (§8.2): *"Falcon 9 ya da Bitcoin farklı
çalışır; profiller zaten tam olarak bunun için var."*

## 2. Kararlar (kullanıcıyla, 2026-12-13)

1. **Ayırıcı çekirdeğe girmez.** Her proje bellek ayırmak istemez (çekirdek temiz ilkesi). Bellek modelleri
   `erkin-contracts`'ta kontrat ve kütüphane olarak gelir; `mmap` ile, libc'siz.
2. **Bellek modeli profille seçilir; isteyen kendi modelini yazar.** Profil, tasarım §4.5'teki gibi kontrat
   demeti + yasaklar. Bu basamakta profil mekanizması gerçekten kurulur (bugün yalnız `profile = none`).
3. **Varsayılan model: yığın gibi, bloğa bağlı bölge.** `region { … }` girişte bölge açar, çıkışta bütününü
   bırakır: ömür yığın gibi bloğa bağlı, boyut serbest (kullanıcının "her şey yığında" tercihinin dinamik
   hali). MukanMarket'te her HTTP isteği bir bölge.
4. **İkinci model: elle ayırma** (`alloc` kontratı: `mem_alloc` / `mem_free`), uzun yaşayan tek tek silinen
   veriler için. Çöp toplayıcı ve başka modeller ileride, paket olarak.
5. **Kaplar ayırıcıdan bağımsız:** dinamik metin, liste, sözlük. Sözlük, anahtarları saldırgandan gelebileceği
   için rastgele anahtarlı **SipHash** kullanır (hash flooding).
6. **Bilinen sınır:** ayırıcıyı arayüz olarak geçirmek fonksiyon işaretçisi ister (basamak 3). O zamana kadar
   bellek modeli seti kapalıdır: kaplar etkin bölge ile elle ayırıcı arasında içte seçer. Kullanıcının kendi
   modelini kontrat olarak yazması bugün mümkün; hazır kapların onu kullanması basamak 3'te.

## 3. Onaylanan sözdizimi

```erkin
// src/config.erkin
layer = sys
profile = web                      // profil kontratları ve bellek modelini seçer
contracts = [enum, match]          // profilinkilere eklenir (profil < config < komut)
```

```erkin
// profiles/web.erkin
profile web {
    contracts [region, types, while, for]
}

// profiles/aerospace.erkin
profile aerospace {
    contracts [types, while, for]
    forbid [heap]
}
```

```erkin
use text, list, map

fn istek(ham: *u8, n: u64) -> u64 {
    region {
        let basliklar = map_new()
        let govde = buf_new()
        buf_append(govde, ham, n)
        map_set(basliklar, "Host", buf_text(govde))
    }
    return 0
}
```

## 4. Profiller (uncle + çekirdek)

- **Profil dosyası:** `profile <ad> { contracts [...]  forbid [...] }`; başka anahtar E0075. Bir dosyada bir
  profil; dosya adı = profil adı.
- **Arama sırası** (kontratlarla aynı): `<proje>/src/profiles/<ad>.erkin` → `$ERKIN_HOME/profiles/<ad>.erkin`
  (yoksa `~/.erkin/profiles`) → `<uncle dizini>/profiles/<ad>.erkin` (ya da `UNCLE_PROFILES_DIR`). Bulunamazsa
  E0075, aranan yollar mesajda. `profile = none` hiçbir şey getirmez (bugünkü davranış, ikililer aynı).
- **Birleşme:** config'in `contracts` listesi profilinkine eklenir (profil önce, sıra korunur; aynı kontrat iki
  kez yazılırsa bir kez). `with profile:x` config'i ezer. (`exclude` bu basamakta yok.)
- **Yetenekler:** kontrat başlığına `provides [heap]` (kelime listesi). Profilin `forbid` listesindeki bir
  yeteneği sağlayan kontrat projeye girerse (doğrudan, profilden ya da `uses`/`extends` zinciriyle) **E0074**:
  mesajda profil, kontrat ve yetenek adı. Denetim beyana dayanır, kodun içine bakılmaz (tasarım §4.5).
- `uncle check` profil satırı basar: `profil web → <dosya>`.
- **Tanıtım (kullanıcı kararı, 2026-12-13):** her resmi profilin yanında `profiles/<ad>.md` zorunlu: neye
  yaradığı, hangi kontratları getirdiği, neyi yasakladığı, örnek `config.erkin`. Resmi profiller şimdilik
  `erkin-contracts/profiles/`'ta (kontratlarla aynı sürüm). İleride ayrı bir **profil havuzu** deposu profillerin
  dizinini tutar ve uncle arama/kurma komutu kazanır; o ayrı bir tasarım turu.

## 5. `region` ve `alloc` (erkin-contracts)

- **Kontrat başlığına `libs [mem]`** (çekirdek/uncle eki): kontratın açtığı kodun dayandığı kütüphane modülleri.
  uncle bu modülleri (dizinli `use` aramasıyla) projeye ekler ve **yalnız açılan kodda** görünür kılar;
  kullanıcının kendi dosyaları onları `use` etmeden göremez.
- **`region { blok }`** (`contracts/region.erkin`, `provides [heap]`, `libs [mem]`): girişte `mem_region_open()`,
  bloğun her çıkışında `mem_region_close(r)`. Bloktaki `return`'ler için çekirdek bir meta işlevi verir:
  `meta.before_returns(blok, deyim)` (bloktaki her `return e`'yi `let t = e; <deyim>; return t` yapar; iç `fn`'lere
  girmez). Bölgeyi döngünün dışına doğru terk eden `break`/`continue` ve dışarı `goto` E0045 (kontrat
  teşhisi: "önce bölgeyi kapat"). İç içe bölgeler serbest; ayırma en içtekinden.
- **`alloc`** (`contracts/alloc.erkin`, `provides [heap]`, `libs [mem]`): `mem_alloc(n)` / `mem_free(p)` adlarını
  açılan kodun ve kullanıcının erişimine açar (kontrat bir `program` kancasıyla ya da `libs` modülünü
  kullanıcıya görünür kılarak — kurucuya bırakılmış).
- **`lib/mem.erkin`:** bölge yığını (her bölge `mmap` ile alınan parçalardan, büyüyerek), elle ayırıcı (boyut
  sınıflı serbest listeler, büyükler doğrudan `mmap`/`munmap`). `mem_alloc` etkin bölge varsa ondan, yoksa elle
  ayırıcıdan alır; yalnız `region` kontratı olan bir projede bölge dışında ayırma programı stderr'e adıyla
  yazıp **çıkış 134** ile durdurur (iki hedefte aynı). Hizalama 8, dönen bellek sıfırlı.

## 6. Kaplar (`erkin-contracts/lib`)

- `lib/buf.erkin` — dinamik metin/bayt tamponu: `buf_new`, `buf_append`, `buf_push`, `buf_len`, `buf_text`
  (NUL'lu), `buf_clear`; büyüme ikiye katlayarak.
- `lib/list.erkin` — 8 baytlık öğeler: `list_new`, `list_push`, `list_get`, `list_set`, `list_len`, `list_pop`.
  Sınır dışı indeks programı adıyla durdurur (sessiz değil).
- `lib/map.erkin` — metin ya da sayı anahtarlı sözlük: `map_new`, `map_set`, `map_get`, `map_has`, `map_del`,
  `map_len`, ekleme sırasıyla gezinme. SipHash-1-3, anahtar program başında `getrandom` ile; açık adresleme.
- Kaplar bellekle yalnız `mem_alloc` ve büyütmede `mem_grow` üzerinden konuşur (bölgede yeni yer + kopya, elle modelde eskiyi geri verir); `mem_free` çağırmazlar.
- Kaplar bir bellek kontratı (ya da onu getiren profil) olmadan kullanılırsa teşhis ipucu verir:
  *"bir bellek modeli seç: `profile = web` ya da `contracts = [region]`"*.
- Kapların imzaları planda sabitlenir; generic yoktur (basamak 5), türlü sarmalayıcılar elle yazılır.

## 7. Bitiş ölçütü

- Kitaplardan heap projeleri (C `vektor`, Python/Zig kelime sayacı, Rust `log-analiz`) `profile = web` ile
  yazılır; iki hedefte başvuruyla bayt bayt aynı.
- `profile = aerospace` ile `region` kullanan proje E0074 ile reddedilir.
- Bölge dışında ayırma, sınır dışı liste indeksi adıyla durur; VM'de bellek hataları E0067 ile yakalanır.
- `profile = none` kullanan bütün eski programlar bayt bayt aynı ikiliyi üretir.

## 8. Yaklaşımlar

| | Model | Karar |
|---|---|---|
| A | Elle (C gibi) | İkinci paket (`alloc`) |
| B | Bölge (Zig gibi) | **Varsayılan**, yığın gibi bloğa bağlı (`region`) |
| C | Çöp toplayıcı | İleride paket olarak, istenirse |
| D | Sahiplik (Rust gibi) | Hayır: büyük tür sistemi işi; Rust'ın katılığından kaçılıyor |

Seçim profil ile (kullanıcı önerisi); modeller paket, çekirdek dokunulmaz.

## 9. Kurucuya bırakılanlar

- `lib/mem.erkin`'in iç düzeni (parça boyları, serbest liste sınıfları).
- `alloc`'un adları kullanıcıya nasıl açtığı (§5).
- Sözlüğün iç düzeni (yük oranı, büyüme), SipHash anahtarının yerleşimi.
- VM'de nesne başına kesin denetim (her ayırmayı ayrı bölgeye koyan "denetim ayırıcısı") **bu basamakta yok**;
  not olarak kalır.
