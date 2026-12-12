//! Basamak 1: kitap projelerinin örnek koşucusu.
//!
//! `tests/kitap/<proje>/` bir uncle projesidir; `ornekler/` altındaki her örnek iki hedefte
//! (`x86_64-linux-elf` ve `vm`) `uncle run . with target:<hedef> [and args:…]` ile, proje kökü
//! çalışma dizini olarak koşar. Örnek düzeni (00-ortak):
//!
//! - `<ad>.cikti` (zorunlu): beklenen stdout, bayt bayt.
//! - `<ad>.args` (isteğe bağlı): `args:` değeri; sondaki satır sonları atılır. Göreli dosya
//!   yolları proje köküne göredir.
//! - `<ad>.girdi` (isteğe bağlı): stdin.
//! - `<ad>.kod` (isteğe bağlı): beklenen çıkış kodu; yoksa 0.
//! - `KAYNAK.md` (zorunlu): her `<ad>.cikti`'nin kaynağını adıyla anar.
//!
//! Sessiz değil: `.cikti`'siz örnek, tanınmayan dosya, `ornekler/`'i ya da `KAYNAK.md`'si olmayan
//! proje, `KAYNAK.md`'nin anmadığı örnek ve iki hedeften birindeki fark test hatasıdır; rapor
//! projeyi, örneği ve hedefi adlandırır. Her koşu projenin geçici bir kopyasında yapılır.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn root() -> PathBuf {
    std::fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

