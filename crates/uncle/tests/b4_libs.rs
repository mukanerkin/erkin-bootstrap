//! Stage 4, task 3: `lib/math`, `lib/fmt_f64`, `lib/mt19937` (design `b4-decimals.md` §2.3) and the rule that a
//! condition of type `f64` is a diagnostic in the `types` contract.
//!
//! Every program prints 8-byte little-endian words (f64 bit patterns) or text to stdout and runs on both targets
//! (native SSE2 and the `vm`), which must agree byte for byte. Expected values are never taken from uncle's own
//! output. They come from CPython / C with glibc, run once; the command is written next to each value. Notation:
//!   H(expr)  =  python3 -c "import math,struct; print(struct.pack('>d', expr).hex())"
//!   Cref     =  a C program (`gcc r.c -lm`) that prints the bits of floor/ceil/trunc/fabs/fmod from glibc, with the
//!               inputs written as C hex-float constants, so no decimal rounding is involved.
//! Trig / exp / log / tanh / atan2 accept a difference of at most 1 ulp from the reference (`MAX_ULP`, asserted);
//! `f64_to_fixed`, floor/ceil/trunc/fmod/fabs, `pow_int` exact cases and MT19937 must be equal bit for bit.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

mod common;

const MAX_ULP: u64 = 1;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b4libs-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A project named `p` (layer `sys`, contracts `[types, while, for]`) whose `src/p.erkin` is `main`.
fn project(tag: &str, main: &str) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/p.erkin"), main).unwrap();
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types, while, for]\n";
    std::fs::write(dir.join("src/config.erkin"), cfg).unwrap();
    dir
}

fn uncle_with_home(home: &Path, args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", home)
        .env_remove("UNCLE_LIB_DIR")
        .args(args)
        .output()
        .unwrap()
}

fn uncle(args: &[&str]) -> Output {
    uncle_with_home(&common::packages(), args)
}

/// Runs on both targets: no diagnostic, exit 0, same stdout. Returns stdout.
fn run_both(dir: &Path) -> Vec<u8> {
    let d = dir.to_str().unwrap();
    let mk = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
    assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&mk), out(&vm));
    assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "both targets must give the same result");
    assert_eq!(mk.status.code(), Some(0), "exit code: {}", out(&mk));
    mk.stdout
}

fn words_of(bytes: &[u8]) -> Vec<u64> {
    assert_eq!(bytes.len() % 8, 0, "stdout must be whole words");
    bytes.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect()
}

const EMIT: &str = "static buf[8]\n\nfn emit(v: word) -> u64 {\n    store64(buf, v)\n    syscall(1, 1, buf, 8)\n    return 0\n}\n";

/// A program that `use`s the libraries in `uses` and prints one word per `emit`.
fn prog(uses: &str, extra: &str, body: &str) -> String {
    format!("@sys\nuse {uses}\n{EMIT}\n{extra}\nfn main() -> u64 {{\n{body}\n    return 0\n}}\n")
}

fn is_nan(b: u64) -> bool {
    (b >> 52) & 0x7FF == 0x7FF && b & ((1 << 52) - 1) != 0
}

/// Equal, or both NaN, or the same sign and finite and at most `max` ulps apart.
fn assert_near(what: &str, got: u64, want: u64, max: u64) {
    if is_nan(want) {
        assert!(is_nan(got), "{what}: want NaN, got {got:#018x}");
        return;
    }
    if got == want {
        return;
    }
    let finite = |b: u64| (b >> 52) & 0x7FF != 0x7FF;
    assert!(
        finite(got) && finite(want) && (got >> 63) == (want >> 63),
        "{what}: got {got:#018x}, want {want:#018x} (an infinity, NaN, or a sign differs)"
    );
    let d = (got & !(1 << 63)).abs_diff(want & !(1 << 63));
    assert!(d <= max, "{what}: got {got:#018x}, want {want:#018x}: {d} ulp apart, at most {max} allowed");
}

/// `func(<args>)` for every row of the table, one program, both targets; each result within `MAX_ULP`.
fn check_table(tag: &str, uses: &str, func: &str, table: &[(&str, u64)], max: u64) {
    let body: String = table.iter().map(|(a, _)| format!("    emit({func}({a}))\n")).collect();
    let dir = project(tag, &prog(uses, "", &body));
    let got = words_of(&run_both(&dir));
    assert_eq!(got.len(), table.len(), "one word per row");
    for ((a, want), g) in table.iter().zip(&got) {
        assert_near(&format!("{func}({a})"), *g, *want, max);
    }
}

