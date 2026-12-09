//! Lanes, junctions and routes on the streets of a city (Keith,
//! 08.12.2026): vehicles drive along waypoints on their lane, keep to the
//! right and find their way by travel time.
//!
//! The road net is derived from the street layout (`CityStreets`) and is
//! never saved. It follows the drawn streets (client `world/streets.rs`):
//!
//! - A *way* is a chain of built segments of one class between two
//!   junctions or dead ends. Its centre line is clipped at the circle the
//!   junction plate takes (`trim`) and its bends are rounded with the bend
//!   radius.
//! - Every way has one lane per direction, a quarter of the carriageway to
//!   the right of the centre line (right-hand traffic).
//! - A lane is cut into *cells*, each at least one car plus the gap long;
//!   cell boundaries lie at the drives of the plots where possible. At most
//!   one vehicle is in a cell at any time (`traffic`).
//! - A junction joins the lane ends with curves (quadratic Bézier through
//!   the crossing of both lanes); a dead end turns vehicles round in its
//!   turning circle.
//!
//! All geometry is in whole decimetres on the city's face; times are
//! milliseconds of game time. No floating point.

use crate::town::{CityStreets, RoadClass};
use crate::params::TrafficBalance;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub type P = (i64, i64);

/// No index.
pub const NONE: u32 = u32::MAX;

/// Scale of unit vectors.
pub const S: i64 = 1 << 16;
/// Bends of the centre line below this turn stay sharp (client: 10°),
/// as tan(10°) in permille of the turn's cosine.
const FILLET_MIN_TAN_PERMILLE: i64 = 176;
/// Degrees between two points of a rounded bend (client: 6°).
const FILLET_STEP_DEG: i64 = 6;
/// Points per junction curve.
const CURVE_STEPS: i64 = 6;
/// How far along the lane a car turning out of or into a drive goes.
const DRIVE_TURN_DM: i64 = 30;

pub fn dist(a: P, b: P) -> i64 {
    ((a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)).isqrt()
}

/// Unit vector from `a` to `b`, scaled by `S`.
pub fn unit(a: P, b: P) -> P {
    let l = dist(a, b).max(1);
    ((b.0 - a.0) * S / l, (b.1 - a.1) * S / l)
}

pub fn left(u: P) -> P {
    (-u.1, u.0)
}

pub fn right(u: P) -> P {
    (u.1, -u.0)
}

/// `p` moved `len` dm along the unit vector `u`.
pub fn along(p: P, u: P, len: i64) -> P {
    (p.0 + u.0 * len / S, p.1 + u.1 * len / S)
}

pub fn crs(a: P, b: P) -> i64 {
    a.0 * b.1 - a.1 * b.0
}

pub fn dot(a: P, b: P) -> i64 {
    a.0 * b.0 + a.1 * b.1
}

/// Travel time in ms for `len_dm` at `kmh` (rounded up).
pub fn ms(len_dm: i64, kmh: u32) -> u64 {
    let kmh = i64::from(kmh.max(1));
    ((len_dm.max(0) * 360 + kmh - 1) / kmh) as u64
}

/// Distance in dm covered in `ms` at `kmh`.
pub fn covered_dm(ms: u64, kmh: u32) -> i64 {
    (ms as i64).saturating_mul(i64::from(kmh)) / 360
}

/// One million: factors in parts per million.
pub const PPM: i64 = 1_000_000;

/// Real length of a polyline in dm: east-west steps count `east_ppm`
/// parts per million of a grid decimetre (the row factor of the building
/// grid, docs/konzepte/bauraster.md), north-south steps count in full.
pub fn true_len(pts: &[P], east_ppm: u32) -> i64 {
    if i64::from(east_ppm) == PPM {
        // the same lengths as the positions along the lanes
        return cumulative(pts).last().copied().unwrap_or(0);
    }
    (len_micro(pts, east_ppm) / i128::from(PPM)) as i64
}

/// Real length in millionths of a decimetre, so short steps keep their part.
fn len_micro(pts: &[P], east_ppm: u32) -> i128 {
    let f = i128::from(east_ppm);
    pts.windows(2)
        .map(|w| {
            let dx = i128::from(w[1].0 - w[0].0) * f;
            let dy = i128::from(w[1].1 - w[0].1) * i128::from(PPM);
            (dx * dx + dy * dy).isqrt()
        })
        .sum()
}

/// Real length per grid length of a polyline, parts per million.
fn ratio_ppm(pts: &[P], east_ppm: u32) -> u32 {
    let geo = len_micro(pts, PPM as u32);
    if geo == 0 {
        return PPM as u32;
    }
    ((len_micro(pts, east_ppm) * i128::from(PPM) + geo / 2) / geo) as u32
}

/// Cumulative lengths along a polyline.
pub fn cumulative(pts: &[P]) -> Vec<i64> {
    let mut out = Vec::with_capacity(pts.len());
    let mut d = 0;
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            d += dist(pts[i - 1], *p);
        }
        out.push(d);
    }
    out
}

/// Point at arc length `s` along a polyline with cumulative lengths `cum`.
pub fn point_at(pts: &[P], cum: &[i64], s: i64) -> P {
    let s = s.clamp(0, *cum.last().unwrap_or(&0));
    let i = cum
        .partition_point(|&c| c <= s)
        .clamp(1, pts.len().max(2) - 1);
    if pts.len() < 2 {
        return pts.first().copied().unwrap_or((0, 0));
    }
    let (a, b) = (pts[i - 1], pts[i]);
    let l = (cum[i] - cum[i - 1]).max(1);
    let t = s - cum[i - 1];
    (a.0 + (b.0 - a.0) * t / l, a.1 + (b.1 - a.1) * t / l)
}

/// The part of a polyline between arc lengths `a` and `b`.
pub fn slice(pts: &[P], cum: &[i64], a: i64, b: i64) -> Vec<P> {
    let mut out = vec![point_at(pts, cum, a)];
    for (i, &c) in cum.iter().enumerate() {
        if c > a && c < b {
            out.push(pts[i]);
        }
    }
    out.push(point_at(pts, cum, b));
    out
}

/// Arc length of the point of the polyline nearest to `p`, and its distance.
pub fn project(pts: &[P], cum: &[i64], p: P) -> (i64, i64) {
    let mut best = (0, i64::MAX);
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1], pts[i]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dy * dy;
        let t = if l2 == 0 {
            0
        } else {
            ((p.0 - a.0) * dx + (p.1 - a.1) * dy).clamp(0, l2)
        };
        let q = if l2 == 0 {
            a
        } else {
            (a.0 + dx * t / l2, a.1 + dy * t / l2)
        };
        let d = dist(p, q);
        if d < best.1 {
            best = (cum[i - 1] + dist(a, q), d);
        }
    }
    best
}

/// Signed distance of `p` from the polyline: positive to the right of the
/// direction of travel. Returns (distance, side).
pub fn lateral(pts: &[P], p: P) -> (i64, i64) {
    let mut best = (i64::MAX, 0);
    for i in 1..pts.len() {
        let (a, b) = (pts[i - 1], pts[i]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dy * dy;
        if l2 == 0 {
            continue;
        }
        let t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy).clamp(0, l2);
        let q = (a.0 + dx * t / l2, a.1 + dy * t / l2);
        let d = dist(p, q);
        if d < best.0 {
            // right of a→b: cross(b-a, p-a) < 0
            let c = crs((dx, dy), (p.0 - a.0, p.1 - a.1));
            best = (
                d,
                if c < 0 {
                    1
                } else if c > 0 {
                    -1
                } else {
                    0
                },
            );
        }
    }
    best
}

/// Points of a cubic Bézier curve from `a` to `b`, leaving `a` in
/// direction `ua` and reaching `b` in direction `ub` (unit vectors scaled
/// by S): the smooth way between two headings.
pub fn smooth(a: P, ua: P, b: P, ub: P, steps: i64) -> Vec<P> {
    // a third of the chord for gentle turns; a turn back on itself takes
    // longer handles (two thirds of the chord at 180°, as a cubic half
    // circle), else the curve folds to a point at its tip
    let d = dist(a, b);
    let back = (-(ua.0 * ub.0 + ua.1 * ub.1) / S).max(0);
    let r = d / 3 + d * back / (3 * S);
    let (c1, c2) = (along(a, ua, r), along(b, ub, -r));
    let n = steps * steps * steps;
    (0..=steps)
        .map(|k| {
            let (t, u) = (k, steps - k);
            let w = [u * u * u, 3 * u * u * t, 3 * u * t * t, t * t * t];
            (
                (w[0] * a.0 + w[1] * c1.0 + w[2] * c2.0 + w[3] * b.0) / n,
                (w[0] * a.1 + w[1] * c1.1 + w[2] * c2.1 + w[3] * b.1) / n,
            )
        })
        .collect()
}

