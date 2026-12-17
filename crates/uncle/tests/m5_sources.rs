//! M5 Görev 3: `uncle`'ın çok dosyalı projeleri. Her sınama geçici bir dizinde gerçek bir
//! proje kurar (`src/config.erkin`, giriş dosyası ve öteki `src/*.erkin` dosyaları) ve
//! `uncle` ikilisini koşturur.
//!
//! Teşhis konumları kaynaktan elle sayıldı: `FnDef` konumu `fn` kelimesi, çağrı konumu
//! fonksiyon adının başı, `use` adının konumu adın başı.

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
    let d = std::env::temp_dir().join(format!("uncle-m5k-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("depo kökünde contracts/ olmalı")
}

/// Kurulum dizini depodaki `contracts/`; kullanıcı dizini boş bir geçici dizin.
fn uncle(alt: &str, dir: &Path) -> Output {
    let home = temp_dir("home");
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts_dir())
        .env("ERKIN_HOME", home)
        .arg(alt)
        .arg(dir)
        .output()
        .unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// `p` adlı proje kurar: `dosyalar` (`src/` altına göreli ad, içerik) ve config.
fn proje(tag: &str, katman: &str, kontratlar: &str, dosyalar: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    std::fs::create_dir_all(dir.join("src/contracts")).unwrap();
    let config = format!("layer = {katman}\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = {kontratlar}\n");
    std::fs::write(dir.join("src/config.erkin"), config).unwrap();
    for (ad, icerik) in dosyalar {
        let yol = dir.join(ad);
        std::fs::create_dir_all(yol.parent().unwrap()).unwrap();
        std::fs::write(yol, icerik).unwrap();
    }
    dir
}

/// Projeyi koşturur; derleme teşhisi varsa iletisiyle düşer.
fn kos(dir: &Path) -> i32 {
    let o = uncle("run", dir);
    assert!(o.status.code() != Some(2) || o.stderr.is_empty(), "derleme teşhisi: {}", out(&o));
    o.status.code().expect("sinyalle ölmemeli")
}

/// Derleme teşhis vermeli: çıkış 2, stdout boş, çıktı dosyası yazılmamış.
fn teshis(dir: &Path) -> String {
    let o = uncle("compile", dir);
    assert_eq!(o.status.code(), Some(2), "teşhis bekleniyordu: {}", out(&o));
    assert!(o.stdout.is_empty(), "teşhiste stdout boş olmalı: {}", out(&o));
    assert!(!dir.join("target/p").exists(), "teşhiste çıktı yazılmamalı");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Teşhis kodu ve `--> <dizin>/src/<yol>` konumu tam olarak.
fn konumda(err: &str, kod: &str, dir: &Path, yer: &str) {
    assert!(err.starts_with(&format!("error[{kod}]")), "{kod} bekleniyordu: {err}");
    let want = format!("  --> {}/src/{yer}\n", dir.display());
    assert!(err.contains(&want), "konum `{want}` bekleniyordu: {err}");
}

#[test]
fn iki_dosya_pub_cagri() {
    let dir = proje(
        "pub",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "@metal\n\npub fn ikiye(x) {\n    return x * 2\n}\n"),
            ("src/p.erkin", "@metal\nuse a\n\nfn main() {\n    return ikiye(21)\n}\n"),
        ],
    );
    assert_eq!(kos(&dir), 42, "a'nın pub fonksiyonu çağrılmalı");
    let o = uncle("check", &dir);
    assert_eq!(o.status.code(), Some(0), "check geçmeli: {}", out(&o));
}

#[test]
fn ayni_ozel_ad_iki_dosyada() {
    // İki dosyada aynı adlı özel fn ve static; her dosya kendininkini görür: 30 + 12.
    let a = "static s[8]\n\npub fn a_deger() {\n    store64(s, 30)\n    return yardimci() + load64(s)\n}\n\nfn yardimci() {\n    return 0\n}\n";
    let b = "static s[8]\n\npub fn b_deger() {\n    store64(s, 2)\n    return yardimci() + load64(s)\n}\n\nfn yardimci() {\n    return 10\n}\n";
    let p = "use a, b\n\nfn main() {\n    return a_deger() + b_deger()\n}\n";
    let dir = proje("ozel", "metal", "[]", &[("src/a.erkin", a), ("src/b.erkin", b), ("src/p.erkin", p)]);
    assert_eq!(kos(&dir), 42, "her dosya kendi özel adını görmeli");
}

