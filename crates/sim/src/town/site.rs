//! Site map of a town: ground kind, height and the direction field on a
//! raster, each cell computed when first asked for.

use super::geom::{Grid, P, dist2, project};
use crate::terrain::{Terrain, nearest_river};
use crate::trig::{angle_of, dir};
use content::{Ground, StreetGen};

/// Ground kinds, from building land to open sea.
pub const DRY: u8 = 1;
/// Bank or beach: roads may run here, plots may not.
pub const BANK: u8 = 2;
/// River a bridge can cross.
pub const RIVER: u8 = 3;
/// Sea, or a river too wide for a bridge.
pub const SEA: u8 = 4;

pub struct SiteMap<'t, 'a> {
    pub t: &'t Terrain<'a>,
    pub p: &'t StreetGen,
    pub face: u8,
    x0: i64,
    y0: i64,
    pub cell: i64,
    n: i64,
    kind: Vec<u8>,
    height: Vec<i32>,
    tensor: Vec<(i32, i32)>,
    /// Lines the field follows (main roads, quays, ring), bucketed.
    guides: Vec<(P, P)>,
    guide_grid: Grid,
    pub market: Option<P>,
    pub base_deg: i64,
    buf: Vec<u32>,
}

const UNSET: i32 = i32::MIN;

