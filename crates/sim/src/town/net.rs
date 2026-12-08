//! Street lines of a town before they become a graph: the skeleton (market
//! square, main roads as cheapest paths, ring, quays) and the side streets
//! that follow the direction field.

use super::geom::{
    Grid, P, along, angle_diff, crossing, dist, dist2, in_core, inside, length, project, resample,
    simplify, smooth, step,
};
use super::graph;
use super::site::{BANK, DRY, RIVER, SEA, SiteMap};
use super::{RoadClass, Site};
use crate::rng::Rng;
use crate::terrain::{nearest_river, value_noise};
use crate::trig::{angle_of, dir};
use content::StreetGen;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};

/// A street as a polyline.
pub struct Line {
    pub pts: Vec<P>,
    pub class: RoadClass,
    /// 0: runs along the field (and all of the skeleton), 1: across it.
    pub fam: u8,
    /// Side of the market square.
    pub market: bool,
}

struct Sample {
    p: P,
    deg: i64,
}

/// Salt of the noise that lets main roads wander.
const SALT_WANDER: u64 = 0x70_77;
/// Salt and lattice of the noise that varies the street spacing.
const SALT_SPACING: u64 = 0x73_70;
const SPACING_CELL_M: u32 = 180;
/// Streets end this far beyond the street they meet, so the two cross
/// properly; the stub is removed with the dead ends.
const OVERSHOOT_DM: i64 = 6;
const MAX_LINES: usize = 6000;
/// A street that meets another at less than JOIN_SQUARE_DEG turns square
/// to it over its last JOIN_TURN_DM; below JOIN_MIN_DEG it is dropped.
/// Measured: half of all T-junctions are within 5 degrees of
/// square, one in ten is below 60.
const JOIN_SQUARE_DEG: i64 = 68;
const JOIN_MIN_DEG: i64 = 50;
const JOIN_TURN_DM: i64 = 280;
/// Rounds of splitting blocks that are too deep, and the raster that finds
/// their deepest point.
const SPLIT_ROUNDS: u32 = 6;
const SPLIT_RASTER: i64 = 12;
const SPLIT_PASSES: u32 = 3;
/// Marks in the table of move costs.
const UNKNOWN: u64 = u64::MAX;
const BLOCKED: u64 = u64::MAX - 1;

pub struct Net<'s, 't, 'a> {
    pub site: &'s mut SiteMap<'t, 'a>,
    p: &'t StreetGen,
    pub lines: Vec<Line>,
    segs: Vec<(u32, u32)>,
    seg_grid: Grid,
    samples: [Vec<Sample>; 2],
    sample_grid: [Grid; 2],
    pub m: P,
    pub radius: i64,
    pub centre_radius: i64,
    /// Half sizes of the market square; None without one.
    pub square: Option<(i64, i64)>,
    /// Trade and industrial estate: its seat on a main road, the reach of
    /// the industry around it and the reach of the whole estate.
    pub estate: Option<(P, i64, i64)>,
    phase: (i64, i64),
    /// Headings of the main roads: the town reaches out along them.
    lobes: Vec<i64>,
    /// Points where a street starts or ends on another.
    joints: Vec<P>,
    step: i64,
    buf: Vec<u32>,
    /// Streets that split a block ignore the spacing to their neighbours.
    free: bool,
    /// Cost of every move of the main road search, filled as needed.
    move_cost: Vec<u64>,
}

impl<'s, 't, 'a> Net<'s, 't, 'a> {
    pub fn new(site: &'s mut SiteMap<'t, 'a>, m: P, radius: i64, centre_radius: i64) -> Self {
        let p = site.p;
        let half = radius * 3 / 2 + 1000;
        Net {
            p,
            lines: Vec::new(),
            segs: Vec::new(),
            seg_grid: Grid::new(m.0, m.1, half, 300),
            samples: [Vec::new(), Vec::new()],
            sample_grid: [
                Grid::new(m.0, m.1, half, 300),
                Grid::new(m.0, m.1, half, 300),
            ],
            m,
            radius,
            centre_radius,
            square: None,
            estate: None,
            phase: (0, 0),
            lobes: Vec::new(),
            joints: Vec::new(),
            step: i64::from(p.step_m) * 10,
            buf: Vec::new(),
            free: false,
            move_cost: Vec::new(),
            site,
        }
    }

    fn add_line(&mut self, line: Line) -> u32 {
        let id = self.lines.len() as u32;
        for (i, w) in line.pts.windows(2).enumerate() {
            self.seg_grid.insert(self.segs.len() as u32, w[0], w[1]);
            self.segs.push((id, i as u32));
            let deg = angle_of(w[1].0 - w[0].0, w[1].1 - w[0].1);
            let fam = line.fam as usize;
            for q in resample(&[w[0], w[1]], self.step) {
                self.sample_grid[fam].insert(self.samples[fam].len() as u32, q, q);
                self.samples[fam].push(Sample { p: q, deg });
            }
        }
        self.lines.push(line);
        id
    }

    /// Within the town edge: it reaches out along the main roads, falls
    /// back between them and swings in and out on top of that.
    fn inside(&self, q: P) -> bool {
        let e = i64::from(self.p.edge_noise_permille);
        let a = angle_of(q.0 - self.m.0, q.1 - self.m.1);
        let swing = dir(a + self.phase.0).0 * 6 + dir(2 * a + self.phase.1).0 * 4;
        // 0 between two main roads, 1024 on one: the cube of the cosine
        // keeps the lobe narrow.
        let lobe = self
            .lobes
            .iter()
            .map(|&h| {
                let c = dir(a - h).1.max(0);
                c * c * c / (1024 * 1024)
            })
            .max()
            .unwrap_or(512);
        let reach = i64::from(self.p.net.lobe_permille) * (2 * lobe - 1024) / 2048;
        let limit = self.radius * (1000 * 10240 + e * swing + reach * 10240) / (1000 * 10240);
        dist2(q, self.m) < limit * limit
    }

    fn central(&self, q: P) -> bool {
        in_core(
            q,
            self.m,
            self.centre_radius,
            self.p.centre.edge_swing_permille,
        )
    }