#[test]
fn use_dongusu_serbest() {
    // a b'yi, b a'yı kullanır; özyineleme dosyalar arasında: f(3) = g(2)+1 = f(1)+2 = g(0)+3 = 3.
    let a = "use b\n\npub fn f(n) {\n    if n == 0 {\n        return 0\n    }\n    return g(n - 1) + 1\n}\n";
    let b = "use a\n\npub fn g(n) {\n    if n == 0 {\n        return 0\n    }\n    return f(n - 1) + 1\n}\n";
    let p = "use a\n\nfn main() {\n    return f(3)\n}\n";
    let dir = proje("dongu", "metal", "[]", &[("src/a.erkin", a), ("src/b.erkin", b), ("src/p.erkin", p)]);
    assert_eq!(kos(&dir), 3);
}

#[test]
fn use_edilmemis_e0058() {
    let dir = proje(
        "e58",
        "metal",
        "[]",
        &[("src/a.erkin", "pub fn f() {\n    return 1\n}\n"), ("src/p.erkin", "fn main() {\n    return f()\n}\n")],
    );
    let err = teshis(&dir);
    konumda(&err, "E0058", &dir, "p.erkin:2:12");
    assert!(err.contains("`use a` ekle"), "ipucu bekleniyordu: {err}");
}

#[test]
fn ozel_ad_e0059() {
    let dir = proje(
        "e59",
        "metal",
        "[]",
        &[("src/a.erkin", "fn gizli() {\n    return 1\n}\n"), ("src/p.erkin", "use a\n\nfn main() {\n    return gizli()\n}\n")],
    );
    let err = teshis(&dir);
    konumda(&err, "E0059", &dir, "p.erkin:4:12");
    assert!(err.contains("`gizli` `a` dosyasına özel"), "{err}");
}

#[test]
fn ozel_static_e0059() {
    let dir = proje(
        "e59s",
        "metal",
        "[]",
        &[("src/a.erkin", "static tablo[8]\n"), ("src/p.erkin", "use a\n\nfn main() {\n    return load8(tablo)\n}\n")],
    );
    let err = teshis(&dir);
    konumda(&err, "E0059", &dir, "p.erkin:4:18");
}

#[test]
fn pub_cakisma_e0060() {
    let dir = proje(
        "e60",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn ortak() {\n    return 1\n}\n"),
            ("src/b.erkin", "pub fn ortak() {\n    return 2\n}\n"),
            ("src/p.erkin", "fn main() {\n    return 0\n}\n"),
        ],
    );
    let err = teshis(&dir);
    // Sıra belirlenimci: giriş 0, sonra ada göre a, b; ikinci tanım raporlanır, ilki mesajda.
    konumda(&err, "E0060", &dir, "b.erkin:1:5");
    assert!(err.contains("src/a.erkin:1:5"), "öteki konum bekleniyordu: {err}");
}

#[test]
fn belirsiz_ad_e0061() {
    let dir = proje(
        "e61",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn ortak() {\n    return 1\n}\n"),
            ("src/p.erkin", "use a\n\nfn ortak() {\n    return 2\n}\n\nfn main() {\n    return ortak()\n}\n"),
        ],
    );
    let err = teshis(&dir);
    konumda(&err, "E0061", &dir, "p.erkin:3:1");
    assert!(err.contains("`a`"), "{err}");
}

#[test]
fn olmayan_dosya_e0056() {
    let dir = proje("e56", "metal", "[]", &[("src/p.erkin", "use a, yok\n\nfn main() {\n    return 0\n}\n"), ("src/a.erkin", "\n")]);
    let err = teshis(&dir);
    konumda(&err, "E0056", &dir, "p.erkin:1:8");
    assert!(err.contains("src/yok.erkin"), "aranan yol bekleniyordu: {err}");
}

#[test]
fn kendini_use_e0057() {
    let dir = proje("e57", "metal", "[]", &[("src/p.erkin", "use p\n\nfn main() {\n    return 0\n}\n")]);
    let err = teshis(&dir);
    konumda(&err, "E0057", &dir, "p.erkin:1:5");
}

#[test]
fn main_baska_dosyada_e0062() {
    let dir = proje(
        "e62",
        "metal",
        "[]",
        &[("src/a.erkin", "\nfn main() {\n    return 1\n}\n"), ("src/p.erkin", "fn main() {\n    return 0\n}\n")],
    );
    let err = teshis(&dir);
    konumda(&err, "E0062", &dir, "a.erkin:2:1");

    let dir = proje("e62p", "metal", "[]", &[("src/p.erkin", "pub fn main() {\n    return 0\n}\n")]);
    let err = teshis(&dir);
    // Ayrıştırıcı reddeder, konum `main` adı (Görev 1).
    konumda(&err, "E0062", &dir, "p.erkin:1:8");
}

#[test]
fn main_baska_dosyadan_gorunmez() {
    // Giriş dosyası `use` edilebilir ama `main`'i başka dosyaya açılmaz.
    let dir = proje(
        "e62g",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "use p\n\npub fn f() {\n    return main()\n}\n"),
            ("src/p.erkin", "fn main() {\n    return 0\n}\n"),
        ],
    );
    let err = teshis(&dir);
    konumda(&err, "E0059", &dir, "a.erkin:4:12");
}

