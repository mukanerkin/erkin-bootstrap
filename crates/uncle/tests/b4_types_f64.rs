//! Stage 4, task 2: the `f64` type in the `types` contract (`docs/superpowers/specs/b4-decimals.md` §2.2).
//!
//! Every program prints 8-byte little-endian words to stdout and runs on both targets (native SSE2 and the
//! `vm`), which must agree byte for byte, NaNs included. Expected bit patterns come from the IEEE 754 tables /
//! Python `struct` (`float(int)` and literals are correctly rounded there), never from uncle's own output.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn temp_dir(tag: &str) -> PathBuf {
    // The counter keeps apart the directories of two tests that pick the same tag.
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("uncle-b4f64-{}-{}-{}", std::process::id(), n, tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::canonicalize(d).unwrap()
}

fn out(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

/// A project named `p` (layer `sys`, contracts `[types, while, for]`) with the given files under `src/`.
fn project(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = temp_dir(tag).join("p");
    let cfg = "layer = sys\ntarget = x86_64-linux-elf\nprofile = none\ncontracts = [types, while, for]\n".to_string();
    let mut all = vec![("src/config.erkin".to_string(), cfg)];
    all.extend(files.iter().map(|(a, b)| (a.to_string(), b.to_string())));
    for (name, content) in all {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    dir
}

fn uncle(args: &[&str]) -> Output {
    let contracts = std::fs::canonicalize(root().join("contracts")).unwrap();
    Command::new(env!("CARGO_BIN_EXE_uncle"))
        .env("UNCLE_CONTRACTS_DIR", contracts)
        .env("ERKIN_HOME", temp_dir("home"))
        .env("UNCLE_LIB_DIR", temp_dir("lib"))
        .args(args)
        .output()
        .unwrap()
}

/// A typed `@sys` program: `emit(v)` prints one 8-byte word; `extra` is more top-level code; `body` is `main`.
fn prog(extra: &str, body: &str) -> String {
    format!(
        "@sys\nstatic buf[8]\n\nfn emit(v: word) -> u64 {{\n    store64(buf, v)\n    syscall(1, 1, buf, 8)\n    return 0\n}}\n\n{extra}\nfn main() -> u64 {{\n{body}\n    return 0\n}}\n"
    )
}

/// Runs on both targets: no diagnostic, same exit code and stdout. Returns the printed words.
fn words_both_targets(dir: &Path) -> Vec<u64> {
    let d = dir.to_str().unwrap();
    let mk = uncle(&["run", d]);
    let vm = uncle(&["run", d, "with", "target:vm"]);
    assert!(mk.stderr.is_empty() && vm.stderr.is_empty(), "no diagnostic was expected:\n{}\n{}", out(&mk), out(&vm));
    assert_eq!((mk.status.code(), &mk.stdout), (vm.status.code(), &vm.stdout), "both targets must give the same result");
    assert_eq!(mk.status.code(), Some(0), "exit code: {}", out(&mk));
    assert_eq!(mk.stdout.len() % 8, 0, "stdout must be whole words");
    mk.stdout.chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect()
}

/// Builds the program, runs it on both targets and compares the printed words with `want`.
fn expect(tag: &str, extra: &str, body: &str, want: &[u64]) {
    let d = project(tag, &[("src/p.erkin", &prog(extra, body))]);
    let got = words_both_targets(&d);
    assert_eq!(got.len(), want.len(), "one word per `emit`: {got:#x?}");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert_eq!(g, w, "word {i}: got {g:#018x}, want {w:#018x}");
    }
}

/// The build must give an E0045 diagnostic (exit 2, empty stdout, no output written) whose message contains
/// every fragment. Returns stderr.
fn diagnosed_with(tag: &str, extra: &str, body: &str, fragments: &[&str]) -> String {
    let dir = project(tag, &[("src/p.erkin", &prog(extra, body))]);
    let o = uncle(&["compile", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected for `{body}`: {}", out(&o));
    assert!(o.stdout.is_empty(), "stdout must be empty on a diagnostic: {}", out(&o));
    assert!(!dir.join("target/p").exists(), "no output may be written on a diagnostic");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(err.starts_with("error[E0045]"), "E0045 was expected for `{body}`: {err}");
    for f in fragments {
        assert!(err.contains(f), "the message for `{body}` must contain `{f}`: {err}");
    }
    err
}

const NAN: u64 = 0xFFF8_0000_0000_0000;

#[test]
fn f64_arith_translates() {
    let extra = "fn hyp(a: f64, b: f64) -> f64 {\n    return fsqrt(a * a + b * b)\n}\n";
    expect(
        "arith",
        extra,
        "    let x: f64 = 1.5\n    let y = x * 2.0 - 0.5\n    emit(y)\n    emit(x + 0.25)\n    emit(x / 4.0)\n    emit(hyp(3.0, 4.0))\n    emit(2.0 + 3.0 * 4.0)",
        &[
            0x4004_0000_0000_0000, // 2.5
            0x3FFC_0000_0000_0000, // 1.75
            0x3FD8_0000_0000_0000, // 0.375
            0x4014_0000_0000_0000, // 5.0
            0x402C_0000_0000_0000, // 14.0
        ],
    );
}

#[test]
fn int_literal_in_f64_context() {
    expect(
        "intlit",
        "",
        "    let x: f64 = 2\n    let y: f64 = -3\n    let z: f64 = 9007199254740992\n    emit(x)\n    emit(y)\n    emit(z)\n    emit(x + 1)\n    emit(1 - x)\n    emit(0 - 0)",
        &[
            0x4000_0000_0000_0000, // 2.0
            0xC008_0000_0000_0000, // -3.0
            0x4340_0000_0000_0000, // 2^53
            0x4008_0000_0000_0000, // 3.0
            0xBFF0_0000_0000_0000, // -1.0
            0,
        ],
    );
    diagnosed_with("intlit_big", "", "    let x: f64 = 9007199254740993\n    emit(x)", &["9007199254740993", "f64"]);
    diagnosed_with("intlit_neg_big", "", "    let x: f64 = -9007199254740993\n    emit(x)", &["9007199254740993", "f64"]);
    // Only a literal converts: the result of a comparison does not.
    diagnosed_with("cmp_to_f64", "", "    let x: f64 = 1 < 2\n    emit(x)", &["f64"]);
}

#[test]
fn float_literal_in_int_context() {
    diagnosed_with("flit_u64", "", "    let n: u64 = 1.5\n    emit(n)", &["f64", "u64"]);
    diagnosed_with("flit_arg", "fn f(a: u32) -> u32 {\n    return a\n}\n", "    emit(f(2.5))", &["f64", "u32"]);
    diagnosed_with("flit_mix", "", "    let n: u64 = 2\n    emit(n + 1.5)", &["u64", "f64"]);
}

#[test]
fn no_implicit_int_f64() {
    diagnosed_with("n_to_f", "", "    let n: u64 = 7\n    let x: f64 = n\n    emit(x)", &["u64", "f64", "as f64"]);
    diagnosed_with("f_to_n", "", "    let x: f64 = 1.0\n    let n: u64 = x\n    emit(n)", &["f64", "u64", "as u64"]);
    diagnosed_with("i_plus_f", "", "    let n: i32 = 7\n    let x: f64 = 1.0\n    emit(n + x)", &["i32", "f64"]);
    diagnosed_with("n_lt_f", "", "    let n: u8 = 7\n    let x: f64 = 1.0\n    emit(n < x)", &["u8", "f64"]);
    diagnosed_with("arg", "fn f(a: f64) -> f64 {\n    return a\n}\n", "    let n: u64 = 3\n    emit(f(n))", &["u64", "f64", "as f64"]);
    // `f64 → word` is implicit like every type; `word → f64` only in `@metal`.
    expect("f_to_word", "", "    let x: f64 = 1.5\n    let w: word = x\n    emit(w)", &[0x3FF8_0000_0000_0000]);
    diagnosed_with("word_to_f", "", "    let w: word = 0x3FF8000000000000\n    let x: f64 = w\n    emit(x)", &["word", "f64"]);
    let metal = "@metal\nstatic buf[8]\n\nfn main() {\n    let w: word = 0x3FF8000000000000\n    let x: f64 = w\n    store64(buf, x * 2.0)\n    syscall(1, 1, buf, 8)\n    return 0\n}\n";
    let d = project("metal", &[("src/p.erkin", metal)]);
    assert_eq!(words_both_targets(&d), vec![0x4008_0000_0000_0000], "in @metal a word is reinterpreted as f64");
}

#[test]
fn unary_minus_flips_sign() {
    expect(
        "neg",
        "",
        "    let x: f64 = 1.5\n    let z: f64 = 0.0\n    let n: f64 = 0.0 / 0.0\n    emit(-x)\n    emit(-z)\n    emit(-(-z))\n    emit(-n)\n    emit(-1.5)\n    emit(-0.0)\n    emit(-(-x))",
        &[
            0xBFF8_0000_0000_0000, // -1.5
            0x8000_0000_0000_0000, // -0.0
            0,                     // 0.0 again
            0x7FF8_0000_0000_0000, // the default NaN with its sign flipped
            0xBFF8_0000_0000_0000, // the literal -1.5
            0x8000_0000_0000_0000, // the literal -0.0
            0x3FF8_0000_0000_0000, // 1.5
        ],
    );
}

#[test]
fn comparisons_and_not_equal_nan() {
    // a = 1.0, b = 2.0: a<b a<=b a>b a>=b a==b a!=b, then the same with the sides swapped, then a with itself.
    let body = "    let a: f64 = 1.0\n    let b: f64 = 2.0\n    let n: f64 = 0.0 / 0.0\n    let z: f64 = 0.0\n    let m: f64 = -0.0\n    \
        emit(a < b)\n    emit(a <= b)\n    emit(a > b)\n    emit(a >= b)\n    emit(a == b)\n    emit(a != b)\n    \
        emit(b < a)\n    emit(b <= a)\n    emit(b > a)\n    emit(b >= a)\n    emit(b == a)\n    emit(b != a)\n    \
        emit(a < a)\n    emit(a <= a)\n    emit(a > a)\n    emit(a >= a)\n    emit(a == a)\n    emit(a != a)\n    \
        emit(n == n)\n    emit(n != n)\n    emit(n < n)\n    emit(n <= n)\n    emit(n > n)\n    emit(n >= n)\n    \
        emit(n < a)\n    emit(a < n)\n    emit(n > a)\n    emit(a >= n)\n    emit(n != a)\n    emit(a == n)\n    \
        emit(z == m)\n    emit(z != m)\n    emit(m < z)\n    emit(a < 2)\n    emit(1 < b)";
    let want: Vec<u64> = vec![
        1, 1, 0, 0, 0, 1, // a vs b
        0, 0, 1, 1, 0, 1, // b vs a
        0, 1, 0, 1, 1, 0, // a vs a
        0, 1, 0, 0, 0, 0, // NaN vs NaN: only != is 1
        0, 0, 0, 0, 1, 0, // NaN vs a: every ordered comparison and == is 0, != is 1
        1, 0, 0, // +0.0 == -0.0, -0.0 < 0.0 is false
        1, 1, // literals converted to f64
    ];
    expect("cmp", "", body, &want);
}

#[test]
fn bad_ops_on_f64() {
    let ops = [
        ("%", "    emit(x % y)"),
        ("&", "    emit(x & y)"),
        ("|", "    emit(x | y)"),
        ("^", "    emit(x ^ y)"),
        ("~", "    emit(~x)"),
        ("<<", "    emit(x << 1)"),
        (">>", "    emit(x >> 1)"),
        ("<<", "    emit(1 << x)"),
        ("&&", "    emit(x && y)"),
        ("||", "    emit(1 || y)"),
        ("%", "    emit(x % 2)"),
    ];
    for (i, (op, stmt)) in ops.iter().enumerate() {
        let body = format!("    let x: f64 = 1.5\n    let y: f64 = 2.5\n{stmt}");
        let err = diagnosed_with(&format!("op{i}"), "", &body, &["f64"]);
        assert!(err.contains(&format!("`{op}`")), "the message must name the operator `{op}`: {err}");
    }
}

#[test]
fn as_conversions() {
    let body = "    let a: i64 = -3\n    let b: f64 = 2.9\n    let c: f64 = -2.5\n    let s: u64 = 1 << 63\n    let t: u64 = 0xFFFFFFFFFFFFFFFF\n    \
        let n: f64 = 0.0 / 0.0\n    let big: f64 = 1.0e30\n    let u: u64 = 0x8000000000000401\n    let v: u64 = 0x8000000000000400\n    let w: u64 = 0x8000000000000C00\n    \
        emit(a as f64)\n    emit(b as u8)\n    emit(c as i64)\n    emit(s as f64)\n    emit(t as f64)\n    emit(u as f64)\n    emit(v as f64)\n    emit(w as f64)\n    \
        emit(5 as f64)\n    emit((1 << 63) as f64)\n    emit(300.7 as u8)\n    emit(n as i64)\n    emit(big as i64)\n    emit(b as f64)\n    emit(3 as u8 as f64)\n    \
        emit(-2.5 as i64)\n    emit(0x8000000000000401 as f64)\n    emit((7 as u32) as f64 * 2.0)\n    emit((-1 as i8) as f64)";
    let want: Vec<u64> = vec![
        0xC008_0000_0000_0000, // (-3 as i64) as f64 = -3.0
        2,                     // 2.9 as u8
        0xFFFF_FFFF_FFFF_FFFE, // -2.5 as i64 = -2
        0x43E0_0000_0000_0000, // 2^63
        0x43F0_0000_0000_0000, // 2^64 - 1 rounds to 2^64
        0x43E0_0000_0000_0001, // 2^63 + 1025 is above the tie: rounds up (needs the sticky bit)
        0x43E0_0000_0000_0000, // 2^63 + 1024 is the tie: to even, down
        0x43E0_0000_0000_0002, // 2^63 + 3072 is the tie: to even, up
        0x4014_0000_0000_0000, // 5 as f64
        0x43E0_0000_0000_0000, // (1 << 63) as f64
        44,                    // 300.7 as u8 = 300 & 255
        0x8000_0000_0000_0000, // NaN as i64: the x86 indefinite value
        0x8000_0000_0000_0000, // 1e30 as i64: out of range, the same value
        0x4007_3333_3333_3333, // 2.9
        0x4008_0000_0000_0000, // 3 as u8 as f64 = 3.0
        0xFFFF_FFFF_FFFF_FFFE, // -2.5 as i64 (a literal operand)
        0x43E0_0000_0000_0001, // a literal above 2^63 as f64, correctly rounded
        0x402C_0000_0000_0000, // 14.0
        0xBFF0_0000_0000_0000, // -1.0
    ];
    expect("cast", "", body, &want);
    // A pointer is not converted to or from f64 with `as`.
    diagnosed_with("ptr_to_f", "", "    let p: *u8 = \"x\"\n    emit(p as f64)", &["*u8", "f64"]);
    diagnosed_with("f_to_ptr", "", "    let x: f64 = 1.0\n    let p = x as *u8\n    emit(p as u64)", &["f64", "*u8"]);
}

#[test]
fn u64_to_f64_source_is_evaluated_once() {
    // The correctly rounded `u64 → f64` conversion reads its source more than once, so a source that calls
    // a function is diagnosed instead of being evaluated twice.
    diagnosed_with("twice", "fn g() -> u64 {\n    return 1\n}\n", "    emit(g() as f64)", &["f64", "let"]);
    // Narrow unsigned and signed sources use `itof` directly and may call.
    expect(
        "once",
        "fn g() -> u32 {\n    return 5\n}\nfn h() -> i64 {\n    return -2\n}\n",
        "    emit(g() as f64)\n    emit(h() as f64)",
        &[0x4014_0000_0000_0000, 0xC000_0000_0000_0000],
    );
}

#[test]
fn f64_in_struct_and_array() {
    let extra = "struct V {\n    x: f64,\n    y: f64\n}\n\nstruct W {\n    tag: u8,\n    v: f64,\n    n: u16\n}\n\n\
        fn length2(p: *V) -> f64 {\n    return p.x * p.x + p.y * p.y\n}\n\n\
        fn total(a: *f64, n: u64) -> f64 {\n    let s: f64 = 0.0\n    let i: u64 = 0\n    while i < n {\n        s = s + a[i]\n        i = i + 1\n    }\n    return s\n}\n";
    let body = "    let v: V\n    v.x = 3.0\n    v.y = 4.0\n    emit(length2(&v))\n    emit(v.x)\n    \
        let a: [f64; 4]\n    a[0] = 1.5\n    a[1] = 2.25\n    a[2] = 3.0\n    a[3] = 4.5\n    emit(a[1])\n    emit(total(&a[0], 4))\n    \
        let p: *f64 = &a[2]\n    p[0] = p[0] * 2.0\n    emit(a[2])\n    emit(p[0] as u64)\n    \
        let w: W\n    w.tag = 7\n    w.v = -0.5\n    w.n = 9\n    emit(w.v)\n    emit(w.tag)\n    emit(w.n)\n    emit((&w.n as u64) - (&w.tag as u64))\n    let q: *V = &v\n    q.y = q.y / 2.0\n    emit(v.y)";
    expect(
        "agg",
        extra,
        body,
        &[
            0x4039_0000_0000_0000, // 3^2 + 4^2 = 25.0
            0x4008_0000_0000_0000, // v.x
            0x4002_0000_0000_0000, // a[1] = 2.25
            0x4026_8000_0000_0000, // 1.5 + 2.25 + 3.0 + 4.5 = 11.25
            0x4018_0000_0000_0000, // a[2] doubled through the pointer = 6.0
            6,                     // p[0] as u64
            0xBFE0_0000_0000_0000, // w.v = -0.5
            7,                     // the neighbours of the f64 field are untouched
            9,
            16, // tag@0, v@8 (8-aligned), n@16
            0x4000_0000_0000_0000, // v.y halved through a pointer = 2.0
        ],
    );
}

#[test]
fn const_pi() {
    let extra = "const PI = 3.141592653589793\n\nfn area(r: f64) -> f64 {\n    return PI * r * r\n}\n";
    expect(
        "pi",
        extra,
        "    emit(area(2.0))\n    let tau: f64 = PI * 2.0\n    emit(tau)\n    emit(PI)",
        &[
            0x4029_21FB_5444_2D18, // 4 * pi = 12.566370614359172
            0x4019_21FB_5444_2D18, // 2 * pi = 6.283185307179586
            0x4009_21FB_5444_2D18, // pi
        ],
    );
}

#[test]
fn f64_builtins_are_typed() {
    // The `f*` built-ins take and give `f64`, so a library function can wrap them without `as`.
    let extra = "fn root(x: f64) -> f64 {\n    return fsqrt(x)\n}\n\nfn to_f(n: i64) -> f64 {\n    return itof(n)\n}\n\nfn trunc_i(x: f64) -> i64 {\n    return ftoi(x)\n}\n";
    expect(
        "builtins",
        extra,
        "    emit(root(2.0))\n    emit(to_f(-3))\n    emit(trunc_i(-2.5))\n    emit(feq(1.5, 1.5))\n    emit(flt(fadd(0.5, 0.25), 1.0))",
        &[0x3FF6_A09E_667F_3BCD, 0xC008_0000_0000_0000, 0xFFFF_FFFF_FFFF_FFFE, 1, 1],
    );
    diagnosed_with("fadd_int", "", "    let n: u64 = 3\n    emit(fadd(n, 1.0))", &["u64", "f64"]);
    diagnosed_with("itof_f64", "", "    let x: f64 = 3.0\n    emit(itof(x))", &["f64"]);
}

#[test]
fn f64_static_and_misc_diagnostics() {
    // A typed static with an f64 initial value is not supported (it would store the integer's bits).
    diagnosed_with("static_init", "static k: f64 = 2\n", "    emit(k)", &["`k`", "f64"]);
    diagnosed_with("static_arr_init", "static k: [f64; 2] = [1, 2]\n", "    emit(k[0])", &["`k`", "f64"]);
    // An f64 value is not an index.
    diagnosed_with("index", "", "    let a: [u8; 4]\n    let x: f64 = 1.0\n    emit(a[x])", &["f64", "index"]);
    // A struct cannot take the name of a built-in type.
    let dir = project("struct_name", &[("src/p.erkin", &prog("struct f64 {\n    a: u8\n}\n", "    return 0"))]);
    let o = uncle(&["compile", dir.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(2), "a diagnostic was expected: {}", out(&o));
    // A typed static scalar works (memory round trip).
    expect("static_scalar", "static g: f64\n", "    g = 2.5\n    g = g * 2.0\n    emit(g)", &[0x4014_0000_0000_0000]);
    let _ = NAN;
}
