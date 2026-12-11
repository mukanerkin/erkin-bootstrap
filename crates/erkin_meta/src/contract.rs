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
    pub lower_hook: FuncId,
    pub keywords: Vec<String>,
    pub layers: Vec<(String, Span)>,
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
