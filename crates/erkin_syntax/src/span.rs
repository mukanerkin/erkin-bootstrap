//! Kaynak konumu.

/// Kaynaktaki bir nokta. Satır ve sütun 1 tabanlıdır; sütun **karakter** sayar, bayt değil.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub line: u32,
    pub col: u32,
}