/// Points of a quadratic Bézier curve from `a` over control `c` to `b`.
pub fn bezier(a: P, c: P, b: P, steps: i64) -> Vec<P> {
    (0..=steps)
        .map(|k| {
            let (t, u) = (k, steps - k);
            let n = steps * steps;
            (
                (u * u * a.0 + 2 * u * t * c.0 + t * t * b.0) / n,
                (u * u * a.1 + 2 * u * t * c.1 + t * t * b.1) / n,
            )
        })
        .collect()
}

/// Where the lines `a + s·ua` and `b + u·ub` cross, if they do not run
/// (nearly) parallel.
pub fn crossing(a: P, ua: P, b: P, ub: P) -> Option<(P, i64, i64)> {
    let det = crs(ua, ub);
    if det.abs() < S * S / 50 {
        return None;
    }
    let d = (b.0 - a.0, b.1 - a.1);
    // a + ua·s = b + ub·u  →  s = cross(d, ub)/det, u = cross(d, ua)/det
    let s = crs(d, ub) * S / det;
    let u = crs(d, ua) * S / det;
    Some((along(a, ua, s), s, u))
}

/// Round every bend of the polyline that turns more than 10° with an arc of
/// `radius` (smaller where the pieces are short), like the client draws it.
fn fillet(pts: &[P], radius: i64) -> Vec<P> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    for i in 1..n - 1 {
        let (p, a, b) = (pts[i - 1], pts[i], pts[i + 1]);
        let (la, lb) = (dist(p, a), dist(a, b));
        let (din, dout) = (unit(p, a), unit(a, b));
        let (c, d) = (crs(din, dout), dot(din, dout));
        if la < 1 || lb < 1 || (d > 0 && c.abs() * 1000 < FILLET_MIN_TAN_PERMILLE * d) {
            out.push(a);
            continue;
        }
        // tan(turn/2) = |sin| / (1 + cos)
        let (tn, td) = (c.abs(), (S * S + d).max(1));
        let room = |l: i64, end: bool| if end { l * 9 / 10 } else { l / 2 };
        let t = (radius * tn / td)
            .min(room(la, i == 1))
            .min(room(lb, i == n - 2));
        let r = t * td / tn.max(1);
        let start = along(a, din, -t);
        let end = along(a, dout, t);
        let centre = along(start, if c > 0 { left(din) } else { right(din) }, r);
        // turn in whole degrees, counter-clockwise positive
        let ain = crate::trig::angle_of(din.0, din.1);
        let aout = crate::trig::angle_of(dout.0, dout.1);
        let turn_cw = (aout - ain + 540).rem_euclid(360) - 180;
        let turn = -turn_cw;
        let steps = (turn.abs() + FILLET_STEP_DEG - 1) / FILLET_STEP_DEG;
        let v = (start.0 - centre.0, start.1 - centre.1);
        out.push(start);
        for k in 1..steps.max(1) {
            let phi = turn * k / steps;
            let (sn, cs) = crate::trig::dir(phi);
            out.push((
                centre.0 + (v.0 * cs - v.1 * sn) / 1024,
                centre.1 + (v.0 * sn + v.1 * cs) / 1024,
            ));
        }
        out.push(end);
    }
    out.push(pts[n - 1]);
    out.dedup();
    out
}

/// Where the polyline first gets `r` away from its first point: the point
/// and the index of the point after it.
fn circle_exit(line: &[P], r: i64) -> Option<(P, usize)> {
    let o = *line.first()?;
    for i in 1..line.len() {
        if dist(o, line[i]) >= r {
            let (a, b) = (line[i - 1], line[i]);
            let (mut lo, mut hi) = (0i64, 1024i64);
            while hi - lo > 1 {
                let mid = (lo + hi) / 2;
                let q = (
                    a.0 + (b.0 - a.0) * mid / 1024,
                    a.1 + (b.1 - a.1) * mid / 1024,
                );
                if dist(o, q) >= r {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let q = (a.0 + (b.0 - a.0) * hi / 1024, a.1 + (b.1 - a.1) * hi / 1024);
            return Some((q, i));
        }
    }
    None
}

/// Clip a polyline by circles around both ends.
fn clip(line: &[P], ra: i64, rb: i64) -> Vec<P> {
    let total: i64 = cumulative(line).last().copied().unwrap_or(0);
    let by_circles = || -> Option<Vec<P>> {
        let mut a = if ra > 0 {
            let (p, i) = circle_exit(line, ra)?;
            let mut v = vec![p];
            v.extend_from_slice(&line[i..]);
            v
        } else {
            line.to_vec()
        };
        let end = *line.last()?;
        if rb > 0 {
            a.reverse();
            if a.first() != Some(&end) {
                return None;
            }
            let (p, i) = circle_exit(&a, rb)?;
            let mut v = vec![p];
            v.extend_from_slice(&a[i..]);
            v.reverse();
            a = v;
            if dist(a[0], end) < rb - 1 {
                return None;
            }
        }
        (a.len() >= 2).then_some(a)
    };
    if let Some(v) = by_circles() {
        return v;
    }
    // too short for both circles: share what there is
    let (mut ta, mut tb) = (ra, rb);
    if ta + tb > total - 5 {
        let f = (total - 5).max(0);
        let sum = (ta + tb).max(1);
        ta = ta * f / sum;
        tb = tb * f / sum;
    }
    let cum = cumulative(line);
    slice(line, &cum, ta, (total - tb).max(ta))
}

/// Drop points closer than `min` to the one kept before (the ends stay).
fn thin(pts: &[P], min: i64) -> Vec<P> {
    let mut out: Vec<P> = Vec::with_capacity(pts.len());
    for (i, &p) in pts.iter().enumerate() {
        match out.last() {
            Some(&q) if dist(p, q) < min => {
                if i + 1 == pts.len() && out.len() > 1 {
                    *out.last_mut().expect("kept") = p;
                } else if i + 1 == pts.len() {
                    out.push(p);
                }
            }
            _ => out.push(p),
        }
    }
    out
}

/// Offset a polyline sideways to the right by `off` dm. The direction at a
/// point is taken over neighbours at least `off` away, so that short pieces
/// do not tilt it.
fn offset_right(pts: &[P], off: i64) -> Vec<P> {
    let n = pts.len();
    let reach = off.max(10);
    (0..n)
        .map(|i| {
            let mut a = i;
            while a > 0 && dist(pts[a], pts[i]) < reach {
                a -= 1;
            }
            let mut b = i;
            while b + 1 < n && dist(pts[b], pts[i]) < reach {
                b += 1;
            }
            along(pts[i], right(unit(pts[a], pts[b])), off)
        })
        .collect()
}

/// Keep an offset line (one point for each centre point, as
/// `offset_right` makes it) in the sidewalk band `lo..=hi` dm from the
/// centre line, sampled about every metre. A point that left the band is
/// moved to `off` from its nearest centre point when that lies near its
/// own centre point (around the outside of a sharp bend, at a short hook);
/// else it is dropped (on the inside of a bend tighter than the offset,
/// where the plain offset line folds back over the road).
fn band_line(centre: &[P], line: Vec<P>, off: i64, (lo, hi): (i64, i64)) -> Vec<P> {
    const STEP: i64 = 10;
    let to_off = |q: P, p: P| {
        let d = dist(p, q).max(1);
        (q.0 + (p.0 - q.0) * off / d, q.1 + (p.1 - q.1) * off / d)
    };
    let mut samples: Vec<(P, P)> = Vec::new();
    for i in 1..line.len().min(centre.len()) {
        let (a, b) = (line[i - 1], line[i]);
        let (ca, cb) = (centre[i - 1], centre[i]);
        let m = (dist(a, b).max(dist(ca, cb)) / STEP).max(1);
        for j in 0..m {
            let lerp = |x: P, y: P| (x.0 + (y.0 - x.0) * j / m, x.1 + (y.1 - x.1) * j / m);
            samples.push((lerp(a, b), lerp(ca, cb)));
        }
    }
    if let (Some(&p), Some(&c)) = (line.last(), centre.last()) {
        samples.push((p, c));
    }
    let n = samples.len();
    let mut out: Vec<P> = samples
        .into_iter()
        .enumerate()
        .filter_map(|(k, (p, c))| {
            if (lo..=hi).contains(&lateral(centre, p).0) {
                return Some(p);
            }
            if k == 0 || k + 1 == n {
                return Some(to_off(c, p));
            }
            let q = nearest_on(centre, p);
            (dist(q, c) <= off).then(|| to_off(q, p))
        })
        .collect();
    out.dedup();
    straighten(&thin(&out, 2), 1)
}

/// Does a sidewalk line leave the band anywhere (checked every metre)?
/// Then the way is too tight for a sidewalk there, as on the inside of a
/// hairpin, and the line cuts across.
fn squeezed(centre: &[P], line: &[P], (lo, hi): (i64, i64)) -> bool {
    let cum = cumulative(line);
    let len = cum.last().copied().unwrap_or(0);
    (0..=len / 10).any(|k| {
        let d = lateral(centre, point_at(line, &cum, (k * 10).min(len))).0;
        !(lo..=hi).contains(&d)
    })
}

/// Drop points that lie within `tol` dm of the straight line between their
/// kept neighbours.
fn straighten(pts: &[P], tol: i64) -> Vec<P> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let mut out = vec![pts[0]];
    let mut i = 0;
    while i + 1 < pts.len() {
        // reach as far as every point in between stays close to the chord
        let mut j = i + 1;
        while j + 1 < pts.len() {
            let (a, c) = (pts[i], pts[j + 1]);
            let l = dist(a, c).max(1);
            let ok = pts[i + 1..=j]
                .iter()
                .all(|&b| crs((c.0 - a.0, c.1 - a.1), (b.0 - a.0, b.1 - a.1)).abs() <= tol * l);
            if !ok {
                break;
            }
            j += 1;
        }
        out.push(pts[j]);
        i = j;
    }
    out
}

/// Nearest point to `p` on the polyline `pts`.
fn nearest_on(pts: &[P], p: P) -> P {
    let mut best = (i64::MAX, pts.first().copied().unwrap_or(p));
    for w in pts.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l2 = dx * dx + dy * dy;
        if l2 == 0 {
            continue;
        }
        let t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy).clamp(0, l2);
        let q = (a.0 + dx * t / l2, a.1 + dy * t / l2);
        let d = dist(p, q);
        if d < best.0 {
            best = (d, q);
        }
    }
    best.1
}

