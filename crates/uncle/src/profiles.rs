//! The official profiles: the files of `erkin-contracts/profiles`, embedded in the `uncle` binary (Step 4.5,
//! design `b45-core-consolidation.md` §1.7), searched after the project, the user's and the install tiers.
//!
//! The submodule stays the source of truth: the texts are `include_str!`ed from it, and a test fails when its
//! `profiles/` holds a file this table does not list (or lists one it does not hold, or the text differs).

/// `(profile name, source text)`, sorted by name.
pub const FILES: &[(&str, &str)] = &[
    ("aerospace", include_str!("../../../packages/erkin-contracts/profiles/aerospace.erkin")),
    ("web", include_str!("../../../packages/erkin-contracts/profiles/web.erkin")),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_profiles_equal_submodule() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/erkin-contracts/profiles");
        let mut on_disk: Vec<String> = std::fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("{}: {e}; run `git submodule update --init`", dir.display()))
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter_map(|f| f.strip_suffix(".erkin").map(str::to_string))
            .collect();
        on_disk.sort();
        let embedded: Vec<String> = FILES.iter().map(|(n, _)| n.to_string()).collect();
        assert_eq!(embedded, on_disk, "the embedded table and erkin-contracts/profiles must list the same files");
        for (name, text) in FILES {
            let disk = std::fs::read_to_string(dir.join(format!("{name}.erkin"))).unwrap();
            assert_eq!(*text, disk, "the embedded `{name}` differs from erkin-contracts/profiles/{name}.erkin");
        }
    }
}
