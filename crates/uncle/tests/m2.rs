//! M2 uçtan uca sınamaları: e2e projesi, `cat` örneği, sıfıra bölme.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn uncle() -> Command {
    Command::new(env!("CARGO_BIN_EXE_uncle"))
}

/// Depo kökü (`crates/uncle` iki seviye yukarıda).
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, iki testin aynı etiketi seçmesi durumunda bile dizinlerin
    // çakışmamasını garanti eder (paralel testlerde biri ötekinin dizinini
    // siliyordu: `check_hata_konumlu` ile `compile` testi ikisi de "c-hata").
    static SAYAC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-m2-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// `examples/cat`'i derleyip ikilinin yolunu döndürür.
fn derle_cat(tag: &str) -> (PathBuf, PathBuf) {
    let tmp = temp_dir(tag);
    let to = format!("to:{}", tmp.display());
    let o = uncle().arg("compile").arg(root().join("examples/cat")).arg(to).output().unwrap();
    assert!(o.status.success(), "cat derlenmeli: {}", String::from_utf8_lossy(&o.stderr));
    let bin = tmp.join("cat");
    assert!(bin.is_file(), "cat ikilisi oluşmalı");
    (tmp, bin)
}

#[test]
fn e2e_projesi_m2_ile_gecer() {
    let o = uncle().arg("test").arg(root().join("tests/e2e")).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "e2e testleri geçmeli: {out}{}", String::from_utf8_lossy(&o.stderr));
    assert!(out.contains("12/12 passed"), "12/12 geçmeli: {out}");
}

#[test]
fn cat_dosyayi_basar() {
    let (tmp, bin) = derle_cat("cat-dosya");
    // UTF-8 içerik ve 4096'dan büyük (birden çok read gerektiren) 10 KB'lık içerik.
    let utf8 = "merhaba, dünya — çğıöşü\n".as_bytes().to_vec();
    let buyuk: Vec<u8> = (0..10 * 1024).map(|i| (i * 7 % 251) as u8).collect();
    for (ad, icerik) in [("utf8.txt", utf8), ("buyuk.bin", buyuk)] {
        let yol = tmp.join(ad);
        std::fs::write(&yol, &icerik).unwrap();
        let o = Command::new(&bin).arg(&yol).output().unwrap();
        assert!(o.status.success(), "`{ad}` için cat çıkış 0 vermeli");
        assert_eq!(o.stdout, icerik, "`{ad}` çıktısı dosyayla aynı olmalı");
    }
}

#[test]
fn cat_stdin() {
    let (_tmp, bin) = derle_cat("cat-stdin");
    let mut c = Command::new(&bin).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(b"abc").unwrap();
    let o = c.wait_with_output().unwrap();
    assert!(o.status.success(), "stdin ile cat çıkış 0 vermeli");
    assert_eq!(o.stdout, b"abc", "stdin içeriği aynen yazılmalı");
}

#[test]
fn cat_olmayan_dosya_cikis_1() {
    let (tmp, bin) = derle_cat("cat-yok");
    let o = Command::new(&bin).arg(tmp.join("yok.txt")).output().unwrap();
    assert_eq!(o.status.code(), Some(1), "olmayan dosyada çıkış kodu 1 olmalı");
    assert!(o.stdout.is_empty(), "olmayan dosyada stdout boş olmalı");
}

#[test]
fn sifira_bolme_136() {
    let tmp = temp_dir("bolme");
    let proje = tmp.join("bol");
    let o = uncle().current_dir(&tmp).args(["new", "bol"]).output().unwrap();
    assert!(o.status.success(), "new çalışmalı: {}", String::from_utf8_lossy(&o.stderr));
    std::fs::write(proje.join("src/bol.erkin"), "@metal\n\nfn main() {\n    return udiv(1, 0)\n}\n").unwrap();
    let o = uncle().arg("run").arg(&proje).output().unwrap();
    assert_eq!(o.status.code(), Some(136), "sıfıra bölme SIGFPE → 128+8 = 136 olmalı");
}
