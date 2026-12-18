//! The meaning of the `f*` built-ins on a machine without SSE2 (`target = vm`): every result is the
//! bit pattern the x86-64 code generator's SSE2 instructions produce, NaNs included.
//!
//! Rust's `f64` arithmetic is IEEE binary64 round-to-nearest-even, like SSE2 with the default MXCSR.
//! What Rust does not promise is the *bits of a NaN*, so this module fixes them the way SSE2 does
//! (Intel SDM vol. 1, table 4-7): an operation on non-NaN inputs that has no numeric result gives the
//! default NaN `0xFFF8000000000000`; an operation with a NaN input returns the first NaN operand
//! with its quiet bit (bit 51) set.

const QUIET: u64 = 1 << 51;
/// The x86 "real indefinite" QNaN and "integer indefinite".
pub const DEFAULT_NAN: u64 = 0xFFF8_0000_0000_0000;
pub const INT_INDEFINITE: u64 = 0x8000_0000_0000_0000;

fn is_nan(bits: u64) -> bool {
    f64::from_bits(bits).is_nan()
}

/// The result bits of an operation whose numeric result is `r`, given its NaN operands.
fn finish(r: f64, first_nan: Option<u64>) -> u64 {
    match first_nan {
        Some(n) => n | QUIET,
        None if r.is_nan() => DEFAULT_NAN,
        None => r.to_bits(),
    }
}

/// `addsd`, `subsd`, `mulsd`, `divsd` with `a` as the destination (first) operand and `b` as the source.
fn binary(a: u64, b: u64, f: impl Fn(f64, f64) -> f64) -> u64 {
    let first_nan = [a, b].into_iter().find(|&x| is_nan(x));
    finish(f(f64::from_bits(a), f64::from_bits(b)), first_nan)
}

pub fn fadd(a: u64, b: u64) -> u64 {
    binary(a, b, |x, y| x + y)
}

pub fn fsub(a: u64, b: u64) -> u64 {
    binary(a, b, |x, y| x - y)
}

pub fn fmul(a: u64, b: u64) -> u64 {
    binary(a, b, |x, y| x * y)
}

pub fn fdiv(a: u64, b: u64) -> u64 {
    binary(a, b, |x, y| x / y)
}

/// `sqrtsd`: correctly rounded; a negative operand (not -0.0) gives the default NaN.
pub fn fsqrt(a: u64) -> u64 {
    finish(f64::from_bits(a).sqrt(), Some(a).filter(|&x| is_nan(x)))
}

/// `ucomisd` + `seta`/`setae`: any NaN operand gives 0.
pub fn flt(a: u64, b: u64) -> u64 {
    (f64::from_bits(a) < f64::from_bits(b)) as u64
}

pub fn fle(a: u64, b: u64) -> u64 {
    (f64::from_bits(a) <= f64::from_bits(b)) as u64
}

/// `feq(0.0, -0.0)` is 1; a NaN operand gives 0.
pub fn feq(a: u64, b: u64) -> u64 {
    (f64::from_bits(a) == f64::from_bits(b)) as u64
}

/// `cvtsi2sd`: signed 64-bit integer to binary64, rounded to nearest even.
pub fn itof(i: u64) -> u64 {
    (i as i64 as f64).to_bits()
}

/// `cvttsd2si`: truncates toward zero; NaN and values outside i64 give the integer indefinite
/// (Rust's `as` would saturate, which is not what the hardware does).
pub fn ftoi(x: u64) -> u64 {
    let v = f64::from_bits(x);
    // -2^63 is representable and in range; everything below it, 2^63 and above, and NaN are not.
    if v.is_nan() || v >= 9223372036854775808.0 || v < -9223372036854775808.0 {
        INT_INDEFINITE
    } else {
        v as i64 as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INF: u64 = 0x7FF0_0000_0000_0000;
    const ONE: u64 = 0x3FF0_0000_0000_0000;

    #[test]
    fn numeric_results() {
        // 0.1 + 0.2 = 0.30000000000000004 = 0x3FD3333333333334 (the classic).
        assert_eq!(fadd(0x3FB9_9999_9999_999A, 0x3FC9_9999_9999_999A), 0x3FD3_3333_3333_3334);
        assert_eq!(fdiv(ONE, 0), INF, "1/0 = +inf");
        assert_eq!(fdiv(ONE, 0x8000_0000_0000_0000), 0xFFF0_0000_0000_0000, "1/-0 = -inf");
        assert_eq!(fsqrt(0x4000_0000_0000_0000), 0x3FF6_A09E_667F_3BCD, "sqrt(2)");
        assert_eq!(fsqrt(0x8000_0000_0000_0000), 0x8000_0000_0000_0000, "sqrt(-0) = -0");
    }

    #[test]
    fn nan_bits_follow_sse2() {
        assert_eq!(fsub(INF, INF), DEFAULT_NAN, "inf - inf");
        assert_eq!(fdiv(0, 0), DEFAULT_NAN, "0 / 0");
        assert_eq!(fmul(0, INF), DEFAULT_NAN, "0 * inf");
        assert_eq!(fsqrt(0xBFF0_0000_0000_0000), DEFAULT_NAN, "sqrt(-1)");
        // SNaN 0x7FF0000000000001 is quieted; the first NaN operand wins, payload and sign kept.
        assert_eq!(fadd(0x7FF0_0000_0000_0001, ONE), 0x7FF8_0000_0000_0001);
        assert_eq!(fadd(ONE, 0x7FF0_0000_0000_0007), 0x7FF8_0000_0000_0007);
        assert_eq!(fadd(0x7FF8_0000_0000_0001, 0x7FF8_0000_0000_0002), 0x7FF8_0000_0000_0001);
        assert_eq!(fadd(0x7FF0_0000_0000_0003, 0x7FF8_0000_0000_0002), 0x7FF8_0000_0000_0003);
        assert_eq!(fmul(0xFFF8_0000_0000_0005, ONE), 0xFFF8_0000_0000_0005);
        assert_eq!(fsqrt(0x7FF0_0000_0000_0001), 0x7FF8_0000_0000_0001);
    }

    #[test]
    fn comparisons() {
        assert_eq!((flt(ONE, 0x4000_0000_0000_0000), flt(ONE, ONE), fle(ONE, ONE)), (1, 0, 1));
        assert_eq!(feq(0, 0x8000_0000_0000_0000), 1, "0 == -0");
        assert_eq!((flt(DEFAULT_NAN, ONE), flt(ONE, DEFAULT_NAN), fle(DEFAULT_NAN, ONE), feq(DEFAULT_NAN, DEFAULT_NAN)), (0, 0, 0, 0));
    }

    #[test]
    fn conversions() {
        assert_eq!(itof(-3i64 as u64), 0xC008_0000_0000_0000);
        // 2^53 + 1 is exactly between two doubles: ties to even keeps 2^53.
        assert_eq!(itof(9007199254740993), 0x4340_0000_0000_0000);
        assert_eq!(ftoi(0xC005_9999_9999_999A), -2i64 as u64, "-2.7 truncates to -2");
        assert_eq!(ftoi(DEFAULT_NAN), INT_INDEFINITE);
        assert_eq!(ftoi(0x43E0_0000_0000_0000), INT_INDEFINITE, "2^63 is out of range");
        assert_eq!(ftoi(0xC3E0_0000_0000_0000), INT_INDEFINITE, "-2^63 is in range and equals the indefinite");
        assert_eq!(ftoi(0x43DF_FFFF_FFFF_FFFF), 0x7FFF_FFFF_FFFF_FC00, "the largest double below 2^63");
    }
}