const ROUND: &[(&str, [u64; 4])] = &[  // floor, ceil, trunc, fabs
    ("0.0", [0x0000000000000000, 0x0000000000000000, 0x0000000000000000, 0x0000000000000000]),
    ("-0.0", [0x8000000000000000, 0x8000000000000000, 0x8000000000000000, 0x0000000000000000]),
    ("0.5", [0x0000000000000000, 0x3FF0000000000000, 0x0000000000000000, 0x3FE0000000000000]),
    ("-0.5", [0xBFF0000000000000, 0x8000000000000000, 0x8000000000000000, 0x3FE0000000000000]),
    ("1.5", [0x3FF0000000000000, 0x4000000000000000, 0x3FF0000000000000, 0x3FF8000000000000]),
    ("-1.5", [0xC000000000000000, 0xBFF0000000000000, 0xBFF0000000000000, 0x3FF8000000000000]),
    ("2.5", [0x4000000000000000, 0x4008000000000000, 0x4000000000000000, 0x4004000000000000]),
    ("-2.5", [0xC008000000000000, 0xC000000000000000, 0xC000000000000000, 0x4004000000000000]),
    ("0.9999999999999999", [0x0000000000000000, 0x3FF0000000000000, 0x0000000000000000, 0x3FEFFFFFFFFFFFFF]),
    ("-0.9999999999999999", [0xBFF0000000000000, 0x8000000000000000, 0x8000000000000000, 0x3FEFFFFFFFFFFFFF]),
    ("4503599627370497.0", [0x4330000000000001, 0x4330000000000001, 0x4330000000000001, 0x4330000000000001]),
    ("-4503599627370497.0", [0xC330000000000001, 0xC330000000000001, 0xC330000000000001, 0x4330000000000001]),
    ("4503599627370496.0", [0x4330000000000000, 0x4330000000000000, 0x4330000000000000, 0x4330000000000000]),
    ("1.0e+300", [0x7E37E43C8800759C, 0x7E37E43C8800759C, 0x7E37E43C8800759C, 0x7E37E43C8800759C]),
    ("-1.0e+300", [0xFE37E43C8800759C, 0xFE37E43C8800759C, 0xFE37E43C8800759C, 0x7E37E43C8800759C]),
    ("123456.789", [0x40FE240000000000, 0x40FE241000000000, 0x40FE240000000000, 0x40FE240C9FBE76C9]),
    ("-123456.789", [0xC0FE241000000000, 0xC0FE240000000000, 0xC0FE240000000000, 0x40FE240C9FBE76C9]),
    ("5.0e-324", [0x0000000000000000, 0x3FF0000000000000, 0x0000000000000000, 0x0000000000000001]),
    ("-5.0e-324", [0xBFF0000000000000, 0x8000000000000000, 0x8000000000000000, 0x0000000000000001]),
    ("(1.0 / 0.0)", [0x7FF0000000000000, 0x7FF0000000000000, 0x7FF0000000000000, 0x7FF0000000000000]),
    ("(-1.0 / 0.0)", [0xFFF0000000000000, 0xFFF0000000000000, 0xFFF0000000000000, 0x7FF0000000000000]),
    ("(0.0 / 0.0)", [0x7FF8000000000000, 0x7FF8000000000000, 0x7FF8000000000000, 0x7FF8000000000000]),
];

const FMOD: &[(&str, u64)] = &[
    ("5.5, 2.0", 0x3FF8000000000000),
    ("-5.5, 2.0", 0xBFF8000000000000),
    ("5.5, -2.0", 0x3FF8000000000000),
    ("-5.5, -2.0", 0xBFF8000000000000),
    ("1.0, 3.0", 0x3FF0000000000000),
    ("0.0, 3.0", 0x0000000000000000),
    ("-0.0, 3.0", 0x8000000000000000),
    ("6.0, 3.0", 0x0000000000000000),
    ("-6.0, 3.0", 0x8000000000000000),
    ("1.0e+300, 7.0", 0x3FF0000000000000),
    ("1.0e-300, 1.0e-310", 0x000000002528B400),
    ("123456.789, 0.1", 0x3FB6C8B4395543CA),
    ("5.0e-324, 5.0e-324", 0x0000000000000000),
    ("1.7976931348623157e+308, 5.0e-324", 0x0000000000000000),
    ("100.0, 0.001", 0x3F50624DD2F1847C),
    ("3.0, (1.0 / 0.0)", 0x4008000000000000),
    ("(1.0 / 0.0), 3.0", 0xFFF8000000000000),
    ("3.0, 0.0", 0xFFF8000000000000),
    ("-0.0, 5.0", 0x8000000000000000),
    ("-7.5, 2.5", 0x8000000000000000),
    ("1.0e+22, 3.0", 0x3FF0000000000000),
];

const SIN: &[(&str, u64)] = &[
    ("0.0", 0x0000000000000000), // H(math.sin(0.0))
    ("-0.0", 0x8000000000000000), // H(math.sin(-0.0))
    ("0.5235987755982988", 0x3FDFFFFFFFFFFFFF), // H(math.sin(0.5235987755982988))
    ("-0.5235987755982988", 0xBFDFFFFFFFFFFFFF), // H(math.sin(-0.5235987755982988))
    ("0.7853981633974483", 0x3FE6A09E667F3BCC), // H(math.sin(0.7853981633974483))
    ("1.5707963267948966", 0x3FF0000000000000), // H(math.sin(1.5707963267948966))
    ("-1.5707963267948966", 0xBFF0000000000000), // H(math.sin(-1.5707963267948966))
    ("1.0", 0x3FEAED548F090CEE), // H(math.sin(1.0))
    ("3.141592653589793", 0x3CA1A62633145C07), // H(math.sin(3.141592653589793))
    ("10.0", 0xBFE1689EF5F34F52), // H(math.sin(10.0))
    ("100.0", 0xBFE03425B78C4DB8), // H(math.sin(100.0))
    ("100000.0", 0x3FA24DAA9C527E96), // H(math.sin(100000.0))
    ("0.1", 0x3FB98EAECB8BCB2C), // H(math.sin(0.1))
    ("6.283185307179586", 0xBCB1A62633145C07), // H(math.sin(6.283185307179586))
    ("12345.678", 0xBFE687D5890974A5), // H(math.sin(12345.678))
    ("1000000.0", 0xBFD6664B2568D867), // H(math.sin(1000000.0))
    ("1.0e-05", 0x3EE4F8B588E1E8A2), // H(math.sin(1e-05))
    ("3.0", 0x3FC210386DB6D55B), // H(math.sin(3.0))
    ("-2.5", 0xBFE326AF0DCFCAB1), // H(math.sin(-2.5))
    ("1.5", 0x3FEFEB7A9B2C6D8B), // H(math.sin(1.5))
];

