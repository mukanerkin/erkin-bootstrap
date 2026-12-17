//! Erkin's syntax layer: source locations, diagnostics, lexer, AST and parser.
//!
//! It sits at the bottom of the dependency chain; it depends on no other Erkin crate.

pub mod ast;
pub mod diag;
pub mod lexer;
pub mod parser;
pub mod span;
