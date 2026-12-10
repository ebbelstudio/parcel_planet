//! Sea state and ship motion.
//!
//! - Waves (Tessendorf, "Simulating Ocean Water"): a random sea from a wave
//!   spectrum (JONSWAP with directional spreading) for the wind force on the
//!   Beaufort scale and the wind direction. Each wave component travels with
//!   deep-water dispersion (omega^2 = g k); an inverse FFT turns the spectrum
//!   at time t into height and horizontal ("choppy") displacement on a
//!   periodic square grid. Two cascades of different size cover long swell
//!   and short chop without visible repetition. Wave heights per Beaufort
//!   step are data (`sea.hs.<bft>`): the spectrum is scaled so that its
//!   significant wave height matches. Deterministic from seed and time.
//! - The same fields drive the water shader (as textures) and the ships, so
//!   ships ride exactly the water one sees.
//! - Ships: a rigid body (mass, two moments of inertia) held at its anchor
//!   point, with buoyancy at twelve points under the hull: each point pushes
//!   up with the weight of the water column it displaces, damped. Heave,
//!   pitch and roll follow from the sum of forces and moments, so a ship
//!   rides out short chop and climbs the long swell. No fluid simulation.
//!
//! Wind force and direction (and storms) are game state with effects on
//! shipping and come from the simulation; this module only draws them.

use crate::kit::Kit;
use crate::mesh::{Mesh, V3, cross, norm, sub};
use crate::rng::Rng;
use std::f32::consts::{PI, TAU};

const G: f32 = 9.81;
const RHO: f32 = 1025.0;

/// Angle of travel in this module's convention (0 = towards +Z, positive
/// turns towards +X) for a wind that comes from compass bearing `from_deg`.
/// From north (0) blows towards the south, which is +Z in the view.
pub fn travel_angle(from_deg: u16) -> f32 {
    -(f32::from(from_deg % 360)).to_radians()
}

/// Ship heading in this module's convention from a compass course (degrees
/// clockwise from north, the direction the bow points). A model with its
/// bow on +Z turned by this angle about +Y points along the course.
pub fn heading_from_course(course_deg: f32) -> f32 {
    PI - course_deg.to_radians()
}

