//! The x86-64 target: instruction encoder, ELF64 writer and translation from the core IR
//! to machine code. No assembler, linker or libc is used.

pub mod codegen;
pub mod elf;
pub mod encode;

pub use codegen::compile;
