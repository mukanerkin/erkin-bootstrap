//! ELF64 yazıcı (W^X).
//!
//! Çıktı: ELF başlığı + 3 program başlığı yuvası + metin (ilk sayfada), ardından
//! sayfa sınırına hizalı rodata. Section header yoktur. Metin segmenti `R|X`,
//! rodata segmenti `R` (rodata boşsa yazılmaz); BSS varsa son segment `R|W`
//! (dosyada yer tutmaz).
//! Hiçbir segment hem yazılabilir hem çalıştırılabilir değildir (W^X).

/// Programın yükleneceği taban sanal adres.
pub const BASE: u64 = 0x400000;

const PAGE: u64 = 0x1000;
const EHDR_SIZE: u64 = 64;
const PHDR_SIZE: u64 = 56;
/// Program başlığı yuvası sayısı. Metnin başlangıç adresi BSS'e bağlı olmasın
/// diye (`layout` BSS boyutunu bilmez) her zaman 3 yuva ayrılır; BSS yoksa
/// üçüncü yuva sıfır dolgudur ve `e_phnum` 2 olur.
const PHSLOTS: u64 = 3;
/// Başlıkların toplam boyutu (0xE8); metin hemen ardından başlar.
const HEADERS_SIZE: u64 = EHDR_SIZE + PHDR_SIZE * PHSLOTS;
/// İlk değerli veri segmenti varken bir yuva daha ayrılır (0x120). Veri yoksa
/// düzen bugünküyle birebir aynı kalsın diye yalnız o zaman kullanılır.
const HEADERS_SIZE_DATA: u64 = EHDR_SIZE + PHDR_SIZE * (PHSLOTS + 1);

fn headers_size(has_data: bool) -> u64 {
    if has_data { HEADERS_SIZE_DATA } else { HEADERS_SIZE }
}

const PT_LOAD: u32 = 1;
const PF_X: u32 = 1;
const PF_W: u32 = 2;
const PF_R: u32 = 4;

/// Metin, rodata ve BSS'in sanal adresleri.
pub struct Layout {
    pub text_vaddr: u64,
    pub rodata_vaddr: u64,
    /// İlk değerli veri segmenti (yoksa BSS ile aynı adres; kullanılmaz).
    pub data_vaddr: u64,
    pub bss_vaddr: u64,
}

/// Rodata'nın dosyadaki (= BASE'e göre bellekteki) ofseti.
fn rodata_offset(text_len: usize, has_data: bool) -> u64 {
    (headers_size(has_data) + text_len as u64).div_ceil(PAGE) * PAGE
}

/// Bir sonraki sayfa sınırı.
fn page_up(x: u64) -> u64 {
    x.div_ceil(PAGE) * PAGE
}

/// Veri segmentli yerleşim: metin, rodata, veri (rodatadan sonraki sayfa
/// sınırında), BSS (veriden sonraki sayfa sınırında). `data_len == 0` ise
/// `layout` ile aynıdır.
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

/// Metin başlıklarla birlikte ilk sayfada başlar; rodata metnin bittiği
/// yerden sonraki 0x1000 sınırına hizalanır (dosyada ve bellekte aynı ofset).
/// BSS, rodatanın bittiği yerden sonraki 0x1000 sınırına yerleşir.
pub fn layout(text_len: usize, rodata_len: usize) -> Layout {
    layout_data(text_len, rodata_len, 0)
}

/// Program başlığı; `filesz` dosyadaki, `memsz` bellekteki boyuttur.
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

/// Çalıştırılabilir ELF64 imgesini üretir. `entry` sanal giriş adresidir.
/// `bss_len > 0` ise dosyada yer tutmayan, sıfırlı `R|W` bir segment eklenir.
/// Rodata boşsa sıfır boyutlu `PT_LOAD` yazılmaz; yerleşim (BSS adresi dahil)
/// yine de aynı hizalama kuralıyla hesaplanır.
pub fn write_elf(text: &[u8], rodata: &[u8], bss_len: u64, entry: u64) -> Vec<u8> {
    write_elf_data(text, rodata, &[], bss_len, entry)
}