/// Least distance in dm over which the direction at a lane end is taken.
const DIR_REACH: i64 = 20;

/// The first of `pts` at least `DIR_REACH` from `from`, else the last one
/// that differs from it.
fn reach(pts: impl Iterator<Item = P>, from: P) -> P {
    let mut last = from;
    for p in pts {
        if p != from {
            last = p;
            if dist(p, from) >= DIR_REACH {
                break;
            }
        }
    }
    last
}

/// One direction of a way: a lane on the right.
#[derive(Clone, Debug)]
pub struct Dir {
    pub way: u32,
    pub forward: bool,
    /// Junction at the start and at the end.
    pub from_j: u32,
    pub to_j: u32,
    /// Slot of this lane in `Junction::outs` of `from_j` and `ins` of `to_j`.
    pub from_slot: u32,
    pub to_slot: u32,
    pub speed_kmh: u32,
    /// Arm of this lane's way at `from_j` and at `to_j`
    /// (`Junction::arms`).
    pub from_arm: u32,
    pub to_arm: u32,
    pub lane: Vec<P>,
    pub cum: Vec<i64>,
    /// The lane cut off before the start and after the end for the stop
    /// lines (from the edge of the junction plate; empty where not cut).
    /// Cars cover them as part of the junction.
    pub head: Vec<P>,
    pub tail: Vec<P>,
    /// Cell boundaries as arc lengths: first 0, last the lane length.
    pub bounds: Vec<i64>,
    /// Index of the first cell; cell k lies between bounds k and k+1.
    pub first_cell: u32,
    /// Real length per grid length of the lane, parts per million: lanes
    /// are laid out in grid decimetres, travel times use real lengths.
    pub ratio_ppm: u32,
}

impl Dir {
    pub fn len(&self) -> i64 {
        *self.cum.last().unwrap_or(&0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn cells(&self) -> u32 {
        self.bounds.len() as u32 - 1
    }

    pub fn start(&self) -> P {
        self.lane[0]
    }

    pub fn end(&self) -> P {
        *self.lane.last().expect("lane has points")
    }

    /// Unit direction at the start and at the end of the lane.
    /// Direction at the start, towards the first point at least
    /// `DIR_REACH` away (short pieces at the ends do not tilt it).
    fn start_dir(&self) -> P {
        let a = self.lane[0];
        unit(a, reach(self.lane.iter().copied(), a))
    }

    /// Direction at the end, from the last point at least `DIR_REACH` away.
    fn end_dir(&self) -> P {
        let b = *self.lane.last().expect("lane has points");
        unit(reach(self.lane.iter().rev().copied(), b), b)
    }
}

/// A way: a chain of built segments of one class.
#[derive(Clone, Debug)]
pub struct Way {
    pub class: RoadClass,
    pub segments: Vec<u32>,
    /// Centre line as drawn (clipped and rounded), from the first node.
    pub centre: Vec<P>,
    /// Half the carriageway and half the whole street.
    pub half_road_dm: i64,
    /// Kerb line: half carriageway and the parking strip.
    pub kerb_dm: i64,
    pub half_width_dm: i64,
    /// Forward and backward direction.
    pub dirs: [u32; 2],
    /// Middle of the sidewalk on the right and on the left of the forward
    /// direction, both from the first node.
    pub sidewalk: [Vec<P>; 2],
    /// A sidewalk that leaves its band somewhere because the way is too
    /// tight there (right, left).
    pub squeezed: [bool; 2],
}

/// A way that meets a junction.
#[derive(Clone, Copy, Debug)]
pub struct Arm {
    pub way: u32,
    /// The way begins here (its first node); else it ends here.
    pub at_start: bool,
    /// Unit direction away from the junction.
    pub out: P,
}

/// A junction, a dead end or the closing point of a ring.
#[derive(Clone, Debug)]
pub struct Junction {
    pub node: u32,
    pub at: P,
    /// Radius of the junction plate (where the ways begin).
    pub trim_dm: i64,
    /// Dead end: centre and drivable radius of the turning circle.
    pub turn: Option<(P, i64)>,
    pub ins: Vec<u32>,
    pub outs: Vec<u32>,
    /// Time through the junction from `ins[i]` to `outs[o]` at
    /// `[i * outs.len() + o]`; `NONE` where not allowed (U-turn).
    pub legs: Vec<u32>,
    /// Length of each leg in dm.
    pub leg_len: Vec<u32>,
    /// Speed of each leg: straight on at the speed of the road, turning
    /// at `junction_speed_kmh`.
    pub leg_kmh: Vec<u32>,
    /// The ways that meet here, counter-clockwise.
    pub arms: Vec<Arm>,
    /// People cross every arm here (three or more arms): zebra crossings,
    /// unmarked on lanes.
    pub crossings: bool,
    /// Traffic lights (a main road takes part).
    pub signal: bool,
    /// Where the signal cycle of this junction starts (ms).
    pub signal_offset_ms: u64,
    /// With lights: first occupancy key of its arms (`RoadNet::hop_key`).
    pub signal_key: u32,
}

/// Where a plot's drive meets its lanes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Access {
    /// Per direction of the way: lane and cell boundary where a car
    /// arriving leaves the lane.
    pub at: [(u32, u32); 2],
    /// Where a car setting off joins the lane (ahead of a parked car,
    /// the same as `at` at a drive).
    pub leave: [(u32, u32); 2],
    /// Front of the plot (on the pavement line).
    pub front: P,
}

/// One piece of a planned trip: a cell of a lane or a pass through a
/// junction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Elem {
    Cell { dir: u32, k: u32 },
    Junction { j: u32, from: u32, to: u32 },
}

/// A route: the lanes in order from the start drive to the end drive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    /// Lanes in order.
    pub dirs: Vec<u32>,
    /// Cell boundary where the trip enters the first lane and leaves the
    /// last one.
    pub from_bound: u32,
    pub to_bound: u32,
    /// Free-flow time and length from drive to drive.
    pub ms: u64,
    pub len_dm: i64,
}

