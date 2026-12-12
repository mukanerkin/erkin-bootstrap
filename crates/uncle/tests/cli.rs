//! uncle ikilisinin uçtan uca davranış testleri.

use std::process::Command;

fn uncle(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_uncle")).args(args).output().unwrap()
}

#[test]
fn help_cikis_sifir_ve_komutlari_listeler() {
    let o = uncle(&["help"]);
    assert!(o.status.success(), "help başarıyla çıkmalı");
    let out = String::from_utf8(o.stdout).unwrap();
    for k in ["new", "compile", "run", "test", "help"] {
        assert!(out.contains(k), "yardım metni `{k}` içermeli");
    }
}

#[test]
fn bilinmeyen_komut_cikis_iki() {
    let o = uncle(&["derle"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty(), "hatada stdout boş kalmalı");
    assert!(String::from_utf8(o.stderr).unwrap().contains("derle"));
}

/// Süreç kimliği ve etiketle benzersiz geçici dizin kurar.
fn temp_dir(tag: &str) -> std::path::PathBuf {
    // Sayaç, iki testin aynı etiketi seçmesi durumunda bile dizinlerin
    // çakışmamasını garanti eder (paralel testlerde biri ötekinin dizinini
    // siliyordu: `check_hata_konumlu` ile `compile` testi ikisi de "c-hata").
    static SAYAC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-test-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn uncle_in(dir: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_uncle")).args(args).current_dir(dir).output().unwrap()
}

#[test]
fn new_proje_iskeleti_olusturur() {
    let tmp = temp_dir("new-iskelet");
    let o = uncle_in(&tmp, &["new", "p"]);
    assert!(o.status.success(), "new başarıyla çıkmalı: {}", String::from_utf8_lossy(&o.stderr));
    for yol in ["src/p.erkin", "src/config.erkin", "tests/merhaba.erkin"] {
        assert!(tmp.join("p").join(yol).is_file(), "`{yol}` dosyası oluşmalı");
    }
    assert!(tmp.join("p/src/contracts").is_dir(), "src/contracts/ dizini oluşmalı");
    let cfg = std::fs::read_to_string(tmp.join("p/src/config.erkin")).unwrap();
    for satir in ["layer = metal", "target = x86_64-linux-elf", "profile = none", "contracts = []"] {
        assert!(cfg.contains(satir), "config `{satir}` içermeli");
    }
    assert!(erkin_core::config::parse_config(&cfg).is_ok(), "üretilen config parse_config ile geçerli olmalı");
    let prog = std::fs::read_to_string(tmp.join("p/src/p.erkin")).unwrap();
    assert!(prog.contains("@metal") && prog.contains("len(\"merhaba, dünya\\n\")"), "merhaba dünya programı olmalı");
    let test = std::fs::read_to_string(tmp.join("p/tests/merhaba.erkin")).unwrap();
    assert!(test.starts_with("// beklenen-cikis: 0\n// beklenen-stdout: merhaba, dünya\\n\n"), "test başlıkları olmalı");
}

#[test]
fn new_var_olan_dizini_ezmez() {
    let tmp = temp_dir("new-ezmez");
    assert!(uncle_in(&tmp, &["new", "p"]).status.success());
    let yol = tmp.join("p/src/p.erkin");
    std::fs::write(&yol, "benim dosyam").unwrap();
    let o = uncle_in(&tmp, &["new", "p"]);
    assert_eq!(o.status.code(), Some(2), "var olan dizinde çıkış 2 olmalı");
    assert!(o.stdout.is_empty(), "hatada stdout boş kalmalı");
    assert_eq!(std::fs::read_to_string(&yol).unwrap(), "benim dosyam", "var olan dosya ezilmemeli");
}

#[test]
fn new_gecersiz_ad_reddedilir() {
    let tmp = temp_dir("new-gecersiz");
    for ad in ["Merhaba Dünya", "", "a/b", "A"] {
        let o = uncle_in(&tmp, &["new", ad]);
        assert_eq!(o.status.code(), Some(2), "`{ad}` adı reddedilmeli");
    }
    assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0, "reddedilen adla hiçbir şey oluşmamalı");
}

#[test]
fn new_tanimlayici_olmayan_ad_reddedilir() {
    // B1: proje adı giriş dosyasının modül adıdır; `uncle new` kendi `check`'inden geçmeyen
    // proje kurmaz (M5'ten kalan tutarsızlık).
    let tmp = temp_dir("new-tanimlayici");
    for (ad, oneri) in [("ornek-selam", Some("ornek_selam")), ("1abc", None), ("a-", Some("a_"))] {
        let o = uncle_in(&tmp, &["new", ad]);
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert_eq!(o.status.code(), Some(2), "`{ad}` reddedilmeli: {err}");
        assert!(o.stdout.is_empty(), "`{ad}`: stdout boş olmalı");
        assert!(err.starts_with("hata[E0032]"), "`{ad}`: E0032 bekleniyordu: {err}");
        match oneri {
            Some(o) => assert!(err.contains(&format!("`{o}`")), "`{ad}`: öneri `{o}` bekleniyordu: {err}"),
            None => assert!(!err.contains("öneri"), "`{ad}`: öneri beklenmiyordu: {err}"),
        }
    }
    assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 0, "reddedilen adla hiçbir şey oluşmamalı");
    assert!(uncle_in(&tmp, &["new", "ornek_selam"]).status.success(), "alt çizgili ad kabul edilmeli");
}

