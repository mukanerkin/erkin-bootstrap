//! ELF64 yazıcı (W^X).
//!
//! Çıktı: ELF başlığı + iki program başlığı + metin (ilk sayfada), ardından
//! sayfa sınırına hizalı rodata. Section header yoktur. Metin segmenti `R|X`,
//! rodata segmenti `R`; hiçbir segment yazılabilir değildir.

/// Programın yükleneceği taban sanal adres.
pub const BASE: u64 = 0x400000;

const PAGE: u64 = 0x1000;
const EHDR_SIZE: u64 = 64;
const PHDR_SIZE: u64 = 56;
const PHNUM: u64 = 2;
/// Başlıkların toplam boyutu; metin hemen ardından başlar.
const HEADERS_SIZE: u64 = EHDR_SIZE + PHDR_SIZE * PHNUM;

const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;
const PF_R: u32 = 4;

/// Metin ve rodata'nın sanal adresleri.
pub struct Layout {
    pub text_vaddr: u64,
    pub rodata_vaddr: u64,
}

/// Rodata'nın dosyadaki (= BASE'e göre bellekteki) ofseti.
fn rodata_offset(text_len: usize) -> u64 {
    (HEADERS_SIZE + text_len as u64).div_ceil(PAGE) * PAGE
}

/// Metin başlıklarla birlikte ilk sayfada başlar; rodata metnin bittiği
/// yerden sonraki 0x1000 sınırına hizalanır (dosyada ve bellekte aynı ofset).
pub fn layout(text_len: usize) -> Layout {
    Layout {
        text_vaddr: BASE + HEADERS_SIZE,
        rodata_vaddr: BASE + rodata_offset(text_len),
    }
}

fn phdr(out: &mut Vec<u8>, flags: u32, offset: u64, size: u64) {
    out.extend_from_slice(&PT_LOAD.to_le_bytes());
    out.extend_from_slice(&flags.to_le_bytes());
    out.extend_from_slice(&offset.to_le_bytes());
    out.extend_from_slice(&(BASE + offset).to_le_bytes()); // p_vaddr
    out.extend_from_slice(&(BASE + offset).to_le_bytes()); // p_paddr
    out.extend_from_slice(&size.to_le_bytes()); // p_filesz
    out.extend_from_slice(&size.to_le_bytes()); // p_memsz
    out.extend_from_slice(&PAGE.to_le_bytes()); // p_align
}