const COS: &[(&str, u64)] = &[
    ("0.0", 0x3FF0000000000000), // H(math.cos(0.0))
    ("-0.0", 0x3FF0000000000000), // H(math.cos(-0.0))
    ("0.5235987755982988", 0x3FEBB67AE8584CAB), // H(math.cos(0.5235987755982988))
    ("-0.5235987755982988", 0x3FEBB67AE8584CAB), // H(math.cos(-0.5235987755982988))
    ("0.7853981633974483", 0x3FE6A09E667F3BCD), // H(math.cos(0.7853981633974483))
    ("1.5707963267948966", 0x3C91A62633145C07), // H(math.cos(1.5707963267948966))
    ("-1.5707963267948966", 0x3C91A62633145C07), // H(math.cos(-1.5707963267948966))
    ("1.0", 0x3FE14A280FB5068C), // H(math.cos(1.0))
    ("3.141592653589793", 0xBFF0000000000000), // H(math.cos(3.141592653589793))
    ("10.0", 0xBFEAD9AC890C6B1F), // H(math.cos(10.0))
    ("100.0", 0x3FEB981DBF665FDF), // H(math.cos(100.0))
    ("100000.0", 0xBFEFFAC3841B3DA7), // H(math.cos(100000.0))
    ("0.1", 0x3FEFD712F9A817C1), // H(math.cos(0.1))
    ("6.283185307179586", 0x3FF0000000000000), // H(math.cos(6.283185307179586))
    ("12345.678", 0x3FE6B94C3BBE24B8), // H(math.cos(12345.678))
    ("1000000.0", 0x3FEDF9DF9906D32C), // H(math.cos(1000000.0))
    ("1.0e-05", 0x3FEFFFFFFFF920C8), // H(math.cos(1e-05))
    ("3.0", 0xBFEFAE04BE85E5D2), // H(math.cos(3.0))
    ("-2.5", 0xBFE9A2F7EF858B7D), // H(math.cos(-2.5))
    ("1.5", 0x3FB21BD54FC5F9A7), // H(math.cos(1.5))
];

const TAN: &[(&str, u64)] = &[
    ("0.0", 0x0000000000000000), // H(math.tan(0.0))
    ("-0.0", 0x8000000000000000), // H(math.tan(-0.0))
    ("0.5235987755982988", 0x3FE279A74590331C), // H(math.tan(0.5235987755982988))
    ("-0.5235987755982988", 0xBFE279A74590331C), // H(math.tan(-0.5235987755982988))
    ("0.7853981633974483", 0x3FEFFFFFFFFFFFFF), // H(math.tan(0.7853981633974483))
    ("1.5707963267948966", 0x434D02967C31CDB5), // H(math.tan(1.5707963267948966))
    ("-1.5707963267948966", 0xC34D02967C31CDB5), // H(math.tan(-1.5707963267948966))
    ("1.0", 0x3FF8EB245CBEE3A6), // H(math.tan(1.0))
    ("3.141592653589793", 0xBCA1A62633145C07), // H(math.tan(3.141592653589793))
    ("10.0", 0x3FE4BF5F34BE3782), // H(math.tan(10.0))
    ("100.0", 0xBFE2CA74D62B5D38), // H(math.tan(100.0))
    ("100000.0", 0xBFA250A9D503313D), // H(math.tan(100000.0))
    ("0.1", 0x3FB9AF8877430B80), // H(math.tan(0.1))
    ("6.283185307179586", 0xBCB1A62633145C07), // H(math.tan(6.283185307179586))
    ("12345.678", 0xBFEFBA5836323A4E), // H(math.tan(12345.678))
    ("1000000.0", 0xBFD7E9768AB734C0), // H(math.tan(1000000.0))
    ("1.0e-05", 0x3EE4F8B588E6698E), // H(math.tan(1e-05))
    ("3.0", 0xBFC23EF71254B86F), // H(math.tan(3.0))
    ("-2.5", 0x3FE7E79B4E00BB15), // H(math.tan(-2.5))
    ("1.5", 0x402C33ED50B88777), // H(math.tan(1.5))
];

const ATAN: &[(&str, u64)] = &[
    ("0.0", 0x0000000000000000), // H(math.atan(0.0))
    ("-0.0", 0x8000000000000000), // H(math.atan(-0.0))
    ("0.5", 0x3FDDAC670561BB4F), // H(math.atan(0.5))
    ("1.0", 0x3FE921FB54442D18), // H(math.atan(1.0))
    ("-1.0", 0xBFE921FB54442D18), // H(math.atan(-1.0))
    ("10000000000.0", 0x3FF921FB543D4DE0), // H(math.atan(10000000000.0))
    ("-10000000000.0", 0xBFF921FB543D4DE0), // H(math.atan(-10000000000.0))
    ("0.1", 0x3FB983E282E2CC4D), // H(math.atan(0.1))
    ("2.5", 0x3FF30B6D796A4DA8), // H(math.atan(2.5))
    ("1.0e-10", 0x3DDB7CDFD9D7BDBB), // H(math.atan(1e-10))
    ("(1.0 / 0.0)", 0x3FF921FB54442D18), // H(math.atan(inf))
    ("(-1.0 / 0.0)", 0xBFF921FB54442D18), // H(math.atan(-inf))
    ("100.0", 0x3FF8F905EB2DEF22), // H(math.atan(100.0))
    ("0.3", 0x3FD2A73A661EAF06), // H(math.atan(0.3))
];

