//! Meta-VM'in program kipi (B0, `target = vm`): Erkin programını makine kodu yerine
//! yorumlar.
//!
//! Komut anlamları kontrat kipiyle ve x86-64 kod üreticisiyle aynıdır (ikili işlemler
//! `vm::arith`'i paylaşır). Farklar:
//! - Bellek tek doğrusal dizi değil, **ayrı bölgelerdir**: rodata (dizeler, salt okunur),
//!   veri (`static`'ler; ilk değerler kopyalı), argümanlar (`argv` dizisi + NUL'lu dizeler),
//!   çerçeveler ve her `mmap` için ayrı bir bölge. Her erişim tek bir canlı bölgenin içinde
//!   kalmalıdır; değilse E0067. Dönen çerçevenin belleği, `munmap` edilen bölge geçersizleşir.
//!   0 ve `GUARD` altı hiçbir bölgeye düşmez.
//! - Sistem çağrıları `ProgramIo` üstünden taklit edilir (tasarım §4 tablosu); başkası E0066.
//! - Çerçeve belleği 8 MiB'ı aşarsa E0069; adım sınırı yoktur (makine kodu gibi).
//! - Sıfıra bölme ve `sdiv(MIN, -1)` E0068 (makine kodunda SIGFPE).
//! - Teşhis konumu hatalı komutun `Function.spans` konumudur; fonksiyon adı iç önek gizlenmiş.
//!
//! Çerçeve düzeni kod üreticiyle aynıdır: yerel `j` → `fp - 8(j+1)`, parametre `i` →
//! `fp + 16 + 8(n-1-i)`; çerçeveler bölgede yukarı doğru dizilir, her biri 16'ya hizalı.

use crate::host::user_name;
use crate::vm::{arith, width_bytes, ArithError, GUARD};
use erkin_core::ir::{FuncId, Function, Inst, Module, Width};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::span::Span;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Programın dış dünyası. Dönüşler Linux gibidir: hata `-errno`.
pub trait ProgramIo {
    fn read(&mut self, fd: u64, buf: &mut [u8]) -> i64;
    fn write(&mut self, fd: u64, data: &[u8]) -> i64;
    /// Bayraklar VM'de önceden denetlenir.
    fn open(&mut self, path: &[u8], flags: u64, mode: u64) -> i64;
    fn close(&mut self, fd: u64) -> i64;
    fn lseek(&mut self, fd: u64, off: i64, whence: u64) -> i64;
    /// (saniye, nanosaniye); bilinmeyen saat `None` → `-EINVAL`.
    fn clock_gettime(&mut self, clock: u64) -> Option<(u64, u64)>;
    fn getrandom(&mut self, buf: &mut [u8]) -> i64;
}

// ---- Linux sabitleri (x86-64) ----
const EBADF: i64 = 9;
const EINVAL: i64 = 22;
const ENOMEM: i64 = 12;
const ESPIPE: i64 = 29;
const EIO: i64 = 5;
const O_ACCMODE: u64 = 3;
const O_CREAT: u64 = 0x40;
const O_TRUNC: u64 = 0x200;
const O_APPEND: u64 = 0x400;
const PROT_RW: u64 = 3;
const MAP_PRIVATE_ANON: u64 = 0x22;

// ---- Bölge adresleri (tasarım §6: kurucuya bırakıldı) ----
// Bölgeler birbirinden çok uzaktır: bir bölgenin sonundan taşan adres komşu bölgeye düşmez.
const RODATA_BASE: u64 = 0x1000;
const DATA_BASE: u64 = 1 << 32;
const ARGS_BASE: u64 = 1 << 36;
const STACK_BASE: u64 = 1 << 40;
const MMAP_BASE: u64 = 1 << 44;
/// Çerçeve belleği sınırı: makine kodundaki varsayılan 8 MiB yığın.
const STACK_LIMIT: usize = 8 << 20;
/// Bütün `mmap` bölgelerinin toplam sınırı; aşılırsa `-ENOMEM` (makine belleğini korur).
const MMAP_LIMIT: u64 = 1 << 30;
const PAGE: u64 = 4096;

/// Geçersiz erişim: yazma mı, kaç bayt, hangi adres.
struct Fault {
    write: bool,
    len: u64,
    addr: u64,
}

#[derive(Clone, Copy)]
enum Area {
    Rodata,
    Data,
    Args,
    Stack,
    Map(u64),
}

struct Mem {
    rodata: Vec<u8>,
    data: Vec<u8>,
    args: Vec<u8>,
    /// Canlı çerçeveler; dönüşte kısaltılır.
    stack: Vec<u8>,
    /// Başlangıç adresi → bölge.
    maps: BTreeMap<u64, Vec<u8>>,
    next_map: u64,
    mapped: u64,
}

impl Mem {
    /// `addr`'yi içeren bölge ve onun başlangıç adresi.
    fn area(&self, addr: u64) -> Option<(Area, u64, usize)> {
        let in_ = |base: u64, len: usize| addr >= base && addr - base < len as u64;
        if in_(STACK_BASE, self.stack.len()) {
            return Some((Area::Stack, STACK_BASE, self.stack.len()));
        }
        if in_(DATA_BASE, self.data.len()) {
            return Some((Area::Data, DATA_BASE, self.data.len()));
        }
        if in_(RODATA_BASE, self.rodata.len()) {
            return Some((Area::Rodata, RODATA_BASE, self.rodata.len()));
        }
        if in_(ARGS_BASE, self.args.len()) {
            return Some((Area::Args, ARGS_BASE, self.args.len()));
        }
        let (&base, v) = self.maps.range(..=addr).next_back()?;
        in_(base, v.len()).then_some((Area::Map(base), base, v.len()))
    }

    fn bytes(&self, a: Area) -> &[u8] {
        match a {
            Area::Rodata => &self.rodata,
            Area::Data => &self.data,
            Area::Args => &self.args,
            Area::Stack => &self.stack,
            Area::Map(b) => &self.maps[&b],
        }
    }

    /// Yazılabilir bölgenin baytları; rodata yazılamaz.
    fn bytes_mut(&mut self, a: Area) -> Option<&mut [u8]> {
        match a {
            Area::Rodata => None,
            Area::Data => Some(&mut self.data),
            Area::Args => Some(&mut self.args),
            Area::Stack => Some(&mut self.stack),
            Area::Map(b) => self.maps.get_mut(&b).map(|v| v.as_mut_slice()),
        }
    }

    /// `[addr, addr+len)` tek bir bölgedeyse bölge ve bölge içi ofset.
    fn locate(&self, addr: u64, len: u64) -> Option<(Area, usize)> {
        let (a, base, n) = self.area(addr)?;
        let off = addr - base;
        (off.checked_add(len)? <= n as u64).then_some((a, off as usize))
    }

