//! The Meta-VM's program mode (B0, `target = vm`): interprets an Erkin program instead of
//! machine code.
//!
//! Instruction semantics are the same as in contract mode and in the x86-64 code generator (binary
//! operations share `vm::arith`). The differences:
//! - Memory is not a single linear array but **separate regions**: rodata (strings, read-only),
//!   data (`static`s; initial values copied), arguments (the `argv` array + NUL-terminated strings),
//!   frames, and a separate region for every `mmap`. Every access must stay inside a single live
//!   region; otherwise E0067. The memory of a returned frame and of a `munmap`ed region becomes invalid.
//!   0 and addresses below `GUARD` fall into no region.
//! - System calls are emulated through `ProgramIo` (design §4 table); any other is E0066.
//! - If frame memory exceeds 8 MiB, E0069; there is no step limit (like machine code).
//! - Division by zero and `sdiv(MIN, -1)` are E0068 (SIGFPE in machine code).
//! - The diagnostic location is the faulting instruction's `Function.spans` entry; the function name has its internal prefix hidden.
//!
//! The frame layout is the same as the code generator's: local `j` → `fp - 8(j+1)`, parameter `i` →
//! `fp + 16 + 8(n-1-i)`; frames are laid out upward in their region, each aligned to 16.

use crate::host::user_name;
use crate::vm::{arith, width_bytes, ArithError, GUARD};
use erkin_core::float;
use erkin_core::ir::{FuncId, Function, Inst, Module, Width};
use erkin_syntax::diag::{self, Diagnostic};
use erkin_syntax::span::Span;
use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// The program's outside world. Returns are like Linux: an error is `-errno`.
pub trait ProgramIo {
    fn read(&mut self, fd: u64, buf: &mut [u8]) -> i64;
    fn write(&mut self, fd: u64, data: &[u8]) -> i64;
    /// Flags are checked beforehand in the VM.
    fn open(&mut self, path: &[u8], flags: u64, mode: u64) -> i64;
    fn close(&mut self, fd: u64) -> i64;
    fn lseek(&mut self, fd: u64, off: i64, whence: u64) -> i64;
    /// (seconds, nanoseconds); an unknown clock gives `None` → `-EINVAL`.
    fn clock_gettime(&mut self, clock: u64) -> Option<(u64, u64)>;
    fn getrandom(&mut self, buf: &mut [u8]) -> i64;
}

// ---- Linux constants (x86-64) ----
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

// ---- Region addresses (design §6: left to the implementer) ----
// Regions are very far apart: an address that overflows the end of one region does not land in a neighbour.
const RODATA_BASE: u64 = 0x1000;
const DATA_BASE: u64 = 1 << 32;
const ARGS_BASE: u64 = 1 << 36;
const STACK_BASE: u64 = 1 << 40;
const MMAP_BASE: u64 = 1 << 44;
/// Function addresses (`&f`): `CODE_BASE + CODE_STRIDE * id`. No region lives here, so reading or writing
/// through a function address is an invalid access (E0067), like writing to the text segment of machine code.
const CODE_BASE: u64 = 1 << 48;
const CODE_STRIDE: u64 = 16;
/// Frame memory limit: the default 8 MiB stack of machine code.
const STACK_LIMIT: usize = 8 << 20;
/// The total limit of all `mmap` regions; exceeding it gives `-ENOMEM` (protects the machine's memory).
const MMAP_LIMIT: u64 = 1 << 30;
const PAGE: u64 = 4096;

/// An invalid access: whether it is a write, how many bytes, which address.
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
    /// Live frames; truncated on return.
    stack: Vec<u8>,
    /// Start address → region.
    maps: BTreeMap<u64, Vec<u8>>,
    next_map: u64,
    mapped: u64,
}

impl Mem {
    /// The region containing `addr` and its start address.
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

    /// The bytes of a writable region; rodata cannot be written.
    fn bytes_mut(&mut self, a: Area) -> Option<&mut [u8]> {
        match a {
            Area::Rodata => None,
            Area::Data => Some(&mut self.data),
            Area::Args => Some(&mut self.args),
            Area::Stack => Some(&mut self.stack),
            Area::Map(b) => self.maps.get_mut(&b).map(|v| v.as_mut_slice()),
        }
    }

