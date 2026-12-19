//! Step 4.6, task 1: the operand cache (immediates, slot reads and scratch registers instead of push/pop),
//! compare+branch fusion and the shorter encodings must not change what a program computes.
//!
//! Every program runs on both targets (`x86_64-linux-elf` and `vm`), which must give the same stdout and exit code;
//! the expected values are computed here, in Rust, independently of both. Programs print 8-byte words with `emit`.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

fn temp_dir(tag: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b46-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn project(tag: &str, main: &str) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/config.erkin"), "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = []\n").unwrap();
    std::fs::write(dir.join("src/p.erkin"), main).unwrap();
    dir
}

fn uncle(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", temp_dir("empty-contracts"))
        .env("UNCLE_PROFILES_DIR", temp_dir("empty-profiles"))
        .env("ERKIN_HOME", common::packages())
        .env_remove("UNCLE_LIB_DIR")
        .args(args)
        .output()
        .unwrap()
}

/// Both targets: same exit code and stdout, no diagnostic. Returns the native run.
fn both(dir: &Path) -> Output {
    let d = dir.to_str().unwrap();
    let native = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
    assert!(native.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&native), out(&vm));
    assert_eq!((native.status.code(), &native.stdout), (vm.status.code(), &vm.stdout), "both targets must agree");
    native
}

fn words(o: &Output) -> Vec<u64> {
    assert_eq!(o.stdout.len() % 8, 0, "stdout must be whole words");
    o.stdout.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect()
}

/// A typed `@sys` program: `emit(v)` prints one 8-byte word; `extra` is more top-level code; `body` is `main`.
fn prog(extra: &str, body: &str) -> String {
    format!(
        "@sys\nstatic buf[8]\n\nfn emit(v: word) -> u64 {{\n    store64(buf, v)\n    syscall(1, 1, buf, 8)\n    return 0\n}}\n\n{extra}\nfn main() -> u64 {{\n{body}\n    return 0\n}}\n"
    )
}

/// How an operand reaches the expression.
#[derive(Clone, Copy)]
enum Kind {
    Const,
    Local,
    Param,
}

const KINDS: [Kind; 3] = [Kind::Const, Kind::Local, Kind::Param];

/// The binary operators under test: (source form, reference implementation). `{a}`/`{b}` are the operands.
type Reference = fn(u64, u64) -> u64;
const OPS: [(&str, Reference); 25] = [
    ("{a} + {b}", |a, b| a.wrapping_add(b)),
    ("{a} - {b}", |a, b| a.wrapping_sub(b)),
    ("{a} * {b}", |a, b| a.wrapping_mul(b)),
    ("{a} & {b}", |a, b| a & b),
    ("{a} | {b}", |a, b| a | b),
    ("{a} ^ {b}", |a, b| a ^ b),
    ("{a} << {b}", |a, b| a << (b & 63)),
    ("{a} >> {b}", |a, b| a >> (b & 63)),
    ("sar({a}, {b})", |a, b| ((a as i64) >> (b & 63)) as u64),
    ("{a} == {b}", |a, b| (a == b) as u64),
    ("{a} != {b}", |a, b| (a != b) as u64),
    ("{a} < {b}", |a, b| (a < b) as u64),
    ("{a} <= {b}", |a, b| (a <= b) as u64),
    ("{a} > {b}", |a, b| (a > b) as u64),
    ("{a} >= {b}", |a, b| (a >= b) as u64),
    ("slt({a}, {b})", |a, b| ((a as i64) < (b as i64)) as u64),
    ("sle({a}, {b})", |a, b| ((a as i64) <= (b as i64)) as u64),
    ("udiv({a}, {b})", |a, b| a / b),
    ("urem({a}, {b})", |a, b| a % b),
    ("sdiv({a}, {b})", |a, b| ((a as i64).wrapping_div(b as i64)) as u64),
    ("srem({a}, {b})", |a, b| ((a as i64).wrapping_rem(b as i64)) as u64),
    // Operands that are not plain names: the pending value of a sub-expression is an operand too.
    ("({a} + 1) + {b}", |a, b| a.wrapping_add(1).wrapping_add(b)),
    ("{a} + ({b} + 1)", |a, b| a.wrapping_add(b.wrapping_add(1))),
    ("({a} - 3) - ({b} + 2)", |a, b| a.wrapping_sub(3).wrapping_sub(b.wrapping_add(2))),
    ("({a} ^ 255) < ({b} | 1)", |a, b| ((a ^ 255) < (b | 1)) as u64),
];

