//! Data types of loaded contracts. The loading logic is written in a separate task.

use erkin_core::ir::{FuncId, Module};
use erkin_syntax::span::Span;
use std::collections::HashMap;
use std::path::PathBuf;

/// A single contract, resolved and lowered to IR.
#[derive(Debug, Clone)]
pub struct LoadedContract {
    pub name: String,
    /// `[itself, the underlying one, ...]`: the files of the `extends` chain.
    pub chain: Vec<PathBuf>,
    /// Hooks, helpers and (for `base.`) the functions of the underlying contracts.
    pub module: Module,
    /// `None` → the default form: `<word> <expr> { <block> }`.
    pub parse_hook: Option<FuncId>,
    /// `None` → the contract has no `lower` hook; its word cannot be used as a statement (E0045).
    pub lower_hook: Option<FuncId>,
    /// The `program(prog)` hook; runs on the node tree after the whole file has been read.
    pub program_hook: Option<FuncId>,
    pub keywords: Vec<String>,
    pub layers: Vec<(String, Span)>,
    /// B2: `provides` (merged along the chain): the capabilities the contract provides.
    pub provides: Vec<String>,
    /// B2: `libs` (merged along the chain): the module path and its location in the contract file it was written in.
    pub libs: Vec<LibRef>,
}

/// A module in the `libs` list: path, location and the contract file the location belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct LibRef {
    pub module: String,
    pub span: Span,
    pub file: PathBuf,
}

/// All contracts loaded in a compilation.
#[derive(Debug, Clone, Default)]
pub struct ContractSet {
    pub contracts: Vec<LoadedContract>,
    /// The words of ALL loaded contracts → index into `contracts`.
    pub keywords: HashMap<String, usize>,
    /// Listed in the config? Only those that came in through `uses` are `false`.
    pub exposed: Vec<bool>,
}