/// Çalıştırılabilir ELF64 imgesini üretir. `entry` sanal giriş adresidir.
pub fn write_elf(text: &[u8], rodata: &[u8], entry: u64) -> Vec<u8> {
    let ro_off = rodata_offset(text.len());
    let mut out = Vec::with_capacity(ro_off as usize + rodata.len());

    // ELF başlığı
    out.extend_from_slice(&[0x7F, b'E', b'L', b'F', 2, 1, 1, 0]); // sihir, 64 bit, küçük-uçlu, sürüm, SysV
    out.extend_from_slice(&[0; 8]); // e_ident dolgusu
    out.extend_from_slice(&2u16.to_le_bytes()); // e_type = ET_EXEC
    out.extend_from_slice(&0x3Eu16.to_le_bytes()); // e_machine = EM_X86_64
    out.extend_from_slice(&1u32.to_le_bytes()); // e_version
    out.extend_from_slice(&entry.to_le_bytes()); // e_entry
    out.extend_from_slice(&EHDR_SIZE.to_le_bytes()); // e_phoff
    out.extend_from_slice(&0u64.to_le_bytes()); // e_shoff
    out.extend_from_slice(&0u32.to_le_bytes()); // e_flags
    out.extend_from_slice(&(EHDR_SIZE as u16).to_le_bytes()); // e_ehsize
    out.extend_from_slice(&(PHDR_SIZE as u16).to_le_bytes()); // e_phentsize
    out.extend_from_slice(&(PHNUM as u16).to_le_bytes()); // e_phnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shentsize
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shstrndx

    // Program başlıkları: metin (R|X, başlıkları da kapsar), rodata (R).
    phdr(&mut out, PF_R | PF_X, 0, HEADERS_SIZE + text.len() as u64);
    phdr(&mut out, PF_R, ro_off, rodata.len() as u64);

    out.extend_from_slice(text);
    out.resize(ro_off as usize, 0); // rodata'ya kadar sıfır dolgu
    out.extend_from_slice(rodata);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    // ELF64 alan ofsetleri (ELF belirtimi): e_type@16, e_machine@18, e_entry@24,
    // e_phoff@32, e_phentsize@54, e_phnum@56, e_shnum@60.
    // Program başlığı (56 bayt): p_type@0, p_flags@4, p_offset@8, p_vaddr@16,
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
    fn elf_kimligi() {
        let e = write_elf(&[0xC3], &[], BASE + 0xB0);
        assert_eq!(&e[0..4], [0x7F, 0x45, 0x4C, 0x46], "ELF sihirli baytları yanlış");
        assert_eq!(e[4], 2, "EI_CLASS 64 bit (2) olmalı");
        assert_eq!(e[5], 1, "EI_DATA küçük-uçlu (1) olmalı");
        assert_eq!(e[6], 1, "EI_VERSION 1 olmalı");
        assert_eq!(u16_at(&e, 16), 2, "e_type ET_EXEC (2) olmalı");
        assert_eq!(u16_at(&e, 18), 0x3E, "e_machine EM_X86_64 (0x3E) olmalı");
        assert_eq!(u16_at(&e, 60), 0, "section header olmamalı (e_shnum = 0)");
    }

    #[test]
    fn iki_segment_wx_yok() {
        let e = write_elf(&[0xC3; 10], b"abc\0", BASE + 0xB0);
        assert_eq!(u16_at(&e, 56), 2, "tam iki program başlığı olmalı");
        let flags: Vec<u32> = (0..2).map(|i| u32_at(&e, phdr(&e, i) + 4)).collect();
        assert_eq!(flags, [5, 4], "bayraklar [R|X, R] olmalı");
        for (i, f) in flags.iter().enumerate() {
            assert!(!(f & 2 != 0 && f & 1 != 0), "segment {i} hem yazılabilir hem çalıştırılabilir (W^X ihlali)");
            assert_eq!(u32_at(&e, phdr(&e, i)), 1, "segment {i} PT_LOAD olmalı");
            assert_eq!(u64_at(&e, phdr(&e, i) + 48), 0x1000, "p_align 0x1000 olmalı");
        }
    }

    #[test]
    fn rodata_hizali() {
        let text = vec![0x90u8; 5000]; // ilk sayfayı aşan metin
        let e = write_elf(&text, b"merhaba\0", BASE + 0xB0);
        let ph = phdr(&e, 1);
        let off = u64_at(&e, ph + 8);
        let vaddr = u64_at(&e, ph + 16);
        assert_eq!(off % 0x1000, 0, "rodata dosya ofseti sayfa hizalı olmalı");
        assert_eq!(vaddr - off, BASE, "rodata için p_vaddr - p_offset == BASE olmalı");
        assert_eq!(off, 0x2000, "5000 bayt metin + başlıklar ikinci sayfa sınırından sonra biter");
        assert_eq!(&e[off as usize..off as usize + 8], b"merhaba\0", "rodata baytları yerinde olmalı");
        assert_eq!(u64_at(&e, ph + 32), 8, "rodata p_filesz yanlış");
        assert_eq!(u64_at(&e, ph + 40), 8, "rodata p_memsz yanlış");
    }

    #[test]
    fn metin_basliklarla_ilk_sayfada() {
        let e = write_elf(&[0xC3; 3], &[], BASE + 0xB0);
        let ph = phdr(&e, 0);
        assert_eq!(u64_at(&e, ph + 8), 0, "metin segmenti dosya başından başlamalı");
        assert_eq!(u64_at(&e, ph + 16), BASE, "metin segmenti BASE'te başlamalı");
        assert_eq!(u64_at(&e, ph + 32), 0xB0 + 3, "metin segmenti başlıkları da kapsamalı");
        assert_eq!(&e[0xB0..0xB3], [0xC3; 3], "metin 0xB0 ofsetinde olmalı (64 + 2*56)");
    }

    #[test]
    fn layout_adresleri() {
        let l = layout(3);
        assert_eq!(l.text_vaddr, BASE + 0xB0, "metin başlıklardan hemen sonra başlamalı");
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "küçük metinde rodata ikinci sayfada olmalı");
        // Tam sınır: başlık+metin = 0x1000 → rodata aynı sınırda, çakışma yok.
        assert_eq!(layout(0x1000 - 0xB0).rodata_vaddr, BASE + 0x1000, "tam sınırda rodata 0x1000'de olmalı");
        assert_eq!(layout(0x1000 - 0xB0 + 1).rodata_vaddr, BASE + 0x2000, "sınırı bir bayt aşınca sonraki sayfaya geçmeli");
    }

    #[test]
    fn giris_adresi() {
        let e = write_elf(&[0xC3], &[], 0x400123);
        assert_eq!(u64_at(&e, 24), 0x400123, "e_entry verilen giriş adresi olmalı");
    }

    #[test]
    fn elle_kodlanmis_exit_42_calisir() {
        // mov rax, 60; mov rdi, 42; syscall  → exit(42). Bayt dizisi elle yazıldı.
        let text: Vec<u8> = vec![
            0x48, 0xB8, 60, 0, 0, 0, 0, 0, 0, 0, // mov rax, 60
            0x48, 0xBF, 42, 0, 0, 0, 0, 0, 0, 0, // mov rdi, 42
            0x0F, 0x05, // syscall
        ];
        let l = layout(text.len());
        let elf = write_elf(&text, &[], l.text_vaddr);
        let dir = std::env::temp_dir().join(format!("erkin_elf_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let yol = dir.join("exit42");
        std::fs::write(&yol, &elf).unwrap();
        std::fs::set_permissions(&yol, std::fs::Permissions::from_mode(0o755)).unwrap();
        // Başka bir iş parçacığının fork'u yazma tanıtıcısını tutarsa ETXTBSY olabilir; yeniden dene.
        let mut sonuc = Command::new(&yol).status();
        for _ in 0..20 {
            match &sonuc {
                Err(e) if e.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    sonuc = Command::new(&yol).status();
                }
                _ => break,
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
        let durum = sonuc.expect("üretilen ELF çalıştırılamadı");
        assert_eq!(durum.code(), Some(42), "çıkış kodu 42 olmalı");
    }
}