    /// If `[addr, addr+len)` is inside a single region, that region and the offset within it.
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

    /// The number of bytes left in the writable region starting at `addr` (0 if none).
    fn writable_room(&self, addr: u64) -> u64 {
        match self.area(addr) {
            Some((Area::Rodata, ..)) | None => 0,
            Some((_, base, n)) => n as u64 - (addr - base),
        }
    }

    /// A NUL-terminated string (without the NUL); if there is no NUL before the region ends, the first invalid byte is the error.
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
    /// The frame memory size before the frame was opened; truncated back to it on return.
    base: usize,
}

/// The result of a system call.
enum Flow {
    Value(u64),
    Exit(i32),
}

/// Runs the module in program mode. `Ok(exit code, 0..=255)` or a VM diagnostic (E0065–E0069,
/// located). `args[0]` is the program name (`argv(0)`).
pub fn run_program(module: &Module, args: &[Vec<u8>], io: &mut dyn ProgramIo) -> Result<i32, Diagnostic> {
    let funcs: &[Function] = &module.functions;
    let loc = |f: FuncId, idx: usize| -> (&str, Option<Span>) { (user_name(&funcs[f].name), funcs[f].spans.get(idx).copied()) };

    // Loading: `raw` is rejected even if it never runs (E0065); `meta` is never produced by lower.
    for (fi, f) in funcs.iter().enumerate() {
        for (idx, i) in f.body.iter().enumerate() {
            match i {
                Inst::Raw(_) => {
                    let (name, span) = loc(fi, idx);
                    return Err(diag::vm_raw(name, span));
                }
                Inst::Meta { .. } => panic!("internal error: a `meta` instruction in program code (`{}`); lower never produces it", f.name),
                _ => {}
            }
        }
    }

    // Only what the entry reaches is loaded, like the native target (Step 4.5). `raw` was rejected above even in dead code.
    let module = &erkin_core::dce::prune(module);
    let funcs: &[Function] = &module.functions;
    let loc = |f: FuncId, idx: usize| -> (&str, Option<Span>) { (user_name(&funcs[f].name), funcs[f].spans.get(idx).copied()) };

    // Rodata: every string ends with NUL (like the code generator).
    let mut rodata = Vec::new();
    let mut str_addrs = Vec::new();
    for s in &module.strings {
        str_addrs.push(RODATA_BASE + rodata.len() as u64);
        rodata.extend_from_slice(s);
        rodata.push(0);
    }
    // Data: statics one after another with sizes rounded up to 8; initial values copied to the start.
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
    // Arguments: the `argv` array (argc + 1 pointers, the last one 0) followed by NUL-terminated strings.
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
    debug_assert!(GUARD <= RODATA_BASE, "regions must start above GUARD");

    let mut stack: Vec<u64> = Vec::new();
    let mut frames: Vec<Frame> = Vec::new();
    // Opens a frame: locals + 16 bytes (saved rbp/return address) + parameters.
    // `Err(())`: frame memory exceeds 8 MiB.
    let enter = |mem: &mut Mem, frames: &mut Vec<Frame>, f: FuncId, args: &[u64]| -> Result<(), ()> {
        let def = funcs.get(f).unwrap_or_else(|| panic!("internal error: undefined function {f}"));
        assert_eq!(args.len(), def.params as usize, "internal error: argument count of `{}`", def.name);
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
    let pop = |stack: &mut Vec<u64>| stack.pop().expect("internal error: the value stack is empty (broken IR)");

    loop {
        let fr = frames.last_mut().expect("the frame stack cannot be empty");
        let (fid, idx) = (fr.func, fr.pc);
        let def = &funcs[fid];
        // If the body did not end with Return, the code generator's safety net: return 0.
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
                assert!(stack.len() >= n, "internal error: the value stack is empty (broken IR)");
                let call_args = stack.split_off(stack.len() - n);
                if enter(&mut mem, &mut frames, *func, &call_args).is_err() {
                    let (name, span) = loc(fid, idx);
                    let callee = funcs.get(*func).map_or("?", |f| user_name(&f.name));
                    return Err(diag::vm_stack_overflow(callee, name, span));
                }
            }
            Inst::AddrFunc(f) => stack.push(CODE_BASE + CODE_STRIDE * *f as u64),
            Inst::CallIndirect { args: n } => {
                let n = *n as usize;
                assert!(stack.len() > n, "internal error: the value stack is empty (broken IR)");
                let call_args = stack.split_off(stack.len() - n);
                let p = pop(&mut stack);
                let (name, span) = loc(fid, idx);
                let func = p
                    .checked_sub(CODE_BASE)
                    .filter(|d| d % CODE_STRIDE == 0)
                    .map(|d| d / CODE_STRIDE)
                    .filter(|&id| id < funcs.len() as u64)
                    .ok_or_else(|| diag::vm_call_bad_address(p, name, span))? as FuncId;
                let want = funcs[func].params as usize;
                if want != n {
                    return Err(diag::vm_call_arity(user_name(&funcs[func].name), n as u64, want as u64, name, span));
                }
                if enter(&mut mem, &mut frames, func, &call_args).is_err() {
                    return Err(diag::vm_stack_overflow(user_name(&funcs[func].name), name, span));
                }
            }
            Inst::Drop => {
                pop(&mut stack);
            }
            Inst::Return => {
                let v = if implicit { 0 } else { pop(&mut stack) };
                let fr = frames.pop().expect("a frame exists");
                mem.stack.truncate(fr.base);
                if frames.is_empty() {
                    // `_start`: `exit(main())`; the kernel takes the low 8 bits.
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
            Inst::Fsqrt => {
                let a = pop(&mut stack);
                stack.push(float::fsqrt(a));
            }
            Inst::Itof => {
                let a = pop(&mut stack);
                stack.push(float::itof(a));
            }
            Inst::Ftoi => {
                let a = pop(&mut stack);
                stack.push(float::ftoi(a));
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
                    frames.last_mut().expect("a frame exists").pc = to.unwrap_or_else(|| panic!("internal error: undefined label {l} (broken IR)"));
                }
            }
            Inst::Argc => stack.push(args.len() as u64),
            Inst::Argv => {
                // `[rsp + 8 + 8i]`: the argv array has argc + 1 entries; beyond it is an invalid read.
                let i = pop(&mut stack);
                let addr = ARGS_BASE.wrapping_add(i.wrapping_mul(8));
                if i > args.len() as u64 {
                    return Err(fault(Fault { write: false, len: 8, addr }));
                }
                stack.push(mem.load(addr, Width::W64).map_err(fault)?);
            }
            Inst::Syscall { args: k } => {
                let k = *k as usize;
                assert!(stack.len() > k, "internal error: the value stack is empty (broken IR)");
                let vals = stack.split_off(stack.len() - k);
                let nr = pop(&mut stack);
                // An argument register that was not given is 0 in the VM.
                let mut a = [0u64; 6];
                a[..k].copy_from_slice(&vals);
                let (name, span) = loc(fid, idx);
                match syscall(&mut mem, io, nr, a, name, span)? {
                    Flow::Value(v) => stack.push(v),
                    Flow::Exit(code) => return Ok(code),
                }
            }
            Inst::Raw(_) | Inst::Meta { .. } => unreachable!("loading rejects these instructions"),
        }
    }
}

