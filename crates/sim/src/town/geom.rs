//! Integer geometry for the town generator: points in decimetres, a
//! bucket grid, oriented rectangles and polyline helpers.

use super::{RoadClass, RoadUse};
use crate::trig::{angle_of, dir};
use serde::{Deserialize, Serialize};

pub type P = (i64, i64);

/// A rectangle of whole cells of the building grid, in grid decimetres
/// from the origin of the town.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellRect {
    pub x_dm: i32,
    pub y_dm: i32,
    pub w_dm: i32,
    pub h_dm: i32,
}

/// The street on one side of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockSide {
    pub class: RoadClass,
    pub usage: RoadUse,
    /// The first stretch of the street along the side, walking around
    /// the block with the block on the left: an edge of the street graph.
    pub segment: u32,
}

/// The building land of a block between the edges of its streets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellBlock {
    pub rect: CellRect,
    /// Legs of the corners cut off at 45 degrees: south-west, south-east,
    /// north-east, north-west; 0 for a square corner.
    pub cut: [u16; 4],
    /// Streets on the south, east, north and west side.
    pub sides: [Option<BlockSide>; 4],
    /// Streets along the cut corners, in the order of `cut`.
    pub diagonals: [Option<BlockSide>; 4],
}

pub fn dist2(a: P, b: P) -> i64 {
    (a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)
}

pub fn dist(a: P, b: P) -> i64 {
    dist2(a, b).isqrt()
}

pub fn cross(o: P, a: P, b: P) -> i64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

/// Point `len` decimetres from `p` at a compass angle.
pub fn step(p: P, deg: i64, len: i64) -> P {
    let (dx, dy) = dir(deg);
    (p.0 + dx * len / 1024, p.1 + dy * len / 1024)
}

/// Smallest difference between two compass angles, 0..=180.
pub fn angle_diff(a: i64, b: i64) -> i64 {
    let d = (a - b).rem_euclid(360);
    d.min(360 - d)
}

/// Closest point on segment a-b to p.
pub fn project(a: P, b: P, p: P) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    if len2 == 0 {
        return a;
    }
    let t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy).clamp(0, len2);
    (a.0 + dx * t / len2, a.1 + dy * t / len2)
}

/// Proper crossing of p-q with a-b: the point where they cross.
pub fn crossing(p: P, q: P, a: P, b: P) -> Option<P> {
    let d1 = cross(a, b, p);
    let d2 = cross(a, b, q);
    let d3 = cross(p, q, a);
    let d4 = cross(p, q, b);
    if d1 != 0 && d2 != 0 && d3 != 0 && d4 != 0 && ((d1 > 0) != (d2 > 0)) && ((d3 > 0) != (d4 > 0))
    {
        let (num, den) = (d1.abs(), d1.abs() + d2.abs());
        Some((p.0 + (q.0 - p.0) * num / den, p.1 + (q.1 - p.1) * num / den))
    } else {
        None
    }
}

/// Buckets of ids over a square area.
pub struct Grid {
    x0: i64,
    y0: i64,
    cell: i64,
    n: i64,
    cells: Vec<Vec<u32>>,
}

impl Grid {
    pub fn new(cx: i64, cy: i64, half: i64, cell: i64) -> Self {
        let n = (2 * half / cell + 1).max(1);
        Grid {
            x0: cx - half,
            y0: cy - half,
            cell,
            n,
            cells: vec![Vec::new(); (n * n) as usize],
        }
    }

    fn range(&self, x0: i64, y0: i64, x1: i64, y1: i64) -> (i64, i64, i64, i64) {
        let c = |v: i64, o: i64| ((v - o).div_euclid(self.cell)).clamp(0, self.n - 1);
        (
            c(x0, self.x0),
            c(y0, self.y0),
            c(x1, self.x0),
            c(y1, self.y0),
        )
    }

    pub fn insert(&mut self, id: u32, a: P, b: P) {
        let (x0, y0, x1, y1) = self.range(a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
        for gy in y0..=y1 {
            for gx in x0..=x1 {
                self.cells[(gy * self.n + gx) as usize].push(id);
            }
        }
    }

    /// Whether two boxes touch the same cells.
    pub fn same_cells(&self, a: (P, P), b: (P, P)) -> bool {
        self.range(a.0.0, a.0.1, a.1.0, a.1.1) == self.range(b.0.0, b.0.1, b.1.0, b.1.1)
    }

    /// Ids in the cells touching a box, sorted, each once.
    pub fn query(&self, a: P, b: P, out: &mut Vec<u32>) {
        out.clear();
        let (x0, y0, x1, y1) = self.range(a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1));
        for gy in y0..=y1 {
            for gx in x0..=x1 {
                out.extend_from_slice(&self.cells[(gy * self.n + gx) as usize]);
            }
        }
        out.sort_unstable();
        out.dedup();
    }
}

