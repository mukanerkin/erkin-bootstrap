//! M4-3 kör test takımı: `types` kontratının yapı, dizi ve işaretçi kuralları, yalnız sözleşmeden
//! (`docs/superpowers/plans/m4-3/00-ortak.md`, "Tür kuralları" ve "Teşhisler") türetildi.
//! Kontrat görülmeden yazıldı; her beklenen değerin yanında elle yapılmış hesabı durur.
//!
//! Düzen M4-2 takımıyla (`m42.rs`) aynı:
//! - `tests/m43/<proje>/`: çok denetimli programlar. `vakalar/<ad>.erkin` projenin girişine
//!   kopyalanıp koşulur; program 0 döndürürse bütün denetimler doğrudur, n döndürürse n. denetim düştü.
//!   Ofsetler ve boyutlar her vaka dosyasında elle hesaplanmıştır.
//! - Satır içi kaynaklar: tek değerli ve teşhis testleri geçici bir `p` projesinde koşar
//!   (konum denetimleri `p.erkin:satır:sütun` bakar, tam eşleşmeyle).
//!
//! Teşhis konumları çekirdeğin düğüm konumlarından gelir (kontratsız E0053 ile ölçüldü):
//! `field`, `index` ve `cast` düğümü tabanın (sol ifadenin) başı, ikili düğüm sol işlenenin başı,
//! `param` düğümü parametrenin adı, üst seviye bildirim `struct` kelimesi (sütun 1).
//!
//! Bitiş ölçütü projeleri: `sha256` (FIPS 180-4; "abc", boş dize ve iki bloğa taşan 56 baytlık
//! girdi) ve `index_header` (`*IndexHeader` ile tampondan okuma).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Depo kökü (`crates/uncle` iki seviye yukarıda).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static SAYAC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m43-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("depo kökünde contracts/ olmalı")
}

/// Kurulum dizini depodaki `contracts/`; kullanıcı dizini boş bir geçici dizin.
fn uncle(home: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"));
    c.env("UNCLE_CONTRACTS_DIR", contracts_dir()).env("ERKIN_HOME", home);
    c
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn komut(alt: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    uncle(&home).arg(alt).arg(dir).output().unwrap()
}

/// `tests/m43/<ad>` projesini (cache/target hariç) geçici bir dizine kopyalar.
fn kopyala(ad: &str) -> PathBuf {
    fn rec(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for e in std::fs::read_dir(from).unwrap() {
            let e = e.unwrap();
            let name = e.file_name();
            if name == "cache" || name == "target" {
                continue;
            }
            let (f, t) = (e.path(), to.join(&name));
            if f.is_dir() { rec(&f, &t) } else { std::fs::copy(&f, &t).map(|_| ()).unwrap() }
        }
    }
    let to = temp_dir(ad).join(ad);
    rec(&root().join("tests/m43").join(ad), &to);
    to
}

/// Projeyi kopyalar ve `vakalar/<vaka>.erkin` dosyasını girişin yerine koyar.
fn vaka(proje: &str, ad: &str) -> PathBuf {
    let dir = kopyala(proje);
    let kaynak = std::fs::read_to_string(dir.join(format!("vakalar/{ad}.erkin"))).unwrap();
    std::fs::write(dir.join(format!("src/{proje}.erkin")), kaynak).unwrap();
    dir
}

/// Kopyadaki config'in `contracts = [...]` satırını `liste` yapar.
fn liste_degistir(dir: &Path, liste: &str) {
    let yol = dir.join("src/config.erkin");
    let cfg = std::fs::read_to_string(&yol).unwrap();
    let yeni: Vec<String> = cfg
        .lines()
        .map(|l| if l.starts_with("contracts") { format!("contracts = {liste}") } else { l.to_string() })
        .collect();
    std::fs::write(&yol, yeni.join("\n") + "\n").unwrap();
}

/// Geçici `p` projesi: config katmanı `katman`, kontratlar `liste`, giriş `kaynak`.
fn yeni(katman: &str, liste: &str, kaynak: &str) -> PathBuf {
    let dir = temp_dir("p").join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("src/config.erkin"),
        format!("layer = {katman}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = {liste}\n"),
    )
    .unwrap();
    std::fs::write(dir.join("src/p.erkin"), kaynak).unwrap();
    dir
}

