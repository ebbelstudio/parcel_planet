//! Clouds, smoke and rain.
//!
//! Purely visual and stateless: every function answers "what does it look
//! like at time t" from the seed alone, so the view can skip frames, jump in
//! time or show a replay and always draws the same picture. Weather itself
//! (wind, rain, storms) has game effects and comes from the simulation; the
//! view hands its values in here.

use crate::kit::Kit;
use crate::mesh::{Mesh, V3};
use crate::rng::Rng;

/// A cloud of a few faceted puffs on a flat base, centred on the origin.
pub fn cloud(kit: &Kit, seed: u64, storm: bool, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "cloud", &[key]);
    let size = kit.num("cloud.size") * rng.range(0.7, 1.3) * if storm { 1.5 } else { 1.0 };
    let color = kit.color(if storm { "cloud.storm" } else { "cloud.fair" });
    let puffs = 4 + rng.below(4);
    for i in 0..puffs {
        let t = i as f32 / (puffs - 1) as f32 - 0.5;
        let r = size * 0.35 * (1.0 - t.abs()) + size * rng.range(0.12, 0.2);
        let c = [t * size, r * 0.35, rng.range(-0.2, 0.2) * size];
        m.blob(c, [r, r * 0.75, r * 0.85], &mut rng, 0.12, color);
    }
    // flat underside
    m.deform(|p| [p[0], p[1].max(0.0), p[2]]);
    m
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CloudInstance {
    pub pos: V3,
    pub scale: f32,
    /// Which of the precomputed cloud meshes to draw.
    pub variant: u64,
    pub storm: bool,
}

/// Clouds over a square of side `area` around `center` at time `t` (seconds)
/// for `coverage` 0..1 and wind (metres per second, x and z). Clouds drift
/// with the wind and wrap around the square, so the sky never runs empty.
pub fn cloud_field(
    kit: &Kit,
    seed: u64,
    center: [f32; 2],
    area: f32,
    coverage: f32,
    storm: bool,
    wind: [f32; 2],
    t: f32,
) -> Vec<CloudInstance> {
    let max = kit.num("cloud.max_per_km2") * (area / 1000.0).powi(2);
    let n = (max * coverage.clamp(0.0, 1.0)).round() as usize;
    let variants = kit.num("cloud.variants") as u64;
    let height = kit.num("cloud.height");
    let drift = kit.num("cloud.drift");
    (0..n)
        .map(|i| {
            let mut rng = Rng::for_object(seed, "cloud_field", &[i as u64]);
            let wrap = |v: f32| (v.rem_euclid(area)) - area / 2.0;
            let x = wrap(rng.range(0.0, area) + wind[0] * drift * t);
            let z = wrap(rng.range(0.0, area) + wind[1] * drift * t);
            CloudInstance {
                pos: [center[0] + x, height * rng.range(0.85, 1.15), center[1] + z],
                scale: rng.range(0.7, 1.4),
                variant: rng.next_u64() % variants.max(1),
                storm: storm && rng.chance(0.7),
            }
        })
        .collect()
}

/// One smoke puff mesh (instanced; the view scales and fades it).
pub fn puff(kit: &Kit, seed: u64, dark: bool) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "puff", &[u64::from(dark)]);
    m.blob(
        [0.0; 3],
        [0.5, 0.45, 0.5],
        &mut rng,
        0.15,
        kit.color(if dark { "smoke.dark" } else { "smoke.light" }),
    );
    m
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Particle {
    /// Offset from the emitter.
    pub pos: V3,
    /// Diameter in metres.
    pub size: f32,
    /// 1 when born, 0 when gone.
    pub alpha: f32,
}

/// Smoke puffs of one chimney at time `t`. `strength` 0..1 scales the rate
/// (a factory at half output smokes half as much). Wind in m/s (x, z).
pub fn smoke(
    kit: &Kit,
    seed: u64,
    emitter: u64,
    strength: f32,
    wind: [f32; 2],
    t: f32,
) -> Vec<Particle> {
    let rate = kit.num("smoke.rate") * strength.clamp(0.0, 1.0);
    if rate <= 0.0 {
        return Vec::new();
    }
    let life = kit.num("smoke.life");
    let rise = kit.num("smoke.rise");
    let spread = kit.num("smoke.spread");
    let (s0, s1) = (kit.num("smoke.size_start"), kit.num("smoke.size_end"));
    let first = ((t - life) * rate).ceil().max(0.0) as u64;
    let last = (t * rate).floor().max(0.0) as u64;
    (first..=last)
        .filter_map(|i| {
            let age = t - i as f32 / rate;
            if !(0.0..life).contains(&age) {
                return None;
            }
            let mut rng = Rng::for_object(seed, "smoke", &[emitter, i]);
            let k = age / life;
            // rises fast at first, then slows; drifts with the wind
            let y = rise * life * (1.0 - (1.0 - k) * (1.0 - k)) * 0.5;
            let jitter = [
                rng.range(-1.0, 1.0) * spread * k,
                rng.range(-1.0, 1.0) * spread * k,
            ];
            Some(Particle {
                pos: [
                    wind[0] * age * 0.6 + jitter[0],
                    y,
                    wind[1] * age * 0.6 + jitter[1],
                ],
                size: s0 + (s1 - s0) * k,
                alpha: 1.0 - k * k,
            })
        })
        .collect()
}

/// One rain streak (instanced).
pub fn raindrop(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let l = kit.num("rain.streak_length");
    m.beam(
        [0.0, 0.0, 0.0],
        [0.0, l, 0.0],
        kit.num("rain.streak_width"),
        kit.color("rain"),
    );
    m
}

/// Rain streaks in a cylinder of `radius` around `center` (usually under
/// the camera) at time `t`. `intensity` 0 (dry) to 3 (downpour); the wind
/// tilts and carries the drops. Returns positions (bottom of each streak)
/// and the tilt as a direction to point the streaks along.
pub fn rain(
    kit: &Kit,
    seed: u64,
    center: V3,
    radius: f32,
    intensity: u8,
    wind: [f32; 2],
    t: f32,
) -> (Vec<V3>, V3) {
    let speed = kit.num("rain.fall_speed");
    let tilt = crate::mesh::norm([wind[0], -speed, wind[1]]);
    if intensity == 0 {
        return (Vec::new(), tilt);
    }
    let per_m2 = kit.num("rain.drops_per_m2") * f32::from(intensity.min(3));
    let n = (per_m2 * std::f32::consts::PI * radius * radius) as usize;
    let height = kit.num("rain.column_height");
    let drops = (0..n)
        .map(|i| {
            let mut rng = Rng::for_object(seed, "rain", &[i as u64]);
            let a = rng.range(0.0, std::f32::consts::TAU);
            let r = radius * rng.unit().sqrt();
            let phase = rng.unit() * height / speed;
            // fall through the column, then start again at the top
            let fall = ((t + phase) * speed).rem_euclid(height);
            let y = height - fall;
            let drift = [-tilt[0] / tilt[1] * y, -tilt[2] / tilt[1] * y];
            [
                center[0] + r * a.cos() + drift[0],
                center[1] + y,
                center[2] + r * a.sin() + drift[1],
            ]
        })
        .collect();
    (drops, tilt)
}
