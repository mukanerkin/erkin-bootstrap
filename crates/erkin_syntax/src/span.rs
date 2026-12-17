//! Source location.

/// A point in the source. Line and column are 1-based; the column counts **characters**, not bytes.
/// `file` is the index in the combined program's file table; 0 is the single file or the entry file
/// (contract files are also parsed with 0).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub line: u32,
    pub col: u32,
    pub file: u32,
}

impl Span {
    /// A location in file 0.
    pub const fn new(line: u32, col: u32) -> Span {
        Span { line, col, file: 0 }
    }
}
