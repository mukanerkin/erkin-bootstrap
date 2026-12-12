//! `uncle new`: yeni proje iskeleti.

use erkin_syntax::diag::{self, Diagnostic};
use std::fs;
use std::path::{Path, PathBuf};

const MAIN_SRC: &str = "\
@metal

fn main() {
    let msg = \"merhaba, dünya\\n\"
    syscall(1, 1, msg, len(\"merhaba, dünya\\n\"))   // write(stdout, ...)
    return 0
}
";

const CONFIG_SRC: &str = "\
layer = metal
target = x86_64-linux-elf
profile = none
contracts = []
";

const TEST_HEADER: &str = "\
// beklenen-cikis: 0
// beklenen-stdout: merhaba, dünya\\n
";

/// Ad kuralı: `[a-z_][a-z0-9_]*`. Proje adı giriş dosyasının (`src/<ad>.erkin`) modül adıdır;
/// tanımlayıcı olmayan ad `check`'te E0063 olurdu (B1).
fn valid_name(name: &str) -> bool {
    matches!(name.bytes().next(), Some(b'a'..=b'z' | b'_')) && name.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
}

/// `parent/<name>` altında proje iskeletini kurar. Hedef varsa hiçbir şey ezilmez.
pub fn create_project(parent: &Path, name: &str) -> Result<PathBuf, Diagnostic> {
    if !valid_name(name) {
        let fixed = name.replace('-', "_");
        return Err(diag::invalid_new_name(name, valid_name(&fixed).then_some(fixed.as_str())));
    }
    let root = parent.join(name);
    let shown = root.display().to_string();
    // `create_dir` (create_dir_all değil): var olan dizinde hata verir, ezmez.
    if root.exists() {
        return Err(diag::path_exists(&shown));
    }
    let io = |e: std::io::Error| diag::io(&shown, e);
    fs::create_dir(&root).map_err(io)?;
    fs::create_dir_all(root.join("src/contracts")).map_err(io)?;
    fs::create_dir_all(root.join("tests")).map_err(io)?;
    fs::write(root.join("src").join(format!("{name}.erkin")), MAIN_SRC).map_err(io)?;
    fs::write(root.join("src/config.erkin"), CONFIG_SRC).map_err(io)?;
    fs::write(root.join("tests/merhaba.erkin"), format!("{TEST_HEADER}\n{MAIN_SRC}")).map_err(io)?;
    Ok(root)
}
