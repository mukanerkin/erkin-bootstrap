//! `uncle new`: a new project skeleton.

use erkin_syntax::diag::{self, Diagnostic};
use std::fs;
use std::path::{Path, PathBuf};

const MAIN_SRC: &str = "\
@metal

fn main() {
    let msg = \"hello, world\\n\"
    syscall(1, 1, msg, len(\"hello, world\\n\"))   // write(stdout, ...)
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
// expected-exit: 0
// expected-stdout: hello, world\\n
";

/// Name rule: `[a-z_][a-z0-9_]*`. The project name is the module name of the entry file (`src/<name>.erkin`);
/// a name that is not an identifier would give E0063 at `check` (B1).
fn valid_name(name: &str) -> bool {
    matches!(name.bytes().next(), Some(b'a'..=b'z' | b'_')) && name.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_'))
}

/// Builds the project skeleton under `parent/<name>`. Nothing is overwritten if the target exists.
pub fn create_project(parent: &Path, name: &str) -> Result<PathBuf, Diagnostic> {
    if !valid_name(name) {
        let fixed = name.replace('-', "_");
        return Err(diag::invalid_new_name(name, valid_name(&fixed).then_some(fixed.as_str())));
    }
    let root = parent.join(name);
    let shown = root.display().to_string();
    // `create_dir` (not create_dir_all): fails on an existing directory instead of overwriting.
    if root.exists() {
        return Err(diag::path_exists(&shown));
    }
    let io = |e: std::io::Error| diag::io(&shown, e);
    fs::create_dir(&root).map_err(io)?;
    fs::create_dir_all(root.join("src/contracts")).map_err(io)?;
    fs::create_dir_all(root.join("tests")).map_err(io)?;
    fs::write(root.join("src").join(format!("{name}.erkin")), MAIN_SRC).map_err(io)?;
    fs::write(root.join("src/config.erkin"), CONFIG_SRC).map_err(io)?;
    fs::write(root.join("tests/hello.erkin"), format!("{TEST_HEADER}\n{MAIN_SRC}")).map_err(io)?;
    Ok(root)
}