    fn read(&self, addr: u64, len: u64) -> Result<&[u8], Fault> {
        if len == 0 {
            return Ok(&[]);
        }
        let (a, off) = self.locate(addr, len).ok_or(Fault { write: false, len, addr })?;
        Ok(&self.bytes(a)[off..off + len as usize])
    }

    fn write(&mut self, addr: u64, len: u64) -> Result<&mut [u8], Fault> {
        if len == 0 {
            return Ok(&mut []);
        }
        let fault = Fault { write: true, len, addr };
        let (a, off) = self.locate(addr, len).ok_or(Fault { write: true, len, addr })?;
        let b = self.bytes_mut(a).ok_or(fault)?;
        Ok(&mut b[off..off + len as usize])
    }

    fn load(&self, addr: u64, w: Width) -> Result<u64, Fault> {
        let n = width_bytes(w);
        let mut buf = [0u8; 8];
        buf[..n as usize].copy_from_slice(self.read(addr, n)?);
        Ok(u64::from_le_bytes(buf))
    }

    fn store(&mut self, addr: u64, w: Width, v: u64) -> Result<(), Fault> {
        let n = width_bytes(w);
        self.write(addr, n)?.copy_from_slice(&v.to_le_bytes()[..n as usize]);
        Ok(())
    }

    /// `addr`'den başlayan yazılabilir bölgede kalan bayt sayısı (yoksa 0).
    fn writable_room(&self, addr: u64) -> u64 {
        match self.area(addr) {
            Some((Area::Rodata, ..)) | None => 0,
            Some((_, base, n)) => n as u64 - (addr - base),
        }
    }

    /// NUL ile biten dize (NUL hariç); bölge sonuna kadar NUL yoksa ilk geçersiz bayt hatadır.
    fn cstr(&self, addr: u64) -> Result<Vec<u8>, Fault> {
        let Some((a, base, n)) = self.area(addr) else {
            return Err(Fault { write: false, len: 1, addr });
        };
        let rest = &self.bytes(a)[(addr - base) as usize..];
        match rest.iter().position(|&b| b == 0) {
            Some(k) => Ok(rest[..k].to_vec()),
            None => Err(Fault { write: false, len: 1, addr: base + n as u64 }),
        }
    }
}

fn align(n: usize, to: usize) -> usize {
    n.div_ceil(to) * to
}

struct Frame {
    func: FuncId,
    pc: usize,
    fp: u64,
    /// Çerçeve açılmadan önceki çerçeve belleği boyu; dönüşte buraya kısaltılır.
    base: usize,
}

/// Sistem çağrısının sonucu.
enum Flow {
    Value(u64),
    Exit(i32),
}