fn temp_dir(tag: &str) -> PathBuf {
    // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
    static SAYAC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-kitap-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Dizini (`cache/` ve `target/` hariç) geçici bir yere `<geçici>/<ad>` olarak kopyalar.
fn kopyala(from: &Path) -> PathBuf {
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
    let ad = from.file_name().unwrap().to_str().unwrap().to_string();
    let to = temp_dir(&ad).join(&ad);
    rec(from, &to);
    to
}

const HEDEFLER: [&str; 2] = ["x86_64-linux-elf", "vm"];

/// Bir örneğin dosyaları.
#[derive(Default)]
struct Ornek {
    args: Option<String>,
    girdi: Option<Vec<u8>>,
    cikti: Option<Vec<u8>>,
    kod: Option<String>,
}

/// Bir projenin `ornekler/` dizinini okur; düzen hatası açıklamasıyla döner.
fn ornekleri_oku(proje: &Path, ad: &str) -> Result<BTreeMap<String, Ornek>, String> {
    let dir = proje.join("ornekler");
    if !proje.join("src/config.erkin").is_file() {
        return Err(format!("{ad}: uncle projesi değil (`src/config.erkin` yok)"));
    }
    if !dir.is_dir() {
        return Err(format!("{ad}: `ornekler/` dizini yok"));
    }
    let mut ornekler: BTreeMap<String, Ornek> = BTreeMap::new();
    let mut kaynak = None;
    let mut girdiler: Vec<PathBuf> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    girdiler.sort();
    for yol in girdiler {
        let dosya = yol.file_name().unwrap().to_string_lossy().into_owned();
        if yol.is_dir() {
            return Err(format!("{ad}: `ornekler/` altında tanınmayan dizin: `{dosya}`"));
        }
        if dosya == "KAYNAK.md" {
            kaynak = Some(std::fs::read_to_string(&yol).unwrap());
            continue;
        }
        let Some((kok, uzanti)) = dosya.rsplit_once('.').filter(|(k, _)| !k.is_empty()) else {
            return Err(format!("{ad}: `ornekler/` altında tanınmayan dosya: `{dosya}`"));
        };
        let o = ornekler.entry(kok.to_string()).or_default();
        let baytlar = std::fs::read(&yol).unwrap();
        let metin = || String::from_utf8(baytlar.clone()).map_err(|_| format!("{ad}: `{dosya}` UTF-8 değil"));
        match uzanti {
            "args" => {
                let a = metin()?.trim_end_matches(['\n', '\r']).to_string();
                if a.is_empty() {
                    return Err(format!("{ad}: `{dosya}` boş"));
                }
                o.args = Some(a);
            }
            "girdi" => o.girdi = Some(baytlar),
            "cikti" => o.cikti = Some(baytlar),
            "kod" => o.kod = Some(metin()?.trim().to_string()),
            _ => return Err(format!("{ad}: `ornekler/` altında tanınmayan dosya: `{dosya}` (uzantılar: .args .girdi .cikti .kod)")),
        }
    }
    let Some(kaynak) = kaynak else {
        return Err(format!("{ad}: `ornekler/KAYNAK.md` yok (her `.cikti`'nin kaynağı yazılır)"));
    };
    if ornekler.is_empty() {
        return Err(format!("{ad}: `ornekler/` altında hiç örnek yok"));
    }
    for (kok, o) in &ornekler {
        if o.cikti.is_none() {
            return Err(format!("{ad}/{kok}: `{kok}.cikti` yok (beklenen stdout zorunlu)"));
        }
        if !kaynak.contains(&format!("{kok}.cikti")) {
            return Err(format!("{ad}/{kok}: `KAYNAK.md` `{kok}.cikti`'nin kaynağını anmıyor"));
        }
    }
    Ok(ornekler)
}

/// Örneği bir hedefte koşturur; beklenenden farkı açıklamasıyla döner.
fn kos(proje: &Path, ad: &str, kok: &str, o: &Ornek, hedef: &str) -> Option<String> {
    let kim = format!("{ad}/{kok} ({hedef})");
    let beklenen_kod: i32 = match o.kod.as_deref().map(str::parse).unwrap_or(Ok(0)) {
        Ok(k) => k,
        Err(_) => return Some(format!("{kim}: `.kod` sayı değil: `{}`", o.kod.as_deref().unwrap_or(""))),
    };
    let p = kopyala(proje);
    let mut args = vec!["run".to_string(), ".".to_string(), "with".to_string(), format!("target:{hedef}")];
    if let Some(a) = &o.args {
        args.push("and".to_string());
        args.push(format!("args:{a}"));
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_uncle"))
        .current_dir(&p)
        .env("UNCLE_CONTRACTS_DIR", root().join("contracts"))
        .env("UNCLE_LIB_DIR", root().join("lib"))
        .env("ERKIN_HOME", p.parent().unwrap().join("erkin-home"))
        .args(&args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Girdi ayrı iş parçacığında yazılır: program okumadan yazarsa boru tıkanmasın.
    let mut stdin = child.stdin.take().unwrap();
    let girdi = o.girdi.clone().unwrap_or_default();
    let yazici = std::thread::spawn(move || {
        // Program girdinin hepsini okumadan çıkabilir; kırık boru hata sayılmaz.
        let _ = stdin.write_all(&girdi);
    });
    let cikis = child.wait_with_output().unwrap();
    yazici.join().unwrap();
    let kod = cikis.status.code();
    let beklenen = o.cikti.as_ref().unwrap();
    if kod == Some(beklenen_kod) && &cikis.stdout == beklenen {
        return None;
    }
    Some(format!(
        "{kim}: beklenen çıkış {beklenen_kod}, gelen {kod:?}\n  beklenen stdout: {:?}\n  gelen stdout:    {:?}\n  stderr: {}",
        String::from_utf8_lossy(beklenen),
        String::from_utf8_lossy(&cikis.stdout),
        String::from_utf8_lossy(&cikis.stderr)
    ))
}

/// `kok` altındaki her projenin her örneğini iki hedefte koşturur. Koşulan (örnek, hedef)
/// sayısı ve bütün hatalar döner.
fn kitap_kos(kok: &Path, yalniz: Option<&str>) -> (usize, Vec<String>) {
    let mut projeler: Vec<PathBuf> = std::fs::read_dir(kok).unwrap().map(|e| e.unwrap().path()).collect();
    projeler.sort();
    let mut hatalar = Vec::new();
    let mut sayi = 0;
    for proje in projeler {
        let ad = proje.file_name().unwrap().to_string_lossy().into_owned();
        if yalniz.is_some_and(|y| y != ad) {
            continue;
        }
        if !proje.is_dir() {
            hatalar.push(format!("{ad}: `tests/kitap/` altında yalnız proje dizinleri olur"));
            continue;
        }
        let ornekler = match ornekleri_oku(&proje, &ad) {
            Ok(o) => o,
            Err(e) => {
                hatalar.push(e);
                continue;
            }
        };
        for (ornek, o) in &ornekler {
            for hedef in HEDEFLER {
                sayi += 1;
                if let Some(h) = kos(&proje, &ad, ornek, o, hedef) {
                    hatalar.push(h);
                }
            }
        }
    }
    (sayi, hatalar)
}

/// Bütün kitap örnekleri iki hedefte geçer.
#[test]
fn kitap_ornekleri_iki_hedefte() {
    let (sayi, hatalar) = kitap_kos(&root().join("tests/kitap"), None);
    eprintln!("tests/kitap: {sayi} (örnek, hedef) koşuldu");
    assert!(hatalar.is_empty(), "{} hata ({sayi} koşu):\n{}", hatalar.len(), hatalar.join("\n"));
    assert!(sayi >= 4, "en az örnek port koşmalı: {sayi}");
}

/// Koşucunun kanıtı: kitaptan bağımsız örnek port, iki örnek × iki hedef.
#[test]
fn kitap_kosucusu_ornek() {
    let (sayi, hatalar) = kitap_kos(&root().join("tests/kitap"), Some("ornek_selam"));
    assert!(hatalar.is_empty(), "{}", hatalar.join("\n"));
    assert_eq!(sayi, 4, "ornek_selam: iki örnek iki hedefte koşmalı");
}

// ---- Düzen hataları: geçici bir kitap dizininde ----

/// Örnek portun kopyasını tek projeli geçici bir kitap dizinine koyar: (kitap dizini, proje).
fn gecici_kitap() -> (PathBuf, PathBuf) {
    let p = kopyala(&root().join("tests/kitap/ornek_selam"));
    (p.parent().unwrap().to_path_buf(), p)
}

fn tek_hata(kitap: &Path, parca: &str) {
    let (_, hatalar) = kitap_kos(kitap, None);
    assert_eq!(hatalar.len(), 1, "tek hata bekleniyordu: {hatalar:?}");
    assert!(hatalar[0].contains(parca), "`{parca}` bekleniyordu: {}", hatalar[0]);
}

#[test]
fn kitap_kosucusu_eksik_cikti() {
    let (kitap, p) = gecici_kitap();
    std::fs::write(p.join("ornekler/yeni.girdi"), "x\n").unwrap();
    tek_hata(&kitap, "ornek_selam/yeni: `yeni.cikti` yok");
}

#[test]
fn kitap_kosucusu_taninmayan_uzanti() {
    let (kitap, p) = gecici_kitap();
    std::fs::write(p.join("ornekler/selam.txt"), "x\n").unwrap();
    tek_hata(&kitap, "tanınmayan dosya: `selam.txt`");
}

#[test]
fn kitap_kosucusu_ornekler_yok() {
    let (kitap, p) = gecici_kitap();
    std::fs::remove_dir_all(p.join("ornekler")).unwrap();
    tek_hata(&kitap, "ornek_selam: `ornekler/` dizini yok");
}

#[test]
fn kitap_kosucusu_kaynak_anmiyor() {
    let (kitap, p) = gecici_kitap();
    let k = std::fs::read_to_string(p.join("ornekler/KAYNAK.md")).unwrap();
    std::fs::write(p.join("ornekler/KAYNAK.md"), k.replace("girdili.cikti", "")).unwrap();
    tek_hata(&kitap, "`KAYNAK.md` `girdili.cikti`'nin kaynağını anmıyor");
}

#[test]
fn kitap_kosucusu_yanlis_cikti_hedefi_adlandirir() {
    let (kitap, p) = gecici_kitap();
    std::fs::write(p.join("ornekler/girdili.cikti"), "yanlış\n").unwrap();
    let (sayi, hatalar) = kitap_kos(&kitap, None);
    assert_eq!(sayi, 4);
    assert_eq!(hatalar.len(), 2, "iki hedefte de fark: {hatalar:?}");
    assert!(hatalar[0].starts_with("ornek_selam/girdili (x86_64-linux-elf)"), "{}", hatalar[0]);
    assert!(hatalar[1].starts_with("ornek_selam/girdili (vm)"), "{}", hatalar[1]);
}

#[test]
fn kitap_kosucusu_tek_hedef_farki() {
    // Statik tamponun adresi iki hedefte farklıdır (makine 0x401000, vm 1<<32; bkz. b0.rs):
    // makine kodu 1, VM 0 döner. Beklenen 1 iken yalnız VM'yi adlandıran hatalar çıkmalı.
    let (kitap, p) = gecici_kitap();
    std::fs::write(p.join("src/ornek_selam.erkin"), "@metal\nstatic t[8]\nfn main() {\n    return (t >> 12) & 255\n}\n").unwrap();
    for f in ["selam", "girdili"] {
        for u in ["args", "girdi"] {
            let _ = std::fs::remove_file(p.join(format!("ornekler/{f}.{u}")));
        }
        std::fs::write(p.join(format!("ornekler/{f}.cikti")), "").unwrap();
        std::fs::write(p.join(format!("ornekler/{f}.kod")), "1\n").unwrap();
    }
    let (sayi, hatalar) = kitap_kos(&kitap, None);
    assert_eq!(sayi, 4);
    assert_eq!(hatalar.len(), 2, "yalnız vm farklı olmalı: {hatalar:?}");
    for h in &hatalar {
        assert!(h.contains("(vm): beklenen çıkış 1, gelen Some(0)"), "{h}");
    }
}

/// `tests/` dizini olan her kitap projesinin `uncle test`'i iki hedefte geçer (uncle test her testi
/// zaten iki hedefte koşturur). Bu testler başka hiçbir yerde koşmadığı için sessiz kalmasınlar.
#[test]
fn kitap_projelerinin_uncle_testleri() {
    let kitap = root().join("tests/kitap");
    let mut adlar: Vec<PathBuf> = std::fs::read_dir(&kitap)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("tests").is_dir())
        .collect();
    adlar.sort();
    assert!(adlar.len() >= 2, "en az c_aralik ve zig_chip8'in testleri bekleniyordu: {adlar:?}");
    let mut hatalar = Vec::new();
    for proje in &adlar {
        let p = kopyala(proje);
        let out = Command::new(env!("CARGO_BIN_EXE_uncle"))
            .current_dir(p.parent().unwrap())
            .env("UNCLE_CONTRACTS_DIR", root().join("contracts"))
            .env("UNCLE_LIB_DIR", root().join("lib"))
            .env("ERKIN_HOME", p.parent().unwrap().join("erkin-home"))
            .args(["test", p.file_name().unwrap().to_str().unwrap()])
            .stdin(Stdio::null())
            .output()
            .unwrap();
        if !out.status.success() {
            hatalar.push(format!(
                "{}: uncle test başarısız ({:?})\n{}{}",
                proje.file_name().unwrap().to_string_lossy(),
                out.status.code(),
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            ));
        }
    }
    assert!(hatalar.is_empty(), "kitap projelerinin uncle testleri:\n{}", hatalar.join("\n"));
}
