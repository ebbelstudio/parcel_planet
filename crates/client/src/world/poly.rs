//! Small polygon helpers for the city view: plot and block outlines come
//! from the game as polygons (`city.plots` outline, `city.blocks` outline).
//! Points are `[x, z]` in whatever plane the caller works in.

use bevy::math::Vec2;

/// Twice the signed area: positive when the points run counter-clockwise
/// (x right, z up).
pub fn area2(pts: &[[f32; 2]]) -> f32 {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum()
}

pub fn centroid(pts: &[[f32; 2]]) -> [f32; 2] {
    let n = pts.len().max(1) as f32;
    [pts.iter().map(|p| p[0]).sum::<f32>() / n, pts.iter().map(|p| p[1]).sum::<f32>() / n]
}

/// Whether `p` lies inside the polygon (even-odd rule).
pub fn contains(pts: &[[f32; 2]], p: [f32; 2]) -> bool {
    let n = pts.len();
    let mut inside = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (pts[i], pts[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// How far +z a straight walk from `from` reaches before it leaves the
/// polygon: the z of the first outline edge it meets beyond `from`, at most
/// `max`. A plot cut slant by a diagonal street ends its front there, not at
/// its rectangle's front.
pub fn reach_z(pts: &[[f32; 2]], from: [f32; 2], max: f32) -> f32 {
    let n = pts.len();
    let mut z = max;
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if (a[0] - from[0]) * (b[0] - from[0]) > 0.0 || a[0] == b[0] {
            continue;
        }
        let t = (from[0] - a[0]) / (b[0] - a[0]);
        let hit = a[1] + t * (b[1] - a[1]);
        if hit > from[1] && hit < z {
            z = hit;
        }
    }
    z
}

/// Triangles of a simple polygon (ear clipping), as index triples.
pub fn triangulate(pts: &[[f32; 2]]) -> Vec<[usize; 3]> {
    // a point repeated (an arc starting where the polygon's edge ends)
    // blocks every ear and left holes in junction sidewalks (Keith's
    // screenshot 09.12.2026): repeats are dropped
    let same = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4;
    let mut idx: Vec<usize> = Vec::with_capacity(pts.len());
    for i in 0..pts.len() {
        if idx.last().is_none_or(|&l| !same(pts[l], pts[i])) {
            idx.push(i);
        }
    }
    while idx.len() > 1 && same(pts[idx[0]], pts[*idx.last().unwrap()]) {
        idx.pop();
    }
    if area2(pts) < 0.0 {
        idx.reverse();
    }
    let cross = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    let mut out = Vec::new();
    if idx.len() < 3 {
        return out;
    }
    let mut guard = 0;
    while idx.len() > 3 && guard < pts.len() * pts.len() {
        guard += 1;
        let n = idx.len();
        let mut cut = None;
        for i in 0..n {
            let (ia, ib, ic) = (idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            if cross(a, b, c) <= 1e-6 {
                continue;
            }
            let blocked = idx.iter().any(|&k| {
                k != ia && k != ib && k != ic && {
                    let p = pts[k];
                    cross(a, b, p) >= 0.0 && cross(b, c, p) >= 0.0 && cross(c, a, p) >= 0.0
                }
            });
            if !blocked {
                cut = Some(i);
                break;
            }
        }
        // degenerate rest: cut the first vertex anyway
        let i = cut.unwrap_or(0);
        out.push([idx[(i + n - 1) % n], idx[i], idx[(i + 1) % n]]);
        idx.remove(i);
    }
    if idx.len() == 3 {
        out.push([idx[0], idx[1], idx[2]]);
    }
    out
}

/// The polygon moved inwards by `d` (each edge shifted along its inner
/// normal, corners mitred, a mitre never longer than three times `d`).
pub fn inset(pts: &[[f32; 2]], d: f32) -> Vec<[f32; 2]> {
    let n = pts.len();
    let ccw = area2(pts) >= 0.0;
    let inner = |a: [f32; 2], b: [f32; 2]| {
        let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
        let l = dx.hypot(dz).max(1e-6);
        // left of the direction is inside for a counter-clockwise polygon
        if ccw { [-dz / l, dx / l] } else { [dz / l, -dx / l] }
    };
    (0..n)
        .map(|i| {
            let (p, a, b) = (pts[(i + n - 1) % n], pts[i], pts[(i + 1) % n]);
            let (n0, n1) = (inner(p, a), inner(a, b));
            let m = [n0[0] + n1[0], n0[1] + n1[1]];
            let dot = (m[0] * n0[0] + m[1] * n0[1]).max(1e-3);
            let k = (d / dot).min(3.0 * d / m[0].hypot(m[1]).max(1e-3));
            [a[0] + m[0] * k, a[1] + m[1] * k]
        })
        .collect()
}

/// Convex hull (counter-clockwise), for small point sets.
pub fn hull(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut p = points.to_vec();
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
    if p.len() < 3 {
        return p;
    }
    let cross = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let mut h: Vec<[f32; 2]> = Vec::new();
    for pass in 0..2 {
        let start = h.len();
        let iter: Box<dyn Iterator<Item = &[f32; 2]>> = if pass == 0 { Box::new(p.iter()) } else { Box::new(p.iter().rev()) };
        for &q in iter {
            while h.len() >= start + 2 && cross(h[h.len() - 2], h[h.len() - 1], q) <= 0.0 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
    }
    h
}

/// Parts of the segment a→b that lie outside the axis-aligned rectangle
/// (min, max).
pub fn outside_rect(a: [f32; 2], b: [f32; 2], min: [f32; 2], max: [f32; 2]) -> Vec<[[f32; 2]; 2]> {
    // Liang-Barsky: the part inside is t0..t1
    let d = [b[0] - a[0], b[1] - a[1]];
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for axis in 0..2 {
        if d[axis].abs() < 1e-9 {
            if a[axis] < min[axis] || a[axis] > max[axis] {
                return vec![[a, b]];
            }
            continue;
        }
        let (mut u0, mut u1) = ((min[axis] - a[axis]) / d[axis], (max[axis] - a[axis]) / d[axis]);
        if u0 > u1 {
            std::mem::swap(&mut u0, &mut u1);
        }
        t0 = t0.max(u0);
        t1 = t1.min(u1);
    }
    if t0 >= t1 {
        return vec![[a, b]];
    }
    let at = |t: f32| [a[0] + d[0] * t, a[1] + d[1] * t];
    let mut out = Vec::new();
    if t0 > 1e-4 {
        out.push([a, at(t0)]);
    }
    if t1 < 1.0 - 1e-4 {
        out.push([at(t1), b]);
    }
    out
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

/// Length of a polyline.
pub fn length(pts: &[[f32; 2]]) -> f32 {
    pts.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// Shortest distance from `p` to the polyline `pts`.
pub fn distance_to(pts: &[[f32; 2]], p: [f32; 2]) -> f32 {
    closest_on(pts, p).map_or(f32::INFINITY, |(c, _)| Vec2::from(c).distance(Vec2::from(p)))
}

/// The point of the polyline `pts` closest to `p`, with the direction of
/// the polyline there (unit).
pub fn closest_on(pts: &[[f32; 2]], p: [f32; 2]) -> Option<([f32; 2], [f32; 2])> {
    let q = Vec2::from(p);
    pts.windows(2)
        .filter_map(|w| {
            let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1]));
            let ab = b - a;
            let dir = ab.try_normalize()?;
            let t = ((q - a).dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
            Some((a + ab * t, dir))
        })
        .min_by(|x, y| x.0.distance_squared(q).total_cmp(&y.0.distance_squared(q)))
        .map(|(c, d)| (c.to_array(), d.to_array()))
}

/// Where `p` lies beside a polyline: the distance along it of the nearest
/// point and the distance to that point, positive to the right of the
/// direction of travel (`(-dz, dx)` in the x, z plane, as procgen paints).
/// Beyond the ends the distance is to the end point, not only across.
pub fn station(pts: &[[f32; 2]], p: [f32; 2]) -> (f32, f32) {
    let q = Vec2::from(p);
    let mut start = 0.0;
    let mut best = (f32::INFINITY, 0.0, 0.0);
    for w in pts.windows(2) {
        let (a, b) = (Vec2::from(w[0]), Vec2::from(w[1]));
        let ab = b - a;
        let l = ab.length();
        if l > 1e-6 {
            let t = ((q - a).dot(ab) / (l * l)).clamp(0.0, 1.0);
            let foot = a + ab * t;
            let d = foot.distance_squared(q);
            if d < best.0 {
                let right = Vec2::new(-ab.y, ab.x) / l;
                best = (d, start + l * t, d.sqrt().copysign((q - foot).dot(right)));
            }
        }
        start += l;
    }
    (best.1, best.2)
}

/// The closed outline `pts` without folds: drops points closer than
/// `min_edge` to the previous one and points where the outline turns back
/// sharply (a spike out and back, more than `max_turn_deg`), until none is
/// left. Moving points of an outline (onto a curve) can fold it like that.
pub fn unfold_ring(pts: &[[f32; 2]], min_edge: f32, max_turn_deg: f32) -> Vec<[f32; 2]> {
    let mut out = pts.to_vec();
    let cos_max = max_turn_deg.to_radians().cos();
    loop {
        let n = out.len();
        if n <= 3 {
            return out;
        }
        let bad = (0..n).find(|&i| {
            let (p, a, b) = (Vec2::from(out[(i + n - 1) % n]), Vec2::from(out[i]), Vec2::from(out[(i + 1) % n]));
            let (u, v) = (a - p, b - a);
            u.length() < min_edge || (u.length() > 1e-6 && v.length() > 1e-6 && u.normalize().dot(v.normalize()) < cos_max)
        });
        match bad {
            Some(i) => {
                out.remove(i);
            }
            None => return out,
        }
    }
}

/// The closed outline `pts` with points added so that no side is longer
/// than `step`.
pub fn densify_ring(pts: &[(f64, f64)], step: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for (i, &a) in pts.iter().enumerate() {
        let b = pts[(i + 1) % pts.len()];
        let n = ((a.0 - b.0).hypot(a.1 - b.1) / step.max(1e-3)).ceil().max(1.0) as usize;
        out.extend((0..n).map(|k| {
            let t = k as f64 / n as f64;
            (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
        }));
    }
    out
}

/// The polyline without its first `from_start` and last `from_end` metres
/// (arc length). Empty when nothing is left.
pub fn cut(pts: &[[f32; 2]], from_start: f32, from_end: f32) -> Vec<[f32; 2]> {
    let total = length(pts);
    let (a, b) = (from_start.max(0.0), total - from_end.max(0.0));
    if b - a < 1e-4 {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut d = 0.0;
    for w in pts.windows(2) {
        let l = dist(w[0], w[1]);
        let at = |x: f32| {
            let t = if l > 1e-9 { ((x - d) / l).clamp(0.0, 1.0) } else { 0.0 };
            [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t]
        };
        if d + l > a && d < b {
            if out.is_empty() {
                out.push(at(a));
            }
            if d + l < b {
                out.push(w[1]);
            } else {
                out.push(at(b));
            }
        }
        d += l;
    }
    out
}

/// Unit direction from the first point of `line` to where the line first
/// reaches `r` away from it (to the last point when it never does).
pub fn heading_at(line: &[Vec2], r: f32) -> Option<Vec2> {
    let o = *line.first()?;
    let p = crossing(line, r).map_or(*line.last()?, |(p, _)| p);
    let d = p - o;
    (d.length() > 1e-4).then(|| d / d.length())
}

/// Where `line` first gets `r` away from its first point, with the index of
/// the point after the crossing.
fn crossing(line: &[Vec2], r: f32) -> Option<(Vec2, usize)> {
    let o = *line.first()?;
    for (i, w) in line.windows(2).enumerate() {
        if w[1].distance(o) < r {
            continue;
        }
        // |w0 + (w1 - w0) s - o| = r, the larger root in [0, 1]
        let (a, d) = (w[0] - o, w[1] - w[0]);
        let (qa, qb, qc) = (d.dot(d), 2.0 * a.dot(d), a.dot(a) - r * r);
        if qa < 1e-9 {
            return Some((w[1], i + 1));
        }
        let s = (-qb + (qb * qb - 4.0 * qa * qc).max(0.0).sqrt()) / (2.0 * qa);
        return Some((w[0] + d * s.clamp(0.0, 1.0), i + 1));
    }
    None
}

/// The polyline with its ends cut back to where it leaves a circle of
/// `from_start` around its first point and of `from_end` around its last;
/// each cut end then runs `lead` metres straight away from its circle's
/// centre before it joins the line. Empty when the circles leave no line.
pub fn clip_circles(pts: &[[f32; 2]], from_start: f32, from_end: f32, lead: f32) -> Vec<[f32; 2]> {
    let line: Vec<Vec2> = pts.iter().map(|p| Vec2::from(*p)).collect();
    let one_end = |line: &[Vec2], r: f32| -> Option<Vec<Vec2>> {
        if r <= 1e-4 {
            return Some(line.to_vec());
        }
        let (p, i) = crossing(line, r)?;
        let dir = (p - line[0]).normalize_or_zero();
        let mut out = vec![p];
        // the straight lead only when the line goes on beyond it
        let rest = &line[i..];
        if rest.first().is_some_and(|q| q.distance(p) > lead * 1.5) {
            out.push(p + dir * lead);
        }
        out.extend_from_slice(rest);
        Some(out)
    };
    let Some(a) = one_end(&line, from_start) else { return Vec::new() };
    let mut back: Vec<Vec2> = a.into_iter().rev().collect();
    let end = *line.last().unwrap_or(&Vec2::ZERO);
    // the end circle is centred on the original last point
    if back.first().is_none_or(|p| p.distance(end) > 1e-4) {
        return Vec::new();
    }
    let Some(b) = one_end(&back, from_end) else { return Vec::new() };
    back = b.into_iter().rev().collect();
    // both cuts must leave the line in order: the start cut lies outside the
    // end circle
    if back.len() < 2 || back[0].distance(end) < from_end - 1e-3 {
        return Vec::new();
    }
    back.iter().map(|p| p.to_array()).collect()
}

/// The polyline with every corner that turns more than `min_deg` rounded by
/// an arc of `radius` (smaller where the neighbouring pieces are short),
/// sampled at most `step_deg` apart.
pub fn fillet(pts: &[[f32; 2]], radius: f32, min_deg: f32, step_deg: f32) -> Vec<[f32; 2]> {
    let n = pts.len();
    if n < 3 {
        return pts.to_vec();
    }
    let unit = |a: [f32; 2], b: [f32; 2]| {
        let l = dist(a, b).max(1e-9);
        [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    };
    let mut out = vec![pts[0]];
    for i in 1..n - 1 {
        let (p, a, b) = (pts[i - 1], pts[i], pts[i + 1]);
        let (la, lb) = (dist(p, a), dist(a, b));
        let (din, dout) = (unit(p, a), unit(a, b));
        let turn = (din[0] * dout[1] - din[1] * dout[0]).atan2(din[0] * dout[0] + din[1] * dout[1]);
        if turn.abs() < min_deg.to_radians() || la < 1e-3 || lb < 1e-3 {
            out.push(a);
            continue;
        }
        let tan = (turn.abs() / 2.0).tan();
        // a corner may use half of a shared piece, nearly all of an end piece
        let room = |l: f32, end: bool| if end { l * 0.9 } else { l * 0.5 };
        let t = (radius * tan).min(room(la, i == 1)).min(room(lb, i == n - 2));
        let r = t / tan;
        let start = [a[0] - din[0] * t, a[1] - din[1] * t];
        let s = turn.signum();
        let centre = [start[0] - din[1] * r * s, start[1] + din[0] * r * s];
        let v = [start[0] - centre[0], start[1] - centre[1]];
        let steps = (turn.abs() / step_deg.to_radians()).ceil().max(1.0) as usize;
        for k in 0..=steps {
            let phi = turn * k as f32 / steps as f32;
            let (sn, cs) = phi.sin_cos();
            out.push([centre[0] + v[0] * cs - v[1] * sn, centre[1] + v[0] * sn + v[1] * cs]);
        }
    }
    out.push(pts[n - 1]);
    out
}

/// Flat polygon at height `y`, facing up.
/// The part of the convex polygon `pts` with y at least `at`.
pub fn above(pts: &[[f32; 2]], at: f32) -> Vec<[f32; 2]> {
    half(pts, |p| p[1] - at)
}

/// The part of the convex polygon `pts` with y at most `at`.
pub fn below(pts: &[[f32; 2]], at: f32) -> Vec<[f32; 2]> {
    half(pts, |p| at - p[1])
}

/// Sutherland–Hodgman against one line: keeps the side where `side` ≥ 0.
/// The part of a polygon with x at most `at`.
pub fn left_of(pts: &[[f32; 2]], at: f32) -> Vec<[f32; 2]> {
    half(pts, |p| at - p[0])
}

/// The part of a polygon with x at least `at`.
pub fn right_of(pts: &[[f32; 2]], at: f32) -> Vec<[f32; 2]> {
    half(pts, |p| p[0] - at)
}

fn half(pts: &[[f32; 2]], side: impl Fn([f32; 2]) -> f32) -> Vec<[f32; 2]> {
    let mut out = Vec::new();
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        let (sa, sb) = (side(a), side(b));
        if sa >= 0.0 {
            out.push(a);
        }
        if (sa >= 0.0) != (sb >= 0.0) {
            let t = sa / (sa - sb);
            out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
        }
    }
    out
}

pub fn fill(m: &mut procgen::Mesh, pts: &[[f32; 2]], y: f32, color: u8) {
    for [a, b, c] in triangulate(pts) {
        super::streets::up_tri(m, [pts[a][0], y, pts[a][1]], [pts[b][0], y, pts[b][1]], [pts[c][0], y, pts[c][1]], color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reach_stops_at_a_slant_front() {
        // a rectangle whose front right corner a diagonal cuts off
        let pts = [[-5.0, -8.0], [5.0, -8.0], [5.0, 4.0], [1.0, 8.0], [-5.0, 8.0]];
        assert_eq!(reach_z(&pts, [-2.0, 0.0], 8.0), 8.0);
        assert!((reach_z(&pts, [3.0, 0.0], 8.0) - 6.0).abs() < 1e-5);
        assert_eq!(reach_z(&[], [0.0, 0.0], 8.0), 8.0);
    }

    /// The sum of the triangles' areas is the polygon's area.
    fn covered(pts: &[[f32; 2]]) -> f32 {
        triangulate(pts).iter().map(|t| area2(&[pts[t[0]], pts[t[1]], pts[t[2]]]).abs()).sum()
    }

    #[test]
    fn repeated_points_leave_no_hole() {
        let l = [[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [4.0, 2.0], [2.0, 2.0], [2.0, 4.0], [0.0, 4.0], [0.0, 0.0]];
        assert!((covered(&l) - area2(&L).abs()).abs() < 1e-4, "{}", covered(&l));
    }

    const L: [[f32; 2]; 6] = [[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [2.0, 2.0], [2.0, 4.0], [0.0, 4.0]];

    #[test]
    fn a_point_beside_a_path_has_its_distance_along_and_its_side() {
        // along +z the right of travel is -x (as procgen paints)
        let path = [[0.0, 0.0], [0.0, 10.0], [10.0, 10.0]];
        let (d, x) = station(&path, [-3.0, 4.0]);
        assert!((d - 4.0).abs() < 1e-5 && (x - 3.0).abs() < 1e-5, "{d} {x}");
        let (d, x) = station(&path, [6.0, 12.0]);
        assert!((d - 16.0).abs() < 1e-5 && (x - 2.0).abs() < 1e-5, "right of the second leg (+z for +x): {d} {x}");
        // beyond the end: the whole way to the end point counts
        let (d, x) = station(&path, [14.0, 13.0]);
        assert!((d - 20.0).abs() < 1e-5 && (x - 5.0).abs() < 1e-5, "{d} {x}");
    }

    #[test]
    fn unfolding_drops_spikes_and_crowded_points() {
        let spike = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [2.0, 4.0], [2.1, 9.0], [1.9, 4.0], [1.95, 4.0], [0.0, 4.0]];
        let out = unfold_ring(&spike, 0.5, 120.0);
        assert!(out.iter().all(|p| p[1] <= 4.0), "the spike is gone: {out:?}");
        assert!(out.iter().all(|p| !(p[0] == 1.95 && p[1] == 4.0)), "the crowded point is gone");
        assert_eq!(unfold_ring(&L, 0.5, 120.0), L.to_vec(), "right angles stay");
        let ring = densify_ring(&[(0.0, 0.0), (4.0, 0.0), (4.0, 2.0)], 1.0);
        assert_eq!(ring.len(), 4 + 2 + 5, "no side longer than a metre");
    }

    #[test]
    fn a_line_cuts_a_polygon_into_two_parts_that_add_up() {
        let sq = [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]];
        let (a, b) = (above(&sq, 1.0), below(&sq, 1.0));
        assert!((area2(&a).abs() - 2.0 * 12.0).abs() < 1e-4 && (area2(&b).abs() - 2.0 * 4.0).abs() < 1e-4);
        assert!(a.iter().all(|p| p[1] >= 1.0 - 1e-5) && b.iter().all(|p| p[1] <= 1.0 + 1e-5));
        assert!(below(&sq, -1.0).is_empty());
    }

    #[test]
    fn concave_polygons_triangulate_into_their_area() {
        let tris = triangulate(&L);
        assert_eq!(tris.len(), 4);
        let sum: f32 = tris.iter().map(|t| area2(&[L[t[0]], L[t[1]], L[t[2]]]).abs()).sum();
        assert!((sum - 2.0 * 12.0).abs() < 1e-4);
        assert!(contains(&L, [1.0, 3.0]) && !contains(&L, [3.0, 3.0]));
        for pts in [L.to_vec(), L.iter().rev().copied().collect()] {
            let mut m = procgen::Mesh::new();
            fill(&mut m, &pts, 0.1, 0);
            assert!(m.normals.iter().all(|n| n[1] > 0.99), "filled polygons face up");
        }
    }

    #[test]
    fn inset_moves_every_edge_inwards() {
        let sq = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        for pts in [sq.to_vec(), sq.iter().rev().copied().collect()] {
            let i = inset(&pts, 2.0);
            assert!(i.iter().all(|p| (p[0] - 2.0).abs() < 1e-4 || (p[0] - 8.0).abs() < 1e-4));
            assert!((area2(&i).abs() - 72.0).abs() < 1e-3);
        }
    }

    #[test]
    fn fillets_keep_the_ends_and_round_sharp_corners() {
        let l = [[0.0, 0.0], [20.0, 0.0], [20.0, 20.0]];
        let f = fillet(&l, 5.0, 10.0, 6.0);
        assert_eq!((f[0], *f.last().unwrap()), (l[0], l[2]));
        // the arc starts 5 m before the corner and ends 5 m after it
        assert!(f.contains(&[15.0, 0.0]));
        assert!(f.iter().any(|p| (p[0] - 20.0).abs() < 1e-3 && (p[1] - 5.0).abs() < 1e-3));
        // every point of the arc lies 5 m from its centre (15, 5)
        let arc: Vec<_> = f[1..f.len() - 1].to_vec();
        assert!(arc.len() >= 16 && arc.iter().all(|p| ((p[0] - 15.0).hypot(p[1] - 5.0) - 5.0).abs() < 1e-3));
        // the turn is spread over steps of at most 6 degrees
        assert!(arc.windows(2).all(|w| dist(w[0], w[1]) < 5.0 * 6.1f32.to_radians()));
        // gentle corners stay as they are
        assert_eq!(fillet(&[[0.0, 0.0], [10.0, 0.0], [20.0, 0.5]], 5.0, 10.0, 6.0).len(), 3);
    }

    #[test]
    fn cuts_follow_the_arc_length() {
        let l = [[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [2.0, 10.0]];
        assert!((length(&l) - 12.0).abs() < 1e-5);
        let c = cut(&l, 3.0, 1.0);
        assert_eq!(c, vec![[2.0, 1.0], [2.0, 2.0], [2.0, 9.0]]);
        assert!(cut(&l, 7.0, 6.0).is_empty());
    }

    #[test]
    fn hull_and_rect_clipping() {
        let h = hull(&[[0.0, 0.0], [1.0, 0.0], [0.5, 0.2], [1.0, 1.0], [0.0, 1.0]]);
        assert_eq!(h.len(), 4);
        assert!(area2(&h) > 0.0);
        let parts = outside_rect([-2.0, 0.5], [3.0, 0.5], [0.0, 0.0], [1.0, 1.0]);
        assert_eq!(parts.len(), 2);
        assert!((parts[0][1][0]).abs() < 1e-5 && (parts[1][0][0] - 1.0).abs() < 1e-5);
        assert_eq!(outside_rect([2.0, 2.0], [3.0, 3.0], [0.0, 0.0], [1.0, 1.0]).len(), 1);
        assert!(outside_rect([0.2, 0.2], [0.8, 0.8], [0.0, 0.0], [1.0, 1.0]).is_empty());
    }

    #[test]
    fn clipped_ends_lie_on_the_junction_circles_and_leave_along_the_arm() {
        let line = [[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]];
        let c = clip_circles(&line, 5.0, 5.0, 0.6);
        let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4;
        assert!(near(c[0], [5.0, 0.0]) && near(c[1], [5.6, 0.0]), "{c:?}");
        let n = c.len();
        assert!(near(c[n - 1], [10.0, 5.0]) && near(c[n - 2], [10.0, 4.4]), "{c:?}");
        // a curve that turns away: the heading points where it crosses the circle
        let bent: Vec<Vec2> = [[0.0, 0.0], [3.0, 0.0], [6.0, 3.0]].iter().map(|p| Vec2::from(*p)).collect();
        let h = heading_at(&bent, 4.0).unwrap();
        assert!(h.y > 0.1 && (h.length() - 1.0).abs() < 1e-4);
        // circles that overlap leave nothing
        assert!(clip_circles(&[[0.0, 0.0], [6.0, 0.0]], 4.0, 4.0, 0.6).is_empty());
    }
}