    /// The estate a place lies in: 0 trade, 1 industry.
    fn estate_at(&self, q: P) -> Option<usize> {
        let (seat, industry, all) = self.estate?;
        let d = dist2(q, seat);
        // Like the zones, the estate keeps away from the middle of town.
        let from = self.radius * i64::from(self.p.zone_ring_permille.0) / 1000;
        (d < all * all && dist2(q, self.m) >= from * from)
            .then(|| usize::from(d < industry * industry))
    }

    /// A range of the net for the place: the centre or the outside pair,
    /// in an estate the pair for trade or industry.
    fn pick(
        &self,
        q: P,
        pair: ((u32, u32), (u32, u32)),
        estate: ((u32, u32), (u32, u32)),
    ) -> (i64, i64) {
        let (lo, hi) = match self.estate_at(q) {
            Some(0) => estate.0,
            Some(_) => estate.1,
            None if self.central(q) => pair.0,
            None => pair.1,
        };
        (i64::from(lo) * 10, i64::from(hi) * 10)
    }

    /// The estate takes its seat where a main road reaches its place in
    /// the ring on dry land, and reaches as far as its plots need land.
    fn seat_estate(&mut self, site: &Site<'_>) {
        let (industry, trade) = site.estates_m2;
        if industry + trade == 0 {
            return;
        }
        let seat_at = self.radius * i64::from(self.p.zone_ring_permille.1) / 1000;
        let seat = self
            .lines
            .iter()
            .filter(|l| l.class == RoadClass::Main && !l.market)
            .filter_map(|l| {
                l.pts
                    .windows(2)
                    .find(|w| dist(w[0], self.m) < seat_at && dist(w[1], self.m) >= seat_at)
                    .map(|w| w[1])
            })
            .find(|&q| self.site.kind(q) == DRY);
        let Some(seat) = seat else {
            return;
        };
        // Radius in decimetres of a disc with this many square metres.
        let land = u64::from(self.p.net.estate_land_permille);
        let reach = |m2: u64| (m2 * land / 10 * 7 / 22).isqrt() as i64;
        self.estate = Some((seat, reach(industry), reach(industry + trade)));
    }

    /// Distance between streets along the field. It drifts from place to
    /// place, so blocks differ in depth as they do in real towns.
    fn sep(&self, q: P) -> i64 {
        let (lo, hi) = self.pick(q, self.p.net.spacing_m, self.p.net.estate_spacing_m);
        let t = self.site.t;
        let n = value_noise(t.seed, SALT_SPACING, self.site.face, q.0 / 10, q.1 / 10, SPACING_CELL_M);
        lo + (hi - lo) * (n + 1024) / 2048
    }

    /// Distance between cross streets: (shortest, longest).
    fn block(&self, q: P) -> (i64, i64) {
        self.pick(q, self.p.net.block_m, self.p.net.estate_block_m)
    }

    /// First crossing of p-q with a street: the point and the line.
    fn first_crossing(&mut self, p: P, q: P, ignore: Option<u32>) -> Option<(P, u32, u32)> {
        let mut near = std::mem::take(&mut self.buf);
        self.seg_grid.query(p, q, &mut near);
        let hit = near
            .iter()
            .filter_map(|&s| {
                let (l, i) = self.segs[s as usize];
                if Some(l) == ignore {
                    return None;
                }
                let pts = &self.lines[l as usize].pts;
                crossing(p, q, pts[i as usize], pts[i as usize + 1])
                    .map(|x| (dist2(p, x), x, l, i))
            })
            .min();
        self.buf = near;
        hit.map(|(_, x, l, i)| (x, l, i))
    }

    /// A street already starts or ends within reach of the junction
    /// distance of `q`.
    fn joint_near(&self, q: P) -> bool {
        let r = i64::from(self.p.junction_min_m) * 15;
        self.joints.iter().any(|&j| dist2(j, q) < r * r)
    }

    /// End a street on the street it meets at `x`. Streets meet about
    /// square in real towns: one that comes in at a flat angle turns
    /// towards the other over its last metres. False if that fails and
    /// the angle is too flat to keep.
    fn end_square(&mut self, pts: &mut Vec<P>, x: P, a: i64, at: (u32, u32), parent: Option<u32>) -> bool {
        // Two streets that end close to each other on a street would be
        // merged into one crossing: real towns stagger them.
        if self.joint_near(x) {
            return false;
        }
        let lp = &self.lines[at.0 as usize].pts;
        let (s0, s1) = (lp[at.1 as usize], lp[at.1 as usize + 1]);
        let d = angle_of(s1.0 - s0.0, s1.1 - s0.1);
        let flat = (a - d).rem_euclid(180);
        let open = flat.min(180 - flat);
        if open >= JOIN_SQUARE_DEG {
            pts.push(step(x, a, OVERSHOOT_DM));
            self.joints.push(x);
            return true;
        }
        // A street that runs almost along the other would need a hook to
        // meet it square: real streets do not end like that.
        if open < JOIN_MIN_DEG {
            return false;
        }
        let perp = if angle_diff(d + 90, a) <= 90 { d + 90 } else { d - 90 };
        let mut k = pts.len() - 1;
        while k > 0 && dist(pts[k], x) < JOIN_TURN_DM {
            k -= 1;
        }
        let base = pts[k];
        let far = step(base, perp, dist(base, x) * 2 + 100);
        match self.first_crossing(base, far, parent.filter(|_| k < 3)) {
            Some((y, l, _)) if l == at.0 && !self.joint_near(y) => {
                pts.truncate(k + 1);
                pts.push(step(y, perp, OVERSHOOT_DM));
                self.joints.push(y);
            }
            _ => {
                pts.push(step(x, a, OVERSHOOT_DM));
                self.joints.push(x);
            }
        }
        true
    }

    /// A street that ends in the open goes on to the next street if one
    /// lies close ahead: its end would be cut off as a dead end otherwise
    /// and leave a bend where its last cross street leaves it.
    fn close_end(&mut self, pts: &mut Vec<P>) -> bool {
        let n = pts.len();
        if n < 2 {
            return false;
        }
        let (o, p) = (pts[n - 2], pts[n - 1]);
        let a = angle_of(p.0 - o.0, p.1 - o.1);
        let far = step(p, a, self.sep(p) * 2);
        let Some((x, l, seg)) = self.first_crossing(p, far, None) else {
            return false;
        };
        let mid = ((p.0 + x.0) / 2, (p.1 + x.1) / 2);
        self.site.kind(mid) == DRY
            && self.site.kind(x) < RIVER
            && self.end_square(pts, x, a, (l, seg), None)
    }