/// Two convex polygons overlap by more than `tol`.
pub fn convex_overlap(a: &[P], b: &[P], tol: i64) -> bool {
    for poly in [a, b] {
        for i in 0..poly.len() {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            let axis = (p.1 - q.1, q.0 - p.0);
            let len = (axis.0 * axis.0 + axis.1 * axis.1).isqrt();
            if len == 0 {
                continue;
            }
            let span = |poly: &[P]| {
                let d = poly.iter().map(|v| v.0 * axis.0 + v.1 * axis.1);
                (d.clone().min().unwrap_or(0), d.max().unwrap_or(0))
            };
            let ((a0, a1), (b0, b1)) = (span(a), span(b));
            if a1 - b0 <= tol * len || b1 - a0 <= tol * len {
                return false;
            }
        }
    }
    true
}

/// Squared distance from a segment to a convex polygon (0 if they touch).
pub fn poly_segment_dist2(poly: &[P], a: P, b: P) -> i64 {
    if inside(poly, a) || inside(poly, b) {
        return 0;
    }
    let mut best = i64::MAX;
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        if crossing(a, b, p, q).is_some() {
            return 0;
        }
        best = best
            .min(dist2(project(a, b, p), p))
            .min(dist2(project(p, q, a), a))
            .min(dist2(project(p, q, b), b));
    }
    best
}

/// Drop points that lie within `tol` of the line through their kept
/// neighbours (Douglas-Peucker); the ends stay.
pub fn simplify(pts: &[P], tol: i64) -> Vec<P> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut keep = vec![false; pts.len()];
    keep[0] = true;
    keep[pts.len() - 1] = true;
    let mut stack = vec![(0usize, pts.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let mut far = (0i64, a);
        for i in a + 1..b {
            let d = dist2(project(pts[a], pts[b], pts[i]), pts[i]);
            if d > far.0 {
                far = (d, i);
            }
        }
        if far.0 > tol * tol {
            keep[far.1] = true;
            stack.push((a, far.1));
            stack.push((far.1, b));
        }
    }
    pts.iter()
        .zip(&keep)
        .filter(|(_, k)| **k)
        .map(|(p, _)| *p)
        .collect()
}

/// Twice the signed area of a polygon (positive: counter-clockwise).
pub fn area2(poly: &[P]) -> i64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            a.0 * b.1 - a.1 * b.0
        })
        .sum()
}

pub fn inside(poly: &[P], p: P) -> bool {
    let n = poly.len();
    let mut odd = false;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        if (a.1 > p.1) != (b.1 > p.1) {
            // Side of p relative to the edge, without dividing.
            let s = cross(a, b, p);
            if (s > 0) == (b.1 > a.1) {
                odd = !odd;
            }
        }
    }
    odd
}

/// Length of a polyline.
pub fn length(pts: &[P]) -> i64 {
    pts.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// Point at arc length `s` on a polyline, with the index of its segment.
pub fn along(pts: &[P], s: i64) -> (P, usize) {
    let mut acc = 0;
    for (i, w) in pts.windows(2).enumerate() {
        let len = dist(w[0], w[1]);
        if s <= acc + len || i + 2 == pts.len() {
            let t = (s - acc).clamp(0, len);
            if len == 0 {
                return (w[0], i);
            }
            return (
                (
                    w[0].0 + (w[1].0 - w[0].0) * t / len,
                    w[0].1 + (w[1].1 - w[0].1) * t / len,
                ),
                i,
            );
        }
        acc += len;
    }
    (pts[0], 0)
}

/// Whether `q` lies in the core around `m`. The edge of the core is no
/// circle: three waves, set by where the town stands, pull the radius
/// `r` in and out by up to `swing_permille` each.
pub fn in_core(q: P, m: P, r: i64, swing_permille: u32) -> bool {
    let a = angle_of(q.0 - m.0, q.1 - m.1);
    let ph = (m.0 / 10 * 37 + m.1 / 10 * 91).rem_euclid(360);
    let wave = i64::from(swing_permille) * 1024 / 1000;
    let swing = dir(a + ph).0 * wave
        + dir(2 * a + 3 * ph + 70).0 * wave * 2 / 3
        + dir(3 * a + 5 * ph + 200).0 * wave / 2;
    let r = r * (1024 * 1024 + swing) / (1024 * 1024);
    dist2(q, m) < r * r
}