/// Wind speed in m/s (x, z) for the view's drifting clouds, smoke and rain:
/// the Beaufort relation v = 0.836 B^1.5 along the travel direction.
pub fn wind_vector(wind_bft: u8, wind_from_deg: u16) -> [f32; 2] {
    let v = 0.836 * f32::from(wind_bft.min(12)).powf(1.5);
    let a = travel_angle(wind_from_deg);
    [v * a.sin(), v * a.cos()]
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct C {
    re: f32,
    im: f32,
}

impl C {
    fn new(re: f32, im: f32) -> Self {
        C { re, im }
    }
    fn mul(self, o: C) -> C {
        C::new(
            self.re * o.re - self.im * o.im,
            self.re * o.im + self.im * o.re,
        )
    }
    fn conj(self) -> C {
        C::new(self.re, -self.im)
    }
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    fn scale(self, s: f32) -> C {
        C::new(self.re * s, self.im * s)
    }
    /// Multiplies by i.
    fn times_i(self) -> C {
        C::new(-self.im, self.re)
    }
}

/// In-place radix-2 FFT of size n (power of two), sign +1: the inverse
/// transform without the 1/n factor (sum of F(k) e^{+2 pi i k x / n}).
#[derive(Clone, Debug)]
struct Fft {
    n: usize,
    rev: Vec<u32>,
    twiddle: Vec<C>,
}

impl Fft {
    fn new(n: usize) -> Self {
        assert!(n.is_power_of_two() && n >= 4, "FFT size {n}");
        let bits = n.trailing_zeros();
        let rev = (0..n as u32)
            .map(|i| i.reverse_bits() >> (32 - bits))
            .collect();
        let twiddle = (0..n / 2)
            .map(|k| {
                let a = TAU * k as f32 / n as f32;
                C::new(a.cos(), a.sin())
            })
            .collect();
        Fft { n, rev, twiddle }
    }

    /// Transforms `n` values spaced `stride` apart starting at `start`.
    fn run(&self, data: &mut [C], start: usize, stride: usize) {
        let n = self.n;
        for (i, &j) in self.rev.iter().enumerate() {
            let j = j as usize;
            if j > i {
                data.swap(start + i * stride, start + j * stride);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for s in (0..n).step_by(len) {
                for k in 0..half {
                    let w = self.twiddle[k * step];
                    let a = start + (s + k) * stride;
                    let b = start + (s + k + half) * stride;
                    let t = data[b].mul(w);
                    let u = data[a];
                    data[a] = u.add(t);
                    data[b] = C::new(u.re - t.re, u.im - t.im);
                }
            }
            len *= 2;
        }
    }

    /// 2D transform of an n x n grid stored row by row.
    fn run_2d(&self, data: &mut [C]) {
        let n = self.n;
        for row in 0..n {
            self.run(data, row * n, 1);
        }
        for col in 0..n {
            self.run(data, col, n);
        }
    }
}

/// One periodic wave patch: `length` metres square, `n` x `n` samples.
#[derive(Clone, Debug)]
pub struct Cascade {
    pub length: f32,
    pub n: usize,
    /// Wave vector and angular frequency per spectrum bin (FFT order).
    kx: Vec<f32>,
    kz: Vec<f32>,
    omega: Vec<f32>,
    /// Bins this cascade owns (the others are covered by another cascade).
    owned: Vec<bool>,
    /// Unit Gaussian noise per bin, fixed by the seed.
    noise: Vec<C>,
    /// Spectrum amplitude sqrt(P) per bin: before and after a change of wind.
    amp_from: Vec<f32>,
    amp_to: Vec<f32>,
    amp: Vec<f32>,
    a: Vec<C>,
    b: Vec<C>,
    /// Displacement per sample after the last update: x, height, z.
    pub disp: Vec<V3>,
    /// Surface slope per sample (dh/dx, dh/dz of the displaced surface) and
    /// the Jacobian of the horizontal displacement (below 1 the surface
    /// folds together: breaking crests, white caps).
    pub grad: Vec<V3>,
}

impl Cascade {
    fn new(
        seed: u64,
        area: u64,
        index: usize,
        length: f32,
        n: usize,
        k_lo: f32,
        k_hi: f32,
    ) -> Self {
        let mut rng = Rng::for_object(seed, "sea.waves", &[area, index as u64]);
        let dk = TAU / length;
        let m = n * n;
        let (mut kx, mut kz, mut omega, mut owned, mut noise) = (
            Vec::with_capacity(m),
            Vec::with_capacity(m),
            Vec::with_capacity(m),
            Vec::with_capacity(m),
            Vec::with_capacity(m),
        );
        let signed = |i: usize| {
            if i < n / 2 {
                i as f32
            } else {
                i as f32 - n as f32
            }
        };
        for row in 0..n {
            for col in 0..n {
                let (x, z) = (signed(col) * dk, signed(row) * dk);
                let k = (x * x + z * z).sqrt();
                kx.push(x);
                kz.push(z);
                omega.push((G * k).sqrt());
                // no mean level, no Nyquist row or column (they have no partner)
                let nyquist = row == n / 2 || col == n / 2;
                owned.push(k >= k_lo && k < k_hi && k > 0.0 && !nyquist);
                // Box-Muller: two unit Gaussians
                let u1 = rng.unit().max(1e-7);
                let u2 = rng.unit();
                let r = (-2.0 * u1.ln()).sqrt();
                noise.push(
                    C::new(r * (TAU * u2).cos(), r * (TAU * u2).sin())
                        .scale(std::f32::consts::FRAC_1_SQRT_2),
                );
            }
        }
        Cascade {
            length,
            n,
            kx,
            kz,
            omega,
            owned,
            noise,
            amp_from: vec![0.0; m],
            amp_to: vec![0.0; m],
            amp: vec![0.0; m],
            a: vec![C::default(); m],
            b: vec![C::default(); m],
            disp: vec![[0.0; 3]; m],
            grad: vec![[0.0, 0.0, 1.0]; m],
        }
    }

    /// Height, displacement, slopes and Jacobian at time `t`; `blend` runs
    /// from the old to the new spectrum. Returns the highest crest.
    fn update(&mut self, fft: &Fft, t: f32, lambda: f32, blend: f32) -> f32 {
        if blend < 1.0 {
            for i in 0..self.amp.len() {
                self.amp[i] = self.amp_from[i] + (self.amp_to[i] - self.amp_from[i]) * blend;
            }
        } else if self.amp != self.amp_to {
            self.amp.copy_from_slice(&self.amp_to);
        }
        let n = self.n;
        for row in 0..n {
            for col in 0..n {
                let i = row * n + col;
                let j = ((n - row) % n) * n + (n - col) % n;
                if self.amp[i] == 0.0 && self.amp[j] == 0.0 {
                    self.a[i] = C::default();
                    self.b[i] = C::default();
                    continue;
                }
                let ph = self.omega[i] * t;
                let e = C::new(ph.cos(), ph.sin());
                // h(k, t) = h0(k) e^{iωt} + conj(h0(-k)) e^{-iωt}
                let h0 = self.noise[i].scale(self.amp[i]);
                let h0m = self.noise[j].scale(self.amp[j]);
                let h = h0.mul(e).add(h0m.conj().mul(e.conj()));
                let k = (self.kx[i] * self.kx[i] + self.kz[i] * self.kz[i]).sqrt();
                // choppy displacement D = -i k/|k| h; packed as h + i Dx and Dz
                let dx = h.times_i().scale(-lambda * self.kx[i] / k);
                let dz = h.times_i().scale(-lambda * self.kz[i] / k);
                self.a[i] = h.add(dx.times_i());
                self.b[i] = dz;
            }
        }
        fft.run_2d(&mut self.a);
        fft.run_2d(&mut self.b);
        let mut top = 0.0f32;
        for i in 0..n * n {
            self.disp[i] = [self.a[i].im, self.a[i].re, self.b[i].re];
            top = top.max(self.a[i].re);
        }
        // slopes and Jacobian by central differences on the periodic grid
        let inv = n as f32 / (2.0 * self.length);
        for row in 0..n {
            let (up, down) = ((row + n - 1) % n, (row + 1) % n);
            for col in 0..n {
                let (left, right) = ((col + n - 1) % n, (col + 1) % n);
                let (l, r) = (self.disp[row * n + left], self.disp[row * n + right]);
                let (u, d) = (self.disp[up * n + col], self.disp[down * n + col]);
                // tangents of the displaced surface along x and z
                let tx = [
                    1.0 + (r[0] - l[0]) * inv,
                    (r[1] - l[1]) * inv,
                    (r[2] - l[2]) * inv,
                ];
                let tz = [
                    (d[0] - u[0]) * inv,
                    (d[1] - u[1]) * inv,
                    1.0 + (d[2] - u[2]) * inv,
                ];
                let nrm = cross(tz, tx);
                let ny = nrm[1].max(1e-3);
                let jac = tx[0] * tz[2] - tx[2] * tz[0];
                self.grad[row * n + col] = [-nrm[0] / ny, -nrm[2] / ny, jac];
            }
        }
        top
    }

    /// Bilinear sample of the displacement at scene point (x, z).
    fn sample_disp(&self, x: f32, z: f32) -> V3 {
        bilinear(&self.disp, self.n, x / self.length, z / self.length)
    }

    fn sample_grad(&self, x: f32, z: f32) -> V3 {
        bilinear(&self.grad, self.n, x / self.length, z / self.length)
    }
}

/// Periodic bilinear sample at texture coordinates (u, v) (1 = one patch).
fn bilinear(data: &[V3], n: usize, u: f32, v: f32) -> V3 {
    let fx = (u - u.floor()) * n as f32;
    let fz = (v - v.floor()) * n as f32;
    let (x0, z0) = (fx.floor() as usize % n, fz.floor() as usize % n);
    let (x1, z1) = ((x0 + 1) % n, (z0 + 1) % n);
    let (tx, tz) = (fx - fx.floor(), fz - fz.floor());
    let at = |x: usize, z: usize| data[z * n + x];
    let mut out = [0.0; 3];
    for (c, o) in out.iter_mut().enumerate() {
        let top = at(x0, z0)[c] * (1.0 - tx) + at(x1, z0)[c] * tx;
        let bottom = at(x0, z1)[c] * (1.0 - tx) + at(x1, z1)[c] * tx;
        *o = top * (1.0 - tz) + bottom * tz;
    }
    out
}

/// The waves of one sea area, as FFT cascades.
#[derive(Clone, Debug)]
pub struct Ocean {
    pub beaufort: u8,
    /// Significant wave height, metres (after the art-style scale).
    pub hs: f32,
    /// Peak period of the spectrum, seconds.
    pub peak_period: f32,
    /// Wind direction (radians, 0 = towards +Z).
    pub wind_dir: f32,
    pub cascades: Vec<Cascade>,
    fft: Fft,
    choppy_from: f32,
    choppy_to: f32,
    choppy: f32,
    /// When the last change of wind began and how long the sea takes to follow.
    change_t: f32,
    change_s: f32,
    /// Time of the last update.
    pub time: f32,
    /// Highest crest of the last update, metres.
    pub top: f32,
    gamma: f32,
    spread: f32,
    choppiness: f32,
    small_cut_m: f32,
    min_period: f32,
    period_factor: f32,
    height_scale: f32,
    hs_table: [f32; 13],
}

impl Ocean {
    /// A calm sea for area `area` (a port id: neighbouring seas differ), with
    /// the grid size from the data (`sea.fft_size`).
    pub fn new(kit: &Kit, seed: u64, area: u64) -> Self {
        Self::with_size(kit, seed, area, kit.num("sea.fft_size") as usize)
    }

    /// Same with an explicit grid size (tests use small grids).
    pub fn with_size(kit: &Kit, seed: u64, area: u64, n: usize) -> Self {
        let lengths = [kit.num("sea.cascade_0_m"), kit.num("sea.cascade_1_m")];
        // wave numbers: the large patch takes the long waves up to where its
        // grid still resolves them well, the small patch everything shorter
        let k_cut = PI * n as f32 / lengths[0] * kit.num("sea.cascade_split");
        let bands = [(0.0, k_cut), (k_cut, f32::INFINITY)];
        let cascades = lengths
            .iter()
            .zip(bands)
            .enumerate()
            .map(|(i, (&l, (lo, hi)))| Cascade::new(seed, area, i, l, n, lo, hi))
            .collect();
        let mut hs_table = [0.0; 13];
        for (b, h) in hs_table.iter_mut().enumerate() {
            *h = kit.num(&format!("sea.hs.{b}"));
        }
        let mut o = Ocean {
            beaufort: 0,
            hs: 0.0,
            peak_period: 0.0,
            wind_dir: 0.0,
            cascades,
            fft: Fft::new(n),
            choppy_from: 0.0,
            choppy_to: 0.0,
            choppy: 0.0,
            change_t: 0.0,
            change_s: kit.num("sea.change_s"),
            time: 0.0,
            top: 0.0,
            gamma: kit.num("sea.jonswap_gamma"),
            spread: kit.num("sea.spread_s"),
            choppiness: kit.num("sea.choppiness"),
            small_cut_m: kit.num("sea.shortest_wave_m"),
            min_period: kit.num("sea.min_period"),
            period_factor: kit.num("sea.period_factor"),
            height_scale: kit.num("sea.height_scale"),
            hs_table,
        };
        o.set_wind(0, 0.0, 0.0);
        o.finish_change();
        o.update(0.0);
        o
    }

    /// Waves for wind force `beaufort` (0..12) blowing towards `wind_dir`;
    /// the sea follows within `sea.change_s` seconds from time `t`.
    pub fn set_wind(&mut self, beaufort: u8, wind_dir: f32, t: f32) {
        let bft = beaufort.min(12);
        self.beaufort = bft;
        self.wind_dir = wind_dir;
        self.hs = self.hs_table[usize::from(bft)] * self.height_scale;
        self.peak_period = (self.period_factor * self.hs.max(0.01).sqrt()).max(self.min_period);
        let wp = TAU / self.peak_period;
        let (gamma, s, cut) = (self.gamma, self.spread, TAU / self.small_cut_m.max(0.01));
        let wind = [wind_dir.sin(), wind_dir.cos()];
        // spectral density per bin (JONSWAP x Mitsuyasu spreading), unscaled
        let density = |kx: f32, kz: f32| -> f32 {
            let k = (kx * kx + kz * kz).sqrt();
            if k <= 0.0 || k > cut {
                return 0.0;
            }
            let w = (G * k).sqrt();
            let sigma = if w <= wp { 0.07 } else { 0.09 };
            let r = (-(w - wp).powi(2) / (2.0 * sigma * sigma * wp * wp)).exp();
            let s_w = G * G / w.powi(5) * (-1.25 * (wp / w).powi(4)).exp() * gamma.powf(r);
            // dω/dk = g / (2 ω); polar to cartesian: / k
            let s_k = s_w * G / (2.0 * w) / k;
            let cos_half = ((kx * wind[0] + kz * wind[1]) / k).clamp(-1.0, 1.0);
            // cos^2s(θ/2) = ((1 + cos θ) / 2)^s
            let d = ((1.0 + cos_half) / 2.0).powf(s);
            s_k * d
        };
        let mut total = 0.0f64;
        for c in &mut self.cascades {
            let dk2 = (TAU / c.length).powi(2);
            for i in 0..c.amp_to.len() {
                let p = if c.owned[i] {
                    density(c.kx[i], c.kz[i]) * dk2
                } else {
                    0.0
                };
                c.amp_to[i] = p;
                total += f64::from(p);
            }
        }
        // variance of the height field is 2 sum(P): scale to (Hs / 4)^2
        let target = (self.hs / 4.0).powi(2);
        let scale = if total > 0.0 {
            (f64::from(target) / (2.0 * total)) as f32
        } else {
            0.0
        };
        for c in &mut self.cascades {
            c.amp_from.copy_from_slice(&c.amp);
            for p in &mut c.amp_to {
                *p = (*p * scale).sqrt();
            }
        }
        self.choppy_from = self.choppy;
        self.choppy_to = self.choppiness * (f32::from(bft) / 12.0).sqrt();
        self.change_t = t;
    }

    /// Waves from the simulation's weather (`weather.at`): wind force and
    /// the compass direction the wind comes FROM (degrees clockwise from
    /// north). In the view north is -Z and east +X.
    pub fn set_weather(&mut self, wind_bft: u8, wind_from_deg: u16, t: f32) {
        self.set_wind(wind_bft, travel_angle(wind_from_deg), t);
    }

    /// Skips the transition: the new sea is there at once.
    pub fn finish_change(&mut self) {
        for c in &mut self.cascades {
            c.amp.copy_from_slice(&c.amp_to);
            c.amp_from.copy_from_slice(&c.amp_to);
        }
        self.choppy = self.choppy_to;
        self.change_t = f32::NEG_INFINITY;
    }

    /// Computes the wave fields at time `t` (seconds). The result depends
    /// only on seed, area, wind and t.
    pub fn update(&mut self, t: f32) {
        self.time = t;
        let blend = if self.change_s > 0.0 {
            ((t - self.change_t) / self.change_s).clamp(0.0, 1.0)
        } else {
            1.0
        };
        // smooth start and end of the change
        let blend = blend * blend * (3.0 - 2.0 * blend);
        self.choppy = self.choppy_from + (self.choppy_to - self.choppy_from) * blend;
        let lambda = self.choppy;
        let fft = &self.fft;
        // the cascades are independent: one thread each for full-size grids
        self.top = if self.cascades[0].n >= 64 {
            std::thread::scope(|scope| {
                let jobs: Vec<_> = self
                    .cascades
                    .iter_mut()
                    .map(|c| scope.spawn(move || c.update(fft, t, lambda, blend)))
                    .collect();
                jobs.into_iter()
                    .map(|j| j.join().expect("wave thread"))
                    .fold(0.0f32, f32::max)
            })
        } else {
            self.cascades
                .iter_mut()
                .map(|c| c.update(fft, t, lambda, blend))
                .fold(0.0f32, f32::max)
        };
    }

    /// Displacement (x, height, z) of the water particle resting at (x, z)
    /// at the time of the last update.
    pub fn displace(&self, x: f32, z: f32) -> V3 {
        let mut d = [0.0; 3];
        for c in &self.cascades {
            let s = c.sample_disp(x, z);
            d = [d[0] + s[0], d[1] + s[1], d[2] + s[2]];
        }
        d
    }

    /// Water height above calm level at the fixed point (x, z): finds the
    /// particle that the waves carry to (x, z) with a few fixed-point steps.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let (mut x0, mut z0) = (x, z);
        for _ in 0..3 {
            let d = self.displace(x0, z0);
            x0 = x - d[0];
            z0 = z - d[2];
        }
        self.displace(x0, z0)[1]
    }

    /// Slope (dh/dx, dh/dz) and Jacobian at the particle resting at (x, z).
    pub fn grad(&self, x: f32, z: f32) -> V3 {
        let mut g = [0.0, 0.0, 1.0];
        for c in &self.cascades {
            let s = c.sample_grad(x, z);
            g = [g[0] + s[0], g[1] + s[1], g[2] + s[2] - 1.0];
        }
        g
    }

    /// The highest a crest can rise for the current wind (about 1.2 Hs).
    pub fn max_height(&self) -> f32 {
        self.hs * 1.2
    }
}

/// Jacobian below which the water counts as foam: the middle of the soft
/// edge the water shader draws white caps with (from 0.3 above
/// `sea.foam_jacobian` down to 0.1 below it), so the gallery mesh and the statistics show what
/// the game shows.
pub fn foam_below(kit: &Kit) -> f32 {
    kit.num("sea.foam_jacobian") + 0.1
}

/// A square sea patch as a mesh (gallery, tests): a grid of the displaced
/// water surface, flat-shaded, foam where the surface folds together.
#[derive(Clone, Debug)]
pub struct SeaSurface {
    /// Resting grid points (x, z), (cells + 1)^2 of them.
    grid: Vec<[f32; 2]>,
    /// Grid point of every triangle corner, three per face.
    corner: Vec<u32>,
    /// Displaced grid points of the last update (scratch, reused).
    moved: Vec<V3>,
    foamy: Vec<bool>,
    pub mesh: Mesh,
    water: u8,
    crest: u8,
    foam: u8,
    foam_jacobian: f32,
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
            patterns: vec![0; n],
            uvs: vec![[0.0; 2]; n],
            shades: Vec::new(),
            sockets: Vec::new(),
        };
        let moved = vec![[0.0; 3]; grid.len()];
        let foamy = vec![false; grid.len()];
        SeaSurface {
            grid,
            corner,
            moved,
            foamy,
            mesh,
            water,
            crest: kit.color("sea.crest"),
            foam: kit.color("sea.foam"),
            foam_jacobian: foam_below(kit),
        }
    }

    /// Moves every vertex to its place for a patch centred at `origin`
    /// (x, z) at the ocean's last update, recomputes flat normals and paints
    /// crests and foam. No allocation per frame.
    pub fn update(&mut self, ocean: &Ocean, origin: [f32; 2]) {
        let top = ocean.max_height().max(1e-3);
        for ((m, f), r) in self
            .moved
            .iter_mut()
            .zip(self.foamy.iter_mut())
            .zip(&self.grid)
        {
            let (x, z) = (r[0] + origin[0], r[1] + origin[1]);
            let d = ocean.displace(x, z);
            *m = [r[0] + d[0], d[1], r[1] + d[2]];
            *f = ocean.grad(x, z)[2] < self.foam_jacobian;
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
            let foam = self.corner[f..f + 3]
                .iter()
                .filter(|&&k| self.foamy[k as usize])
                .count()
                >= 2;
            let color = if foam {
                self.foam
            } else if y > 0.45 && ocean.beaufort >= 4 {
                self.crest
            } else {
                self.water
            };
            self.mesh.colors[f..f + 3].fill(color);
        }
    }
}

