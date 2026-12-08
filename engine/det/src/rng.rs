//! Sequential random generators. Own implementations, so a sequence never
//! changes with a dependency update.

use crate::hash::splitmix64;
use serde::{Deserialize, Serialize};

/// Xoshiro256** for long sequential use (simulation, world state). Its
/// state can be saved with the game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Xoshiro {
    s: [u64; 4],
}

impl Xoshiro {
    #[inline]
    pub fn new(seed: u64) -> Self {
        let mut x = seed;
        let mut s = [0u64; 4];
        for slot in &mut s {
            x = splitmix64(x);
            *slot = x;
        }
        Self { s }
    }

    /// Independent generator for a named purpose.
    #[inline]
    pub fn stream(seed: u64, stream: u64) -> Self {
        Self::new(splitmix64(seed ^ splitmix64(stream)))
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let result = self.s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
        let t = self.s[1] << 17;
        self.s[2] ^= self.s[0];
        self.s[3] ^= self.s[1];
        self.s[1] ^= self.s[2];
        self.s[0] ^= self.s[3];
        self.s[2] ^= t;
        self.s[3] = self.s[3].rotate_left(45);
        result
    }

    /// Uniform number in `0..n` (Lemire's multiply-shift), n > 0.
    #[inline]
    pub fn below(&mut self, n: u64) -> u64 {
        debug_assert!(n > 0);
        ((u128::from(self.next_u64()) * u128::from(n)) >> 64) as u64
    }

    /// Uniform number in `lo..=hi`.
    #[inline]
    pub fn range_inclusive(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.below(hi - lo + 1)
    }

    /// Pick an index by integer weights.
    #[inline]
    pub fn weighted<T>(&mut self, items: &[(T, u32)]) -> usize {
        let total: u64 = items.iter().map(|(_, w)| u64::from(*w)).sum();
        let mut r = self.below(total.max(1));
        for (i, (_, w)) in items.iter().enumerate() {
            let w = u64::from(*w);
            if r < w {
                return i;
            }
            r -= w;
        }
        items.len() - 1
    }

    #[inline]
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i as u64 + 1) as usize;
            items.swap(i, j);
        }
    }
}

/// SplitMix64 stream: tiny and fast, one per generator step, so a change in
/// one step does not shift the numbers of the others (planet generation).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitStream(u64);

impl SplitStream {
    #[inline]
    pub fn stream(seed: u64, stream: u64) -> Self {
        SplitStream(splitmix64(seed ^ splitmix64(stream.wrapping_mul(0xA24B_AED4_963E_E407))))
    }

    /// Stream starting from a raw state.
    #[inline]
    pub fn from_state(state: u64) -> Self {
        SplitStream(state)
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        splitmix64(self.0)
    }

    /// Uniform in `0..n` (n = 0 counts as 1).
    #[inline]
    pub fn below(&mut self, n: u64) -> u64 {
        ((u128::from(self.next_u64()) * u128::from(n.max(1))) >> 64) as u64
    }

    /// Uniform in `lo..=hi`.
    #[inline]
    pub fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + self.below((hi - lo + 1) as u64) as i64
    }

    #[inline]
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i as u64 + 1) as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference values taken from the generators before they moved here:
    /// changing them breaks every replay and every generated world.
    #[test]
    fn sequences_never_change() {
        let mut x = Xoshiro::stream(42, 7);
        assert_eq!(
            [x.next_u64(), x.next_u64(), x.next_u64()],
            [0xc609_23d7_242d_9f97, 0x7e6b_240d_a312_68b6, 0x9d98_e9ce_35fd_35a1]
        );
        let mut s = SplitStream::stream(42, 7);
        assert_eq!(
            [s.next_u64(), s.next_u64(), s.next_u64()],
            [0x3957_9b82_7066_a2c3, 0xcbc2_afbd_861b_ed18, 0x5bcf_e1c6_b974_bb47]
        );
        assert_eq!(crate::roll(1, 2, 3, 4), 0xa953_4268_3fa4_a2ec);
    }

    #[test]
    fn below_stays_in_range_and_covers_it() {
        let mut r = Xoshiro::new(7);
        let mut seen = [false; 10];
        for _ in 0..1000 {
            seen[r.below(10) as usize] = true;
        }
        assert!(seen.iter().all(|s| *s));
    }

    #[test]
    fn weighted_respects_weights() {
        let mut r = Xoshiro::new(3);
        let items = [("a", 1), ("b", 3)];
        let mut counts = [0u32; 2];
        for _ in 0..4000 {
            counts[r.weighted(&items)] += 1;
        }
        assert!(counts[1] > counts[0] * 2);
    }
}
