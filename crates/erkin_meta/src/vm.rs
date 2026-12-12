//! Meta-VM: çekirdek IR'ı yorumlar.
//!
//! Aritmetik, kaydırma, bölme ve bellek genişliği anlamları x86-64 kod
//! üreticisiyle aynıdır (işaretsiz; kaydırma 64'e göre maskelenir; `Sdiv`/`Srem`
//! sıfıra doğru keser; `Load` sıfırla genişletir). Fark: x86'da donanım istisnası
//! olan durumlar (sıfıra bölme, `MIN / -1`) burada E0045 teşhisi olur.
//!
//! Bellek tek bir doğrusal bayt dizisidir: `[koruma | dizeler | static'ler |
//! çağrı çerçeveleri]`. Yereller ve parametreler bellekte durur, bu yüzden
//! `AddrLocal`/`AddrParam` çalışır. Çerçeve düzeni kod üreticiyle aynıdır:
//! yerel `j` → `fp - 8(j+1)`, parametre `i` → `fp + 16 + 8(n-1-i)`.

use erkin_core::ir::{BinOp, FuncId, Function, Inst, MetaFn, Module, Width};
use erkin_syntax::diag::{self, Diagnostic};

/// Tek bir kanca çağrısı başına izin verilen IR komutu sayısı.
pub const STEP_LIMIT: u64 = 10_000_000;
/// `program` kancası bütün programı dolaştığı için çağrı başına daha geniş sınır (tasarım §5).
pub const PROGRAM_STEP_LIMIT: u64 = 200_000_000;
/// İç içe çağrı derinliği sınırı; sonsuz özyineleme Rust yığınını değil, bunu aşar.
const DEPTH_LIMIT: usize = 100_000;
/// Bu adresin altı geçersizdir (0 = boş tutamaç / boş gösterici).
pub(crate) const GUARD: u64 = 16;

/// Kontratın doğrusal belleği.
pub struct Memory {
    contract: String,
    data: Vec<u8>,
}

pub(crate) fn width_bytes(w: Width) -> u64 {
    match w {
        Width::W8 => 1,
        Width::W16 => 2,
        Width::W32 => 4,
        Width::W64 => 8,
    }
}

impl Memory {
    /// `[addr, addr+len)` aralığını doğrular, başlangıç ofsetini verir.
    fn check(&self, addr: u64, len: u64) -> Result<usize, Diagnostic> {
        match addr.checked_add(len) {
            Some(end) if addr >= GUARD && end <= self.data.len() as u64 => Ok(addr as usize),
            _ => Err(diag::contract_bad_address(&self.contract, addr)),
        }
    }

    fn load(&self, addr: u64, w: Width) -> Result<u64, Diagnostic> {
        let n = width_bytes(w);
        let at = self.check(addr, n)?;
        let mut buf = [0u8; 8];
        buf[..n as usize].copy_from_slice(&self.data[at..at + n as usize]);
        Ok(u64::from_le_bytes(buf))
    }

    fn store(&mut self, addr: u64, w: Width, v: u64) -> Result<(), Diagnostic> {
        let n = width_bytes(w);
        let at = self.check(addr, n)?;
        self.data[at..at + n as usize].copy_from_slice(&v.to_le_bytes()[..n as usize]);
        Ok(())
    }

    /// `bytes`'ı `addr`'den başlayarak yazar (aralık önce bütünüyle doğrulanır).
    pub fn write_bytes(&mut self, addr: u64, bytes: &[u8]) -> Result<(), Diagnostic> {
        let at = self.check(addr, bytes.len() as u64)?;
        self.data[at..at + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }

    /// `addr`'deki NUL ile biten baytları (NUL hariç) okur.
    pub fn read_cstr(&self, addr: u64) -> Result<Vec<u8>, Diagnostic> {
        let at = self.check(addr, 1)?;
        match self.data[at..].iter().position(|&b| b == 0) {
            Some(n) => Ok(self.data[at..at + n].to_vec()),
            None => Err(diag::contract_bad_address(&self.contract, addr)),
        }
    }
}

/// `meta.*` çağrılarını karşılayan taraf (genişletici).
pub trait MetaHost {
    fn call(&mut self, f: MetaFn, args: &[u64], mem: &mut Memory) -> Result<u64, Diagnostic>;
}

struct Frame {
    func: FuncId,
    pc: usize,
    fp: u64,
    /// Çerçeve açılmadan önceki bellek boyu; dönüşte buraya kısaltılır.
    mem_base: usize,
}

pub struct Vm {
    contract: String,
    module: Module,
    /// İşlev başına etiket → `body` indeksi.
    labels: Vec<Vec<Option<usize>>>,
    str_addrs: Vec<u64>,
    static_addrs: Vec<u64>,
    mem: Memory,
    /// Dizeler ve static'lerden sonraki, çağrılar arasında sabit bellek boyu.
    base_len: usize,
}

fn forbidden(i: &Inst) -> Option<&'static str> {
    match i {
        Inst::Syscall { .. } => Some("syscall"),
        Inst::Raw(_) => Some("raw"),
        Inst::Argc => Some("argc"),
        Inst::Argv => Some("argv"),
        _ => None,
    }
}