/// Value pairs: small, with a large first operand, with immediates that need 64 bits, equal operands,
/// a zero first operand and shift counts past 63. The second operand is never zero (division).
const PAIRS: [(u64, u64); 7] = [
    (1000003, 7),
    (0xFFFF_FFFF_FFFF_FFF0, 5),
    (0x1_2345_6789, 0x1_0000_0003),
    (5, 5),
    (0, 3),
    (3, 70),
    (0x8000_0000_0000_0001, 0xFFFF_FFFF_FFFF_FFFF),
];

fn operand(kind: Kind, local: &str, param: &str, lit: &str) -> String {
    match kind {
        Kind::Const => lit.to_string(),
        Kind::Local => local.to_string(),
        Kind::Param => param.to_string(),
    }
}

/// One program for a value pair: for every operator and every pair of operand kinds, a function that returns
/// the expression, and (for the 0/1 operators) one that branches on it directly. Returns the source and the
/// expected words.
fn operator_program(a: u64, b: u64) -> (String, Vec<u64>) {
    let (la, lb) = (format!("0x{a:X}"), format!("0x{b:X}"));
    let mut extra = String::new();
    let mut calls = String::new();
    let mut expected = Vec::new();
    for (oi, (form, reference)) in OPS.iter().enumerate() {
        for (ai, ka) in KINDS.iter().enumerate() {
            for (bi, kb) in KINDS.iter().enumerate() {
                let ea = operand(*ka, "p", "x", &la);
                let eb = operand(*kb, "q", "y", &lb);
                let e = form.replace("{a}", &ea).replace("{b}", &eb);
                let name = format!("v_{oi}_{ai}_{bi}");
                extra.push_str(&format!("fn {name}(x: word, y: word) -> word {{\n    let p: word = {la}\n    let q: word = {lb}\n    return {e}\n}}\n"));
                calls.push_str(&format!("    emit({name}({la}, {lb}))\n"));
                expected.push(reference(a, b));
                if form.contains("==") || form.contains('<') && !form.contains("<<") || form.contains('>') && !form.contains(">>") || form.starts_with("slt") || form.starts_with("sle") {
                    if !form.contains("+ 1") && !form.contains("- 3") && !form.contains("^ 255") {
                        let name = format!("b_{oi}_{ai}_{bi}");
                        extra.push_str(&format!(
                            "fn {name}(x: word, y: word) -> word {{\n    let p: word = {la}\n    let q: word = {lb}\n    if {e} {{\n        return 111\n    }}\n    return 222\n}}\n"
                        ));
                        calls.push_str(&format!("    emit({name}({la}, {lb}))\n"));
                        expected.push(if reference(a, b) != 0 { 111 } else { 222 });
                    }
                }
            }
        }
    }
    (prog(&extra, &calls), expected)
}

#[test]
fn every_binary_operator_with_constant_local_and_parameter_operands() {
    for (n, (a, b)) in PAIRS.iter().enumerate() {
        let (src, expected) = operator_program(*a, *b);
        let dir = project(&format!("ops{n}"), &src);
        let o = both(&dir);
        assert_eq!(o.status.code(), Some(0), "pair {n} ({a:#x}, {b:#x}) must exit 0: {}", out(&o));
        let got = words(&o);
        assert_eq!(got.len(), expected.len(), "pair {n}: word count");
        for (i, (g, e)) in got.iter().zip(&expected).enumerate() {
            assert_eq!(g, e, "pair {n} ({a:#x}, {b:#x}): result {i} differs");
        }
    }
}