/// Hull size of a ship, metres: length and beam at the waterline and how
/// deep it floats (draft).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hull {
    pub length: f32,
    pub beam: f32,
    pub draft: f32,
}

/// Where the ship lies in the water: heave (m), pitch and roll (radians),
/// and their rates. Pitch is positive bow up, roll positive starboard down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShipMotion {
    pub heave: f32,
    pub heave_v: f32,
    pub pitch: f32,
    pub pitch_v: f32,
    pub roll: f32,
    pub roll_v: f32,
}

/// Number of buoyancy points under a hull: 4 along x 3 across.
pub const BUOYANCY_POINTS: usize = 12;

/// A ship as a rigid body held at its anchor point (no drift, no yaw):
/// heave, pitch and roll from buoyancy at twelve points under the hull.
#[derive(Clone, Debug, PartialEq)]
pub struct ShipBody {
    pub hull: Hull,
    pub motion: ShipMotion,
    /// Mass with added water mass (inertia) and without (weight), kg.
    pub mass: f32,
    pub mass_dry: f32,
    /// Moments of inertia about the beam (pitch) and length (roll) axes.
    pub inertia_pitch: f32,
    pub inertia_roll: f32,
    /// Buoyancy points (along, across) from the centre, metres; across
    /// positive to starboard.
    pub points: [[f32; 2]; BUOYANCY_POINTS],
    /// Waterplane area per point, m².
    area: f32,
    /// Height of the centre of gravity above the waterline, metres.
    cog: f32,
    /// Vertical damping per point, N s/m, and extra roll damping, N m s.
    damping: f32,
    roll_damping: f32,
    /// Deepest a point can be pushed under: draft plus freeboard.
    depth_max: f32,
}

