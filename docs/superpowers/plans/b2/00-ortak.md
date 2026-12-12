# Basamak 2 — Bellek ve veri yapıları, profiller — Uygulama Planı (ortak bölüm)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement your tasks. Steps use checkbox (`- [ ]`) syntax for tracking.

**Hedef:** Profil mekanizması (`profile`, `forbid`, `provides`), kontrat başlığında `libs`, `meta.before_returns`; `erkin-contracts`'ta `region`/`alloc` bellek modelleri, `lib/mem`, kaplar (`buf`, `list`, `map`), `web`/`aerospace` profilleri; kitaplardan heap projeleri.

**Tasarım (onaylı, tek kaynak):** [b2-bellek-ve-veri-yapilari.md](../../specs/b2-bellek-ve-veri-yapilari.md). Dilin bugünkü tanımı `docs/spec.md`.

## Genel Kısıtlar

`CLAUDE.md` aynen geçerli. Ek olarak:
- **Bayt özdeşliği:** `profile = none` kullanan bütün mevcut programlar (M1–M5, B0, B1, B1.5, kitap) bayt bayt aynı ikiliyi üretir; B0 çapraz taraması ve kitap koşucusu yeşil.
- **İki hedef:** her yeni Erkin programı `x86_64-linux-elf` ve `vm` hedeflerinde aynı sonucu verir.
- **İki depo:** uncle değişiklikleri `erkin-lang`'de; kontratlar, kütüphaneler ve profiller `erkin-contracts`'ta (erkin-lang'de alt modül `paketler/erkin-contracts`). erkin-contracts'a dokunan görev kendi dalında çalışır ve **push etmez**; birleştirmeyi ana oturum yapar (alt modül işaretçisi o zaman ilerler). Testler erkin-lang'de, alt modül yoluyla.
- Sözdizimi tasarım §3–§5'teki gibidir; başka biçim gerekirse dur ve sor.

## Paylaşılan arayüzler (sözleşme)

```text
// uncle + çekirdek (Görev 1)
config:   profile = <ad> | none        with profile:<ad>
profil:   profile <ad> { contracts [..]  forbid [..] }     // <proje>/src/profiles, $ERKIN_HOME/profiles, <uncle>/profiles | UNCLE_PROFILES_DIR
kontrat:  contract x { provides [heap]  libs [mem]  … }    // ContractDef.provides, ContractDef.libs
meta:     MetaFn::BeforeReturns "before_returns" 2         // before_returns(blok, deyim) → 0; her kancada; iç fn'lere girmez
check:    `profil <ad> → <dosya>` satırı
E0074     yasak yetenek: profil, kontrat, yetenek adları mesajda
E0075     profil bulunamadı (aranan yollar) ya da profil dosyası sözdizimi
libs:     kontratın açtığı kodda libs modüllerinin pub adları görünür; kullanıcı dosyalarında görünmez (use etmedikçe)
```

```erkin
// erkin-contracts (Görev 2: region/alloc/mem; Görev 3: kaplar)
// lib/mem.erkin
pub fn mem_alloc(n: u64) -> *u8              // sıfırlı, 8 hizalı; etkin bölge varsa ondan
pub fn mem_free(p: *u8) -> u64               // yalnız elle ayrılmış; bölge belleğine ya da çift free → adıyla durdurur (134)
pub fn mem_grow(p: *u8, old_n: u64, new_n: u64) -> *u8  // büyütme: bölgede yeni yer + kopya (eskisi bölgeyle gider), elle modelde eskiyi geri verir; p 0 ise mem_alloc
pub fn mem_region_open() -> u64              // tutamaç
pub fn mem_region_close(r: u64) -> u64       // r en içteki değilse adıyla durdurur (134)
// lib/buf.erkin
pub fn buf_new() -> *Buf
pub fn buf_append(b: *Buf, p: *u8, n: u64) -> u64
pub fn buf_push(b: *Buf, c: u8) -> u64
pub fn buf_len(b: *Buf) -> u64
pub fn buf_text(b: *Buf) -> *u8              // NUL'lu
pub fn buf_clear(b: *Buf) -> u64
// lib/list.erkin
pub fn list_new() -> *List
pub fn list_push(l: *List, v: u64) -> u64
pub fn list_get(l: *List, i: u64) -> u64     // sınır dışı → adıyla durdurur (134)
pub fn list_set(l: *List, i: u64, v: u64) -> u64
pub fn list_len(l: *List) -> u64
pub fn list_pop(l: *List) -> u64             // boşsa durdurur
// lib/map.erkin   (anahtar: NUL'lu metin; sayı anahtarı için map_*_u64)
pub fn map_new() -> *Map
pub fn map_set(m: *Map, k: *u8, v: u64) -> u64
pub fn map_get(m: *Map, k: *u8) -> u64       // yoksa 0
pub fn map_has(m: *Map, k: *u8) -> u64
pub fn map_del(m: *Map, k: *u8) -> u64
pub fn map_len(m: *Map) -> u64
pub fn map_key_at(m: *Map, i: u64) -> *u8    // ekleme sırası; i < map_len
pub fn map_set_u64(m: *Map, k: u64, v: u64) -> u64 · map_get_u64 · map_has_u64 · map_del_u64
// profiles/web.erkin: contracts [region, types, while, for]
// profiles/aerospace.erkin: contracts [types, while, for]  forbid [heap]
```

## İnceleme Odağı

1. **`return` her yoldan bölgeyi kapatır:** iç içe `if` içindeki `return`, `match` kolundaki `return`; bölge dışına `break` teşhis. → Görev 1, 2.
2. **Profil birleşmesi:** profil + config + `with` sırası; aynı kontratın iki kez yazılması; `profile = none` ikilileri aynı. → Görev 1.
3. **`forbid` zincirle:** `uses`/`extends` ile gelen `provides [heap]` de yakalanır. → Görev 1.
4. **Sözlük güvenliği ve doğruluğu:** silme sonrası arama, büyüme sırasında ekleme sırası, aynı anahtarın üzerine yazma; SipHash test vektörleri (belirtimden). → Görev 3.
5. **Bellek hataları adıyla:** çift free, bölge belleğini free, sınır dışı liste indeksi, bölge dışında ayırma; VM'de E0067. → Görev 2, 3.

## Görev dizini ve dalgalar

| # | Dosya | Konu | Alan | Bağlı | Dalga | Durum |
|---|---|---|---|---|---|---|
| 1 | [gorev-01.md](gorev-01.md) | Profiller, `provides`/`forbid`, `libs`, `before_returns`, E0074–E0075 | `erkin_core/config.rs`, `erkin_syntax/{parser,ast,diag}.rs`, `erkin_meta/{load,host,expand}.rs`, `erkin_core/ir.rs` (MetaFn), `uncle/src/{build,sources}.rs`, testler `crates/uncle/tests/b2_profil.rs` | — | 1 | — |
| 3 | [gorev-03.md](gorev-03.md) | Kaplar: `buf`, `list`, `map` (SipHash) | erkin-contracts `lib/{buf,list,map}.erkin`; testler `crates/uncle/tests/b2_kaplar.rs` (test projesinde sahte `mem_alloc` ile) | — | 1 | — |
| 2 | [gorev-02.md](gorev-02.md) | `region`, `alloc`, `lib/mem`, profiller `web`/`aerospace` | erkin-contracts `contracts/{region,alloc}.erkin`, `lib/mem.erkin`, `profiles/`; testler `crates/uncle/tests/b2_bellek.rs` | 1 | 2 | — |
| 4 | [gorev-04.md](gorev-04.md) | Kitap heap projeleri, kapların gerçek bellekle sınanması, `docs/spec.md` | `tests/kitap/`, `docs` | 1, 2, 3 | 3 | — |
