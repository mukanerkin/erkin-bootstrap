//! Testlerin ortak yardımcısı: resmi paketlerin (`erkin-contracts`) yeri.
//!
//! `match`, `enum` kontratları ve `lib/` uncle ile gelmez; `erkin-contracts` deposundadır ve bu
//! depoya `paketler/erkin-contracts` git submodule'ü olarak bağlıdır. Testler o yolu
//! `ERKIN_HOME` olarak verir: uncle `$ERKIN_HOME/contracts` ve `$ERKIN_HOME/lib`'i arar.
//! Yolu değiştirmek bütün testleri taşır.

use std::path::{Path, PathBuf};

/// Resmi paketlerin kökü (`<depo>/paketler/erkin-contracts`), mutlak yoluyla.
pub fn paketler() -> PathBuf {
    paketler_kokte(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

/// `kok/paketler/erkin-contracts`. Submodule klonlanmamışsa (dizin yok ya da boş) sessizce
/// geçilmez: `git submodule update --init` öneren adlandırılmış bir hatayla düşer.
pub fn paketler_kokte(kok: &Path) -> PathBuf {
    let yol = kok.join("paketler/erkin-contracts");
    let tam = ["contracts/match.erkin", "contracts/enum.erkin", "lib/text.erkin"].iter().all(|f| yol.join(f).is_file());
    assert!(
        tam,
        "resmi paketler bulunamadı: {} klonlanmamış; depo kökünde `git submodule update --init` çalıştırın",
        yol.display()
    );
    std::fs::canonicalize(&yol).unwrap()
}
