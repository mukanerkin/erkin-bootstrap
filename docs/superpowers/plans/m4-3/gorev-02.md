### Görev 2: Kör test takımı, SHA-256 ve `IndexHeader`

**Tasarım:** §1 madde 1–2 · **Sözleşme:** 00-ortak "Tür kuralları" ve "Teşhisler"

**Dosyalar:** yeni `crates/uncle/tests/m43.rs`; yeni `tests/m43/<proje>/` (`tests/m43/temel/` Görev 1'indir).

**Kural:** M4-2 Görev 2'deki gibi: `contracts/types.erkin`'i **görmeden** (dalında da arama), yalnız sözleşmeden yaz; her beklenen değerin yanında elle hesap ve bir satırlık Türkçe gerekçe; olumlu testler stderr'in boş olduğunu da denetler; konum tam eşleşmeyle denetlenir. Testlerin çoğu bu görevde kırmızı kalır; kontratsız düşüşlerin beklenen nedenle olduğunu (E0053, E0045 "M4-3'te gelecek", E0006 `struct` vb.) raporda grup grup yaz.

**Bitiş ölçütü projeleri:**
- **`sha256`** (`@sys`, `contracts = [types, while, for]`): FIPS 180-4'e göre SHA-256; `static K: [u32; 64]` başta 64 atamayla doldurulur; `let w: [u32; 64]`; giriş `"abc"` bayt bayt okunup doldurma (padding) programda yapılır; özet onaltılık olarak `syscall(1, 1, …)` ile stdout'a yazılır. Beklenen stdout: `ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad` ve satır sonu; çıkış 0. İkinci bir girdi olarak boş dize: `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`.
- **`index_header`** (`@sys`): `struct IndexHeader { magic: u32, version: u32, count: u32 }` ve iç içe bir yapı + dizi alanı; bir tampona elle yazılmış baytlar `*IndexHeader` üzerinden okunur; ofsetler testte elle hesaplanır.

**Kapsam (her madde ayrı test; en az):**

| Grup | Örnekler |
|---|---|
| Yerleşim | sözleşmedeki S örneği; iç içe yapı; dizi alanı; `u8` sonrası `u64` dolgusu; yapı boyutunun hizaya yuvarlanması |
| Erişim | `h.f`, `p.f`, `a[i]`, `p[i]`, `*[T; N]` indeksi, zincir `a.b[3].c`, `&e.f`, `&e[i]` |
| Okuma/yazma genişliği | her tamsayı türünde alan yazıp okumak; işaretli alanlar negatif; yazmanın komşu alanı bozmaması |
| İşaretçi | `p + n` ölçekleme (`*u32` + 1 → 4 bayt); karşılaştırma; `0` → işaretçi; `*[T; N] → *T`; `*u8` ↔ `*u32` teşhis |
| `static` | skaler türlü static okuma/yazma; static dizi ve yapı |
| Yer | değersiz skaler `let` 0; yapı/dizi yerelinin her çağrıda sıfır olması |
| Katman | `@app`'te `p + 1` ve `x as *u8` teşhis, `p[i]` geçer; `@sys`'te serbest |
| Teşhisler | tablodaki her sınıf, konumuyla |
| Dize ve `argv` | dize `*u8`; eski `load8("..")` kullanımı bozulmamış |
| Gerileme | M4-2'nin bir örnek programı ve bayt özdeşliği hâlâ geçer |

- [ ] **Adım 1:** Projeleri ve testleri yaz. SHA-256 programını önce kendi kafanda (ya da Python'da) adım adım doğrula; Erkin programındaki hatanın kontrat hatası sanılmaması için raporda programı nasıl doğruladığını yaz.
- [ ] **Adım 2:** Testleri koştur; kontratsız düşüşleri grup grup raporla.
- [ ] **Adım 3:** `cargo build` sıfır uyarı; `m43.rs` dışındaki testler yeşil.
- [ ] **Adım 4: Commit** ("M4-3 Görev 2: yapılar, diziler ve işaretçiler için kör test takımı").