impl ShipBody {
    pub fn new(kit: &Kit, hull: Hull) -> Self {
        let fill = kit.num("ship.waterplane_fill");
        let wp_area = hull.length * hull.beam * fill;
        let area = wp_area / BUOYANCY_POINTS as f32;
        // floats at its draft in calm water: displaced water = mass
        let mass_dry = RHO * wp_area * hull.draft;
        // added water mass moves with the hull but weighs nothing
        let mass = mass_dry * (1.0 + kit.num("ship.added_mass"));
        let kp = kit.num("ship.gyration_pitch") * hull.length;
        let kr = kit.num("ship.gyration_roll") * hull.beam;
        let (al, ab) = (kit.num("ship.points_along"), kit.num("ship.points_across"));
        let mut points = [[0.0; 2]; BUOYANCY_POINTS];
        for i in 0..4 {
            for j in 0..3 {
                let u = (i as f32 / 3.0 - 0.5) * 2.0 * al * hull.length / 2.0;
                let v = (j as f32 - 1.0) * ab * hull.beam / 2.0;
                points[i * 3 + j] = [u, v];
            }
        }
        // heave damping as a share of critical: c = 2 ζ sqrt(k m)
        let stiffness = RHO * G * wp_area;
        let c_crit = 2.0 * (stiffness * mass).sqrt();
        // extra roll damping as a share of critical for the roll stiffness
        // of the waterplane (sum of area v²)
        let roll_stiffness = RHO * G * area * points.iter().map(|p| p[1] * p[1]).sum::<f32>();
        let inertia_roll = mass * kr * kr;
        let roll_damping =
            kit.num("ship.roll_damping") * 2.0 * (roll_stiffness * inertia_roll).sqrt();
        ShipBody {
            hull,
            motion: ShipMotion::default(),
            mass,
            mass_dry,
            inertia_pitch: mass * kp * kp,
            inertia_roll,
            points,
            area,
            cog: kit.num("ship.cog_above_waterline") * hull.draft,
            damping: kit.num("ship.damping") * c_crit / BUOYANCY_POINTS as f32,
            roll_damping,
            depth_max: hull.draft * kit.num("ship.depth_max_factor"),
        }
    }

