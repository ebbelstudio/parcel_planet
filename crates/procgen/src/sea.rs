//! Sea state and ship motion.
//!
//! - Waves: a few Gerstner waves (sharp crests, flat troughs) whose height
//!   and length follow the wind force on the Beaufort scale. Wave heights
//!   per Beaufort step are data (`sea.hs.<bft>`); deep-water physics gives
//!   speed and length from the period (omega^2 = g k).
//! - Sea surface: a flat-shaded grid the view updates in place every frame,
//!   crests above a threshold turn to foam in a storm.
//! - Ships: heave, pitch and roll follow the water under the hull as damped
//!   oscillators with natural periods from the hull size. Averaging the
//!   water over the hull filters short waves, so a container ship rides out
//!   chop that tosses a small boat, and both roll slowly in a long swell.
//!
//! Wind force and direction (and storms) are game state with effects on
//! shipping and come from the simulation; this module only draws them.

use crate::kit::Kit;
use crate::mesh::{Mesh, V3, cross, norm, sub};
use crate::rng::Rng;

const G: f32 = 9.81;

/// Angle of travel in this module's convention (0 = towards +Z, positive
/// turns towards +X) for a wind that comes from compass bearing `from_deg`.
/// From north (0) blows towards the south, which is +Z in the view.
pub fn travel_angle(from_deg: u16) -> f32 {
    -(f32::from(from_deg % 360)).to_radians()
}

/// Ship heading in this module's convention from a compass course (degrees
/// clockwise from north, the direction the bow points).
pub fn heading_from_course(course_deg: f32) -> f32 {
    std::f32::consts::PI - course_deg.to_radians()
}

/// Wind speed in m/s (x, z) for the view's drifting clouds, smoke and rain:
/// the Beaufort relation v = 0.836 B^1.5 along the travel direction.
pub fn wind_vector(wind_bft: u8, wind_from_deg: u16) -> [f32; 2] {
    let v = 0.836 * f32::from(wind_bft.min(12)).powf(1.5);
    let a = travel_angle(wind_from_deg);
    [v * a.sin(), v * a.cos()]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    /// Unit direction of travel (x, z).
    pub dir: [f32; 2],
    /// Wave number 2 pi / length.
    pub k: f32,
    /// Angular frequency, sqrt(g k) in deep water.
    pub omega: f32,
    /// Amplitude (half the height), metres.
    pub amp: f32,
    /// Gerstner steepness 0..1 (0 = sine wave).
    pub q: f32,
    pub phase: f32,
}

/// The waves of one sea area.
#[derive(Clone, Debug, PartialEq)]
pub struct SeaState {
    pub beaufort: u8,
    pub waves: Vec<Wave>,
    /// Significant wave height used, metres (after the art-style scale).
    pub hs: f32,
    /// Wind direction (radians, 0 = towards +Z).
    pub wind_dir: f32,
}