const ATAN2: &[(&str, u64)] = &[
    ("1.0, 1.0", 0x3FE921FB54442D18), // H(math.atan2(1.0, 1.0))
    ("1.0, -1.0", 0x4002D97C7F3321D2), // H(math.atan2(1.0, -1.0))
    ("-1.0, -1.0", 0xC002D97C7F3321D2), // H(math.atan2(-1.0, -1.0))
    ("-1.0, 1.0", 0xBFE921FB54442D18), // H(math.atan2(-1.0, 1.0))
    ("0.0, 1.0", 0x0000000000000000), // H(math.atan2(0.0, 1.0))
    ("-0.0, 1.0", 0x8000000000000000), // H(math.atan2(-0.0, 1.0))
    ("0.0, -1.0", 0x400921FB54442D18), // H(math.atan2(0.0, -1.0))
    ("-0.0, -1.0", 0xC00921FB54442D18), // H(math.atan2(-0.0, -1.0))
    ("0.0, 0.0", 0x0000000000000000), // H(math.atan2(0.0, 0.0))
    ("-0.0, 0.0", 0x8000000000000000), // H(math.atan2(-0.0, 0.0))
    ("0.0, -0.0", 0x400921FB54442D18), // H(math.atan2(0.0, -0.0))
    ("-0.0, -0.0", 0xC00921FB54442D18), // H(math.atan2(-0.0, -0.0))
    ("1.0, 0.0", 0x3FF921FB54442D18), // H(math.atan2(1.0, 0.0))
    ("-1.0, 0.0", 0xBFF921FB54442D18), // H(math.atan2(-1.0, 0.0))
    ("(1.0 / 0.0), (1.0 / 0.0)", 0x3FE921FB54442D18), // H(math.atan2(inf, inf))
    ("(1.0 / 0.0), (-1.0 / 0.0)", 0x4002D97C7F3321D2), // H(math.atan2(inf, -inf))
    ("(-1.0 / 0.0), (1.0 / 0.0)", 0xBFE921FB54442D18), // H(math.atan2(-inf, inf))
    ("(-1.0 / 0.0), (-1.0 / 0.0)", 0xC002D97C7F3321D2), // H(math.atan2(-inf, -inf))
    ("1.0, (1.0 / 0.0)", 0x0000000000000000), // H(math.atan2(1.0, inf))
    ("1.0, (-1.0 / 0.0)", 0x400921FB54442D18), // H(math.atan2(1.0, -inf))
    ("(1.0 / 0.0), 1.0", 0x3FF921FB54442D18), // H(math.atan2(inf, 1.0))
    ("3.0, 4.0", 0x3FE4978FA3269EE1), // H(math.atan2(3.0, 4.0))
    ("-2.5, -0.1", 0xBFF9C5BC055FE183), // H(math.atan2(-2.5, -0.1))
    ("1.0e-300, 1.0e+300", 0x0000000000000000), // H(math.atan2(1e-300, 1e+300))
    ("1.0e+300, 1.0e-300", 0x3FF921FB54442D18), // H(math.atan2(1e+300, 1e-300))
    ("0.7, -0.2", 0x3FFD95E5AC22D08C), // H(math.atan2(0.7, -0.2))
];

const EXP: &[(&str, u64)] = &[
    ("0.0", 0x3FF0000000000000), // H(math.exp(0.0))
    ("-0.0", 0x3FF0000000000000), // H(math.exp(-0.0))
    ("1.0", 0x4005BF0A8B145769), // H(math.exp(1.0))
    ("-1.0", 0x3FD78B56362CEF38), // H(math.exp(-1.0))
    ("10.0", 0x40D5829DCF950560), // H(math.exp(10.0))
    ("-745.0", 0x0000000000000001), // H(math.exp(-745.0))
    ("710.0", 0x7FF0000000000000), // H(math.exp(710.0))
    ("709.0", 0x7FDD422D2BE5DC9B), // H(math.exp(709.0))
    ("1.0e-10", 0x3FF000000006DF38), // H(math.exp(1e-10))
    ("0.5", 0x3FFA61298E1E069C), // H(math.exp(0.5))
    ("-20.0", 0x3E21B48655F37267), // H(math.exp(-20.0))
    ("700.0", 0x7F0D945DF4F8EC8E), // H(math.exp(700.0))
    ("-708.0", 0x0017C8AB2288C9AB), // H(math.exp(-708.0))
    ("-744.0", 0x0000000000000002), // H(math.exp(-744.0))
    ("709.782712893384", 0x7FEFFFFFFFFFFF2A), // H(math.exp(709.782712893384))
    ("0.34", 0x3FF67AAA532108BD), // H(math.exp(0.34))
    ("2.5", 0x40285D6FD931E0BB), // H(math.exp(2.5))
    ("-1.0e-07", 0x3FEFFFFFCA501AF8), // H(math.exp(-1e-07))
    ("5.0", 0x40628D389970338F), // H(math.exp(5.0))
    ("-5.0e-324", 0x3FF0000000000000), // H(math.exp(-5e-324))
];

