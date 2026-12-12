//! Kaynak konumu.

/// Kaynaktaki bir nokta. Satır ve sütun 1 tabanlıdır; sütun **karakter** sayar, bayt değil.
/// `file`, birleşik programın dosya tablosundaki indekstir; 0 tek dosya ya da giriş dosyasıdır
/// (kontrat dosyaları da 0 ile ayrıştırılır).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub line: u32,
    pub col: u32,
    pub file: u32,
}

impl Span {
    /// Dosya 0'da bir konum.
    pub const fn new(line: u32, col: u32) -> Span {
        Span { line, col, file: 0 }
    }
}
