//! M4-3 Görev 1'in temel sınamaları: `types` kontratı yapıları (C yerleşimi), dizileri,
//! işaretçileri, `e.f`/`e[i]` erişimini (otomatik işaretçi dahil), türlü `static`'i ve
//! değersiz `let`'i anlamlandırır; bilinmeyen alanı ve `@app`'te işaretçi aritmetiğini reddeder.
//! Ortam değişkenleri yalnız alt sürece verilir.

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
    let d = std::env::temp_dir().join(format!("uncle-m43t-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn contracts_dir() -> PathBuf {
    std::fs::canonicalize(root().join("contracts")).expect("depo kökünde contracts/ olmalı")
}

/// Kurulum dizini depodaki `contracts/`; kullanıcı dizini boş bir geçici dizin.
fn uncle() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_uncle"));
    c.env("UNCLE_CONTRACTS_DIR", contracts_dir()).env("ERKIN_HOME", temp_dir("home"));
    c
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// `tests/m43/basic/<ad>` projesini (cache/target hariç) geçici bir dizine kopyalar.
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
    rec(&root().join("tests/m43/basic").join(ad), &to);
    to
}

/// `tur` projesini kopyalar, girişine `kaynak` yazar; `liste` verilirse config'teki listeyi değiştirir.
fn tur(kaynak: &str, liste: Option<&str>) -> PathBuf {
    let dir = kopyala("type");
    std::fs::write(dir.join("src/type.erkin"), kaynak).unwrap();
    if let Some(l) = liste {
        let yol = dir.join("src/config.erkin");
        let cfg = std::fs::read_to_string(&yol).unwrap();
        std::fs::write(&yol, cfg.replace("contracts = [types]", &format!("contracts = {l}"))).unwrap();
    }
    dir
}

fn komut(alt: &str, dir: &Path) -> Output {
    uncle().arg(alt).arg(dir).output().unwrap()
}

/// `kaynak`ı `contracts = [types]` ile çalıştırır ve çıkış kodunu döndürür.
fn kos(kaynak: &str) -> i32 {
    let o = komut("run", &tur(kaynak, None));
    assert!(o.stderr.is_empty(), "teşhis olmamalı: {}", out(&o));
    o.status.code().unwrap_or_else(|| panic!("çıkış kodu yok: {}", out(&o)))
}