    /// World position (x, y, z) of a body point (across, up, along) relative
    /// to the waterline centre, for the ship at `pos` with `heading`.
    fn to_world(&self, pos: [f32; 2], heading: f32, p: V3) -> V3 {
        let m = &self.motion;
        // R = Ry(heading) Rx(-pitch) Rz(roll), as the view turns the model
        let (sr, cr) = m.roll.sin_cos();
        let p1 = [p[0] * cr - p[1] * sr, p[0] * sr + p[1] * cr, p[2]];
        let (sp, cp) = (-m.pitch).sin_cos();
        let p2 = [p1[0], p1[1] * cp - p1[2] * sp, p1[1] * sp + p1[2] * cp];
        let (sh, ch) = heading.sin_cos();
        let p3 = [p2[0] * ch + p2[2] * sh, p2[1], -p2[0] * sh + p2[2] * ch];
        [pos[0] + p3[0], m.heave + p3[1], pos[1] + p3[2]]
    }

    /// Advances the body by `dt` seconds on the ocean as last updated, with
    /// the waves scaled by `wave_scale` (1 in open water, less where shallow
    /// water calms them). Stable for any frame time: long steps are split.
    pub fn step(&mut self, ocean: &Ocean, pos: [f32; 2], heading: f32, wave_scale: f32, dt: f32) {
        let n = (dt / (1.0 / 120.0)).ceil().clamp(1.0, 600.0) as usize;
        let h = dt / n as f32;
        for _ in 0..n {
            let (mut force, mut t_pitch, mut t_roll) = (0.0f32, 0.0f32, 0.0f32);
            let cog = self.to_world(pos, heading, [0.0, self.cog, 0.0]);
            let (sh, ch) = heading.sin_cos();
            // body axes in the horizontal plane: forward and starboard
            let fwd = [sh, ch];
            let starboard = [-ch, sh];
            for &[u, v] in &self.points {
                // model x is port (starboard is -x)
                let bottom = self.to_world(pos, heading, [-v, -self.hull.draft, u]);
                let surface = ocean.height(bottom[0], bottom[2]) * wave_scale;
                let depth = (surface - bottom[1]).clamp(0.0, self.depth_max);
                // vertical speed of the point from heave, pitch and roll rates
                let (du, dv) = (bottom[0] - pos[0], bottom[2] - pos[1]);
                let along = du * fwd[0] + dv * fwd[1];
                let across = du * starboard[0] + dv * starboard[1];
                let vy =
                    self.motion.heave_v + along * self.motion.pitch_v - across * self.motion.roll_v;
                let wet = if depth > 0.0 { 1.0 } else { 0.0 };
                let f = RHO * G * self.area * depth - self.damping * vy * wet;
                force += f;
                // lever arms from the centre of gravity, horizontally
                let (lx, lz) = (bottom[0] - cog[0], bottom[2] - cog[2]);
                let l_along = lx * fwd[0] + lz * fwd[1];
                let l_across = lx * starboard[0] + lz * starboard[1];
                t_pitch += f * l_along;
                t_roll -= f * l_across;
            }
            let m = &mut self.motion;
            let acc = (force - self.mass_dry * G) / self.mass;
            m.heave_v += acc * h;
            m.heave += m.heave_v * h;
            m.pitch_v += t_pitch / self.inertia_pitch * h;
            m.roll_v += (t_roll - self.roll_damping * m.roll_v) / self.inertia_roll * h;
            m.pitch += m.pitch_v * h;
            m.roll += m.roll_v * h;
        }
    }

    /// Puts the ship at rest on calm water (heave 0, level).
    pub fn settle(&mut self) {
        self.motion = ShipMotion::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_matches_a_direct_sum() {
        let n = 8;
        let fft = Fft::new(n);
        let input: Vec<C> = (0..n)
            .map(|i| C::new(i as f32 * 0.3 - 1.0, (i * i) as f32 * 0.1))
            .collect();
        let mut out = input.clone();
        fft.run(&mut out, 0, 1);
        for (x, o) in out.iter().enumerate() {
            let mut s = C::default();
            for (k, v) in input.iter().enumerate() {
                let a = TAU * (k * x) as f32 / n as f32;
                s = s.add(v.mul(C::new(a.cos(), a.sin())));
            }
            assert!(
                (s.re - o.re).abs() < 1e-4 && (s.im - o.im).abs() < 1e-4,
                "{x}: {s:?} vs {o:?}"
            );
        }
    }
}