#[test]
fn taninmayan_dosya_e0063() {
    let giris = ("src/p.erkin", "fn main() {\n    return 0\n}\n");
    let dir = proje("e63t", "metal", "[]", &[giris, ("src/notlar.txt", "not\n")]);
    let err = teshis(&dir);
    assert!(err.starts_with("error[E0063]") && err.contains("notlar.txt"), "{err}");

    // B1: alt dizin serbest; adı tanımlayıcı olmayan dizin hâlâ E0063.
    let dir = proje("e63d", "metal", "[]", &[giris, ("src/alt-dizin/x.erkin", "\n")]);
    let err = teshis(&dir);
    assert!(err.starts_with("error[E0063]") && err.contains("`src/alt-dizin`"), "{err}");

    let dir = proje("e63a", "metal", "[]", &[giris, ("src/kötü-ad.erkin", "\n")]);
    let err = teshis(&dir);
    assert!(err.starts_with("error[E0063]") && err.contains("kötü-ad.erkin"), "{err}");

    // `src/contracts/` ve `config.erkin` tanınır; `.erkin` dosyası da.
    let dir = proje("e63ok", "metal", "[]", &[giris, ("src/contracts/benim.erkin", "\n")]);
    assert_eq!(kos(&dir), 0);
}

#[test]
fn teshis_dogru_dosyada() {
    let giris = ("src/p.erkin", "use b\n\nfn main() {\n    return f()\n}\n");
    // Sözdizimi hatası b'de.
    let dir = proje("yol1", "metal", "[]", &[giris, ("src/b.erkin", "pub fn f() {\n    return )\n}\n")]);
    let err = teshis(&dir);
    konumda(&err, "E0005", &dir, "b.erkin:2:12");

    // İndirme hatası (tanımsız ad) b'de.
    let dir = proje("yol2", "metal", "[]", &[giris, ("src/b.erkin", "pub fn f() {\n    return yok\n}\n")]);
    let err = teshis(&dir);
    konumda(&err, "E0007", &dir, "b.erkin:2:12");

    // `program` kancası (types) teşhisi b'de.
    let giris_turlu = ("src/p.erkin", "use b\n\nfn main() -> u64 {\n    return f()\n}\n");
    let b = ("src/b.erkin", "pub fn f() -> u64 {\n    let x: yokturu = 1\n    return x\n}\n");
    let dir = proje("yol3", "sys", "[types]", &[giris_turlu, b]);
    let err = teshis(&dir);
    assert!(err.contains(&format!("  --> {}/src/b.erkin:2:", dir.display())), "yol b olmalı: {err}");

    // Kontrat genişletmesinin teşhisi b'de (`while` koşulu eksik).
    let dir = proje("yol4", "metal", "[while]", &[giris, ("src/b.erkin", "pub fn f() {\n    while {\n    }\n    return 0\n}\n")]);
    let err = teshis(&dir);
    assert!(err.contains(&format!("  --> {}/src/b.erkin:2:", dir.display())), "yol b olmalı: {err}");
}

#[test]
fn ic_onek_gorunmez() {
    // Özel ad içte yeniden adlandırılır; kullanıcı teşhiste kendi adını görür.
    let dir = proje(
        "onek",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn f() {\n    return yardimci(1, 2)\n}\n\nfn yardimci(x) {\n    return x\n}\n"),
            ("src/p.erkin", "use a\n\nfn main() {\n    return f()\n}\n"),
        ],
    );
    let err = teshis(&dir);
    konumda(&err, "E0009", &dir, "a.erkin:2:12");
    assert!(err.contains("`yardimci`") && !err.contains('$'), "iç önek görünmemeli: {err}");

    // `program` kancasının (types) teşhisinde de.
    let dir = proje(
        "onek2",
        "sys",
        "[types]",
        &[
            ("src/a.erkin", "pub fn f() -> u64 {\n    return gizli()\n}\n\nfn gizli() {\n    return 1\n}\n"),
            ("src/p.erkin", "use a\n\nfn main() -> u64 {\n    return f()\n}\n"),
        ],
    );
    let err = teshis(&dir);
    assert!(err.contains("`gizli`") && !err.contains('$'), "iç önek görünmemeli: {err}");
    assert!(err.contains(&format!("  --> {}/src/a.erkin:5:1", dir.display())), "{err}");
}

#[test]
fn yerel_ad_baska_dosyanin_pub_adini_ezmez() {
    // b `a`yı `use` etmez; yereli `f` a'nın pub `f`'i ile çakışmaz.
    let dir = proje(
        "yerel",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn f() {\n    return 40\n}\n"),
            ("src/b.erkin", "pub fn g() {\n    let f = 2\n    return f\n}\n"),
            ("src/p.erkin", "use a, b\n\nfn main() {\n    return f() + g()\n}\n"),
        ],
    );
    assert_eq!(kos(&dir), 42);
}