/// Reusable buffers of the route search.
#[derive(Default)]
pub struct Scratch {
    stamp: u32,
    seen: Vec<u32>,
    g: Vec<u64>,
    prev: Vec<u32>,
    start: Vec<u32>,
    heap: BinaryHeap<Reverse<(u64, u32)>>,
}

impl Scratch {
    fn reset(&mut self, n: usize) {
        if self.seen.len() < n {
            self.seen.resize(n, 0);
            self.g.resize(n, u64::MAX);
            self.prev.resize(n, NONE);
            self.start.resize(n, NONE);
        }
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.fill(0);
            self.stamp = 1;
        }
        self.heap.clear();
    }

    fn g(&self, i: u32) -> u64 {
        if self.seen[i as usize] == self.stamp {
            self.g[i as usize]
        } else {
            u64::MAX
        }
    }

    fn set(&mut self, i: u32, g: u64, prev: u32, start: u32) {
        let i = i as usize;
        self.seen[i] = self.stamp;
        self.g[i] = g;
        self.prev[i] = prev;
        self.start[i] = start;
    }
}

/// What a traffic light shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Green for the cars of this arm.
    Green(u32),
    /// Amber, then red for all: the cars of this arm clear the junction.
    Clear(u32),
    /// Green for all pedestrians.
    Walk,
}

/// The road net of one city.
#[derive(Clone, Debug, Default)]
pub struct RoadNet {
    pub ways: Vec<Way>,
    pub dirs: Vec<Dir>,
    pub junctions: Vec<Junction>,
    /// Per plot: where its drive meets the lanes (None without a built road).
    pub access: Vec<Option<Access>>,
    /// Lane of every cell.
    pub cell_dir: Vec<u32>,
    pub junction_kmh: u32,
    /// Shortest cell: a car and the gap in a standing queue.
    pub spacing_dm: i64,
    max_kmh: u32,
    /// Signal phases: green per arm in turn, each followed by the
    /// clearance (amber and all red), then green for pedestrians.
    pub car_green_ms: u64,
    pub car_clear_ms: u64,
    pub walk_green_ms: u64,
    /// Sidewalks, corners and crossings.
    pub walk: crate::walkways::WalkNet,
    /// Parking stands (`parking`).
    pub stands: crate::parking::Stands,
    /// Street time: movements take this many times longer on the clock.
    pub slow: u64,
    /// East-west length of a grid decimetre in this city, parts per
    /// million (the row factor at the city's origin).
    pub east_ppm: u32,
}

impl RoadNet {
    pub fn cells(&self) -> usize {
        self.cell_dir.len()
    }

    /// Game time in ms to move `len_dm` at `kmh` (street time).
    pub fn street_ms(&self, len_dm: i64, kmh: u32) -> u64 {
        ms(len_dm, kmh) * self.slow
    }

    /// Distance in dm moved in `t` ms of game time at `kmh`.
    pub fn street_dm(&self, t: u64, kmh: u32) -> i64 {
        covered_dm(t, kmh) / self.slow.max(1) as i64
    }

    /// Game time in ms to drive `len_dm` grid decimetres along lane `d`.
    pub fn lane_ms(&self, d: &Dir, len_dm: i64) -> u64 {
        self.street_ms(len_dm * i64::from(d.ratio_ppm) / PPM, d.speed_kmh)
    }

    /// Real length per grid length of an element's path, parts per million.
    pub fn elem_ratio_ppm(&self, e: Elem, pts: &[P]) -> u32 {
        match e {
            Elem::Cell { dir, .. } => self.dirs[dir as usize].ratio_ppm,
            Elem::Junction { .. } => ratio_ppm(pts, self.east_ppm),
        }
    }

    /// Element index: cells first, then junctions.
    pub fn elem_count(&self) -> usize {
        self.cell_dir.len() + self.junctions.len()
    }

    pub fn elem_index(&self, e: Elem) -> u32 {
        match e {
            Elem::Cell { dir, k } => self.dirs[dir as usize].first_cell + k,
            Elem::Junction { j, .. } => self.cell_dir.len() as u32 + j,
        }
    }