/// Teşhis beklenir: çıkış 2, stdout boş, çıktı dosyası yazılmamış; stderr döner.
fn teshis(kaynak: &str) -> String {
    let dir = tur(kaynak, None);
    let o = komut("compile", &dir);
    assert_eq!(o.status.code(), Some(2), "teşhis çıkış kodu 2 olmalı: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout boş olmalı: {}", out(&o));
    assert!(!dir.join("target").exists(), "teşhiste çıktı yazılmamalı");
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// Çok denetimli program: 0 dönmeli; başka bir değer düşen denetimin numarasıdır.
fn gecer(kaynak: &str, gerekce: &str) {
    assert_eq!(kos(kaynak), 0, "{gerekce}: çıkış kodu düşen denetimin numarası");
}

#[test]
fn yapi_yerlesimi() {
    // a@0, b@4 (u32 hizası), c@8; boyut 12 (hiza 4'ün katı): `[S; 2]`'de eleman aralığı 12.
    gecer(
        "@metal
struct S { a: u8, b: u32, c: u16 }
static tab: [S; 2]
fn main() {
    let s: S
    s.a = 1
    s.b = 7
    s.c = 0xBEEF
    if load32(&s as word + 4) != 7 { return 1 }
    if load16(&s as word + 8) != 0xBEEF { return 2 }
    if load8(&s as word) != 1 { return 3 }
    if (&tab[1] as word) - (&tab[0] as word) != 12 { return 4 }
    tab[1].c = 5
    if load16(&tab as word + 20) != 5 { return 5 }
    return 0
}
",
        "C yerleşimi",
    );
}

#[test]
fn ic_ice_yapi_ve_dizi() {
    // In: x@0, y@2 (3 bayt), boyut 6 (hiza 2). Out: a@0, i@2 (i.y@4), z@8, boyut 12.
    gecer(
        "@metal
struct In {
    x: u16
    y: [u8; 3]
}
struct Out { a: u8, i: In, z: u32 }
fn main() {
    let o: Out
    o.i.y[2] = 9
    o.z = 0x01020304
    o.i.x = 0x1234
    if load8(&o as word + 6) != 9 { return 1 }
    if load32(&o as word + 8) != 0x01020304 { return 2 }
    if load16(&o as word + 2) != 0x1234 { return 3 }
    if o.i.y[2] != 9 { return 4 }
    if (&o.i.y as word) - (&o as word) != 4 { return 5 }
    return 0
}
",
        "iç içe yapı ve dizi ofsetleri",
    );
}

#[test]
fn isaretli_alan_okuma() {
    gecer(
        "@metal
struct T { v: i8, w: i16 }
fn main() {
    let t: T
    t.v = -3
    t.w = -300
    if (t.v as i64) >= 0 { return 1 }
    if t.w as i64 != -300 { return 2 }
    if load8(&t as word) != 253 { return 3 }
    return 0
}
",
        "i8/i16 alan okuması işaretle genişler, yazma düşük baytları yazar",
    );
}

#[test]
fn isaretci_ile_alan() {
    gecer(
        "@metal
struct S { a: u8, b: u32 }
fn ayarla(p: *S, v: u32) {
    p.b = v
    return 0
}
fn main() {
    let s: S
    let p: *S = &s
    p.b = 5
    if s.b != 5 { return 1 }
    ayarla(&s, 9)
    if p.b != 9 { return 2 }
    if &p.b as word != &s.b as word { return 3 }
    return 0
}
",
        "işaretçiyle alan erişimi yapıyla aynı adres",
    );
}

#[test]
fn dizi_ve_isaretci_indeks() {
    gecer(
        "@metal
fn main() {
    let a: [u32; 4]
    a[2] = 11
    let q: *u32 = &a
    if q[2] != 11 { return 1 }
    if (q + 2)[0] != 11 { return 2 }
    let pa: *[u32; 4] = &a
    if pa[2] != 11 { return 3 }
    q[3] = 0xFFFFFFFF
    if a[3] != 0xFFFFFFFF { return 4 }
    if load32(&a as word + 12) != 0xFFFFFFFF { return 5 }
    return 0
}
",
        "dizi, *T ve *[T; N] indeksi aynı elemanı verir",
    );
}

#[test]
fn turlu_static() {
    gecer(
        "@metal
static say: u32
static tab: [u16; 8]
fn artir() {
    say = say + 1
    return 0
}
fn main() {
    artir()
    artir()
    tab[7] = 3
    if say != 2 { return 1 }
    if tab[7] != 3 { return 2 }
    if load16(&tab as word + 14) != 3 { return 3 }
    return 0
}
",
        "türlü skaler static load/store'a, static dizi static_buf'a iner",
    );
}

#[test]
fn degersiz_skaler_let() {
    assert_eq!(kos("@metal\nfn main() {\n    let x: u32\n    return x\n}\n"), 0, "değersiz türlü let sıfırla başlamalı");
}

#[test]
fn dize_u8_isaretci() {
    let k = kos("@sys\nfn main() -> u64 {\n    let s: *u8 = \"ab\"\n    let a: *u8 = argv(0)\n    if a[0] == 0 {\n        return 1\n    }\n    return s[1] as u64\n}\n");
    assert_eq!(k, 98, "dize *u8 olmalı, s[1] = 'b' = 98");
}

#[test]
fn bilinmeyen_alan_teshis() {
    let e = teshis("@metal\nstruct H { n: u32 }\nfn main() {\n    let h: H\n    return h.yok\n}\n");
    assert!(e.contains("E0045") && e.contains("types"), "types kontratının E0045'i beklenir: {e}");
    assert!(e.contains("`yok`") && e.contains("`H`"), "mesaj alan adını ve yapı adını anmalı: {e}");
    assert!(e.contains("type.erkin:5:12\n"), "konum field düğümü olmalı: {e}");
}

#[test]
fn app_isaretci_aritmetigi() {
    let e = teshis("@app\nfn f(p: *u32) -> u32 {\n    return (p + 1)[0]\n}\nfn main() -> u64 {\n    return 0\n}\n");
    assert!(e.contains("E0045") && e.contains("types"), "types kontratının E0045'i beklenir: {e}");
    assert!(e.contains("`@app`"), "mesaj `@app`'i anmalı: {e}");
    assert!(e.contains("type.erkin:3:13\n"), "konum ikili düğüm olmalı: {e}");
    let k = kos("@app\nfn f(p: *u32) -> u32 {\n    return p[1]\n}\nfn main() -> u64 {\n    let a: [u32; 2]\n    a[1] = 7\n    return f(&a) as u64\n}\n");
    assert_eq!(k, 7, "@app'te p[i] serbest olmalı");
}

// ── Görev 3: Görev 2'nin "test edilmedi" dediği dört durum ──

#[test]
fn skaler_static_adresi() {
    // `&s` (türlü skaler static) → `*u32`; adın kendisi adrestir, okuma/yazma aynı belleği görür.
    let k = kos("@sys\nstatic s: u32\nfn main() -> u64 {\n    let p: *u32 = &s\n    p[0] = 41\n    s = s + 1\n    return p[0] as u64\n}\n");
    assert_eq!(k, 42, "&s ile yazılan değer s ile okunmalı, s'ye yazılan p ile");
}

#[test]
fn yapi_donen_fonksiyon_teshis() {
    let e = teshis("@sys\nstruct S { a: u8 }\nfn f() -> S {\n    return 0\n}\nfn main() -> u64 {\n    return 0\n}\n");
    assert!(e.contains("E0045") && e.contains("types"), "types kontratının E0045'i beklenir: {e}");
    assert!(e.contains("`f`") && e.contains("`S`") && e.contains("işaretçi"), "mesaj fonksiyonu, türü ve işaretçi önerisini anmalı: {e}");
    assert!(e.contains("type.erkin:3:1\n"), "konum fonksiyon olmalı: {e}");
}

#[test]
fn yapi_ile_karsilastirma_teshis() {
    let e = teshis("@sys\nstruct S { a: u8 }\nfn main() -> u64 {\n    let h: S\n    if h == 0 {\n        return 1\n    }\n    return 0\n}\n");
    assert!(e.contains("`S`") && e.contains("işaretçi"), "mesaj yapı adını ve işaretçi önerisini anmalı: {e}");
    assert!(e.contains("type.erkin:5:8\n"), "konum ikili düğüm olmalı: {e}");
    let e = teshis("@sys\nfn main() -> u64 {\n    let a: [u8; 4]\n    let x = a + 1\n    return 0\n}\n");
    assert!(e.contains("`[u8; 4]`"), "mesaj dizi türünü yazıldığı gibi anmalı: {e}");
    assert!(e.contains("type.erkin:4:13\n"), "konum ikili düğüm olmalı: {e}");
}

#[test]
fn yapiyi_word_parametreye_gecirme_teshis() {
    // Türsüz (`word`) parametre de yapıyı değerle alamaz: işaretçi önerilir, konum argüman.
    let e = teshis("@metal\nstruct S { a: u8 }\nfn g(x) {\n    return x\n}\nfn main() {\n    let h: S\n    return g(h)\n}\n");
    assert!(e.contains("`S`") && e.contains("işaretçi"), "mesaj yapı adını ve işaretçi önerisini anmalı: {e}");
    assert!(e.contains("type.erkin:8:14\n"), "konum argüman olmalı: {e}");
}
