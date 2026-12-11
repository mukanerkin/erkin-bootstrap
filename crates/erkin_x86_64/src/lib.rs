//! x86-64 hedefi: komut kodlayıcı, ELF64 yazıcı ve çekirdek IR'dan makine koduna
//! çeviri. Assembler, linker ya da libc kullanılmaz.

pub mod encode;
pub mod elf;