    /// Build the net from a city's streets.
    /// `east_ppm`: the row factor of the building grid at the city's
    /// origin (`grid::PlanetGrid::row_factor_ppm`); 1,000,000 where the
    /// city lies on no grid row yet.
    pub fn build(st: &CityStreets, widths_dm: [u32; 3], t: &TrafficBalance, east_ppm: u32) -> RoadNet {
        let nn = st.nodes.len();
        let pos = |n: u32| -> P {
            let p = st.nodes[n as usize];
            (i64::from(p.x_dm), i64::from(p.y_dm))
        };
        let pick = |v: (u32, u32, u32), c: RoadClass| i64::from([v.0, v.1, v.2][c.index()]);
        let half_road = |c: RoadClass| i64::from(t.carriageway_dm(c.index())) / 2;
        // the kerb: behind the parking strip
        let kerb = |c: RoadClass| half_road(c) + pick(t.parking_dm, c);
        let half_width = |c: RoadClass| i64::from(widths_dm[c.index()]) / 2;
        // arms per node: (segment, other node)
        let mut arms: Vec<Vec<u32>> = vec![Vec::new(); nn];
        for (si, s) in st.segments.iter().enumerate() {
            // footpaths carry no cars: the street before one ends blind
            // and turns cars round (streets.turn_square_m)
            if s.built && s.a != s.b && s.usage != crate::town::RoadUse::Footpath {
                arms[s.a as usize].push(si as u32);
                arms[s.b as usize].push(si as u32);
            }
        }
        let seg = |si: u32| &st.segments[si as usize];
        let other = |si: u32, n: u32| {
            let s = seg(si);
            if s.a == n { s.b } else { s.a }
        };
        let bend: Vec<bool> = arms
            .iter()
            .map(|a| a.len() == 2 && seg(a[0]).class == seg(a[1]).class)
            .collect();
        // chains
        let mut used = vec![false; st.segments.len()];
        let mut chains: Vec<(Vec<u32>, Vec<u32>)> = Vec::new();
        let walk = |start: u32, first: u32, used: &mut Vec<bool>| {
            let (mut nodes, mut segs) = (vec![start], Vec::new());
            let (mut n, mut s) = (start, first);
            loop {
                used[s as usize] = true;
                segs.push(s);
                n = other(s, n);
                nodes.push(n);
                if !bend[n as usize] {
                    break;
                }
                match arms[n as usize].iter().find(|&&x| !used[x as usize]) {
                    Some(&x) => s = x,
                    None => break,
                }
            }
            (nodes, segs)
        };
        let mut junction_node = vec![false; nn];
        for n in 0..nn {
            if !arms[n].is_empty() && !bend[n] {
                junction_node[n] = true;
                for &s in &arms[n].clone() {
                    if !used[s as usize] {
                        chains.push(walk(n as u32, s, &mut used));
                    }
                }
            }
        }
        // rings of bends only: close them at their first node
        for n in 0..nn {
            if let Some(&s) = arms[n].iter().find(|&&s| !used[s as usize]) {
                junction_node[n] = true;
                chains.push(walk(n as u32, s, &mut used));
            }
        }
        let mut node_j = vec![NONE; nn];
        let mut junctions: Vec<Junction> = Vec::new();
        for n in 0..nn {
            if junction_node[n] {
                node_j[n] = junctions.len() as u32;
                junctions.push(Junction {
                    node: n as u32,
                    at: pos(n as u32),
                    trim_dm: 0,
                    turn: None,
                    ins: Vec::new(),
                    outs: Vec::new(),
                    legs: Vec::new(),
                    leg_len: Vec::new(),
                    leg_kmh: Vec::new(),
                    arms: Vec::new(),
                    crossings: false,
                    signal: false,
                    signal_offset_ms: 0,
                    signal_key: NONE,
                });
            }
        }
        // Trims: like the client, from the arms' widths and directions.
        let (curb, extra) = (i64::from(t.curb_radius_dm), i64::from(t.turning_extra_dm));
        let mut outward: Vec<Vec<(u32, Vec<P>)>> = vec![Vec::new(); nn];
        for (ci, (nodes, _)) in chains.iter().enumerate() {
            let line: Vec<P> = nodes.iter().map(|&n| pos(n)).collect();
            let rev: Vec<P> = line.iter().rev().copied().collect();
            outward[nodes[0] as usize].push((ci as u32, line));
            outward[*nodes.last().expect("chain") as usize].push((ci as u32, rev));
        }
        let class_of = |ci: usize| seg(chains[ci].1[0]).class;
        for j in &mut junctions {
            let n = j.node as usize;
            let list = &outward[n];
            if list.len() == 1 {
                let hr = kerb(class_of(list[0].0 as usize));
                let r = hr + extra;
                j.trim_dm = extra + (r * r - hr * hr).isqrt();
                let u = unit(list[0].1[0], list[0].1[1]);
                let car_half = i64::from(t.car_width_dm) / 2;
                j.turn = Some((along(j.at, u, extra), (r - car_half).max(hr / 2 + 1)));
                continue;
            }
            let mut dirs: Vec<P> = list.iter().map(|(_, l)| unit(l[0], l[1])).collect();
            let mut tr = 0;
            for _round in 0..3 {
                let arms: Vec<(P, i64, i64)> = (0..list.len())
                    .map(|k| {
                        let c = class_of(list[k].0 as usize);
                        (dirs[k], kerb(c), half_width(c))
                    })
                    .collect();
                tr = trim(&arms, curb);
                for (k, (_, l)) in list.iter().enumerate() {
                    let p = circle_exit(l, tr.max(5)).map_or(*l.last().expect("line"), |x| x.0);
                    if p != l[0] {
                        dirs[k] = unit(l[0], p);
                    }
                }
            }
            j.trim_dm = tr;
        }
        let trim_of = |n: u32| {
            if node_j[n as usize] == NONE {
                0
            } else {
                junctions[node_j[n as usize] as usize].trim_dm
            }
        };
        let arm_count: Vec<usize> = outward.iter().map(Vec::len).collect();
        let radius = i64::from(t.bend_radius_dm);
        let mut ways = Vec::new();
        let mut dirs: Vec<Dir> = Vec::new();
        let mut seg_way = vec![NONE; st.segments.len()];
        for (nodes, segs) in &chains {
            let class = seg(segs[0]).class;
            let line: Vec<P> = nodes.iter().map(|&n| pos(n)).collect();
            let (a, b) = (nodes[0], *nodes.last().expect("chain"));
            let cut = clip(&thin(&line, 20), trim_of(a), trim_of(b));
            let centre = thin(&fillet(&cut, radius), 5);
            let hr = half_road(class);
            let hk = kerb(class);
            let hw = half_width(class);
            let w = ways.len() as u32;
            for &s in segs {
                seg_way[s as usize] = w;
            }
            let speed = t.speed_of(class.index());
            // lanes end at the stop line where people cross
            let clen = cumulative(&centre).last().copied().unwrap_or(0);
            let stop = |n: u32| {
                if arm_count[n as usize] >= 3 {
                    i64::from(t.stop_line_dm).min(clen * 2 / 5)
                } else {
                    0
                }
            };
            let (stop_a, stop_b) = (stop(a), stop(b));
            let mut make = |forward: bool| {
                let mut c = centre.clone();
                if !forward {
                    c.reverse();
                }
                let full = offset_right(&c, hr / 2);
                let fc = cumulative(&full);
                let fl = fc.last().copied().unwrap_or(0);
                let (s0, s1) = if forward {
                    (stop_a, stop_b)
                } else {
                    (stop_b, stop_a)
                };
                let (lane, head, tail) = if s0 + s1 > 0 {
                    let (l0, l1) = (s0, (fl - s1).max(s0 + 1));
                    let head = if s0 > 0 { slice(&full, &fc, 0, l0) } else { Vec::new() };
                    let tail = if s1 > 0 { slice(&full, &fc, l1, fl) } else { Vec::new() };
                    (slice(&full, &fc, l0, l1), head, tail)
                } else {
                    (full, Vec::new(), Vec::new())
                };
                let cum = cumulative(&lane);
                let ratio = ratio_ppm(&lane, east_ppm);
                let (fj, tj) = if forward {
                    (node_j[a as usize], node_j[b as usize])
                } else {
                    (node_j[b as usize], node_j[a as usize])
                };
                dirs.push(Dir {
                    way: w,
                    forward,
                    from_j: fj,
                    to_j: tj,
                    from_slot: 0,
                    to_slot: 0,
                    speed_kmh: speed,
                    from_arm: 0,
                    to_arm: 0,
                    lane,
                    cum,
                    head,
                    tail,
                    bounds: Vec::new(),
                    first_cell: 0,
                    ratio_ppm: ratio,
                });
                dirs.len() as u32 - 1
            };
            let f = make(true);
            let r = make(false);
            let off = (hk + hw) / 2;
            let band = (off - (off - hk) / 2, off + (hw - off) / 2);
            let right_side = band_line(&centre, offset_right(&centre, off), off, band);
            let rev: Vec<P> = centre.iter().rev().copied().collect();
            let mut left_side = band_line(&centre, offset_right(&rev, off), off, band);
            left_side.reverse();
            let tight = [
                squeezed(&centre, &right_side, (hk, hw)),
                squeezed(&centre, &left_side, (hk, hw)),
            ];
            ways.push(Way {
                class,
                segments: segs.clone(),
                centre,
                half_road_dm: hr,
                kerb_dm: hk,
                half_width_dm: hw,
                dirs: [f, r],
                squeezed: tight,
                sidewalk: [right_side, left_side],
            });
        }
        // arms of the junctions, counter-clockwise
        for (wi, w) in ways.iter().enumerate() {
            let d = &dirs[w.dirs[0] as usize];
            let cum = cumulative(&w.centre);
            let len = cum.last().copied().unwrap_or(0);
            let reach = len.min(60);
            let first = w.centre[0];
            let last = *w.centre.last().expect("centre");
            let ends = [
                (d.from_j, true, unit(first, point_at(&w.centre, &cum, reach))),
                (d.to_j, false, unit(last, point_at(&w.centre, &cum, len - reach))),
            ];
            for (j, at_start, out) in ends {
                junctions[j as usize].arms.push(Arm {
                    way: wi as u32,
                    at_start,
                    out,
                });
            }
        }
        let cycle_seed = u64::from(t.signal_car_green_ms) * 7 + 3_001;
        for (ji, j) in junctions.iter_mut().enumerate() {
            j.arms.sort_by_key(|a| {
                let deg = crate::trig::angle_of(a.out.0, a.out.1);
                ((450 - deg).rem_euclid(360), a.way, a.at_start)
            });
            j.crossings = j.arms.len() >= 3;
            j.signal = j.crossings
                && j
                    .arms
                    .iter()
                    .any(|a| ways[a.way as usize].class == RoadClass::Main);
            j.signal_offset_ms = (ji as u64).wrapping_mul(cycle_seed);
        }
        for d in dirs.iter_mut() {
            let arm_of = |j: u32, at_start: bool| {
                junctions[j as usize]
                    .arms
                    .iter()
                    .position(|a| a.way == d.way && a.at_start == at_start)
                    .unwrap_or(0) as u32
            };
            d.from_arm = arm_of(d.from_j, d.forward);
            d.to_arm = arm_of(d.to_j, !d.forward);
        }
        // junction slots
        for (di, d) in dirs.iter_mut().enumerate() {
            let fj = &mut junctions[d.from_j as usize];
            d.from_slot = fj.outs.len() as u32;
            fj.outs.push(di as u32);
            let tj = &mut junctions[d.to_j as usize];
            d.to_slot = tj.ins.len() as u32;
            tj.ins.push(di as u32);
        }
        // cells: boundaries at the drives where they fit
        let spacing = i64::from(t.queue_dm());
        let mut wanted: Vec<Vec<i64>> = vec![Vec::new(); dirs.len()];
        for p in &st.plots {
            let w = seg_way.get(p.segment as usize).copied().unwrap_or(NONE);
            if w == NONE {
                continue;
            }
            for &di in &ways[w as usize].dirs {
                let d = &dirs[di as usize];
                wanted[di as usize]
                    .push(project(&d.lane, &d.cum, (i64::from(p.x_dm), i64::from(p.y_dm))).0);
            }
        }
        let mut cell_dir = Vec::new();
        for (di, d) in dirs.iter_mut().enumerate() {
            let len = d.len();
            let mut bounds = vec![0];
            let w = &mut wanted[di];
            w.sort_unstable();
            for &s in w.iter() {
                let last = *bounds.last().expect("first");
                // keep two cells before the stop line, so its queue stands close
                if s - last >= spacing && len - s >= 2 * spacing {
                    bounds.push(s);
                }
            }
            bounds.push(len);
            // long gaps: cells of one car and the queue gap, counted back
            // from the end (the stop line or the next drive), so a queue
            // stands close; the first cell takes what is left over
            let mut fine = vec![0];
            for k in 1..bounds.len() {
                let (a, b) = (bounds[k - 1], bounds[k]);
                let n = ((b - a) / spacing).max(1);
                for i in (1..n).rev() {
                    fine.push(b - i * spacing);
                }
                fine.push(b);
            }
            fine.dedup();
            if fine.len() < 2 {
                fine = vec![0, len];
            }
            d.first_cell = cell_dir.len() as u32;
            for _ in 1..fine.len() {
                cell_dir.push(di as u32);
            }
            d.bounds = fine;
        }
        // drives: the boundary nearest to the plot front on each lane
        let access = st
            .plots
            .iter()
            .map(|p| {
                let w = seg_way.get(p.segment as usize).copied().unwrap_or(NONE);
                if w == NONE {
                    return None;
                }
                let front = (i64::from(p.x_dm), i64::from(p.y_dm));
                // where a way bends round the corner of a deep plot, the
                // middle of the plot lies nearer the street along its
                // side: there the middle of the front edge counts
                let q = p.corners();
                let edge = (
                    i64::from(q[0].0 + q[1].0) / 2,
                    i64::from(q[0].1 + q[1].1) / 2,
                );
                // a car turns in a curve: it leaves the lane a turn before
                // the drive and joins it a turn after (where the lane is
                // long enough), else at the boundary nearest to the drive
                let place = |di: u32| {
                    let d = &dirs[di as usize];
                    let s = project(&d.lane, &d.cum, front).0;
                    let at_edge = project(&d.lane, &d.cum, edge).0;
                    let s = if (s - at_edge).abs() > i64::from(p.width_dm) / 2 {
                        at_edge
                    } else {
                        s
                    };
                    let near = d
                        .bounds
                        .iter()
                        .enumerate()
                        .min_by_key(|&(_, &b)| (b - s).abs())
                        .map_or(0, |(k, _)| k);
                    let last = d.bounds.len().saturating_sub(1);
                    // stalls spread along a wide plot: turn in before its
                    // first one, never past it
                    let reach = DRIVE_TURN_DM + i64::from(p.width_dm) / 2;
                    let arrive = d
                        .bounds
                        .iter()
                        .rposition(|&b| b <= s - reach)
                        .filter(|&k| k > 0)
                        .unwrap_or(near);
                    let leave = d
                        .bounds
                        .iter()
                        .position(|&b| b >= s + reach)
                        .filter(|&k| k < last)
                        .unwrap_or(near);
                    ((di, arrive as u32), (di, leave as u32))
                };
                let [(a0, l0), (a1, l1)] = ways[w as usize].dirs.map(place);
                Some(Access {
                    at: [a0, a1],
                    leave: [l0, l1],
                    front,
                })
            })
            .collect();
        let max_kmh = {
            let (l, s, m) = t.speed_kmh;
            l.max(s).max(m)
        };
        let mut net = RoadNet {
            ways,
            dirs,
            junctions,
            access,
            cell_dir,
            junction_kmh: t.junction_speed_kmh,
            spacing_dm: spacing,
            max_kmh,
            car_green_ms: u64::from(t.signal_car_green_ms) * u64::from(t.street_slowdown),
            car_clear_ms: u64::from(t.signal_clear_ms) * u64::from(t.street_slowdown),
            walk_green_ms: u64::from(t.signal_walk_green_ms) * u64::from(t.street_slowdown),
            walk: Default::default(),
            stands: Default::default(),
            slow: u64::from(t.street_slowdown.max(1)),
            east_ppm,
        };
        // leg times
        for j in 0..net.junctions.len() {
            let (ni, no) = (net.junctions[j].ins.len(), net.junctions[j].outs.len());
            let mut legs = vec![NONE; ni * no];
            let mut leg_len = vec![0; ni * no];
            let mut leg_kmh = vec![net.junction_kmh; ni * no];
            for i in 0..ni {
                for o in 0..no {
                    let (a, b) = (net.junctions[j].ins[i], net.junctions[j].outs[o]);
                    let same_way = net.dirs[a as usize].way == net.dirs[b as usize].way;
                    let u_turn =
                        same_way && net.dirs[a as usize].forward != net.dirs[b as usize].forward;
                    if u_turn && net.junctions[j].turn.is_none() {
                        continue;
                    }
                    let pts = net.leg(j as u32, a, b);
                    let len = cumulative(&pts).last().copied().unwrap_or(0);
                    let real = true_len(&pts, east_ppm);
                    let (da, db) = (&net.dirs[a as usize], &net.dirs[b as usize]);
                    // straight on (within 30°) a car keeps the road's speed
                    let kmh = if dot(da.end_dir(), db.start_dir()) >= S * 866 / 1000 {
                        da.speed_kmh.min(db.speed_kmh).max(net.junction_kmh)
                    } else {
                        net.junction_kmh
                    };
                    legs[i * no + o] = net.street_ms(real, kmh) as u32;
                    leg_len[i * no + o] = len as u32;
                    leg_kmh[i * no + o] = kmh;
                }
            }
            net.junctions[j].legs = legs;
            net.junctions[j].leg_len = leg_len;
            net.junctions[j].leg_kmh = leg_kmh;
        }
        net.walk = crate::walkways::WalkNet::build(&net, st, t);
        net.stands = crate::parking::Stands::build(&net, st, t);
        let mut key = net.elem_count() as u32;
        for j in &mut net.junctions {
            if j.signal {
                j.signal_key = key;
                key += j.arms.len() as u32;
            }
        }
        net
    }