    /// One cross street from `q` on the line `id`, heading `deg`.
    fn cross_street(&mut self, rng: &mut Rng, id: u32, q: P, deg: i64, stops: (u32, u32)) {
        let (lo, _) = self.block(q);
        let probe = step(q, deg, self.sep(q) / 3);
        if self.joint_near(q)
            || !self.inside(probe)
            || self.site.kind(probe) != DRY
            || self.near_parallel(1, probe, deg, lo * 6 / 10)
        {
            return;
        }
        let stops = rng.range_inclusive(u64::from(stops.0), u64::from(stops.1)) as u32;
        let from = step(q, deg, -OVERSHOOT_DM);
        let max_len = self.sep(q) * 6;
        let (line, ended, _) = self.trace(rng, from, deg, 1, max_len, stops, Some(id), &[]);
        if !ended || line.len() < 3 {
            return;
        }
        let lane = self.central(q) && rng.below(3) == 0;
        self.joints.push(q);
        self.add_line(Line {
            pts: line,
            class: if lane {
                RoadClass::Lane
            } else {
                RoadClass::Street
            },
            fam: 1,
            market: false,
        });
    }

    /// A street of the family runs roughly the same way within `r`.
    fn near_parallel(&mut self, fam: usize, q: P, deg: i64, r: i64) -> bool {
        let mut near = std::mem::take(&mut self.buf);
        self.sample_grid[fam].query((q.0 - r, q.1 - r), (q.0 + r, q.1 + r), &mut near);
        let found = near.iter().any(|&i| {
            let s = &self.samples[fam][i as usize];
            let d = (deg - s.deg).rem_euclid(180);
            dist2(s.p, q) <= r * r && d.min(180 - d) < 40
        });
        self.buf = near;
        found
    }

    /// Follow the field from `start`. Returns the points, whether the line
    /// ended on a street, and how many streets it crossed.
    #[allow(clippy::too_many_arguments)]
    fn trace(
        &mut self,
        rng: &mut Rng,
        start: P,
        heading: i64,
        fam: usize,
        max_len: i64,
        stops: u32,
        parent: Option<u32>,
        other_half: &[P],
    ) -> (Vec<P>, bool, u32) {
        let mut pts = vec![start];
        let mut h = heading.rem_euclid(360);
        let (mut len, mut crossed) = (0, 0u32);
        let mut last_cross: Option<(usize, P, i64, (u32, u32))> = None;
        let max_slope = i64::from(self.p.max_slope_permille);
        let net = &self.p.net;
        let (kink_max, kink_min) = (i64::from(net.kink_max_deg), i64::from(net.kink_min_deg));
        let turn_max = i64::from(net.turn_max_deg);
        // Old centres are more crooked than the streets around them.
        let (kink, kink_jitter) = if self.central(start) {
            (net.kink_every_m.0, net.kink_jitter_deg.0)
        } else {
            (net.kink_every_m.1, net.kink_jitter_deg.1)
        };
        let (kink, kink_jitter) = ((u64::from(kink.0), u64::from(kink.1)), u64::from(kink_jitter));
        // Turned so far, away from the heading the street set out with.
        let mut turned = 0i64;
        // Streets along the field start on it; cross streets leave their
        // street square and find the field at the first kink.
        let mut next_kink = rng.range_inclusive(kink.0, kink.1) as i64 * 10;
        while len < max_len {
            let p = pts[pts.len() - 1];
            // Real streets run straight between junctions and turn only
            // now and then, gently: follow the field at kinks alone.
            if len >= next_kink {
                let f = self.site.field_deg(p) + if fam == 1 { 90 } else { 0 };
                let a = if angle_diff(f, h) <= 90 { f } else { f + 180 };
                let jitter = rng.range_inclusive(0, 2 * kink_jitter) as i64 - kink_jitter as i64;
                let turn = ((a - h + 180).rem_euclid(360) - 180).clamp(-kink_max, kink_max) + jitter;
                let turn = (turned + turn).clamp(-turn_max, turn_max) - turned;
                if turn.abs() >= kink_min {
                    h = (h + turn).rem_euclid(360);
                    turned += turn;
                }
                next_kink = len + rng.range_inclusive(kink.0, kink.1) as i64 * 10;
            }
            let a = h;
            let q = step(p, a, self.step);
            if !self.inside(q) || self.site.kind(q) >= RIVER {
                break;
            }
            // Heights are known per cell: measure the slope over one.
            let cell = self.site.cell;
            let rise = (self.site.height(step(p, a, cell)) - self.site.height(p)).abs();
            if rise * 1000 / cell > max_slope {
                break;
            }
            let ignore = parent.filter(|_| pts.len() <= 3);
            if let Some((x, l, seg)) = self.first_crossing(p, q, ignore) {
                crossed += 1;
                let line = &self.lines[l as usize];
                let stop = line.market
                    || (line.class == RoadClass::Main
                        && (fam == 1 || rng.below(1000) < u64::from(self.p.main_stop_permille)))
                    || (stops > 0 && crossed >= stops);
                if stop {
                    if !self.end_square(&mut pts, x, a, (l, seg), parent) {
                        return (vec![start], false, 0);
                    }
                    return (pts, true, crossed);
                }
                last_cross = Some((pts.len(), x, a, (l, seg)));
            }
            let reach = if fam == 0 {
                self.sep(q) * 85 / 100
            } else {
                self.block(q).0 * 35 / 100
            };
            let own_near = |pts: &[P], skip_head: usize, skip_tail: usize| {
                let n = pts.len().saturating_sub(skip_tail);
                pts[skip_head.min(n)..n]
                    .iter()
                    .any(|&o| dist2(o, q) < reach * reach)
            };
            if !self.free
                && (self.near_parallel(fam, q, a, reach)
                    || own_near(&pts, 0, 12)
                    || own_near(other_half, 12, 0))
            {
                break;
            }
            pts.push(q);
            len += self.step;
        }
        // Cross streets that end in the open go back to the last street
        // they crossed.
        if fam == 1 {
            match last_cross {
                Some((n, x, a, at)) => {
                    pts.truncate(n);
                    if !self.end_square(&mut pts, x, a, at, parent) {
                        return (vec![start], false, 0);
                    }
                    return (pts, true, crossed);
                }
                None => return (pts, false, 0),
            }
        }
        (pts, false, crossed)
    }

