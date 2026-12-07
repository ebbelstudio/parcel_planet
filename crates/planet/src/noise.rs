//! Value noise in space. Sampling at the point in space instead of per cube
//! face keeps every field seamless across the cube edges.

use crate::cube::{UNIT, V3};
use crate::rng::splitmix64;

fn lattice(seed: u64, x: i64, y: i64, z: i64) -> i64 {
    let h = splitmix64(
        seed ^ splitmix64(x as u64 ^ splitmix64(y as u64 ^ splitmix64(z as u64 ^ 0x51ED_270B))),
    );
    (h & 2047) as i64 - 1024
}

/// Value noise at a point of the unit sphere (scale `UNIT`), `freq` lattice
/// cells per radius. Result in `-1024..=1023`.
pub fn value3(seed: u64, p: V3, freq: i64) -> i64 {
    let mut i = [0i64; 3];
    let mut f = [0i64; 3];
    for k in 0..3 {
        let q = p[k] * freq;
        i[k] = q >> 20;
        let t = (q & (UNIT - 1)) >> 10;
        f[k] = (t * t * (3 * 1024 - 2 * t)) >> 20;
    }
    let lerp = |a: i64, b: i64, t: i64| a + (((b - a) * t) >> 10);
    let v = |dx: i64, dy: i64, dz: i64| lattice(seed, i[0] + dx, i[1] + dy, i[2] + dz);
    let x00 = lerp(v(0, 0, 0), v(1, 0, 0), f[0]);
    let x10 = lerp(v(0, 1, 0), v(1, 1, 0), f[0]);
    let x01 = lerp(v(0, 0, 1), v(1, 0, 1), f[0]);
    let x11 = lerp(v(0, 1, 1), v(1, 1, 1), f[0]);
    lerp(lerp(x00, x10, f[1]), lerp(x01, x11, f[1]), f[2])
}

/// Fractal noise: `octaves` layers, each twice as fine and half as strong.
/// Result roughly in `-1024..=1023`.
pub fn fbm(seed: u64, p: V3, freq: i64, octaves: u32) -> i64 {
    let mut sum = 0;
    for o in 0..octaves {
        sum += value3(seed.wrapping_add(u64::from(o) * 7919), p, freq << o) >> o;
    }
    sum / 2
}

/// Value noise at a point in space with lattice spacing `cell`, both in the
/// same unit (the fine terrain uses decimetres). Result in `-1024..=1023`.
pub fn value3_at(seed: u64, p: V3, cell: i64) -> i64 {
    let cell = cell.max(1);
    let mut i = [0i64; 3];
    let mut f = [0i64; 3];
    for k in 0..3 {
        i[k] = p[k].div_euclid(cell);
        let t = p[k].rem_euclid(cell) * 1024 / cell;
        f[k] = (t * t * (3 * 1024 - 2 * t)) >> 20;
    }
    let lerp = |a: i64, b: i64, t: i64| a + (((b - a) * t) >> 10);
    let v = |dx: i64, dy: i64, dz: i64| lattice(seed, i[0] + dx, i[1] + dy, i[2] + dz);
    let x00 = lerp(v(0, 0, 0), v(1, 0, 0), f[0]);
    let x10 = lerp(v(0, 1, 0), v(1, 1, 0), f[0]);
    let x01 = lerp(v(0, 0, 1), v(1, 0, 1), f[0]);
    let x11 = lerp(v(0, 1, 1), v(1, 1, 1), f[0]);
    lerp(lerp(x00, x10, f[1]), lerp(x01, x11, f[1]), f[2])
}