const LOG: &[(&str, u64)] = &[
    ("1.0", 0x0000000000000000), // H(math.log(1.0))
    ("2.0", 0x3FE62E42FEFA39EF), // H(math.log(2.0))
    ("10.0", 0x40026BB1BBB55516), // H(math.log(10.0))
    ("0.5", 0xBFE62E42FEFA39EF), // H(math.log(0.5))
    ("1.0e-300", 0xC085963447F87FB5), // H(math.log(1e-300))
    ("1.0e+300", 0x4085963447F87FB5), // H(math.log(1e+300))
    ("0.0", 0xFFF0000000000000), // H(math.log(0.0))
    ("-0.0", 0xFFF0000000000000), // H(math.log(-0.0))
    ("-1.0", 0x7FF8000000000000), // H(math.log(-1.0))
    ("(1.0 / 0.0)", 0x7FF0000000000000), // H(math.log(inf))
    ("(0.0 / 0.0)", 0x7FF8000000000000), // H(math.log(nan))
    ("5.0e-324", 0xC0874385446D71C3), // H(math.log(5e-324))
    ("1.0000001", 0x3E7AD7F2847B6492), // H(math.log(1.0000001))
    ("0.9999999", 0xBE7AD7F2B1049B9F), // H(math.log(0.9999999))
    ("2.718281828459045", 0x3FF0000000000000), // H(math.log(2.718281828459045))
    ("3.0", 0x3FF193EA7AAD030B), // H(math.log(3.0))
    ("100.0", 0x40126BB1BBB55516), // H(math.log(100.0))
    ("0.001", 0xC01BA18A998FFFA0), // H(math.log(0.001))
];

const TANH: &[(&str, u64)] = &[
    ("20.0", 0x3FF0000000000000), // H(math.tanh(20.0))
    ("-20.0", 0xBFF0000000000000), // H(math.tanh(-20.0))
    ("0.5", 0x3FDD9353D7568AF3), // H(math.tanh(0.5))
    ("1.0", 0x3FE85EFAB514F394), // H(math.tanh(1.0))
    ("-1.0", 0xBFE85EFAB514F394), // H(math.tanh(-1.0))
    ("-1.0e-05", 0xBEE4F8B588E06854), // H(math.tanh(-1e-05))
    ("2.5", 0x3FEF9258260A71C2), // H(math.tanh(2.5))
    ("0.0", 0x0000000000000000), // H(math.tanh(0.0))
    ("-0.0", 0x8000000000000000), // H(math.tanh(-0.0))
    ("0.1", 0x3FB983D7795F413A), // H(math.tanh(0.1))
    ("0.01", 0x3F847AB48AE4595E), // H(math.tanh(0.01))
    ("3.0", 0x3FEFD77D111A0B00), // H(math.tanh(3.0))
    ("-0.3", 0xBFD2A4DDA7D914FA), // H(math.tanh(-0.3))
    ("40.0", 0x3FF0000000000000), // H(math.tanh(40.0))
    ("1.0e-20", 0x3BC79CA10C924223), // H(math.tanh(1e-20))
    ("0.8", 0x3FE53FCA0A748A42), // H(math.tanh(0.8))
];

// ------------------------------------------------------------------------------------------------ tests: math

#[test]
fn math_basics() {
    // floor / ceil / trunc / f64_abs: exact (Cref).
    let mut body = String::new();
    for (x, _) in ROUND {
        body += &format!("    emit(floor({x}))\n    emit(ceil({x}))\n    emit(trunc({x}))\n    emit(f64_abs({x}))\n");
    }
    let dir = project("basics", &prog("math", "", &body));
    let got = words_of(&run_both(&dir));
    assert_eq!(got.len(), ROUND.len() * 4);
    for (i, (x, want)) in ROUND.iter().enumerate() {
        for (j, name) in ["floor", "ceil", "trunc", "f64_abs"].iter().enumerate() {
            assert_near(&format!("{name}({x})"), got[i * 4 + j], want[j], 0);
        }
    }
    // fmod: exact (Cref).
    check_table("fmod", "math", "fmod", FMOD, 0);
    // PI and sqrt.
    let dir = project("pi", &prog("math", "", "    emit(PI)\n    emit(sqrt(2.0))\n    emit(sqrt(-1.0))\n    emit(sqrt(0.0))"));
    let got = words_of(&run_both(&dir));
    // H(math.pi) H(math.sqrt(2.0))
    assert_eq!(got[0], 0x400921FB54442D18);
    assert_eq!(got[1], 0x3FF6A09E667F3BCD);
    assert!(is_nan(got[2]));
    assert_eq!(got[3], 0);
}

#[test]
fn math_trig() {
    check_table("sin", "math", "sin", SIN, MAX_ULP);
    check_table("cos", "math", "cos", COS, MAX_ULP);
    check_table("tan", "math", "tan", TAN, MAX_ULP);
    check_table("atan", "math", "atan", ATAN, MAX_ULP);
    check_table("atan2", "math", "atan2", ATAN2, MAX_ULP);
}

#[test]
fn math_exp_log_tanh() {
    check_table("exp", "math", "exp", EXP, MAX_ULP);
    check_table("log", "math", "log", LOG, MAX_ULP);
    check_table("tanh", "math", "tanh", TANH, MAX_ULP);
}

#[test]
fn math_args_beyond_reduction_are_nan() {
    // The argument reduction is Cody-Waite (no Payne-Hanek): |x| >= 2^20 * pi/2 (about 1.65e6) gives NaN, which is
    // documented, never a wrong finite number. Infinity and NaN give NaN as in C.
    let body = "    emit(sin(1.0e7))\n    emit(cos(1.0e300))\n    emit(tan(-5.0e6))\n    emit(sin(1.0 / 0.0))\n    emit(cos(0.0 / 0.0))";
    let dir = project("far", &prog("math", "", body));
    for (i, w) in words_of(&run_both(&dir)).iter().enumerate() {
        assert!(is_nan(*w), "word {i}: {w:#018x}");
    }
}