/// Modülü program kipinde koşturur. `Ok(çıkış kodu, 0..=255)` ya da VM teşhisi (E0065–E0069,
/// konumlu). `args[0]` program adıdır (`argv(0)`).
pub fn run_program(module: &Module, args: &[Vec<u8>], io: &mut dyn ProgramIo) -> Result<i32, Diagnostic> {
    let funcs: &[Function] = &module.functions;
    let loc = |f: FuncId, idx: usize| -> (&str, Option<Span>) { (user_name(&funcs[f].name), funcs[f].spans.get(idx).copied()) };

    // Yükleme: `raw` hiç çalışmasa da reddedilir (E0065); `meta` lower'da üretilmez.
    for (fi, f) in funcs.iter().enumerate() {
        for (idx, i) in f.body.iter().enumerate() {
            match i {
                Inst::Raw(_) => {
                    let (name, span) = loc(fi, idx);
                    return Err(diag::vm_raw(name, span));
                }
                Inst::Meta { .. } => panic!("iç hata: program kodunda `meta` komutu (`{}`); lower bunu üretmez", f.name),
                _ => {}
            }
        }
    }

    // Rodata: her dize NUL ile biter (kod üretici gibi).
    let mut rodata = Vec::new();
    let mut str_addrs = Vec::new();
    for s in &module.strings {
        str_addrs.push(RODATA_BASE + rodata.len() as u64);
        rodata.extend_from_slice(s);
        rodata.push(0);
    }
    // Veri: static'ler 8'e yuvarlanmış boyutla art arda; ilk değerler başa kopyalı.
    let mut data = Vec::new();
    let mut static_addrs = Vec::new();
    for st in &module.statics {
        let at = data.len();
        static_addrs.push(DATA_BASE + at as u64);
        data.resize(at + align(st.size as usize, 8), 0);
        if let Some(init) = &st.init {
            data[at..at + init.len()].copy_from_slice(init);
        }
    }
    // Argümanlar: `argv` dizisi (argc + 1 gösterici, sonuncusu 0) ve ardından NUL'lu dizeler.
    let table = 8 * (args.len() + 1);
    let mut argmem = vec![0u8; table];
    for (i, a) in args.iter().enumerate() {
        let addr = ARGS_BASE + argmem.len() as u64;
        argmem[8 * i..8 * i + 8].copy_from_slice(&addr.to_le_bytes());
        argmem.extend_from_slice(a);
        argmem.push(0);
    }
    let labels: Vec<Vec<Option<usize>>> = funcs
        .iter()
        .map(|f| {
            let mut t = vec![None; f.labels as usize];
            for (idx, i) in f.body.iter().enumerate() {
                if let Inst::Label(l) = i {
                    if let Some(slot) = t.get_mut(*l as usize) {
                        *slot = Some(idx);
                    }
                }
            }
            t
        })
        .collect();
    let mut mem = Mem { rodata, data, args: argmem, stack: Vec::new(), maps: BTreeMap::new(), next_map: MMAP_BASE, mapped: 0 };
    debug_assert!(GUARD <= RODATA_BASE, "bölgeler GUARD'ın üstünde başlamalı");

    let mut stack: Vec<u64> = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    // Çerçeve açar: yerel + 16 bayt (kaydedilmiş rbp/dönüş yeri) + parametreler.
    // `Err(())`: çerçeve belleği 8 MiB'ı aşar.
    let enter = |mem: &mut Mem, frames: &mut Vec<Frame>, f: FuncId, args: &[u64]| -> Result<(), ()> {
        let def = funcs.get(f).unwrap_or_else(|| panic!("iç hata: tanımsız fonksiyon {f}"));
        assert_eq!(args.len(), def.params as usize, "iç hata: `{}` argüman sayısı", def.name);
        let base = mem.stack.len();
        let start = align(base, 16);
        let (locals, params) = (def.locals as usize, def.params as usize);
        let end = start.checked_add(8 * locals + 16 + 8 * params).ok_or(())?;
        if end > STACK_LIMIT {
            return Err(());
        }
        mem.stack.resize(end, 0);
        let fp = STACK_BASE + (start + 8 * locals) as u64;
        for (i, v) in args.iter().enumerate() {
            let at = start + 8 * locals + 16 + 8 * (params - 1 - i);
            mem.stack[at..at + 8].copy_from_slice(&v.to_le_bytes());
        }
        frames.push(Frame { func: f, pc: 0, fp, base });
        Ok(())
    };
    if enter(&mut mem, &mut frames, module.main, &[]).is_err() {
        return Err(diag::vm_stack_overflow(user_name(&funcs[module.main].name), user_name(&funcs[module.main].name), None));
    }
    let pop = |stack: &mut Vec<u64>| stack.pop().expect("iç hata: değer yığını boş (bozuk IR)");

    loop {
        let fr = frames.last_mut().expect("çerçeve yığını boş olamaz");
        let (fid, idx) = (fr.func, fr.pc);
        let def = &funcs[fid];
        // Gövde Return ile bitmediyse kod üreticideki güvenlik ağı: 0 döndür.
        let implicit = idx >= def.body.len();
        let inst = if implicit { &Inst::Return } else { &def.body[idx] };
        fr.pc += 1;
        let fp = fr.fp;
        let local = |j: u32| fp - 8 * (j as u64 + 1);
        let param = |i: u32| fp + 16 + 8 * (def.params as u64 - 1 - i as u64);
        let fault = |f: Fault| {
            let (name, span) = loc(fid, idx);
            diag::vm_bad_access(f.write, f.len, f.addr, name, span)
        };
        match inst {
            Inst::PushInt(v) => stack.push(*v),
            Inst::PushStr(id) => stack.push(str_addrs[*id]),
            Inst::LoadLocal(j) => stack.push(mem.load(local(*j), Width::W64).map_err(fault)?),
            Inst::StoreLocal(j) => {
                let v = pop(&mut stack);
                mem.store(local(*j), Width::W64, v).map_err(fault)?;
            }
            Inst::LoadParam(i) => stack.push(mem.load(param(*i), Width::W64).map_err(fault)?),
            Inst::StoreParam(i) => {
                let v = pop(&mut stack);
                mem.store(param(*i), Width::W64, v).map_err(fault)?;
            }
            Inst::AddrLocal(j) => stack.push(local(*j)),
            Inst::AddrParam(i) => stack.push(param(*i)),
            Inst::AddrStatic(s) => stack.push(static_addrs[*s]),
            Inst::Call { func, args } => {
                let n = *args as usize;
                assert!(stack.len() >= n, "iç hata: değer yığını boş (bozuk IR)");
                let call_args = stack.split_off(stack.len() - n);
                if enter(&mut mem, &mut frames, *func, &call_args).is_err() {
                    let (name, span) = loc(fid, idx);
                    let callee = funcs.get(*func).map_or("?", |f| user_name(&f.name));
                    return Err(diag::vm_stack_overflow(callee, name, span));
                }
            }
            Inst::Drop => {
                pop(&mut stack);
            }
            Inst::Return => {
                let v = if implicit { 0 } else { pop(&mut stack) };
                let fr = frames.pop().expect("çerçeve var");
                mem.stack.truncate(fr.base);
                if frames.is_empty() {
                    // `_start`: `exit(main())`; çekirdek düşük 8 biti alır.
                    return Ok((v & 0xff) as i32);
                }
                stack.push(v);
            }
            Inst::Bin(op) => {
                let b = pop(&mut stack);
                let a = pop(&mut stack);
                match arith(*op, a, b) {
                    Ok(v) => stack.push(v),
                    Err(e) => {
                        let (name, span) = loc(fid, idx);
                        return Err(match e {
                            ArithError::DivZero => diag::vm_div_zero(name, span),
                            ArithError::SignedOverflow => diag::vm_signed_div_overflow(name, span),
                        });
                    }
                }
            }
            Inst::Neg => {
                let a = pop(&mut stack);
                stack.push(a.wrapping_neg());
            }
            Inst::Not => {
                let a = pop(&mut stack);
                stack.push(!a);
            }
            Inst::Load(w) => {
                let a = pop(&mut stack);
                stack.push(mem.load(a, *w).map_err(fault)?);
            }
            Inst::Store(w) => {
                let v = pop(&mut stack);
                let a = pop(&mut stack);
                mem.store(a, *w, v).map_err(fault)?;
            }
            Inst::Label(_) => {}
            Inst::Jump(l) | Inst::JumpIfZero(l) => {
                let take = match inst {
                    Inst::JumpIfZero(_) => pop(&mut stack) == 0,
                    _ => true,
                };
                if take {
                    let to = labels[fid].get(*l as usize).copied().flatten();
                    frames.last_mut().expect("çerçeve var").pc = to.unwrap_or_else(|| panic!("iç hata: tanımsız etiket {l} (bozuk IR)"));
                }
            }
            Inst::Argc => stack.push(args.len() as u64),
            Inst::Argv => {
                // `[rsp + 8 + 8i]`: argv dizisi argc + 1 öğedir; ötesi geçersiz okuma.
                let i = pop(&mut stack);
                let addr = ARGS_BASE.wrapping_add(i.wrapping_mul(8));
                if i > args.len() as u64 {
                    return Err(fault(Fault { write: false, len: 8, addr }));
                }
                stack.push(mem.load(addr, Width::W64).map_err(fault)?);
            }
            Inst::Syscall { args: k } => {
                let k = *k as usize;
                assert!(stack.len() > k, "iç hata: değer yığını boş (bozuk IR)");
                let vals = stack.split_off(stack.len() - k);
                let nr = pop(&mut stack);
                // Verilmeyen argüman yazmacı VM'de 0'dır.
                let mut a = [0u64; 6];
                a[..k].copy_from_slice(&vals);
                let (name, span) = loc(fid, idx);
                match syscall(&mut mem, io, nr, a, name, span)? {
                    Flow::Value(v) => stack.push(v),
                    Flow::Exit(code) => return Ok(code),
                }
            }
            Inst::Raw(_) | Inst::Meta { .. } => unreachable!("yükleme bu komutları reddeder"),
        }
    }
}

