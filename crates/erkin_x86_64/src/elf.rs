//! ELF64 writer (W^X, compact).
//!
//! File: ELF header + one program header per segment + text, then rodata, then data, each
//! placed directly after the previous content (data is aligned to 8). There is no padding the
//! loader does not need, and the file ends at the last byte of the last segment that has file
//! content. There are no section headers.
//!
//! Memory: Linux only requires `p_offset ≡ p_vaddr (mod p_align)`, so each segment gets the
//! virtual address on the first page after the previous segment that keeps that congruence
//! (`p_vaddr = BASE + page_up(previous end) + p_offset % 0x1000`). Text is `R|X`, rodata `R`,
//! data and BSS `R|W`; a page never holds two segments, so no page is both writable and
//! executable (W^X). BSS takes no space in the file.

/// The base virtual address the program is loaded at.
pub const BASE: u64 = 0x400000;

const PAGE: u64 = 0x1000;
const EHDR_SIZE: u64 = 64;
const PHDR_SIZE: u64 = 56;

const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const PF_R: u32 = 4;

/// The virtual addresses of text, rodata, data and BSS.
pub struct Layout {
    pub text_vaddr: u64,
    pub rodata_vaddr: u64,
    /// The initialised data segment (unused if there is none).
    pub data_vaddr: u64,
    pub bss_vaddr: u64,
}

/// The next page boundary.
fn page_up(x: u64) -> u64 {
    x.div_ceil(PAGE) * PAGE
}

fn align8(x: u64) -> u64 {
    x.div_ceil(8) * 8
}

/// File offsets and virtual addresses (relative to `BASE`) of every segment, plus the header size.
struct Plan {
    headers: u64,
    phnum: u64,
    ro_off: u64,
    ro_v: u64,
    data_off: u64,
    data_v: u64,
    bss_off: u64,
    bss_v: u64,
}

fn plan(text_len: usize, rodata_len: usize, data_len: usize, bss_len: u64) -> Plan {
    let phnum = 1 + (rodata_len > 0) as u64 + (data_len > 0) as u64 + (bss_len > 0) as u64;
    let headers = EHDR_SIZE + PHDR_SIZE * phnum;
    let text_end = headers + text_len as u64;
    // `file` is the end of the file content so far, `vend` the end of the memory image so far.
    let mut file = text_end;
    let mut vend = text_end;
    // The next segment starts on a fresh page, at the same offset within it as in the file.
    let place = |off: u64, vend: u64| page_up(vend) + off % PAGE;
    let ro_off = file;
    let ro_v = place(ro_off, vend);
    if rodata_len > 0 {
        file = ro_off + rodata_len as u64;
        vend = ro_v + rodata_len as u64;
    }
    let data_off = if data_len > 0 { align8(file) } else { file };
    let data_v = place(data_off, vend);
    if data_len > 0 {
        file = data_off + data_len as u64;
        vend = data_v + data_len as u64;
    }
    let bss_off = align8(file);
    let bss_v = place(bss_off, vend);
    Plan { headers, phnum, ro_off, ro_v, data_off, data_v, bss_off, bss_v }
}

/// The addresses for a program with the given section sizes. The text starts right after the
/// headers, whose size depends on how many segments there are, so every size is needed.
pub fn layout_data(text_len: usize, rodata_len: usize, data_len: usize, bss_len: u64) -> Layout {
    let p = plan(text_len, rodata_len, data_len, bss_len);
    Layout {
        text_vaddr: BASE + p.headers,
        rodata_vaddr: BASE + p.ro_v,
        data_vaddr: BASE + p.data_v,
        bss_vaddr: BASE + p.bss_v,
    }
}

/// `layout_data` without an initialised data segment.
pub fn layout(text_len: usize, rodata_len: usize, bss_len: u64) -> Layout {
    layout_data(text_len, rodata_len, 0, bss_len)
}