    /// Occupancy key of a piece of a trip, and whether it is taken only
    /// while entering. A junction with lights lets the cars of the arm with
    /// green follow each other at the headway (only that arm drives), so
    /// each arm has its own key there and a car takes it only as it enters.
    pub fn hop_key(&self, e: Elem) -> (u32, bool) {
        match e {
            Elem::Junction { j, from, .. } if self.junctions[j as usize].signal => (
                self.junctions[j as usize].signal_key + self.dirs[from as usize].to_arm,
                true,
            ),
            _ => (self.elem_index(e), false),
        }
    }

    /// Until when an element entered at `in_ms` and left at `out_ms` is
    /// taken for the next vehicle. At lights the cars of one arm follow
    /// each other through the junction one headway apart; one behind a
    /// slower turning car must not catch up on a faster leg, so the next
    /// enters no sooner than its fastest leg would bring it out a headway
    /// after this one (Prüfbericht 09.12.2026: cars overlapped in junctions).
    pub fn taken_until(&self, e: Elem, in_ms: u64, out_ms: u64, headway: u64) -> u64 {
        match e {
            Elem::Junction { j, from, .. } if self.junctions[j as usize].signal => {
                let jn = &self.junctions[j as usize];
                let i = self.dirs[from as usize].to_slot as usize;
                let n = jn.outs.len();
                let fastest = jn.legs[i * n..(i + 1) * n]
                    .iter()
                    .filter(|&&l| l != NONE)
                    .min()
                    .copied()
                    .map_or(0, u64::from);
                (in_ms + headway).max((out_ms + headway).saturating_sub(fastest))
            }
            _ => out_ms + headway,
        }
    }

    /// Length of one arm's phase: its green and the clearance after it.
    pub fn arm_phase_ms(&self) -> u64 {
        self.car_green_ms + self.car_clear_ms
    }

    /// Length of the signal cycle of junction `j`.
    pub fn signal_cycle(&self, j: u32) -> u64 {
        let n = self.junctions[j as usize].arms.len() as u64;
        n * self.arm_phase_ms() + self.walk_green_ms
    }

    /// Earliest start at or after `t` for something that takes `d` ms,
    /// starting within `[ws, ws + entry)` and done by `ws + wl` in every
    /// cycle of junction `j` (from the window's start if `d` is longer).
    fn signal_next(&self, j: u32, ws: u64, entry: u64, wl: u64, t: u64, d: u64) -> u64 {
        let cycle = self.signal_cycle(j).max(1);
        let off = self.junctions[j as usize].signal_offset_ms % cycle;
        let tt = t + off;
        let base = tt - tt % cycle;
        let s = base + ws;
        let need = d.min(wl);
        let next = if tt >= s && tt < s + entry && tt + need <= s + wl {
            tt
        } else if tt < s {
            s
        } else {
            s + cycle
        };
        next - off
    }