/// `write_elf` + ilk değerli veri: `data` boş değilse dosyadan yüklenen `R|W`
/// bir segment rodatadan sonraki sayfa sınırına yazılır, BSS ondan sonra gelir.
/// `data` boşsa çıktı `write_elf` ile bayt bayt aynıdır.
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
    out.extend_from_slice(&(phnum as u16).to_le_bytes()); // e_phnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shentsize
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shnum
    out.extend_from_slice(&0u16.to_le_bytes()); // e_shstrndx

    // Program başlıkları: metin (R|X, başlıkları da kapsar), rodata (R).
    let text_size = headers + text.len() as u64;
    phdr(&mut out, PF_R | PF_X, 0, text_size, text_size);
    if has_rodata {
        phdr(&mut out, PF_R, ro_off, rodata.len() as u64, rodata.len() as u64);
    }
    if has_data {
        // Veri: dosyadan yüklenir, yazılabilir, çalıştırılamaz (W^X).
        phdr(&mut out, PF_R | PF_W, data_off, data.len() as u64, data.len() as u64);
    }
    if bss_len > 0 {
        // BSS: dosyada bayt yok (filesz 0), bellekte sıfırlı. p_offset, p_vaddr
        // ile sayfa içinde uyumlu olsun diye vaddr − BASE alınır.
        phdr(&mut out, PF_R | PF_W, bss_off, 0, bss_len);
    }
    out.resize(headers as usize, 0); // kullanılmayan program başlığı yuvaları

    out.extend_from_slice(text);
    out.resize(ro_off as usize, 0); // rodata'ya kadar sıfır dolgu
    out.extend_from_slice(rodata);
    if has_data {
        out.resize(data_off as usize, 0); // veriye kadar sıfır dolgu
        out.extend_from_slice(data);
    }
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
        let e = write_elf(&[0xC3], &[], 0, BASE + 0xE8);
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
        let e = write_elf(&[0xC3; 10], b"abc\0", 0, BASE + 0xE8);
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
    fn rodata_bossa_segment_yok() {
        let e = write_elf(&[0xC3], &[], 0, BASE + 0xE8);
        assert_eq!(u16_at(&e, 56), 1, "rodata boşken yalnız metin segmenti olmalı (e_phnum 1)");
        assert_eq!(u32_at(&e, phdr(&e, 0) + 4), 5, "tek segment R|X olmalı");
    }

    #[test]
    fn rodata_bos_bss_var() {
        let e = write_elf(&[0xC3], &[], 64, BASE + 0xE8);
        assert_eq!(u16_at(&e, 56), 2, "rodata boş, BSS var: e_phnum 2");
        let flags: Vec<u32> = (0..2).map(|i| u32_at(&e, phdr(&e, i) + 4)).collect();
        assert_eq!(flags, [5, 6], "bayraklar [R|X, R|W] olmalı");
        assert_eq!(u64_at(&e, phdr(&e, 1) + 40), 64, "BSS p_memsz yanlış");
        assert_eq!(u64_at(&e, phdr(&e, 1) + 16), layout(1, 0).bss_vaddr, "BSS adresi rodata boşken de aynı kuralla hesaplanmalı");
    }

    #[test]
    fn rodata_hizali() {
        let text = vec![0x90u8; 5000]; // ilk sayfayı aşan metin
        let e = write_elf(&text, b"merhaba\0", 0, BASE + 0xE8);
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
        let e = write_elf(&[0xC3; 3], &[], 0, BASE + 0xE8);
        let ph = phdr(&e, 0);
        assert_eq!(u64_at(&e, ph + 8), 0, "metin segmenti dosya başından başlamalı");
        assert_eq!(u64_at(&e, ph + 16), BASE, "metin segmenti BASE'te başlamalı");
        assert_eq!(u64_at(&e, ph + 32), 0xE8 + 3, "metin segmenti başlıkları da kapsamalı");
        assert_eq!(&e[0xE8..0xEB], [0xC3; 3], "metin 0xE8 ofsetinde olmalı (64 + 3*56)");
    }

    #[test]
    fn layout_adresleri() {
        let l = layout(3, 0);
        assert_eq!(l.text_vaddr, BASE + 0xE8, "metin başlıklardan hemen sonra başlamalı");
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "küçük metinde rodata ikinci sayfada olmalı");
        // Tam sınır: başlık+metin = 0x1000 → rodata aynı sınırda, çakışma yok.
        assert_eq!(layout(0x1000 - 0xE8, 0).rodata_vaddr, BASE + 0x1000, "tam sınırda rodata 0x1000'de olmalı");
        assert_eq!(layout(0x1000 - 0xE8 + 1, 0).rodata_vaddr, BASE + 0x2000, "sınırı bir bayt aşınca sonraki sayfaya geçmeli");
    }

    #[test]
    fn giris_adresi() {
        let e = write_elf(&[0xC3], &[], 0, 0x400123);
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
        let l = layout(text.len(), 0);
        let elf = write_elf(&text, &[], 0, l.text_vaddr);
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

    // ---- M2 Görev 3: BSS ----

    #[test]
    fn bss_yoksa_iki_segment() {
        let e = write_elf(&[0xC3; 10], b"abc\0", 0, BASE + 0xE8);
        assert_eq!(u16_at(&e, 56), 2, "bss_len == 0 iken tam iki program başlığı olmalı");
    }

    #[test]
    fn bss_ucuncu_segment_rw() {
        let e = write_elf(&[0xC3; 10], b"abc\0", 64, BASE + 0xE8);
        assert_eq!(u16_at(&e, 56), 3, "bss_len > 0 iken üç program başlığı olmalı");
        let ph = phdr(&e, 2);
        assert_eq!(u32_at(&e, ph), 1, "BSS segmenti PT_LOAD olmalı");
        assert_eq!(u32_at(&e, ph + 4), 6, "BSS bayrakları R|W (6) olmalı");
        assert_eq!(u64_at(&e, ph + 32), 0, "BSS p_filesz 0 olmalı");
        assert_eq!(u64_at(&e, ph + 40), 64, "BSS p_memsz 64 olmalı");
        assert_eq!(u64_at(&e, ph + 16) % 0x1000, 0, "BSS p_vaddr sayfa hizalı olmalı");
        assert_eq!(u64_at(&e, ph + 16), layout(10, 4).bss_vaddr, "BSS p_vaddr layout ile aynı olmalı");
    }

    #[test]
    fn bss_rodatadan_sonra_sayfa_sinirinda() {
        // Metin ilk sayfada, rodata ikinci sayfada (0x1000..0x1004) → BSS 0x2000'de.
        let l = layout(10, 4);
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "rodata ikinci sayfada olmalı");
        assert_eq!(l.bss_vaddr, BASE + 0x2000, "BSS rodatanın bittiği yerden sonraki sayfa sınırında olmalı");
        // Rodata tam sayfa sınırında biterse BSS orada başlar.
        assert_eq!(layout(10, 0x1000).bss_vaddr, BASE + 0x2000, "tam sınırda BSS aynı sınırda olmalı");
        assert_eq!(layout(10, 0x1001).bss_vaddr, BASE + 0x3000, "sınırı aşınca sonraki sayfaya geçmeli");
    }

    #[test]
    fn hicbir_segment_wx_degil() {
        let e = write_elf(&[0xC3; 10], b"abc\0", 64, BASE + 0xE8);
        for i in 0..3 {
            let f = u32_at(&e, phdr(&e, i) + 4);
            assert!(!(f & 2 != 0 && f & 1 != 0), "segment {i} hem yazılabilir hem çalıştırılabilir (W^X ihlali)");
        }
    }

    #[test]
    fn bss_yazilabilir_calisir() {
        // lea rax,[rip→bss] · mov rcx,7 · mov [rax],rcx · mov rax,[rax] · mov rdi,rax · mov rax,60 · syscall
        // Kodlama Asm ile yapılır, BSS adresi yamalanır; çıkış kodu 7 olmalı.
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
        let rip_sonrasi = l.text_vaddr + (disp_at as u64 + 4);
        let disp = (l.bss_vaddr as i64 - rip_sonrasi as i64) as i32;
        a.code[disp_at..disp_at + 4].copy_from_slice(&disp.to_le_bytes());
        let elf = write_elf(&a.code, &[], 8, l.text_vaddr);
        assert_eq!(calistir(&elf, "bss7"), Some(7), "BSS'e yazılan 7 geri okunup çıkış kodu olmalı");
    }

    // ---- M5 Görev 2: ilk değerli static için veri segmenti ----
    // Beklenen değerler elle: veri segmenti varken 4 yuva → başlıklar 64 + 4*56 = 288 = 0x120.
    // 10 bayt metin → 0x12A, sonraki sayfa sınırı 0x1000 (rodata); rodata 4 bayt → 0x1004,
    // sonraki sınır 0x2000 (veri); veri 8 bayt → 0x2008, sonraki sınır 0x3000 (BSS).

    #[test]
    fn ilk_degersiz_duzen_ayni() {
        // Veri boşken yeni giriş eski girişle bayt bayt aynı ve yerleşim değişmez.
        let eski = write_elf(&[0xC3; 10], b"abc\0", 64, BASE + 0xE8);
        let yeni = write_elf_data(&[0xC3; 10], b"abc\0", &[], 64, BASE + 0xE8);
        assert_eq!(eski, yeni, "veri segmenti yokken ikili bugünküyle aynı olmalı");
        let l = layout_data(10, 4, 0);
        assert_eq!(l.text_vaddr, BASE + 0xE8, "veri yokken metin 0xE8'de kalmalı");
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "veri yokken rodata adresi değişmemeli");
        assert_eq!(l.bss_vaddr, BASE + 0x2000, "veri yokken BSS adresi değişmemeli");
    }

    #[test]
    fn veri_segmenti_basliklari() {
        let veri: Vec<u8> = (1..=8).collect();
        let e = write_elf_data(&[0xC3; 10], b"abc\0", &veri, 0, BASE + 0x120);
        assert_eq!(u16_at(&e, 56), 3, "metin + rodata + veri: e_phnum 3");
        let ph = phdr(&e, 2);
        assert_eq!(u32_at(&e, ph), 1, "veri segmenti PT_LOAD olmalı");
        assert_eq!(u32_at(&e, ph + 4), 6, "veri segmenti R|W (6) olmalı");
        assert_eq!(u64_at(&e, ph + 8), 0x2000, "veri p_offset rodatadan sonraki sayfa sınırı (0x2000) olmalı");
        assert_eq!(u64_at(&e, ph + 16), BASE + 0x2000, "veri p_vaddr BASE + 0x2000 olmalı");
        assert_eq!(u64_at(&e, ph + 32), 8, "veri p_filesz 8 olmalı");
        assert_eq!(u64_at(&e, ph + 40), 8, "veri p_memsz 8 olmalı");
        assert_eq!(u64_at(&e, ph + 48), 0x1000, "veri p_align 0x1000 olmalı");
        assert_eq!(&e[0x2000..0x2008], &veri[..], "ilk değerler dosyada 0x2000 ofsetinde olmalı");
        assert_eq!(e.len(), 0x2008, "dosya veri segmentinin sonunda bitmeli");
        assert_eq!(&e[0x120..0x12A], [0xC3; 10], "veri varken metin 0x120 ofsetinde olmalı (64 + 4*56)");
        assert_eq!(u64_at(&e, phdr(&e, 0) + 32), 0x120 + 10, "metin segmenti dört yuvalık başlıkları kapsamalı");
        let l = layout_data(10, 4, 8);
        assert_eq!(l.text_vaddr, BASE + 0x120, "veri varken metin başlıklardan (0x120) sonra başlamalı");
        assert_eq!(l.rodata_vaddr, BASE + 0x1000, "rodata 0x1000'de olmalı");
        assert_eq!(l.data_vaddr, BASE + 0x2000, "veri 0x2000'de olmalı");
        assert_eq!(l.bss_vaddr, BASE + 0x3000, "BSS veri segmentinden sonraki sınırda (0x3000) olmalı");
    }

    #[test]
    fn veri_rodata_bos() {
        // Başlıklar+metin 0x121 → rodata ofseti 0x1000 (boş) → veri 0x1000'de.
        let e = write_elf_data(&[0xC3], &[], &[7; 8], 0, BASE + 0x120);
        assert_eq!(u16_at(&e, 56), 2, "rodata boş, veri var: e_phnum 2");
        let ph = phdr(&e, 1);
        assert_eq!(u32_at(&e, ph + 4), 6, "ikinci segment veri (R|W) olmalı");
        assert_eq!(u64_at(&e, ph + 8), 0x1000, "veri p_offset 0x1000 olmalı");
        assert_eq!(&e[0x1000..0x1008], [7; 8], "ilk değerler 0x1000'de olmalı");
    }

    #[test]
    fn veri_ve_bss_birlikte() {
        let e = write_elf_data(&[0xC3; 10], b"abc\0", &[9; 8], 16, BASE + 0x120);
        assert_eq!(u16_at(&e, 56), 4, "metin + rodata + veri + BSS: e_phnum 4");
        let flags: Vec<u32> = (0..4).map(|i| u32_at(&e, phdr(&e, i) + 4)).collect();
        assert_eq!(flags, [5, 4, 6, 6], "bayraklar [R|X, R, R|W, R|W] olmalı");
        let veri = phdr(&e, 2);
        let bss = phdr(&e, 3);
        assert_eq!(u64_at(&e, veri + 16), BASE + 0x2000, "veri 0x2000'de olmalı");
        assert_eq!(u64_at(&e, veri + 32), 8, "veri p_filesz 8 olmalı");
        assert_eq!(u64_at(&e, bss + 8), 0x3000, "BSS p_offset 0x3000 olmalı");
        assert_eq!(u64_at(&e, bss + 16), BASE + 0x3000, "BSS veri segmentinden sonra 0x3000'de olmalı");
        assert_eq!(u64_at(&e, bss + 32), 0, "BSS p_filesz 0 olmalı");
        assert_eq!(u64_at(&e, bss + 40), 16, "BSS p_memsz 16 olmalı");
        assert_eq!(e.len(), 0x2008, "BSS dosyada yer tutmamalı");
    }

    #[test]
    fn wx_korunur() {
        let e = write_elf_data(&[0xC3; 10], b"abc\0", &[1; 8], 16, BASE + 0x120);
        for i in 0..u16_at(&e, 56) as usize {
            let f = u32_at(&e, phdr(&e, i) + 4);
            assert!(!(f & 2 != 0 && f & 1 != 0), "segment {i} hem yazılabilir hem çalıştırılabilir (W^X ihlali)");
        }
    }

    /// ELF'i geçici dizine yazıp çalıştırır, çıkış kodunu döndürür.
    fn calistir(elf: &[u8], ad: &str) -> Option<i32> {
        let dir = std::env::temp_dir().join(format!("erkin_elf_bss_{}_{}", std::process::id(), ad));
        std::fs::create_dir_all(&dir).unwrap();
        let yol = dir.join(ad);
        std::fs::write(&yol, elf).unwrap();
        std::fs::set_permissions(&yol, std::fs::Permissions::from_mode(0o755)).unwrap();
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
        sonuc.expect("üretilen ELF çalıştırılamadı").code()
    }
}
