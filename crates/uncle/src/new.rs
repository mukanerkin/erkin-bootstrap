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

/// Ad kuralı: `[a-z0-9_-]+`, en az bir karakter.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'-'))
}

/// `parent/<name>` altında proje iskeletini kurar. Hedef varsa hiçbir şey ezilmez.
pub fn create_project(parent: &Path, name: &str) -> Result<PathBuf, Diagnostic> {
    if !valid_name(name) {
        return Err(diag::invalid_project_name(name));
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
