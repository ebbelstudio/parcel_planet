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

/// π/2 in Q61, the unit of [`atan2_q61`].
pub const HALF_PI_Q61: i128 = 3_622_009_729_038_561_421;

/// atan(2^-i) in Q61, for CORDIC.
const ATAN_Q61: [i64; 62] = [
    1_811_004_864_519_280_710,
    1_069_098_597_953_152_948,
    564_882_337_777_596_248,
    286_743_094_836_456_888,
    143_927_976_672_616_092,
    72_034_151_524_184_357,
    36_025_865_417_378_410,
    18_014_032_019_027_246,
    9_007_153_442_175_927,
    4_503_593_900_760_541,
    2_251_799_097_857_774,
    1_125_899_817_364_151,
    562_949_942_236_501,
    281_474_975_312_554,
    140_737_488_180_565,
    70_368_744_155_818,
    35_184_372_086_101,
    17_592_186_044_074,
    8_796_093_022_165,
    4_398_046_511_098,
    2_199_023_255_551,
    1_099_511_627_775,
    549_755_813_887,
    274_877_906_943,
    137_438_953_471,
    68_719_476_735,
    34_359_738_367,
    17_179_869_183,
    8_589_934_591,
    4_294_967_295,
    2_147_483_647,
    1_073_741_823,
    536_870_911,
    268_435_455,
    134_217_727,
    67_108_863,
    33_554_431,
    16_777_215,
    8_388_607,
    4_194_303,
    2_097_151,
    1_048_575,
    524_287,
    262_143,
    131_071,
    65_535,
    32_767,
    16_383,
    8_191,
    4_095,
    2_047,
    1_023,
    511,
    255,
    127,
    63,
    31,
    15,
    7,
    3,
    1,
    0,
];

/// atan2(y, x) in Q61 radians for `x ≥ 0` (−π/2 to π/2), by CORDIC: only
/// shifts and additions, the same on every platform. Accurate to a few
/// units of 2^-61 after rescaling the inputs to 60 bits.
pub fn atan2_q61(y: i128, x: i128) -> i64 {
    debug_assert!(x >= 0);
    let m = x.abs().max(y.abs());
    if m == 0 {
        return 0;
    }
    // Scale so the larger input has 60 bits (room for the CORDIC gain of 1.65).
    let bits = 128 - m.leading_zeros() as i32;
    let shift = 60 - bits;
    let scale = |v: i128| (if shift >= 0 { v << shift } else { v >> -shift }) as i64;
    let (mut x, mut y) = (scale(x), scale(y));
    let mut angle = 0_i64;
    for (i, a) in ATAN_Q61.iter().enumerate() {
        let (dx, dy) = (y >> i, x >> i);
        if y > 0 {
            x += dx;
            y -= dy;
            angle += a;
        } else if y < 0 {
            x -= dx;
            y += dy;
            angle -= a;
        } else {
            break;
        }
    }
    angle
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

    #[test]
    fn cordic_matches_floating_point() {
        let q61 = (1_i128 << 61) as f64;
        for (y, x) in [
            (0, 5),
            (1, 1),
            (-3, 7),
            (350_141_000, 1),
            (-12_345_678, 350_000_000),
            (7, 0),
            (-7, 0),
            (1, 1 << 40),
        ] {
            let a = atan2_q61(y, x) as f64 / q61;
            assert!(
                (a - (y as f64).atan2(x as f64)).abs() < 1e-15,
                "{y} {x}: {a}"
            );
        }
    }
}
