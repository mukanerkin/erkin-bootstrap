//! `uncle test` ve uçtan uca test projesinin davranış testleri.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn uncle(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uncle")).args(args).output().unwrap()
}

fn temp_proje(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("uncle-e2e-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_uncle")).args(["new", "p"]).current_dir(&d).output().unwrap();
    assert!(o.status.success(), "new başarısız");
    d.join("p")
}

fn test_et(p: &Path) -> Output {
    uncle(&["test", p.to_str().unwrap()])
}

#[test]
fn e2e_projesi_gecer() {
    let kok = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/e2e");
    let o = test_et(&kok);
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "e2e projesi geçmeli: {out}{}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains("12/12 geçti"), "özet `12/12 geçti` olmalı: {out}");
    // cache/ git'e girmemeli; üretilen dosyaları temizle.
    let _ = std::fs::remove_dir_all(kok.join("cache"));
}

#[test]
fn yeni_proje_testi_gecer() {
    let p = temp_proje("yeni");
    let o = test_et(&p);
    assert_eq!(o.status.code(), Some(0), "iskelet testi geçmeli: {}", String::from_utf8_lossy(&o.stdout));
    assert!(String::from_utf8_lossy(&o.stdout).contains("ok   merhaba"));
}

#[test]
fn yanlis_beklenti_basarisiz() {
    let p = temp_proje("yanlis");
    std::fs::write(p.join("tests/merhaba.erkin"), "// beklenen-cikis: 1\n\n@metal\nfn main() {\n    return 0\n}\n").unwrap();
    let o = test_et(&p);
    assert_eq!(o.status.code(), Some(1), "çıkış kodu 1 olmalı");
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("HATA merhaba"), "HATA satırı beklenirdi: {out}");
    assert!(out.contains("0/1 geçti"), "özet beklenirdi: {out}");
}

#[test]
fn yanlis_stdout_basarisiz() {
    let p = temp_proje("stdout");
    std::fs::write(
        p.join("tests/merhaba.erkin"),
        "// beklenen-cikis: 0\n// beklenen-stdout: baska\\n\n\n@metal\nfn main() {\n    return 0\n}\n",
    )
    .unwrap();
    let o = test_et(&p);
    assert_eq!(o.status.code(), Some(1), "stdout uyuşmazlığı başarısız sayılmalı");
}

#[test]
fn beklenti_basligi_zorunlu() {
    let p = temp_proje("baslik");
    std::fs::write(p.join("tests/merhaba.erkin"), "@metal\nfn main() {\n    return 0\n}\n").unwrap();
    let o = test_et(&p);
    assert_eq!(o.status.code(), Some(1), "başlıksız dosya başarısız sayılmalı");
    assert!(String::from_utf8_lossy(&o.stdout).contains("beklenen-cikis"), "neden belirtilmeli");
}

#[test]
fn derleme_teshisi_cikis_iki() {
    let p = temp_proje("teshis");
    std::fs::write(p.join("tests/merhaba.erkin"), "// beklenen-cikis: 0\n@metal\nfn main() {\n").unwrap();
    let o = test_et(&p);
    assert_eq!(o.status.code(), Some(2), "derleme teşhisinde çıkış 2 olmalı");
    assert!(String::from_utf8_lossy(&o.stderr).contains("tests/merhaba.erkin:"), "teşhis dosya yolunu içermeli");
}