#[test]
fn expressions_deeper_than_the_scratch_registers() {
    // Every `(x + k)` on the left stays pending while the right operand is built: nine live values, more than the
    // register pool holds, so the generator must spill to the machine stack and still add them in order.
    let deep = "(a + 1) - ((b + 2) - ((c + 3) - ((d + 4) - ((e + 5) - ((f + 6) - ((g + 7) - ((h + 8) - (i + 9))))))))";
    let deep_mul = "(a + 1) * ((b + 2) + ((c + 3) * ((d + 4) + ((e + 5) * ((f + 6) + ((g + 7) * ((h + 8) + (i + 9))))))))";
    let src = prog(
        &format!(
            "fn deep(a: word, b: word, c: word, d: word, e: word, f: word, g: word, h: word, i: word) -> word {{\n    return {deep}\n}}\nfn deep_mul(a: word, b: word, c: word, d: word, e: word, f: word, g: word, h: word, i: word) -> word {{\n    return {deep_mul}\n}}\nfn id(v: word) -> word {{\n    return v\n}}\n"
        ),
        &format!(
            "    emit(deep(10, 20, 30, 40, 50, 60, 70, 80, 90))\n    emit(deep_mul(1, 2, 3, 4, 5, 6, 7, 8, 9))\n    let a: word = 1\n    let b: word = 2\n    emit(id(a + b) + (id(a) + (id(b) * (id(a + 7) - (id(b) + id(3))))))\n    let r: word = (a + 1) - ((b + 2) - ((a + 3) - ((b + 4) - ((a + 5) - ((b + 6) - ((a + 7) - ((b + 8) - (a + 9))))))))\n    emit(r)"
        ),
    );
    let (a, b) = (1u64, 2u64);
    let nested = |v: [u64; 9]| -> u64 {
        let k = [1, 2, 3, 4, 5, 6, 7, 8, 9];
        let t: Vec<u64> = v.iter().zip(k).map(|(x, k)| x + k).collect();
        t[0].wrapping_sub(t[1].wrapping_sub(t[2].wrapping_sub(t[3].wrapping_sub(t[4].wrapping_sub(t[5].wrapping_sub(t[6].wrapping_sub(t[7].wrapping_sub(t[8]))))))))
    };
    let mul = {
        let t: Vec<u64> = [1u64, 2, 3, 4, 5, 6, 7, 8, 9].iter().zip([1u64, 2, 3, 4, 5, 6, 7, 8, 9]).map(|(x, k)| x + k).collect();
        t[0].wrapping_mul(t[1].wrapping_add(t[2].wrapping_mul(t[3].wrapping_add(t[4].wrapping_mul(t[5].wrapping_add(t[6].wrapping_mul(t[7].wrapping_add(t[8]))))))))
    };
    let o = both(&project("deep", &src));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    let expected = vec![
        nested([10, 20, 30, 40, 50, 60, 70, 80, 90]),
        mul,
        (a + b).wrapping_add(a.wrapping_add(b.wrapping_mul((a + 7).wrapping_sub(b.wrapping_add(3))))),
        nested([1, 2, 1, 2, 1, 2, 1, 2, 1]).wrapping_sub(0).wrapping_add(0),
    ];
    // The last expression uses the constants (a+1), (b+2), (a+3)...: the literal k of each level differs from `nested`.
    let direct = (a + 1).wrapping_sub((b + 2).wrapping_sub((a + 3).wrapping_sub((b + 4).wrapping_sub((a + 5).wrapping_sub((b + 6).wrapping_sub((a + 7).wrapping_sub((b + 8).wrapping_sub(a + 9))))))));
    let mut expected = expected;
    expected[3] = direct;
    assert_eq!(words(&o), expected, "deep expressions must give the reference values");
}

