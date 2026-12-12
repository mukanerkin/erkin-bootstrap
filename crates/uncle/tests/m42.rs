//! M4-2 kör test takımı: `types` kontratının tamsayı kuralları, yalnız sözleşmeden
//! (`docs/superpowers/plans/m4-2/00-ortak.md`, "Tür kuralları" ve "Teşhisler") türetildi.
//! Kontrat görülmeden yazıldı; her beklenen değerin yanında elle yapılmış hesabı durur.
//!
//! İki düzen var:
//! - `tests/m42/<proje>/`: çok denetimli programlar. `vakalar/<ad>.erkin` projenin girişine
//!   kopyalanıp koşulur; program 0 döndürürse bütün denetimler doğrudur, n döndürürse n. denetim düştü.
//! - Satır içi kaynaklar: tek değerli ve teşhis testleri geçici bir `p` projesinde koşar
//!   (konum denetimleri `p.erkin:satır:sütun` bakar).
//!
//! Teşhis konumları çekirdeğin düğüm konumlarından gelir: ikili düğüm sol işlenenin başı,
//! tekli `-` işaretin kendisi, `param` düğümü fonksiyonun konumu (`fn` kelimesi).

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
    let d = std::env::temp_dir().join(format!("uncle-m42-{}-{}-{}", std::process::id(), n, tag));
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

