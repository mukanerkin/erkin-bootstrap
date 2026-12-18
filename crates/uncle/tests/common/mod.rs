//! Shared test helper: the location of the official packages (`erkin-contracts`).
//!
//! The optional contracts (`dbc`, `region`, `alloc`), the profiles and `lib/` do not ship with uncle; they live in the `erkin-contracts`
//! repository, which is attached to this repository as the git submodule `packages/erkin-contracts`.
//! Tests pass that path as `ERKIN_HOME`: uncle searches `$ERKIN_HOME/contracts` and `$ERKIN_HOME/lib`.
//! Changing the path moves all the tests.

use std::path::{Path, PathBuf};

/// Root of the official packages (`<repo>/packages/erkin-contracts`), with its absolute path.
pub fn packages() -> PathBuf {
    packages_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

/// `root/packages/erkin-contracts`. If the submodule is not cloned (directory missing or empty) this is
/// not passed over silently: it fails with a named error that suggests `git submodule update --init`.
pub fn packages_in(root: &Path) -> PathBuf {
    let path = root.join("packages/erkin-contracts");
    let complete = ["contracts/dbc.erkin", "contracts/region.erkin", "lib/text.erkin"].iter().all(|f| path.join(f).is_file());
    assert!(
        complete,
        "official packages not found: {} is not cloned; run `git submodule update --init` in the repo root",
        path.display()
    );
    std::fs::canonicalize(&path).unwrap()
}