/// Tasarım §4 tablosundaki sistem çağrıları.
fn syscall(mem: &mut Mem, io: &mut dyn ProgramIo, nr: u64, a: [u64; 6], func: &str, span: Option<Span>) -> Result<Flow, Diagnostic> {
    let fault = |f: Fault| diag::vm_bad_access(f.write, f.len, f.addr, func, span);
    let v = |r: i64| Ok(Flow::Value(r as u64));
    match nr {
        0 => {
            let (fd, buf, n) = (a[0], a[1], a[2]);
            if n == 0 {
                return v(io.read(fd, &mut []));
            }
            // Yalnız gerçekten aktarılan baytlar denetlenir (Linux da girdi kadar yazar);
            // tampona sığmayan bir bayt fazlası istenir ki taşma görülsün.
            let room = mem.writable_room(buf);
            if room == 0 {
                return Err(fault(Fault { write: true, len: n, addr: buf }));
            }
            let mut tmp = vec![0u8; n.min(room + 1) as usize];
            let r = io.read(fd, &mut tmp);
            if r > 0 {
                mem.write(buf, r as u64).map_err(fault)?.copy_from_slice(&tmp[..r as usize]);
            }
            v(r)
        }
        1 => {
            let data = mem.read(a[1], a[2]).map_err(fault)?;
            v(io.write(a[0], data))
        }
        2 => {
            let path = mem.cstr(a[0]).map_err(fault)?;
            let flags = a[1];
            let bad = flags & !(O_ACCMODE | O_CREAT | O_TRUNC | O_APPEND);
            if bad != 0 {
                return Err(diag::vm_open_flags(bad, func, span));
            }
            v(io.open(&path, flags, a[2]))
        }
        3 => v(io.close(a[0])),
        8 => v(io.lseek(a[0], a[1] as i64, a[2])),
        9 => {
            let (len, prot, flags, fd, off) = (a[1], a[2], a[3], a[4], a[5]);
            // Adres ipucu (a[0]) `MAP_FIXED` olmadan bağlayıcı değildir; yok sayılır.
            if prot != PROT_RW || flags != MAP_PRIVATE_ANON || fd != u64::MAX || off != 0 {
                return Err(diag::vm_mmap_form(prot, flags, fd, off, func, span));
            }
            if len == 0 {
                return v(-EINVAL);
            }
            let size = match len.checked_add(PAGE - 1) {
                Some(x) => x / PAGE * PAGE,
                None => return v(-ENOMEM),
            };
            if mem.mapped.saturating_add(size) > MMAP_LIMIT {
                return v(-ENOMEM);
            }
            let addr = mem.next_map;
            // Bölgeler arasında bir sayfa boşluk: taşan adres komşu bölgeye düşmez.
            mem.next_map += size + PAGE;
            mem.mapped += size;
            mem.maps.insert(addr, vec![0u8; size as usize]);
            v(addr as i64)
        }
        11 => {
            let (addr, len) = (a[0], a[1]);
            if addr % PAGE != 0 || len == 0 {
                return v(-EINVAL);
            }
            let Some(end) = len.checked_add(PAGE - 1).and_then(|x| addr.checked_add(x / PAGE * PAGE)) else {
                return v(-EINVAL);
            };
            // Linux'ta eşlenmemiş aralığı kaldırmak hata değildir (0 döner).
            let hit: Vec<(u64, u64)> =
                mem.maps.iter().filter(|(&s, r)| s < end && s + r.len() as u64 > addr).map(|(&s, r)| (s, r.len() as u64)).collect();
            if hit.iter().any(|&(s, n)| s < addr || s + n > end) {
                return Err(diag::vm_munmap_partial(addr, len, func, span));
            }
            for (s, n) in hit {
                mem.maps.remove(&s);
                mem.mapped -= n;
            }
            v(0)
        }
        60 | 231 => Ok(Flow::Exit((a[0] & 0xff) as i32)),
        228 => match io.clock_gettime(a[0]) {
            Some((sec, nsec)) => {
                let out = mem.write(a[1], 16).map_err(fault)?;
                out[..8].copy_from_slice(&sec.to_le_bytes());
                out[8..].copy_from_slice(&nsec.to_le_bytes());
                v(0)
            }
            None => v(-EINVAL),
        },
        318 => {
            let (buf, len, flags) = (a[0], a[1], a[2]);
            // GRND_NONBLOCK | GRND_RANDOM
            if flags & !3 != 0 {
                return v(-EINVAL);
            }
            let out = mem.write(buf, len).map_err(fault)?;
            v(io.getrandom(out))
        }
        _ => Err(diag::vm_unknown_syscall(nr, func, span)),
    }
}

/// Gerçek G/Ç (std ile): stdin/stdout/stderr, dosyalar (fd 3'ten), saat, `/dev/urandom`.
pub struct RealIo {
    /// `Some`: stdin bu baytlardır (testte `girdi`); `None`: gerçek stdin.
    stdin: Option<Vec<u8>>,
    stdin_pos: usize,
    /// `Some`: stdout belleğe birikir.
    captured: Option<Vec<u8>>,
    files: HashMap<u64, File>,
    /// Kapatılmış 0/1/2.
    closed_std: [bool; 3],
    start: Instant,
}

/// `io::Error` → `-errno`.
fn errno(e: std::io::Error) -> i64 {
    -(e.raw_os_error().map_or(EIO, i64::from))
}

impl RealIo {
    /// `stdin` `None`: gerçek stdin; `capture_stdout`: stdout belleğe (`take_stdout`).
    pub fn new(stdin: Option<Vec<u8>>, capture_stdout: bool) -> RealIo {
        RealIo {
            stdin,
            stdin_pos: 0,
            captured: capture_stdout.then(Vec::new),
            files: HashMap::new(),
            closed_std: [false; 3],
            start: Instant::now(),
        }
    }

    /// Capture kipinde biriken stdout (alınınca boşalır).
    pub fn take_stdout(&mut self) -> Vec<u8> {
        self.captured.as_mut().map(std::mem::take).unwrap_or_default()
    }

    fn std_open(&self, fd: u64) -> bool {
        fd < 3 && !self.closed_std[fd as usize]
    }
}

impl ProgramIo for RealIo {
    fn read(&mut self, fd: u64, buf: &mut [u8]) -> i64 {
        if fd == 0 && self.std_open(0) {
            return match &self.stdin {
                Some(data) => {
                    let n = buf.len().min(data.len() - self.stdin_pos);
                    buf[..n].copy_from_slice(&data[self.stdin_pos..self.stdin_pos + n]);
                    self.stdin_pos += n;
                    n as i64
                }
                None => std::io::stdin().read(buf).map_or_else(errno, |n| n as i64),
            };
        }
        match self.files.get_mut(&fd) {
            Some(f) => f.read(buf).map_or_else(errno, |n| n as i64),
            None => -EBADF,
        }
    }