#[test]
fn values_live_across_short_circuit_and_if_joins() {
    let extra = "fn f(a: word, b: word, c: word) -> word {\n    return a * 100 + b * 10 + c\n}\n\
fn join(x: word, y: word) -> word {\n    let k: word = 1000\n    let r: word = x + (y > 3 && x < 9) + k\n    let s: word = (x + 1) * ((y == 0 || x == 2) + 5)\n    return r * 7 + s\n}\n\
fn ifv(x: word, y: word) -> word {\n    let t: word = 3\n    let u: word = x + t\n    if x < y {\n        u = u * 2\n    } else {\n        u = u + 100\n    }\n    return u + f(x, y, (x < y && y < 100) + t)\n}\n";
    let body = "    emit(join(2, 5))\n    emit(join(9, 5))\n    emit(join(2, 0))\n    emit(join(9, 0))\n    emit(ifv(1, 2))\n    emit(ifv(5, 2))\n    emit(f(1, 2 || 0, 3 && 4))";
    let expected = {
        let join = |x: u64, y: u64| {
            let r = x + ((y > 3 && x < 9) as u64) + 1000;
            let s = (x + 1) * (((y == 0 || x == 2) as u64) + 5);
            r * 7 + s
        };
        let f = |a: u64, b: u64, c: u64| a * 100 + b * 10 + c;
        let ifv = |x: u64, y: u64| {
            let mut u = x + 3;
            if x < y { u *= 2 } else { u += 100 }
            u + f(x, y, ((x < y && y < 100) as u64) + 3)
        };
        vec![join(2, 5), join(9, 5), join(2, 0), join(9, 0), ifv(1, 2), ifv(5, 2), f(1, 1, 1)]
    };
    let o = both(&project("joins", &prog(extra, body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(words(&o), expected, "values pending across && / || / if must survive the joins");
}

#[test]
fn while_with_break_and_continue() {
    let extra = "fn loops(n: word, skip: word, stop: word) -> word {\n    let i: word = 0\n    let sum: word = 0\n    let hits: word = 0\n    while i < n {\n        i = i + 1\n        if i == skip {\n            continue\n        }\n        if i > stop {\n            break\n        }\n        sum = sum + i * 3 + (i & 1)\n        hits = hits + 1\n    }\n    return sum * 1000 + hits * 100 + i\n}\n\
fn nested(n: word) -> word {\n    let total: word = 0\n    let i: word = 0\n    while i < n {\n        let j: word = 0\n        while 1 {\n            if j >= i {\n                break\n            }\n            j = j + 1\n            if (j + i) % 2 == 0 {\n                continue\n            }\n            total = total + j * i\n        }\n        i = i + 1\n    }\n    return total\n}\n";
    let body = "    emit(loops(20, 5, 12))\n    emit(loops(3, 99, 99))\n    emit(loops(0, 1, 1))\n    emit(nested(9))";
    let loops = |n: u64, skip: u64, stop: u64| {
        let (mut i, mut sum, mut hits) = (0u64, 0u64, 0u64);
        while i < n {
            i += 1;
            if i == skip { continue }
            if i > stop { break }
            sum += i * 3 + (i & 1);
            hits += 1;
        }
        sum * 1000 + hits * 100 + i
    };
    let nested = |n: u64| {
        let mut total = 0u64;
        for i in 0..n {
            let mut j = 0u64;
            loop {
                if j >= i { break }
                j += 1;
                if (j + i) % 2 == 0 { continue }
                total += j * i;
            }
        }
        total
    };
    let o = both(&project("loops", &prog(extra, body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(words(&o), vec![loops(20, 5, 12), loops(3, 99, 99), loops(0, 1, 1), nested(9)], "loops with break/continue");
}

#[test]
fn division_and_remainder_by_locals_and_parameters() {
    let extra = "fn div(a: word, b: word) -> word {\n    let l: word = b\n    let m: word = a\n    return udiv(a, l) * 1000000 + urem(m, b) * 1000 + udiv(m + 1, l + 1) + urem(a, 7) + sdiv(m, b) + srem(a, l)\n}\n";
    let body = "    emit(div(1000, 7))\n    emit(div(7, 1000))\n    emit(div(123456789, 13))\n    let n: word = 1000\n    let d: word = 9\n    emit(udiv(n, d) + urem(n, d) * 2)\n    emit(srem(0 - n, d))\n    emit(sdiv(0 - n, d))";
    let div = |a: u64, b: u64| {
        let (l, m) = (b, a);
        (a / l) * 1_000_000 + (m % b) * 1000 + (m + 1) / (l + 1) + a % 7 + (m as i64 / b as i64) as u64 + (a as i64 % l as i64) as u64
    };
    let (n, d) = (1000u64, 9u64);
    let expected = vec![div(1000, 7), div(7, 1000), div(123456789, 13), n / d + (n % d) * 2, (-(n as i64) % d as i64) as u64, (-(n as i64) / d as i64) as u64];
    let o = both(&project("division", &prog(extra, body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(words(&o), expected, "division by locals and parameters");
}

#[test]
fn stores_do_not_change_pending_slot_reads() {
    // `x` is read (pending) before the store to `x` / through its address happens: the old value must be used.
    let extra = "fn poke(p: word, v: word) -> word {\n    store64(p, v)\n    return 0\n}\n\
fn order() -> word {\n    let x: word = 5\n    let y: word = x + poke(&x, 100) + x\n    return y * 1000 + x\n}\n\
fn param_slot(a: word, b: word) -> word {\n    let r: word = a + poke(&a, 7) + a + b\n    return r\n}\n";
    let body = "    emit(order())\n    emit(param_slot(1, 2))\n    let z: word = 3\n    z = z + 1\n    z = z * z + z\n    emit(z)";
    let o = both(&project("stores", &prog(extra, body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    // x + poke + x: the left x is read before the call (5), the right one after it (100) → 5 + 0 + 100 = 105; x is 100.
    assert_eq!(words(&o), vec![105 * 1000 + 100, 1 + 0 + 7 + 2, 4 * 4 + 4], "pending slot reads");
}

#[test]
fn calls_syscalls_and_memory_widths_between_operands() {
    let extra = "static t[16]\nfn g(a: word, b: word) -> word {\n    return a - b\n}\n\
fn mem() -> word {\n    store64(t, 0x1122334455667788)\n    store8(t + 8, 200)\n    store16(t + 10, 0xABCD)\n    store32(t + 12, 0xDEADBEEF)\n    return load8(t) + (load16(t + 1) << 8) + load32(t + 8) * 3 + (load64(t) >> 4) + load8(t + 12)\n}\n";
    let body = "    emit(g(10, 3) * g(20, g(9, 4)) + g(1, 0))\n    emit(mem())\n    let k: word = 7\n    emit(k + syscall(1, 1, buf, 0) * 5 + k)";
    let t = 0x1122334455667788u64;
    let w2: u32 = (200u32) | (0xABCDu32 << 16);
    // The typed operators wrap at the width of `load16`/`load32` (`<< 8` on a 16-bit value, `* 3` on a 32-bit one).
    let m = (t & 0xFF) + ((((t >> 8) & 0xFFFF) << 8) & 0xFFFF) + (w2.wrapping_mul(3) as u64) + (t >> 4) + 0xEF;
    let o = both(&project("calls", &prog(extra, body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(words(&o), vec![7 * 15 + 1, m, 14], "calls, syscalls and byte/word/dword/qword accesses");
}

#[test]
fn raw_between_expressions_runs_natively() {
    // `raw` is rejected by the vm (E0065), so this one runs on the native target only: a nop between the operands of
    // an expression must not lose a pending value.
    let src = "@sys\nfn main() -> u64 {\n    let a: word = 40\n    let b: word = a + 1\n    raw [0x90] clobbers [rax]\n    let c: word = (b + 1) * 2 - (a - 38)\n    raw [0x90] clobbers [rax]\n    return (c - 40) as u64\n}\n";
    let dir = project("raw", src);
    let o = uncle(&["run", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(((40u64 + 1 + 1) * 2 - 2 - 40) as i32), "the exit code must be 42: {}", out(&o));
}

// ---- Task 2: register arguments for Erkin calls -----------------------------------------------------------------

/// Source of `fn name(p0..p{n-1}) -> word` returning `sum((k+1) * pk)`: every parameter has its own weight, so a
/// swapped, lost or clobbered argument changes the result.
fn weighted(name: &str, n: usize) -> String {
    let params: Vec<String> = (0..n).map(|k| format!("p{k}: word")).collect();
    let terms: Vec<String> = (0..n).map(|k| format!("{} * p{k}", k + 1)).collect();
    let sum = if n == 0 { "0".to_string() } else { terms.join(" + ") };
    format!("fn {name}({}) -> word {{\n    return {sum}\n}}\n", params.join(", "))
}

fn weighted_ref(args: &[u64]) -> u64 {
    args.iter().enumerate().fold(0u64, |acc, (k, v)| acc.wrapping_add((k as u64 + 1).wrapping_mul(*v)))
}

fn fn_type(n: usize) -> String {
    format!("fn({}) -> word", vec!["word"; n].join(", "))
}

#[test]
fn functions_with_zero_one_six_seven_and_nine_parameters_direct_and_indirect() {
    let mut extra = String::new();
    let mut body = String::new();
    let mut expected = Vec::new();
    for n in [0usize, 1, 2, 5, 6, 7, 9] {
        extra.push_str(&weighted(&format!("w{n}"), n));
        let args: Vec<u64> = (0..n as u64).map(|k| 1000 + 37 * k * k + 0x1_0000_0000 * k).collect();
        let lits: Vec<String> = args.iter().map(|v| v.to_string()).collect();
        body.push_str(&format!("    emit(w{n}({}))\n", lits.join(", ")));
        body.push_str(&format!("    let p{n}: {} = &w{n}\n    emit(call({}))\n", fn_type(n), std::iter::once(format!("p{n}")).chain(lits.iter().cloned()).collect::<Vec<_>>().join(", ")));
        let w = weighted_ref(&args);
        expected.push(w);
        expected.push(w);
    }
    let o = both(&project("arity", &prog(&extra, &body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(words(&o), expected, "every arity, direct and through a function pointer");
}

#[test]
fn argument_expressions_that_live_in_scratch_registers_reach_the_right_parameters() {
    // `a + 1`, `b + 1` ... are pending in the scratch pool (rsi rdi r8 r9 ...), which overlaps the argument registers:
    // the moves into the argument registers must not overwrite each other (swaps, rotations).
    let extra = format!("{}{}{}", weighted("w2", 2), weighted("w6", 6), weighted("w8", 8))
        + "fn mix(a: word, b: word, c: word, d: word, e: word, f: word, g: word, h: word) -> word {\n    return w2(a + 1, b + 1) * 1000000 + w6(b + 2, a + 2, d + 2, c + 2, f + 2, e + 2) * 100 + w8(h, g, f, e, d, c, b, a + 9) % 97\n}\n";
    let body = "    emit(mix(1, 2, 3, 4, 5, 6, 7, 8))\n    let m: fn(word, word, word, word, word, word, word, word) -> word = &mix\n    emit(call(m, 8, 7, 6, 5, 4, 3, 2, 1))";
    let r = |v: [u64; 8]| {
        let [a, b, c, d, e, f, g, h] = v;
        weighted_ref(&[a + 1, b + 1]) * 1000000 + weighted_ref(&[b + 2, a + 2, d + 2, c + 2, f + 2, e + 2]) * 100 + weighted_ref(&[h, g, f, e, d, c, b, a + 9]) % 97
    };
    let o = both(&project("regmoves", &prog(&extra, body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(words(&o), vec![r([1, 2, 3, 4, 5, 6, 7, 8]), r([8, 7, 6, 5, 4, 3, 2, 1])], "register-to-register argument moves");
}

#[test]
fn parameters_can_be_read_written_and_addressed() {
    let extra = "fn poke(p: word, v: word) -> word {\n    store64(p, v)\n    return 0\n}\n\
fn peek(p: word) -> word {\n    return load64(p)\n}\n\
fn few(a: word, b: word) -> word {\n    let before: word = peek(&a) * 10 + peek(&b)\n    poke(&a, 100)\n    poke(&b, 7)\n    a = a + 1\n    return before * 100000 + a * 1000 + b\n}\n\
fn many(a: word, b: word, c: word, d: word, e: word, f: word, g: word, h: word, i: word) -> word {\n    let before: word = peek(&a) + peek(&f) + peek(&g) + peek(&i)\n    poke(&a, 1000)\n    poke(&f, 2000)\n    poke(&g, 3000)\n    poke(&i, 4000)\n    h = h + 5\n    c = c * 2\n    return before * 1000000000 + a + f + g + i + h + c + b + d + e\n}\n";
    let body = "    emit(few(3, 4))\n    emit(many(1, 2, 3, 4, 5, 6, 7, 8, 9))\n    let p: fn(word, word) -> word = &few\n    emit(call(p, 5, 6))";
    let few = |a: u64, b: u64| (a * 10 + b) * 100000 + 101 * 1000 + 7;
    let many = |v: [u64; 9]| (v[0] + v[5] + v[6] + v[8]) * 1_000_000_000 + 1000 + 2000 + 3000 + 4000 + (v[7] + 5) + v[2] * 2 + v[1] + v[3] + v[4];
    let o = both(&project("paramaddr", &prog(extra, body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(words(&o), vec![few(3, 4), many([1, 2, 3, 4, 5, 6, 7, 8, 9]), few(5, 6)], "&param reads and writes");
}

#[test]
fn recursion_mutual_recursion_and_nested_calls_in_argument_lists() {
    let extra = "fn fib(n: word) -> word {\n    if n < 2 {\n        return n\n    }\n    return fib(n - 1) + fib(n - 2)\n}\n\
fn is_even(n: word, tag: word) -> word {\n    if n == 0 {\n        return tag\n    }\n    return is_odd(n - 1, tag + 1)\n}\n\
fn is_odd(n: word, tag: word) -> word {\n    if n == 0 {\n        return tag + 1000\n    }\n    return is_even(n - 1, tag + 1)\n}\n\
fn f(a: word, b: word) -> word {\n    return a * 100 + b\n}\nfn g(a: word) -> word {\n    return a + 7\n}\nfn h(a: word, b: word) -> word {\n    return a * b\n}\n\
fn deep(a: word, b: word, c: word, d: word, e: word, f6: word, g7: word) -> word {\n    return a + 2 * b + 3 * c + 4 * d + 5 * e + 6 * f6 + 7 * g7\n}\n";
    let body = "    emit(fib(15))\n    emit(is_even(10, 0))\n    emit(is_odd(7, 0))\n    emit(is_odd(0, 5))\n    emit(f(g(1), h(2, 3)))\n    emit(f(h(g(1), g(2)), f(g(3), h(g(4), 5))))\n    emit(deep(g(1), g(2), g(3), g(4), g(5), g(6), g(7)))\n    let p: fn(word, word) -> word = &f\n    emit(call(p, g(1), h(2, 3)))\n    emit(call(p, call(p, 1, 2), g(h(3, 4))))\n    let q: fn(word, word, word, word, word, word, word) -> word = &deep\n    emit(call(q, g(1), g(2), g(3), g(4), g(5), g(6), g(7)))";
    fn fib(n: u64) -> u64 {
        if n < 2 { n } else { fib(n - 1) + fib(n - 2) }
    }
    let g = |a: u64| a + 7;
    let f = |a: u64, b: u64| a * 100 + b;
    let deep = |v: [u64; 7]| v.iter().enumerate().map(|(k, x)| (k as u64 + 1) * x).sum::<u64>();
    let d = deep([g(1), g(2), g(3), g(4), g(5), g(6), g(7)]);
    let o = both(&project("nested", &prog(extra, body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(
        words(&o),
        vec![fib(15), 10, 7, 1005, f(g(1), 6), f(g(1) * g(2), f(g(3), g(4) * 5)), d, f(g(1), 6), f(f(1, 2), g(12)), d],
        "recursion, mutual recursion and calls nested in argument lists"
    );
}

#[test]
fn arguments_survive_values_pending_below_the_call() {
    // Pending values below the call (`k`, `x * 3`) and a call inside an argument list of another call.
    let extra = weighted("w3", 3) + &weighted("w7", 7);
    let body = "    let k: word = 11\n    let x: word = 4\n    emit(k + x * 3 + w3(x, w3(1, 2, 3), k) + w7(1, 2, 3, w3(4, 5, 6), 5, 6, 7) * 2 + x)";
    let w3 = |a: u64, b: u64, c: u64| weighted_ref(&[a, b, c]);
    let expect = 11 + 12 + w3(4, w3(1, 2, 3), 11) + weighted_ref(&[1, 2, 3, w3(4, 5, 6), 5, 6, 7]) * 2 + 4;
    let o = both(&project("below", &prog(&extra, body)));
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    assert_eq!(words(&o), vec![expect], "values below the call and nested calls");
}

#[test]
fn a_direct_call_passes_the_first_argument_in_rdi() {
    // `mov edi, 5` (BF 05 00 00 00) then `call rel32` (E8): the argument is not pushed (Intel SDM: MOV r32, imm32 = B8+rd id).
    let dir = project("rdi", "@sys\nfn id(a: word) -> word {\n    return a\n}\nfn main() -> u64 {\n    return id(5) as u64\n}\n");
    let dest = temp_dir("rdi-out");
    let o = uncle(&["compile", dir.to_str().unwrap(), &format!("to:{}", dest.display()), "as:prog"]);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
    let elf = std::fs::read(dest.join("prog")).unwrap();
    let want = [0xBF, 5, 0, 0, 0, 0xE8];
    assert!(elf.windows(want.len()).any(|w| w == want), "expected `mov edi, 5; call` in the binary");
    // The callee saves rdi in its frame at entry: push rbp; mov rbp, rsp; push rdi (55 48 89 E5 57).
    let entry = [0x55, 0x48, 0x89, 0xE5, 0x57];
    assert!(elf.windows(entry.len()).any(|w| w == entry), "expected `push rbp; mov rbp, rsp; push rdi` as the callee's entry");
}

fn compiled_size(project_dir: &Path) -> u64 {
    let dest = temp_dir("size");
    let o = uncle(&["compile", project_dir.to_str().unwrap(), &format!("to:{}", dest.display()), "as:prog"]);
    assert_eq!(o.status.code(), Some(0), "the bench program must compile: {}", out(&o));
    std::fs::metadata(dest.join("prog")).unwrap().len()
}

#[test]
fn bench_binaries_are_smaller_than_before() {
    let root = std::fs::canonicalize(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
    // Before Step 4.6 (uncle 5e8e625): fib 822 bytes, sieve 1139 bytes.
    let fib = compiled_size(&root.join("bench/fib/erkin/fib"));
    let sieve = compiled_size(&root.join("bench/sieve/erkin/sieve"));
    assert!(fib < 822, "fib must be smaller than 822 bytes, is {fib}");
    assert!(sieve < 1139, "sieve must be smaller than 1139 bytes, is {sieve}");
}
