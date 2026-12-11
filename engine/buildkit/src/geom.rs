//! Integer geometry on the 1 m raster: eight directions, unit steps,
//! polygons, point-in-polygon and snapping.

use crate::{Pt, PtDm};
use serde::{Deserialize, Serialize};

/// Length of one diagonal step (√2 m) in millimetres, rounded down.
pub const DIAGONAL_STEP_MM: u64 = 1414;

/// The eight directions counter-clockwise from east.
pub(crate) const DIRS: [Pt; 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

/// Sub-metre scale of seeds: 1/64 m.
pub(crate) const SEED_SCALE: i64 = 64;

/// A rectangle in whole metres: south-west corner and size.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    /// Contains a point given in 1/`scale` m, edges included.
    pub(crate) fn contains_scaled(&self, p: (i64, i64), scale: i64) -> bool {
        let (x0, y0) = (self.x as i64 * scale, self.y as i64 * scale);
        let (x1, y1) = (x0 + self.w as i64 * scale, y0 + self.h as i64 * scale);
        p.0 >= x0 && p.0 <= x1 && p.1 >= y0 && p.1 <= y1
    }

    /// Is the unit cell with this south-west corner inside?
    pub(crate) fn cells_contain(&self, c: Pt) -> bool {
        c.0 >= self.x && c.0 < self.x + self.w && c.1 >= self.y && c.1 < self.y + self.h
    }

    /// The unit cells (south-west corners) inside.
    pub(crate) fn cells(&self) -> impl Iterator<Item = Pt> + '_ {
        (self.y..self.y + self.h.max(0)).flat_map(move |y| (self.x..self.x + self.w.max(0)).map(move |x| (x, y)))
    }
}

/// Direction index of a unit vector, if it is one of the eight.
pub(crate) fn dir_index(v: Pt) -> Option<u8> {
    DIRS.iter().position(|d| *d == v).map(|i| i as u8)
}

/// Direction and step count of a wall from `a` to `b`, if it runs in one
/// of the eight directions.
pub(crate) fn wall_dir(a: Pt, b: Pt) -> Option<(u8, u32)> {
    let (dx, dy) = (b.0 as i64 - a.0 as i64, b.1 as i64 - a.1 as i64);
    if dx == 0 && dy == 0 {
        return None;
    }
    if dx != 0 && dy != 0 && dx.abs() != dy.abs() {
        return None;
    }
    let d = dir_index((dx.signum() as i32, dy.signum() as i32))?;
    Some((d, dx.abs().max(dy.abs()) as u32))
}

pub(crate) fn add(p: Pt, d: u8) -> Pt {
    let v = DIRS[d as usize];
    (p.0 + v.0, p.1 + v.1)
}

/// A unit step as stored: start point and one of the four directions
/// east, north-east, north, north-west.
pub(crate) type StepKey = (Pt, u8);

pub(crate) fn step_key(p: Pt, d: u8) -> StepKey {
    if d < 4 { (p, d) } else { (add(p, d), d - 4) }
}

pub(crate) fn step_len_mm(d: u8) -> u64 {
    if d % 2 == 1 { DIAGONAL_STEP_MM } else { 1000 }
}

/// Twice the signed area (shoelace): counter-clockwise is positive.
/// On the raster this is the area in half square metres.
pub(crate) fn area2(poly: &[Pt]) -> i64 {
    let n = poly.len();
    let mut s = 0i64;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        s += a.0 as i64 * b.1 as i64 - b.0 as i64 * a.1 as i64;
    }
    s
}

/// Length of a closed polygon in millimetres.
pub(crate) fn perimeter_mm(poly: &[Pt]) -> u64 {
    let n = poly.len();
    (0..n)
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (dx, dy) = ((b.0 - a.0).unsigned_abs() as u64, (b.1 - a.1).unsigned_abs() as u64);
            if dx != 0 && dy != 0 { dx * DIAGONAL_STEP_MM } else { (dx + dy) * 1000 }
        })
        .sum()
}

