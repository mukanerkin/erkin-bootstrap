//! The standard library: the files of `erkin-contracts/lib`, embedded in the `uncle` binary (design
//! `b45-core-consolidation.md` §1.4), so `use math` needs no copying and no `~/.erkin/lib`.
//!
//! The submodule stays the source of truth: the texts are `include_str!`ed from it, and a test fails when its `lib/`
//! holds a file this table does not list (or lists one it does not hold).

/// `(module name, source text)`, sorted by name.
pub const FILES: &[(&str, &str)] = &[
    ("args", include_str!("../../../packages/erkin-contracts/lib/args.erkin")),
    ("buf", include_str!("../../../packages/erkin-contracts/lib/buf.erkin")),
    ("decimal", include_str!("../../../packages/erkin-contracts/lib/decimal.erkin")),
    ("fmt_f64", include_str!("../../../packages/erkin-contracts/lib/fmt_f64.erkin")),
    ("io", include_str!("../../../packages/erkin-contracts/lib/io.erkin")),
    ("list", include_str!("../../../packages/erkin-contracts/lib/list.erkin")),
    ("map", include_str!("../../../packages/erkin-contracts/lib/map.erkin")),
    ("math", include_str!("../../../packages/erkin-contracts/lib/math.erkin")),
    ("mem", include_str!("../../../packages/erkin-contracts/lib/mem.erkin")),
    ("memmodel", include_str!("../../../packages/erkin-contracts/lib/memmodel.erkin")),
    ("mt19937", include_str!("../../../packages/erkin-contracts/lib/mt19937.erkin")),
    ("rand", include_str!("../../../packages/erkin-contracts/lib/rand.erkin")),
    ("text", include_str!("../../../packages/erkin-contracts/lib/text.erkin")),
    ("time", include_str!("../../../packages/erkin-contracts/lib/time.erkin")),
];

/// What `uncle check` and the diagnostics show as the "path" of an embedded file.
pub const PREFIX: &str = "<stdlib>";

/// The text of the embedded library `module`, if there is one.
pub fn find(module: &str) -> Option<&'static str> {
    FILES.iter().find(|(n, _)| *n == module).map(|(_, t)| *t)
}

/// The display path of the embedded library `module`.
pub fn path_of(module: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(format!("{PREFIX}/{module}.erkin"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_equals_submodule() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/erkin-contracts/lib");
        let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{}: {e}; run `git submodule update --init`", dir.display()))
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter_map(|f| f.strip_suffix(".erkin").map(str::to_string))
            .collect();
        on_disk.sort();
        let embedded: Vec<String> = FILES.iter().map(|(n, _)| n.to_string()).collect();
        assert_eq!(embedded, on_disk, "the embedded table and erkin-contracts/lib must list the same files");
        for (name, text) in FILES {
            let disk = std::fs::read_to_string(dir.join(format!("{name}.erkin"))).unwrap();
            assert_eq!(*text, disk, "the embedded `{name}` differs from erkin-contracts/lib/{name}.erkin");
        }
    }
}