// ---- Görev 10: uncle compile ----

/// Geçici dizinde `p` projesini oluşturur ve (tmp, proje yolu) döndürür.
fn yeni_proje(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let tmp = temp_dir(tag);
    let o = uncle_in(&tmp, &["new", "p"]);
    assert!(o.status.success(), "new başarısız: {}", String::from_utf8_lossy(&o.stderr));
    let p = tmp.join("p");
    (tmp, p)
}

#[test]
fn new_sonra_compile_sonra_calistir() {
    let (tmp, p) = yeni_proje("c-calistir");
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert!(o.status.success(), "compile başarısız: {}", String::from_utf8_lossy(&o.stderr));
    let o = Command::new(p.join("target/p")).output().unwrap();
    assert_eq!(o.stdout, "merhaba, dünya\n".as_bytes(), "ikili beklenen metni basmalı");
    assert_eq!(o.status.code(), Some(0));
}

#[test]
fn nokta_ile_derleme() {
    let (_tmp, p) = yeni_proje("c-nokta");
    let o = uncle_in(&p, &["compile", "."]);
    assert!(o.status.success(), "compile . başarısız: {}", String::from_utf8_lossy(&o.stderr));
    assert!(p.join("target/p").is_file(), "target/p oluşmalı");
}

#[test]
fn sonda_egik_cizgi() {
    let (tmp, p) = yeni_proje("c-egik");
    let o = uncle_in(&tmp, &["compile", "p/"]);
    assert!(o.status.success(), "compile p/ başarısız: {}", String::from_utf8_lossy(&o.stderr));
    assert!(p.join("target/p").is_file(), "ad `p` olmalı");
}

#[test]
fn to_ve_as() {
    let (tmp, _p) = yeni_proje("c-toas");
    let out = tmp.join("out");
    let o = uncle_in(&tmp, &["compile", "p", &format!("to:{}", out.to_str().unwrap()), "as:z"]);
    assert!(o.status.success(), "başarısız: {}", String::from_utf8_lossy(&o.stderr));
    assert!(out.join("z").is_file(), "<out>/z oluşmalı");
}

#[test]
fn hatali_kaynakta_cikti_yok() {
    let (tmp, p) = yeni_proje("c-hata");
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n    let m = \"acik\n    return 0\n}\n").unwrap();
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert_eq!(o.status.code(), Some(2), "çıkış kodu 2 olmalı");
    assert!(o.stdout.is_empty(), "stdout boş olmalı");
    let err = String::from_utf8(o.stderr).unwrap();
    assert!(err.contains("E0002"), "E0002 beklenirdi: {err}");
    assert!(err.contains("p/src/p.erkin:3:"), "satır:sütun beklenirdi: {err}");
    assert!(!p.join("target/p").exists(), "hatada çıktı dosyası oluşmamalı");
    assert!(!p.join("target/.p.tmp").exists(), "geçici dosya kalmamalı");
}

#[test]
fn hatali_kaynak_eski_ciktiyi_ezmez() {
    let (tmp, p) = yeni_proje("c-eski");
    assert!(uncle_in(&tmp, &["compile", "p"]).status.success());
    let eski = std::fs::read(p.join("target/p")).unwrap();
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n").unwrap();
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert_eq!(o.status.code(), Some(2), "çıkış kodu 2 olmalı");
    assert_eq!(std::fs::read(p.join("target/p")).unwrap(), eski, "eski çıktı aynı kalmalı");
}

#[test]
fn with_layer_ezer() {
    let (tmp, p) = yeni_proje("c-layer");
    std::fs::write(p.join("src/p.erkin"), "@sys\nfn main() {\n    return 0\n}\n").unwrap();
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert_eq!(o.status.code(), Some(2), "metal config'te @sys reddedilmeli");
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0011"));
    let o = uncle_in(&tmp, &["compile", "p", "with", "layer:sys"]);
    assert!(o.status.success(), "layer:sys ile başarılı olmalı: {}", String::from_utf8_lossy(&o.stderr));
}