/// İkili işlemin donanım istisnası olan durumları; her kip kendi teşhisine çevirir.
pub(crate) enum ArithError {
    /// Sıfıra bölme ya da kalan.
    DivZero,
    /// `i64::MIN / -1` (ya da kalanı): x86 `idiv` #DE verir.
    SignedOverflow,
}

/// İkili işlemin anlamı: kontrat kipi ve program kipi (B0) bu tek tanımı paylaşır,
/// böylece ikisi de x86-64 kod üreticisiyle aynı sonucu verir.
pub(crate) fn arith(op: BinOp, a: u64, b: u64) -> Result<u64, ArithError> {
    let (sa, sb) = (a as i64, b as i64);
    Ok(match op {
        BinOp::Add => a.wrapping_add(b),
        BinOp::Sub => a.wrapping_sub(b),
        BinOp::Mul => a.wrapping_mul(b),
        BinOp::And => a & b,
        BinOp::Or => a | b,
        BinOp::Xor => a ^ b,
        // `wrapping_shl/shr` sayıyı 64'e göre maskeler, tıpkı `shl rax, cl` gibi.
        BinOp::Shl => a.wrapping_shl(b as u32),
        BinOp::Shr => a.wrapping_shr(b as u32),
        BinOp::Sar => sa.wrapping_shr(b as u32) as u64,
        BinOp::Eq => (a == b) as u64,
        BinOp::Ne => (a != b) as u64,
        BinOp::Ult => (a < b) as u64,
        BinOp::Ule => (a <= b) as u64,
        BinOp::Ugt => (a > b) as u64,
        BinOp::Uge => (a >= b) as u64,
        BinOp::Slt => (sa < sb) as u64,
        BinOp::Sle => (sa <= sb) as u64,
        BinOp::Udiv | BinOp::Urem | BinOp::Sdiv | BinOp::Srem if b == 0 => return Err(ArithError::DivZero),
        BinOp::Udiv => a / b,
        BinOp::Urem => a % b,
        // x86 `idiv` MIN / -1'de #DE verir; VM çökmek yerine teşhis üretir.
        BinOp::Sdiv | BinOp::Srem if sa == i64::MIN && sb == -1 => return Err(ArithError::SignedOverflow),
        BinOp::Sdiv => (sa / sb) as u64,
        BinOp::Srem => (sa % sb) as u64,
    })
}

fn eval_bin(op: BinOp, a: u64, b: u64, contract: &str) -> Result<u64, Diagnostic> {
    arith(op, a, b).map_err(|e| match e {
        ArithError::DivZero => diag::contract_div_zero(contract),
        ArithError::SignedOverflow => diag::meta_signed_div_overflow(contract),
    })
}

fn pop(stack: &mut Vec<u64>, contract: &str) -> Result<u64, Diagnostic> {
    stack.pop().ok_or_else(|| diag::meta_stack_empty(contract))
}

fn align8(n: usize) -> usize {
    n.div_ceil(8) * 8
}

impl Vm {
    /// Modülü tarar (`syscall`/`raw`/`argc`/`argv` → E0041) ve belleği kurar.
    pub fn load(module: Module, contract: &str) -> Result<Vm, Diagnostic> {
        for f in &module.functions {
            for i in &f.body {
                if let Some(what) = forbidden(i) {
                    return Err(diag::contract_forbidden_op(contract, &f.name, what));
                }
            }
        }
        let mut data = vec![0u8; GUARD as usize];
        let mut str_addrs = Vec::new();
        for s in &module.strings {
            str_addrs.push(data.len() as u64);
            data.extend_from_slice(s);
            data.push(0);
        }
        data.resize(align8(data.len()), 0);
        let mut static_addrs = Vec::new();
        for st in &module.statics {
            let at = data.len();
            static_addrs.push(at as u64);
            data.resize(at + align8(st.size as usize), 0);
            // İlk değerli static: baytlar başa kopyalanır, kalanı sıfır kalır.
            if let Some(init) = &st.init {
                assert!(init.len() as u64 <= st.size, "ilk değer static boyunu aşıyor (lower bunu önceden yakalamalı)");
                data[at..at + init.len()].copy_from_slice(init);
            }
        }
        let labels = module
            .functions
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
        let base_len = data.len();
        Ok(Vm {
            contract: contract.to_string(),
            module,
            labels,
            str_addrs,
            static_addrs,
            mem: Memory { contract: contract.to_string(), data },
            base_len,
        })
    }

    /// `func`'u `args` ile çağırır (M1 çağrı biçimi: ilk argüman = parametre 0).
    /// Adım sayacı her çağrıda sıfırlanır; sınır `STEP_LIMIT`'tir.
    pub fn call(&mut self, func: FuncId, args: &[u64], host: &mut dyn MetaHost) -> Result<u64, Diagnostic> {
        self.call_limited(func, args, host, STEP_LIMIT)
    }