#[test]
fn pow_int_exact() {
    // Exact cases: powers of two and small integers are exact in binary64; x^2 is the same single multiplication
    // as x * x; a negative exponent is 1 / x^|n|.
    // H(2.0**10) H(0.1*0.1) H(3.0**5) H(1/2.0**3) H(0.5**-4) H((-2.0)**3) H(7.5**0) H(10.0**22) H(1.5**-1) H(2.0**-1000)
    let body = "    let x: f64 = 0.1\n    emit(pow_int(2.0, 10))\n    emit(pow_int(x, 2))\n    emit(x * x)\n    emit(pow_int(3.0, 5))\n    emit(pow_int(2.0, -3))\n    \
        emit(pow_int(0.5, -4))\n    emit(pow_int(-2.0, 3))\n    emit(pow_int(7.5, 0))\n    emit(pow_int(10.0, 22))\n    emit(pow_int(1.5, -1))\n    emit(pow_int(2.0, -1000))\n    \
        emit(pow_int(2.0, 1024))\n    emit(pow_int(0.0, -1))\n    emit(pow_int(0.0, 3))\n    emit(pow_int(-0.0, 3))\n    emit(pow_int(-0.0, 2))";
    let dir = project("powint", &prog("math", "", body));
    let g = words_of(&run_both(&dir));
    let want: [u64; 16] = [
        0x4090000000000000, // 1024.0
        0x3F847AE147AE147C, // H(0.1*0.1) = 0.010000000000000002
        0x3F847AE147AE147C, // the same single multiplication
        0x406E600000000000, // 243.0
        0x3FC0000000000000, // 0.125
        0x4030000000000000, // 16.0
        0xC020000000000000, // -8.0
        0x3FF0000000000000, // 1.0
        0x4480F0CF064DD592, // 1e22 is exact in binary64
        0x3FE5555555555555, // H(1/1.5)
        0x0170000000000000, // 2^-1000 (exponent field 1023 - 1000 = 23)
        0x7FF0000000000000, // 2^1024 overflows to +inf
        0x7FF0000000000000, // 1 / 0.0
        0,                  // 0.0^3
        0x8000000000000000, // (-0.0)^3
        0,                  // (-0.0)^2
    ];
    assert_eq!(g, want);
}

// ------------------------------------------------------------------------------------------------ tests: fmt_f64

/// The text printed by a program that formats each row and prints it followed by `\n`.
const FMT_EXTRA: &str = "static out: [u8; 1500]\n\nfn show(n: u64) -> u64 {\n    syscall(1, 1, &out[0], n)\n    syscall(1, 1, \"\\n\", 1)\n    return 0\n}\n";

fn fmt_lines(tag: &str, calls: &[String]) -> Vec<String> {
    let body: String = calls.iter().map(|c| format!("    show({c})\n")).collect();
    let dir = project(tag, &prog("fmt_f64", FMT_EXTRA, &body));
    String::from_utf8(run_both(&dir)).unwrap().lines().map(|s| s.to_string()).collect()
}

#[test]
fn fixed_matches_printf() {
    // Every expected string: python3 -c "print(format(X, '.Nf'))", and glibc `snprintf("%.*f", N, X)` (through
    // ctypes in the same run) gave the same text for every finite row.
    let rows: &[(&str, u64, &str)] = &[
        ("0.125", 2, "0.12"),
        ("2.675", 2, "2.67"),
        ("-0.0", 2, "-0.00"),
        ("1.0e+21", 2, "1000000000000000000000.00"),
        ("(1.0 / 0.0)", 2, "inf"),
        ("(-1.0 / 0.0)", 2, "-inf"),
        ("(0.0 / 0.0)", 2, "nan"),
        ("0.1", 20, "0.10000000000000000555"),
        ("0.5", 0, "0"),
        ("1.5", 0, "2"),
        ("2.5", 0, "2"),
        ("-0.5", 0, "-0"),
        ("-0.001", 2, "-0.00"),
        ("123456789.12345679", 6, "123456789.123457"),
        ("5.0e-324", 3, "0.000"),
        ("1.7976931348623157e+308", 0, "179769313486231570814527423731704356798070567525844996598917476803157260780028538760589558632766878171540458953514382464234321326889464182768467546703537516986049910576551282076245490090389328944075868508455133942304583236903222948165808559332123348274797826204144723168738177180919299881250404026184124858368"),
        ("0.999", 2, "1.00"),
        ("99.5", 0, "100"),
        ("9.995", 2, "9.99"),
        ("1.0e-07", 10, "0.0000001000"),
        ("0.0", 3, "0.000"),
        ("3.14159", 0, "3"),
        ("1.0", 6, "1.000000"),
        ("-1234.5678", 3, "-1234.568"),
        ("0.3", 17, "0.29999999999999999"),
        ("1.0e+22", 0, "10000000000000000000000"),
        ("123456.789", 1, "123456.8"),
        ("2.5e-05", 5, "0.00003"),
        ("0.000123456", 4, "0.0001"),
        ("4.35", 1, "4.3"),
        ("0.045", 2, "0.04"),
        ("1.005", 2, "1.00"),
        ("1000000000000000.2", 3, "1000000000000000.250"),
        ("0.9999995", 6, "1.000000"),
        ("0.05", 1, "0.1"),
        ("7.0", 2, "7.00"),
        ("-99.995", 2, "-100.00"),
        ("1.0e+100", 0, "10000000000000000159028911097599180468360808563945281389781327557747838772170381060813469985856815104"),
    ];
    let calls: Vec<String> = rows.iter().map(|(x, d, _)| format!("f64_to_fixed({x}, {d}, &out[0])")).collect();
    let got = fmt_lines("fixed", &calls);
    assert_eq!(got.len(), rows.len());
    for ((x, d, want), g) in rows.iter().zip(&got) {
        assert_eq!(g, want, "f64_to_fixed({x}, {d})");
    }
}

