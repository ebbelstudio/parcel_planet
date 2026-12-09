//! Fixed-point trigonometry on whole numbers only, exact on every platform.
//!
//! Angles are given as a fraction `num / den` of a quarter turn (π/2), which
//! is how the grid measures latitude (rows of a quarter meridian) and
//! longitude (columns of a band). Results are Q62 fixed point in `i128`.

/// One in Q62.
pub const ONE: i128 = 1 << 62;
/// π/2 in Q62 (7244019458077122842.08…).
const HALF_PI: i128 = 7_244_019_458_077_122_842;

/// cos(π/2 · num/den) for 0 ≤ num ≤ den, by its Taylor series.
fn cos_part(num: i128, den: i128) -> i128 {
    debug_assert!((0..=den).contains(&num) && den > 0);
    let x = HALF_PI * num / den;
    let x2 = (x * x) >> 62;
    let mut term = ONE;
    let mut sum = ONE;
    let mut k: i128 = 1;
    while term != 0 {
        term = -((term * x2) >> 62) / ((2 * k - 1) * (2 * k));
        sum += term;
        k += 1;
    }
    sum.clamp(-ONE, ONE)
}

/// (sin, cos) of π/2 · num/den for any whole `num` and `den > 0`.
pub fn sin_cos_quarter(num: i128, den: i128) -> (i128, i128) {
    let q = num.div_euclid(den).rem_euclid(4);
    let r = num.rem_euclid(den);
    let c = cos_part(r, den);
    let s = cos_part(den - r, den);
    match q {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// Integer square root of a non-negative `i128`.
pub fn isqrt(v: i128) -> i128 {
    (v.max(0) as u128).isqrt() as i128
}

#[cfg(test)]
#[allow(clippy::float_arithmetic)] // compares with the floating-point reference
mod tests {
    use super::*;

    fn f(v: i128) -> f64 {
        v as f64 / ONE as f64
    }

    #[test]
    fn matches_floating_point_closely() {
        for i in -40..=40 {
            let (s, c) = sin_cos_quarter(i * 7, 30);
            let a = std::f64::consts::FRAC_PI_2 * (i * 7) as f64 / 30.0;
            assert!((f(s) - a.sin()).abs() < 1e-12, "sin {i}");
            assert!((f(c) - a.cos()).abs() < 1e-12, "cos {i}");
        }
        assert_eq!(sin_cos_quarter(0, 5), (0, ONE));
        assert_eq!(sin_cos_quarter(5, 5).0, ONE);
    }
}
