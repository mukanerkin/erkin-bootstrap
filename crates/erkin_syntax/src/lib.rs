//! Erkin'in sözdizimi katmanı: kaynak konumları, teşhisler, lexer, AST ve parser.
//!
//! Bağımlılık zincirinin en altındadır; başka hiçbir Erkin crate'ine bağlı değildir.

pub mod ast;
pub mod diag;
pub mod lexer;
pub mod parser;
pub mod span;
