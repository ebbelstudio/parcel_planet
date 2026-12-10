//! Site map of a town: ground kind and height on a raster, each cell
//! computed when first asked for.

use super::geom::P;
use crate::params::StreetGen;

/// The ground a town is laid out on, supplied by the game. Points are
/// metres on a face of the game's map.
pub trait SiteGround {
    /// Ground kind at a point: [`DRY`], [`BANK`], [`RIVER`] or [`SEA`].
    fn kind(&self, face: u8, x_m: i64, y_m: i64) -> u8;
    /// Ground height at a point, decimetres.
    fn height_dm(&self, face: u8, x_m: i64, y_m: i64) -> i32;
}

/// Ground kinds, from building land to open sea.
pub const DRY: u8 = 1;
/// Bank or beach: roads may run here, plots may not.
pub const BANK: u8 = 2;
/// River a bridge can cross.
pub const RIVER: u8 = 3;
/// Sea, or a river too wide for a bridge.
pub const SEA: u8 = 4;

pub struct SiteMap<'t, 'a> {
    pub t: &'t (dyn SiteGround + 'a),
    pub p: &'t StreetGen,
    pub face: u8,
    x0: i64,
    y0: i64,
    pub cell: i64,
    n: i64,
    kind: Vec<u8>,
    height: Vec<i32>,
    /// Made ways laid over the ground: polyline, half width and the kind
    /// of ground they count as.
    /// (The last number is a tag of the caller.)
    strips: Vec<(Vec<P>, i64, u8, u8)>,
}

/// Whether `q` lies within `half` of the stretch from `a` to `b`.
fn near_stretch(q: P, a: P, b: P, half: i64) -> bool {
    let (dx, dy) = (i128::from(b.0 - a.0), i128::from(b.1 - a.1));
    let (px, py) = (i128::from(q.0 - a.0), i128::from(q.1 - a.1));
    let len2 = (dx * dx + dy * dy).max(1);
    let t = (px * dx + py * dy).clamp(0, len2);
    // distance from q to a + (b - a) * t / len2, scaled by len2
    let (ex, ey) = (px * len2 - dx * t, py * len2 - dy * t);
    ex * ex + ey * ey <= i128::from(half) * i128::from(half) * len2 * len2
}

const UNSET: i32 = i32::MIN;

impl<'t, 'a> SiteMap<'t, 'a> {
    pub fn new(t: &'t (dyn SiteGround + 'a), p: &'t StreetGen, face: u8, c: P, half: i64) -> Self {
        let cell = i64::from(p.cell_m) * 10;
        let n = 2 * half / cell + 1;
        let cells = (n * n) as usize;
        SiteMap {
            t,
            p,
            face,
            x0: c.0 - half,
            y0: c.1 - half,
            cell,
            n,
            kind: vec![0; cells],
            height: vec![UNSET; cells],
            strips: Vec::new(),
        }
    }

    fn index(&self, p: P) -> Option<usize> {
        let (i, j) = (
            (p.0 - self.x0).div_euclid(self.cell),
            (p.1 - self.y0).div_euclid(self.cell),
        );
        (i >= 0 && j >= 0 && i < self.n && j < self.n).then(|| (j * self.n + i) as usize)
    }

    fn centre_of(&self, k: usize) -> P {
        let (i, j) = (k as i64 % self.n, k as i64 / self.n);
        (
            self.x0 + i * self.cell + self.cell / 2,
            self.y0 + j * self.cell + self.cell / 2,
        )
    }

    /// Lays a made way over the ground: within `half` of the polyline the
    /// ground counts as `kind`, unless it is wetter already. Call before
    /// the first question about the ground.
    pub fn lay(&mut self, pts: Vec<P>, half: i64, kind: u8, tag: u8) {
        self.strips.push((pts, half, kind, tag));
    }

    /// Tag of the made way a point lies on, banks included.
    pub fn made_way(&self, p: P) -> Option<u8> {
        self.made_way_within(p, self.cell / 2)
    }

    /// Tag of the made way no farther from a point than this.
    pub fn made_way_within(&self, p: P, bank: i64) -> Option<u8> {
        self.strips.iter().find(|(pts, half, ..)| pts.windows(2).any(|w| near_stretch(p, w[0], w[1], half + bank))).map(|s| s.3)
    }

    fn kind_at(&self, p: P) -> u8 {
        self.t.kind(self.face, p.0.div_euclid(10), p.1.div_euclid(10))
    }

    /// The made way a point lies on, with half a cell of bank to each
    /// side: land is tested on the raster of the cells, and no test may
    /// step over a way.
    /// Whether the four-sided area `q` touches a made way: tested on a
    /// raster of `step`.
    pub fn on_made_way(&self, q: [P; 4], step: i64) -> bool {
        if self.strips.is_empty() {
            return false;
        }
        let across = |a: P, b: P| ((b.0 - a.0).abs().max((b.1 - a.1).abs()) / step.max(1) + 1).max(1);
        let (nu, nv) = (across(q[0], q[1]), across(q[0], q[3]));
        (0..=nv).any(|j| {
            (0..=nu).any(|i| {
                // between the corners 0 and 1 along u, 3 and 2 on the far side
                let lerp = |a: P, b: P, k: i64, n: i64| (a.0 + (b.0 - a.0) * k / n, a.1 + (b.1 - a.1) * k / n);
                let (near, far) = (lerp(q[0], q[1], i, nu), lerp(q[3], q[2], i, nu));
                self.made_at(lerp(near, far, j, nv)) != 0
            })
        })
    }

    fn made_at(&self, p: P) -> u8 {
        let bank = self.cell / 2;
        self.strips
            .iter()
            .filter(|(pts, half, ..)| pts.windows(2).any(|w| near_stretch(p, w[0], w[1], half + bank)))
            .map(|s| s.2)
            .max()
            .unwrap_or(0)
    }

    /// Ground kind of the cell around a point.
    pub fn kind(&mut self, p: P) -> u8 {
        let made = self.made_at(p);
        let Some(k) = self.index(p) else {
            return self.kind_at(p).max(made);
        };
        if self.kind[k] == 0 {
            self.kind[k] = self.kind_at(self.centre_of(k));
        }
        self.kind[k].max(made)
    }

    /// Height in decimetres of the cell around a point.
    pub fn height(&mut self, p: P) -> i64 {
        let sample = |s: &Self, q: P| s.t.height_dm(s.face, q.0.div_euclid(10), q.1.div_euclid(10));
        let Some(k) = self.index(p) else {
            return i64::from(sample(self, p));
        };
        if self.height[k] == UNSET {
            self.height[k] = sample(self, self.centre_of(k));
        }
        i64::from(self.height[k])
    }
}