/// Winding number of `p` (in 1/`scale` m) around `poly` (in m). The point
/// must not lie on the polygon.
pub(crate) fn winding(poly: &[Pt], scale: i64, p: (i64, i64)) -> i32 {
    let n = poly.len();
    let mut w = 0;
    for i in 0..n {
        let a = (poly[i].0 as i64 * scale, poly[i].1 as i64 * scale);
        let j = (i + 1) % n;
        let b = (poly[j].0 as i64 * scale, poly[j].1 as i64 * scale);
        let cross = (b.0 - a.0) * (p.1 - a.1) - (p.0 - a.0) * (b.1 - a.1);
        if a.1 <= p.1 {
            if b.1 > p.1 && cross > 0 {
                w += 1;
            }
        } else if b.1 <= p.1 && cross < 0 {
            w -= 1;
        }
    }
    w
}

/// Bounding box of a polygon.
pub(crate) fn bbox(poly: &[Pt]) -> (Pt, Pt) {
    let mut lo = (i32::MAX, i32::MAX);
    let mut hi = (i32::MIN, i32::MIN);
    for p in poly {
        lo = (lo.0.min(p.0), lo.1.min(p.1));
        hi = (hi.0.max(p.0), hi.1.max(p.1));
    }
    (lo, hi)
}

/// Removes spikes (dead-end walls inside a face) and points in the middle
/// of a straight run, then starts at the lowest, then westmost corner.
pub(crate) fn simplify(cycle: &[Pt]) -> Vec<Pt> {
    let Some(start) = cycle.iter().enumerate().min_by_key(|(_, p)| (p.1, p.0)).map(|(i, _)| i) else {
        return Vec::new();
    };
    let mut st: Vec<Pt> = Vec::with_capacity(cycle.len());
    for k in 0..cycle.len() {
        let p = cycle[(start + k) % cycle.len()];
        if st.len() >= 2 && st[st.len() - 2] == p {
            st.pop();
        } else {
            st.push(p);
        }
    }
    // Spikes across the start of the loop.
    loop {
        let n = st.len();
        if n >= 3 && st[n - 2] == st[0] {
            st.pop();
        } else if n >= 3 && st[1] == st[n - 1] {
            st.remove(0);
            st.pop();
        } else {
            break;
        }
    }
    if st.len() < 3 {
        return Vec::new();
    }
    // Drop points where the direction does not change.
    let n = st.len();
    let dir = |a: Pt, b: Pt| ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    let mut out: Vec<Pt> = (0..n)
        .filter(|&i| dir(st[(i + n - 1) % n], st[i]) != dir(st[i], st[(i + 1) % n]))
        .map(|i| st[i])
        .collect();
    if let Some(i) = out.iter().enumerate().min_by_key(|(_, p)| (p.1, p.0)).map(|(i, _)| i) {
        out.rotate_left(i);
    }
    out
}

/// Splits a loop that touches itself in a point into simple loops.
pub(crate) fn split_pinches(poly: &[Pt]) -> Vec<Vec<Pt>> {
    let mut out = Vec::new();
    let mut st: Vec<Pt> = Vec::new();
    for &p in poly {
        if let Some(j) = st.iter().position(|q| *q == p) {
            let lp: Vec<Pt> = st.split_off(j + 1);
            let mut lp2 = vec![p];
            lp2.extend(lp);
            if lp2.len() >= 3 {
                out.push(lp2);
            }
        } else {
            st.push(p);
        }
    }
    if st.len() >= 3 {
        out.push(st);
    }
    out
}

/// Snaps a pointer (decimetres) to the end of a wall from `start`: the
/// nearest of the eight directions, then whole steps, half a step rounding
/// away from the start. The result may equal `start`.
pub fn snap_end(start: Pt, pointer: PtDm) -> Pt {
    let dx = pointer.0 as i64 - start.0 as i64 * 10;
    let dy = pointer.1 as i64 - start.1 as i64 * 10;
    let (ax, ay) = (dx.abs(), dy.abs());
    // tan 22.5° = √2 − 1: ay/ax < √2 − 1  ⇔  (ax + ay)² < 2·ax².
    let near_x = (ax + ay) * (ax + ay) < 2 * ax * ax;
    let near_y = (ax + ay) * (ax + ay) < 2 * ay * ay;
    let (ux, uy, along2) = if near_x {
        (dx.signum(), 0, 2 * ax)
    } else if near_y {
        (0, dy.signum(), 2 * ay)
    } else {
        (dx.signum(), dy.signum(), ax + ay)
    };
    // along2 is twice the distance in dm along each axis.
    let steps = (along2 + 10) / 20;
    let clamp = |v: i64| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    (
        clamp(start.0 as i64 + ux * steps),
        clamp(start.1 as i64 + uy * steps),
    )
}
