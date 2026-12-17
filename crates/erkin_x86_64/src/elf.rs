//! ELF64 writer (W^X).
//!
//! Output: ELF header + 3 program header slots + text (on the first page), then rodata
//! aligned to a page boundary. There are no section headers. The text segment is `R|X`,
//! the rodata segment `R` (not written if rodata is empty); if there is BSS, the last
//! segment is `R|W` (it takes no space in the file).
//! No segment is both writable and executable (W^X).

/// The base virtual address the program is loaded at.
pub const BASE: u64 = 0x400000;

const PAGE: u64 = 0x1000;
const EHDR_SIZE: u64 = 64;
const PHDR_SIZE: u64 = 56;
/// The number of program header slots. So that the start address of the text does not depend
/// on BSS (`layout` does not know the BSS size), 3 slots are always reserved; without BSS the
/// third slot is zero padding and `e_phnum` is 2.
const PHSLOTS: u64 = 3;
/// The total size of the headers (0xE8); the text starts right after them.
const HEADERS_SIZE: u64 = EHDR_SIZE + PHDR_SIZE * PHSLOTS;
/// With an initialised data segment one more slot is reserved (0x120). It is used only then,
/// so that without data the layout stays exactly as it is today.
const HEADERS_SIZE_DATA: u64 = EHDR_SIZE + PHDR_SIZE * (PHSLOTS + 1);

fn headers_size(has_data: bool) -> u64 {
    if has_data { HEADERS_SIZE_DATA } else { HEADERS_SIZE }
}

const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const PF_R: u32 = 4;

/// The virtual addresses of text, rodata and BSS.
pub struct Layout {
    pub text_vaddr: u64,
    pub rodata_vaddr: u64,
    /// The initialised data segment (same address as BSS if there is none; unused).
    pub data_vaddr: u64,
    pub bss_vaddr: u64,
}

/// The offset of rodata in the file (= in memory, relative to BASE).
fn rodata_offset(text_len: usize, has_data: bool) -> u64 {
    (headers_size(has_data) + text_len as u64).div_ceil(PAGE) * PAGE
}

/// The next page boundary.
fn page_up(x: u64) -> u64 {
    x.div_ceil(PAGE) * PAGE
}

/// Layout with a data segment: text, rodata, data (at the page boundary after rodata),
/// BSS (at the page boundary after data). If `data_len == 0` it is the same as
/// `layout`.
pub fn layout_data(text_len: usize, rodata_len: usize, data_len: usize) -> Layout {
    let has_data = data_len > 0;
    let ro = rodata_offset(text_len, has_data);
    let data = page_up(ro + rodata_len as u64);
    let bss = if has_data { page_up(data + data_len as u64) } else { data };
    Layout {
        text_vaddr: BASE + headers_size(has_data),
        rodata_vaddr: BASE + ro,
        data_vaddr: BASE + data,
        bss_vaddr: BASE + bss,
    }
}

/// The text starts on the first page together with the headers; rodata is aligned to the
/// next 0x1000 boundary after the end of the text (same offset in the file and in memory).
/// BSS is placed at the next 0x1000 boundary after the end of rodata.
pub fn layout(text_len: usize, rodata_len: usize) -> Layout {
    layout_data(text_len, rodata_len, 0)
}

