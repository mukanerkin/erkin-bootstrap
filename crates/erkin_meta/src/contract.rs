//! Yüklenmiş kontratların veri tipleri. Yükleme mantığı ayrı bir görevde yazılır.

use erkin_core::ir::{FuncId, Module};
use erkin_syntax::span::Span;
use std::collections::HashMap;
use std::path::PathBuf;

/// Çözülmüş ve IR'a indirilmiş tek bir kontrat.
#[derive(Debug, Clone)]
pub struct LoadedContract {
    pub name: String,
    /// `[kendisi, alttaki, ...]`: `extends` zincirinin dosyaları.
    pub chain: Vec<PathBuf>,
    /// Kancalar, yardımcılar ve (`base.` için) alttaki kontratların fonksiyonları.
    pub module: Module,
    /// `None` → varsayılan biçim: `<kelime> <ifade> { <blok> }`.
    pub parse_hook: Option<FuncId>,
    /// `None` → kontratın `lower` kancası yok; kelimesi deyim olarak kullanılamaz (E0045).
    pub lower_hook: Option<FuncId>,
    /// `program(prog)` kancası; bütün dosya okunduktan sonra düğüm ağacında koşar.
    pub program_hook: Option<FuncId>,
    pub keywords: Vec<String>,
    pub layers: Vec<(String, Span)>,
    /// B2: `provides` (zincirle birleşik): kontratın sağladığı yetenekler.
    pub provides: Vec<String>,
    /// B2: `libs` (zincirle birleşik): modül yolu ve yazıldığı kontrat dosyasındaki konumu.
    pub libs: Vec<LibRef>,
}

/// `libs` listesindeki bir modül: yol, konum ve konumun ait olduğu kontrat dosyası.
#[derive(Debug, Clone, PartialEq)]
pub struct LibRef {
    pub module: String,
    pub span: Span,
    pub file: PathBuf,
}

/// Bir derlemede yüklü bütün kontratlar.
#[derive(Debug, Clone, Default)]
pub struct ContractSet {
    pub contracts: Vec<LoadedContract>,
    /// Yüklü TÜM kontratların kelimeleri → `contracts` indeksi.
    pub keywords: HashMap<String, usize>,
    /// Config'te listelenmiş mi; yalnız `uses` ile gelenler `false`.
    pub exposed: Vec<bool>,
}