impl<'t, 'a> SiteMap<'t, 'a> {
    pub fn new(t: &'t Terrain<'a>, p: &'t StreetGen, face: u8, c: P, half: i64) -> Self {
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
            tensor: vec![(UNSET, UNSET); cells],
            guides: Vec::new(),
            guide_grid: Grid::new(c.0, c.1, half, 1000),
            market: None,
            base_deg: 0,
            buf: Vec::new(),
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

    fn kind_at(&self, p: P) -> u8 {
        let (mx, my) = (p.0.div_euclid(10), p.1.div_euclid(10));
        let g = self.t.params;
        let clear = i64::from(g.plot_clearance_m);
        let inland = self.t.coast.inland_m(self.face, mx, my);
        if inland <= 0 {
            return SEA;
        }
        if let Some((d, r)) = nearest_river(self.t.rivers, self.face, mx, my) {
            let half = u64::from(r.width_m / 2);
            if d <= half {
                return if r.width_m > self.p.bridge_max_m {
                    SEA
                } else {
                    RIVER
                };
            }
            if d <= half + u64::from(g.bank_width_m + g.plot_clearance_m) {
                return BANK;
            }
        }
        if inland <= clear {
            return BANK;
        }
        if self.t.sample(self.face, mx, my).ground == Ground::Water {
            return RIVER;
        }
        DRY
    }

    /// Ground kind of the cell around a point.
    pub fn kind(&mut self, p: P) -> u8 {
        let Some(k) = self.index(p) else {
            return self.kind_at(p);
        };
        if self.kind[k] == 0 {
            self.kind[k] = self.kind_at(self.centre_of(k));
        }
        self.kind[k]
    }

    /// Height in decimetres of the cell around a point.
    pub fn height(&mut self, p: P) -> i64 {
        let sample = |s: &Self, q: P| {
            s.t.sample(s.face, q.0.div_euclid(10), q.1.div_euclid(10))
                .height_dm
        };
        let Some(k) = self.index(p) else {
            return i64::from(sample(self, p));
        };
        if self.height[k] == UNSET {
            self.height[k] = sample(self, self.centre_of(k));
        }
        i64::from(self.height[k])
    }

    /// Add a line the field follows. Call before the field is first read
    /// near it: cells keep what they computed.
    pub fn add_guide(&mut self, pts: &[P]) {
        for w in pts.windows(2) {
            self.guide_grid.insert(self.guides.len() as u32, w[0], w[1]);
            self.guides.push((w[0], w[1]));
        }
    }

    /// Direction tensor (sin 2a, cos 2a, weighted) at a cell centre.
    fn tensor_at(&mut self, c: P) -> (i32, i32) {
        let params = self.p;
        let f = &params.field;
        let (mut s, mut k) = (0i64, 0i64);
        let mut add = |d: P, w: i64| {
            let len2 = d.0 * d.0 + d.1 * d.1;
            if len2 > 0 && w > 0 {
                s += w * 2 * d.0 * d.1 / len2;
                k += w * (d.1 * d.1 - d.0 * d.0) / len2;
            }
        };
        // Weight that halves at `reach` (decimetres) from the source.
        let fade = |w: u32, reach_m: u32, d2: i64| {
            let r2 = i64::from(reach_m) * i64::from(reach_m) * 100;
            i64::from(w) * r2 / (r2 + d2)
        };
        add(dir(self.base_deg), i64::from(f.base));

        let reach = i64::from(f.main.1) * 40;
        let mut near = std::mem::take(&mut self.buf);
        self.guide_grid.query(
            (c.0 - reach, c.1 - reach),
            (c.0 + reach, c.1 + reach),
            &mut near,
        );
        if let Some((d2, (a, b))) = near
            .iter()
            .map(|&i| {
                let (a, b) = self.guides[i as usize];
                (dist2(project(a, b, c), c), (a, b))
            })
            .min()
        {
            add((b.0 - a.0, b.1 - a.1), fade(f.main.0, f.main.1, d2));
        }
        self.buf = near;

        let (mx, my) = (c.0.div_euclid(10), c.1.div_euclid(10));
        let shore_reach = i64::from(f.shore.1) * 6;
        if let Some((d, r)) = nearest_river(self.t.rivers, self.face, mx, my)
            && (d as i64) < shore_reach
        {
            let tangent = r
                .points
                .windows(2)
                .map(|w| {
                    let (a, b) = (
                        (i64::from(w[0].0), i64::from(w[0].1)),
                        (i64::from(w[1].0), i64::from(w[1].1)),
                    );
                    (
                        dist2(project(a, b, (mx, my)), (mx, my)),
                        (b.0 - a.0, b.1 - a.1),
                    )
                })
                .min()
                .map(|(_, t)| t);
            if let Some(t) = tangent {
                let off = (d as i64 - i64::from(r.width_m / 2)).max(0) * 10;
                add(t, fade(f.shore.0, f.shore.1, off * off));
            }
        }
        let inland = self.t.coast.inland_m(self.face, mx, my);
        if inland > 0 && inland < shore_reach {
            let e = 40;
            let at = |dx: i64, dy: i64| self.t.coast.inland_m(self.face, mx + dx, my + dy);
            let g = (at(e, 0) - at(-e, 0), at(0, e) - at(0, -e));
            add(
                (-g.1, g.0),
                fade(f.shore.0, f.shore.1, inland * inland * 100),
            );
        }

        if let Some(m) = self.market {
            let d = (c.0 - m.0, c.1 - m.1);
            add((-d.1, d.0), fade(f.market.0, f.market.1, dist2(c, m)));
        }

        let e = self.cell;
        let g = (
            self.height((c.0 + e, c.1)) - self.height((c.0 - e, c.1)),
            self.height((c.0, c.1 + e)) - self.height((c.0, c.1 - e)),
        );
        let slope = (g.0 * g.0 + g.1 * g.1).isqrt() * 1000 / (2 * e);
        let w = (slope * i64::from(f.contour.0)).min(i64::from(f.contour.1));
        let (mut s2, mut k2) = (s, k);
        let len2 = g.0 * g.0 + g.1 * g.1;
        if len2 > 0 && w > 0 {
            let t = (-g.1, g.0);
            s2 += w * 2 * t.0 * t.1 / len2;
            k2 += w * (t.1 * t.1 - t.0 * t.0) / len2;
        }
        (s2 as i32, k2 as i32)
    }

    fn tensor(&mut self, i: i64, j: i64) -> (i64, i64) {
        let (i, j) = (i.clamp(0, self.n - 1), j.clamp(0, self.n - 1));
        let k = (j * self.n + i) as usize;
        if self.tensor[k].0 == UNSET {
            self.tensor[k] = self.tensor_at(self.centre_of(k));
        }
        (i64::from(self.tensor[k].0), i64::from(self.tensor[k].1))
    }

    /// Main direction of the field at a point: compass angle in 0..180
    /// (the direction and its opposite are the same street).
    pub fn field_deg(&mut self, p: P) -> i64 {
        let fx = p.0 - self.x0 - self.cell / 2;
        let fy = p.1 - self.y0 - self.cell / 2;
        let (i, j) = (fx.div_euclid(self.cell), fy.div_euclid(self.cell));
        let (u, v) = (fx.rem_euclid(self.cell), fy.rem_euclid(self.cell));
        let c = self.cell;
        let (mut s, mut k) = (0, 0);
        for (di, dj, w) in [
            (0, 0, (c - u) * (c - v)),
            (1, 0, u * (c - v)),
            (0, 1, (c - u) * v),
            (1, 1, u * v),
        ] {
            let (ts, tk) = self.tensor(i + di, j + dj);
            s += ts * w / c;
            k += tk * w / c;
        }
        if s == 0 && k == 0 {
            return self.base_deg.rem_euclid(180);
        }
        (angle_of(s, k) / 2).rem_euclid(180)
    }
}