impl SeaState {
    /// Waves for wind force `beaufort` (0..12) blowing towards `wind_dir`.
    /// `seed` and `area` pick phases and spread, so neighbouring seas differ.
    pub fn from_beaufort(kit: &Kit, seed: u64, beaufort: u8, wind_dir: f32, area: u64) -> Self {
        let bft = beaufort.min(12);
        let hs = kit.num(&format!("sea.hs.{bft}")) * kit.num("sea.height_scale");
        let mut rng = Rng::for_object(seed, "sea", &[area, u64::from(bft)]);
        let n = kit.num("sea.wave_count") as usize;
        let period =
            (kit.num("sea.period_factor") * hs.max(0.05).sqrt()).max(kit.num("sea.min_period"));
        let spread = kit.num("sea.direction_spread");
        let steep = kit.num("sea.steepness") * (f32::from(bft) / 12.0).sqrt();
        let mut waves = Vec::with_capacity(n);
        // energy split: the main wave carries most, shorter waves the rest
        let weights: Vec<f32> = (0..n).map(|i| 1.0 / (1.0 + i as f32)).collect();
        let wsum: f32 = weights.iter().map(|w| w * w).sum::<f32>().sqrt();
        for (i, w) in weights.iter().enumerate() {
            let t = period * (1.0 - 0.18 * i as f32).max(0.35) * rng.range(0.92, 1.08);
            let omega = std::f32::consts::TAU / t;
            let k = omega * omega / G;
            let a = wind_dir + rng.range(-spread, spread) * if i == 0 { 0.3 } else { 1.0 };
            // amplitudes combine like random waves: Hs = 4 sigma = 2 sqrt(2) * rms amp
            let amp = hs / (2.0 * std::f32::consts::SQRT_2) * w / wsum;
            waves.push(Wave {
                dir: [a.sin(), a.cos()],
                k,
                omega,
                amp,
                q: 0.0,
                phase: rng.range(0.0, std::f32::consts::TAU),
            });
        }
        // Gerstner crests loop over when sum(q k a) > 1: scale q so the sum
        // reaches `steep` at most
        let total_ka: f32 = waves.iter().map(|w| w.k * w.amp).sum();
        let q = if total_ka > 1e-6 {
            (steep / total_ka).min(1.0)
        } else {
            0.0
        };
        for w in &mut waves {
            w.q = q;
        }
        SeaState {
            beaufort: bft,
            waves,
            hs,
            wind_dir,
        }
    }

    /// Waves from the simulation's weather (`weather.at`): wind force and
    /// the compass direction the wind comes FROM (degrees clockwise from
    /// north). In the view north is -Z and east +X (world frame of the city view).
    pub fn from_weather(kit: &Kit, seed: u64, wind_bft: u8, wind_from_deg: u16, area: u64) -> Self {
        Self::from_beaufort(kit, seed, wind_bft, travel_angle(wind_from_deg), area)
    }

    /// Displacement of the water particle that rests at (x, z) at time t.
    pub fn displace(&self, x: f32, z: f32, t: f32) -> V3 {
        let mut d = [0.0; 3];
        for w in &self.waves {
            let th = w.k * (w.dir[0] * x + w.dir[1] * z) - w.omega * t + w.phase;
            let (s, c) = th.sin_cos();
            d[0] += w.q * w.amp * w.dir[0] * c;
            d[1] += w.amp * s;
            d[2] += w.q * w.amp * w.dir[1] * c;
        }
        d
    }

    /// Water height above calm level at the fixed point (x, z): finds the
    /// particle that the waves carry to (x, z) with two fixed-point steps.
    pub fn height(&self, x: f32, z: f32, t: f32) -> f32 {
        let (mut x0, mut z0) = (x, z);
        for _ in 0..2 {
            let d = self.displace(x0, z0, t);
            x0 = x - d[0];
            z0 = z - d[2];
        }
        self.displace(x0, z0, t)[1]
    }

    /// Sum of amplitudes: the highest a crest can rise.
    pub fn max_height(&self) -> f32 {
        self.waves.iter().map(|w| w.amp).sum()
    }
}

/// A square sea patch the view moves with the camera and updates in place.
#[derive(Clone, Debug)]
pub struct SeaSurface {
    /// Resting grid points (x, z), (cells + 1)^2 of them.
    grid: Vec<[f32; 2]>,
    /// Grid point of every triangle corner, three per face.
    corner: Vec<u32>,
    /// Displaced grid points of the last update (scratch, reused).
    moved: Vec<V3>,
    pub mesh: Mesh,
    water: u8,
    crest: u8,
    foam: u8,
    foam_level: f32,
}