    fn write(&mut self, fd: u64, data: &[u8]) -> i64 {
        let n = data.len() as i64;
        if fd == 1 && self.std_open(1) {
            if let Some(c) = &mut self.captured {
                c.extend_from_slice(data);
                return n;
            }
            let mut out = std::io::stdout().lock();
            return out.write_all(data).and_then(|_| out.flush()).map_or_else(errno, |_| n);
        }
        if fd == 2 && self.std_open(2) {
            return std::io::stderr().write_all(data).map_or_else(errno, |_| n);
        }
        match self.files.get_mut(&fd) {
            Some(f) => f.write(data).map_or_else(errno, |w| w as i64),
            None => -EBADF,
        }
    }

    fn open(&mut self, path: &[u8], flags: u64, mode: u64) -> i64 {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::OpenOptionsExt;
        let mut o = std::fs::OpenOptions::new();
        match flags & O_ACCMODE {
            0 => o.read(true),
            1 => o.write(true),
            2 => o.read(true).write(true),
            _ => return -EINVAL,
        };
        // O_CREAT/O_TRUNC/O_APPEND çekirdeğe olduğu gibi geçer (VM bayrakları önceden denetledi).
        o.custom_flags((flags & (O_CREAT | O_TRUNC | O_APPEND)) as i32).mode(mode as u32);
        match o.open(std::ffi::OsStr::from_bytes(path)) {
            Ok(f) => {
                let fd = (3..).find(|n| !self.files.contains_key(n)).expect("boş fd var");
                self.files.insert(fd, f);
                fd as i64
            }
            Err(e) => errno(e),
        }
    }

    fn close(&mut self, fd: u64) -> i64 {
        if self.files.remove(&fd).is_some() {
            return 0;
        }
        if self.std_open(fd) {
            self.closed_std[fd as usize] = true;
            return 0;
        }
        -EBADF
    }

    fn lseek(&mut self, fd: u64, off: i64, whence: u64) -> i64 {
        let Some(f) = self.files.get_mut(&fd) else {
            return if self.std_open(fd) { -ESPIPE } else { -EBADF };
        };
        let to = match whence {
            0 if off >= 0 => SeekFrom::Start(off as u64),
            1 => SeekFrom::Current(off),
            2 => SeekFrom::End(off),
            _ => return -EINVAL,
        };
        f.seek(to).map_or_else(errno, |p| p as i64)
    }

    fn clock_gettime(&mut self, clock: u64) -> Option<(u64, u64)> {
        let d = match clock {
            // CLOCK_REALTIME
            0 => SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default(),
            // CLOCK_MONOTONIC: başlangıcı keyfi; yalnız artması gerekir.
            1 => self.start.elapsed(),
            _ => return None,
        };
        Some((d.as_secs(), d.subsec_nanos() as u64))
    }

