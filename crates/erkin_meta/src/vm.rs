//! Meta-VM: interprets the core IR.
//!
//! The semantics of arithmetic, shifts, division and memory widths are the same as
//! the x86-64 code generator's (unsigned; shifts are masked by 64; `Sdiv`/`Srem`
//! truncate toward zero; `Load` zero-extends). The difference: cases that are a
//! hardware exception on x86 (division by zero, `MIN / -1`) become an E0045 diagnostic here.
//!
//! Memory is a single linear byte array: `[guard | strings | statics |
//! call frames]`. Locals and parameters live in memory, which is why
//! `AddrLocal`/`AddrParam` work. The frame layout is the same as the code generator's:
//! local `j` → `fp - 8(j+1)`, parameter `i` → `fp + 16 + 8(n-1-i)`.

use erkin_core::float;
use erkin_core::ir::{BinOp, FuncId, Function, Inst, MetaFn, Module, Width};
use erkin_syntax::diag::{self, Diagnostic};

/// The number of IR instructions allowed per single hook call.
pub const STEP_LIMIT: u64 = 10_000_000;
/// A wider per-call limit for the `program` hook, since it walks the whole program (design §5).
pub const PROGRAM_STEP_LIMIT: u64 = 200_000_000;
/// Nested call depth limit; infinite recursion hits this, not the Rust stack.
const DEPTH_LIMIT: usize = 100_000;
/// Addresses below this are invalid (0 = null handle / null pointer).
pub(crate) const GUARD: u64 = 16;

/// The contract's linear memory.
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
    /// Checks the range `[addr, addr+len)` and returns its start offset.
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

    /// Writes `bytes` starting at `addr` (the whole range is checked first).
    pub fn write_bytes(&mut self, addr: u64, bytes: &[u8]) -> Result<(), Diagnostic> {
        let at = self.check(addr, bytes.len() as u64)?;
        self.data[at..at + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }

    /// Reads the NUL-terminated bytes at `addr` (without the NUL).
    pub fn read_cstr(&self, addr: u64) -> Result<Vec<u8>, Diagnostic> {
        let at = self.check(addr, 1)?;
        match self.data[at..].iter().position(|&b| b == 0) {
            Some(n) => Ok(self.data[at..at + n].to_vec()),
            None => Err(diag::contract_bad_address(&self.contract, addr)),
        }
    }
}

/// The side that serves `meta.*` calls (the expander).
pub trait MetaHost {
    fn call(&mut self, f: MetaFn, args: &[u64], mem: &mut Memory) -> Result<u64, Diagnostic>;
}

struct Frame {
    func: FuncId,
    pc: usize,
    fp: u64,
    /// The memory size before the frame was opened; truncated back to it on return.
    mem_base: usize,
}

pub struct Vm {
    contract: String,
    module: Module,
    /// Per function: label → `body` index.
    labels: Vec<Vec<Option<usize>>>,
    str_addrs: Vec<u64>,
    static_addrs: Vec<u64>,
    mem: Memory,
    /// The memory size after strings and statics, constant between calls.
    base_len: usize,
}

fn forbidden(i: &Inst) -> Option<&'static str> {
    match i {
        Inst::Syscall { .. } => Some("syscall"),
        Inst::Raw(_) => Some("raw"),
        Inst::Argc => Some("argc"),
        Inst::Argv => Some("argv"),
        Inst::AddrFunc(_) => Some("&function"),
        Inst::CallIndirect { .. } => Some("call"),
        _ => None,
    }
}

/// The cases of a binary operation that are a hardware exception; each mode turns them into its own diagnostic.
pub(crate) enum ArithError {
    /// Division or remainder by zero.
    DivZero,
    /// `i64::MIN / -1` (or its remainder): x86 `idiv` raises #DE.
    SignedOverflow,
}