impl SeaSurface {
    /// `size` metres wide with `cells` x `cells` quads, centred on the origin.
    pub fn new(kit: &Kit, size: f32, cells: usize) -> Self {
        let cells = cells.max(1);
        let step = size / cells as f32;
        let side = cells + 1;
        let grid: Vec<[f32; 2]> = (0..side * side)
            .map(|k| {
                [
                    -size / 2.0 + (k / side) as f32 * step,
                    -size / 2.0 + (k % side) as f32 * step,
                ]
            })
            .collect();
        let id = |i: usize, j: usize| (i * side + j) as u32;
        let mut corner = Vec::with_capacity(cells * cells * 6);
        for i in 0..cells {
            for j in 0..cells {
                let (a, b, c, d) = (id(i, j), id(i + 1, j), id(i + 1, j + 1), id(i, j + 1));
                // alternate diagonals for a less regular low-poly look; wound to face up
                if (i + j) % 2 == 0 {
                    corner.extend([a, d, c, a, c, b]);
                } else {
                    corner.extend([a, d, b, b, d, c]);
                }
            }
        }
        let n = corner.len();
        let water = kit.color("sea.water");
        let mesh = Mesh {
            positions: corner
                .iter()
                .map(|&k| [grid[k as usize][0], 0.0, grid[k as usize][1]])
                .collect(),
            normals: vec![[0.0, 1.0, 0.0]; n],
            colors: vec![water; n],
            sockets: Vec::new(),
        };
        let moved = vec![[0.0; 3]; grid.len()];
        SeaSurface {
            grid,
            corner,
            moved,
            mesh,
            water,
            crest: kit.color("sea.crest"),
            foam: kit.color("sea.foam"),
            foam_level: kit.num("sea.foam_level"),
        }
    }

    /// Moves every vertex to its place at time `t` for a patch centred at
    /// `origin` (x, z), recomputes flat normals and paints crests and foam.
    /// Each grid point is computed once; no allocation per frame.
    pub fn update(&mut self, sea: &SeaState, origin: [f32; 2], t: f32) {
        let top = sea.max_height().max(1e-3);
        let storm = sea.beaufort >= 7;
        for (m, r) in self.moved.iter_mut().zip(&self.grid) {
            let d = sea.displace(r[0] + origin[0], r[1] + origin[1], t);
            *m = [r[0] + d[0], d[1], r[1] + d[2]];
        }
        for (p, &k) in self.mesh.positions.iter_mut().zip(&self.corner) {
            *p = self.moved[k as usize];
        }
        for f in (0..self.corner.len()).step_by(3) {
            let (a, b, c) = (
                self.mesh.positions[f],
                self.mesh.positions[f + 1],
                self.mesh.positions[f + 2],
            );
            let n = norm(cross(sub(b, a), sub(c, a)));
            self.mesh.normals[f..f + 3].fill(n);
            let y = (a[1] + b[1] + c[1]) / 3.0 / top;
            let color = if storm && y > self.foam_level {
                self.foam
            } else if y > self.foam_level * 0.6 && sea.beaufort >= 4 {
                self.crest
            } else {
                self.water
            };
            self.mesh.colors[f..f + 3].fill(color);
        }
    }
}

/// Hull size of a ship, metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull {
    pub length: f32,
    pub beam: f32,
    pub draft: f32,
}

/// Where the ship lies in the water: heave (m), pitch and roll (radians).
/// Pitch is positive bow up, roll positive starboard (right) down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShipMotion {
    pub heave: f32,
    pub heave_v: f32,
    pub pitch: f32,
    pub pitch_v: f32,
    pub roll: f32,
    pub roll_v: f32,
}

/// Natural periods and damping of one hull (from `sea.*` data).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullResponse {
    pub heave_period: f32,
    pub pitch_period: f32,
    pub roll_period: f32,
    pub heave_damping: f32,
    pub pitch_damping: f32,
    pub roll_damping: f32,
}