    fn getrandom(&mut self, buf: &mut [u8]) -> i64 {
        match File::open("/dev/urandom").and_then(|mut f| f.read_exact(buf)) {
            Ok(()) => buf.len() as i64,
            Err(e) => errno(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erkin_core::config::Config;
    use erkin_core::lower::lower;
    use erkin_syntax::parser::parse;
    use std::collections::HashMap;

    /// Bellekte G/Ç: stdin, stdout/stderr ve adla bulunan dosyalar.
    #[derive(Default)]
    struct SahteIo {
        stdin: Vec<u8>,
        stdin_pos: usize,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        files: HashMap<Vec<u8>, Vec<u8>>,
        /// fd → (yol, konum)
        open: HashMap<u64, (Vec<u8>, usize)>,
        opened_flags: Vec<u64>,
    }

    impl ProgramIo for SahteIo {
        fn read(&mut self, fd: u64, buf: &mut [u8]) -> i64 {
            if fd == 0 {
                let n = buf.len().min(self.stdin.len() - self.stdin_pos);
                buf[..n].copy_from_slice(&self.stdin[self.stdin_pos..self.stdin_pos + n]);
                self.stdin_pos += n;
                return n as i64;
            }
            let Some((path, pos)) = self.open.get_mut(&fd) else { return -9 };
            let data = &self.files[path];
            let n = buf.len().min(data.len().saturating_sub(*pos));
            buf[..n].copy_from_slice(&data[*pos..*pos + n]);
            *pos += n;
            n as i64
        }
        fn write(&mut self, fd: u64, data: &[u8]) -> i64 {
            match fd {
                1 => self.stdout.extend_from_slice(data),
                2 => self.stderr.extend_from_slice(data),
                _ => {
                    let Some((path, pos)) = self.open.get_mut(&fd) else { return -9 };
                    let f = self.files.get_mut(path).unwrap();
                    if f.len() < *pos + data.len() {
                        f.resize(*pos + data.len(), 0);
                    }
                    f[*pos..*pos + data.len()].copy_from_slice(data);
                    *pos += data.len();
                }
            }
            data.len() as i64
        }
        fn open(&mut self, path: &[u8], flags: u64, _mode: u64) -> i64 {
            self.opened_flags.push(flags);
            if !self.files.contains_key(path) {
                if flags & 0x40 == 0 {
                    return -2;
                }
                self.files.insert(path.to_vec(), Vec::new());
            }
            let fd = (3..).find(|f| !self.open.contains_key(f)).unwrap();
            self.open.insert(fd, (path.to_vec(), 0));
            fd as i64
        }
        fn close(&mut self, fd: u64) -> i64 {
            if self.open.remove(&fd).is_some() { 0 } else { -9 }
        }
        fn lseek(&mut self, fd: u64, off: i64, whence: u64) -> i64 {
            let Some((path, pos)) = self.open.get_mut(&fd) else { return -9 };
            let base = match whence {
                0 => 0,
                1 => *pos as i64,
                2 => self.files[path].len() as i64,
                _ => return -22,
            };
            *pos = (base + off) as usize;
            *pos as i64
        }
        fn clock_gettime(&mut self, clock: u64) -> Option<(u64, u64)> {
            match clock {
                0 => Some((1_700_000_000, 250)),
                1 => Some((42, 7)),
                _ => None,
            }
        }
        fn getrandom(&mut self, buf: &mut [u8]) -> i64 {
            for (i, b) in buf.iter_mut().enumerate() {
                *b = 0xA0 + i as u8;
            }
            buf.len() as i64
        }
    }

    fn modul(src: &str) -> Module {
        lower(&parse(src).unwrap(), &Config::default()).unwrap()
    }

    fn kos_io(src: &str, args: &[&str], io: &mut SahteIo) -> Result<i32, Diagnostic> {
        let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
        run_program(&modul(src), &args, io)
    }

    fn kos(src: &str) -> Result<i32, Diagnostic> {
        kos_io(src, &["p"], &mut SahteIo::default())
    }

    fn hata(src: &str) -> Diagnostic {
        kos(src).expect_err("teşhis bekleniyordu")
    }

    #[test]
    fn vm_merhaba_stdout() {
        let mut io = SahteIo::default();
        let r = kos_io("fn main() {\n    syscall(1, 1, \"merhaba\\n\", 8)\n    return 0\n}\n", &["p"], &mut io);
        assert_eq!(r, Ok(0), "çıkış 0 olmalı");
        assert_eq!(io.stdout, b"merhaba\n", "stdout `merhaba\\n` olmalı");
        assert!(io.stderr.is_empty(), "stderr boş kalmalı");
    }

    #[test]
    fn vm_cikis_kodu_ve_exit() {
        assert_eq!(kos("fn main() { return 7 }"), Ok(7), "main'in dönüşü çıkış kodudur");
        let mut io = SahteIo::default();
        let r = kos_io("fn main() {\n    syscall(60, 3)\n    syscall(1, 1, \"x\", 1)\n    return 9\n}\n", &["p"], &mut io);
        assert_eq!(r, Ok(3), "exit(3) programı bitirir");
        assert!(io.stdout.is_empty(), "exit'ten sonra hiçbir şey koşmamalı");
        assert_eq!(kos("fn main() { syscall(231, 5)\n return 1 }"), Ok(5), "exit_group da bitirir");
        assert_eq!(kos("fn main() { return 300 }"), Ok(44), "çıkış kodu düşük 8 bit: 300 & 0xff = 44");
        assert_eq!(kos("fn main() { syscall(60, 256 + 2)\n return 0 }"), Ok(2), "exit kodu da düşük 8 bit");
        assert_eq!(kos("fn main() { return 0 - 1 }"), Ok(255), "-1 → 255");
    }

    #[test]
    fn vm_argv() {
        let src = "fn main() {\n    if argc() != 2 {\n        return 1\n    }\n    if load8(argv(0)) != 112 {\n        return 2\n    }\n    if load8(argv(1) + 3) != 0 {\n        return 3\n    }\n    if argv(2) != 0 {\n        return 4\n    }\n    return load8(argv(1) + 2)\n}\n";
        assert_eq!(kos_io(src, &["p", "abc"], &mut SahteIo::default()), Ok(99), "argv(1)[2] = 'c' = 99; dizeler NUL'lu; argv(argc) = 0");
        assert_eq!(kos_io("fn main() { return argc() }", &["p", "a", "b"], &mut SahteIo::default()), Ok(3), "argc program adını sayar");
        let e = kos_io("fn main() {\n    return argv(5)\n}\n", &["p"], &mut SahteIo::default()).unwrap_err();
        assert_eq!(e.code, "E0067", "argv dizisinin dışı geçersiz okuma: {}", e.message);
    }

    #[test]
    fn vm_ilk_degerli_static() {
        let src = "static t[4] = [5, 6, 7, 8]\nstatic z[16]\nfn main() {\n    if load64(z + 8) != 0 {\n        return 1\n    }\n    store8(z, 9)\n    return load8(t + 3) + load8(z)\n}\n";
        assert_eq!(kos(src), Ok(17), "ilk değer kopyalı (8), ilk değersiz static sıfır ve yazılabilir (9)");
    }

    #[test]
    fn vm_aritmetik_makine_koduyla_ayni() {
        // Beklenenler spec'teki anlamlardan: işaretsiz karşılaştırma, kaydırma 64'e göre maskeli,
        // `sar` işaretli, `sdiv` sıfıra doğru keser, `load` sıfırla genişletir, `&&`/`||` kısa devre.
        let durumlar = [
            ("fn main() { return 0 - 1 > 5 }", 1),
            ("fn main() { return slt(0 - 1, 5) }", 1),
            ("fn main() { return 1 << 65 }", 2),
            ("fn main() { return sar(0 - 16, 2) + 10 }", 6),
            ("fn main() { return sdiv(0 - 7, 2) + 10 }", 7),
            ("fn main() { return srem(0 - 7, 2) + 10 }", 9),
            ("fn main() { return urem(17, 5) }", 2),
            ("fn main() {\n    let b[8]\n    store64(b, 0 - 1)\n    return load16(b) == 65535\n}", 1),
            ("fn main() { return 0 && udiv(1, 0) }", 0),
            ("fn main() { return 3 || udiv(1, 0) }", 1),
            ("fn main() { return -(5) + 8 }", 3),
            ("fn main() { return ~0 == 0 - 1 }", 1),
        ];
        for (src, beklenen) in durumlar {
            assert_eq!(kos(src), Ok(beklenen), "{src}");
        }
    }

    #[test]
    fn vm_cagri_ve_yereller() {
        let src = "fn topla(a, b, c) {\n    let t = a * 100 + b * 10 + c\n    return t\n}\nfn artir(p) {\n    store64(p, load64(p) + 1)\n    return 0\n}\nfn main() {\n    let x = 4\n    artir(&x)\n    if topla(1, 2, 3) != 123 {\n        return 1\n    }\n    return x\n}\n";
        assert_eq!(kos(src), Ok(5), "parametre sırası ve yerel adresi doğru olmalı");
    }

    #[test]
    fn vm_sinir_disi_okuma_e0067() {
        let src = "fn oku() {\n    let x = 1\n    return load64(16 + 72057594037927936)\n}\nfn main() {\n    return oku()\n}\n";
        let e = hata(src);
        assert_eq!(e.code, "E0067", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(3), "konum hatalı `load64` satırı olmalı");
        assert!(e.message.contains("8 bayt okuma"), "genişlik ve yön mesajda: {}", e.message);
        assert!(e.message.contains("0x100000000000010"), "adres mesajda: {}", e.message);
        assert!(e.message.contains("(`oku` fonksiyonunda)"), "fonksiyon adı mesajda: {}", e.message);
        for src in ["fn main() { return load8(0) }", "fn main() { return load8(15) }"] {
            assert_eq!(hata(src).code, "E0067", "0 ve GUARD altı her zaman geçersiz: {src}");
        }
    }

    #[test]
    fn vm_dize_yazma_e0067() {
        // Dizeler rodata'dadır (makine kodunda `R`); yazma geçersiz.
        let e = hata("fn main() {\n    let s = \"abc\"\n    store8(s, 65)\n    return 0\n}\n");
        assert_eq!(e.code, "E0067", "{}", e.message);
        assert!(e.message.contains("1 bayt yazma"), "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(3), "store satırı");
        assert_eq!(kos("fn main() {\n    let s = \"abc\"\n    return load8(s + 3)\n}\n"), Ok(0), "dize sonundaki NUL okunur");
    }

    #[test]
    fn vm_donen_cerceve_gecersiz() {
        let src = "fn adres() {\n    let x = 5\n    return &x\n}\nfn main() {\n    let p = adres()\n    return load64(p)\n}\n";
        let e = hata(src);
        assert_eq!(e.code, "E0067", "dönen çerçeveden okuma: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(7), "okuma satırı");
        assert!(e.message.contains("`main`"), "{}", e.message);
    }

    #[test]
    fn vm_sifira_bolme_e0068() {
        let e = hata("fn bol(a) {\n    let z = 0\n    return udiv(a, z)\n}\nfn main() { return bol(1) }\n");
        assert_eq!(e.code, "E0068", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(3), "bölme satırı");
        assert!(e.message.contains("`bol`"), "{}", e.message);
        let e = hata("fn main() {\n    return sdiv(1 << 63, 0 - 1)\n}\n");
        assert_eq!(e.code, "E0068", "sdiv(MIN, -1) taşması: {}", e.message);
        assert_eq!(hata("fn main() { return srem(5, 0) }").code, "E0068", "kalan da sıfıra bölmedir");
    }

    #[test]
    fn vm_yigin_tasti_e0069() {
        let e = hata("fn f(n) {\n    return f(n + 1)\n}\nfn main() {\n    return f(0)\n}\n");
        assert_eq!(e.code, "E0069", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2), "taşan çağrının satırı");
        assert!(e.message.contains("`f` fonksiyonunda"), "{}", e.message);
        // Derin ama sınırlı özyineleme (10000 çerçeve ≈ 320 KiB) taşmaz.
        let src = "fn f(n) {\n    if n == 0 {\n        return 0\n    }\n    return f(n - 1) + 1\n}\nfn main() {\n    return f(10000) == 10000\n}\n";
        assert_eq!(kos(src), Ok(1), "8 MiB altında özyineleme serbest");
    }

    #[test]
    fn vm_buyuk_yerel_tampon_e0069() {
        // 9 MiB'lık tek tampon çerçeveyi 8 MiB'ın üstüne çıkarır.
        let e = hata("fn buyuk() {\n    let b[9437184]\n    return 0\n}\nfn main() {\n    return buyuk()\n}\n");
        assert_eq!(e.code, "E0069", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(6), "çağrı satırı");
        assert!(e.message.contains("`buyuk`") && e.message.contains("`main` fonksiyonunda"), "{}", e.message);
    }

    #[test]
    fn vm_raw_e0065_yuklemede() {
        let mut io = SahteIo::default();
        let src = "fn kullanilmaz() {\n    raw [0x90] clobbers []\n    return 0\n}\nfn main() {\n    syscall(1, 1, \"x\", 1)\n    return 0\n}\n";
        let e = kos_io(src, &["p"], &mut io).unwrap_err();
        assert_eq!(e.code, "E0065", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2), "konum `raw` deyimi");
        assert!(e.message.contains("`kullanilmaz`"), "{}", e.message);
        assert!(io.stdout.is_empty(), "E0065 yüklemede: program hiç koşmamalı");
    }

    #[test]
    fn vm_bilinmeyen_syscall_e0066() {
        let e = hata("fn main() {\n    return syscall(39)\n}\n");
        assert_eq!(e.code, "E0066", "{}", e.message);
        assert!(e.message.contains("39") && e.message.contains("getpid"), "numara ve ad mesajda: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2), "çağrı satırı");
    }

    #[test]
    fn vm_open_read_close() {
        let mut io = SahteIo::default();
        io.files.insert(b"veri.txt".to_vec(), b"abcdef".to_vec());
        let src = "fn main() {\n    let fd = syscall(2, \"veri.txt\", 0, 0)\n    if fd != 3 {\n        return 100\n    }\n    let b[8]\n    let n = syscall(0, fd, b, 8)\n    syscall(1, 1, b, n)\n    if syscall(3, fd) != 0 {\n        return 101\n    }\n    if syscall(0, fd, b, 8) != 0 - 9 {\n        return 102\n    }\n    return n\n}\n";
        assert_eq!(kos_io(src, &["p"], &mut io), Ok(6), "6 bayt okunmalı");
        assert_eq!(io.stdout, b"abcdef", "dosya içeriği stdout'a");
        assert_eq!(io.opened_flags, vec![0], "bayraklar G/Ç'ye olduğu gibi geçer");

        // Yazma, lseek ve O_CREAT|O_WRONLY|O_TRUNC.
        let mut io = SahteIo::default();
        let src = "fn main() {\n    let fd = syscall(2, \"cikti\", 577, 420)\n    syscall(1, fd, \"merhaba\", 7)\n    syscall(8, fd, 0, 0)\n    syscall(1, fd, \"M\", 1)\n    return syscall(8, fd, 0, 2)\n}\n";
        assert_eq!(kos_io(src, &["p"], &mut io), Ok(7), "lseek(SEEK_END) dosya boyunu verir");
        assert_eq!(io.files[&b"cikti".to_vec()], b"Merhaba", "yazılan ve üstüne yazılan baytlar");
        assert_eq!(io.opened_flags, vec![577], "0x241 = O_WRONLY|O_CREAT|O_TRUNC");
        assert_eq!(kos("fn main() { return syscall(2, \"yok\", 0, 0) == 0 - 2 }"), Ok(1), "-ENOENT programa döner");
    }

    #[test]
    fn vm_stdin_okuma() {
        let mut io = SahteIo { stdin: b"xyz".to_vec(), ..SahteIo::default() };
        let src = "fn main() {\n    let b[16]\n    let n = syscall(0, 0, b, 16)\n    syscall(1, 1, b, n)\n    return n + syscall(0, 0, b, 16)\n}\n";
        assert_eq!(kos_io(src, &["p"], &mut io), Ok(3), "3 bayt, sonra dosya sonu (0)");
        assert_eq!(io.stdout, b"xyz");
    }

    #[test]
    fn vm_okuma_tampon_tasmasi_e0067() {
        // 8 baytlık static'e 20 baytlık girdi: gerçekten aktarılan bayt bölgeyi aşar.
        let mut io = SahteIo { stdin: vec![b'a'; 20], ..SahteIo::default() };
        let e = kos_io("static b[8]\nfn main() {\n    return syscall(0, 0, b, 100)\n}\n", &["p"], &mut io).unwrap_err();
        assert_eq!(e.code, "E0067", "{}", e.message);
        assert!(e.message.contains("yazma"), "{}", e.message);
        // Girdi tampona sığıyorsa istenen sayı büyük olsa da sorun yok (Linux gibi).
        let mut io = SahteIo { stdin: b"abc".to_vec(), ..SahteIo::default() };
        assert_eq!(kos_io("static b[8]\nfn main() {\n    return syscall(0, 0, b, 100)\n}\n", &["p"], &mut io), Ok(3));
        let e = hata("fn main() {\n    return syscall(1, 1, 16 + 72057594037927936, 4)\n}\n");
        assert_eq!(e.code, "E0067", "write'ın tamponu da denetlenir: {}", e.message);
    }

    #[test]
    fn vm_open_bilinmeyen_bayrak_e0066() {
        let e = hata("fn main() {\n    return syscall(2, \"x\", 65536, 0)\n}\n");
        assert_eq!(e.code, "E0066", "{}", e.message);
        assert!(e.message.contains("0x10000"), "bayrak mesajda: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2));
    }

    #[test]
    fn vm_mmap_anonim() {
        let ok = "fn main() {\n    let p = syscall(9, 0, 4096, 3, 34, 0 - 1, 0)\n    if load64(p + 4088) != 0 {\n        return 1\n    }\n    store64(p + 4088, 77)\n    let q = syscall(9, 0, 10, 3, 34, 0 - 1, 0)\n    store8(q + 4095, 1)\n    return load64(p + 4088)\n}\n";
        assert_eq!(kos(ok), Ok(77), "sıfırlı bölge yazılıp okunur; uzunluk sayfaya yuvarlanır");
        let src = "fn main() {\n    let p = syscall(9, 0, 4096, 3, 34, 0 - 1, 0)\n    store64(p, 1)\n    if syscall(11, p, 4096) != 0 {\n        return 1\n    }\n    return load8(p)\n}\n";
        let e = hata(src);
        assert_eq!(e.code, "E0067", "munmap sonrası erişim: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(7));
        let e = hata("fn main() {\n    let p = syscall(9, 0, 4096, 3, 34, 0 - 1, 0)\n    return load8(p + 4096)\n}\n");
        assert_eq!(e.code, "E0067", "bölge sonundan sonrası geçersiz: {}", e.message);
        let e = hata("fn main() {\n    return syscall(9, 0, 4096, 3, 33, 3, 0)\n}\n");
        assert_eq!(e.code, "E0066", "dosya eşlemesi taklit edilmez: {}", e.message);
        assert!(e.message.contains("mmap"), "{}", e.message);
        assert_eq!(kos("fn main() { return syscall(9, 0, 0, 3, 34, 0 - 1, 0) == 0 - 22 }"), Ok(1), "uzunluk 0 → -EINVAL");
    }

    #[test]
    fn vm_saat_ve_rastgelelik() {
        let src = "fn main() {\n    let b[16]\n    if syscall(228, 0, b) != 0 {\n        return 1\n    }\n    if load64(b) != 1700000000 {\n        return 2\n    }\n    if load64(b + 8) != 250 {\n        return 3\n    }\n    if syscall(228, 99, b) != 0 - 22 {\n        return 4\n    }\n    if syscall(318, b, 4, 0) != 4 {\n        return 5\n    }\n    return load8(b + 3)\n}\n";
        assert_eq!(kos(src), Ok(0xA3), "saat 16 bayt yazar, bilinmeyen saat -EINVAL, getrandom tamponu doldurur");
    }

    #[test]
    fn vm_ic_onek_gizli() {
        let mut m = modul("fn topla() {\n    return udiv(1, 0)\n}\nfn main() {\n    return topla()\n}\n");
        m.functions[0].name = "$a$topla".to_string();
        let e = run_program(&m, &[b"p".to_vec()], &mut SahteIo::default()).unwrap_err();
        assert!(e.message.contains("(`topla` fonksiyonunda)"), "iç önek gizlenmeli: {}", e.message);
        assert!(!e.message.contains("$a$"), "iç önek görünmemeli: {}", e.message);
    }

    #[test]
    fn vm_cok_dosyali_konum_dosyayi_tasir() {
        // Konumun dosya indeksi teşhise olduğu gibi geçer (uncle yolu ondan bulur).
        let mut m = modul("fn main() {\n    return load8(0)\n}\n");
        for s in &mut m.functions[0].spans {
            s.file = 2;
        }
        let e = run_program(&m, &[b"p".to_vec()], &mut SahteIo::default()).unwrap_err();
        assert_eq!(e.span.map(|s| (s.file, s.line)), Some((2, 2)), "dosya ve satır korunmalı");
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        // Sayaç, aynı etiketi seçen iki testin dizinlerini ayırır.
        static SAYAC: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = SAYAC.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("erkin-meta-run-{}-{}-{}", std::process::id(), n, tag));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn gercek_io_dosya_stdin_ve_yakalama() {
        let d = temp_dir("gercek");
        let yol = d.join("not.txt");
        std::fs::write(&yol, b"eski icerik").unwrap();
        let yol_s = yol.to_str().unwrap().to_string();
        // O_WRONLY|O_CREAT|O_TRUNC ile yaz, O_RDONLY ile geri oku, stdout'a bas; sonra stdin'i yankıla.
        let src = format!(
            "fn main() {{\n    let fd = syscall(2, \"{yol_s}\", 577, 420)\n    syscall(1, fd, \"abc\", 3)\n    syscall(3, fd)\n    let b[16]\n    fd = syscall(2, \"{yol_s}\", 0, 0)\n    let n = syscall(0, fd, b, 16)\n    syscall(1, 1, b, n)\n    syscall(3, fd)\n    n = syscall(0, 0, b, 16)\n    syscall(1, 1, b, n)\n    let t[16]\n    if syscall(228, 0, t) != 0 {{\n        return 9\n    }}\n    if load64(t) < 1700000000 {{\n        return 8\n    }}\n    return syscall(318, t, 16, 0)\n}}\n"
        );
        let mut io = RealIo::new(Some(b"girdi".to_vec()), true);
        assert_eq!(run_program(&modul(&src), &[b"p".to_vec()], &mut io), Ok(16), "getrandom 16 bayt doldurmalı");
        assert_eq!(io.take_stdout(), b"abcgirdi", "dosyadan okunan + stdin yakalanmalı");
        assert_eq!(std::fs::read(&yol).unwrap(), b"abc", "O_TRUNC eski içeriği silmeli");
        assert!(io.take_stdout().is_empty(), "alınan stdout boşalmalı");
        let mut io = RealIo::new(Some(Vec::new()), true);
        let r = run_program(&modul("fn main() { return syscall(2, \"/yok/yok\", 0, 0) == 0 - 2 }"), &[b"p".to_vec()], &mut io);
        assert_eq!(r, Ok(1), "olmayan dosya -ENOENT");
        let _ = std::fs::remove_dir_all(&d);
    }
}