    /// Cheapest path for a main road over the terrain, as raw cell centres
    /// from `start` to `goal`.
    fn search(&mut self, start: P, goal: P, used: &[bool], gn: i64, sc: i64) -> Option<Vec<usize>> {
        let half = gn * sc / 2;
        let (ox, oy) = (self.m.0 - half, self.m.1 - half);
        let cell = |p: P| {
            let i = ((p.0 - ox).div_euclid(sc)).clamp(0, gn - 1);
            let j = ((p.1 - oy).div_euclid(sc)).clamp(0, gn - 1);
            (j * gn + i) as usize
        };
        let centre = |k: usize| {
            let (i, j) = (k as i64 % gn, k as i64 / gn);
            (ox + i * sc + sc / 2, oy + j * sc + sc / 2)
        };
        let (s, g) = (cell(start), cell(goal));
        let reuse = u64::from(self.p.reuse_permille);
        let gc = centre(g);
        let h = |k: usize| dist(centre(k), gc) as u64 * reuse * 3 / 4000;
        let n = (gn * gn) as usize;
        if self.move_cost.len() != n * 16 {
            self.move_cost = vec![UNKNOWN; n * 16];
        }
        let mut best = vec![u64::MAX; n];
        let mut from = vec![u32::MAX; n];
        let mut heap = BinaryHeap::new();
        best[s] = 0;
        heap.push(Reverse((h(s), s as u32)));
        const MOVES: [(i64, i64); 16] = [
            (1, 0),
            (-1, 0),
            (0, 1),
            (0, -1),
            (1, 1),
            (1, -1),
            (-1, 1),
            (-1, -1),
            (2, 1),
            (2, -1),
            (-2, 1),
            (-2, -1),
            (1, 2),
            (1, -2),
            (-1, 2),
            (-1, -2),
        ];
        let (seed, face) = (self.site.t.seed, self.site.face);
        while let Some(Reverse((f, k))) = heap.pop() {
            let k = k as usize;
            if k == g {
                break;
            }
            if f != best[k] + h(k) {
                continue;
            }
            let (i, j) = (k as i64 % gn, k as i64 / gn);
            let here = centre(k);
            for (m, (di, dj)) in MOVES.into_iter().enumerate() {
                let (ni, nj) = (i + di, j + dj);
                if ni < 0 || nj < 0 || ni >= gn || nj >= gn {
                    continue;
                }
                let nk = (nj * gn + ni) as usize;
                // What a move costs never changes: work it out once for
                // all main roads of the town.
                let slot = k * MOVES.len() + m;
                if self.move_cost[slot] == UNKNOWN {
                    let there = centre(nk);
                    let len = dist(here, there);
                    let parts = (len / self.site.cell).max(1);
                    let (mut bridge, mut blocked) = (false, false);
                    for s in 1..=parts {
                        let q = (
                            here.0 + (there.0 - here.0) * s / parts,
                            here.1 + (there.1 - here.1) * s / parts,
                        );
                        match self.site.kind(q) {
                            SEA => blocked = true,
                            RIVER => bridge = true,
                            _ => {}
                        }
                    }
                    self.move_cost[slot] = if blocked {
                        BLOCKED
                    } else {
                        let mut c = len as u64;
                        if bridge {
                            c *= u64::from(self.p.bridge_cost);
                        } else {
                            let rise = (self.site.height(there) - self.site.height(here)).abs();
                            let slope = (rise * 1000 / len) as u64;
                            c = c * (1000 + u64::from(self.p.slope_cost) * slope * slope / 1000)
                                / 1000;
                        }
                        let wander =
                            value_noise(seed, SALT_WANDER, face, there.0 / 10, there.1 / 10, 150);
                        (c * (4096 + wander) as u64 / 4096).max(1)
                    };
                }
                let mut c = self.move_cost[slot];
                if c == BLOCKED {
                    continue;
                }
                if used[nk] {
                    c = c * reuse / 1000;
                }
                let nc = best[k] + c.max(1);
                if nc < best[nk] {
                    best[nk] = nc;
                    from[nk] = k as u32;
                    heap.push(Reverse((nc + h(nk), nk as u32)));
                }
            }
        }
        if best[g] == u64::MAX {
            return None;
        }
        let mut path = vec![g];
        while *path.last().expect("path has cells") != s {
            path.push(from[*path.last().expect("path has cells")] as usize);
        }
        path.reverse();
        Some(path)
    }

    /// Nearest point on a main road, pushed a little beyond it as seen
    /// from `prev`, so a road ending there crosses it.
    fn snap_to_main(&self, q: P, prev: P) -> P {
        let x = self
            .lines
            .iter()
            .filter(|l| l.class == RoadClass::Main)
            .flat_map(|l| l.pts.windows(2))
            .map(|w| project(w[0], w[1], q))
            .min_by_key(|&x| (dist2(x, q), x))
            .unwrap_or(q);
        step(x, angle_of(x.0 - prev.0, x.1 - prev.1), OVERSHOOT_DM)
    }