impl HullResponse {
    pub fn new(kit: &Kit, hull: Hull) -> Self {
        // heave and pitch: about the period of a wave as long as the ship
        // is deep; roll: T = c B / sqrt(GM) with GM a fraction of the beam
        let gm = (kit.num("sea.gm_fraction") * hull.beam).max(0.05);
        HullResponse {
            heave_period: kit.num("sea.heave_period_factor") * hull.draft.max(0.2).sqrt(),
            pitch_period: kit.num("sea.pitch_period_factor") * hull.draft.max(0.2).sqrt(),
            roll_period: kit.num("sea.roll_period_factor") * hull.beam / gm.sqrt(),
            heave_damping: kit.num("sea.heave_damping"),
            pitch_damping: kit.num("sea.pitch_damping"),
            roll_damping: kit.num("sea.roll_damping"),
        }
    }
}

/// Water under the hull: mean height, slope along (bow up) and across
/// (starboard down) from a grid of samples over the waterplane.
pub fn hull_forcing(
    sea: &SeaState,
    hull: Hull,
    pos: [f32; 2],
    heading: f32,
    t: f32,
) -> (f32, f32, f32) {
    let fwd = [heading.sin(), heading.cos()];
    let right = [-fwd[1], fwd[0]];
    let (nl, nb) = (5, 3);
    let mut sum = 0.0;
    let mut sl = 0.0;
    let mut sb = 0.0;
    let (mut ll, mut bb) = (0.0, 0.0);
    for i in 0..nl {
        let u = (i as f32 / (nl - 1) as f32 - 0.5) * hull.length;
        for j in 0..nb {
            let v = (j as f32 / (nb - 1) as f32 - 0.5) * hull.beam;
            let x = pos[0] + fwd[0] * u + right[0] * v;
            let z = pos[1] + fwd[1] * u + right[1] * v;
            let h = sea.height(x, z, t);
            sum += h;
            sl += h * u;
            sb += h * v;
            ll += u * u;
            bb += v * v;
        }
    }
    let n = (nl * nb) as f32;
    // least-squares slopes; right side higher means starboard up (roll < 0)
    (sum / n, (sl / ll).atan(), -(sb / bb).atan())
}

impl ShipMotion {
    /// Advances the motion by `dt` seconds at time `t` (the time after the
    /// step). Stable for any frame time: long steps are split.
    pub fn step(
        &mut self,
        kit: &Kit,
        sea: &SeaState,
        hull: Hull,
        resp: &HullResponse,
        pos: [f32; 2],
        heading: f32,
        t: f32,
        dt: f32,
    ) {
        let fastest = resp
            .heave_period
            .min(resp.pitch_period)
            .min(resp.roll_period);
        let max_sub = (fastest / 30.0).max(1e-3);
        let n = (dt / max_sub).ceil().clamp(1.0, 600.0) as usize;
        let h = dt / n as f32;
        // static heel from the wind on the side of the ship
        let rel = sea.wind_dir - heading;
        let heel = kit.num("sea.wind_heel") * f32::from(sea.beaufort).powi(2) / hull.beam.max(1.0)
            * rel.sin();
        for s in 0..n {
            let ts = t - dt + h * (s + 1) as f32;
            let (y, pitch, roll) = hull_forcing(sea, hull, pos, heading, ts);
            let spring = |x: &mut f32, v: &mut f32, target: f32, period: f32, zeta: f32| {
                let w = std::f32::consts::TAU / period.max(0.1);
                let a = w * w * (target - *x) - 2.0 * zeta * w * *v;
                *v += a * h;
                *x += *v * h;
            };
            spring(
                &mut self.heave,
                &mut self.heave_v,
                y,
                resp.heave_period,
                resp.heave_damping,
            );
            spring(
                &mut self.pitch,
                &mut self.pitch_v,
                pitch,
                resp.pitch_period,
                resp.pitch_damping,
            );
            spring(
                &mut self.roll,
                &mut self.roll_v,
                roll + heel,
                resp.roll_period,
                resp.roll_damping,
            );
        }
    }
}