/// The meaning of a binary operation: contract mode and program mode (B0) share this single
/// definition, so both give the same result as the x86-64 code generator.
pub(crate) fn arith(op: BinOp, a: u64, b: u64) -> Result<u64, ArithError> {
    let (sa, sb) = (a as i64, b as i64);
    Ok(match op {
        BinOp::Add => a.wrapping_add(b),
        BinOp::Sub => a.wrapping_sub(b),
        BinOp::Mul => a.wrapping_mul(b),
        BinOp::And => a & b,
        BinOp::Or => a | b,
        BinOp::Xor => a ^ b,
        // `wrapping_shl/shr` masks the count by 64, just like `shl rax, cl`.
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
        // x86 `idiv` raises #DE on MIN / -1; the VM produces a diagnostic instead of crashing.
        BinOp::Sdiv | BinOp::Srem if sa == i64::MIN && sb == -1 => return Err(ArithError::SignedOverflow),
        BinOp::Sdiv => (sa / sb) as u64,
        BinOp::Srem => (sa % sb) as u64,
        BinOp::Fadd => float::fadd(a, b),
        BinOp::Fsub => float::fsub(a, b),
        BinOp::Fmul => float::fmul(a, b),
        BinOp::Fdiv => float::fdiv(a, b),
        BinOp::Flt => float::flt(a, b),
        BinOp::Fle => float::fle(a, b),
        BinOp::Feq => float::feq(a, b),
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
    /// Scans the module (`syscall`/`raw`/`argc`/`argv` → E0041) and sets up memory.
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
            // A static with an initial value: the bytes are copied to its start, the rest stays zero.
            if let Some(init) = &st.init {
                assert!(init.len() as u64 <= st.size, "the initial value exceeds the static's size (lower must catch this earlier)");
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

    /// Calls `func` with `args` (M1 calling convention: first argument = parameter 0).
    /// The step counter is reset on every call; the limit is `STEP_LIMIT`.
    pub fn call(&mut self, func: FuncId, args: &[u64], host: &mut dyn MetaHost) -> Result<u64, Diagnostic> {
        self.call_limited(func, args, host, STEP_LIMIT)
    }

    /// Same as `call`, but the step limit is `limit`; exceeding it gives E0042.
    pub fn call_limited(&mut self, func: FuncId, args: &[u64], host: &mut dyn MetaHost, limit: u64) -> Result<u64, Diagnostic> {
        let Vm { contract, module, labels, str_addrs, static_addrs, mem, base_len } = self;
        let contract: &str = contract;
        mem.data.truncate(*base_len);
        let mut stack: Vec<u64> = Vec::new();
        let mut frames: Vec<Frame> = Vec::new();
        let funcs: &[Function] = &module.functions;

        // Opens a frame: locals + 16 bytes (saved rbp/return address) + parameters.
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
            let fr = frames.last_mut().expect("the frame stack cannot be empty");
            let def = &funcs[fr.func];
            // If the body did not end with Return, the code generator's safety net: return 0.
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
                    let fr = frames.pop().expect("a frame exists");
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
                Inst::Fsqrt => {
                    let a = pop(&mut stack, contract)?;
                    stack.push(float::fsqrt(a));
                }
                Inst::Itof => {
                    let a = pop(&mut stack, contract)?;
                    stack.push(float::itof(a));
                }
                Inst::Ftoi => {
                    let a = pop(&mut stack, contract)?;
                    stack.push(float::ftoi(a));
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
                        match labels[frames.last().expect("a frame exists").func].get(*l as usize).copied().flatten() {
                            Some(idx) => frames.last_mut().expect("a frame exists").pc = idx,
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
                Inst::Syscall { .. } | Inst::Raw(_) | Inst::Argc | Inst::Argv | Inst::AddrFunc(_) | Inst::CallIndirect { .. } => {
                    unreachable!("`Vm::load` rejects these instructions")
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erkin_core::ir::{BinOp, Function, Inst, Static, Width};

    /// A fake host that records calls; returns `ret` for every call.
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

    fn module_of(functions: Vec<Function>, strings: Vec<&[u8]>, statics: Vec<u64>) -> Module {
        Module {
            functions,
            strings: strings.into_iter().map(|s| s.to_vec()).collect(),
            statics: statics.into_iter().map(|size| Static { name: "s".into(), size, init: None }).collect(),
            main: 0,
            uses_args: false,
        }
    }

    fn run(m: Module, f: FuncId, args: &[u64]) -> Result<u64, Diagnostic> {
        let mut vm = Vm::load(m, "probe")?;
        vm.call(f, args, &mut FakeHost::default())
    }

    fn run_single(body: Vec<Inst>, params: u32, locals: u32, labels: u32, args: &[u64]) -> Result<u64, Diagnostic> {
        run(module_of(vec![func("f", params, locals, labels, body)], vec![], vec![]), 0, args)
    }

    fn bin(a: u64, b: u64, op: BinOp) -> u64 {
        run_single(vec![Inst::PushInt(a), Inst::PushInt(b), Inst::Bin(op), Inst::Return], 0, 0, 0, &[]).unwrap()
    }

    #[test]
    fn add_returns() {
        assert_eq!(bin(2, 3, BinOp::Add), 5, "2+3 must be five");
    }

    #[test]
    fn param_and_local() {
        let body = vec![
            Inst::LoadParam(0), Inst::LoadParam(1), Inst::Bin(BinOp::Sub), Inst::StoreLocal(0),
            Inst::LoadLocal(0), Inst::Return,
        ];
        assert_eq!(run_single(body, 2, 1, 0, &[10, 3]).unwrap(), 7, "f(10,3) must be seven");
    }

    #[test]
    fn unsigned_and_signed() {
        assert_eq!(bin(u64::MAX, 1, BinOp::Ult), 0, "unsigned: MAX < 1 is false");
        assert_eq!(bin(u64::MAX, 1, BinOp::Slt), 1, "signed: -1 < 1 is true");
        assert_eq!(bin(1, 64, BinOp::Shl), 1, "shifts are masked by 64");
        assert_eq!(bin(1, 65, BinOp::Shl), 2, "shift 65 → 1");
        assert_eq!(bin(u64::MAX, 60, BinOp::Shr), 0xF, "logical right shift");
        assert_eq!(bin(u64::MAX, 60, BinOp::Sar), u64::MAX, "arithmetic right shift");
        assert_eq!(bin((-17i64) as u64, 5, BinOp::Sdiv), (-3i64) as u64, "Sdiv truncates toward zero");
        assert_eq!(bin((-17i64) as u64, 5, BinOp::Srem), (-2i64) as u64, "Srem takes the sign of the dividend");
        assert_eq!(bin(u64::MAX, 2, BinOp::Udiv), u64::MAX / 2, "Udiv is unsigned");
        assert_eq!(bin(7, 3, BinOp::Mul), 21, "multiplication");
        assert_eq!(bin(5, 5, BinOp::Eq), 1, "equality");
        assert_eq!(bin(5, 6, BinOp::Ne), 1, "inequality");
        assert_eq!(bin(5, 5, BinOp::Ule), 1, "Ule");
        assert_eq!(bin(5, 5, BinOp::Sle), 1, "Sle");
        assert_eq!(bin(6, 5, BinOp::Ugt), 1, "Ugt");
        assert_eq!(bin(5, 5, BinOp::Uge), 1, "Uge");
        assert_eq!(bin(0b1100, 0b1010, BinOp::And), 0b1000, "and");
        assert_eq!(bin(0b1100, 0b1010, BinOp::Or), 0b1110, "or");
        assert_eq!(bin(0b1100, 0b1010, BinOp::Xor), 0b0110, "xor");
        assert_eq!(run_single(vec![Inst::PushInt(5), Inst::Neg, Inst::Return], 0, 0, 0, &[]).unwrap(), (-5i64) as u64, "neg");
        assert_eq!(run_single(vec![Inst::PushInt(0), Inst::Not, Inst::Return], 0, 0, 0, &[]).unwrap(), u64::MAX, "not");
    }

    #[test]
    fn recursion() {
        // fact(n) = n <= 1 ? 1 : n * fact(n-1)
        let fact = func("fact", 1, 0, 1, vec![
            Inst::LoadParam(0), Inst::PushInt(1), Inst::Bin(BinOp::Ugt), Inst::JumpIfZero(0),
            Inst::LoadParam(0),
            Inst::LoadParam(0), Inst::PushInt(1), Inst::Bin(BinOp::Sub), Inst::Call { func: 0, args: 1 },
            Inst::Bin(BinOp::Mul), Inst::Return,
            Inst::Label(0), Inst::PushInt(1), Inst::Return,
        ]);
        assert_eq!(run(module_of(vec![fact], vec![], vec![]), 0, &[5]).unwrap(), 120, "5! is one hundred twenty");
    }

    #[test]
    fn loop_label() {
        let body = vec![
            Inst::PushInt(0), Inst::StoreLocal(0),
            Inst::Label(0), Inst::LoadLocal(0), Inst::PushInt(10), Inst::Bin(BinOp::Ult), Inst::JumpIfZero(1),
            Inst::LoadLocal(0), Inst::PushInt(1), Inst::Bin(BinOp::Add), Inst::StoreLocal(0), Inst::Jump(0),
            Inst::Label(1), Inst::LoadLocal(0), Inst::Return,
        ];
        assert_eq!(run_single(body, 0, 1, 2, &[]).unwrap(), 10, "the counter must reach ten");
    }

    #[test]
    fn static_and_address() {
        // M2 scenario: write 64 bits, then overwrite the low byte with 0xFF; an 8-bit read zero-extends.
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(300), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::PushInt(0xFF), Inst::Store(Width::W8),
            Inst::AddrStatic(0), Inst::Load(Width::W8), Inst::Return,
        ];
        let m = module_of(vec![func("f", 0, 0, 0, body)], vec![], vec![8]);
        assert_eq!(run(m, 0, &[]).unwrap(), 255, "a W8 load must zero-extend");
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(300), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::PushInt(0xFF), Inst::Store(Width::W8),
            Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::Return,
        ];
        let m = module_of(vec![func("f", 0, 0, 0, body)], vec![], vec![8]);
        assert_eq!(run(m, 0, &[]).unwrap(), 300 & !0xFF | 0xFF, "a W8 store must change only the low byte");
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(u64::MAX), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::PushInt(0), Inst::Store(Width::W16),
            Inst::AddrStatic(0), Inst::Load(Width::W32), Inst::Return,
        ];
        let m = module_of(vec![func("f", 0, 0, 0, body)], vec![], vec![8]);
        assert_eq!(run(m, 0, &[]).unwrap(), 0xFFFF_0000, "W16 write + W32 read");
    }

    #[test]
    fn statics_start_zeroed_and_separate() {
        let body = vec![
            Inst::AddrStatic(0), Inst::PushInt(3), Inst::Store(Width::W64),
            Inst::AddrStatic(1), Inst::PushInt(4), Inst::Store(Width::W64),
            Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::AddrStatic(1), Inst::Load(Width::W64),
            Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let m = module_of(vec![func("f", 0, 0, 0, body)], vec![], vec![8, 16]);
        assert_eq!(run(m, 0, &[]).unwrap(), 7, "two statics must not overwrite each other");
    }

    #[test]
    fn initial_value_vm() {
        let body = vec![
            Inst::AddrStatic(1), Inst::PushInt(7), Inst::Bin(BinOp::Add), Inst::Load(Width::W8),
            Inst::AddrStatic(1), Inst::PushInt(9), Inst::Bin(BinOp::Add), Inst::Load(Width::W8),
            Inst::Bin(BinOp::Add),
            Inst::AddrStatic(0), Inst::Load(Width::W64), Inst::Bin(BinOp::Add), Inst::Return,
        ];
        let mut m = module_of(vec![func("f", 0, 0, 0, body)], vec![b"x"], vec![8]);
        m.statics.push(Static { name: "t".into(), size: 16, init: Some((1..=8).collect()) });
        // t[7] = 8, t[9] = 0 (eksik bayt), s0 = 0 → 8.
        assert_eq!(run(m, 0, &[]).unwrap(), 8, "the VM must copy initial values into memory, the rest zero");
    }

    #[test]
    fn local_address_works() {
        let body = vec![
            Inst::AddrLocal(0), Inst::PushInt(41), Inst::Store(Width::W64),
            Inst::AddrParam(0), Inst::AddrParam(0), Inst::Load(Width::W64), Inst::PushInt(1), Inst::Bin(BinOp::Add),
            Inst::Store(Width::W64),
            Inst::AddrLocal(0), Inst::Load(Width::W64), Inst::LoadParam(0), Inst::Bin(BinOp::Add), Inst::Return,
        ];
        assert_eq!(run_single(body, 1, 1, 0, &[1]).unwrap(), 43, "AddrLocal and AddrParam must work in memory");
    }

    #[test]
    fn string_is_read_by_host() {
        let body = vec![Inst::PushInt(7), Inst::PushStr(0), Inst::Meta { func: MetaFn::ExpectWord, args: 2 }, Inst::Return];
        let m = module_of(vec![func("f", 0, 0, 0, body)], vec![b"in"], vec![]);
        let mut vm = Vm::load(m, "probe").unwrap();
        let mut host = FakeHost { read_arg: Some(1), ret: 99, ..Default::default() };
        assert_eq!(vm.call(0, &[], &mut host).unwrap(), 99, "the Meta result must be pushed on the stack");
        assert_eq!(host.strs, vec![b"in".to_vec()], "the host must be able to read the string from memory");
    }

    #[test]
    fn meta_argument_order() {
        let body = vec![
            Inst::PushInt(1), Inst::PushInt(2), Inst::PushInt(3),
            Inst::Meta { func: MetaFn::Binary, args: 3 }, Inst::Return,
        ];
        let m = module_of(vec![func("f", 0, 0, 0, body)], vec![], vec![]);
        let mut vm = Vm::load(m, "probe").unwrap();
        let mut host = FakeHost::default();
        vm.call(0, &[], &mut host).unwrap();
        assert_eq!(host.calls, vec![(MetaFn::Binary, vec![1, 2, 3])], "the first argument must be deepest");
    }

    #[test]
    fn vm_logical() {
        use erkin_core::lower::lower_contract;
        use erkin_syntax::parser::{parse_contract, NoForms};
        // `side` increments the counter in the buffer: short-circuiting must not call it.
        let src = "contract t {
    program(p) { return p }
    fn side(s) {
        store64(s, load64(s) + 1)
        return 1
    }
    fn sum(x, y, z) { return x + y * 10 + z * 100 }
    fn probe() {
        let t[8]
        let a = 0 && side(t)
        let b = 1 || side(t)
        let c = 1 && side(t)
        let d = 0 || side(t)
        let e = sum(1, 2 > 1 && 3 > 2, 3)
        let g = (0 || 1) && 1
        let h = 2 && 0 || 7
        return a + b * 2 + c * 4 + d * 8 + g * 16 + h * 32 + load64(t) * 100 + e * 1000
    }
}";
        let ir = lower_contract(&parse_contract(src, &NoForms).unwrap(), None).unwrap();
        let id = ir.module.functions.iter().position(|f| f.name == "probe").expect("probe must be in the module");
        let mut vm = Vm::load(ir.module, "t").unwrap();
        let r = vm.call(id, &[], &mut FakeHost::default()).unwrap();
        // a=0, b=c=d=g=h=1 (2+4+8+16+32=62); side is called only for c and d (2 → 200);
        // sum(1, 1, 3) = 311 → 311000.
        assert_eq!(r, 311_262, "short-circuiting and logical values inside arguments");
    }

    #[test]
    fn syscall_rejected_at_load() {
        let cases: Vec<(Inst, &str)> = vec![
            (Inst::Syscall { args: 0 }, "syscall"),
            (Inst::Raw(vec![0x90]), "raw"),
            (Inst::Argc, "argc"),
            (Inst::Argv, "argv"),
        ];
        for (inst, op) in cases {
            let m = module_of(vec![func("helper", 0, 0, 0, vec![Inst::PushInt(0), inst, Inst::Return])], vec![], vec![]);
            let e = match Vm::load(m, "while") {
                Err(e) => e,
                Ok(_) => panic!("`{op}` should have been rejected at load"),
            };
            assert_eq!(e.code, "E0041", "E0041 expected for `{op}`");
            assert!(e.message.contains("while") && e.message.contains("helper") && e.message.contains(op),
                "the diagnostic must carry the contract, function and operation names: {}", e.message);
        }
    }

    #[test]
    fn step_limit() {
        let t = std::time::Instant::now();
        let e = run_single(vec![Inst::Label(0), Inst::Jump(0)], 0, 0, 1, &[]).unwrap_err();
        assert_eq!(e.code, "E0042", "an infinite loop must give E0042");
        assert!(e.message.contains("probe"), "the diagnostic must carry the contract name");
        assert!(t.elapsed().as_secs() < 5, "the step limit must take less than 5 seconds: {:?}", t.elapsed());
    }

    #[test]
    fn call_limited_limit() {
        let t = std::time::Instant::now();
        let m = module_of(vec![func("f", 0, 0, 1, vec![Inst::Label(0), Inst::Jump(0)])], vec![], vec![]);
        let mut vm = Vm::load(m, "probe").unwrap();
        let e = vm.call_limited(0, &[], &mut FakeHost::default(), 1000).unwrap_err();
        assert_eq!(e.code, "E0042", "exceeding the limit must give E0042");
        assert!(e.message.contains("1000") && !e.message.contains(&STEP_LIMIT.to_string()), "the diagnostic must mention the given limit: {}", e.message);
        assert!(t.elapsed().as_millis() < 500, "a 1000-step limit must fill quickly: {:?}", t.elapsed());
        // A call that stays within the limit succeeds.
        let m = module_of(vec![func("f", 0, 0, 0, vec![Inst::PushInt(9), Inst::Return])], vec![], vec![]);
        let mut vm = Vm::load(m, "probe").unwrap();
        assert_eq!(vm.call_limited(0, &[], &mut FakeHost::default(), 1000).unwrap(), 9, "a short call must return its result");
        assert!(PROGRAM_STEP_LIMIT > STEP_LIMIT, "the program hook limit must be wider");
        assert_eq!(PROGRAM_STEP_LIMIT, 200_000_000, "the program hook limit must be 200M");
    }

    #[test]
    fn call_default_limit() {
        let e = run_single(vec![Inst::Label(0), Inst::Jump(0)], 0, 0, 1, &[]).unwrap_err();
        assert_eq!(e.code, "E0042", "call must give E0042 with the default limit");
        assert!(e.message.contains(&STEP_LIMIT.to_string()), "call must use STEP_LIMIT: {}", e.message);
    }

    #[test]
    fn unbounded_recursion_e0042() {
        let t = std::time::Instant::now();
        let f = func("f", 0, 0, 0, vec![Inst::Call { func: 0, args: 0 }, Inst::Return]);
        let e = run(module_of(vec![f], vec![], vec![]), 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0042", "infinite recursion must give E0042, not overflow the Rust stack");
        assert!(t.elapsed().as_secs() < 5, "must take less than 5 seconds: {:?}", t.elapsed());
    }

    #[test]
    fn step_counter_resets_every_call() {
        // ~6.6M steps of work twice in a row: together they exceed the limit, but neither does alone.
        let body = vec![
            Inst::PushInt(0), Inst::StoreLocal(0),
            Inst::Label(0), Inst::LoadLocal(0), Inst::PushInt(600_000), Inst::Bin(BinOp::Ult), Inst::JumpIfZero(1),
            Inst::LoadLocal(0), Inst::PushInt(1), Inst::Bin(BinOp::Add), Inst::StoreLocal(0), Inst::Jump(0),
            Inst::Label(1), Inst::LoadLocal(0), Inst::Return,
        ];
        let mut vm = Vm::load(module_of(vec![func("f", 0, 1, 2, body)], vec![], vec![]), "probe").unwrap();
        let mut host = FakeHost::default();
        assert_eq!(vm.call(0, &[], &mut host).unwrap(), 600_000, "the first call must complete");
        assert_eq!(vm.call(0, &[], &mut host).unwrap(), 600_000, "the counter must have been reset for the second call");
    }

    #[test]
    fn division_by_zero_e0045() {
        for op in [BinOp::Udiv, BinOp::Urem, BinOp::Sdiv, BinOp::Srem] {
            let e = run_single(vec![Inst::PushInt(1), Inst::PushInt(0), Inst::Bin(op), Inst::Return], 0, 0, 0, &[]).unwrap_err();
            assert_eq!(e.code, "E0045", "{op:?} by zero must give E0045");
            assert!(e.message.contains("probe"), "the diagnostic must carry the contract name");
        }
    }

    #[test]
    fn overflowing_signed_division_e0045() {
        // On x86 idiv raises #DE on MIN/-1; the VM must not crash.
        let e = run_single(vec![Inst::PushInt(i64::MIN as u64), Inst::PushInt(u64::MAX), Inst::Bin(BinOp::Sdiv), Inst::Return], 0, 0, 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0045", "MIN / -1 must give E0045");
        assert_eq!(e.message, diag::meta_signed_div_overflow("probe").message, "the text must come from the constructor");
    }

    #[test]
    fn invalid_address_e0045() {
        let e = run_single(vec![Inst::PushInt(0), Inst::Load(Width::W64), Inst::Return], 0, 0, 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0045", "load64(0) must give E0045");
        assert!(e.message.contains("invalid contract memory address"), "message: {}", e.message);
        let e = run_single(vec![Inst::PushInt(1 << 40), Inst::PushInt(1), Inst::Store(Width::W8), Inst::PushInt(0), Inst::Return], 0, 0, 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0045", "an out-of-bounds write must give E0045");
        let e = run_single(vec![Inst::PushInt(u64::MAX - 3), Inst::Load(Width::W64), Inst::Return], 0, 0, 0, &[]).unwrap_err();
        assert_eq!(e.code, "E0045", "address + width overflow must give E0045 (no panic)");
    }

    #[test]
    fn cstr_out_of_bounds_e0045() {
        let body = vec![Inst::PushInt(1 << 40), Inst::Meta { func: MetaFn::Name, args: 1 }, Inst::Return];
        let mut vm = Vm::load(module_of(vec![func("f", 0, 0, 0, body)], vec![], vec![]), "probe").unwrap();
        let mut host = FakeHost { read_arg: Some(0), ..Default::default() };
        assert_eq!(vm.call(0, &[], &mut host).unwrap_err().code, "E0045", "an invalid string address must give E0045");
    }

    #[test]
    fn host_error_propagates() {
        struct FailingHost;
        impl MetaHost for FailingHost {
            fn call(&mut self, _: MetaFn, _: &[u64], _: &mut Memory) -> Result<u64, Diagnostic> {
                Err(erkin_syntax::diag::contract_error("x", "never", None))
            }
        }
        let body = vec![Inst::Meta { func: MetaFn::Block, args: 0 }, Inst::Return];
        let mut vm = Vm::load(module_of(vec![func("f", 0, 0, 0, body)], vec![], vec![]), "x").unwrap();
        assert_eq!(vm.call(0, &[], &mut FailingHost).unwrap_err().code, "E0045", "the host diagnostic must come back unchanged");
    }

    /// Counter loop: `K` rounds, 10 steps per round; `10 * K + 10` steps in total
    /// (entry 2, last test 5, exit 3). The result is `K`.
    fn counter_loop(k: u64) -> Module {
        let body = vec![
            Inst::PushInt(0), Inst::StoreLocal(0),
            Inst::Label(0), Inst::LoadLocal(0), Inst::PushInt(k), Inst::Bin(BinOp::Ult), Inst::JumpIfZero(1),
            Inst::LoadLocal(0), Inst::PushInt(1), Inst::Bin(BinOp::Add), Inst::StoreLocal(0), Inst::Jump(0),
            Inst::Label(1), Inst::LoadLocal(0), Inst::Return,
        ];
        module_of(vec![func("f", 0, 1, 2, body)], vec![], vec![])
    }

    #[test]
    fn counter_loop_step_formula() {
        // The step count the benchmark test prints relies on this formula; checked against the limit.
        let k = 3;
        let n = 10 * k + 10;
        let mut vm = Vm::load(counter_loop(k), "probe").unwrap();
        assert_eq!(vm.call_limited(0, &[], &mut FakeHost::default(), n).unwrap(), k, "must finish in exactly {n} steps");
        let e = vm.call_limited(0, &[], &mut FakeHost::default(), n - 1).unwrap_err();
        assert_eq!(e.code, "E0042", "{} steps must not be enough", n - 1);
    }

    /// Meta-VM step speed benchmark (the baseline for the large contract in M4-2).
    /// Run: `cargo test --release -p erkin_meta bench_step_speed -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn bench_step_speed() {
        let k = 5_000_000;
        let n = 10 * k + 10;
        let mut vm = Vm::load(counter_loop(k), "bench").unwrap();
        let t = std::time::Instant::now();
        let r = vm.call_limited(0, &[], &mut FakeHost::default(), n).unwrap();
        let secs = t.elapsed().as_secs_f64();
        assert_eq!(r, k, "the loop result must be the round count");
        println!("meta-VM: {n} steps, {secs:.3} s, {:.1} million steps/s", n as f64 / secs / 1e6);
    }

    #[test]
    fn body_without_return_gives_zero() {
        assert_eq!(run_single(vec![Inst::PushInt(5), Inst::Drop], 0, 0, 0, &[]).unwrap(), 0, "the safety net must return 0");
    }

    #[test]
    fn metafn_name_and_arity() {
        assert_eq!(MetaFn::from_name("if_not_goto"), Some(MetaFn::IfNotGoto), "if_not_goto must be recognised");
        assert_eq!(MetaFn::IfNotGoto.arity(), 2, "if_not_goto takes two arguments");
        assert_eq!(MetaFn::from_name("missing"), None, "an unknown name must be None");
        assert_eq!(MetaFn::Binary.arity(), 3, "binary takes three arguments");
        assert_eq!(MetaFn::NewLabel.arity(), 0, "new_label takes no arguments");
        for f in MetaFn::ALL {
            assert_eq!(MetaFn::from_name(f.name()), Some(f), "{f:?} must be found back by its name");
        }
        assert_eq!(MetaFn::from_name("return"), Some(MetaFn::Return), "keyword names are valid too");
    }
}
