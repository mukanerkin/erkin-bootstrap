//! M5 uçtan uca takımı: çok dosyalı projeler ve ilk değerli `static`
//! (`docs/superpowers/specs/m5-thomas-hazirlik.md` §1, bitiş ölçütü).
//!
//! Projeler `tests/m5/<proje>/` altında durur; her sınama projeyi (cache/target hariç) geçici bir
//! dizine kopyalayıp `uncle`'ı orada koşturur:
//! - `uc_dosya`: `use`, `pub`, aynı adlı özel `fn`/`static`, `@metal` + `@sys`, başka dosyanın
//!   `pub struct`'ı.
//! - `sha256_bolunmus`: `tests/m43/sha256`'nın üç dosyaya bölünmüş hâli; K tablosu ilk değerli.
//! - `gorunurluk/<vaka>/`: her teşhis kodu için ayrı bir küçük proje.
//! - `test_use`: `tests/ozet_test.erkin` `use ozet` ile `pub` fonksiyonları sınar.
//! - `tip_katman`: dosya başına katman; `vakalar/sistem.erkin` türsüz parametreli `@sys` dosyası.
//!
//! Teşhis konumları kaynaktan elle sayıldı ve her vakanın giriş dosyasındaki yorumda yazılı.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Depo kökü (`crates/uncle` iki seviye yukarıda).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m5-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("depo kökünde contracts/ olmalı")
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// Kurulum dizini depodaki `contracts/`; kullanıcı dizini boş bir geçici dizin.
fn komut(alt: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts_dir())
        .env("ERKIN_HOME", home)
        .arg(alt)
        .arg(dir)
        .output()
        .unwrap()
}

/// `tests/m5/<yol>` projesini (cache/target hariç) geçici bir dizine kopyalar. Kopyanın adı
/// yolun son parçasıdır (giriş dosyası `src/<ad>.erkin`).
fn kopyala(yol: &str) -> PathBuf {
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
    let ad = Path::new(yol).file_name().unwrap().to_str().unwrap().to_string();
    let to = temp_dir(&ad).join(&ad);
    rec(&root().join("tests/m5").join(yol), &to);
    to
}