    /// Market square, main roads, ring and quays.
    fn skeleton(&mut self, rng: &mut Rng, site: &Site<'_>) {
        let p = self.p;
        let m = self.m;
        // Headings: first towards neighbouring cities and the port, the
        // rest spread into the gaps.
        let (lo, hi) = p.main_roads;
        let mains = (lo + rng.below(u64::from(hi - lo) + 1) as u32) as usize;
        let mut headings: Vec<i64> = site.towards.iter().map(|h| h.rem_euclid(360)).collect();
        headings.dedup_by(|a, b| angle_diff(*a, *b) < 40);
        let base = headings.first().copied().unwrap_or(rng.below(360) as i64);
        while headings.len() < mains.max(1) {
            let mut sorted = headings.clone();
            sorted.sort();
            if sorted.is_empty() {
                headings.push(base);
                continue;
            }
            let (gap, at) = (0..sorted.len())
                .map(|i| {
                    let a = sorted[i];
                    let b = sorted[(i + 1) % sorted.len()];
                    let gap = if sorted.len() == 1 {
                        360
                    } else {
                        (b - a).rem_euclid(360)
                    };
                    (gap, a)
                })
                .max()
                .unwrap_or((360, base));
            let swing = rng.below(21) as i64 - 10;
            headings.push((at + gap / 2 + swing).rem_euclid(360));
        }
        self.site.base_deg = base;
        self.lobes = headings.clone();
        self.phase = (rng.below(360) as i64, rng.below(360) as i64);

        // The market square: four streets around an uneven rectangle.
        let mut corners: Vec<P> = Vec::new();
        if site.population >= p.centre.min_population {
            let sq = i64::from(p.centre.square_radius_m) * 10;
            let a = sq * (100 + rng.below(41) as i64) / 100;
            let b = sq * (85 + rng.below(31) as i64) / 100;
            let (u, v) = (dir(base), dir(base + 90));
            for (su, sv) in [(1, 1), (-1, 1), (-1, -1), (1, -1)] {
                let (ja, jb) = (rng.below(61) as i64 - 30, rng.below(61) as i64 - 30);
                let (ea, eb) = (su * a + ja, sv * b + jb);
                corners.push((
                    m.0 + (u.0 * ea + v.0 * eb) / 1024,
                    m.1 + (u.1 * ea + v.1 * eb) / 1024,
                ));
            }
            if corners.iter().all(|&c| self.site.kind(c) == DRY) {
                self.square = Some((a, b));
                self.site.market = Some(m);
                for k in 0..4 {
                    self.add_line(Line {
                        pts: vec![corners[k], corners[(k + 1) % 4]],
                        class: RoadClass::Street,
                        fam: 0,
                        market: true,
                    });
                }
            } else {
                corners.clear();
            }
        }

        // Main roads: cheapest paths from the market to the town edge.
        let sc = i64::from(p.skeleton_cell_m) * 10;
        let reach = self.radius * 115 / 100;
        let gn = 2 * (reach + 2 * sc) / sc + 1;
        let mut used = vec![false; (gn * gn) as usize];
        let half = gn * sc / 2;
        let centre = |k: usize| {
            let (i, j) = (k as i64 % gn, k as i64 / gn);
            (m.0 - half + i * sc + sc / 2, m.1 - half + j * sc + sc / 2)
        };
        // Each main road leaves the market at a corner, as the extension
        // of one of its sides, and no two take the same way out.
        let mut exits: Vec<(P, i64)> = Vec::new();
        for (k, (su, sv)) in [(1, 1), (-1, 1), (-1, -1), (1, -1)].into_iter().enumerate() {
            if let Some(&c) = corners.get(k) {
                exits.push((c, if su > 0 { base } else { base + 180 }));
                exits.push((c, if sv > 0 { base + 90 } else { base + 270 }));
            }
        }
        let exit_dm = i64::from(p.centre.exit_m) * 10;
        for &h in &headings {
            let way = (0..exits.len())
                .min_by_key(|&k| (angle_diff(exits[k].1, h), k))
                .map(|k| exits.swap_remove(k));
            let (corner, start) = match way {
                Some((c, a)) => {
                    let q = step(c, a, exit_dm);
                    (Some(c), if self.site.kind(q) == DRY { q } else { c })
                }
                None => (None, m),
            };
            let mut out = reach;
            while out > self.radius / 3 && self.site.kind(step(m, h, out)) == SEA {
                out -= sc;
            }
            let goal = step(m, h, out);
            if self.site.kind(goal) == SEA {
                continue;
            }
            let Some(path) = self.search(start, goal, &used, gn, sc) else {
                continue;
            };
            // Stretches on cells of earlier main roads are theirs: this
            // road forks off where it leaves them.
            let mut i = 0;
            while i < path.len() {
                if used[path[i]] {
                    i += 1;
                    continue;
                }
                let first = i;
                while i < path.len() && !used[path[i]] {
                    i += 1;
                }
                let mut raw: Vec<P> = path[first..i].iter().map(|&k| centre(k)).collect();
                if first == 0 {
                    raw[0] = start;
                    if let Some(c) = corner.filter(|&c| c != start) {
                        raw.insert(0, c);
                    }
                } else {
                    raw.insert(0, centre(path[first - 1]));
                }
                let joins_end = i < path.len();
                if joins_end {
                    raw.push(centre(path[i]));
                }
                if raw.len() < 2 {
                    continue;
                }
                let mut pts = smooth(&simplify(&raw, sc * 45 / 100), 2);
                let n = pts.len();
                if first > 0 {
                    pts[0] = self.snap_to_main(pts[0], pts[1]);
                }
                if joins_end {
                    pts[n - 1] = self.snap_to_main(pts[n - 1], pts[n - 2]);
                }
                self.add_line(Line {
                    pts,
                    class: RoadClass::Main,
                    fam: 0,
                    market: false,
                });
            }
            for &k in &path {
                used[k] = true;
            }
        }

        // Ring road of larger cities, broken where it would run into the sea.
        if site.population >= p.ring_min_population {
            let r0 = self.radius * i64::from(p.ring_radius_permille) / 1000;
            let (f1, f2) = (rng.below(360) as i64, rng.below(360) as i64);
            let f3 = rng.below(360) as i64;
            // An old wall or track, never a circle: three waves of
            // falling strength pull it in and out.
            let wave = i64::from(p.ring_swing_permille) * 1024 / 1000;
            let pts: Vec<P> = (0..30)
                .map(|k| {
                    let a = k * 12;
                    let swing = dir(a + f1).0 * wave
                        + dir(2 * a + f2).0 * wave * 2 / 3
                        + dir(3 * a + f3).0 * wave / 2;
                    step(m, a, r0 * (1024 * 1024 + swing) / (1024 * 1024))
                })
                .collect();
            let ok: Vec<bool> = pts.iter().map(|&q| self.site.kind(q) != SEA).collect();
            if ok.iter().all(|&o| o) {
                let mut closed = pts.clone();
                closed.push(pts[0]);
                self.add_line(Line {
                    pts: smooth(&closed, 1),
                    class: RoadClass::Main,
                    fam: 0,
                    market: false,
                });
            } else {
                // Start behind a gap, so runs do not wrap around.
                let gap = ok.iter().position(|&o| !o).unwrap_or(0);
                let mut run: Vec<P> = Vec::new();
                for k in 1..=pts.len() {
                    let i = (gap + k) % pts.len();
                    if ok[i] {
                        run.push(pts[i]);
                    } else {
                        if run.len() >= 4 {
                            self.add_line(Line {
                                pts: smooth(&run, 1),
                                class: RoadClass::Main,
                                fam: 0,
                                market: false,
                            });
                        }
                        run.clear();
                    }
                }
            }
        }

        // Quays: a street along each bank of a river in town.
        let g = self.site.t.params;
        let rivers = self.site.t.rivers;
        let face = self.site.face;
        for r in rivers.iter().filter(|r| r.face == face) {
            if r.width_m > p.bridge_max_m || r.points.len() < 3 {
                continue;
            }
            let off = i64::from(r.width_m / 2 + g.bank_width_m + g.plot_clearance_m) * 10
                + i64::from(p.width_m.1) * 5
                + 10;
            for side in [1, -1] {
                let mut run: Vec<P> = Vec::new();
                let flush = |net: &mut Self, run: &mut Vec<P>| {
                    if run.len() >= 3 && length(run) >= 600 {
                        net.add_line(Line {
                            pts: smooth(run, 1),
                            class: RoadClass::Street,
                            fam: 0,
                            market: false,
                        });
                    }
                    run.clear();
                };
                // Rivers are coarse polylines: walk them in short steps.
                let centre_line: Vec<P> = resample(
                    &r.points
                        .iter()
                        .map(|&(x, y)| (i64::from(x) * 10, i64::from(y) * 10))
                        .collect::<Vec<_>>(),
                    300,
                );
                for i in 1..centre_line.len() - 1 {
                    let (a, b) = (centre_line[i - 1], centre_line[i + 1]);
                    let q = step(
                        centre_line[i],
                        angle_of(b.0 - a.0, b.1 - a.1) + 90 * side,
                        off,
                    );
                    let clear = nearest_river(rivers, self.site.face, q.0 / 10, q.1 / 10)
                        .is_none_or(|(d, _)| d as i64 * 10 >= off * 9 / 10);
                    let near = dist2(q, m) < (self.radius * 8 / 10) * (self.radius * 8 / 10);
                    let kind = self.site.kind(q);
                    if clear && near && (kind == DRY || kind == BANK) {
                        run.push(q);
                    } else {
                        flush(self, &mut run);
                    }
                }
                flush(self, &mut run);
            }
        }
        let guides: Vec<Vec<P>> = self.lines.iter().map(|l| l.pts.clone()).collect();
        for g in &guides {
            self.site.add_guide(g);
        }
    }

