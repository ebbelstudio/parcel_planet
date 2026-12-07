//! Deterministic randomness for procedural shapes.
//!
//! Every generated object takes its own stream from (world seed, object kind,
//! object key), so the same world always looks the same and generating one
//! object never shifts another. SplitMix64: tiny, fast and portable.

#[derive(Clone, Debug)]
pub struct Rng(u64);

/// Mixes a value into a 64-bit hash (SplitMix64 finaliser).
pub fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Stable 64-bit key of a text (FNV-1a), for kind names like "fence".
pub fn key(text: &str) -> u64 {
    text.bytes().fold(0xCBF2_9CE4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
    })
}

impl Rng {
    /// Stream for one object: world seed, kind name and any number of keys
    /// (cell coordinates, building id, ...).
    pub fn for_object(seed: u64, kind: &str, keys: &[u64]) -> Self {
        let mut h = mix(seed ^ key(kind));
        for &k in keys {
            h = mix(h ^ k.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        }
        Rng(h)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }

    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    /// Uniform index below `n` (n > 0).
    pub fn below(&mut self, n: usize) -> usize {
        ((self.next_u64() >> 32) as usize * n.max(1)) >> 32
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Smooth value noise in [0, 1] at (x, z) with cell size `cell`, for wobbly
/// edges and patches. Stateless, so any point can be asked in any order.
pub fn noise2(seed: u64, x: f32, z: f32, cell: f32) -> f32 {
    let (fx, fz) = (x / cell, z / cell);
    let (ix, iz) = (fx.floor(), fz.floor());
    let (tx, tz) = (fx - ix, fz - iz);
    let corner = |dx: f32, dz: f32| {
        let h =
            mix(seed ^ mix((ix + dx) as i64 as u64 ^ ((iz + dz) as i64 as u64).rotate_left(32)));
        (h >> 40) as f32 / (1u64 << 24) as f32
    };
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sz) = (s(tx), s(tz));
    let top = corner(0.0, 0.0) + (corner(1.0, 0.0) - corner(0.0, 0.0)) * sx;
    let bottom = corner(0.0, 1.0) + (corner(1.0, 1.0) - corner(0.0, 1.0)) * sx;
    top + (bottom - top) * sz
}