    /// Earliest time at or after `t` a car from `arm` may enter junction
    /// `j`: on its green, clearing it (`d` ms) by the end of the clearance
    /// after it; `t` where there is no signal.
    pub fn signal_car(&self, j: u32, arm: u32, t: u64, d: u64) -> u64 {
        if !self.junctions[j as usize].signal {
            return t;
        }
        let ws = u64::from(arm) * self.arm_phase_ms();
        self.signal_next(j, ws, self.car_green_ms, self.arm_phase_ms(), t, d)
    }

    /// Earliest time at or after `t` people may cross at junction `j`
    /// within the pedestrian green (`d` ms to cross).
    pub fn signal_walk(&self, j: u32, t: u64, d: u64) -> u64 {
        if !self.junctions[j as usize].signal {
            return t;
        }
        let n = self.junctions[j as usize].arms.len() as u64;
        let w = self.walk_green_ms;
        self.signal_next(j, n * self.arm_phase_ms(), w, w, t, d)
    }

    /// Signal state of junction `j` at `t` and when this phase ends.
    pub fn signal_state(&self, j: u32, t: u64) -> (Signal, u64) {
        let cycle = self.signal_cycle(j).max(1);
        let off = self.junctions[j as usize].signal_offset_ms % cycle;
        let p = (t + off) % cycle;
        let n = self.junctions[j as usize].arms.len() as u64;
        let phase = self.arm_phase_ms().max(1);
        if p < n * phase {
            let k = p / phase;
            let into = p - k * phase;
            if into < self.car_green_ms {
                (Signal::Green(k as u32), t + self.car_green_ms - into)
            } else {
                (Signal::Clear(k as u32), t + phase - into)
            }
        } else {
            (Signal::Walk, t + cycle - p)
        }
    }

    /// Path through junction `j` from the end of lane `a` to the start of
    /// lane `b`.
    pub fn leg(&self, j: u32, a: u32, b: u32) -> Vec<P> {
        let (da, db) = (&self.dirs[a as usize], &self.dirs[b as usize]);
        let (p, q) = (da.end(), db.start());
        let jn = &self.junctions[j as usize];
        if let Some((c, r)) = jn.turn {
            // round the turning circle counter-clockwise (a left U-turn)
            let u = unit(jn.at, c);
            let v = left(u);
            let entry = along(c, v, r);
            let exit = along(c, v, -r);
            // in and out along the tangents of lane and circle, no kink
            let back = (-u.0, -u.1);
            let mut out = smooth(p, da.end_dir(), entry, back, 4);
            for k in 1..12 {
                // from +v over -u to -v: angle 90°..270° from u
                let phi = 90 + 15 * k;
                let (sn, cs) = crate::trig::dir(phi);
                out.push((
                    c.0 + (u.0 * cs + v.0 * sn) * r / (1024 * S),
                    c.1 + (u.1 * cs + v.1 * sn) * r / (1024 * S),
                ));
            }
            out.extend(smooth(exit, u, q, db.start_dir(), 4));
            out.dedup();
            return out;
        }
        // lanes cut back to a stop line follow their cut-off piece to the
        // edge of the plate first, so that the curve stays on the carriageway
        let (p2, ue) = match da.tail.as_slice() {
            [.., x, y] if x != y => (*y, unit(reach(da.tail.iter().rev().copied(), *y), *y)),
            _ => (p, da.end_dir()),
        };
        let (q2, us) = match db.head.as_slice() {
            [x, y, ..] if x != y => (*x, unit(*x, reach(db.head.iter().copied(), *x))),
            _ => (q, db.start_dir()),
        };
        let mut out = da.tail.clone();
        match crossing(p2, ue, q2, us) {
            // the lanes must meet ahead of the end and behind the start,
            // and close by: lanes turning almost back on themselves meet
            // far off, and the curve would run out there to a sharp tip
            Some((x, s, u))
                if s > 0
                    && u < 0
                    && dist(x, jn.at) <= 3 * jn.trim_dm.max(10) + 100
                    && dist(p2, x) + dist(x, q2) <= 2 * dist(p2, q2) =>
            {
                out.extend(bezier(p2, x, q2, CURVE_STEPS))
            }
            // nearly straight on, or a sharp turn: along both tangents
            _ => out.extend(smooth(p2, ue, q2, us, CURVE_STEPS)),
        }
        out.extend(db.head.iter().copied());
        if out.first() != Some(&p) {
            out.insert(0, p);
        }
        if out.last() != Some(&q) {
            out.push(q);
        }
        out.dedup();
        out
    }

    /// Polyline of a cell.
    pub fn cell_points(&self, dir: u32, k: u32) -> Vec<P> {
        let d = &self.dirs[dir as usize];
        slice(
            &d.lane,
            &d.cum,
            d.bounds[k as usize],
            d.bounds[k as usize + 1],
        )
    }

    /// Lane point of a boundary.
    pub fn bound_point(&self, dir: u32, k: u32) -> P {
        let d = &self.dirs[dir as usize];
        point_at(&d.lane, &d.cum, d.bounds[k as usize])
    }

    fn leg_ms(&self, j: u32, a: u32, b: u32) -> u32 {
        let jn = &self.junctions[j as usize];
        let (i, o) = (
            self.dirs[a as usize].to_slot,
            self.dirs[b as usize].from_slot,
        );
        jn.legs[i as usize * jn.outs.len() + o as usize]
    }

    /// Fastest route between two plots by free-flow travel time (A*).
    pub fn route(&self, from_plot: u32, to_plot: u32) -> Option<Route> {
        self.route_with(&mut Scratch::default(), from_plot, to_plot)
    }

    /// As `route`, with buffers kept between searches.
    pub fn route_with(&self, sc: &mut Scratch, from_plot: u32, to_plot: u32) -> Option<Route> {
        let a = (*self.access.get(from_plot as usize)?)?;
        let b = (*self.access.get(to_plot as usize)?)?;
        self.route_between(sc, a, b)
    }

    /// Fastest route between two places on the lanes (plot fronts or
    /// parking stands).
    pub fn route_between(&self, sc: &mut Scratch, a: Access, b: Access) -> Option<Route> {
        let goal = b.front;
        let time = |d: &Dir, from: i64, to: i64| self.lane_ms(d, to - from);
        let n = self.dirs.len();
        sc.reset(n);
        // never more than the real time: grid lengths shrink by the row
        // factor where it is below one
        let short = i64::from(self.east_ppm).min(PPM);
        let h = |di: u32| {
            self.street_ms(dist(self.dirs[di as usize].end(), goal) * short / PPM, self.max_kmh)
        };
        // best complete route: (time, last lane, its end boundary, lane
        // before it or NONE for a trip along one lane only)
        let mut best: Option<(u64, u32, u32, u32)> = None;
        let mut direct_from = NONE;
        let dest_bound =
            |di: u32| -> Option<u32> { b.at.iter().find(|x| x.0 == di && x.1 > 0).map(|x| x.1) };
        for &(di, k) in &a.leave {
            let d = &self.dirs[di as usize];
            if k + 1 >= d.bounds.len() as u32 {
                continue;
            }
            let from = d.bounds[k as usize];
            if let Some(kb) = dest_bound(di)
                && kb > k
            {
                let c = time(d, from, d.bounds[kb as usize]);
                if best.is_none_or(|x| c < x.0) {
                    best = Some((c, di, kb, NONE));
                    direct_from = k;
                }
            }
            let c = time(d, from, d.len());
            if c < sc.g(di) {
                sc.set(di, c, NONE, k);
                sc.heap.push(Reverse((c + h(di), di)));
            }
        }
        while let Some(Reverse((f, di))) = sc.heap.pop() {
            if best.is_some_and(|x| f >= x.0) {
                break;
            }
            let gd = sc.g(di);
            if f != gd + h(di) {
                continue;
            }
            let j = self.dirs[di as usize].to_j;
            for &o in &self.junctions[j as usize].outs {
                let leg = self.leg_ms(j, di, o);
                if leg == NONE {
                    continue;
                }
                let od = &self.dirs[o as usize];
                let at = gd + u64::from(leg);
                if let Some(kb) = dest_bound(o) {
                    let c = at + time(od, 0, od.bounds[kb as usize]);
                    if best.is_none_or(|x| c < x.0) {
                        best = Some((c, o, kb, di));
                    }
                }
                let c = at + time(od, 0, od.len());
                if c < sc.g(o) {
                    sc.set(o, c, di, NONE);
                    sc.heap.push(Reverse((c + h(o), o)));
                }
            }
        }
        let (c, last, kb, before) = best?;
        let (dirs, from_bound) = if before == NONE {
            (vec![last], direct_from)
        } else {
            let mut dirs = vec![last];
            let mut cur = before;
            loop {
                dirs.push(cur);
                if sc.start[cur as usize] != NONE {
                    break;
                }
                cur = sc.prev[cur as usize];
                if cur == NONE || dirs.len() > n + 1 {
                    return None;
                }
            }
            dirs.reverse();
            let k = sc.start[dirs[0] as usize];
            (dirs, k)
        };
        let len_dm = self.route_len(&dirs, from_bound, kb);
        Some(Route {
            dirs,
            from_bound,
            to_bound: kb,
            ms: c,
            len_dm,
        })
    }