    /// `call` ile aynı, ama adım sınırı `limit`; aşılırsa E0042.
    pub fn call_limited(&mut self, func: FuncId, args: &[u64], host: &mut dyn MetaHost, limit: u64) -> Result<u64, Diagnostic> {
        let Vm { contract, module, labels, str_addrs, static_addrs, mem, base_len } = self;
        let contract: &str = contract;
        mem.data.truncate(*base_len);
        let mut stack: Vec<u64> = Vec::new();
        let mut frames: Vec<Frame> = Vec::new();
        let funcs: &[Function] = &module.functions;

        // Çerçeve açar: yerel + 16 bayt (kaydedilmiş rbp/dönüş yeri) + parametreler.
        let enter = |mem: &mut Memory, frames: &mut Vec<Frame>, f: FuncId, args: &[u64]| -> Result<(), Diagnostic> {
            let Some(def) = funcs.get(f) else {
                return Err(diag::meta_unknown_function(contract, f));
            };
            if args.len() != def.params as usize {
                return Err(diag::meta_fn_arity(contract, &def.name, def.params as u64, args.len()));
            }
            if frames.len() >= DEPTH_LIMIT {
                return Err(diag::contract_step_limit(contract, limit));
            }
            let mem_base = mem.data.len().div_ceil(16) * 16;
            let (locals, params) = (def.locals as usize, def.params as usize);
            mem.data.resize(mem_base + 8 * locals + 16 + 8 * params, 0);
            let fp = (mem_base + 8 * locals) as u64;
            for (i, v) in args.iter().enumerate() {
                let at = fp as usize + 16 + 8 * (params - 1 - i);
                mem.data[at..at + 8].copy_from_slice(&v.to_le_bytes());
            }
            frames.push(Frame { func: f, pc: 0, fp, mem_base });
            Ok(())
        };

        enter(mem, &mut frames, func, args)?;
        let mut steps: u64 = 0;
        loop {
            let fr = frames.last_mut().expect("çerçeve yığını boş olamaz");
            let def = &funcs[fr.func];
            // Gövde Return ile bitmediyse kod üreticideki güvenlik ağı: 0 döndür.
            let inst = match def.body.get(fr.pc) {
                Some(i) => i,
                None => &Inst::Return,
            };
            let implicit = fr.pc >= def.body.len();
            fr.pc += 1;
            steps += 1;
            if steps > limit {
                return Err(diag::contract_step_limit(contract, limit));
            }
            let local = |j: u32| fr.fp - 8 * (j as u64 + 1);
            let param = |i: u32| fr.fp + 16 + 8 * (def.params as u64 - 1 - i as u64);
            match inst {
                Inst::PushInt(v) => stack.push(*v),
                Inst::PushStr(id) => stack.push(str_addrs[*id]),
                Inst::LoadLocal(j) => stack.push(mem.load(local(*j), Width::W64)?),
                Inst::StoreLocal(j) => {
                    let v = pop(&mut stack, contract)?;
                    mem.store(local(*j), Width::W64, v)?;
                }
                Inst::LoadParam(i) => stack.push(mem.load(param(*i), Width::W64)?),
                Inst::StoreParam(i) => {
                    let v = pop(&mut stack, contract)?;
                    mem.store(param(*i), Width::W64, v)?;
                }
                Inst::AddrLocal(j) => stack.push(local(*j)),
                Inst::AddrParam(i) => stack.push(param(*i)),
                Inst::AddrStatic(s) => stack.push(static_addrs[*s]),
                Inst::Call { func, args } => {
                    let n = *args as usize;
                    if stack.len() < n {
                        return Err(diag::meta_stack_empty(contract));
                    }
                    let at = stack.len() - n;
                    let call_args: Vec<u64> = stack.split_off(at);
                    enter(mem, &mut frames, *func, &call_args)?;
                }
                Inst::Drop => {
                    pop(&mut stack, contract)?;
                }
                Inst::Return => {
                    let v = if implicit { 0 } else { pop(&mut stack, contract)? };
                    let fr = frames.pop().expect("çerçeve var");
                    mem.data.truncate(fr.mem_base);
                    if frames.is_empty() {
                        return Ok(v);
                    }
                    stack.push(v);
                }
                Inst::Bin(op) => {
                    let b = pop(&mut stack, contract)?;
                    let a = pop(&mut stack, contract)?;
                    stack.push(eval_bin(*op, a, b, contract)?);
                }
                Inst::Neg => {
                    let a = pop(&mut stack, contract)?;
                    stack.push(a.wrapping_neg());
                }
                Inst::Not => {
                    let a = pop(&mut stack, contract)?;
                    stack.push(!a);
                }
                Inst::Load(w) => {
                    let a = pop(&mut stack, contract)?;
                    stack.push(mem.load(a, *w)?);
                }
                Inst::Store(w) => {
                    let v = pop(&mut stack, contract)?;
                    let a = pop(&mut stack, contract)?;
                    mem.store(a, *w, v)?;
                }
                Inst::Label(_) => {}
                Inst::Jump(l) | Inst::JumpIfZero(l) => {
                    let take = match inst {
                        Inst::JumpIfZero(_) => pop(&mut stack, contract)? == 0,
                        _ => true,
                    };
                    if take {
                        match labels[frames.last().expect("çerçeve var").func].get(*l as usize).copied().flatten() {
                            Some(idx) => frames.last_mut().expect("çerçeve var").pc = idx,
                            None => {
                                return Err(diag::meta_unknown_ir_label(contract, *l as u64))
                            }
                        }
                    }
                }
                Inst::Meta { func, args } => {
                    if *args != func.arity() {
                        return Err(diag::meta_call_arity(contract, func.name(), func.arity() as u64, *args as u64));
                    }
                    let n = *args as usize;
                    if stack.len() < n {
                        return Err(diag::meta_stack_empty(contract));
                    }
                    let vals = stack.split_off(stack.len() - n);
                    stack.push(host.call(*func, &vals, mem)?);
                }
                Inst::Syscall { .. } | Inst::Raw(_) | Inst::Argc | Inst::Argv => {
                    unreachable!("`Vm::load` bu komutları reddeder")
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erkin_core::ir::{BinOp, Function, Inst, Static, Width};

    /// Çağrıları kaydeden sahte host; her çağrıya `ret` döner.
    #[derive(Default)]
    struct FakeHost {
        calls: Vec<(MetaFn, Vec<u64>)>,
        strs: Vec<Vec<u8>>,
        ret: u64,
        read_arg: Option<usize>,
    }
    impl MetaHost for FakeHost {
        fn call(&mut self, f: MetaFn, args: &[u64], mem: &mut Memory) -> Result<u64, Diagnostic> {
            self.calls.push((f, args.to_vec()));
            if let Some(i) = self.read_arg {
                self.strs.push(mem.read_cstr(args[i])?);
            }
            Ok(self.ret)
        }
    }

    fn func(name: &str, params: u32, locals: u32, labels: u32, body: Vec<Inst>) -> Function {
        Function { name: name.into(), params, locals, labels, spans: vec![erkin_syntax::span::Span::new(0, 0); body.len()], body }
    }

    fn modul(functions: Vec<Function>, strings: Vec<&[u8]>, statics: Vec<u64>) -> Module {
        Module {
            functions,
            strings: strings.into_iter().map(|s| s.to_vec()).collect(),
            statics: statics.into_iter().map(|size| Static { name: "s".into(), size, init: None }).collect(),
            main: 0,
            uses_args: false,
        }
    }

    fn kos(m: Module, f: FuncId, args: &[u64]) -> Result<u64, Diagnostic> {
        let mut vm = Vm::load(m, "deneme")?;
        vm.call(f, args, &mut FakeHost::default())
    }

    fn tek(body: Vec<Inst>, params: u32, locals: u32, labels: u32, args: &[u64]) -> Result<u64, Diagnostic> {
        kos(modul(vec![func("f", params, locals, labels, body)], vec![], vec![]), 0, args)
    }

    fn bin(a: u64, b: u64, op: BinOp) -> u64 {
        tek(vec![Inst::PushInt(a), Inst::PushInt(b), Inst::Bin(op), Inst::Return], 0, 0, 0, &[]).unwrap()
    }

    #[test]
    fn toplama_dondurur() {
        assert_eq!(bin(2, 3, BinOp::Add), 5, "2+3 beş olmalı");
    }

    #[test]
    fn parametre_ve_yerel() {
        let body = vec![
            Inst::LoadParam(0), Inst::LoadParam(1), Inst::Bin(BinOp::Sub), Inst::StoreLocal(0),
            Inst::LoadLocal(0), Inst::Return,
        ];
        assert_eq!(tek(body, 2, 1, 0, &[10, 3]).unwrap(), 7, "f(10,3) yedi olmalı");
    }

    #[test]
    fn isaretsiz_ve_isaretli() {
        assert_eq!(bin(u64::MAX, 1, BinOp::Ult), 0, "işaretsiz: MAX < 1 yanlış");
        assert_eq!(bin(u64::MAX, 1, BinOp::Slt), 1, "işaretli: -1 < 1 doğru");
        assert_eq!(bin(1, 64, BinOp::Shl), 1, "kaydırma 64'e göre maskelenir");
        assert_eq!(bin(1, 65, BinOp::Shl), 2, "kaydırma 65 → 1");
        assert_eq!(bin(u64::MAX, 60, BinOp::Shr), 0xF, "mantıksal sağa kaydırma");
        assert_eq!(bin(u64::MAX, 60, BinOp::Sar), u64::MAX, "aritmetik sağa kaydırma");
        assert_eq!(bin((-17i64) as u64, 5, BinOp::Sdiv), (-3i64) as u64, "Sdiv sıfıra doğru keser");
        assert_eq!(bin((-17i64) as u64, 5, BinOp::Srem), (-2i64) as u64, "Srem işareti bölünenden alır");
        assert_eq!(bin(u64::MAX, 2, BinOp::Udiv), u64::MAX / 2, "Udiv işaretsiz");
        assert_eq!(bin(7, 3, BinOp::Mul), 21, "çarpma");
        assert_eq!(bin(5, 5, BinOp::Eq), 1, "eşitlik");
        assert_eq!(bin(5, 6, BinOp::Ne), 1, "eşitsizlik");
        assert_eq!(bin(5, 5, BinOp::Ule), 1, "Ule");
        assert_eq!(bin(5, 5, BinOp::Sle), 1, "Sle");
        assert_eq!(bin(6, 5, BinOp::Ugt), 1, "Ugt");
        assert_eq!(bin(5, 5, BinOp::Uge), 1, "Uge");
        assert_eq!(bin(0b1100, 0b1010, BinOp::And), 0b1000, "and");
        assert_eq!(bin(0b1100, 0b1010, BinOp::Or), 0b1110, "or");
        assert_eq!(bin(0b1100, 0b1010, BinOp::Xor), 0b0110, "xor");
        assert_eq!(tek(vec![Inst::PushInt(5), Inst::Neg, Inst::Return], 0, 0, 0, &[]).unwrap(), (-5i64) as u64, "neg");
        assert_eq!(tek(vec![Inst::PushInt(0), Inst::Not, Inst::Return], 0, 0, 0, &[]).unwrap(), u64::MAX, "not");
    }

    #[test]
    fn ozyineleme() {
        // fakt(n) = n <= 1 ? 1 : n * fakt(n-1)
        let fakt = func("fakt", 1, 0, 1, vec![
            Inst::LoadParam(0), Inst::PushInt(1), Inst::Bin(BinOp::Ugt), Inst::JumpIfZero(0),
            Inst::LoadParam(0),
            Inst::LoadParam(0), Inst::PushInt(1), Inst::Bin(BinOp::Sub), Inst::Call { func: 0, args: 1 },
            Inst::Bin(BinOp::Mul), Inst::Return,
            Inst::Label(0), Inst::PushInt(1), Inst::Return,
        ]);
        assert_eq!(kos(modul(vec![fakt], vec![], vec![]), 0, &[5]).unwrap(), 120, "5! yüz yirmi");
    }

    #[test]
    fn dongu_etiket() {
        let body = vec![
            Inst::PushInt(0), Inst::StoreLocal(0),
            Inst::Label(0), Inst::LoadLocal(0), Inst::PushInt(10), Inst::Bin(BinOp::Ult), Inst::JumpIfZero(1),
            Inst::LoadLocal(0), Inst::PushInt(1), Inst::Bin(BinOp::Add), Inst::StoreLocal(0), Inst::Jump(0),
            Inst::Label(1), Inst::LoadLocal(0), Inst::Return,
        ];
        assert_eq!(tek(body, 0, 1, 2, &[]).unwrap(), 10, "sayaç ona çıkmalı");
    }

    #[test]
    fn static_ve_adres() {
        // M2 senaryosu: 64 bit yaz, sonra düşük baytı 0xFF ile ez; 8 bit okuma sıfırla genişler.
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(300), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::PushInt(0xFF), Inst::Store(Width::W8),
            Inst::AddrStatic(0), Inst::Load(Width::W8), Inst::Return,
        ];
        let m = modul(vec![func("f", 0, 0, 0, body)], vec![], vec![8]);
        assert_eq!(kos(m, 0, &[]).unwrap(), 255, "W8 yükleme sıfırla genişlemeli");
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(300), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::PushInt(0xFF), Inst::Store(Width::W8),
            Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::Return,
        ];
        let m = modul(vec![func("f", 0, 0, 0, body)], vec![], vec![8]);
        assert_eq!(kos(m, 0, &[]).unwrap(), 300 & !0xFF | 0xFF, "W8 yazma yalnız düşük baytı değiştirmeli");
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(u64::MAX), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::PushInt(0), Inst::Store(Width::W16),
            Inst::AddrStatic(0), Inst::Load(Width::W32), Inst::Return,
        ];
        let m = modul(vec![func("f", 0, 0, 0, body)], vec![], vec![8]);
        assert_eq!(kos(m, 0, &[]).unwrap(), 0xFFFF_0000, "W16 yazma + W32 okuma");
    }

    #[test]
    fn static_baslangicta_sifirli_ve_ayri() {
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(3), Inst::Store(Width::W64),
            Inst::AddrStatic(1), Inst::PushInt(4), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::AddrStatic(1), Inst::Load(Width::W64),
            Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let m = modul(vec![func("f", 0, 0, 0, body)], vec![], vec![8, 16]);
        assert_eq!(kos(m, 0, &[]).unwrap(), 7, "iki static birbirinin üstüne yazmamalı");
    }

    #[test]
    fn ilk_deger_vm() {
        let body = vec![
            Inst::AddrStatic(1), Inst::PushInt(7), Inst::Bin(BinOp::Add), Inst::Load(Width::W8),
            Inst::AddrStatic(1), Inst::PushInt(9), Inst::Bin(BinOp::Add), Inst::Load(Width::W8),
            Inst::Bin(BinOp::Add),
            Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let mut m = modul(vec![func("f", 0, 0, 0, body)], vec![b"x"], vec![8]);
        m.statics.push(Static { name: "t".into(), size: 16, init: Some((1..=8).collect()) });
        // t[7] = 8, t[9] = 0 (eksik bayt), s0 = 0 → 8.
        assert_eq!(kos(m, 0, &[]).unwrap(), 8, "VM ilk değerleri belleğe kopyalamalı, kalanı sıfır");
    }

    #[test]
    fn yerel_adresi_calisir() {
        let body = vec![
            Inst::AddrLocal(0), Inst::PushInt(41), Inst::Store(Width::W64),
            Inst::AddrParam(0), Inst::AddrParam(0), Inst::Load(Width::W64), Inst::PushInt(1), Inst::Bin(BinOp::Add),
            Inst::Store(Width::W64),
            Inst::AddrLocal(0), Inst::Load(Width::W64), Inst::LoadParam(0), Inst::Bin(BinOp::Add), Inst::Return,
        ];
        assert_eq!(tek(body, 1, 1, 0, &[1]).unwrap(), 43, "AddrLocal ve AddrParam bellekte çalışmalı");
    }

    #[test]
    fn dize_hosta_okunur() {
        let body = vec![Inst::PushInt(7), Inst::PushStr(0), Inst::Meta { func: MetaFn::ExpectWord, args: 2 }, Inst::Return];
        let m = modul(vec![func("f", 0, 0, 0, body)], vec![b"in"], vec![]);
        let mut vm = Vm::load(m, "deneme").unwrap();
        let mut host = FakeHost { read_arg: Some(1), ret: 99, ..Default::default() };
        assert_eq!(vm.call(0, &[], &mut host).unwrap(), 99, "Meta sonucu yığına konmalı");
        assert_eq!(host.strs, vec![b"in".to_vec()], "host dizeyi bellekten okuyabilmeli");
    }

    #[test]
    fn meta_arguman_sirasi() {
        let body = vec![
            Inst::PushInt(1), Inst::PushInt(2), Inst::PushInt(3),
            Inst::Meta { func: MetaFn::Binary, args: 3 }, Inst::Return,
        ];
        let m = modul(vec![func("f", 0, 0, 0, body)], vec![], vec![]);
        let mut vm = Vm::load(m, "deneme").unwrap();
        let mut host = FakeHost::default();
        vm.call(0, &[], &mut host).unwrap();
        assert_eq!(host.calls, vec![(MetaFn::Binary, vec![1, 2, 3])], "ilk argüman en derinde olmalı");
    }

    #[test]
    fn vm_mantiksal() {
        use erkin_core::lower::lower_contract;
        use erkin_syntax::parser::{parse_contract, NoForms};
        // `yan` tampondaki sayacı artırır: kısa devre onu çağırmamalı.
        let src = "contract t {
    program(p) { return p }
    fn yan(s) {
        store64(s, load64(s) + 1)
        return 1
    }
    fn topla(x, y, z) { return x + y * 10 + z * 100 }
    fn dene() {
        let t[8]
        let a = 0 && yan(t)
        let b = 1 || yan(t)
        let c = 1 && yan(t)
        let d = 0 || yan(t)
        let e = topla(1, 2 > 1 && 3 > 2, 3)
        let g = (0 || 1) && 1
        let h = 2 && 0 || 7
        return a + b * 2 + c * 4 + d * 8 + g * 16 + h * 32 + load64(t) * 100 + e * 1000
    }
}";
        let ir = lower_contract(&parse_contract(src, &NoForms).unwrap(), None).unwrap();
        let id = ir.module.functions.iter().position(|f| f.name == "dene").expect("dene modülde olmalı");
        let mut vm = Vm::load(ir.module, "t").unwrap();
        let r = vm.call(id, &[], &mut FakeHost::default()).unwrap();
        // a=0, b=c=d=g=h=1 (2+4+8+16+32=62); yan yalnız c ve d'de çağrılır (2 → 200);
        // topla(1, 1, 3) = 311 → 311000.
        assert_eq!(r, 311_262, "kısa devre ve argüman içi mantıksal değerler");
    }

    #[test]
    fn syscall_yuklemede_reddedilir() {
        let gov: Vec<(Inst, &str)> = vec![
            (Inst::Syscall { args: 0 }, "syscall"),
            (Inst::Raw(vec![0x90]), "raw"),
            (Inst::Argc, "argc"),
            (Inst::Argv, "argv"),
        ];
        for (inst, ad) in gov {
            let m = modul(vec![func("yardim", 0, 0, 0, vec![Inst::PushInt(0), inst, Inst::Return])], vec![], vec![]);
            let e = match Vm::load(m, "while") {
                Err(e) => e,
                Ok(_) => panic!("`{ad}` yüklemede reddedilmeliydi"),
            };
            assert_eq!(e.code, "E0041", "`{ad}` için E0041 beklenirdi");
            assert!(e.message.contains("while") && e.message.contains("yardim") && e.message.contains(ad),
                "teşhis kontrat, işlev ve işlem adını taşımalı: {}", e.message);
        }
    }

    #[test]
    fn adim_siniri() {
        let t = std::time::Instant::now();
        let e = tek(vec![Inst::Label(0), Inst::Jump(0)], 0, 0, 1, &[]).unwrap_err();
        assert_eq!(e.code, "E0042", "sonsuz döngü E0042 vermeli");
        assert!(e.message.contains("deneme"), "teşhis kontrat adını taşımalı");
        assert!(t.elapsed().as_secs() < 5, "adım sınırı 5 saniyeden kısa sürmeli: {:?}", t.elapsed());
    }

    #[test]
    fn call_limited_siniri() {
        let t = std::time::Instant::now();
        let m = modul(vec![func("f", 0, 0, 1, vec![Inst::Label(0), Inst::Jump(0)])], vec![], vec![]);
        let mut vm = Vm::load(m, "deneme").unwrap();
        let e = vm.call_limited(0, &[], &mut FakeHost::default(), 1000).unwrap_err();
        assert_eq!(e.code, "E0042", "limit aşılınca E0042 vermeli");
        assert!(e.message.contains("1000") && !e.message.contains(&STEP_LIMIT.to_string()), "teşhis verilen limiti anmalı: {}", e.message);
        assert!(t.elapsed().as_millis() < 500, "1000 adımlık sınır hızlı dolmalı: {:?}", t.elapsed());
        // Sınır içinde kalan çağrı başarılı olur.
        let m = modul(vec![func("f", 0, 0, 0, vec![Inst::PushInt(9), Inst::Return])], vec![], vec![]);
        let mut vm = Vm::load(m, "deneme").unwrap();
        assert_eq!(vm.call_limited(0, &[], &mut FakeHost::default(), 1000).unwrap(), 9, "kısa çağrı sonucu dönmeli");
        assert!(PROGRAM_STEP_LIMIT > STEP_LIMIT, "program kancası sınırı daha geniş olmalı");
        assert_eq!(PROGRAM_STEP_LIMIT, 200_000_000, "program kancası sınırı 200M olmalı");
    }

    #[test]
    fn call_varsayilan_sinir() {
        let e = tek(vec![Inst::Label(0), Inst::Jump(0)], 0, 0, 1, &[]).unwrap_err();
        assert_eq!(e.code, "E0042", "call varsayılan sınırla E0042 vermeli");
        assert!(e.message.contains(&STEP_LIMIT.to_string()), "call STEP_LIMIT'i kullanmalı: {}", e.message);
    }

    #[test]
    fn sinirsiz_ozyineleme_e0042() {
        let t = std::time::Instant::now();
        let f = func("f", 0, 0, 0, vec![Inst::Call { func: 0, args: 0 }, Inst::Return]);
        let e = kos(modul(vec![f], vec![], vec![]), 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0042", "sonsuz özyineleme E0042 vermeli, Rust yığınını taşırmamalı");
        assert!(t.elapsed().as_secs() < 5, "5 saniyeden kısa sürmeli: {:?}", t.elapsed());
    }

    #[test]
    fn adim_sayaci_her_callda_sifirlanir() {
        // ~6,6M adımlık iş iki kez art arda: toplam sınırı aşar ama tek tek aşmaz.
        let body = vec![
            Inst::PushInt(0), Inst::StoreLocal(0),
            Inst::Label(0), Inst::LoadLocal(0), Inst::PushInt(600_000), Inst::Bin(BinOp::Ult), Inst::JumpIfZero(1),
            Inst::LoadLocal(0), Inst::PushInt(1), Inst::Bin(BinOp::Add), Inst::StoreLocal(0), Inst::Jump(0),
            Inst::Label(1), Inst::LoadLocal(0), Inst::Return,
        ];
        let mut vm = Vm::load(modul(vec![func("f", 0, 1, 2, body)], vec![], vec![]), "deneme").unwrap();
        let mut host = FakeHost::default();
        assert_eq!(vm.call(0, &[], &mut host).unwrap(), 600_000, "ilk çağrı tamamlanmalı");
        assert_eq!(vm.call(0, &[], &mut host).unwrap(), 600_000, "ikinci çağrıda sayaç sıfırlanmış olmalı");
    }

    #[test]
    fn sifira_bolme_e0045() {
        for op in [BinOp::Udiv, BinOp::Urem, BinOp::Sdiv, BinOp::Srem] {
            let e = tek(vec![Inst::PushInt(1), Inst::PushInt(0), Inst::Bin(op), Inst::Return], 0, 0, 0, &[]).unwrap_err();
            assert_eq!(e.code, "E0045", "{op:?} sıfıra bölme E0045 vermeli");
            assert!(e.message.contains("deneme"), "teşhis kontrat adını taşımalı");
        }
    }

    #[test]
    fn tasan_isaretli_bolme_e0045() {
        // x86'da idiv MIN/-1'de #DE verir; VM çökmemeli.
        let e = tek(vec![Inst::PushInt(i64::MIN as u64), Inst::PushInt(u64::MAX), Inst::Bin(BinOp::Sdiv), Inst::Return], 0, 0, 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0045", "MIN / -1 E0045 vermeli");
        assert_eq!(e.message, diag::meta_signed_div_overflow("deneme").message, "metin kurucudan gelmeli");
    }

    #[test]
    fn gecersiz_adres_e0045() {
        let e = tek(vec![Inst::PushInt(0), Inst::Load(Width::W64), Inst::Return], 0, 0, 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0045", "load64(0) E0045 vermeli");
        assert!(e.message.contains("geçersiz bellek adresi"), "mesaj: {}", e.message);
        let e = tek(vec![Inst::PushInt(1 << 40), Inst::PushInt(1), Inst::Store(Width::W8), Inst::PushInt(0), Inst::Return], 0, 0, 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0045", "sınır dışı yazma E0045 vermeli");
        let e = tek(vec![Inst::PushInt(u64::MAX - 3), Inst::Load(Width::W64), Inst::Return], 0, 0, 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0045", "adres + genişlik taşması E0045 vermeli (panic yok)");
    }

    #[test]
    fn cstr_sinir_disi_e0045() {
        let body = vec![Inst::PushInt(1 << 40), Inst::Meta { func: MetaFn::Name, args: 1 }, Inst::Return];
        let mut vm = Vm::load(modul(vec![func("f", 0, 0, 0, body)], vec![], vec![]), "deneme").unwrap();
        let mut host = FakeHost { read_arg: Some(0), ..Default::default() };
        assert_eq!(vm.call(0, &[], &mut host).unwrap_err().code, "E0045", "geçersiz dize adresi E0045 vermeli");
    }

    #[test]
    fn host_hatasi_yayilir() {
        struct Hata;
        impl MetaHost for Hata {
            fn call(&mut self, _: MetaFn, _: &[u64], _: &mut Memory) -> Result<u64, Diagnostic> {
                Err(erkin_syntax::diag::contract_error("x", "olmaz", None))
            }
        }
        let body = vec![Inst::Meta { func: MetaFn::Block, args: 0 }, Inst::Return];
        let mut vm = Vm::load(modul(vec![func("f", 0, 0, 0, body)], vec![], vec![]), "x").unwrap();
        assert_eq!(vm.call(0, &[], &mut Hata).unwrap_err().code, "E0045", "host teşhisi aynen dönmeli");
    }

    /// Sayaç döngüsü: `K` tur, tur başına 10 adım; toplam `10 * K + 10` adım
    /// (giriş 2, son sınama 5, çıkış 3). Sonuç `K`.
    fn sayac_dongusu(k: u64) -> Module {
        let body = vec![
            Inst::PushInt(0), Inst::StoreLocal(0),
            Inst::Label(0), Inst::LoadLocal(0), Inst::PushInt(k), Inst::Bin(BinOp::Ult), Inst::JumpIfZero(1),
            Inst::LoadLocal(0), Inst::PushInt(1), Inst::Bin(BinOp::Add), Inst::StoreLocal(0), Inst::Jump(0),
            Inst::Label(1), Inst::LoadLocal(0), Inst::Return,
        ];
        modul(vec![func("f", 0, 1, 2, body)], vec![], vec![])
    }

    #[test]
    fn sayac_dongusu_adim_formulu() {
        // Ölçüm testinin bastığı adım sayısı bu formüle dayanır; sınırla doğrulanır.
        let k = 3;
        let n = 10 * k + 10;
        let mut vm = Vm::load(sayac_dongusu(k), "deneme").unwrap();
        assert_eq!(vm.call_limited(0, &[], &mut FakeHost::default(), n).unwrap(), k, "tam {n} adımda bitmeli");
        let e = vm.call_limited(0, &[], &mut FakeHost::default(), n - 1).unwrap_err();
        assert_eq!(e.code, "E0042", "{} adım yetmemeli", n - 1);
    }

    /// Meta-VM adım hızı ölçümü (M4-2'deki büyük kontrat için taban çizgisi).
    /// Koşturma: `cargo test --release -p erkin_meta olcum_adim_hizi -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn olcum_adim_hizi() {
        let k = 5_000_000;
        let n = 10 * k + 10;
        let mut vm = Vm::load(sayac_dongusu(k), "olcum").unwrap();
        let t = std::time::Instant::now();
        let r = vm.call_limited(0, &[], &mut FakeHost::default(), n).unwrap();
        let sn = t.elapsed().as_secs_f64();
        assert_eq!(r, k, "döngü sonucu tur sayısı olmalı");
        println!("meta-VM: {n} adım, {sn:.3} sn, {:.1} milyon adım/sn", n as f64 / sn / 1e6);
    }

    #[test]
    fn govde_return_olmadan_biterse_sifir() {
        assert_eq!(tek(vec![Inst::PushInt(5), Inst::Drop], 0, 0, 0, &[]).unwrap(), 0, "güvenlik ağı 0 döndürmeli");
    }

    #[test]
    fn metafn_ad_ve_arity() {
        assert_eq!(MetaFn::from_name("if_not_goto"), Some(MetaFn::IfNotGoto), "if_not_goto tanınmalı");
        assert_eq!(MetaFn::IfNotGoto.arity(), 2, "if_not_goto iki argüman alır");
        assert_eq!(MetaFn::from_name("yok"), None, "bilinmeyen ad None olmalı");
        assert_eq!(MetaFn::Binary.arity(), 3, "binary üç argüman alır");
        assert_eq!(MetaFn::NewLabel.arity(), 0, "new_label argümansız");
        for f in MetaFn::ALL {
            assert_eq!(MetaFn::from_name(f.name()), Some(f), "{f:?} adıyla geri bulunmalı");
        }
        assert_eq!(MetaFn::from_name("return"), Some(MetaFn::Return), "anahtar kelime adları da geçerli");
    }
}