/// `tests/m42/<ad>` projesini (cache/target hariç) geçici bir dizine kopyalar.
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
    rec(&root().join("tests/m42").join(ad), &to);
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
/// stderr denetimi olmasa 2 bekleyen bir test teşhisle yanlışlıkla geçerdi).
fn kosar(dir: &Path, beklenen: i32, gerekce: &str) {
    let o = komut("run", dir);
    assert!(o.stderr.is_empty(), "teşhis olmamalı ({gerekce}): {}", out(&o));
    assert_eq!(o.status.code(), Some(beklenen), "{gerekce}: {}", out(&o));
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

// ───────────────────────── Sarma ─────────────────────────

#[test]
fn sarma_proje_girisi() {
    // x: u8 = 0 − 1 → 255; y: i8 = 127 + 1 → −128 doğrulanır, 255 döner.
    kosar(&kopyala("sarma"), 255, "u8 0 − 1 = 255 olmalı (i8 denetimi düşerse 1)");
}

#[test]
fn sarma_u8() {
    vaka_gecer("sarma", "u8");
}

#[test]
fn sarma_u16() {
    vaka_gecer("sarma", "u16");
}

#[test]
fn sarma_u32() {
    vaka_gecer("sarma", "u32");
}

#[test]
fn sarma_i8() {
    vaka_gecer("sarma", "i8");
}

#[test]
fn sarma_i16() {
    vaka_gecer("sarma", "i16");
}

#[test]
fn sarma_i32() {
    vaka_gecer("sarma", "i32");
}

#[test]
fn sarma_64_bit_dokunulmaz() {
    vaka_gecer("sarma", "genis");
}

#[test]
fn sarma_atamada_da_kanonik() {
    // İnceleme odağı 1: `x = x - 1` u8'de 255, `y = y + 1` i8'de −128 (as u8 → 0x80 = 128).
    let kaynak = "@metal\nfn main() {\n    let x: u8 = 0\n    x = x - 1\n    let y: i8 = 127\n    y = y + 1\n    if x != 255 { return 1 }\n    return y as u8\n}\n";
    tur_kosar("metal", kaynak, 128, "y = 127 + 1 → −128; as u8 → 128");
}

// ───────────────────────── İşaretli ─────────────────────────

#[test]
fn isaretli_proje_girisi() {
    // `a > b` yanlış (−1 > 1), −7 / 2 = −3 → as u8 = 0xFD = 253.
    kosar(&kopyala("isaretli"), 253, "−7 / 2 = −3; as u8 → 253");
}

#[test]
fn isaretli_karsilastirma_i8() {
    vaka_gecer("isaretli", "kars_i8");
}

#[test]
fn isaretli_karsilastirma_i32() {
    vaka_gecer("isaretli", "kars_i32");
}

#[test]
fn isaretli_karsilastirma_i64() {
    vaka_gecer("isaretli", "kars_i64");
}

#[test]
fn isaretli_bolme_i8() {
    vaka_gecer("isaretli", "bolme_i8");
}

#[test]
fn isaretli_bolme_i32() {
    vaka_gecer("isaretli", "bolme_i32");
}

#[test]
fn isaretli_bolme_i64() {
    vaka_gecer("isaretli", "bolme_i64");
}

#[test]
fn isaretsiz_bolme_udiv() {
    vaka_gecer("isaretli", "bolme_isaretsiz");
}

#[test]
fn isaretli_sag_kaydirma_sar() {
    vaka_gecer("isaretli", "sag_kaydirma");
}

#[test]
fn isaretli_eksi_yedi_bolu_iki() {
    // İnceleme odağı 2: −7 / 2 = −3 (0xFD = 253), −7 % 2 = −1 (0xFF = 255); 253 + 255 = 508 → & 255 = 252.
    let kaynak = "@metal\nfn main() {\n    let a: i32 = -7\n    let q = a / 2\n    let r = a % 2\n    return (q as u8) + (r as u8)\n}\n";
    tur_kosar("metal", kaynak, 252, "(−3 as u8) + (−1 as u8) = 253 + 255 = 508 → u8'de 252");
}

// ───────────────────────── Kaydırma maskesi ─────────────────────────

#[test]
fn kaydirma_maskesi_u32_otuz_uc() {
    // 33 & 31 = 1 → 1 << 1 = 2 (maskesiz olsa 1 << 33 = 2^33 → & 0xFFFFFFFF = 0).
    tur_kosar("metal", "@metal\nfn main() {\n    let x: u32 = 1\n    return x << 33\n}\n", 2, "u32 1 << 33 → 2");
}

#[test]
fn kaydirma_maskesi_u32_otuz_iki() {
    // 32 & 31 = 0 → 1 (maskesiz olsa 2^32 → & 0xFFFFFFFF = 0).
    tur_kosar("metal", "@metal\nfn main() {\n    let x: u32 = 1\n    return x << 32\n}\n", 1, "u32 1 << 32 → 1");
}

#[test]
fn kaydirma_maskesi_u8_dokuz() {
    // 9 & 7 = 1 → 2 (maskesiz olsa 0x200 → & 0xFF = 0).
    tur_kosar("metal", "@metal\nfn main() {\n    let y: u8 = 1\n    return y << 9\n}\n", 2, "u8 1 << 9 → 2");
}

#[test]
fn kaydirma_maskesi_u16_on_yedi() {
    // 17 & 15 = 1 → 2 (maskesiz olsa 0x20000 → & 0xFFFF = 0).
    tur_kosar("metal", "@metal\nfn main() {\n    let y: u16 = 1\n    return y << 17\n}\n", 2, "u16 1 << 17 → 2");
}

#[test]
fn kaydirma_maskesi_sag_u8() {
    // 9 & 7 = 1 → 128 >> 1 = 64 (maskesiz olsa 128 >> 9 = 0).
    tur_kosar("metal", "@metal\nfn main() {\n    let y: u8 = 128\n    return y >> 9\n}\n", 64, "u8 128 >> 9 → 64");
}

#[test]
fn kaydirma_maskesi_sag_i8() {
    // 9 & 7 = 1 → sar(−128, 1) = −64 → as u8 = 0xC0 = 192 (maskesiz olsa sar(−128, 9) = −1 → 255).
    tur_kosar("metal", "@metal\nfn main() {\n    let y: i8 = -128\n    return (y >> 9) as u8\n}\n", 192, "i8 −128 >> 9 → −64 → 192");
}

#[test]
fn kaydirma_u64_cekirdek_maskesi() {
    // u64'te maske yazılmaz; çekirdek 64'e göre maskeler: 65 & 63 = 1 → 2.
    tur_kosar("metal", "@metal\nfn main() {\n    let y: u64 = 1\n    return y << 65\n}\n", 2, "u64 1 << 65 → 2");
}

// ───────────────────────── as ─────────────────────────

#[test]
fn as_tablosu() {
    kosar(&kopyala("donusum"), 0, "as tablosu: çıkış kodu düşen satırın numarası");
}

#[test]
fn as_sysde_word_donusumu() {
    // `as` için katman sınırı yok: @sys'te word 300 → u8 = 300 & 0xFF = 44; u8 → u64 örtük.
    let kaynak = "@sys\nfn main() -> u64 {\n    let w: word = 300\n    return w as u8\n}\n";
    tur_kosar("sys", kaynak, 44, "word 300 as u8 → 44");
}

#[test]
fn as_ust_uste_soldan() {
    // `-x as u32` = `(-x) as u32`: x: i8 = 1 → −1 → as u32 = 0xFFFFFFFF; >> 24 → 255.
    let kaynak = "@metal\nfn main() {\n    let x: i8 = 1\n    let y = -x as u32\n    return y >> 24\n}\n";
    tur_kosar("metal", kaynak, 255, "(−1 as u32) >> 24 = 255");
}

// ───────────────────────── Örtük dönüşüm: izin verilenler ─────────────────────────

#[test]
fn ortuk_isaretsiz_genisletme() {
    // u8 → u32: 200 + 200 = 400 u32'de taşmaz (u8 kalsa 144); 400 >> 4 = 25.
    let kaynak = "@metal\nfn main() {\n    let a: u8 = 200\n    let b: u32 = a\n    let c: u32 = b + b\n    return c >> 4\n}\n";
    tur_kosar("metal", kaynak, 25, "u8 → u32; 400 >> 4 = 25");
}

#[test]
fn ortuk_isaretli_genisletme() {
    // i8 → i64: −5 · 100 = −500 i64'te kalır; sar(−500, 8) = −2 → as u8 = 254 (i8 kalsa −500 → 12, 12 >> 8 = 0).
    let kaynak = "@metal\nfn main() {\n    let a: i8 = -5\n    let b: i64 = a\n    let c: i64 = b * 100\n    return (c >> 8) as u8\n}\n";
    tur_kosar("metal", kaynak, 254, "i8 → i64; (−500 >> 8) as u8 = 254");
}

#[test]
fn ortuk_isaretsizden_genis_isaretliye() {
    // u8 → i16: 255 i16'da 255; 255 − 256 = −1 → as u8 = 255. Sonra işaret denetimi: −1 < 0.
    let kaynak = "@metal\nfn main() {\n    let a: u8 = 255\n    let b: i16 = a\n    let c: i16 = b - 256\n    if c >= 0 { return 1 }\n    return c as u8\n}\n";
    tur_kosar("metal", kaynak, 255, "u8 → i16; 255 − 256 = −1 → 255");
}

#[test]
fn ortuk_her_tur_worde() {
    // i8 → word: −1 kanonik hepsi 1; word >> mantıksal: 0xFF…FF >> 56 = 255.
    let kaynak = "@metal\nfn main() {\n    let a: i8 = -1\n    let w: word = a\n    return w >> 56\n}\n";
    tur_kosar("metal", kaynak, 255, "i8 → word; >> 56 = 255");
}

#[test]
fn ortuk_metalde_word_turlu() {
    // @metal'de word → u8 örtük olur: 7 (sığan değer; sığmayanın anlamı sözleşmede yok).
    let kaynak = "@metal\nfn main() {\n    let w: word = 7\n    let u: u8 = w\n    return u\n}\n";
    tur_kosar("metal", kaynak, 7, "@metal word → u8 = 7");
}

#[test]
fn ortuk_ikili_genis_ture_cikar() {
    // u8 + u32 → u32: 255 + 1 = 256 sarmaz; 256 >> 8 = 1 (u8'de birleşse 0).
    let kaynak = "@metal\nfn main() {\n    let a: u8 = 255\n    let b: u32 = 1\n    let c = a + b\n    return c >> 8\n}\n";
    tur_kosar("metal", kaynak, 1, "u8 + u32 = u32 256; >> 8 = 1");
}

#[test]
fn ortuk_ikili_isaretli_genis() {
    // i8 + i32 → i32: −128 + −1 = −129; sar(−129, 8) = −1 → as u8 = 255 (i8'de sarsa 127 >> 8 = 0).
    let kaynak = "@metal\nfn main() {\n    let a: i8 = -128\n    let b: i32 = -1\n    let c = a + b\n    return (c >> 8) as u8\n}\n";
    tur_kosar("metal", kaynak, 255, "i8 + i32 = i32 −129; (>> 8) as u8 = 255");
}

#[test]
fn ortuk_ikili_isaretsiz_isaretli() {
    // u8 + i16 → i16: 200 + (−300) = −100 → as u8 = 156.
    let kaynak = "@metal\nfn main() {\n    let a: u8 = 200\n    let b: i16 = -300\n    let c = a + b\n    return c as u8\n}\n";
    tur_kosar("metal", kaynak, 156, "u8 + i16 = i16 −100; as u8 = 156");
}

#[test]
fn ortuk_metalde_word_obur_ture_uyar() {
    // @metal'de word + u8 → u8: 255 + 1 = 256 → & 0xFF = 0; 0 >> 8 = 0 (word kalsa 256 >> 8 = 1).
    let kaynak = "@metal\nfn main() {\n    let w: word = 255\n    let b: u8 = 1\n    let c = w + b\n    return (c >> 8) + 3\n}\n";
    tur_kosar("metal", kaynak, 3, "@metal word + u8 = u8 0; 0 + 3 = 3");
}

#[test]
fn ortuk_tursuz_let_ifadenin_turu() {
    // `let b = a` → u8; b + 100 = 300 → & 0xFF = 44.
    let kaynak = "@metal\nfn main() {\n    let a: u8 = 200\n    let b = a\n    let c = b + 100\n    return c\n}\n";
    tur_kosar("metal", kaynak, 44, "türsüz let u8 alır; 300 → 44");
}

// ───────────────────────── Örtük dönüşüm: reddedilenler ─────────────────────────

#[test]
fn ortuk_red_daraltma() {
    // u32 → u8 değer kaybettirir: teşhis, konum değer ifadesi `a` (4:17).
    red("metal", "@metal\nfn main() {\n    let a: u32 = 1\n    let b: u8 = a\n    return b\n}\n", "4:17", &["u32", "u8", "as"]);
}

#[test]
fn ortuk_red_isaret_degisimi() {
    // i8 → u16: işaretliden işaretsize örtük yol yok (kural 2 yalnız uN → iM verir). Konum 4:18.
    red("metal", "@metal\nfn main() {\n    let a: i8 = 1\n    let b: u16 = a\n    return b\n}\n", "4:18", &["i8", "u16", "as"]);
}

#[test]
fn ortuk_red_u32_i32() {
    // u32 → i32: aynı genişlikte işaretsizden işaretliye sığmaz (M > N değil). Konum 4:18.
    red("metal", "@metal\nfn main() {\n    let a: u32 = 1\n    let b: i32 = a\n    return b\n}\n", "4:18", &["u32", "i32", "as"]);
}

#[test]
fn ortuk_red_sysde_word_u64() {
    // Kural 4: word → T yalnız @metal'de; @sys'te teşhis. Konum 4:18.
    red("sys", "@sys\nfn main() -> u64 {\n    let w: word = 5\n    let u: u64 = w\n    return u\n}\n", "4:18", &["word", "u64", "as"]);
}

#[test]
fn ortuk_red_atama() {
    // `b = a` (u32 → u8) atamada da denetlenir; konum değer `a` (5:9).
    red("metal", "@metal\nfn main() {\n    let a: u32 = 1\n    let b: u8 = 0\n    b = a\n    return b\n}\n", "5:9", &["u32", "u8", "as"]);
}

#[test]
fn ortuk_red_ikili_birlesemez() {
    // u32 + i32: hiçbir yöne örtük dönüşüm yok; konum ikili düğüm = sol işlenen `a` (5:13).
    red("metal", "@metal\nfn main() {\n    let a: u32 = 1\n    let b: i32 = 2\n    let c = a + b\n    return c\n}\n", "5:13", &["u32", "i32"]);
}

#[test]
fn ortuk_red_karsilastirma_birlesemez() {
    // `==` iki tarafı da birleştirir: u8 ile i8 birleşemez; konum sol işlenen `a` (5:8).
    red("metal", "@metal\nfn main() {\n    let a: u8 = 1\n    let b: i8 = 1\n    if a == b { return 1 }\n    return 0\n}\n", "5:8", &["u8", "i8"]);
}

// ───────────────────────── Literal ─────────────────────────

#[test]
fn literal_u8_ust_sinir() {
    // 255 u8'e sığar.
    tur_kosar("metal", "@metal\nfn main() {\n    let x: u8 = 255\n    return x\n}\n", 255, "u8 = 255");
}

#[test]
fn literal_u8_256_red() {
    // 256 > 255: teşhis literalde (3:17).
    red("metal", "@metal\nfn main() {\n    let x: u8 = 256\n    return x\n}\n", "3:17", &["256", "u8"]);
}

#[test]
fn literal_i8_alt_sinir() {
    // `-128` tekli `-` ile birlikte değerlendirilir: i8'e sığar; as u8 → 0x80 = 128.
    tur_kosar("metal", "@metal\nfn main() {\n    let y: i8 = -128\n    return y as u8\n}\n", 128, "i8 = −128; as u8 → 128");
}

#[test]
fn literal_i8_eksi_129_red() {
    // −129 < −128: teşhis `-literal`in başında, yani `-` işaretinde (3:17).
    red("metal", "@metal\nfn main() {\n    let y: i8 = -129\n    return y\n}\n", "3:17", &["-129", "i8"]);
}

#[test]
fn literal_i8_128_red() {
    // 128 > 127: teşhis (3:17).
    red("metal", "@metal\nfn main() {\n    let y: i8 = 128\n    return y\n}\n", "3:17", &["128", "i8"]);
}

#[test]
fn literal_u8_eksi_bir_red() {
    // −1 işaretsiz türe sığmaz: teşhis `-` işaretinde (3:17).
    red("metal", "@metal\nfn main() {\n    let z: u8 = -1\n    return z\n}\n", "3:17", &["-1", "u8"]);
}

#[test]
fn literal_onaltilik_u32_olur() {
    // 0xFFFFFFFF = 2^32 − 1 u32'ye sığar: (a >> 28) + (a & 15) = 15 + 15 = 30.
    let kaynak = "@metal\nfn main() {\n    let a: u32 = 0xFFFFFFFF\n    return (a >> 28) + (a & 15)\n}\n";
    tur_kosar("metal", kaynak, 30, "0xFFFFFFFF u32: 15 + 15 = 30");
}

#[test]
fn literal_onaltilik_i32_red() {
    // 0xFFFFFFFF = 4294967295 > 2^31 − 1: i32'ye sığmaz (3:18). Değerin yazılışı (ondalık/onaltılık) serbest.
    let e = red("metal", "@metal\nfn main() {\n    let b: i32 = 0xFFFFFFFF\n    return b\n}\n", "3:18", &["i32"]);
    assert!(
        e.contains("4294967295") || e.contains("0xFFFFFFFF") || e.contains("0xffffffff"),
        "mesaj literal değerini içermeli: {e}"
    );
}

#[test]
fn literal_i64_en_kucuk() {
    // −9223372036854775808 = −2^63 i64'e sığar (2^63 tek başına i64'e sığmasa da `-literal` birlikte değerlendirilir);
    // −2^63 >> 56 (sar) = −128 → as u8 = 128.
    let kaynak = "@metal\nfn main() {\n    let m: i64 = -9223372036854775808\n    return (m >> 56) as u8\n}\n";
    tur_kosar("metal", kaynak, 128, "−2^63 >> 56 = −128 → 128");
}

#[test]
fn literal_baglamsiz_u64() {
    // Bağlamsız literal u64: `let a = 300` → u64, `let b: u8 = a` daraltma teşhisi (4:17).
    red("metal", "@metal\nfn main() {\n    let a = 300\n    let b: u8 = a\n    return b\n}\n", "4:17", &["u64", "u8", "as"]);
}

// ───────────────────────── Karşılaştırma sonucu ─────────────────────────

#[test]
fn karsilastirma_sonucu_sysde_as_istemez() {
    // `a < 3` literal türünde: u64 dönüşe `as` istemeden sığar. f(2) + f(5) = 1 + 0 = 1.
    let kaynak = "@sys\nfn f(a: u32) -> u64 {\n    return a < 3\n}\nfn main() -> u64 {\n    return f(2) + f(5)\n}\n";
    tur_kosar("sys", kaynak, 1, "f(2) = 1, f(5) = 0");
}

#[test]
fn mantiksal_sonuc_dar_ture_sigar() {
    // `&&` sonucu literal türünde: u8 dönüşe sığar. g(5) = 1, g(−5) = 0 → u8 + u8 = 1.
    let kaynak = "@sys\nfn g(a: i32) -> u8 {\n    return a > 0 && a < 10\n}\nfn main() -> u64 {\n    return g(5) + g(-5)\n}\n";
    tur_kosar("sys", kaynak, 1, "g(5) + g(−5) = 1 + 0");
}

// ───────────────────────── Yerleşikler ─────────────────────────

#[test]
fn yerlesik_load8_u8() {
    // load8 → u8: x + 100 = 200 + 100 = 300 u8'de sarar → 44.
    let kaynak = "@metal\nstatic b[8]\nfn main() {\n    store8(b, 200)\n    let x: u8 = load8(b)\n    let y: u8 = x + 100\n    return y\n}\n";
    tur_kosar("metal", kaynak, 44, "load8 u8: 300 → 44");
}

#[test]
fn yerlesik_load8_i8_red() {
    // u8 → i8 örtük değil (aynı genişlik): teşhis değer ifadesinde `load8(b)` (4:17).
    red("metal", "@metal\nstatic b[8]\nfn main() {\n    let y: i8 = load8(b)\n    return y\n}\n", "4:17", &["u8", "i8", "as"]);
}

#[test]
fn yerlesik_load16_u16() {
    // load16 → u16: u32'ye genişler (izinli); u8'e daralmaz.
    let kaynak = "@metal\nstatic b[8]\nfn main() {\n    store16(b, 0x1234)\n    let x: u32 = load16(b)\n    return x >> 8\n}\n";
    tur_kosar("metal", kaynak, 0x12, "load16 0x1234 >> 8 = 0x12 = 18");
    red("metal", "@metal\nstatic b[8]\nfn main() {\n    let y: u8 = load16(b)\n    return y\n}\n", "4:17", &["u16", "u8", "as"]);
}

#[test]
fn yerlesik_syscall_i64() {
    // syscall → i64: getpid (39) pozitif; `r > 0` → 1.
    let kaynak = "@metal\nfn main() {\n    let r: i64 = syscall(39)\n    return r > 0\n}\n";
    tur_kosar("metal", kaynak, 1, "getpid > 0");
}

#[test]
fn yerlesik_syscall_u64_red() {
    // i64 → u64 örtük değil (işaret değişimi), @metal'de de: teşhis (3:18).
    red("metal", "@metal\nfn main() {\n    let r: u64 = syscall(39)\n    return r\n}\n", "3:18", &["i64", "u64", "as"]);
}

#[test]
fn yerlesik_argc_u64() {
    // argc → u64: u8'e daralmaz (word olsaydı @metal'de geçerdi): teşhis (3:17).
    red("metal", "@metal\nfn main() {\n    let n: u8 = argc()\n    return n\n}\n", "3:17", &["u64", "u8", "as"]);
}

#[test]
fn yerlesik_len_u64() {
    // len → u64: u32'ye daralmaz: teşhis (3:18).
    red("metal", "@metal\nfn main() {\n    let l: u32 = len(\"abc\")\n    return l\n}\n", "3:18", &["u64", "u32", "as"]);
}

#[test]
fn yerlesik_udiv_word() {
    // udiv → word: @metal'de u8'e örtük olur (7 / 2 = 3); @sys'te u64'e `as` ister.
    tur_kosar("metal", "@metal\nfn main() {\n    let q: u8 = udiv(7, 2)\n    return q\n}\n", 3, "udiv(7, 2) = 3");
    red("sys", "@sys\nfn main() -> u64 {\n    let q: u64 = udiv(7, 2)\n    return q\n}\n", "3:18", &["word", "u64", "as"]);
}

#[test]
fn yerlesik_argv_word() {
    // argv → `*u8` (M4-3; M4-2'de word'dü): @sys'te u64'e `as` ister (3:18).
    red("sys", "@sys\nfn main() -> u64 {\n    let a: u64 = argv(0)\n    return a\n}\n", "3:18", &["*u8", "u64", "as"]);
}

#[test]
fn yerlesik_adres_word() {
    // `&x` → `*u64` (M4-3; M4-2'de word'dü): @sys'te u64'e `as` ister (4:18).
    red("sys", "@sys\nfn main() -> u64 {\n    let x: u64 = 1\n    let p: u64 = &x\n    return p\n}\n", "4:18", &["*u64", "u64", "as"]);
}

#[test]
fn yerlesik_dize_word() {
    // Dize literali → `*u8` (M4-3; M4-2'de word'dü): @sys'te u64'e `as` ister (3:18).
    red("sys", "@sys\nfn main() -> u64 {\n    let s: u64 = \"abc\"\n    return 0\n}\n", "3:18", &["*u8", "u64", "as"]);
}

#[test]
fn yerlesik_tampon_word() {
    // `let t[8]` tamponunun adı word: @sys'te u64'e `as` ister (4:18).
    red("sys", "@sys\nfn main() -> u64 {\n    let t[8]\n    let a: u64 = t\n    return a\n}\n", "4:18", &["word", "u64", "as"]);
}

#[test]
fn yerlesik_argumanlari_her_turu_alir() {
    // store8'in değeri i8 olabilir: −1 → düşük bayt 0xFF; load8 sıfırla genişletir → 255.
    let kaynak = "@sys\nstatic b[8]\nfn main() -> u64 {\n    let v: i8 = -1\n    store8(b, v)\n    return load8(b)\n}\n";
    tur_kosar("sys", kaynak, 255, "store8(i8 −1) → load8 = 255");
}

// ───────────────────────── Çağrılar ─────────────────────────

#[test]
fn cagri_arguman_red() {
    // u32 argüman u8 parametreye daralmaz: konum argüman `x` (7:14).
    let kaynak = "@metal\nfn f(a: u8) {\n    return a\n}\nfn main() {\n    let x: u32 = 5\n    return f(x)\n}\n";
    red("metal", kaynak, "7:14", &["u32", "u8", "as"]);
}

#[test]
fn cagri_arguman_literal_sigmaz() {
    // 256 u8 parametreye sığmaz: literal teşhisi, konum argüman (6:14).
    let kaynak = "@metal\nfn f(a: u8) {\n    return a\n}\nfn main() {\n    return f(256)\n}\n";
    red("metal", kaynak, "6:14", &["256", "u8"]);
}

#[test]
fn cagri_arguman_genisler() {
    // u8 → u32 parametre: g(255) = 255 + 1 = 256 (u32'de sarmaz); 256 >> 8 = 1.
    let kaynak = "@metal\nfn g(a: u32) -> u32 {\n    return a + 1\n}\nfn main() {\n    let x: u8 = 255\n    return g(x) >> 8\n}\n";
    tur_kosar("metal", kaynak, 1, "g(255) = 256; >> 8 = 1");
}

#[test]
fn cagri_donus_red() {
    // u32 değer u8 dönüşe daralmaz: konum dönüş ifadesi `x` (4:12).
    let kaynak = "@metal\nfn h() -> u8 {\n    let x: u32 = 300\n    return x\n}\nfn main() {\n    return h()\n}\n";
    red("metal", kaynak, "4:12", &["u32", "u8", "as"]);
}

#[test]
fn cagri_donus_turu_kullanilir() {
    // k() u8 döner: k() + k() = 400 u8'de sarar → 144.
    let kaynak = "@metal\nfn k() -> u8 {\n    return 200\n}\nfn main() {\n    let a = k() + k()\n    return a\n}\n";
    tur_kosar("metal", kaynak, 144, "200 + 200 = 400 → & 0xFF = 144");
}

#[test]
fn cagri_tursuz_metal_word_doner() {
    // Türsüz @metal fonksiyonu word döner, word → i8 @metal'de örtük; türlü argüman word parametreye geçer.
    // x = 5, z = w(−1) = −1 → x + z = 4.
    let kaynak = "@metal\nfn w(a) {\n    return a\n}\nfn main() {\n    let x: i8 = w(5)\n    let y: i64 = -1\n    let z: i8 = w(y)\n    return x + z\n}\n";
    tur_kosar("metal", kaynak, 4, "5 + (−1) = 4");
}

#[test]
fn cagri_sysde_word_donus_red() {
    // @sys'te word (udiv sonucu) u64 dönüşe örtük geçmez: konum dönüş ifadesi `udiv(a, 2)` (3:12).
    let kaynak = "@sys\nfn f(a: u64) -> u64 {\n    return udiv(a, 2)\n}\nfn main() -> u64 {\n    return f(8)\n}\n";
    red("sys", kaynak, "3:12", &["word", "u64", "as"]);
}

// ───────────────────────── Katman ─────────────────────────

const TURSUZ_TOPLA: &str = "fn topla(birinci, ikinci) {\n    return birinci + ikinci\n}\n";

#[test]
fn katman_tursuz_fonksiyon_metalde_gecer() {
    // @metal: türsüz parametre ve dönüş word; 2 + 3 = 5.
    let kaynak = format!("@metal\n{TURSUZ_TOPLA}fn main() {{\n    return topla(2, 3)\n}}\n");
    tur_kosar("metal", &kaynak, 5, "topla(2, 3) = 5");
}

#[test]
fn katman_tursuz_fonksiyon_sysde_red() {
    // Aynı fonksiyon @sys'te: parametre ya da dönüş teşhisi (hangisinin önce geldiği sözleşmede yok).
    // Kontrat önce dönüşü denetler: konum fonksiyon (2:1). Parametre konumu artık adın kendisidir.
    let kaynak = format!("@sys\n{TURSUZ_TOPLA}fn main() -> u64 {{\n    return topla(2, 3)\n}}\n");
    let e = red("sys", &kaynak, "2:1", &[]);
    let param = (e.contains("birinci") || e.contains("ikinci")) && e.contains("tür");
    let donus = e.contains("topla") && e.contains("dönüş");
    assert!(param || donus, "parametre (ad ve \"tür\") ya da dönüş (fonksiyon adı ve \"dönüş\") teşhisi: {e}");
}

#[test]
fn katman_sysde_tursuz_parametre() {
    // Yalnız `ikinci` türsüz: parametre teşhisi, konum parametrenin adı (2:18). PM kararıyla
    // `param` düğümü kendi konumunu taşır; eski "2:1" beklentisi alt dize olarak "2:18"e uyuyordu.
    let kaynak = "@sys\nfn topla(a: u64, ikinci) -> u64 {\n    return a\n}\nfn main() -> u64 {\n    return topla(2, 3)\n}\n";
    red("sys", kaynak, "2:18", &["ikinci", "tür"]);
}

#[test]
fn katman_sysde_tursuz_donus() {
    // Parametreler türlü, dönüş yazılmamış: dönüş teşhisi, konum fonksiyon (2:1).
    let kaynak = "@sys\nfn topla(a: u64, b: u64) {\n    return a + b\n}\nfn main() -> u64 {\n    topla(2, 3)\n    return 0\n}\n";
    red("sys", kaynak, "2:1", &["topla", "dönüş"]);
}

#[test]
fn katman_sysde_main_donus_zorunlu() {
    // `main` dahil: @sys'te `fn main()` dönüş türsüz → teşhis (2:1).
    red("sys", "@sys\nfn main() {\n    return 0\n}\n", "2:1", &["main", "dönüş"]);
}

#[test]
fn katman_appte_main_donus_zorunlu() {
    // @app de @sys gibi: dönüş türü zorunlu (2:1).
    red("app", "@app\nfn main() {\n    return 0\n}\n", "2:1", &["main", "dönüş"]);
}

#[test]
fn katman_scriptte_parametre_zorunlu() {
    // @script de: türsüz parametre teşhis. Konum parametrenin adı (2:6): PM kararıyla
    // `param` düğümü kendi konumunu taşır (M4-2, `FnDef.param_spans`).
    let kaynak = "@script\nfn f(sayi) -> u64 {\n    return 1\n}\nfn main() -> u64 {\n    return f(1)\n}\n";
    red("script", kaynak, "2:6", &["sayi", "tür"]);
}

#[test]
fn katman_sysde_turlu_program_gecer() {
    // @sys'te her şey türlü: 2 + 3 = 5.
    let kaynak = "@sys\nfn topla(a: u64, b: u64) -> u64 {\n    return a + b\n}\nfn main() -> u64 {\n    return topla(2, 3)\n}\n";
    tur_kosar("sys", kaynak, 5, "@sys topla(2, 3) = 5");
}

#[test]
fn katman_dosya_satiri_belirler() {
    // Config `app` olsa da dosya `@metal`: türsüz main geçer (meta.layer() dosyanın katmanı). 7 döner.
    tur_kosar("app", "@metal\nfn main() {\n    return 7\n}\n", 7, "@metal dosyada türsüz main = 7");
}

// ───────────────────────── Bilinmeyen tür adı ─────────────────────────

#[test]
fn bilinmeyen_tur_u33() {
    // `u33` tür listesinde yok: konum tür işareti (3:12).
    red("metal", "@metal\nfn main() {\n    let x: u33 = 1\n    return x\n}\n", "3:12", &["u33"]);
}

#[test]
fn bilinmeyen_tur_isaretci() {
    // `*u8` M4-3'te geçerli; işaretçinin içindeki bilinmeyen ad teşhis, konum ad (3:13).
    red("metal", "@metal\nfn main() {\n    let p: *u33 = 0\n    return p\n}\n", "3:13", &["u33"]);
}

#[test]
fn bilinmeyen_tur_dizi() {
    // `[u8; 4]` M4-3'te geçerli; dizinin içindeki bilinmeyen ad teşhis, konum ad (3:13).
    red("metal", "@metal\nfn main() {\n    let d: [u33; 4] = 0\n    return d\n}\n", "3:13", &["u33"]);
}

#[test]
fn bilinmeyen_tur_parametrede() {
    // Parametre türü `u33`: konum tür işareti (2:9).
    red("metal", "@metal\nfn f(a: u33) {\n    return a\n}\nfn main() {\n    return f(1)\n}\n", "2:9", &["u33"]);
}

#[test]
fn bilinmeyen_tur_donuste() {
    // Dönüş türü `i128`: konum tür işareti (2:11).
    red("metal", "@metal\nfn f() -> i128 {\n    return 1\n}\nfn main() {\n    return f()\n}\n", "2:11", &["i128"]);
}

// ───────────────────────── Adlar ─────────────────────────

#[test]
fn tanimsiz_ad_cekirdege_kalir() {
    // Tanımsız ad word sayılır (@metal'de u8'e örtük olur); teşhis çekirdeğin E0007'si, kendi konumunda (3:17).
    let dir = yeni("metal", "[types]", "@metal\nfn main() {\n    let x: u8 = yok\n    return x\n}\n");
    let e = teshis(&komut("check", &dir), &dir);
    assert!(e.contains("E0007") && e.contains("p.erkin:3:17"), "tanımsız ad E0007, konum 3:17: {e}");
}

// ───────────────────────── Döngülerle ─────────────────────────

#[test]
fn turlu_while_sarar() {
    // i: u8 250'den başlar, 255'ten sonra 0'a sarar; 4'te durur: 250→…→255→0→…→4 = 10 adım.
    let kaynak = "@metal\nfn main() {\n    let i: u8 = 250\n    let n: u64 = 0\n    while i != 4 {\n        i = i + 1\n        n = n + 1\n    }\n    return n\n}\n";
    kosar(&yeni("metal", "[types, while, for]", kaynak), 10, "u8 250 → 4 sararak 10 adım");
}

#[test]
fn turlu_for_uretilen_adlar() {
    // `for`un ürettiği `i` ve `$` adları türsüz let: literal türü u64; s: u64 += i → 0 + … + 9 = 45.
    let kaynak = "@metal\nfn main() {\n    let s: u64 = 0\n    for i in 0..10 {\n        s = s + i\n    }\n    return s\n}\n";
    kosar(&yeni("metal", "[types, while, for]", kaynak), 45, "0 + … + 9 = 45");
}

// ───────────────────────── Bayt özdeşliği ─────────────────────────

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
fn bayt_ozdes_kontratsizla() {
    // Türsüz, label/goto döngülü, çağrılı program: `[]` ile `[types, while, for]` aynı ikili.
    let a = derle(&kopyala("bayt_ozdes"), "[]");
    let b = derle(&kopyala("bayt_ozdes"), "[types, while, for]");
    assert_eq!(a, b, "türsüz programda `types` ikiliyi değiştirmemeli");
    let o = Command::new(ikili_yaz(&b)).output().unwrap();
    assert_eq!(o.status.code(), Some(36), "35 + 7 − 7 + 21 − 21 + 1 = 36 olmalı");
}

#[test]
fn bayt_ozdes_dongulerle() {
    // while/for ve çağrı: `[while, for]` ile `[types, while, for]` aynı ikili.
    let a = derle(&vaka("bayt_ozdes", "donguler"), "[while, for]");
    let b = derle(&vaka("bayt_ozdes", "donguler"), "[types, while, for]");
    assert_eq!(a, b, "türsüz döngülerde `types` ikiliyi değiştirmemeli");
    let o = Command::new(ikili_yaz(&b)).output().unwrap();
    assert_eq!(o.status.code(), Some(65), "45 + 20 = 65 olmalı");
}

// ───────────────────────── Kontratsız ─────────────────────────

#[test]
fn kontratsiz_tur_isareti_e0052() {
    // `contracts = []`: M4-1 davranışı korunur; `-> u64` E0052, konum tür (2:14), `types` ipucu.
    let dir = yeni("sys", "[]", "@sys\nfn main() -> u64 {\n    return 0\n}\n");
    let e = teshis(&komut("check", &dir), &dir);
    assert!(e.contains("E0052") && e.contains("types"), "E0052 ve `types` ipucu: {e}");
    assert!(e.contains("p.erkin:2:14"), "konum dönüş türü (2:14): {e}");
}

#[test]
fn kontratsiz_let_turu_e0052() {
    // Türlü `let` kontratsız E0052 (3. satır).
    let dir = yeni("metal", "[]", "@metal\nfn main() {\n    let x: u8 = 1\n    return x\n}\n");
    let e = teshis(&komut("check", &dir), &dir);
    assert!(e.contains("E0052") && e.contains("types") && e.contains("p.erkin:3:"), "E0052, ipucu, 3. satır: {e}");
}

#[test]
fn kontratsiz_as_e0053() {
    // `as` kontratsız E0053 (3. satır).
    let dir = yeni("metal", "[]", "@metal\nfn main() {\n    let x = 5 as u8\n    return x\n}\n");
    let e = teshis(&komut("check", &dir), &dir);
    assert!(e.contains("E0053") && e.contains("as") && e.contains("p.erkin:3:"), "E0053 ve 3. satır: {e}");
}