/// A program header; `filesz` is the size in the file, `memsz` the size in memory.
fn phdr(out: &mut Vec<u8>, flags: u32, offset: u64, vaddr: u64, filesz: u64, memsz: u64) {
    out.extend_from_slice(&PT_LOAD.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(&vaddr.to_le_bytes()); // p_vaddr
    out.extend_from_slice(&vaddr.to_le_bytes()); // p_paddr
    out.extend_from_slice(&filesz.to_le_bytes()); // p_filesz
    out.extend_from_slice(&memsz.to_le_bytes()); // p_memsz
    out.extend_from_slice(&PAGE.to_le_bytes()); // p_align
}

/// Produces an executable ELF64 image. `entry` is the virtual entry address.
/// If `bss_len > 0`, a zeroed `R|W` segment that takes no space in the file is added.
/// If rodata is empty, no zero-sized `PT_LOAD` is written.
pub fn write_elf(text: &[u8], rodata: &[u8], bss_len: u64, entry: u64) -> Vec<u8> {
    write_elf_data(text, rodata, &[], bss_len, entry)
}

/// `write_elf` + initialised data: if `data` is not empty, an `R|W` segment loaded from the
/// file is written after rodata, and BSS comes after it. `entry` must come from the same
/// section sizes (`layout_data(..).text_vaddr`).
pub fn write_elf_data(text: &[u8], rodata: &[u8], data: &[u8], bss_len: u64, entry: u64) -> Vec<u8> {
    let p = plan(text.len(), rodata.len(), data.len(), bss_len);
    let mut out = Vec::with_capacity(p.data_off as usize + data.len());

    // ELF header
    out.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0]); // magic, 64 bit, little-endian, version, SysV
    out.extend_from_slice(&[0; 8]); // e_ident padding
    out.extend_from_slice(&2u16.to_le_bytes()); // e_type = ET_EXEC
    out.extend_from_slice(&0x3Eu16.to_le_bytes()); // e_machine = EM_X86_64
    out.extend_from_slice(&1u32.to_le_bytes()); // e_version
    out.extend_from_slice(&entry.to_le_bytes()); // e_entry
    out.extend_from_slice(&EHDR_SIZE.to_le_bytes()); // e_phoff
    out.extend_from_slice(&0u64.to_le_bytes()); // e_shoff
    out.extend_from_slice(&0u32.to_le_bytes()); // e_flags
    out.extend_from_slice(&(EHDR_SIZE as u16).to_le_bytes()); // e_ehsize
    out.extend_from_slice(&(PHDR_SIZE as u16).to_le_bytes()); // e_phentsize
    out.extend_from_slice(&(p.phnum as u16).to_le_bytes()); // e_phnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shentsize
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shstrndx

    // Program headers: text (R|X, also covering the headers), rodata (R), data (R|W), BSS (R|W).
    let text_size = p.headers + text.len() as u64;
    phdr(&mut out, PF_R | PF_X, 0, BASE, text_size, text_size);
    if !rodata.is_empty() {
        phdr(&mut out, PF_R, p.ro_off, BASE + p.ro_v, rodata.len() as u64, rodata.len() as u64);
    }
    if !data.is_empty() {
        // Data: loaded from the file, writable, not executable (W^X).
        phdr(&mut out, PF_R | PF_W, p.data_off, BASE + p.data_v, data.len() as u64, data.len() as u64);
    }
    if bss_len > 0 {
        // BSS: no bytes in the file (filesz 0), zeroed in memory; p_offset is congruent to p_vaddr.
        phdr(&mut out, PF_R | PF_W, p.bss_off, BASE + p.bss_v, 0, bss_len);
    }
    debug_assert_eq!(out.len() as u64, p.headers);

    out.extend_from_slice(text);
    out.extend_from_slice(rodata);
    if !data.is_empty() {
        out.resize(p.data_off as usize, 0); // alignment padding of at most 7 bytes
        out.extend_from_slice(data);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    // ELF64 field offsets (ELF specification): e_type@16, e_machine@18, e_entry@24,
    // e_phoff@32, e_phentsize@54, e_phnum@56, e_shnum@60.
    // Program header (56 bytes): p_type@0, p_flags@4, p_offset@8, p_vaddr@16,
    // p_filesz@32, p_memsz@40, p_align@48.

    fn u16_at(b: &[u8], o: usize) -> u16 {
        u16::from_le_bytes(b[o..o + 2].try_into().unwrap())
    }
    fn u32_at(b: &[u8], o: usize) -> u32 {
        u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
    }
    fn u64_at(b: &[u8], o: usize) -> u64 {
        u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
    }
    fn phdr(b: &[u8], i: usize) -> usize {
        u64_at(b, 32) as usize + i * 56
    }

    // Hand-derived values (compact layout): headers = 64 + 56 * (number of segments).
    // One segment: 0x78. Text + rodata: 0xB0. Text + rodata + data + BSS: 64 + 4*56 = 0x120.

    #[test]
    fn elf_identity() {
        let e = write_elf(&[0xC3], &[], 0, BASE + 0x78);
        assert_eq!(&e[0..4], [0x7F, 0x45, 0x4C, 0x46], "wrong ELF magic bytes");
        assert_eq!(e[4], 2, "EI_CLASS must be 64 bit (2)");
        assert_eq!(e[5], 1, "EI_DATA must be little-endian (1)");
        assert_eq!(e[6], 1, "EI_VERSION must be 1");
        assert_eq!(u16_at(&e, 16), 2, "e_type must be ET_EXEC (2)");
        assert_eq!(u16_at(&e, 18), 0x3E, "e_machine must be EM_X86_64 (0x3E)");
        assert_eq!(u16_at(&e, 60), 0, "there must be no section headers (e_shnum = 0)");
    }

    #[test]
    fn two_segments_no_wx() {
        let e = write_elf(&[0xC3; 10], b"abc\0", 0, BASE + 0xB0);
        assert_eq!(u16_at(&e, 56), 2, "there must be exactly two program headers");
        let flags: Vec<u32> = (0..2).map(|i| u32_at(&e, phdr(&e, i) + 4)).collect();
        assert_eq!(flags, [5, 4], "the flags must be [R|X, R]");
        for (i, f) in flags.iter().enumerate() {
            assert!(!(f & 2 != 0 && f & 1 != 0), "segment {i} is both writable and executable (W^X violation)");
            assert_eq!(u32_at(&e, phdr(&e, i)), 1, "segment {i} must be PT_LOAD");
            assert_eq!(u64_at(&e, phdr(&e, i) + 48), 0x1000, "p_align must be 0x1000");
        }
    }

    #[test]
    fn empty_rodata_no_segment() {
        let e = write_elf(&[0xC3], &[], 0, BASE + 0x78);
        assert_eq!(u16_at(&e, 56), 1, "with empty rodata there must be only the text segment (e_phnum 1)");
        assert_eq!(u32_at(&e, phdr(&e, 0) + 4), 5, "the single segment must be R|X");
    }

    #[test]
    fn empty_rodata_with_bss() {
        let l = layout(1, 0, 64);
        let e = write_elf(&[0xC3], &[], 64, l.text_vaddr);
        assert_eq!(u16_at(&e, 56), 2, "empty rodata, with BSS: e_phnum 2");
        let flags: Vec<u32> = (0..2).map(|i| u32_at(&e, phdr(&e, i) + 4)).collect();
        assert_eq!(flags, [5, 6], "the flags must be [R|X, R|W]");
        assert_eq!(u64_at(&e, phdr(&e, 1) + 40), 64, "wrong BSS p_memsz");
        // Headers 64 + 2*56 = 0xB0, text ends at 0xB1; BSS file offset 0xB8 (8-aligned), page 0x1000 → 0x4010B8.
        assert_eq!(u64_at(&e, phdr(&e, 1) + 16), BASE + 0x10B8, "BSS must sit on the page after the text, at its file offset within the page");
        assert_eq!(l.bss_vaddr, BASE + 0x10B8, "layout must agree with the written header");
        assert_eq!(e.len(), 0xB1, "BSS takes no room in the file");
    }

    #[test]
    fn rodata_follows_text_in_the_file() {
        let text = vec![0x90u8; 5000]; // text larger than a page
        let l = layout(text.len(), 8, 0);
        let e = write_elf(&text, b"example\0", 0, l.text_vaddr);
        let ph = phdr(&e, 1);
        let off = u64_at(&e, ph + 8);
        let vaddr = u64_at(&e, ph + 16);
        assert_eq!(off, 0xB0 + 5000, "the rodata must start right after the text in the file (no page padding)");
        assert_eq!(vaddr % 0x1000, (BASE + off) % 0x1000, "p_vaddr must be congruent to p_offset mod 0x1000");
        // Text ends at 0xB0+5000 = 0x1438 → on the second page; rodata goes to the third: 0x402000 + 0x438.
        assert_eq!(vaddr, BASE + 0x2438, "rodata must be on a fresh page after the text");
        assert_eq!(&e[off as usize..off as usize + 8], b"example\0", "the rodata bytes must be in place");
        assert_eq!(u64_at(&e, ph + 32), 8, "wrong rodata p_filesz");
        assert_eq!(u64_at(&e, ph + 40), 8, "wrong rodata p_memsz");
        assert_eq!(e.len(), off as usize + 8, "the file must end with the rodata");
    }

    #[test]
    fn text_on_the_first_page_with_headers() {
        let e = write_elf(&[0xC3; 3], &[], 0, BASE + 0x78);
        let ph = phdr(&e, 0);
        assert_eq!(u64_at(&e, ph + 8), 0, "the text segment must start at the beginning of the file");
        assert_eq!(u64_at(&e, ph + 16), BASE, "the text segment must start at BASE");
        assert_eq!(u64_at(&e, ph + 32), 0x78 + 3, "the text segment must also cover the headers");
        assert_eq!(&e[0x78..0x7B], [0xC3; 3], "the text must be at offset 0x78 (64 + 1*56)");
    }

    #[test]
    fn layout_addresses() {
        let l = layout(3, 0, 0);
        assert_eq!(l.text_vaddr, BASE + 0x78, "the text must start right after the headers");
        let l = layout(3, 4, 0);
        assert_eq!(l.text_vaddr, BASE + 0xB0, "with rodata there are two program headers");
        assert_eq!(l.rodata_vaddr, BASE + 0x1000 + 0xB3, "rodata: next page + its file offset within the page");
        // Text ends exactly on a page boundary: rodata's file offset is 0x1000, vaddr is the next page.
        let l = layout(0x1000 - 0xB0, 4, 0);
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "text ends on the boundary: rodata starts the next page");
        let l = layout(0x1000 - 0xB0 + 1, 4, 0);
        assert_eq!(l.rodata_vaddr, BASE + 0x2001, "one byte past the boundary: next page + 1");
    }

    #[test]
    fn entry_address() {
        let e = write_elf(&[0xC3], &[], 0, 0x400123);
        assert_eq!(u64_at(&e, 24), 0x400123, "e_entry must be the given entry address");
    }

    #[test]
    fn hand_encoded_exit_42_runs() {
        // mov rax, 60; mov rdi, 42; syscall  → exit(42). The byte sequence was written by hand.
        let text: Vec<u8> = vec![
            0x48, 0xB8, 60, 0, 0, 0, 0, 0, 0, 0, // mov rax, 60
            0x48, 0xBF, 42, 0, 0, 0, 0, 0, 0, 0, // mov rdi, 42
            0x0F, 0x05, // syscall
        ];
        let l = layout(text.len(), 0, 0);
        let elf = write_elf(&text, &[], 0, l.text_vaddr);
        assert_eq!(elf.len(), 0x78 + 22, "the whole file is headers + text");
        assert_eq!(run(&elf, "exit42"), Some(42), "the exit code must be 42");
    }

    // ---- M2 task 3: BSS ----

    #[test]
    fn without_bss_two_segments() {
        let e = write_elf(&[0xC3; 10], b"abc\0", 0, BASE + 0xB0);
        assert_eq!(u16_at(&e, 56), 2, "with bss_len == 0 there must be exactly two program headers");
    }

    #[test]
    fn bss_third_segment_rw() {
        let l = layout(10, 4, 64);
        let e = write_elf(&[0xC3; 10], b"abc\0", 64, l.text_vaddr);
        assert_eq!(u16_at(&e, 56), 3, "with bss_len > 0 there must be three program headers");
        let ph = phdr(&e, 2);
        assert_eq!(u32_at(&e, ph), 1, "the BSS segment must be PT_LOAD");
        assert_eq!(u32_at(&e, ph + 4), 6, "the BSS flags must be R|W (6)");
        assert_eq!(u64_at(&e, ph + 32), 0, "BSS p_filesz must be 0");
        assert_eq!(u64_at(&e, ph + 40), 64, "BSS p_memsz must be 64");
        assert_eq!(u64_at(&e, ph + 16) % 8, 0, "BSS p_vaddr must be 8-aligned");
        assert_eq!(u64_at(&e, ph + 16), l.bss_vaddr, "BSS p_vaddr must match layout");
    }

    #[test]
    fn bss_is_on_a_page_after_rodata() {
        // Headers 64+3*56 = 0xE8; text 10 → 0xF2; rodata 4 → 0xF6. Text page 0, rodata page 1
        // (0x10F2..0x10F6), BSS file offset 0xF8 → page 2 (0x20F8).
        let l = layout(10, 4, 8);
        assert_eq!(l.rodata_vaddr, BASE + 0x10F2, "rodata must be on the second page");
        assert_eq!(l.bss_vaddr, BASE + 0x20F8, "BSS must be on the page after rodata, at its file offset within the page");
        // Rodata that runs past a page (0x10F2..0x20F2): BSS starts on the page after its last byte, file offset 0x10F8.
        let l = layout(10, 0x1000, 8);
        assert_eq!(l.bss_vaddr, BASE + 0x30F8, "BSS must not share a page with rodata");
    }

    #[test]
    fn no_segment_is_wx() {
        let e = write_elf(&[0xC3; 10], b"abc\0", 64, BASE + 0xE8);
        for i in 0..3 {
            let f = u32_at(&e, phdr(&e, i) + 4);
            assert!(!(f & 2 != 0 && f & 1 != 0), "segment {i} is both writable and executable (W^X violation)");
        }
    }

    #[test]
    fn writable_bss_runs() {
        // lea rax,[rip→bss] · mov rcx,7 · mov [rax],rcx · mov rax,[rax] · mov rdi,rax · mov rax,60 · syscall
        // Encoded with Asm, the BSS address is patched; the exit code must be 7.
        use crate::encode::{Asm, Reg, Width};
        let mut a = Asm::new();
        let disp_at = a.lea_rip(Reg::Rax);
        a.mov_imm64(Reg::Rcx, 7);
        a.store_rax_rcx(Width::W64);
        a.load_rax(Width::W64);
        a.mov_rr(Reg::Rdi, Reg::Rax);
        a.mov_imm64(Reg::Rax, 60);
        a.syscall();
        let l = layout(a.code.len(), 0, 8);
        let after_rip = l.text_vaddr + (disp_at as u64 + 4);
        let disp = (l.bss_vaddr as i64 - after_rip as i64) as i32;
        a.code[disp_at..disp_at + 4].copy_from_slice(&disp.to_le_bytes());
        let elf = write_elf(&a.code, &[], 8, l.text_vaddr);
        assert_eq!(run(&elf, "bss7"), Some(7), "the 7 written to BSS must be read back as the exit code");
    }

    // ---- M5 task 2: the data segment for initialised statics ----
    // By hand: text + rodata + data + BSS → headers 64 + 4*56 = 0x120. 10 bytes of text → 0x12A;
    // rodata 4 bytes at 0x12A..0x12E; data aligned to 8 → file offset 0x130, 8 bytes → 0x138;
    // BSS file offset 0x138. Pages: text 0, rodata 1, data 2, BSS 3.

    #[test]
    fn data_segment_headers() {
        let data: Vec<u8> = (1..=8).collect();
        let l = layout_data(10, 4, 8, 0);
        assert_eq!(l.text_vaddr, BASE + 0x120 - 56, "without BSS there are three program headers (0xE8)");
        let e = write_elf_data(&[0xC3; 10], b"abc\0", &data, 0, l.text_vaddr);
        assert_eq!(u16_at(&e, 56), 3, "text + rodata + data: e_phnum 3");
        // Three headers: text starts at 0xE8, ends 0xF2, rodata 0xF2..0xF6, data at 0xF8.
        let ph = phdr(&e, 2);
        assert_eq!(u32_at(&e, ph), 1, "the data segment must be PT_LOAD");
        assert_eq!(u32_at(&e, ph + 4), 6, "the data segment must be R|W (6)");
        assert_eq!(u64_at(&e, ph + 8), 0xF8, "data p_offset must be the 8-aligned end of rodata (0xF8)");
        assert_eq!(u64_at(&e, ph + 16), BASE + 0x20F8, "data p_vaddr must be on its own page at the same page offset");
        assert_eq!(u64_at(&e, ph + 32), 8, "data p_filesz must be 8");
        assert_eq!(u64_at(&e, ph + 40), 8, "data p_memsz must be 8");
        assert_eq!(u64_at(&e, ph + 48), 0x1000, "data p_align must be 0x1000");
        assert_eq!(&e[0xF8..0x100], &data[..], "the initial values must be at offset 0xF8 in the file");
        assert_eq!(e.len(), 0x100, "the file must end at the end of the data segment");
        assert_eq!(&e[0xE8..0xF2], [0xC3; 10], "the text must be at offset 0xE8");
        assert_eq!(u64_at(&e, phdr(&e, 0) + 32), 0xE8 + 10, "the text segment must cover the headers");
        assert_eq!(l.rodata_vaddr, BASE + 0x10F2, "rodata on page 1");
        assert_eq!(l.data_vaddr, BASE + 0x20F8, "data on page 2");
    }

    #[test]
    fn data_with_empty_rodata() {
        // Two headers: 0xB0; text 1 byte → 0xB1; data at 0xB8 on the next page.
        let l = layout_data(1, 0, 8, 0);
        let e = write_elf_data(&[0xC3], &[], &[7; 8], 0, l.text_vaddr);
        assert_eq!(u16_at(&e, 56), 2, "empty rodata, with data: e_phnum 2");
        let ph = phdr(&e, 1);
        assert_eq!(u32_at(&e, ph + 4), 6, "the second segment must be data (R|W)");
        assert_eq!(u64_at(&e, ph + 8), 0xB8, "data p_offset must be 0xB8");
        assert_eq!(&e[0xB8..0xC0], [7; 8], "the initial values must be at 0xB8");
        assert_eq!(e.len(), 0xC0, "the file ends at the end of the data");
    }

    #[test]
    fn data_and_bss_together() {
        let l = layout_data(10, 4, 8, 16);
        let e = write_elf_data(&[0xC3; 10], b"abc\0", &[9; 8], 16, l.text_vaddr);
        assert_eq!(u16_at(&e, 56), 4, "text + rodata + data + BSS: e_phnum 4");
        let flags: Vec<u32> = (0..4).map(|i| u32_at(&e, phdr(&e, i) + 4)).collect();
        assert_eq!(flags, [5, 4, 6, 6], "the flags must be [R|X, R, R|W, R|W]");
        let data = phdr(&e, 2);
        let bss = phdr(&e, 3);
        assert_eq!(l.text_vaddr, BASE + 0x120, "four headers → text at 0x120");
        assert_eq!(u64_at(&e, data + 8), 0x130, "data file offset");
        assert_eq!(u64_at(&e, data + 16), BASE + 0x2130, "data on page 2");
        assert_eq!(u64_at(&e, data + 32), 8, "data p_filesz must be 8");
        assert_eq!(u64_at(&e, bss + 8), 0x138, "BSS p_offset follows the data in the file");
        assert_eq!(u64_at(&e, bss + 16), BASE + 0x3138, "BSS on page 3");
        assert_eq!(u64_at(&e, bss + 32), 0, "BSS p_filesz must be 0");
        assert_eq!(u64_at(&e, bss + 40), 16, "BSS p_memsz must be 16");
        assert_eq!(e.len(), 0x138, "BSS must take no space in the file");
    }

    #[test]
    fn wx_is_kept() {
        let l = layout_data(10, 4, 8, 16);
        let e = write_elf_data(&[0xC3; 10], b"abc\0", &[1; 8], 16, l.text_vaddr);
        for i in 0..u16_at(&e, 56) as usize {
            let f = u32_at(&e, phdr(&e, i) + 4);
            assert!(!(f & 2 != 0 && f & 1 != 0), "segment {i} is both writable and executable (W^X violation)");
        }
    }

    #[test]
    fn compact_program_with_everything_runs() {
        // Reads the first data byte (via rip-relative lea), adds the first rodata byte and a BSS
        // store/load round trip: exit = data[0] (5) + rodata[0] (3) + 7 = 15.
        use crate::encode::{Asm, Reg, Width};
        let mut a = Asm::new();
        let d_at = a.lea_rip(Reg::Rax);
        a.load_rax(Width::W8);
        a.mov_rr(Reg::Rdi, Reg::Rax);
        let r_at = a.lea_rip(Reg::Rax);
        a.load_rax(Width::W8);
        a.add_rr(Reg::Rdi, Reg::Rax);
        let b_at = a.lea_rip(Reg::Rax);
        a.mov_imm64(Reg::Rcx, 7);
        a.store_rax_rcx(Width::W64);
        a.load_rax(Width::W64);
        a.add_rr(Reg::Rdi, Reg::Rax);
        a.mov_imm64(Reg::Rax, 60);
        a.syscall();
        let l = layout_data(a.code.len(), 1, 8, 8);
        for (at, target) in [(d_at, l.data_vaddr), (r_at, l.rodata_vaddr), (b_at, l.bss_vaddr)] {
            let disp = (target as i64 - (l.text_vaddr + at as u64 + 4) as i64) as i32;
            a.code[at..at + 4].copy_from_slice(&disp.to_le_bytes());
        }
        let elf = write_elf_data(&a.code, &[3], &[5, 0, 0, 0, 0, 0, 0, 0], 8, l.text_vaddr);
        assert!(elf.len() < 4096, "the file must be smaller than one page");
        assert_eq!(run(&elf, "all_segments"), Some(15), "data + rodata + BSS must all be mapped correctly");
    }

    // ---- compact layout: no padding in the file that the loader does not need ----

    /// (flags, p_offset, p_vaddr, p_filesz, p_memsz) of every program header.
    fn segments(e: &[u8]) -> Vec<(u32, u64, u64, u64, u64)> {
        (0..u16_at(e, 56) as usize)
            .map(|i| {
                let ph = phdr(e, i);
                (u32_at(e, ph + 4), u64_at(e, ph + 8), u64_at(e, ph + 16), u64_at(e, ph + 32), u64_at(e, ph + 40))
            })
            .collect()
    }

    #[test]
    fn compact_text_only_has_no_padding() {
        // One segment: 64-byte header + 1 program header (56) + 10 bytes of text = 130 bytes, nothing more.
        let e = write_elf(&[0xC3; 10], &[], 0, BASE + 130 - 10);
        assert_eq!(e.len(), 64 + 56 + 10, "a text-only file must be headers + text, with no padding");
    }

    #[test]
    fn compact_segments_are_packed_and_congruent() {
        let text = [0xC3u8; 10];
        let ro = b"abc\0";
        let data: Vec<u8> = (1..=8).collect();
        let e = write_elf_data(&text, ro, &data, 16, BASE + 0x1000);
        let segs = segments(&e);
        assert_eq!(segs.len(), 4, "text + rodata + data + BSS");
        let headers = 64 + 56 * 4;
        // File: headers | text | rodata | (pad to 8) | data, and nothing after the data.
        assert_eq!(segs[1].1, (headers + 10) as u64, "rodata must follow the text directly in the file");
        assert_eq!(segs[2].1 % 8, 0, "data must be 8-aligned in the file");
        assert!(segs[2].1 < segs[1].1 + 4 + 8, "data must follow rodata with at most alignment padding");
        assert_eq!(e.len() as u64, segs[2].1 + 8, "the file must end at the last byte of the data");
        assert_eq!(&e[segs[1].1 as usize..segs[1].1 as usize + 4], ro, "rodata bytes in place");
        assert_eq!(&e[segs[2].1 as usize..segs[2].1 as usize + 8], &data[..], "data bytes in place");
        for (i, s) in segs.iter().enumerate() {
            assert_eq!((s.2 - BASE) % 0x1000, s.1 % 0x1000, "segment {i}: p_vaddr must be congruent to p_offset mod 0x1000");
        }
        // No two segments with different flags share a page.
        for i in 0..segs.len() {
            for j in i + 1..segs.len() {
                let pages = |s: &(u32, u64, u64, u64, u64)| (s.2 / 0x1000, (s.2 + s.4.max(1) - 1) / 0x1000);
                let (a, b) = (pages(&segs[i]), pages(&segs[j]));
                let overlap = a.0 <= b.1 && b.0 <= a.1;
                assert!(!overlap || segs[i].0 == segs[j].0, "segments {i} and {j} have different flags but share a page");
            }
        }
    }

    /// Writes the ELF to a temporary directory, runs it and returns its exit code.
    fn run(elf: &[u8], name: &str) -> Option<i32> {
        let dir = std::env::temp_dir().join(format!("erkin_elf_bss_{}_{}", std::process::id(), name));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, elf).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut result = Command::new(&path).status();
        for _ in 0..20 {
            match &result {
                Err(e) if e.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    result = Command::new(&path).status();
                }
                _ => break,
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        result.expect("the generated ELF could not be run").code()
    }
}
