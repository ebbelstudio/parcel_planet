//! Stateless hashes: seeds, keys and rolls that do not depend on call order.

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// SplitMix64 finaliser: mixes a value into a well spread 64-bit hash.
#[inline]
pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// SplitMix64 step; also used to derive seeds.
#[inline]
pub fn splitmix64(x: u64) -> u64 {
    mix(x.wrapping_add(GOLDEN))
}

/// Stable 64-bit key of a text (FNV-1a), for names like "fence".
#[inline]
pub fn fnv1a(text: &str) -> u64 {
    text.bytes()
        .fold(0xCBF2_9CE4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3))
}

/// Stateless roll from a seed and three keys. The result does not depend on
/// the order in which rolls are made.
#[inline]
pub fn roll(seed: u64, a: u64, b: u64, c: u64) -> u64 {
    splitmix64(splitmix64(splitmix64(seed ^ a.wrapping_mul(0xA24B_AED4_963E_E407)) ^ b) ^ c)
}

/// Roll below `n` (n > 0), without modulo bias worth caring about for n << 2^32.
#[inline]
pub fn roll_below(seed: u64, a: u64, b: u64, c: u64, n: u64) -> u64 {
    debug_assert!(n > 0);
    ((u128::from(roll(seed, a, b, c)) * u128::from(n)) >> 64) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_values_never_change() {
        assert_eq!(splitmix64(0), 0xE220_A839_7B1D_CDAF);
        assert_eq!(mix(0), 0);
        assert_eq!(fnv1a(""), 0xCBF2_9CE4_8422_2325);
        assert_eq!(fnv1a("a"), 0xAF63_DC4C_8601_EC8C);
    }

    #[test]
    fn roll_below_stays_in_range() {
        for n in 1..50 {
            assert!(roll_below(1, 2, 3, n, n) < n);
        }
    }
}