/// `uncle run`: çıkış `beklenen` olmalı ve stderr boş kalmalı (teşhisin çıkış kodu da 2'dir;
/// stderr denetimi olmasa 2 bekleyen bir test teşhisle yanlışlıkla geçerdi). stdout döner.
fn kosar(dir: &Path, beklenen: i32, gerekce: &str) -> String {
    let o = komut("run", dir);
    assert!(o.stderr.is_empty(), "teşhis olmamalı ({gerekce}): {}", out(&o));
    assert_eq!(o.status.code(), Some(beklenen), "{gerekce}: {}", out(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// `types` ile satır içi kaynağı koşar.
fn tur_kosar(katman: &str, kaynak: &str, beklenen: i32, gerekce: &str) {
    kosar(&yeni(katman, "[types]", kaynak), beklenen, gerekce);
}

/// Çok denetimli vaka: 0 dönmeli; başka bir değer düşen denetimin numarasıdır.
fn vaka_gecer(proje: &str, ad: &str) {
    let o = komut("run", &vaka(proje, ad));
    assert!(o.stderr.is_empty(), "{proje}/{ad}: teşhis olmamalı: {}", out(&o));
    assert_eq!(o.status.code(), Some(0), "{proje}/{ad}: çıkış kodu düşen denetimin numarası: {}", out(&o));
}

/// Projenin kendi girişi: 0 dönmeli (çok denetimli).
fn proje_gecer(proje: &str) {
    let o = komut("run", &kopyala(proje));
    assert!(o.stderr.is_empty(), "{proje}: teşhis olmamalı: {}", out(&o));
    assert_eq!(o.status.code(), Some(0), "{proje}: çıkış kodu düşen denetimin numarası: {}", out(&o));
}

/// Teşhis beklenir: çıkış 2, stdout boş, çıktı dosyası yazılmamış; stderr döner.
fn teshis(o: &Output, dir: &Path) -> String {
    assert_eq!(o.status.code(), Some(2), "teşhis çıkış kodu 2 olmalı: {}", out(o));
    assert!(o.stdout.is_empty(), "stdout boş olmalı: {}", out(o));
    assert!(!dir.join("target").exists(), "teşhiste çıktı yazılmamalı");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// `types` ile `check`: kontratın kendi teşhisi (E0045, mesajda `types`) beklenir. Konum
/// `p.erkin:<konum>` olmalı ve mesaj `parcalar`'ın hepsini içermeli.
fn red(katman: &str, kaynak: &str, konum: &str, parcalar: &[&str]) -> String {
    let dir = yeni(katman, "[types]", kaynak);
    let e = teshis(&komut("check", &dir), &dir);
    assert!(e.contains("E0045") && e.contains("types"), "`types` kontratının E0045 teşhisi: {e}");
    // Konum tam eşleşir: "2:1" aranırken "2:18" kabul edilmez.
    assert!(e.contains(&format!("p.erkin:{konum}\n")), "konum {konum} olmalı: {e}");
    for p in parcalar {
        assert!(e.contains(p), "mesaj `{p}` içermeli: {e}");
    }
    e
}

// ───────────────────────── Bitiş ölçütü: SHA-256 ─────────────────────────

/// `tests/m43/sha256`'yı koşar; stdout'un satırlarını döndürür. Program üç özeti sırayla basar.
fn sha256_satirlari() -> Vec<String> {
    let s = kosar(&kopyala("sha256"), 0, "sha256 programı 0 ile çıkmalı");
    assert!(s.ends_with('\n'), "her özet satır sonuyla bitmeli: {s:?}");
    s.lines().map(str::to_string).collect()
}

#[test]
fn sha256_abc_ozeti() {
    // FIPS 180-4 Ek B.1 / NIST örneği: SHA-256("abc"). Python hashlib ile de aynı.
    let s = sha256_satirlari();
    assert_eq!(
        s.first().map(String::as_str),
        Some("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        "\"abc\" özeti (ilk satır): {s:?}"
    );
}

#[test]
fn sha256_bos_dize_ozeti() {
    // SHA-256(""): doldurma tek blokta 0x80 + 63 sıfır bayt (uzunluk 0).
    let s = sha256_satirlari();
    assert_eq!(
        s.get(1).map(String::as_str),
        Some("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
        "boş dize özeti (ikinci satır): {s:?}"
    );
}

#[test]
fn sha256_iki_blok_ozeti() {
    // FIPS 180-4 Ek B.2: 56 baytlık girdi; 56 ≥ 56 olduğundan doldurma ikinci bloğa taşar
    // (`top = 128`, `sp + 64`). Python hashlib ile de aynı.
    let s = sha256_satirlari();
    assert_eq!(
        s.get(2).map(String::as_str),
        Some("248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"),
        "56 baytlık girdinin özeti (üçüncü satır): {s:?}"
    );
    assert_eq!(s.len(), 3, "tam üç satır: {s:?}");
}

// ───────────────────────── Bitiş ölçütü: IndexHeader ─────────────────────────

#[test]
fn index_header_tampondan_okunur() {
    // Dosya { tur@0, baslik@4 (magic@4, version@8, count@12), ozet@16, imza@24 }; baytlar elle yazılır,
    // `*Dosya`, `*IndexHeader` ve `hs[1]`/`(hs + 1)` (adım 12) üzerinden okunur.
    proje_gecer("index_header");
}

#[test]
fn index_header_alanlardan_yazilir() {
    // Ters yön: alanlar yazılır, baytlar elle hesaplanmış ofsetlerden okunur; dolgular sıfır kalır.
    vaka_gecer("index_header", "yazma");
}

// ───────────────────────── Yerleşim ─────────────────────────

#[test]
fn yerlesim_sozlesme_s_ornegi() {
    // S { a: u8, b: u32, c: u16 } → a@0, b@4, c@8, boyut 12 (dizide ikinci eleman @12).
    proje_gecer("yerlesim");
}

#[test]
fn yerlesim_ic_ice_yapi() {
    // Dis { a: u8, ic: Ic { x: u8, y: u16 }, b: u8 } → ic@2, ic.y@4, b@6, boyut 8.
    vaka_gecer("yerlesim", "ic_ice");
}

#[test]
fn yerlesim_dizi_alani() {
    // D { a: u8, v: [u16; 3], b: u32 } → v@2 (dizi hizası eleman hizası), b@8, boyut 12.
    vaka_gecer("yerlesim", "dizi_alani");
}

#[test]
fn yerlesim_u8_sonrasi_u64_dolgusu() {
    // P { a: u8, b: u64 } → b@8, boyut 16.
    vaka_gecer("yerlesim", "dolgu_u64");
}

#[test]
fn yerlesim_boyut_hizaya_yuvarlanir() {
    // { u32, u8 } → 8; { u64, u8 } → 16; { u16, u8 } → 4; { u8, u8, u8 } → 3; { u8, *u8 } → 16.
    vaka_gecer("yerlesim", "yuvarlama");
}

#[test]
fn yerlesim_ileri_bildirim_ve_kendine_isaretci() {
    // A { k: u8, b: B } B'den önce tanımlı → b@4; Dugum { deger: u32, sonraki: *Dugum } → boyut 16.
    vaka_gecer("yerlesim", "ileri_bildirim");
}

// ───────────────────────── Erişim ─────────────────────────

#[test]
fn erisim_h_ve_p_ayni_adres() {
    // `h.b`/`p.b` ve `p.c`/`h.c` aynı belleği okuyup yazar; c@8.
    proje_gecer("erisim");
}

#[test]
fn erisim_yapi_alani() {
    vaka_gecer("erisim", "yapi_alani");
}

#[test]
fn erisim_isaretci_alani() {
    // `fn doldur(p: *S, …)` ile yazılan alanlar çağıranın yerelinde görünür; 1 + 40 + 2 = 43.
    vaka_gecer("erisim", "isaretci_alani");
}

#[test]
fn erisim_dizi_indeksi() {
    // a[i] adresi taban + 4i: a[3] @12, a[7] @28; u8 ve i32 indeks.
    vaka_gecer("erisim", "dizi_indeksi");
}

#[test]
fn erisim_isaretci_indeksi() {
    // `*u16` indeksi: p[2] @4, p[4] @8.
    vaka_gecer("erisim", "isaretci_indeksi");
}

#[test]
fn erisim_dizi_isaretcisi_indeksi() {
    // `*[u32; 4]` indeksi eleman `u32` verir: pa[3] @12.
    vaka_gecer("erisim", "dizi_isaretcisi_indeksi");
}

#[test]
fn erisim_zincir() {
    // a.b[3].c @ 4 + 3·8 + 4 = 32; b[3].t @28; b[0].c @8.
    vaka_gecer("erisim", "zincir");
}

#[test]
fn erisim_adres_alan() {
    // `&h.b` = &h + 4, `&h.c` = &h + 8.
    vaka_gecer("erisim", "adres_alan");
}

#[test]
fn erisim_adres_eleman() {
    // `&a[2]` = &a + 8 (`[u32; 5]`); r[1] = a[3].
    vaka_gecer("erisim", "adres_eleman");
}

#[test]
fn erisim_static_yapi_alani() {
    // `static g: S`: g.b @4; başka fonksiyondan yazılan değer okunur.
    vaka_gecer("erisim", "static_yapi_alani");
}

#[test]
fn erisim_sonuc_dogrudan_doner() {
    // Alan okuması ifade içinde: h.a + h.b = 2 + 40 = 42 (u8 + u32 → u32, @metal dönüşü word).
    let kaynak = "@metal\nstruct S { a: u8, b: u32 }\nfn main() {\n    let h: S\n    h.a = 2\n    h.b = 40\n    return h.a + h.b\n}\n";
    tur_kosar("metal", kaynak, 42, "2 + 40 = 42");
}

// ───────────────────────── Okuma/yazma genişliği ─────────────────────────

#[test]
fn genislik_her_tamsayi_turunde_alan() {
    // T { u8@0 i8@1 u16@2 i16@4 u32@8 i32@12 u64@16 i64@24 }; ham baytlar ikiye tümleyen:
    // −100 → 0x9C = 156, −30000 → 35536, −2·10^9 → 2294967296, −5 → 0xFF…FB.
    proje_gecer("genislik");
}

#[test]
fn genislik_isaretli_alanlar_negatif() {
    // i8/i16/i32 alan ve i16 eleman okuması işaretle genişler: `as word >> 63` = 1.
    vaka_gecer("genislik", "isaretli_negatif");
}

#[test]
fn genislik_yazma_komsu_alani_bozmaz() {
    // 0xFF ile dolu yapıda her alan yazımı yalnız kendi baytlarını değiştirir.
    vaka_gecer("genislik", "komsu_bozulmaz");
}

#[test]
fn genislik_i8_alan_dogrudan() {
    // h.b = −2 → as u8 = 0xFE = 254 (işaretle genişletilmiş −2'nin düşük baytı).
    let kaynak = "@metal\nstruct S { a: u8, b: i8 }\nfn main() {\n    let h: S\n    h.b = -2\n    return h.b as u8\n}\n";
    tur_kosar("metal", kaynak, 254, "i8 −2 as u8 = 254");
}

// ───────────────────────── İşaretçi ─────────────────────────

#[test]
fn isaretci_olcekleme() {
    // *u32 + 1 → 4, + 3 → 12, − 2 → geri 8; *u8 + 3 → 3; *u64 + 1 → 8; *S + 1 → 12.
    proje_gecer("isaretci");
}

#[test]
fn isaretci_karsilastirma() {
    vaka_gecer("isaretci", "karsilastirma");
}

#[test]
fn isaretci_donusumler() {
    // 0 → *u32; *[u8; 4] → *u8 (let ve argüman); *u8 → word; `as` ile işaretçi ↔ işaretçi/tamsayı.
    vaka_gecer("isaretci", "donusumler");
}

#[test]
fn isaretci_metalde_word_ortuk() {
    vaka_gecer("isaretci", "metal_word");
}

#[test]
fn isaretci_olcekleme_dogrudan() {
    // `[u32; 4]`'te p + 1 adresi p'den 4 fazla: (q as word) − (p as word) = 4.
    // @sys'te word → u64 dönüş `as` ister.
    let kaynak = "@sys\nfn main() -> u64 {\n    let a: [u32; 4]\n    let p: *u32 = &a\n    let q: *u32 = p + 1\n    return ((q as word) - (p as word)) as u64\n}\n";
    tur_kosar("sys", kaynak, 4, "*u32 + 1 → 4 bayt");
}

#[test]
fn isaretci_u8_u32_uyumsuz_red() {
    // `*u8` değer `*u32`'ye örtük geçmez: konum değer `p` (4:19), mesajda iki tür adı.
    let kaynak = "@sys\nfn main() -> u64 {\n    let p: *u8 = \"abc\"\n    let q: *u32 = p\n    return 0\n}\n";
    red("sys", kaynak, "4:19", &["*u8", "*u32"]);
}

#[test]
fn isaretci_u32_u8_uyumsuz_atama_red() {
    // Ters yön atamada: `*u32` → `*u8`; konum değer `q` (6:9).
    let kaynak = "@sys\nfn main() -> u64 {\n    let a: [u32; 2]\n    let q: *u32 = &a\n    let p: *u8 = \"x\"\n    p = q\n    return 0\n}\n";
    red("sys", kaynak, "6:9", &["*u32", "*u8"]);
}

#[test]
fn isaretci_uyumsuz_arguman_red() {
    // Dize (`*u8`) argüman `*u32` parametreye: konum argüman `"abc"` (6:14).
    let kaynak = "@sys\nfn f(p: *u32) -> u64 {\n    return 0\n}\nfn main() -> u64 {\n    return f(\"abc\")\n}\n";
    red("sys", kaynak, "6:14", &["*u8", "*u32"]);
}

#[test]
fn isaretci_dizi_isaretcisi_baska_ture_red() {
    // `*[u8; 4]` yalnız `*u8`'e iner; `*u32`'ye değil. Tür adı yazıldığı gibi: `*[u8; 4]`. Konum 5:19.
    let kaynak = "@sys\nfn main() -> u64 {\n    let a: [u8; 4]\n    let pa: *[u8; 4] = &a\n    let q: *u32 = pa\n    return 0\n}\n";
    red("sys", kaynak, "5:19", &["*[u8; 4]", "*u32"]);
}

#[test]
fn isaretci_farkli_tur_karsilastirma_red() {
    // Karşılaştırma yalnız aynı türden iki işaretçi arasında: konum ikili düğüm = sol `p` (6:8).
    let kaynak = "@sys\nfn main() -> u64 {\n    let a: [u32; 2]\n    let q: *u32 = &a\n    let p: *u8 = \"x\"\n    if p == q { return 1 }\n    return 0\n}\n";
    red("sys", kaynak, "6:8", &["*u8", "*u32"]);
}

#[test]
fn isaretci_carpma_red() {
    // `p + n`/`p - n` dışındaki aritmetik teşhis: `p * 2`, konum ikili düğüm = `p` (4:13).
    let kaynak = "@sys\nfn main() -> u64 {\n    let p: *u8 = \"abc\"\n    let q = p * 2\n    return 0\n}\n";
    red("sys", kaynak, "4:13", &[]);
}

// ───────────────────────── static ─────────────────────────

#[test]
fn statik_turlu_skaler() {
    // `static s: u32`: 70000 + 1 = 70001 başka fonksiyonda; `static n: i16` = −3 işaretle genişler.
    proje_gecer("statik");
}

#[test]
fn statik_u8_sarar() {
    // u8 static: 255 + 1 → 0.
    vaka_gecer("statik", "u8_sarma");
}

#[test]
fn statik_dizi_ve_yapi() {
    // tab[2] @4 (u16), Sayac.toplam @8; 10 + 20 + 30 = 60.
    vaka_gecer("statik", "dizi_ve_yapi");
}

#[test]
fn statik_skaler_dogrudan() {
    // `static s: u32` = 7; s + s = 14.
    let kaynak = "@metal\nstatic s: u32\nfn main() {\n    s = 7\n    return s + s\n}\n";
    tur_kosar("metal", kaynak, 14, "7 + 7 = 14");
}

// ───────────────────────── Yer ─────────────────────────

#[test]
fn yer_degersiz_skaler_sifir() {
    // `let x: u32` → 0; 0 + 5 = 5; `let y: i8` → 0 − 1 = −1.
    proje_gecer("yer");
}

#[test]
fn yer_yapi_ve_dizi_her_cagrida_sifir() {
    vaka_gecer("yer", "her_cagrida_sifir");
}

#[test]
fn yer_dongude_sifir() {
    vaka_gecer("yer", "dongude_sifir");
}

#[test]
fn yer_degersiz_skaler_dogrudan() {
    // `let x: u64` → 0; x + 3 = 3.
    tur_kosar("metal", "@metal\nfn main() {\n    let x: u64\n    return x + 3\n}\n", 3, "0 + 3 = 3");
}

// ───────────────────────── Katman ─────────────────────────

#[test]
fn katman_app_isaretci_aritmetigi_red() {
    // @app'te `s + 1` teşhis; konum ikili düğüm = sol `s` (4:18), mesajda `@app`.
    let kaynak = "@app\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    let t: *u8 = s + 1\n    return 0\n}\n";
    red("app", kaynak, "4:18", &["@app"]);
}

#[test]
fn katman_script_isaretci_eksi_red() {
    // @script de: `s - 1` teşhis (4:18). Mesajda katman adı geçer.
    let kaynak = "@script\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    let t: *u8 = s - 1\n    return 0\n}\n";
    red("script", kaynak, "4:18", &["@"]);
}

#[test]
fn katman_app_tamsayidan_isaretci_red() {
    // @app'te `x as *u8` teşhis; konum `cast` düğümü = tabanın başı `x` (4:18).
    let kaynak = "@app\nfn main() -> u64 {\n    let x: u64 = 5\n    let p: *u8 = x as *u8\n    return 0\n}\n";
    red("app", kaynak, "4:18", &["@app"]);
}

#[test]
fn katman_app_isaretciden_tamsayi_red() {
    // @app'te `s as u64` de teşhis (işaretçi → tamsayı); konum `s` (4:18).
    let kaynak = "@app\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    let n: u64 = s as u64\n    return n\n}\n";
    red("app", kaynak, "4:18", &["@app"]);
}

#[test]
fn katman_app_indeks_gecer() {
    // @app'te `s[1]` serbest: "abc"[1] = 'b' = 98 (u8 → u64 dönüş örtük).
    let kaynak = "@app\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    return s[1]\n}\n";
    tur_kosar("app", kaynak, 98, "\"abc\"[1] = 98");
}

#[test]
fn katman_app_alan_gecer() {
    // @app'te `p.b` serbest: 40 + 2 = 42.
    let kaynak = "@app\nstruct S { a: u8, b: u32 }\nfn main() -> u64 {\n    let h: S\n    let p: *S = &h\n    p.b = 40\n    h.a = 2\n    return p.b + h.a\n}\n";
    tur_kosar("app", kaynak, 42, "40 + 2 = 42");
}

#[test]
fn katman_sys_serbest() {
    // @sys'te `s + 1` ve `n as *u8` serbest: (s + 1)[0] = 'b' = 98, r[0] = 'c' = 99; 98 + 99 = 197.
    let kaynak = "@sys\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    let t: *u8 = s + 1\n    let n: u64 = (s as u64) + 2\n    let r: *u8 = n as *u8\n    return t[0] + r[0]\n}\n";
    tur_kosar("sys", kaynak, 197, "98 + 99 = 197 (u8 + u8 → u8 sığar)");
}

// ───────────────────────── Teşhisler ─────────────────────────

#[test]
fn teshis_bilinmeyen_alan() {
    // `h.zz`: S'de zz yok; konum `field` düğümü = `h` (5:12); mesajda alan ve yapı adı.
    let kaynak = "@metal\nstruct S { a: u8 }\nfn main() {\n    let h: S\n    return h.zz\n}\n";
    red("metal", kaynak, "5:12", &["zz", "S"]);
}

#[test]
fn teshis_bilinmeyen_alan_atamada() {
    // Atama hedefi `h.zz = 1` de: konum `h` (5:5).
    let kaynak = "@metal\nstruct S { a: u8 }\nfn main() {\n    let h: S\n    h.zz = 1\n    return 0\n}\n";
    red("metal", kaynak, "5:5", &["zz", "S"]);
}

#[test]
fn teshis_bilinmeyen_alan_isaretciyle() {
    // `*IndexHeader` üzerinden: mesajda yapı adı yazıldığı gibi `IndexHeader` (6:12).
    let kaynak = "@metal\nstruct IndexHeader { magic: u32 }\nfn main() {\n    let h: IndexHeader\n    let p: *IndexHeader = &h\n    return p.surum\n}\n";
    red("metal", kaynak, "6:12", &["surum", "IndexHeader"]);
}

#[test]
fn teshis_alan_erisimi_tamsayida() {
    // `x.a`, x: u32: konum `x` (4:12), mesajda tür adı.
    let kaynak = "@metal\nfn main() {\n    let x: u32 = 1\n    return x.a\n}\n";
    red("metal", kaynak, "4:12", &["u32"]);
}

#[test]
fn teshis_alan_erisimi_dizide() {
    // `d.a`, d: [u32; 64]: tür adı yazıldığı gibi `[u32; 64]` (4:12).
    let kaynak = "@metal\nfn main() {\n    let d: [u32; 64]\n    return d.a\n}\n";
    red("metal", kaynak, "4:12", &["[u32; 64]"]);
}

#[test]
fn teshis_indeks_tamsayida() {
    // `x[0]`, x: u32: konum `index` düğümü = `x` (4:12), mesajda tür adı.
    let kaynak = "@metal\nfn main() {\n    let x: u32 = 1\n    return x[0]\n}\n";
    red("metal", kaynak, "4:12", &["u32"]);
}

#[test]
fn teshis_indeks_yapida() {
    // `h[0]`, h: Kayit: konum `h` (5:12), mesajda yapı adı.
    let kaynak = "@metal\nstruct Kayit { a: u8 }\nfn main() {\n    let h: Kayit\n    return h[0]\n}\n";
    red("metal", kaynak, "5:12", &["Kayit"]);
}

#[test]
fn teshis_ayni_alan_iki_kez() {
    // `tekrar` iki kez: konum bildirim (`struct` kelimesi, 2:1), mesajda alan adı.
    let kaynak = "@metal\nstruct S {\n    tekrar: u8,\n    tekrar: u16\n}\nfn main() {\n    return 0\n}\n";
    red("metal", kaynak, "2:1", &["tekrar"]);
}

#[test]
fn teshis_bos_yapi() {
    // `struct Bos {}`: konum bildirim (2:1), mesajda yapı adı.
    let kaynak = "@metal\nstruct Bos {}\nfn main() {\n    return 0\n}\n";
    red("metal", kaynak, "2:1", &["Bos"]);
}

#[test]
fn teshis_yapi_adi_tekrari() {
    // İkinci `struct Ayni`: konum ikinci bildirim (3:1), mesajda ad.
    let kaynak = "@metal\nstruct Ayni { a: u8 }\nstruct Ayni { b: u16 }\nfn main() {\n    return 0\n}\n";
    red("metal", kaynak, "3:1", &["Ayni"]);
}

#[test]
fn teshis_kendini_degerle_iceren_yapi() {
    // `struct Kendi { a: u8, k: Kendi }`: konum bildirim (2:1), mesajda yapı adı.
    let kaynak = "@metal\nstruct Kendi { a: u8, k: Kendi }\nfn main() {\n    return 0\n}\n";
    red("metal", kaynak, "2:1", &["Kendi"]);
}

#[test]
fn teshis_kendini_dizide_iceren_yapi() {
    // `[Halka; 2]` alanı da değerle içermektir: konum 2:1.
    let kaynak = "@metal\nstruct Halka { d: [Halka; 2] }\nfn main() {\n    return 0\n}\n";
    red("metal", kaynak, "2:1", &["Halka"]);
}

#[test]
fn teshis_yapi_kopyalama_let() {
    // `let c = h`: yapı kopyalanmaz; konum değer `h` (5:13), mesaj işaretçi önerir.
    let kaynak = "@metal\nstruct S { a: u8 }\nfn main() {\n    let h: S\n    let c = h\n    return 0\n}\n";
    red("metal", kaynak, "5:13", &["işaretçi"]);
}

#[test]
fn teshis_dizi_atama() {
    // `a = b` iki dizi arasında: konum değer `b` (5:9), mesaj işaretçi önerir.
    let kaynak = "@metal\nfn main() {\n    let a: [u8; 4]\n    let b: [u8; 4]\n    a = b\n    return 0\n}\n";
    red("metal", kaynak, "5:9", &["işaretçi"]);
}

#[test]
fn teshis_yapi_degerle_parametre() {
    // `fn f(s: S)`: konum parametre adı `s` (3:6), mesaj işaretçi önerir.
    let kaynak = "@metal\nstruct S { a: u8 }\nfn f(s: S) {\n    return 0\n}\nfn main() {\n    return 0\n}\n";
    red("metal", kaynak, "3:6", &["işaretçi"]);
}

#[test]
fn teshis_dizi_degerle_parametre() {
    // `fn f(d: [u8; 4])`: konum parametre adı `d` (2:6).
    let kaynak = "@metal\nfn f(d: [u8; 4]) {\n    return 0\n}\nfn main() {\n    return 0\n}\n";
    red("metal", kaynak, "2:6", &["işaretçi"]);
}

// ───────────────────────── Dize ve argv ─────────────────────────

#[test]
fn dize_isaretci_u8() {
    // Dize literali `*u8`: "abc"[2] = 'c' = 99.
    tur_kosar("sys", "@sys\nfn main() -> u64 {\n    let s: *u8 = \"abc\"\n    return s[2]\n}\n", 99, "\"abc\"[2] = 99");
}

#[test]
fn argv_isaretci_u8() {
    // `argv(0) → *u8`: program yolunun ilk baytı sıfır değil → 1.
    tur_kosar("sys", "@sys\nfn main() -> u64 {\n    let a: *u8 = argv(0)\n    return a[0] != 0\n}\n", 1, "argv(0)[0] ≠ 0");
}

#[test]
fn dize_worde_ortuk() {
    // `*u8 → word` her katmanda örtük: load8("abc" + 1) = 'b' = 98.
    tur_kosar("sys", "@sys\nfn main() -> u64 {\n    let w: word = \"abc\"\n    return load8(w + 1)\n}\n", 98, "'b' = 98");
}

#[test]
fn dize_eski_load8_bozulmaz() {
    // Eski kullanım `load8("A")` @sys'te de geçer: 65 (u8 → u64 dönüş örtük).
    tur_kosar("sys", "@sys\nfn main() -> u64 {\n    return load8(\"A\")\n}\n", 65, "'A' = 65");
}

#[test]
fn dize_eski_kullanim_metalde() {
    // Türsüz @metal: load8("xyz") + len("xyz") = 120 + 3 = 123.
    tur_kosar("metal", "@metal\nfn main() {\n    return load8(\"xyz\") + len(\"xyz\")\n}\n", 123, "120 + 3 = 123");
}

#[test]
fn dize_u64_red() {
    // `*u8` → u64 örtük değil (yalnız word'e): konum değer (3:18), mesajda `*u8` ve `u64`.
    red("sys", "@sys\nfn main() -> u64 {\n    let u: u64 = \"abc\"\n    return u\n}\n", "3:18", &["*u8", "u64"]);
}

#[test]
fn argv_u32_isaretci_red() {
    // `argv(0)` `*u8`'dir, `*u32`'ye örtük geçmez (3:19).
    red("sys", "@sys\nfn main() -> u64 {\n    let q: *u32 = argv(0)\n    return 0\n}\n", "3:19", &["*u8", "*u32"]);
}

// ───────────────────────── Gerileme ─────────────────────────

/// Projeyi `liste` ile derler; ikiliyi döndürür.
fn derle(dir: &Path, liste: &str) -> Vec<u8> {
    liste_degistir(dir, liste);
    let o = komut("compile", dir);
    assert!(o.status.success() && o.stderr.is_empty(), "`{liste}` ile teşhissiz derlenmeli: {}", out(&o));
    let ad = dir.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::read(dir.join("target").join(ad)).unwrap()
}

/// İkiliyi çalıştırılabilir bir geçici dosyaya yazar; yolu döndürür.
fn ikili_yaz(b: &[u8]) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let yol = temp_dir("ikili").join("p");
    std::fs::write(&yol, b).unwrap();
    std::fs::set_permissions(&yol, std::fs::Permissions::from_mode(0o755)).unwrap();
    yol
}

#[test]
fn gerileme_bayt_ozdes_kontratsizla() {
    // M4-2'nin bayt özdeşliği programı: `[]` ile `[types, while, for]` hâlâ aynı ikili; çıkış 36.
    let a = derle(&kopyala("gerileme"), "[]");
    let b = derle(&kopyala("gerileme"), "[types, while, for]");
    assert_eq!(a, b, "türsüz programda `types` ikiliyi değiştirmemeli");
    let o = Command::new(ikili_yaz(&b)).output().unwrap();
    assert_eq!(o.status.code(), Some(36), "35 + 7 − 7 + 21 − 21 + 1 = 36 olmalı");
}

#[test]
fn gerileme_kullanilmayan_yapi_ikiliyi_degistirmez() {
    // Aynı program + kullanılmayan `struct`: bildirim silinir, ikili bildirimsiz olanla aynı.
    let a = derle(&kopyala("gerileme"), "[types, while, for]");
    let b = derle(&vaka("gerileme", "yapi_bildirimli"), "[types, while, for]");
    assert_eq!(a, b, "kullanılmayan yapı bildirimi ikiliye iz bırakmamalı");
}

#[test]
fn gerileme_m42_turlu_programi() {
    // `tests/m42/sarma/vakalar/u8.erkin`'in aynısı: u8 sarma denetimleri hâlâ 0 döner.
    vaka_gecer("gerileme", "turlu_m42");
}

// ───────────────────────── Kontratsız ─────────────────────────

#[test]
fn kontratsiz_struct_e0006() {
    // `contracts = []`: `struct` çekirdekte yok; E0006, konum kelime (2:1).
    let dir = yeni("metal", "[]", "@metal\nstruct S { a: u8 }\nfn main() {\n    return 0\n}\n");
    let e = teshis(&komut("check", &dir), &dir);
    assert!(e.contains("E0006") && e.contains("struct"), "E0006 ve `struct`: {e}");
    assert!(e.contains("p.erkin:2:1\n"), "konum 2:1: {e}");
}

#[test]
fn kontratsiz_alan_e0053() {
    // Kontratsız `x.a` E0053, konum taban `x` (4:12), `types` ipucu.
    let dir = yeni("metal", "[]", "@metal\nfn main() {\n    let x = 1\n    return x.a\n}\n");
    let e = teshis(&komut("check", &dir), &dir);
    assert!(e.contains("E0053") && e.contains("types"), "E0053 ve `types` ipucu: {e}");
    assert!(e.contains("p.erkin:4:12\n"), "konum 4:12: {e}");
}

#[test]
fn kontratsiz_indeks_e0053() {
    // Kontratsız `x[0]` E0053, konum taban `x` (4:12).
    let dir = yeni("metal", "[]", "@metal\nfn main() {\n    let x = 1\n    return x[0]\n}\n");
    let e = teshis(&komut("check", &dir), &dir);
    assert!(e.contains("E0053") && e.contains("p.erkin:4:12\n"), "E0053, konum 4:12: {e}");
}