    fn route_len(&self, dirs: &[u32], from: u32, to: u32) -> i64 {
        let mut len = 0;
        for (i, &di) in dirs.iter().enumerate() {
            let d = &self.dirs[di as usize];
            let a = if i == 0 { d.bounds[from as usize] } else { 0 };
            let b = if i + 1 == dirs.len() {
                d.bounds[to as usize]
            } else {
                d.len()
            };
            len += b - a;
            if i + 1 < dirs.len() {
                let jn = &self.junctions[d.to_j as usize];
                let o = self.dirs[dirs[i + 1] as usize].from_slot as usize;
                len += i64::from(jn.leg_len[d.to_slot as usize * jn.outs.len() + o]);
            }
        }
        len
    }

    /// The pieces of a route in order, with their free-flow times and
    /// whether a vehicle may wait in them (cells long enough to hold one).
    pub fn elems(&self, r: &Route) -> Vec<(Elem, u64, bool)> {
        let mut out = Vec::new();
        for (i, &di) in r.dirs.iter().enumerate() {
            let d = &self.dirs[di as usize];
            let a = if i == 0 { r.from_bound } else { 0 };
            let b = if i + 1 == r.dirs.len() {
                r.to_bound
            } else {
                d.cells()
            };
            // a car waits at red even where the cell is short
            let red_ahead = i + 1 < r.dirs.len() && self.junctions[d.to_j as usize].signal;
            for k in a..b {
                let len = d.bounds[k as usize + 1] - d.bounds[k as usize];
                out.push((
                    Elem::Cell { dir: di, k },
                    self.lane_ms(d, len),
                    len >= self.spacing_dm || (red_ahead && k + 1 == d.cells()),
                ));
            }
            if i + 1 < r.dirs.len() {
                let o = r.dirs[i + 1];
                out.push((
                    Elem::Junction {
                        j: d.to_j,
                        from: di,
                        to: o,
                    },
                    u64::from(self.leg_ms(d.to_j, di, o)),
                    false,
                ));
            }
        }
        out
    }

    /// The element just behind the start of a trip on lane `dir` at
    /// boundary `k`: the cell before it, or the junction the lane leaves.
    pub fn behind(&self, dir: u32, k: u32) -> u32 {
        let d = &self.dirs[dir as usize];
        if k > 0 {
            d.first_cell + k - 1
        } else {
            self.cell_dir.len() as u32 + d.from_j
        }
    }

    /// Polyline of an element of a trip.
    pub fn elem_points(&self, e: Elem) -> Vec<P> {
        match e {
            Elem::Cell { dir, k } => self.cell_points(dir, k),
            Elem::Junction { j, from, to } => self.leg(j, from, to),
        }
    }

    /// Is `p` on the carriageway of lane `dir`, right of the centre line?
    /// Returns the distance from the centre line and the side (1 right).
    pub fn lane_check(&self, dir: u32, p: P) -> (i64, i64) {
        let d = &self.dirs[dir as usize];
        let w = &self.ways[d.way as usize];
        let mut c = w.centre.clone();
        if !d.forward {
            c.reverse();
        }
        match lateral(&c, p) {
            // a way of no length (two arms meeting at one point): on it
            // where it is, the right side has no meaning
            (i64::MAX, _) => (c.first().map_or(i64::MAX, |&q| dist(p, q)), 1),
            found => found,
        }
    }

    /// Is `p` on the asphalt of junction `j` (its plate, turning circle or
    /// one of its ways)?
    pub fn on_junction(&self, j: u32, p: P) -> bool {
        let jn = &self.junctions[j as usize];
        if let Some((c, r)) = jn.turn
            && dist(c, p) <= r + i64::from(self.ways.first().map_or(0, |_| 10))
        {
            return true;
        }
        if dist(jn.at, p) <= jn.trim_dm {
            // inside the plate circle: on the carriageway of an arm or in
            // the plate between them
            return true;
        }
        jn.ins.iter().chain(&jn.outs).any(|&di| {
            let (d, _) = self.lane_check(di, p);
            d <= self.ways[self.dirs[di as usize].way as usize].half_road_dm
        })
    }
}

/// Radius of the junction plate from its arms (unit direction, half
/// carriageway, half width), sorted counter-clockwise or not: the client's
/// rule. Per pair of neighbouring arms the larger of the house-line corner
/// and the far end of the rounded curb.
fn trim(arms: &[(P, i64, i64)], curb: i64) -> i64 {
    if arms.len() < 2 {
        return 0;
    }
    let mut sorted: Vec<(P, i64, i64)> = arms.to_vec();
    // counter-clockwise from +x
    sorted.sort_by_key(|a| {
        let deg = crate::trig::angle_of(a.0.0, a.0.1); // compass, clockwise from +y
        (450 - deg).rem_euclid(360)
    });
    let mut t = 0;
    let n = sorted.len();
    for i in 0..n {
        let (a, b) = (sorted[i], sorted[(i + 1) % n]);
        let (c, d) = (crs(a.0, b.0), dot(a.0, b.0));
        // angle from a to b counter-clockwise below 180°: sin > 0
        if n == 2 && c.abs() * 1000 < 20 * S {
            // straight through
            continue;
        }
        if c <= 0 {
            continue;
        }
        // tan(angle/2) = sin / (1 + cos), at least 0.05
        let (tn, td) = (c, (S * S + d).max(1));
        let hw = a.2.max(b.2);
        let tn_c = tn.max(td / 20);
        t = t.max(hw * td / tn_c);
        // rounded curb corner
        let (na, nb) = (left(a.0), right(b.0));
        let rhs = ((nb.0 * b.1 - na.0 * a.1) / S, (nb.1 * b.1 - na.1 * a.1) / S);
        let det = -crs(a.0, b.0);
        if det.abs() < S * S / 10_000 {
            continue;
        }
        let s = crs(rhs, (-b.0.0, -b.0.1)) * S / det;
        let u = crs(a.0, rhs) * S / det;
        let r = curb.min(2 * hw * tn / td);
        let dd = r * td / tn.max(1);
        t = t.max(s + dd).max(u + dd);
    }
    let widest = arms.iter().map(|a| a.2).max().unwrap_or(0);
    t.min(3 * widest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fillet_rounds_a_right_angle_within_the_radius() {
        let pts = vec![(0, 0), (1000, 0), (1000, 1000)];
        let f = fillet(&pts, 140);
        assert!(f.len() > 5, "{f:?}");
        // every point stays within the corner square
        for p in &f {
            assert!(p.0 <= 1000 && p.1 >= 0, "{p:?}");
        }
        // the arc ends 140 dm from the corner
        assert!(f.contains(&(860, 0)) && f.contains(&(1000, 140)), "{f:?}");
    }

    #[test]
    fn lanes_are_right_of_the_centre_line() {
        let line = vec![(0, 0), (1000, 0)];
        let l = offset_right(&line, 20);
        assert_eq!(l, vec![(0, -20), (1000, -20)]);
        assert_eq!(lateral(&line, (500, -20)), (20, 1));
        assert_eq!(lateral(&line, (500, 20)), (20, -1));
    }

    #[test]
    fn crossings_trim_by_the_house_line_corner() {
        // four arms at right angles, half width 50 dm, half road 25 dm
        let arms: Vec<(P, i64, i64)> = [(S, 0), (0, S), (-S, 0), (0, -S)]
            .iter()
            .map(|&u| (u, 25, 50))
            .collect();
        assert_eq!(trim(&arms, 0), 50);
        // curb radius 5 m: the carriageway edges meet 2.5 m out, the arc
        // reaches 5 m further
        assert_eq!(trim(&arms, 50), 75);
        // straight through needs none
        assert_eq!(trim(&[((S, 0), 25, 50), ((-S, 0), 25, 50)], 50), 0);
    }
}