#[test]
fn with_bilinmeyen_anahtar_ve_gecersiz_deger_reddedilir() {
    let (tmp, p) = yeni_proje("c-withbilinmez");
    let o = uncle_in(&tmp, &["compile", "p", "with", "os:linux"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty(), "hatada stdout boş kalmalı");
    assert!(String::from_utf8_lossy(&o.stderr).contains("`os`"), "bilinmeyen anahtar adıyla anılmalı");
    let o = uncle_in(&tmp, &["compile", "p", "with", "layer:os"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0021"), "E0021 beklenirdi");
    assert!(!p.join("target/p").exists(), "çıktı yazılmamalı");
}

#[test]
fn giris_dosyasi_yoksa_e0031() {
    let (tmp, p) = yeni_proje("c-giris");
    std::fs::remove_file(p.join("src/p.erkin")).unwrap();
    let o = uncle_in(&tmp, &["compile", "p"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0031"));
}

// ---- Görev 11: uncle run ----

#[test]
fn run_stdout_ve_cikis() {
    let (tmp, p) = yeni_proje("r-stdout");
    let o = uncle_in(&tmp, &["run", "p"]);
    assert_eq!(o.stdout, "merhaba, dünya\n".as_bytes(), "program çıktısı aktarılmalı");
    assert_eq!(o.status.code(), Some(0));
    assert!(p.join("cache/p").is_file(), "cache/p oluşmalı");
    assert!(!p.join("target").exists(), "run target/ oluşturmamalı");
}

#[test]
fn run_cikis_kodunu_tasir() {
    let (tmp, p) = yeni_proje("r-kod");
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n    return 7\n}\n").unwrap();
    assert_eq!(uncle_in(&tmp, &["run", "p"]).status.code(), Some(7), "uncle çıkışı programınki olmalı");
}

#[test]
fn run_hatada_calistirmaz() {
    let (tmp, p) = yeni_proje("r-hata");
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n").unwrap();
    let o = uncle_in(&tmp, &["run", "p"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty(), "stdout boş olmalı");
    assert!(!p.join("cache/p").exists(), "çıktı yazılmamalı");
}

#[test]
fn run_to_almaz() {
    let (tmp, _p) = yeni_proje("r-to");
    let o = uncle_in(&tmp, &["run", "p", "to:x"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("E0021"));
}

#[test]
fn check_temiz_proje() {
    let (tmp, p) = yeni_proje("c-temiz");
    let o = uncle_in(&tmp, &["check", "p"]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(String::from_utf8_lossy(&o.stdout).trim(), "sorun yok: p");
    assert!(!p.join("target").exists(), "target yazılmamalı");
    assert!(!p.join("cache").exists(), "cache yazılmamalı");
}

#[test]
fn check_hata_konumlu() {
    let (tmp, p) = yeni_proje("chk-hata");
    std::fs::write(p.join("src/p.erkin"), "@metal\nfn main() {\n    goto yok\n}\n").unwrap();
    let o = uncle_in(&tmp, &["check", "p"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty(), "stdout boş olmalı");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("E0035"), "E0035 bekleniyordu: {err}");
    assert!(err.contains(":3:"), "satır:sütun bekleniyordu: {err}");
    assert!(!p.join("target").exists() && !p.join("cache").exists());
}

#[test]
fn check_to_kabul_etmez() {
    let (tmp, p) = yeni_proje("c-to");
    for extra in ["to:x", "as:x"] {
        let o = uncle_in(&tmp, &["check", "p", extra]);
        assert_eq!(o.status.code(), Some(2));
        assert!(o.stdout.is_empty());
        assert!(String::from_utf8_lossy(&o.stderr).contains("çıktı üretmez"));
    }
    assert!(!p.join("target").exists() && !tmp.join("x").exists());
}

#[test]
fn check_with_layer_calisir() {
    let (tmp, p) = yeni_proje("c-with");
    std::fs::write(p.join("src/p.erkin"), "@sys\nfn main() {\n    return 0\n}\n").unwrap();
    assert_eq!(uncle_in(&tmp, &["check", "p"]).status.code(), Some(2));
    assert_eq!(uncle_in(&tmp, &["check", "p", "with", "layer:sys"]).status.code(), Some(0));
}

#[test]
fn help_check_icerir() {
    let o = uncle(&["help"]);
    assert!(String::from_utf8_lossy(&o.stdout).contains("uncle check"));
}
