//! Site map of a town: ground kind and height on a raster, each cell
//! computed when first asked for.

use super::geom::P;
use crate::terrain::{Terrain, nearest_river};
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
}