    /// A straight lane through `c` heading `deg`, from the street behind
    /// to the street ahead. None if one of them is missing, lies beyond
    /// water or would be met at a flat angle.
    fn lane_through(&mut self, c: P, deg: i64, max_len: i64) -> Option<Vec<P>> {
        let mut ends = [c; 2];
        for (end, h) in ends.iter_mut().zip([deg + 180, deg]) {
            let (x, l, i) = self.first_crossing(c, step(c, h, max_len), None)?;
            let lp = &self.lines[l as usize].pts;
            let (s0, s1) = (lp[i as usize], lp[i as usize + 1]);
            let flat = (h - angle_of(s1.0 - s0.0, s1.1 - s0.1)).rem_euclid(180);
            let mid = ((c.0 + x.0) / 2, (c.1 + x.1) / 2);
            // No junction right beside another one: the two would be
            // drawn together and the lane lost.
            let apart = i64::from(self.p.junction_apart_m) * 10 + 20;
            if flat.min(180 - flat) < i64::from(self.p.junction_min_deg) + 2
                || self.site.kind(mid) != DRY
                || self.joints.iter().any(|&j| dist2(j, x) < apart * apart)
            {
                return None;
            }
            *end = step(x, h, OVERSHOOT_DM);
        }
        Some(vec![ends[0], c, ends[1]])
    }

    /// Seeds for streets parallel to a line, one street spacing to each side.
    fn seeds_beside(&self, id: u32, queue: &mut VecDeque<P>) {
        let pts = &self.lines[id as usize].pts;
        let total = length(pts);
        let mut s = 0;
        while s <= total {
            let (q, i) = along(pts, s);
            let deg = angle_of(pts[i + 1].0 - pts[i].0, pts[i + 1].1 - pts[i].1);
            let sep = self.sep(q);
            for side in [90, -90] {
                queue.push_back(step(q, deg + side, sep));
            }
            s += sep;
        }
    }