/// `uncle run`: çıkış `beklenen` olmalı ve stderr boş kalmalı. stdout döner.
fn kosar(dir: &Path, beklenen: i32, gerekce: &str) -> String {
    let o = komut("run", dir);
    assert!(o.stderr.is_empty(), "teşhis olmamalı ({gerekce}): {}", out(&o));
    assert_eq!(o.status.code(), Some(beklenen), "{gerekce}: {}", out(&o));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

/// `uncle compile` teşhis vermeli: çıkış 2, stdout boş, çıktı dosyası yazılmamış. stderr döner.
fn teshis(dir: &Path) -> String {
    let o = komut("compile", dir);
    assert_eq!(o.status.code(), Some(2), "teşhis bekleniyordu: {}", out(&o));
    assert!(o.stdout.is_empty(), "teşhiste stdout boş olmalı: {}", out(&o));
    assert!(!dir.join("target").exists(), "teşhiste çıktı yazılmamalı");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// `gorunurluk/<vaka>` projesinin teşhisi: kod ve tam `--> <kopya>/src/<yer>` satırı.
fn gorunurluk(vaka: &str, kod: &str, yer: &str) -> String {
    let dir = kopyala(&format!("visibility/{vaka}"));
    let err = teshis(&dir);
    assert!(err.starts_with(&format!("error[{kod}]")), "{vaka}: {kod} bekleniyordu: {err}");
    let want = format!("  --> {}/src/{yer}\n", dir.display());
    assert!(err.contains(&want), "{vaka}: konum `{want}` bekleniyordu: {err}");
    err
}

// ───────────────────────── Bitiş ölçütü 1: üç dosya ─────────────────────────

#[test]
fn uc_dosya_dogru_cikar() {
    // nokta_deger() = yardimci(20) = 21 (@metal), hesap_deger(&n) = 7*2 + 3 + 4 = 21 (@sys),
    // girişin yardimci(0) = 0: 42. Üç `yardimci` ve iki `sayac` birbirine karışırsa sonuç değişir.
    kosar(&kopyala("three_files"), 42, "üç dosyalı proje 42 ile çıkmalı");
}

#[test]
fn uc_dosya_check_gecer() {
    let o = komut("check", &kopyala("three_files"));
    assert_eq!(o.status.code(), Some(0), "check geçmeli: {}", out(&o));
    assert!(String::from_utf8_lossy(&o.stdout).starts_with("ok: three_files"), "{}", out(&o));
}

// ───────────────────────── Bitiş ölçütü 2: bölünmüş SHA-256 ─────────────────────────

#[test]
fn sha256_bolunmus_uc_ozet() {
    // FIPS 180-4 Ek B'deki özetler; `tests/m43/sha256` ile aynı üç satır.
    let s = kosar(&kopyala("sha256_split"), 0, "sha256_bolunmus 0 ile çıkmalı");
    assert_eq!(
        s,
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n\
         e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855\n\
         248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1\n",
        "bölünmüş SHA-256 aynı üç özeti basmalı"
    );
}

#[test]
fn sha256_bolunmus_m43_ile_ayni_cikti() {
    let m43 = root().join("tests/m43/sha256");
    let tmp = temp_dir("m43sha").join("sha256");
    std::fs::create_dir_all(tmp.join("src")).unwrap();
    for f in ["config.erkin", "sha256.erkin"] {
        std::fs::copy(m43.join("src").join(f), tmp.join("src").join(f)).unwrap();
    }
    let a = kosar(&tmp, 0, "m43 sha256");
    let b = kosar(&kopyala("sha256_split"), 0, "sha256_split");
    assert_eq!(a, b, "bölünmüş program tek dosyalı M4 programıyla aynı çıktıyı vermeli");
}

/// ELF64 başlığından giriş adresi ve program başlıkları: (p_type, p_flags, p_vaddr, p_filesz, p_memsz).
fn elf(dosya: &[u8]) -> (u64, Vec<(u32, u32, u64, u64, u64)>) {
    let u16_ = |o: usize| u16::from_le_bytes([dosya[o], dosya[o + 1]]) as usize;
    let u32_ = |o: usize| u32::from_le_bytes(dosya[o..o + 4].try_into().unwrap());
    let u64_ = |o: usize| u64::from_le_bytes(dosya[o..o + 8].try_into().unwrap());
    let (phoff, phentsize, phnum) = (u64_(0x20) as usize, u16_(0x36), u16_(0x38));
    let ph = (0..phnum)
        .map(|i| {
            let b = phoff + i * phentsize;
            (u32_(b), u32_(b + 4), u64_(b + 0x10), u64_(b + 0x20), u64_(b + 0x28))
        })
        .collect();
    (u64_(0x18), ph)
}

#[test]
fn sha256_bolunmus_k_veri_segmentinde() {
    // K tablosu (64 × 4 = 256 bayt) dosyadan yüklenen RW bir segmentte: PF_R|PF_W = 6,
    // PF_X yok (W^X). Veri segmenti varken giriş 0x400120 (64 + 4 × 56 = 0x120).
    let dir = kopyala("sha256_split");
    let o = komut("compile", &dir);
    assert_eq!(o.status.code(), Some(0), "derlenmeli: {}", out(&o));
    let ikili = std::fs::read(dir.join("target/sha256_split")).unwrap();
    let (giris, ph) = elf(&ikili);
    assert_eq!(giris, 0x400120, "veri segmenti varken giriş adresi 0x400120 olmalı");
    let veri: Vec<_> = ph.iter().filter(|p| p.0 == 1 && p.1 == 6 && p.3 > 0).collect();
    assert_eq!(veri.len(), 1, "dosyada yer tutan tek bir RW segment olmalı: {ph:x?}");
    assert_eq!(veri[0].3, 256, "veri segmenti K tablosunun 256 baytı olmalı: {ph:x?}");
    for p in &ph {
        assert!(p.1 & 3 != 3, "hiçbir segment hem yazılabilir hem çalıştırılabilir olmamalı: {ph:x?}");
    }
    // K[0] = 0x428a2f98 küçük sonlu, segmentin ilk dört baytı.
    let ofs = ikili.windows(4).position(|w| w == [0x98, 0x2f, 0x8a, 0x42]).expect("K[0] ikilide olmalı");
    assert_eq!(ofs % 0x1000, 0, "K[0] veri segmentinin (sayfa sınırı) başında olmalı");
}

// ───────────────────────── Bitiş ölçütü 3: görünürlük teşhisleri ─────────────────────────

#[test]
fn gorunurluk_e0055_use_yeri() {
    gorunurluk("e0055", "E0055", "e0055.erkin:5:1");
}

#[test]
fn gorunurluk_e0056_olmayan_dosya() {
    let e = gorunurluk("e0056", "E0056", "e0056.erkin:2:5");
    assert!(e.contains("src/yok.erkin"), "aranan yol mesajda olmalı: {e}");
}

#[test]
fn gorunurluk_e0057_kendini_use() {
    gorunurluk("e0057", "E0057", "e0057.erkin:2:5");
}

#[test]
fn gorunurluk_e0058_use_edilmemis() {
    let e = gorunurluk("e0058", "E0058", "e0058.erkin:5:12");
    assert!(e.contains("`use b` ekle"), "ipucu bekleniyordu: {e}");
}

#[test]
fn gorunurluk_e0059_ozel_ad() {
    let e = gorunurluk("e0059", "E0059", "e0059.erkin:6:12");
    assert!(e.contains("`gizli` `b` dosyasına özel"), "mesaj adı ve dosyayı anmalı: {e}");
}

#[test]
fn gorunurluk_e0060_iki_pub_iki_konum() {
    let e = gorunurluk("e0060", "E0060", "b.erkin:2:5");
    assert!(e.contains("src/a.erkin:1:5"), "öteki tanımın konumu mesajda olmalı: {e}");
}

#[test]
fn gorunurluk_e0061_belirsiz() {
    let e = gorunurluk("e0061", "E0061", "e0061.erkin:5:1");
    assert!(e.contains("`ortak` belirsiz") && e.contains("`b`"), "mesaj adı ve dosyayı anmalı: {e}");
}

#[test]
fn gorunurluk_e0062_main_baska_dosyada() {
    let e = gorunurluk("e0062", "E0062", "b.erkin:2:1");
    assert!(e.contains("src/e0062.erkin"), "giriş dosyası mesajda olmalı: {e}");
}

#[test]
fn gorunurluk_e0062_pub_main() {
    gorunurluk("e0062_pub", "E0062", "e0062_pub.erkin:4:8");
}

#[test]
fn gorunurluk_e0063_tanimsiz_dosya() {
    // Konumsuz teşhis: yol mesajda.
    let dir = kopyala("visibility/e0063");
    let e = teshis(&dir);
    assert!(e.starts_with("error[E0063]"), "E0063 bekleniyordu: {e}");
    assert!(e.contains("`src/notes.txt`"), "dosya yolu mesajda olmalı: {e}");
}

#[test]
fn gorunurluk_e0064_ilk_deger_bayti() {
    let e = gorunurluk("e0064", "E0064", "e0064.erkin:4:19");
    assert!(e.contains("256"), "taşan değer mesajda olmalı: {e}");
}

#[test]
fn gorunurluk_yapi_use_edilmemis() {
    // `use` edilmemiş dosyanın `pub struct`'ı: `types` kontratının teşhisi, tür adının konumunda.
    let e = gorunurluk("struct_use", "E0045", "struct_use.erkin:5:12");
    assert!(e.contains("types") && e.contains("`Nokta`"), "mesaj kontratı ve yapıyı anmalı: {e}");
    assert!(e.contains("`use point` ekle"), "ipucu bekleniyordu: {e}");
}

// ───────────────────────── Bitiş ölçütü 4: `uncle test` ve `use` ─────────────────────────

#[test]
fn test_use_gecer() {
    let o = komut("test", &kopyala("test_use"));
    assert_eq!(o.status.code(), Some(0), "uncle test geçmeli: {}", out(&o));
    let s = String::from_utf8_lossy(&o.stdout);
    assert!(s.contains("ok   digest_test") && s.contains("1/1 passed"), "test sonucu: {s}");
}

#[test]
fn test_use_giris_main_derlemeye_girmez() {
    // Projenin kendi girişi de koşar: kare(3) = 9.
    kosar(&kopyala("test_use"), 9, "giriş kare(3) döndürmeli");
}

// ───────────────────────── Dosya başına katman ─────────────────────────

#[test]
fn tip_katman_metal_dosyasi_turusuz_kabul() {
    // ikile(5) = 10 (@metal, türsüz), uc_ekle(10) = 13 (@sys).
    kosar(&kopyala("type_layer"), 13, "@metal dosyası türsüz parametreyi kabul etmeli");
}

#[test]
fn tip_katman_sys_dosyasi_turusuz_red() {
    let dir = kopyala("type_layer");
    std::fs::copy(dir.join("cases/system.erkin"), dir.join("src/system.erkin")).unwrap();
    let e = teshis(&dir);
    assert!(e.starts_with("error[E0045]") && e.contains("types"), "`types` teşhisi bekleniyordu: {e}");
    assert!(e.contains("`x` parametresinin türü yazılmalı"), "mesaj parametreyi anmalı: {e}");
    let want = format!("  --> {}/src/system.erkin:4:16\n", dir.display());
    assert!(e.contains(&want), "teşhis `@sys` dosyasında olmalı (`{want}`): {e}");
}

/// `test_use` kopyası: `src/kayit.erkin` (`pub struct Kayit`), `ozet` onu `use` eder; test
/// dosyaları `tests/` altına yazılır (projenin kendi testi silinir).
fn test_use_yapili(testler: &[(&str, &str)], ozet_ek: &str) -> PathBuf {
    let dir = kopyala("test_use");
    std::fs::write(dir.join("src/kayit.erkin"), "@sys\n\npub struct Kayit {\n    n: u64\n}\n").unwrap();
    let ozet = std::fs::read_to_string(dir.join("src/digest.erkin")).unwrap().replacen("@sys\n", "@sys\nuse kayit\n", 1);
    std::fs::write(dir.join("src/digest.erkin"), ozet + ozet_ek).unwrap();
    std::fs::remove_file(dir.join("tests/digest_test.erkin")).unwrap();
    for (ad, icerik) in testler {
        std::fs::write(dir.join("tests").join(ad), icerik).unwrap();
    }
    dir
}

#[test]
fn test_dosyasi_use_edilmemis_yapi_modul_adi() {
    // Test dosyası `ozet`'i `use` eder, `kayit`'i etmez; `Kayit`'e başvurusu teşhis. İpucu
    // kullanıcının yazacağı modül adıdır; test dosyasının iç anahtarı (`tests/<ad>`) sızmaz.
    let test = "// expected-exit: 0\n@sys\nuse digest\n\nfn main() -> u64 {\n    let k: Kayit\n    return k.n\n}\n";
    let dir = test_use_yapili(&[("yapi_test.erkin", test)], "");
    let o = komut("test", &dir);
    assert_eq!(o.status.code(), Some(2), "teşhis bekleniyordu: {}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("`Kayit` yapısı `src/kayit.erkin` dosyasında `pub`; `use kayit` ekle"), "ipucu modül adıyla: {e}");
    assert!(!e.contains("use tests") && !e.contains('$'), "iç anahtar mesaja sızmamalı: {e}");
    let want = format!("  --> {}/tests/yapi_test.erkin:6:12\n", dir.display());
    assert!(e.contains(&want), "konum test dosyasında olmalı (`{want}`): {e}");
}

#[test]
fn src_dosyasi_test_yapisini_goremez() {
    // `src` dosyası test dosyasının `pub struct`'ına başvuruyor: test dosyası `use` edilemez,
    // ipucu verilmez.
    let test = "// expected-exit: 0\n@sys\nuse digest\n\npub struct Gizli {\n    n: u64\n}\n\nfn main() -> u64 {\n    return 0\n}\n";
    let dir = test_use_yapili(&[("ters_test.erkin", test)], "\npub fn oku(p: *Gizli) -> u64 {\n    return p.n\n}\n");
    let o = komut("test", &dir);
    assert_eq!(o.status.code(), Some(2), "teşhis bekleniyordu: {}", out(&o));
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("`Gizli` yapısı `tests/ters_test.erkin` dosyasında `pub` ama bu dosya onu göremez"), "{e}");
    assert!(!e.contains("`use "), "test dosyası için `use` ipucu verilmemeli: {e}");
    let want = format!("  --> {}/src/digest.erkin:18:16\n", dir.display());
    assert!(e.contains(&want), "konum `src/digest.erkin` olmalı (`{want}`): {e}");
}