/// A program header; `filesz` is the size in the file, `memsz` the size in memory.
fn phdr(out: &mut Vec<u8>, flags: u32, offset: u64, filesz: u64, memsz: u64) {
    out.extend_from_slice(&PT_LOAD.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(&(BASE + offset).to_le_bytes()); // p_vaddr
    out.extend_from_slice(&(BASE + offset).to_le_bytes()); // p_paddr
    out.extend_from_slice(&filesz.to_le_bytes()); // p_filesz
    out.extend_from_slice(&memsz.to_le_bytes()); // p_memsz
    out.extend_from_slice(&PAGE.to_le_bytes()); // p_align
}

/// Produces an executable ELF64 image. `entry` is the virtual entry address.
/// If `bss_len > 0`, a zeroed `R|W` segment that takes no space in the file is added.
/// If rodata is empty, no zero-sized `PT_LOAD` is written; the layout (BSS address included)
/// is still computed with the same alignment rule.
pub fn write_elf(text: &[u8], rodata: &[u8], bss_len: u64, entry: u64) -> Vec<u8> {
    write_elf_data(text, rodata, &[], bss_len, entry)
}

/// `write_elf` + initialised data: if `data` is not empty, an `R|W` segment loaded from the
/// file is written at the page boundary after rodata, and BSS comes after it.
/// If `data` is empty the output is byte-for-byte the same as `write_elf`.
pub fn write_elf_data(text: &[u8], rodata: &[u8], data: &[u8], bss_len: u64, entry: u64) -> Vec<u8> {
    let has_data = !data.is_empty();
    let lay = layout_data(text.len(), rodata.len(), data.len());
    let ro_off = lay.rodata_vaddr - BASE;
    let data_off = lay.data_vaddr - BASE;
    let bss_off = lay.bss_vaddr - BASE;
    let headers = headers_size(has_data);
    let has_rodata = !rodata.is_empty();
    let phnum: u64 = 1 + has_rodata as u64 + has_data as u64 + (bss_len > 0) as u64;
    let mut out = Vec::with_capacity(ro_off as usize + rodata.len());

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
    out.extend_from_slice(&(phnum as u16).to_le_bytes()); // e_phnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shentsize
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shstrndx

    // Program headers: text (R|X, also covering the headers), rodata (R).
    let text_size = headers + text.len() as u64;
    phdr(&mut out, PF_R | PF_X, 0, text_size, text_size);
    if has_rodata {
        phdr(&mut out, PF_R, ro_off, rodata.len() as u64, rodata.len() as u64);
    }
    if has_data {
        // Data: loaded from the file, writable, not executable (W^X).
        phdr(&mut out, PF_R | PF_W, data_off, data.len() as u64, data.len() as u64);
    }
    if bss_len > 0 {
        // BSS: no bytes in the file (filesz 0), zeroed in memory. p_offset is vaddr − BASE so
        // that it is congruent with p_vaddr within the page.
        phdr(&mut out, PF_R | PF_W, bss_off, 0, bss_len);
    }
    out.resize(headers as usize, 0); // unused program header slots

    out.extend_from_slice(text);
    out.resize(ro_off as usize, 0); // zero padding up to rodata
    out.extend_from_slice(rodata);
    if has_data {
        out.resize(data_off as usize, 0); // zero padding up to the data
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

    #[test]
    fn elf_identity() {
        let e = write_elf(&[0xC3], &[], 0, BASE + 0xE8);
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
        let e = write_elf(&[0xC3; 10], b"abc\0", 0, BASE + 0xE8);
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
        let e = write_elf(&[0xC3], &[], 0, BASE + 0xE8);
        assert_eq!(u16_at(&e, 56), 1, "with empty rodata there must be only the text segment (e_phnum 1)");
        assert_eq!(u32_at(&e, phdr(&e, 0) + 4), 5, "the single segment must be R|X");
    }

    #[test]
    fn empty_rodata_with_bss() {
        let e = write_elf(&[0xC3], &[], 64, BASE + 0xE8);
        assert_eq!(u16_at(&e, 56), 2, "empty rodata, with BSS: e_phnum 2");
        let flags: Vec<u32> = (0..2).map(|i| u32_at(&e, phdr(&e, i) + 4)).collect();
        assert_eq!(flags, [5, 6], "the flags must be [R|X, R|W]");
        assert_eq!(u64_at(&e, phdr(&e, 1) + 40), 64, "wrong BSS p_memsz");
        assert_eq!(u64_at(&e, phdr(&e, 1) + 16), layout(1, 0).bss_vaddr, "the BSS address must follow the same rule when rodata is empty");
    }

    #[test]
    fn rodata_aligned() {
        let text = vec![0x90u8; 5000]; // text larger than the first page
        let e = write_elf(&text, b"example\0", 0, BASE + 0xE8);
        let ph = phdr(&e, 1);
        let off = u64_at(&e, ph + 8);
        let vaddr = u64_at(&e, ph + 16);
        assert_eq!(off % 0x1000, 0, "the rodata file offset must be page aligned");
        assert_eq!(vaddr - off, BASE, "for rodata p_vaddr - p_offset must be BASE");
        assert_eq!(off, 0x2000, "5000 bytes of text + headers end after the second page boundary");
        assert_eq!(&e[off as usize..off as usize + 8], b"example\0", "the rodata bytes must be in place");
        assert_eq!(u64_at(&e, ph + 32), 8, "wrong rodata p_filesz");
        assert_eq!(u64_at(&e, ph + 40), 8, "wrong rodata p_memsz");
    }

    #[test]
    fn text_on_the_first_page_with_headers() {
        let e = write_elf(&[0xC3; 3], &[], 0, BASE + 0xE8);
        let ph = phdr(&e, 0);
        assert_eq!(u64_at(&e, ph + 8), 0, "the text segment must start at the beginning of the file");
        assert_eq!(u64_at(&e, ph + 16), BASE, "the text segment must start at BASE");
        assert_eq!(u64_at(&e, ph + 32), 0xE8 + 3, "the text segment must also cover the headers");
        assert_eq!(&e[0xE8..0xEB], [0xC3; 3], "the text must be at offset 0xE8 (64 + 3*56)");
    }

    #[test]
    fn layout_addresses() {
        let l = layout(3, 0);
        assert_eq!(l.text_vaddr, BASE + 0xE8, "the text must start right after the headers");
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "with a small text rodata must be on the second page");
        // Exact boundary: headers+text = 0x1000 → rodata on the same boundary, no overlap.
        assert_eq!(layout(0x1000 - 0xE8, 0).rodata_vaddr, BASE + 0x1000, "on the exact boundary rodata must be at 0x1000");
        assert_eq!(layout(0x1000 - 0xE8 + 1, 0).rodata_vaddr, BASE + 0x2000, "one byte past the boundary must move to the next page");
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
        let l = layout(text.len(), 0);
        let elf = write_elf(&text, &[], 0, l.text_vaddr);
        let dir = std::env::temp_dir().join(format!("erkin_elf_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("exit42");
        std::fs::write(&path, &elf).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        // If another thread's fork holds the write handle we may get ETXTBSY; retry.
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
        let status = result.expect("the generated ELF could not be run");
        assert_eq!(status.code(), Some(42), "the exit code must be 42");
    }

    // ---- M2 task 3: BSS ----

    #[test]
    fn without_bss_two_segments() {
        let e = write_elf(&[0xC3; 10], b"abc\0", 0, BASE + 0xE8);
        assert_eq!(u16_at(&e, 56), 2, "with bss_len == 0 there must be exactly two program headers");
    }

    #[test]
    fn bss_third_segment_rw() {
        let e = write_elf(&[0xC3; 10], b"abc\0", 64, BASE + 0xE8);
        assert_eq!(u16_at(&e, 56), 3, "with bss_len > 0 there must be three program headers");
        let ph = phdr(&e, 2);
        assert_eq!(u32_at(&e, ph), 1, "the BSS segment must be PT_LOAD");
        assert_eq!(u32_at(&e, ph + 4), 6, "the BSS flags must be R|W (6)");
        assert_eq!(u64_at(&e, ph + 32), 0, "BSS p_filesz must be 0");
        assert_eq!(u64_at(&e, ph + 40), 64, "BSS p_memsz must be 64");
        assert_eq!(u64_at(&e, ph + 16) % 0x1000, 0, "BSS p_vaddr must be page aligned");
        assert_eq!(u64_at(&e, ph + 16), layout(10, 4).bss_vaddr, "BSS p_vaddr must match layout");
    }

    #[test]
    fn bss_at_the_page_boundary_after_rodata() {
        // Text on the first page, rodata on the second (0x1000..0x1004) → BSS at 0x2000.
        let l = layout(10, 4);
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "rodata must be on the second page");
        assert_eq!(l.bss_vaddr, BASE + 0x2000, "BSS must be at the page boundary after the end of rodata");
        // If rodata ends exactly on a page boundary, BSS starts there.
        assert_eq!(layout(10, 0x1000).bss_vaddr, BASE + 0x2000, "on the exact boundary BSS must be on the same boundary");
        assert_eq!(layout(10, 0x1001).bss_vaddr, BASE + 0x3000, "past the boundary it must move to the next page");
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
        let l = layout(a.code.len(), 0);
        let after_rip = l.text_vaddr + (disp_at as u64 + 4);
        let disp = (l.bss_vaddr as i64 - after_rip as i64) as i32;
        a.code[disp_at..disp_at + 4].copy_from_slice(&disp.to_le_bytes());
        let elf = write_elf(&a.code, &[], 8, l.text_vaddr);
        assert_eq!(run(&elf, "bss7"), Some(7), "the 7 written to BSS must be read back as the exit code");
    }

    // ---- M5 task 2: the data segment for initialised statics ----
    // Expected values by hand: with a data segment there are 4 slots → headers 64 + 4*56 = 288 = 0x120.
    // 10 bytes of text → 0x12A, next page boundary 0x1000 (rodata); 4 bytes of rodata → 0x1004,
    // next boundary 0x2000 (data); 8 bytes of data → 0x2008, next boundary 0x3000 (BSS).

    #[test]
    fn uninitialised_layout_unchanged() {
        // With empty data the new entry point is byte-for-byte the same as the old one and the layout does not change.
        let old = write_elf(&[0xC3; 10], b"abc\0", 64, BASE + 0xE8);
        let new = write_elf_data(&[0xC3; 10], b"abc\0", &[], 64, BASE + 0xE8);
        assert_eq!(old, new, "without a data segment the binary must be the same as today");
        let l = layout_data(10, 4, 0);
        assert_eq!(l.text_vaddr, BASE + 0xE8, "without data the text must stay at 0xE8");
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "without data the rodata address must not change");
        assert_eq!(l.bss_vaddr, BASE + 0x2000, "without data the BSS address must not change");
    }

    #[test]
    fn data_segment_headers() {
        let data: Vec<u8> = (1..=8).collect();
        let e = write_elf_data(&[0xC3; 10], b"abc\0", &data, 0, BASE + 0x120);
        assert_eq!(u16_at(&e, 56), 3, "text + rodata + data: e_phnum 3");
        let ph = phdr(&e, 2);
        assert_eq!(u32_at(&e, ph), 1, "the data segment must be PT_LOAD");
        assert_eq!(u32_at(&e, ph + 4), 6, "the data segment must be R|W (6)");
        assert_eq!(u64_at(&e, ph + 8), 0x2000, "data p_offset must be the page boundary after rodata (0x2000)");
        assert_eq!(u64_at(&e, ph + 16), BASE + 0x2000, "data p_vaddr must be BASE + 0x2000");
        assert_eq!(u64_at(&e, ph + 32), 8, "data p_filesz must be 8");
        assert_eq!(u64_at(&e, ph + 40), 8, "data p_memsz must be 8");
        assert_eq!(u64_at(&e, ph + 48), 0x1000, "data p_align must be 0x1000");
        assert_eq!(&e[0x2000..0x2008], &data[..], "the initial values must be at offset 0x2000 in the file");
        assert_eq!(e.len(), 0x2008, "the file must end at the end of the data segment");
        assert_eq!(&e[0x120..0x12A], [0xC3; 10], "with data the text must be at offset 0x120 (64 + 4*56)");
        assert_eq!(u64_at(&e, phdr(&e, 0) + 32), 0x120 + 10, "the text segment must cover the four-slot headers");
        let l = layout_data(10, 4, 8);
        assert_eq!(l.text_vaddr, BASE + 0x120, "with data the text must start after the headers (0x120)");
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "rodata must be at 0x1000");
        assert_eq!(l.data_vaddr, BASE + 0x2000, "data must be at 0x2000");
        assert_eq!(l.bss_vaddr, BASE + 0x3000, "BSS must be at the boundary after the data segment (0x3000)");
    }

    #[test]
    fn data_with_empty_rodata() {
        // Headers+text 0x121 → rodata offset 0x1000 (empty) → data at 0x1000.
        let e = write_elf_data(&[0xC3], &[], &[7; 8], 0, BASE + 0x120);
        assert_eq!(u16_at(&e, 56), 2, "empty rodata, with data: e_phnum 2");
        let ph = phdr(&e, 1);
        assert_eq!(u32_at(&e, ph + 4), 6, "the second segment must be data (R|W)");
        assert_eq!(u64_at(&e, ph + 8), 0x1000, "data p_offset must be 0x1000");
        assert_eq!(&e[0x1000..0x1008], [7; 8], "the initial values must be at 0x1000");
    }

    #[test]
    fn data_and_bss_together() {
        let e = write_elf_data(&[0xC3; 10], b"abc\0", &[9; 8], 16, BASE + 0x120);
        assert_eq!(u16_at(&e, 56), 4, "text + rodata + data + BSS: e_phnum 4");
        let flags: Vec<u32> = (0..4).map(|i| u32_at(&e, phdr(&e, i) + 4)).collect();
        assert_eq!(flags, [5, 4, 6, 6], "the flags must be [R|X, R, R|W, R|W]");
        let data = phdr(&e, 2);
        let bss = phdr(&e, 3);
        assert_eq!(u64_at(&e, data + 16), BASE + 0x2000, "data must be at 0x2000");
        assert_eq!(u64_at(&e, data + 32), 8, "data p_filesz must be 8");
        assert_eq!(u64_at(&e, bss + 8), 0x3000, "BSS p_offset must be 0x3000");
        assert_eq!(u64_at(&e, bss + 16), BASE + 0x3000, "BSS must be at 0x3000, after the data segment");
        assert_eq!(u64_at(&e, bss + 32), 0, "BSS p_filesz must be 0");
        assert_eq!(u64_at(&e, bss + 40), 16, "BSS p_memsz must be 16");
        assert_eq!(e.len(), 0x2008, "BSS must take no space in the file");
    }

    #[test]
    fn wx_is_kept() {
        let e = write_elf_data(&[0xC3; 10], b"abc\0", &[1; 8], 16, BASE + 0x120);
        for i in 0..u16_at(&e, 56) as usize {
            let f = u32_at(&e, phdr(&e, i) + 4);
            assert!(!(f & 2 != 0 && f & 1 != 0), "segment {i} is both writable and executable (W^X violation)");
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