    /// All street lines of the town.
    pub fn build(
        mut self,
        rng: &mut Rng,
        site: &Site<'_>,
    ) -> (Vec<Line>, Option<(i64, i64)>, Option<P>) {
        self.skeleton(rng, site);
        self.seat_estate(site);
        let (lo, hi) = self.p.street_length_m;

        // Streets along the field, evenly spaced, growing out from the
        // skeleton.
        let mut queue = VecDeque::new();
        // Streets with an end in the open: (line, at its start, at its end).
        let mut open_ends: Vec<(u32, bool, bool)> = Vec::new();
        for id in 0..self.lines.len() as u32 {
            self.seeds_beside(id, &mut queue);
        }
        while let Some(seed) = queue.pop_front() {
            if self.lines.len() >= MAX_LINES {
                break;
            }
            if !self.inside(seed) || self.site.kind(seed) != DRY {
                continue;
            }
            if let Some((a, b)) = self.square
                && dist2(seed, self.m) < (a + b) * (a + b)
            {
                continue;
            }
            let f = self.site.field_deg(seed);
            if self.near_parallel(0, seed, f, self.sep(seed) * 8 / 10) {
                continue;
            }
            let reach =
                |rng: &mut Rng| (i64::from(lo) + rng.below(u64::from(hi - lo) + 1) as i64) * 10;
            let len = reach(rng);
            // Straight streets are not parallel for long: they end on the
            // first street they meet instead of crossing it.
            let (mut ahead, end_a, _) = self.trace(rng, seed, f, 0, len, 1, None, &[]);
            let len = reach(rng);
            let (mut back, end_b, _) = self.trace(rng, seed, f + 180, 0, len, 1, None, &ahead);
            let open_a = !end_a && !self.close_end(&mut ahead);
            let open_b = !end_b && !self.close_end(&mut back);
            let mut pts: Vec<P> = back.into_iter().rev().collect();
            pts.extend_from_slice(&ahead[1..]);
            if pts.len() < 5 {
                continue;
            }
            let id = self.add_line(Line {
                pts,
                class: RoadClass::Street,
                fam: 0,
                market: false,
            });
            open_ends.push((id, open_b, open_a));
            self.seeds_beside(id, &mut queue);
        }

        let stops = self.p.cross_stops;
        let blind = i64::from(self.p.dead_end_min_m) * 12;

        // Cross streets: they start on one street and end on another, each
        // side of a street with its own rhythm, so most junctions are
        // T-junctions.
        for id in 0..self.lines.len() as u32 {
            if self.lines.len() >= MAX_LINES {
                break;
            }
            if self.lines[id as usize].market {
                continue;
            }
            let pts = self.lines[id as usize].pts.clone();
            let total = length(&pts);
            // The last cross street stays clear of an end in the open:
            // what lies beyond it is then long enough to stay as a dead
            // end, and the street does not just turn the corner there.
            let (clear_start, clear_end) = open_ends
                .binary_search_by_key(&id, |e| e.0)
                .map_or((0, 0), |k| {
                    let (_, a, b) = open_ends[k];
                    (i64::from(a) * blind, i64::from(b) * blind)
                });
            for side in [90, -90] {
                let (first, _) = self.block(pts[0]);
                let mut s = clear_start + rng.below(first as u64) as i64;
                while s < total - clear_end {
                    let (q, i) = along(&pts, s);
                    let (lo, hi) = self.block(q);
                    s += lo + rng.below((hi - lo) as u64 + 1) as i64;
                    let deg = angle_of(pts[i + 1].0 - pts[i].0, pts[i + 1].1 - pts[i].1) + side;
                    self.cross_street(rng, id, q, deg, stops);
                }
            }
        }
        self.split_blocks(rng);
        let seat = self.estate.map(|e| e.0);
        (self.lines, self.square, seat)
    }

    /// The net as it will stand once odd junctions and dead ends are
    /// gone: the streets that split blocks are laid into this net, so
    /// none of them is lost again with a street it ended on.
    fn settle(&mut self, half: i64, merge: i64) {
        let p = self.p;
        let (m, r) = (self.m, self.centre_radius);
        let blind = i64::from(p.dead_end_min_m) * 10;
        let graph = graph::build(
            &self.lines,
            m,
            half,
            merge,
            (
                i64::from(p.junction_min_deg),
                i64::from(p.junction_apart_m) * 10,
            ),
            |shape| {
                length(shape) >= blind
                    && !in_core(shape[shape.len() / 2], m, r, p.centre.edge_swing_permille)
            },
        );
        let mut degree = vec![0u8; graph.nodes.len()];
        for e in &graph.edges {
            for n in [e.a, e.b] {
                degree[n as usize] = degree[n as usize].saturating_add(1);
            }
        }
        self.joints = graph
            .nodes
            .iter()
            .zip(&degree)
            .filter(|&(_, &d)| d >= 3)
            .map(|(&q, _)| q)
            .collect();
        self.lines.clear();
        self.segs.clear();
        self.seg_grid = Grid::new(m.0, m.1, half, 300);
        for fam in 0..2 {
            self.samples[fam].clear();
            self.sample_grid[fam] = Grid::new(m.0, m.1, half, 300);
        }
        for e in graph.edges {
            let (a, b) = (e.shape[0], e.shape[e.shape.len() - 1]);
            let field = self.site.field_deg(e.shape[e.shape.len() / 2]);
            let h = angle_of(b.0 - a.0, b.1 - a.1);
            let fam = u8::from(angle_diff(h, field).min(angle_diff(h + 180, field)) > 45);
            self.add_line(Line {
                pts: e.shape,
                class: e.class,
                fam,
                market: e.market,
            });
        }
    }

    /// Blocks deeper than two rows of plots get a street or lane through
    /// their middle, along the field and across their long side, until
    /// plots reach the middle of every block.
    fn split_blocks(&mut self, rng: &mut Rng) {
        let half = self.radius * 3 / 2 + 1000;
        let merge = i64::from(self.p.junction_min_m) * 10;
        self.settle(half, merge);
        self.free = true;
        // Where a piece of a split block was guessed wrong, the next pass
        // sees the block as it is.
        for _ in 0..SPLIT_PASSES {
            let before = self.lines.len();
            self.split_pass(rng, half, merge);
            if self.lines.len() == before {
                break;
            }
        }
        self.free = false;
    }