#[test]
fn fixed_sign_flag_and_width() {
    // `+` flag: python3 -c "print(format(X, '+.Nf'))" (glibc "%+.*f" agrees on the finite rows).
    let plus: &[(&str, u64, &str)] = &[
        ("0.5", 3, "+0.500"),
        ("-0.5", 3, "-0.500"),
        ("0.0", 3, "+0.000"),
        ("-0.0", 1, "-0.0"),
        ("(1.0 / 0.0)", 2, "+inf"),
        ("(0.0 / 0.0)", 2, "+nan"),
        ("1234.5", 0, "+1234"),
        ("2.5", 0, "+2"),
        ("-1.0e-09", 4, "-0.0000"),
    ];
    let mut calls: Vec<String> = plus.iter().map(|(x, d, _)| format!("f64_to_fixed_plus({x}, {d}, &out[0])")).collect();
    // Width and flag together: python3 -c "print(format(X, '[+]W.Nf'))".
    let wide: &[(&str, u64, u64, bool, &str)] = &[
        ("0.5", 3, 8, true, "  +0.500"),
        ("-12.25", 2, 10, false, "    -12.25"),
        ("1.0", 0, 1, false, "1"),
        ("1234.567", 2, 3, false, "1234.57"),
        ("0.0", 2, 7, false, "   0.00"),
        ("3.14159", 4, 12, true, "     +3.1416"),
    ];
    calls.extend(wide.iter().map(|(x, d, w, p, _)| format!("f64_fmt({x}, {d}, {w}, {}, &out[0])", *p as u64)));
    // f64_pad_left on its own: the text "ab" (2 bytes) to width 5 and to width 1.
    calls.push("pad_demo(5)".to_string());
    calls.push("pad_demo(1)".to_string());
    let extra = format!("{FMT_EXTRA}\nfn pad_demo(w: u64) -> u64 {{\n    out[0] = 97\n    out[1] = 98\n    return f64_pad_left(&out[0], 2, w)\n}}\n");
    let body: String = calls.iter().map(|c| format!("    show({c})\n")).collect();
    let dir = project("fixed_plus", &prog("fmt_f64", &extra, &body));
    let got: Vec<String> = String::from_utf8(run_both(&dir)).unwrap().lines().map(|s| s.to_string()).collect();
    let mut want: Vec<String> = plus.iter().map(|r| r.2.to_string()).collect();
    want.extend(wide.iter().map(|r| r.4.to_string()));
    want.push("   ab".into());
    want.push("ab".into());
    assert_eq!(got, want);
}

#[test]
fn fixed_nul_terminates_and_returns_length() {
    // The result is NUL-terminated like every text library function, and the return value is the length.
    let body = "    out[8] = 90\n    let n: u64 = f64_to_fixed(-1.25, 3, &out[0])\n    emit(n)\n    emit(out[n])\n    emit(out[0])";
    let dir = project("fixed_nul", &prog("fmt_f64", "static out: [u8; 1500]\n", body));
    // "-1.250" is 6 bytes; out[6] is the NUL; out[0] is '-' = 45.
    assert_eq!(words_of(&run_both(&dir)), vec![6, 0, 45]);
}

// ------------------------------------------------------------------------------------------------ tests: mt19937

#[test]
fn mt19937_python_seed_42() {
    // python3 -c "import random,struct;random.seed(42);print([struct.pack('>d',random.random()).hex() for _ in range(5)])"
    let body = "    let m: Mt\n    mt_seed_u32(&m, 42)\n    emit(mt_random(&m))\n    emit(mt_random(&m))\n    emit(mt_random(&m))\n    emit(mt_random(&m))\n    emit(mt_random(&m))\n    \
        mt_seed_u32(&m, 42)\n    emit(mt_uniform(&m, -1.0, 1.0))\n    emit(mt_uniform(&m, -1.0, 1.0))\n    emit(mt_uniform(&m, -1.0, 1.0))\n    emit(mt_uniform(&m, -1.0, 1.0))\n    emit(mt_uniform(&m, -1.0, 1.0))";
    let dir = project("mt42", &prog("mt19937", "", body));
    let want: [u64; 10] = [
        0x3FE4762F307200C5, 0x3F999C6B5EEB2060, 0x3FD19A1491F589DC, 0x3FCC922B623B8C1C, 0x3FE7912C1468F47E,
        // random.seed(42); [random.uniform(-1, 1) for _ in range(5)], the same `H`
        0x3FD1D8BCC1C80314, 0xBFEE66394A114DFA, 0xBFDCCBD6DC14EC48, 0xBFE1B6EA4EE239F2, 0x3FDE44B051A3D1F8,
    ];
    assert_eq!(words_of(&run_both(&dir)), want);
}