#[test]
fn dosya_basina_katman() {
    let giris = ("src/p.erkin", "@metal\nuse a\n\nfn main() {\n    return f()\n}\n");
    let a = ("src/a.erkin", "@sys\n\npub fn f() {\n    return 7\n}\n");
    let dir = proje("katman1", "metal", "[]", &[giris, a]);
    let err = teshis(&dir);
    konumda(&err, "E0011", &dir, "a.erkin:1:1");

    let dir = proje("katman2", "sys", "[]", &[giris, a]);
    assert_eq!(kos(&dir), 7, "config sys, dosyalar metal ve sys: derlenmeli");
}

#[test]
fn test_dosyasi_use() {
    let dir = proje(
        "test",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn ikiye(x) {\n    return yardimci(x)\n}\n\nfn yardimci(x) {\n    return x * 2\n}\n"),
            ("src/p.erkin", "use a\n\npub fn bir() {\n    return 1\n}\n\nfn main() {\n    return ikiye(5)\n}\n"),
            // Test dosyası src'deki modülle aynı adı taşıyabilir; kendi özel `yardimci`'si a'nınkiyle çakışmaz.
            ("tests/a.erkin", "// expected-exit: 43\nuse a, p\n\nfn main() {\n    return ikiye(21) + yardimci()\n}\n\nfn yardimci() {\n    return bir() - 0\n}\n"),
            ("tests/b.erkin", "// expected-exit: 0\n\nfn main() {\n    return 0\n}\n"),
        ],
    );
    let o = uncle("test", &dir);
    let s = out(&o);
    assert_eq!(o.status.code(), Some(0), "testler geçmeli: {s}");
    assert!(s.contains("ok   a") && s.contains("ok   b") && s.contains("2/2 passed"), "{s}");
}

#[test]
fn test_dosyasi_teshisi_dogru_dosyada() {
    let dir = proje(
        "testyol",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "pub fn f() {\n    return yok\n}\n"),
            ("src/p.erkin", "fn main() {\n    return 0\n}\n"),
            ("tests/t.erkin", "// expected-exit: 0\nuse a\n\nfn main() {\n    return f()\n}\n"),
        ],
    );
    let o = uncle("test", &dir);
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert_eq!(o.status.code(), Some(2), "{}", out(&o));
    konumda(&err, "E0007", &dir, "a.erkin:2:12");
}

#[test]
fn ilk_degerli_static_uctan_uca() {
    let dir = proje("init", "metal", "[]", &[("src/p.erkin", "static t[4] = [5, 6, 7, 8]\n\nfn main() {\n    return load8(t + 3)\n}\n")]);
    assert_eq!(kos(&dir), 8);
    // Başka dosyada özel ilk değerli static.
    let dir = proje(
        "init2",
        "metal",
        "[]",
        &[
            ("src/a.erkin", "static t[4] = [1, 2, 3]\n\npub fn oku(i) {\n    return load8(t + i)\n}\n"),
            ("src/p.erkin", "use a\n\nstatic t[2] = [40, 0]\n\nfn main() {\n    return load8(t) + oku(1) + oku(3)\n}\n"),
        ],
    );
    assert_eq!(kos(&dir), 42);
}

/// FNV-1a 64; ikililerin özdeşliğini karşılaştırmak için.
fn fnv(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// `tests/<yol>` projesini geçici dizine kopyalayıp derler; ikilinin (uzunluk, FNV-1a) çifti.
fn derle_ozet(yol: &str) -> (usize, u64) {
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
    let to = temp_dir("bayt").join(&ad);
    rec(&root().join("tests").join(yol), &to);
    let o = uncle("compile", &to);
    assert_eq!(o.status.code(), Some(0), "{yol} derlenmeli: {}", out(&o));
    let bytes = std::fs::read(to.join("target").join(&ad)).unwrap();
    (bytes.len(), fnv(&bytes))
}

#[test]
fn tek_dosya_bayt_ozdes() {
    // Beklenen değerler M5 Görev 3'ten önceki uncle (`main` 7967b7d) ile ölçüldü: tek dosyalı
    // projede birleştirme hiçbir şeyi değiştirmemeli.
    let beklenen: &[(&str, (usize, u64))] = &[
        ("m3/loop", (4096, 17943029532819810965)),
        ("m4/buffer", (4096, 9909908698552910633)),
        ("m42/basic/mixed", (4096, 8678669531677028995)),
        ("m43/sha256", (12350, 14114965008305709718)),
    ];
    for (yol, want) in beklenen {
        assert_eq!(derle_ozet(yol), *want, "{yol}: ikili değişmemeli");
    }
}