    /// One pass over all blocks: the net becomes a graph once; the pieces
    /// of a block that was split are cut from its outline and looked at
    /// again.
    fn split_pass(&mut self, rng: &mut Rng, half: i64, merge: i64) {
        let graph = graph::build(&self.lines, self.m, half, merge, (0, 0), |_| false);
        let mut todo: Vec<(Vec<P>, u32)> = graph
            .faces()
            .iter()
            .filter(|f| f.area2 > 0)
            .map(|f| {
                let outline = f
                    .edges
                    .iter()
                    .flat_map(|&h| {
                        let s = graph.shape(h);
                        s[..s.len() - 1].to_vec()
                    })
                    .collect();
                (outline, 0)
            })
            .collect();
        todo.reverse();
        {
            while let Some((outline, round)) = todo.pop() {
                if self.lines.len() >= MAX_LINES || outline.len() < 3 {
                    continue;
                }
                let n = outline.len();
                let (lo, hi) = outline.iter().fold(
                    ((i64::MAX, i64::MAX), (i64::MIN, i64::MIN)),
                    |(lo, hi), q| {
                        (
                            (lo.0.min(q.0), lo.1.min(q.1)),
                            (hi.0.max(q.0), hi.1.max(q.1)),
                        )
                    },
                );
                // The point deepest inside the block, on a coarse raster.
                let room = |q: P| {
                    (0..n)
                        .map(|i| dist2(q, project(outline[i], outline[(i + 1) % n], q)))
                        .min()
                        .unwrap_or(0)
                };
                let deepest = (1..SPLIT_RASTER)
                    .flat_map(|i| (1..SPLIT_RASTER).map(move |j| (i, j)))
                    .map(|(i, j)| {
                        (
                            lo.0 + (hi.0 - lo.0) * i / SPLIT_RASTER,
                            lo.1 + (hi.1 - lo.1) * j / SPLIT_RASTER,
                        )
                    })
                    .filter(|&q| inside(&outline, q))
                    .map(|q| (room(q), q))
                    .max();
                let Some((room2, c)) = deepest else {
                    continue;
                };
                // The estate is no part of the old town, even where the core
                // reaches out to it.
                // A block belongs to the core by its middle, as in the list
                // of blocks, or by its deepest point.
                let mid = super::centroid(&outline);
                let central =
                    (self.central(c) || self.central(mid)) && self.estate_at(c).is_none();
                let style = if central {
                    &self.p.centre.plots
                } else {
                    &self.p.plots
                };
                // Deep blocks of the core are split by a lane (Keith, 08.12.2026:
                // small plots in the centre).
                let lane = central;
                let room_m = match self.estate_at(c) {
                    Some(0) => self.p.net.estate_split_room_m.0,
                    Some(_) => self.p.net.estate_split_room_m.1,
                    None if central => self.p.net.split_room_m.0,
                    None => self.p.net.split_room_m.1,
                };
                let limit = (i64::from(room_m) * 10).max(i64::from(style.depth_max_m) * 10);
                if room2 <= limit * limit || self.site.kind(c) != DRY {
                    continue;
                }
                // Across the long side: the family of the field that lies
                // nearer to square to the longest stretch of the block.
                let far = outline
                    .iter()
                    .map(|&q| (dist2(q, c), q))
                    .max()
                    .map_or(c, |(_, q)| q);
                let long = angle_of(far.0 - c.0, far.1 - c.1);
                let field = self.site.field_deg(c);
                let across = angle_diff(field, long).min(angle_diff(field + 180, long));
                let fam = usize::from(across < 45);
                let heading = field + if fam == 1 { 90 } else { 0 };
                let max_len = (hi.0 - lo.0 + hi.1 - lo.1).max(self.step * 4);
                let pts: Vec<P> = if central {
                    // In the core a straight lane along the block halves
                    // its depth: of the two ways of the field the one
                    // that gives the longer lane.
                    // Ways to try: the field, and the longest side of
                    // the block where the field does not fit it.
                    let mut ways = vec![field, field + 90];
                    for i in 0..n {
                        let (a, b) = (outline[i], outline[(i + 1) % n]);
                        if dist2(a, b) >= 200 * 200 {
                            let h = angle_of(b.0 - a.0, b.1 - a.1).rem_euclid(180);
                            if ways.iter().all(|&w| angle_diff(w, h).min(angle_diff(w + 180, h)) >= 10) {
                                ways.extend([h, h + 90]);
                            }
                        }
                    }
                    ways.truncate(12);
                    // Through the middle, or a little beside it where a
                    // junction is in the way.
                    let lane = [0, 100, -100, 200, -200].into_iter().find_map(|shift| {
                        ways.iter()
                            .filter_map(|&h| {
                                let from = step(c, h + 90, shift);
                                inside(&outline, from)
                                    .then(|| self.lane_through(from, h, max_len))
                                    .flatten()
                            })
                            .max_by_key(|l| length(l))
                    });
                    if let Some(l) = &lane {
                        self.joints.extend([l[0], l[2]]);
                    }
                    match lane {
                        Some(l) => l,
                        None => continue,
                    }
                } else {
                    let (ahead, end_a, _) =
                        self.trace(rng, c, heading, fam, max_len, 1, None, &[]);
                    let (back, end_b, _) =
                        self.trace(rng, c, heading + 180, fam, max_len, 1, None, &[]);
                    if !end_a || !end_b {
                        continue;
                    }
                    let mut pts: Vec<P> = back.into_iter().rev().collect();
                    pts.extend_from_slice(&ahead[1..]);
                    pts
                };
                let fam = if central {
                    let h = angle_of(pts[pts.len() - 1].0 - pts[0].0, pts[pts.len() - 1].1 - pts[0].1);
                    usize::from(angle_diff(h, field).min(angle_diff(h + 180, field)) > 45)
                } else {
                    fam
                };
                // Both halves: the outline from one end of the new street
                // round to the other, closed along the street.
                let nearest = |q: P| {
                    (0..n)
                        .min_by_key(|&i| dist2(q, project(outline[i], outline[(i + 1) % n], q)))
                        .unwrap_or(0)
                };
                let (ia, ib) = (nearest(pts[0]), nearest(pts[pts.len() - 1]));
                if round + 1 < SPLIT_ROUNDS && ia != ib {
                    let walk = |from: usize, to: usize| {
                        let mut out = Vec::new();
                        let mut i = (from + 1) % n;
                        loop {
                            out.push(outline[i]);
                            if i == to {
                                break;
                            }
                            i = (i + 1) % n;
                        }
                        out
                    };
                    let mut one = walk(ia, ib);
                    one.extend(pts.iter().rev());
                    let mut two = walk(ib, ia);
                    two.extend(pts.iter());
                    todo.push((one, round + 1));
                    todo.push((two, round + 1));
                }
                self.add_line(Line {
                    pts,
                    class: if lane {
                        RoadClass::Lane
                    } else {
                        RoadClass::Street
                    },
                    fam: fam as u8,
                    market: false,
                });
            }
        }
    }
}