/// The system calls in the design §4 table.
fn syscall(mem: &mut Mem, io: &mut dyn ProgramIo, nr: u64, a: [u64; 6], func: &str, span: Option<Span>) -> Result<Flow, Diagnostic> {
    let fault = |f: Fault| diag::vm_bad_access(f.write, f.len, f.addr, func, span);
    let v = |r: i64| Ok(Flow::Value(r as u64));
    match nr {
        0 => {
            let (fd, buf, n) = (a[0], a[1], a[2]);
            if n == 0 {
                return v(io.read(fd, &mut []));
            }
            // Only the bytes actually transferred are checked (Linux too writes only as much as the input);
            // one byte more than fits in the buffer is requested so that an overflow is seen.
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
            // The address hint (a[0]) is not binding without `MAP_FIXED`; it is ignored.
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
            // A one-page gap between regions: an overflowing address does not land in a neighbour.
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
            // On Linux unmapping an unmapped range is not an error (returns 0).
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

/// Real I/O (through std): stdin/stdout/stderr, files (from fd 3), the clock, `/dev/urandom`.
pub struct RealIo {
    /// `Some`: stdin is these bytes (the `stdin` header in tests); `None`: the real stdin.
    stdin: Option<Vec<u8>>,
    stdin_pos: usize,
    /// `Some`: stdout accumulates in memory.
    captured: Option<Vec<u8>>,
    files: HashMap<u64, File>,
    /// Closed 0/1/2.
    closed_std: [bool; 3],
    start: Instant,
}

/// `io::Error` → `-errno`.
fn errno(e: std::io::Error) -> i64 {
    -(e.raw_os_error().map_or(EIO, i64::from))
}

impl RealIo {
    /// `stdin` `None`: the real stdin; `capture_stdout`: stdout to memory (`take_stdout`).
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

    /// The stdout accumulated in capture mode (emptied when taken).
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
        // O_CREAT/O_TRUNC/O_APPEND pass to the kernel as they are (the VM checked the flags beforehand).
        o.custom_flags((flags & (O_CREAT | O_TRUNC | O_APPEND)) as i32).mode(mode as u32);
        match o.open(std::ffi::OsStr::from_bytes(path)) {
            Ok(f) => {
                let fd = (3..).find(|n| !self.files.contains_key(n)).expect("a free fd exists");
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
            // CLOCK_MONOTONIC: its start is arbitrary; it only has to increase.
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

    /// In-memory I/O: stdin, stdout/stderr and files found by name.
    #[derive(Default)]
    struct FakeIo {
        stdin: Vec<u8>,
        stdin_pos: usize,
        stdout: Vec<u8>,
        stderr: Vec<u8>,
        files: HashMap<Vec<u8>, Vec<u8>>,
        /// fd → (path, position)
        open: HashMap<u64, (Vec<u8>, usize)>,
        opened_flags: Vec<u64>,
    }

    impl ProgramIo for FakeIo {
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

    fn module_of(src: &str) -> Module {
        lower(&parse(src).unwrap(), &Config::default()).unwrap()
    }

    fn run_io(src: &str, args: &[&str], io: &mut FakeIo) -> Result<i32, Diagnostic> {
        let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
        run_program(&module_of(src), &args, io)
    }

    fn run(src: &str) -> Result<i32, Diagnostic> {
        run_io(src, &["p"], &mut FakeIo::default())
    }

    fn err_of(src: &str) -> Diagnostic {
        run(src).expect_err("a diagnostic was expected")
    }

    #[test]
    fn vm_hello_stdout() {
        let mut io = FakeIo::default();
        let r = run_io("fn main() {\n    syscall(1, 1, \"goodbye\\n\", 8)\n    return 0\n}\n", &["p"], &mut io);
        assert_eq!(r, Ok(0), "the exit code must be 0");
        assert_eq!(io.stdout, b"goodbye\n", "stdout must be `goodbye\\n`");
        assert!(io.stderr.is_empty(), "stderr must stay empty");
    }

    #[test]
    fn vm_exit_code_and_exit() {
        assert_eq!(run("fn main() { return 7 }"), Ok(7), "main's return value is the exit code");
        let mut io = FakeIo::default();
        let r = run_io("fn main() {\n    syscall(60, 3)\n    syscall(1, 1, \"x\", 1)\n    return 9\n}\n", &["p"], &mut io);
        assert_eq!(r, Ok(3), "exit(3) ends the program");
        assert!(io.stdout.is_empty(), "nothing must run after exit");
        assert_eq!(run("fn main() { syscall(231, 5)\n return 1 }"), Ok(5), "exit_group ends it too");
        assert_eq!(run("fn main() { return 300 }"), Ok(44), "the exit code is the low 8 bits: 300 & 0xff = 44");
        assert_eq!(run("fn main() { syscall(60, 256 + 2)\n return 0 }"), Ok(2), "the exit code is the low 8 bits too");
        assert_eq!(run("fn main() { return 0 - 1 }"), Ok(255), "-1 → 255");
    }

    #[test]
    fn vm_argv() {
        let src = "fn main() {\n    if argc() != 2 {\n        return 1\n    }\n    if load8(argv(0)) != 112 {\n        return 2\n    }\n    if load8(argv(1) + 3) != 0 {\n        return 3\n    }\n    if argv(2) != 0 {\n        return 4\n    }\n    return load8(argv(1) + 2)\n}\n";
        assert_eq!(run_io(src, &["p", "abc"], &mut FakeIo::default()), Ok(99), "argv(1)[2] = 'c' = 99; strings are NUL-terminated; argv(argc) = 0");
        assert_eq!(run_io("fn main() { return argc() }", &["p", "a", "b"], &mut FakeIo::default()), Ok(3), "argc counts the program name");
        let e = run_io("fn main() {\n    return argv(5)\n}\n", &["p"], &mut FakeIo::default()).unwrap_err();
        assert_eq!(e.code, "E0067", "beyond the argv array is an invalid read: {}", e.message);
    }

    #[test]
    fn vm_static_with_initial_value() {
        let src = "static t[4] = [5, 6, 7, 8]\nstatic z[16]\nfn main() {\n    if load64(z + 8) != 0 {\n        return 1\n    }\n    store8(z, 9)\n    return load8(t + 3) + load8(z)\n}\n";
        assert_eq!(run(src), Ok(17), "the initial value is copied (8), a static without one is zero and writable (9)");
    }

    #[test]
    fn vm_arithmetic_matches_machine_code() {
        // Expected values come from the semantics in the spec: unsigned comparison, shifts masked by 64,
        // `sar` is signed, `sdiv` truncates toward zero, `load` zero-extends, `&&`/`||` short-circuit.
        let cases = [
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
        for (src, expected) in cases {
            assert_eq!(run(src), Ok(expected), "{src}");
        }
    }

    #[test]
    fn vm_calls_and_locals() {
        let src = "fn sum(a, b, c) {\n    let t = a * 100 + b * 10 + c\n    return t\n}\nfn bump(p) {\n    store64(p, load64(p) + 1)\n    return 0\n}\nfn main() {\n    let x = 4\n    bump(&x)\n    if sum(1, 2, 3) != 123 {\n        return 1\n    }\n    return x\n}\n";
        assert_eq!(run(src), Ok(5), "parameter order and local addresses must be right");
    }

    #[test]
    fn vm_out_of_bounds_read_e0067() {
        let src = "fn peek() {\n    let x = 1\n    return load64(16 + 72057594037927936)\n}\nfn main() {\n    return peek()\n}\n";
        let e = err_of(src);
        assert_eq!(e.code, "E0067", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(3), "the location must be the faulting `load64` line");
        assert!(e.message.contains("8-byte read"), "width and direction in the message: {}", e.message);
        assert!(e.message.contains("0x100000000000010"), "address in the message: {}", e.message);
        assert!(e.message.contains("(in function `peek`)"), "function name in the message: {}", e.message);
        for src in ["fn main() { return load8(0) }", "fn main() { return load8(15) }"] {
            assert_eq!(err_of(src).code, "E0067", "0 and below GUARD are always invalid: {src}");
        }
    }

    #[test]
    fn vm_string_write_e0067() {
        // Strings are in rodata (`R` in machine code); writing is invalid.
        let e = err_of("fn main() {\n    let s = \"abc\"\n    store8(s, 65)\n    return 0\n}\n");
        assert_eq!(e.code, "E0067", "{}", e.message);
        assert!(e.message.contains("1-byte write"), "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(3), "the store line");
        assert_eq!(run("fn main() {\n    let s = \"abc\"\n    return load8(s + 3)\n}\n"), Ok(0), "the NUL at the end of a string is readable");
    }

    #[test]
    fn vm_returned_frame_invalid() {
        let src = "fn escape() {\n    let x = 5\n    return &x\n}\nfn main() {\n    let p = escape()\n    return load64(p)\n}\n";
        let e = err_of(src);
        assert_eq!(e.code, "E0067", "a read from a returned frame: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(7), "the read line");
        assert!(e.message.contains("`main`"), "{}", e.message);
    }

    #[test]
    fn vm_division_by_zero_e0068() {
        let e = err_of("fn divide(a) {\n    let z = 0\n    return udiv(a, z)\n}\nfn main() { return divide(1) }\n");
        assert_eq!(e.code, "E0068", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(3), "the division line");
        assert!(e.message.contains("`divide`"), "{}", e.message);
        let e = err_of("fn main() {\n    return sdiv(1 << 63, 0 - 1)\n}\n");
        assert_eq!(e.code, "E0068", "sdiv(MIN, -1) overflow: {}", e.message);
        assert_eq!(err_of("fn main() { return srem(5, 0) }").code, "E0068", "remainder is a division by zero too");
    }

    #[test]
    fn vm_stack_overflow_e0069() {
        let e = err_of("fn f(n) {\n    return f(n + 1)\n}\nfn main() {\n    return f(0)\n}\n");
        assert_eq!(e.code, "E0069", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2), "the line of the overflowing call");
        assert!(e.message.contains("in function `f`"), "{}", e.message);
        // Deep but bounded recursion (10000 frames ≈ 320 KiB) does not overflow.
        let src = "fn f(n) {\n    if n == 0 {\n        return 0\n    }\n    return f(n - 1) + 1\n}\nfn main() {\n    return f(10000) == 10000\n}\n";
        assert_eq!(run(src), Ok(1), "recursion under 8 MiB is free");
    }

    #[test]
    fn vm_large_local_buffer_e0069() {
        // A single 9 MiB buffer takes the frame above 8 MiB.
        let e = err_of("fn big() {\n    let b[9437184]\n    return 0\n}\nfn main() {\n    return big()\n}\n");
        assert_eq!(e.code, "E0069", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(6), "the call line");
        assert!(e.message.contains("`big`") && e.message.contains("in function `main`"), "{}", e.message);
    }

    #[test]
    fn vm_raw_e0065_at_load() {
        let mut io = FakeIo::default();
        let src = "fn unused() {\n    raw [0x90] clobbers []\n    return 0\n}\nfn main() {\n    syscall(1, 1, \"x\", 1)\n    return 0\n}\n";
        let e = run_io(src, &["p"], &mut io).unwrap_err();
        assert_eq!(e.code, "E0065", "{}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2), "the location is the `raw` statement");
        assert!(e.message.contains("`unused`"), "{}", e.message);
        assert!(io.stdout.is_empty(), "E0065 at load: the program must not run at all");
    }

    #[test]
    fn vm_unknown_syscall_e0066() {
        let e = err_of("fn main() {\n    return syscall(39)\n}\n");
        assert_eq!(e.code, "E0066", "{}", e.message);
        assert!(e.message.contains("39") && e.message.contains("getpid"), "number and name in the message: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2), "the call line");
    }

    #[test]
    fn vm_open_read_close() {
        let mut io = FakeIo::default();
        io.files.insert(b"data.txt".to_vec(), b"abcdef".to_vec());
        let src = "fn main() {\n    let fd = syscall(2, \"data.txt\", 0, 0)\n    if fd != 3 {\n        return 100\n    }\n    let b[8]\n    let n = syscall(0, fd, b, 8)\n    syscall(1, 1, b, n)\n    if syscall(3, fd) != 0 {\n        return 101\n    }\n    if syscall(0, fd, b, 8) != 0 - 9 {\n        return 102\n    }\n    return n\n}\n";
        assert_eq!(run_io(src, &["p"], &mut io), Ok(6), "6 bytes must be read");
        assert_eq!(io.stdout, b"abcdef", "the file content goes to stdout");
        assert_eq!(io.opened_flags, vec![0], "flags pass to the I/O as they are");

        // Write, lseek and O_CREAT|O_WRONLY|O_TRUNC.
        let mut io = FakeIo::default();
        let src = "fn main() {\n    let fd = syscall(2, \"output\", 577, 420)\n    syscall(1, fd, \"goodbye\", 7)\n    syscall(8, fd, 0, 0)\n    syscall(1, fd, \"G\", 1)\n    return syscall(8, fd, 0, 2)\n}\n";
        assert_eq!(run_io(src, &["p"], &mut io), Ok(7), "lseek(SEEK_END) gives the file size");
        assert_eq!(io.files[&b"output".to_vec()], b"Goodbye", "the written and overwritten bytes");
        assert_eq!(io.opened_flags, vec![577], "0x241 = O_WRONLY|O_CREAT|O_TRUNC");
        assert_eq!(run("fn main() { return syscall(2, \"missing\", 0, 0) == 0 - 2 }"), Ok(1), "-ENOENT is returned to the program");
    }

    #[test]
    fn vm_stdin_read() {
        let mut io = FakeIo { stdin: b"xyz".to_vec(), ..FakeIo::default() };
        let src = "fn main() {\n    let b[16]\n    let n = syscall(0, 0, b, 16)\n    syscall(1, 1, b, n)\n    return n + syscall(0, 0, b, 16)\n}\n";
        assert_eq!(run_io(src, &["p"], &mut io), Ok(3), "3 bytes, then end of file (0)");
        assert_eq!(io.stdout, b"xyz");
    }

    #[test]
    fn vm_read_buffer_overflow_e0067() {
        // 20 bytes of input into an 8-byte static: the bytes actually transferred exceed the region.
        let mut io = FakeIo { stdin: vec![b'a'; 20], ..FakeIo::default() };
        let e = run_io("static b[8]\nfn main() {\n    return syscall(0, 0, b, 100)\n}\n", &["p"], &mut io).unwrap_err();
        assert_eq!(e.code, "E0067", "{}", e.message);
        assert!(e.message.contains("write"), "{}", e.message);
        // If the input fits in the buffer, a large requested count is fine (like Linux).
        let mut io = FakeIo { stdin: b"abc".to_vec(), ..FakeIo::default() };
        assert_eq!(run_io("static b[8]\nfn main() {\n    return syscall(0, 0, b, 100)\n}\n", &["p"], &mut io), Ok(3));
        let e = err_of("fn main() {\n    return syscall(1, 1, 16 + 72057594037927936, 4)\n}\n");
        assert_eq!(e.code, "E0067", "write's buffer is checked too: {}", e.message);
    }

    #[test]
    fn vm_open_unknown_flag_e0066() {
        let e = err_of("fn main() {\n    return syscall(2, \"x\", 65536, 0)\n}\n");
        assert_eq!(e.code, "E0066", "{}", e.message);
        assert!(e.message.contains("0x10000"), "flag in the message: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(2));
    }

    #[test]
    fn vm_mmap_anonymous() {
        let ok = "fn main() {\n    let p = syscall(9, 0, 4096, 3, 34, 0 - 1, 0)\n    if load64(p + 4088) != 0 {\n        return 1\n    }\n    store64(p + 4088, 77)\n    let q = syscall(9, 0, 10, 3, 34, 0 - 1, 0)\n    store8(q + 4095, 1)\n    return load64(p + 4088)\n}\n";
        assert_eq!(run(ok), Ok(77), "a zeroed region is written and read; the length is rounded up to a page");
        let src = "fn main() {\n    let p = syscall(9, 0, 4096, 3, 34, 0 - 1, 0)\n    store64(p, 1)\n    if syscall(11, p, 4096) != 0 {\n        return 1\n    }\n    return load8(p)\n}\n";
        let e = err_of(src);
        assert_eq!(e.code, "E0067", "access after munmap: {}", e.message);
        assert_eq!(e.span.map(|s| s.line), Some(7));
        let e = err_of("fn main() {\n    let p = syscall(9, 0, 4096, 3, 34, 0 - 1, 0)\n    return load8(p + 4096)\n}\n");
        assert_eq!(e.code, "E0067", "past the end of a region is invalid: {}", e.message);
        let e = err_of("fn main() {\n    return syscall(9, 0, 4096, 3, 33, 3, 0)\n}\n");
        assert_eq!(e.code, "E0066", "file mappings are not emulated: {}", e.message);
        assert!(e.message.contains("mmap"), "{}", e.message);
        assert_eq!(run("fn main() { return syscall(9, 0, 0, 3, 34, 0 - 1, 0) == 0 - 22 }"), Ok(1), "length 0 → -EINVAL");
    }

    #[test]
    fn vm_clock_and_randomness() {
        let src = "fn main() {\n    let b[16]\n    if syscall(228, 0, b) != 0 {\n        return 1\n    }\n    if load64(b) != 1700000000 {\n        return 2\n    }\n    if load64(b + 8) != 250 {\n        return 3\n    }\n    if syscall(228, 99, b) != 0 - 22 {\n        return 4\n    }\n    if syscall(318, b, 4, 0) != 4 {\n        return 5\n    }\n    return load8(b + 3)\n}\n";
        assert_eq!(run(src), Ok(0xA3), "the clock writes 16 bytes, an unknown clock is -EINVAL, getrandom fills the buffer");
    }

    #[test]
    fn vm_internal_prefix_hidden() {
        let mut m = module_of("fn sum() {\n    return udiv(1, 0)\n}\nfn main() {\n    return sum()\n}\n");
        m.functions[0].name = "$a$sum".to_string();
        let e = run_program(&m, &[b"p".to_vec()], &mut FakeIo::default()).unwrap_err();
        assert!(e.message.contains("(in function `sum`)"), "the internal prefix must be hidden: {}", e.message);
        assert!(!e.message.contains("$a$"), "the internal prefix must not show: {}", e.message);
    }

    #[test]
    fn vm_multi_file_location_carries_file() {
        // The location's file index passes to the diagnostic as is (uncle finds the path from it).
        let mut m = module_of("fn main() {\n    return load8(0)\n}\n");
        for s in &mut m.functions[0].spans {
            s.file = 2;
        }
        let e = run_program(&m, &[b"p".to_vec()], &mut FakeIo::default()).unwrap_err();
        assert_eq!(e.span.map(|s| (s.file, s.line)), Some((2, 2)), "file and line must be kept");
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        // The counter keeps apart the directories of two tests that pick the same tag.
        static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let d = std::env::temp_dir().join(format!("erkin-meta-run-{}-{}-{}", std::process::id(), n, tag));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn real_io_file_stdin_and_capture() {
        let d = temp_dir("real");
        let path = d.join("note.txt");
        std::fs::write(&path, b"old content").unwrap();
        let path_s = path.to_str().unwrap().to_string();
        // Write with O_WRONLY|O_CREAT|O_TRUNC, read back with O_RDONLY, print to stdout; then echo stdin.
        let src = format!(
            "fn main() {{\n    let fd = syscall(2, \"{path_s}\", 577, 420)\n    syscall(1, fd, \"abc\", 3)\n    syscall(3, fd)\n    let b[16]\n    fd = syscall(2, \"{path_s}\", 0, 0)\n    let n = syscall(0, fd, b, 16)\n    syscall(1, 1, b, n)\n    syscall(3, fd)\n    n = syscall(0, 0, b, 16)\n    syscall(1, 1, b, n)\n    let t[16]\n    if syscall(228, 0, t) != 0 {{\n        return 9\n    }}\n    if load64(t) < 1700000000 {{\n        return 8\n    }}\n    return syscall(318, t, 16, 0)\n}}\n"
        );
        let mut io = RealIo::new(Some(b"input".to_vec()), true);
        assert_eq!(run_program(&module_of(&src), &[b"p".to_vec()], &mut io), Ok(16), "getrandom must fill 16 bytes");
        assert_eq!(io.take_stdout(), b"abcinput", "what is read from the file + stdin must be captured");
        assert_eq!(std::fs::read(&path).unwrap(), b"abc", "O_TRUNC must erase the old content");
        assert!(io.take_stdout().is_empty(), "taken stdout must be emptied");
        let mut io = RealIo::new(Some(Vec::new()), true);
        let r = run_program(&module_of("fn main() { return syscall(2, \"/missing/missing\", 0, 0) == 0 - 2 }"), &[b"p".to_vec()], &mut io);
        assert_eq!(r, Ok(1), "a missing file is -ENOENT");
        let _ = std::fs::remove_dir_all(&d);
    }
}