#[test]
fn mt19937_other_seeds_and_refill() {
    // Seeds 0, 12345 and 2^32-1 (one-word keys), the 5 first values, and the values number 624, 625, 1248 and 1300
    // (the generator refills its 624-word state at 625 and 1249), and uniform(2.5, 10) after seed 7:
    // python3 -c "import random,struct; random.seed(S); v=[random.random() for _ in range(1300)]; print(v[0:5], v[623], v[624], v[1247], v[1299])"
    let body = "    let m: Mt\n    let s: [u64; 3]\n    s[0] = 0\n    s[1] = 12345\n    s[2] = 4294967295\n    for k in 0..3 {\n        mt_seed_u32(&m, s[k] as u32)\n        for i in 0..1300 {\n            let v: f64 = mt_random(&m)\n            if i < 5 || i == 623 || i == 624 || i == 1247 || i == 1299 {\n                emit(v)\n            }\n        }\n    }\n    \
        mt_seed_u32(&m, 7)\n    emit(mt_uniform(&m, 2.5, 10.0))\n    emit(mt_uniform(&m, 2.5, 10.0))\n    emit(mt_uniform(&m, 2.5, 10.0))";
    let dir = project("mtseeds", &prog("mt19937", "", body));
    let want: [u64; 30] = [
        // seed 0
        0x3FEB0580F98A7DBE, 0x3FE84129978F9C1A, 0x3FDAEAA51052E978, 0x3FD092178FB945A6, 0x3FE05C5CCDF19707,
        0x3FE0A27B2089A588, 0x3FE25E0F16179D09, 0x3FC1A9EA262F2528, 0x3FA8F185C93AB0F0,
        // seed 12345
        0x3FDAA9E665DC8A18, 0x3F84D392D1F6F840, 0x3FEA68177B361DE3, 0x3FD31CEA56D752C4, 0x3FD7940E9F744B88,
        0x3FE5508DF4269B03, 0x3FC25317D5F8C440, 0x3FDCEDC71B1B98A8, 0x3FEEBFE38402BCCB,
        // seed 4294967295
        0x3FE454D9227A7013, 0x3FCA0274A3720BF8, 0x3FE36F8C1616EF77, 0x3FD2A53DC4D30C46, 0x3FD5C30407B15D96,
        0x3FB853539AD85540, 0x3FCAD99331D90998, 0x3FDFB3E8D5522D62, 0x3FC072484864B0DC,
        // seed 7: random.uniform(2.5, 10) x 3
        0x4013B7091F4DF364, 0x400D0D0B16760FA4, 0x401D872D3FAE5ADF,
    ];
    let got = words_of(&run_both(&dir));
    assert_eq!(got, want);
}

// ------------------------------------------------------------------------------------------------ tests: the rest

#[test]
fn f64_condition_is_a_diagnostic() {
    let cases = [
        ("if", "    let x: f64 = 1.5\n    if x {\n        return 1\n    }"),
        ("else_if", "    let x: f64 = 1.5\n    let n: u64 = 1\n    if n == 0 {\n        return 2\n    } else if x {\n        return 1\n    }"),
        ("while", "    let x: f64 = 1.5\n    while x {\n        x = x - 1.0\n    }"),
        ("call", "    if fsqrt(4.0) {\n        return 1\n    }"),
    ];
    for (tag, body) in cases {
        let dir = project(&format!("cond_{tag}"), &format!("@sys\nfn main() -> u64 {{\n{body}\n    return 0\n}}\n"));
        let o = uncle(&["compile", dir.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(2), "a diagnostic was expected for `{tag}`: {}", out(&o));
        assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
        assert!(!dir.join("target/p").exists(), "no output may be written on a diagnostic");
        let err = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(err.starts_with("error[E0045]"), "E0045 was expected for `{tag}`: {err}");
        for f in ["condition", "f64", "!= 0.0"] {
            assert!(err.contains(f), "the message for `{tag}` must contain `{f}`: {err}");
        }
    }
    // A comparison is still a fine condition, and so is an integer.
    let dir = project("cond_ok", "@sys\nfn main() -> u64 {\n    let x: f64 = 1.5\n    let n: u64 = 2\n    if x != 0.0 {\n        if n {\n            return 0\n        }\n    }\n    return 1\n}\n");
    let o = uncle(&["run", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", out(&o));
}

#[test]
fn unused_libs_change_nothing() {
    // A program that does not `use` math / fmt_f64 / mt19937 compiles to the same bytes whether or not the three
    // files exist in the library tier.
    let main = "@sys\nuse text, io\n\nfn main() -> u64 {\n    print(\"hello\")\n    newline()\n    return 0\n}\n";
    let full = common::packages();
    let home = temp_dir("lib_without");
    std::fs::create_dir_all(home.join("lib")).unwrap();
    for e in std::fs::read_dir(full.join("lib")).unwrap() {
        let p = e.unwrap().path();
        let name = p.file_name().unwrap().to_str().unwrap().to_string();
        if p.is_file() && !["math.erkin", "fmt_f64.erkin", "mt19937.erkin"].contains(&name.as_str()) {
            std::fs::copy(&p, home.join("lib").join(&name)).unwrap();
        }
    }
    std::fs::create_dir_all(home.join("contracts")).unwrap();
    for e in std::fs::read_dir(full.join("contracts")).unwrap() {
        let p = e.unwrap().path();
        if p.is_file() {
            std::fs::copy(&p, home.join("contracts").join(p.file_name().unwrap())).unwrap();
        }
    }
    {
        let target = "x86_64-linux-elf"; // `compile` writes machine code only; the vm target has no output file
        let mut bins = Vec::new();
        for (i, h) in [full.clone(), home.clone()].iter().enumerate() {
            let dir = project(&format!("unused{i}"), main);
            let o = uncle_with_home(h, &["compile", dir.to_str().unwrap(), "with", &format!("target:{target}")]);
            assert_eq!(o.status.code(), Some(0), "{}", out(&o));
            bins.push(std::fs::read(dir.join("target/p")).unwrap());
        }
        assert!(!bins[0].is_empty());
        assert_eq!(bins[0], bins[1], "the three new libraries must not change a program that does not use them ({target})");
    }
}
