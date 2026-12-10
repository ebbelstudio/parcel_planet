//! Street lines of a town on the building grid of the planet, before they
//! become a graph. Every street runs along a row or a column of the grid
//! and takes up whole cells, so the land between the streets is a
//! rectangle of cells.
//!
//! The market square stands in the middle. A main road leaves each of its
//! corners as the extension of one side, which cuts the town into four
//! quarters. A quarter is laid out in bands along one of its main roads;
//! a band is cut into districts, and the blocks of a district lie either
//! along the band or across it. Streets that end on the same street from
//! both sides meet either exactly opposite each other or well apart, so
//! most junctions are T-junctions and no two are crowded together.

use super::geom::{Grid, P, dist2, in_core};
use super::site::{DRY, RIVER, SEA, SiteMap};
use super::{RoadClass, Site};
use crate::params::StreetGen;
use crate::rng::Rng;
use crate::trig::{angle_of, dir};
use std::collections::BTreeMap;

/// A street as a polyline.
pub struct Line {
    pub pts: Vec<P>,
    pub class: RoadClass,
    /// Side of the market square.
    pub market: bool,
}

const MAX_STREETS: usize = 6000;
/// Tries to find depths for the rows of a district whose streets meet
/// those of the district before it properly.
const ROW_TRIES: u32 = 18;
/// One in so many streets is laid opposite a street on the other side,
/// where that is possible: a crossing instead of two T-junctions.
const CROSSING_ONE_IN: u64 = 10;
/// Percent of the districts whose blocks lie along the band.
const FLAT_PERCENT: u64 = 55;

/// A street along a row (`vert` false) or a column of the grid: the
/// coordinate of its axis and its ends along it.
struct Street {
    vert: bool,
    c: i64,
    a: i64,
    b: i64,
    class: RoadClass,
    market: bool,
    /// Main road out of town: the stretch that stays whether houses
    /// stand beside it or not, as far as the land carries it.
    arm: Option<(i64, i64)>,
    /// Runs on over open land and bridges between two built parts.
    through: bool,
    /// Runs along a canal or a railway line: kept stretch by stretch,
    /// where land stands on its far side.
    quay: bool,
}

/// A quarter of the town: `p` runs along its bands and `q` across them,
/// both from the edge of its main roads.
#[derive(Clone, Copy)]
struct Quad {
    o: P,
    s: (i64, i64),
    flip: bool,
}

impl Quad {
    fn wp(&self, p: i64) -> i64 {
        if self.flip {
            self.o.1 + self.s.1 * p
        } else {
            self.o.0 + self.s.0 * p
        }
    }

    fn wq(&self, q: i64) -> i64 {
        if self.flip {
            self.o.0 + self.s.0 * q
        } else {
            self.o.1 + self.s.1 * q
        }
    }

    fn pt(&self, p: i64, q: i64) -> P {
        if self.flip {
            (self.wq(q), self.wp(p))
        } else {
            (self.wp(p), self.wq(q))
        }
    }
}

/// End of a street on the diagonal of its quarter, in place of the axis
/// of the street it ends on.
const DIAG: i64 = i64::MIN / 4;

/// A diagonal street: from the corner of the market through its quarter
/// at 45 degrees. `o` is the origin of the quarter, the street runs
/// through it along `s`.
struct Diagonal {
    o: P,
    s: (i64, i64),
}

/// Building land: a rectangle (lower left, upper right), at a diagonal
/// with one corner cut off (corner south-west, south-east, north-east or
/// north-west, and the length of the legs).
#[derive(Clone, Copy)]
struct Land {
    a: P,
    b: P,
    cut: Option<(usize, i64)>,
}

impl Land {
    fn holds(&self, q: P) -> bool {
        let (a, b) = (self.a, self.b);
        if !(a.0 < q.0 && q.0 < b.0 && a.1 < q.1 && q.1 < b.1) {
            return false;
        }
        self.cut.is_none_or(|(k, leg)| {
            let dx = if k == 0 || k == 3 {
                q.0 - a.0
            } else {
                b.0 - q.0
            };
            let dy = if k <= 1 { q.1 - a.1 } else { b.1 - q.1 };
            dx + dy > leg
        })
    }
}

/// A band of a quarter: where its building land starts, how deep it is
/// and the axes of the streets below and above it.
#[derive(Clone, Copy)]
struct Band {
    q: i64,
    t: i64,
    low: i64,
    top: i64,
}

pub struct Net<'s, 't, 'a> {
    pub site: &'s mut SiteMap<'t, 'a>,
    p: &'t StreetGen,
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
    streets: Vec<Street>,
    /// Building land between the streets.
    blocks: Vec<Land>,
    /// Junctions on every line that carries a street: where along the
    /// line another street meets it. Lines are rows (0, y), columns
    /// (1, x) and diagonals (2, index), the place on a diagonal counts
    /// from the origin of its quarter along one axis.
    joints: BTreeMap<(u8, i64), Vec<i64>>,
    diagonals: Vec<Diagonal>,
    /// The quarter being laid out lies beside a diagonal: its index and
    /// how far the building land keeps from its axis along a row.
    slant: Option<(usize, i64)>,
    /// Half width of a lane, a street and a main road.
    half: [i64; 3],
    /// Building land is measured in steps of two cells, so that two rows
    /// of plots back to back are equally deep.
    step: i64,
    apart: i64,
    /// `apart` along a diagonal, measured along one axis.
    apart_slant: i64,
    /// Seams of the building grid south and north of the town (y).
    seams: (i64, i64),
    /// Streets along the banks of canals and beside railway lines: along
    /// a column (true) or a row, its axis, its ends and its class.
    pub quays: Vec<(bool, i64, i64, i64, RoadClass)>,
    /// The quays as laid: no building land lies across one, it ends at
    /// the edge of the street (axis, ends, half width).
    banks: Vec<(bool, i64, i64, i64, i64)>,
}

impl<'s, 't, 'a> Net<'s, 't, 'a> {
    pub fn new(site: &'s mut SiteMap<'t, 'a>, m: P, radius: i64, centre_radius: i64) -> Self {
        let p = site.p;
        let (l, s, w) = p.width_m;
        Net {
            p,
            m,
            radius,
            centre_radius,
            square: None,
            estate: None,
            phase: (0, 0),
            lobes: Vec::new(),
            streets: Vec::new(),
            blocks: Vec::new(),
            joints: BTreeMap::new(),
            diagonals: Vec::new(),
            slant: None,
            apart_slant: 0,
            half: [l, s, w].map(|w| i64::from(w) * 5),
            step: 40,
            apart: i64::from(p.junction_apart_m) * 10,
            seams: (i64::MIN / 4, i64::MAX / 4),
            quays: Vec::new(),
            banks: Vec::new(),
            site,
        }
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

    /// A range of the net for the place in whole steps: the centre or
    /// the outside pair, in an estate the pair for trade or industry.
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
        let lo = (i64::from(lo) * 10 + self.step - 1) / self.step * self.step;
        let hi = i64::from(hi) * 10 / self.step * self.step;
        (lo, hi.max(lo))
    }

    /// Depth of the building land between two streets that run the same
    /// way: (least, most).
    fn depth(&self, q: P) -> (i64, i64) {
        self.pick(q, self.p.net.depth_m, self.p.net.estate_depth_m)
    }

    /// Length of the building land between two cross streets.
    fn length(&self, q: P) -> (i64, i64) {
        self.pick(q, self.p.net.block_m, self.p.net.estate_block_m)
    }

    /// The estate takes its seat where a main road reaches its place in
    /// the ring on dry land, and reaches as far as its plots need land.
    fn seat_estate(&mut self, site: &Site<'_>) {
        let (industry, trade) = site.estates_m2;
        if industry + trade == 0 {
            return;
        }
        let seat_at = self.radius * i64::from(self.p.zone_ring_permille.1) / 1000;
        let m = self.m;
        let seats: Vec<P> = self
            .streets
            .iter()
            .filter_map(|s| {
                let (a, b) = s.arm?;
                let at = |v: i64| if s.vert { (s.c, v) } else { (v, s.c) };
                let mid = if s.vert { m.1 } else { m.0 };
                [mid + seat_at, mid - seat_at]
                    .into_iter()
                    .find(|&v| a <= v && v <= b)
                    .map(at)
            })
            .collect();
        let Some(seat) = seats.into_iter().find(|&q| self.site.kind(q) == DRY) else {
            return;
        };
        // Radius in decimetres of a disc with this many square metres.
        let land = u64::from(self.p.net.estate_land_permille);
        let reach = |m2: u64| (m2 * land / 10 * 7 / 22).isqrt() as i64;
        self.estate = Some((seat, reach(industry), reach(industry + trade)));
    }

    /// No other street meets the grid line too close to this place: at
    /// the very place it makes a crossing, well apart a junction of its
    /// own.
    fn free(&self, line: (u8, i64), at: i64) -> bool {
        let apart = if line.0 == 2 {
            self.apart_slant
        } else {
            self.apart
        };
        self.joints
            .get(&line)
            .is_none_or(|j| j.iter().all(|&e| e == at || (e - at).abs() >= apart))
    }

    /// Grid line and place on it of a street in a quarter: along the
    /// bands (`along`) at `axis` across them, or across the bands at
    /// `axis` along them.
    fn line(qd: &Quad, along: bool, axis: i64) -> (u8, i64) {
        if along {
            (u8::from(qd.flip), qd.wq(axis))
        } else {
            (u8::from(!qd.flip), qd.wp(axis))
        }
    }

    /// The line a street at `axis` ends on, and where: the street at the
    /// axis `end`, or the diagonal of the quarter.
    fn joint(&self, qd: &Quad, along: bool, axis: i64, end: i64) -> ((u8, i64), i64) {
        match self.slant {
            Some((i, _)) if end == DIAG => ((2, i as i64), axis),
            _ => (Self::line(qd, !along, end), Self::line(qd, along, axis).1),
        }
    }

    /// Whether a street at `axis` may end on the streets at `ends`.
    fn fits(&self, qd: &Quad, along: bool, axis: i64, ends: &[i64]) -> bool {
        ends.iter().all(|&e| {
            let (line, at) = self.joint(qd, along, axis, e);
            self.free(line, at)
        })
    }

    /// Whether a street at `axis` would end opposite another street on
    /// one of the streets at `ends`.
    fn meets(&self, qd: &Quad, along: bool, axis: i64, ends: &[i64]) -> bool {
        ends.iter().any(|&e| {
            let (line, at) = self.joint(qd, along, axis, e);
            self.joints.get(&line).is_some_and(|j| j.contains(&at))
        })
    }

    /// Where the next street goes: the near edge of a street of `class`
    /// between `lo` and `hi` beyond `cur` that fits the streets it ends
    /// on. If none fits there, the nearest place up to `cap` or a little
    /// short of `lo`, in single cells, and with `any` as a lane or a
    /// street, whichever lies opposite a street on the other side.
    #[allow(clippy::too_many_arguments)]
    fn choose(
        &self,
        rng: &mut Rng,
        qd: &Quad,
        along: bool,
        cur: i64,
        (lo, hi, cap): (i64, i64, i64),
        (class, any): (RoadClass, bool),
        ends: &[i64],
    ) -> Option<(i64, RoadClass)> {
        let h = self.half[class.index()];
        // Places with a junction of their own, and places opposite a street.
        let mut all: Vec<i64> = Vec::new();
        let mut opposite: Vec<i64> = Vec::new();
        let mut d = lo;
        while d <= hi {
            let axis = cur + d + h;
            if self.fits(qd, along, axis, ends) {
                if self.meets(qd, along, axis, ends) {
                    opposite.push(cur + d);
                } else {
                    all.push(cur + d);
                }
            }
            d += self.step;
        }
        if !opposite.is_empty() && rng.below(CROSSING_ONE_IN) == 0 {
            return Some((opposite[rng.below(opposite.len() as u64) as usize], class));
        }
        if !all.is_empty() {
            return Some((all[rng.below(all.len() as u64) as usize], class));
        }
        // A junction of its own a little further on before a crossing.
        while d <= cap {
            let axis = cur + d + h;
            if self.fits(qd, along, axis, ends) && !self.meets(qd, along, axis, ends) {
                return Some((cur + d, class));
            }
            d += self.step;
        }
        if !opposite.is_empty() {
            return Some((opposite[rng.below(opposite.len() as u64) as usize], class));
        }
        let cell = self.step / 2;
        let other = if class == RoadClass::Lane {
            RoadClass::Street
        } else {
            RoadClass::Lane
        };
        let classes = if any { vec![class, other] } else { vec![class] };
        let mut best: Option<((bool, bool, i64), i64, RoadClass)> = None;
        let mut d = (lo * 3 / 4 + cell - 1) / cell * cell;
        while d <= cap {
            for &c in &classes {
                let axis = cur + d + self.half[c.index()];
                // A junction of its own before a crossing.
                let key = (
                    self.meets(qd, along, axis, ends),
                    d < lo,
                    (2 * d - lo - hi).abs(),
                );
                if best.is_none_or(|b| key < b.0) && self.fits(qd, along, axis, ends) {
                    best = Some((key, cur + d, c));
                }
            }
            d += cell;
        }
        best.map(|b| (b.1, b.2))
    }

    /// Lay a street of a quarter from the axis `from` to the axis `to`
    /// of the streets it ends on.
    fn lay(&mut self, qd: &Quad, along: bool, axis: i64, (from, to): (i64, i64), class: RoadClass) {
        let (vert, c) = Self::line(qd, along, axis);
        let mut ends = [0; 2];
        for (k, e) in [from, to].into_iter().enumerate() {
            let (line, at) = self.joint(qd, along, axis, e);
            let j = self.joints.entry(line).or_default();
            if !j.contains(&at) {
                j.push(at);
            }
            // A street meets the diagonal where both are as far along.
            let e = if e == DIAG { axis } else { e };
            ends[k] = Self::line(qd, !along, e).1;
        }
        self.streets.push(Street {
            vert: vert == 1,
            c,
            a: ends[0].min(ends[1]),
            b: ends[0].max(ends[1]),
            class,
            market: false,
            arm: None,
            through: class != RoadClass::Lane,
            quay: false,
        });
    }

    /// Building land of a quarter. With `leg` the corner towards the
    /// diagonal is cut off: the one at the start of `p` and the end of `q`.
    fn block(&mut self, qd: &Quad, (p0, p1): (i64, i64), (q0, q1): (i64, i64), leg: i64) {
        let (a, b) = (qd.pt(p0, q0), qd.pt(p1, q1));
        let (lo, hi) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
        let cut = (leg > 0).then(|| {
            let c = qd.pt(p0, q1);
            let k = match (c.0 == lo.0, c.1 == lo.1) {
                (true, true) => 0,
                (false, true) => 1,
                (false, false) => 2,
                (true, false) => 3,
            };
            (k, leg)
        });
        if cut.is_some() {
            self.blocks.push(Land { a: lo, b: hi, cut });
            return;
        }
        // Land a quay runs through is two pieces of land, one on each side.
        let mut lands = vec![(lo, hi)];
        for &(vert, c, a, b, half) in &self.banks {
            let mut next = Vec::new();
            for (lo, hi) in lands {
                let (across, along) = if vert { ((lo.0, hi.0), (lo.1, hi.1)) } else { ((lo.1, hi.1), (lo.0, hi.0)) };
                if across.0 >= c + half || across.1 <= c - half || along.1 <= a || along.0 >= b {
                    next.push((lo, hi));
                    continue;
                }
                for (from, to) in [(across.0, c - half), (c + half, across.1)] {
                    if to - from >= self.step {
                        next.push(if vert { ((from, lo.1), (to, hi.1)) } else { ((lo.0, from), (hi.0, to)) });
                    }
                }
            }
            lands = next;
        }
        for (a, b) in lands {
            self.blocks.push(Land { a, b, cut: None });
        }
    }

    /// How far a main road runs from `from` towards `to`: over rivers a
    /// bridge can cross, not into the sea, and it ends on dry land.
    fn carry(&mut self, from: P, to: P) -> i64 {
        let cell = self.site.cell;
        let n = ((to.0 - from.0).abs() + (to.1 - from.1).abs()) / cell;
        let bridge = i64::from(self.p.bridge_max_m) * 10 + 2 * cell;
        let (mut dry, mut wet) = (0, 0);
        for i in 1..=n {
            let q = (
                from.0 + (to.0 - from.0) * i / n,
                from.1 + (to.1 - from.1) * i / n,
            );
            match self.site.kind(q) {
                DRY => (dry, wet) = (i, 0),
                SEA => break,
                RIVER => wet += cell,
                _ => {}
            }
            if wet > bridge {
                break;
            }
        }
        dry * cell
    }

    /// All street lines of the town.
    pub fn build(
        mut self,
        rng: &mut Rng,
        site: &Site<'_>,
    ) -> (Vec<Line>, Option<(i64, i64)>, Option<P>) {
        let p = self.p;
        let m = self.m;
        self.seams = site.seams_dm;
        let cell = i64::from(site.module_m.max(1)) * 10;
        self.step = 2 * cell;
        let hm = self.half[2];
        self.phase = (rng.below(360) as i64, rng.below(360) as i64);
        // The edges of a main road lie on cell lines.
        let axis = |v: i64| (v - hm).div_euclid(cell) * cell + hm;

        // The market square: an uneven rectangle around the middle.
        let (mut x0, mut y0) = (axis(m.0), axis(m.1));
        let (mut x1, mut y1) = (x0, y0);
        if site.population >= p.centre.min_population {
            let sq = i64::from(p.centre.square_radius_m) * 10;
            let a = sq * (100 + rng.below(41) as i64) / 100 / cell * cell;
            let b = sq * (85 + rng.below(31) as i64) / 100 / cell * cell;
            let (sx, sy) = (axis(m.0 - a), axis(m.1 - b));
            let corners =
                [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(i, j)| (sx + 2 * a * i, sy + 2 * b * j));
            if corners.iter().all(|&c| self.site.kind(c) == DRY) {
                self.square = Some((a, b));
                (x0, y0, x1, y1) = (sx, sy, sx + 2 * a, sy + 2 * b);
                for (vert, c, a, b) in [
                    (true, x0, y0, y1),
                    (true, x1, y0, y1),
                    (false, y0, x0, x1),
                    (false, y1, x0, x1),
                ] {
                    self.streets.push(Street {
                        vert,
                        c,
                        a,
                        b,
                        class: RoadClass::Main,
                        market: true,
                        arm: None,
                        through: true,
                        quay: false,
                    });
                }
            }
        }
        for (vert, c, at) in [
            (true, x0, y0),
            (true, x0, y1),
            (true, x1, y0),
            (true, x1, y1),
            (false, y0, x0),
            (false, y0, x1),
            (false, y1, x0),
            (false, y1, x1),
        ] {
            let j = self.joints.entry((u8::from(vert), c)).or_default();
            if !j.contains(&at) {
                j.push(at);
            }
        }

        // Main roads: each leaves the square at a corner as the
        // extension of one of its sides, like the sails of a windmill.
        let reach = self.radius * 115 / 100;
        for (from, (dx, dy)) in [
            ((x0, y1), (0, 1)),
            ((x1, y1), (1, 0)),
            ((x1, y0), (0, -1)),
            ((x0, y0), (-1, 0)),
        ] {
            // In whole large blocks, so the end is never close to a junction.
            let len = self.carry(from, (from.0 + dx * reach, from.1 + dy * reach)) / self.apart
                * self.apart;
            let len = if len < self.apart { 0 } else { len };
            if len > 0 {
                self.lobes.push(angle_of(dx, dy));
            }
            // Beyond that the road is built only where houses stand.
            let ends = [0, len, 2 * reach].map(|d| (from.0 + dx * d, from.1 + dy * d));
            let vert = dx == 0;
            let along = |q: P| if vert { q.1 } else { q.0 };
            let [o, e, far] = ends.map(along);
            self.streets.push(Street {
                vert,
                c: if vert { from.0 } else { from.1 },
                a: o.min(far),
                b: o.max(far),
                class: RoadClass::Main,
                market: false,
                arm: (len > 0).then_some((o.min(e), o.max(e))),
                through: true,
                quay: false,
            });
        }
        // Quays: the land on either side of a canal or a railway line is
        // a block of its own, and the bank a street to walk along.
        for (vert, c, a, b, class) in std::mem::take(&mut self.quays) {
            let (lo, hi) = (if vert { m.1 } else { m.0 } - reach, if vert { m.1 } else { m.0 } + reach);
            let (a, b) = (a.max(lo), b.min(hi));
            if b - a >= self.apart {
                self.streets.push(Street { vert, c, a, b, class, market: false, arm: None, through: true, quay: true });
                self.banks.push((vert, c, a, b, self.half[class.index()]));
            }
        }
        self.seat_estate(site);
        // Along a diagonal junctions lie as far apart as elsewhere.
        self.apart_slant = (1..)
            .map(|k| k * cell)
            .find(|d| 2 * d * d >= self.apart * self.apart)
            .unwrap_or(self.apart);
        // Larger towns get diagonal streets from corners of the market.
        let mut slanted = [false; 4];
        if self.square.is_some() && site.population >= p.net.diagonal_min_population {
            let (lo, hi) = p.net.diagonals;
            let n = lo + rng.below(u64::from(hi.saturating_sub(lo)) + 1) as u32;
            for _ in 0..n.min(4) {
                let free: Vec<usize> = (0..4).filter(|&k| !slanted[k]).collect();
                slanted[free[rng.below(free.len() as u64) as usize]] = true;
            }
        }

        // The quarters between the main roads.
        let hs = self.half[1];
        for (k, (c, s)) in [
            ((x0, y1), (1, 1)),
            ((x0, y0), (-1, 1)),
            ((x1, y0), (-1, -1)),
            ((x1, y1), (1, -1)),
        ]
        .into_iter()
        .enumerate()
        {
            let qd = Quad {
                o: (c.0 + s.0 * hm, c.1 + s.1 * hm),
                s,
                flip: rng.below(2) == 1,
            };
            if !slanted[k] {
                self.quarter(rng, &qd, reach);
                continue;
            }
            // The diagonal cuts the quarter into two wedges, each laid
            // out with its bands along its own main road.
            let gap = super::graph::slant_gap(hs, cell);
            let i = self.diagonals.len();
            self.diagonals.push(Diagonal { o: qd.o, s });
            self.joints.entry((2, i as i64)).or_default().push(-hm);
            self.slant = Some((i, gap));
            for flip in [qd.flip, !qd.flip] {
                self.quarter(rng, &Quad { flip, ..qd }, reach);
            }
            self.slant = None;
        }
        let lines = self.lines();
        let seat = self.estate.map(|e| e.0);
        (lines, self.square, seat)
    }

    /// Bands of a quarter, one beyond the other, each closed by a street
    /// that runs through the whole quarter.
    fn quarter(&mut self, rng: &mut Rng, qd: &Quad, reach: i64) {
        let [_, hs, hm] = self.half;
        let mut q = 0;
        let mut low = -hm;
        // Where the streets along the bands begin: on the main road or
        // on the diagonal, and from there they must reach on.
        let from = if self.slant.is_some() { DIAG } else { -hm };
        let begin = |axis: i64| if from == DIAG { axis } else { -hm };
        // The street that closes a band, and how far the band reaches.
        let mut open: Option<(i64, i64)> = None;
        while q < reach && self.streets.len() < MAX_STREETS {
            let (lo, hi) = self.depth(qd.pt(q, q));
            // Housing stands in two or three rows between through streets.
            let rows = 2 + rng.below(2) as i64;
            let d = lo + self.step * rng.below(((hi - lo) / self.step) as u64 + 1) as i64;
            let t0 = rows * d + (rows - 1) * 2 * hs;
            let range = (t0, t0 + 2 * self.step, t0 + 2 * self.apart);
            let Some((top, _)) =
                self.choose(rng, qd, true, q, range, (RoadClass::Street, false), &[from])
            else {
                break;
            };
            let band = Band {
                q,
                t: top - q,
                low,
                top: top + hs,
            };
            let end = self.band(rng, qd, band, reach);
            if let Some((axis, before)) = open
                && before.max(end) > begin(axis)
            {
                self.lay(qd, true, axis, (from, before.max(end)), RoadClass::Street);
            }
            open = Some((band.top, end));
            q = top + 2 * hs;
            low = band.top;
        }
        if let Some((axis, end)) = open
            && end > begin(axis)
        {
            self.lay(qd, true, axis, (from, end), RoadClass::Street);
        }
    }

    /// Districts of a band, one beside the other, each closed by a
    /// street across the band. Returns the axis of the last one.
    fn band(&mut self, rng: &mut Rng, qd: &Quad, band: Band, reach: i64) -> i64 {
        let [hl, hs, hm] = self.half;
        let Band { q, t, low, top } = band;
        // Beside a diagonal the land of the band begins at a slant: `p`
        // is where its whole depth is building land.
        let gap = self.slant.map_or(0, |s| s.1);
        let (mut p, mut left) = match self.slant {
            Some(_) => (q + t + gap, DIAG),
            None => (0, -hm),
        };
        while p < reach && self.streets.len() < MAX_STREETS {
            // A district that would run into the estate belongs to it,
            // but at a diagonal the core keeps its small blocks: a large
            // block with a cut corner has a middle no plot reaches.
            let near = qd.pt(p + 400, q + t / 2);
            let c = [400, 1200, 2000]
                .into_iter()
                .map(|d| qd.pt(p + d, q + t / 2))
                .find(|&c| self.estate_at(c).is_some() && !(left == DIAG && self.central(near)))
                .unwrap_or(near);
            let estate = self.estate_at(c).is_some();
            let depth = self.depth(c);
            let (llo, lhi) = self.length(c);
            let ends = [low, top];
            // At the diagonal the rows run up to it, like a herringbone.
            let slanted = left == DIAG;
            let flat = estate || rng.below(100) < FLAT_PERCENT || slanted;
            // Lorries need more than a lane.
            let inner = if self.central(c) && !estate {
                RoadClass::Lane
            } else {
                RoadClass::Street
            };
            // Blocks along the band: rows between long streets, each row
            // with cross streets of its own, so they meet the long
            // streets in T-junctions. Blocks across the band stand side
            // by side; where the band is too deep for one block, a street
            // runs through the middle of the district and each half has
            // cross streets of its own.
            let (lens, cross, n) = if flat {
                let cross = if estate {
                    RoadClass::Street
                } else {
                    RoadClass::Lane
                };
                ((llo, lhi), cross, 2 + rng.below(3) as i64)
            } else {
                (depth, inner, 2 + rng.below(4) as i64)
            };
            if flat || t > lhi {
                let gaps = (n - 1) * 2 * hl / self.step * self.step;
                let range = (
                    n * lens.0 + gaps,
                    n * lens.1 + gaps,
                    n * lens.1 + gaps + 2 * self.apart,
                );
                let found = self
                    .choose(rng, qd, false, p, range, (RoadClass::Street, true), &ends)
                    .and_then(|(right, border)| {
                        let sides = (left, right + self.half[border.index()]);
                        let rows = if flat {
                            self.rows(rng, qd, band, depth, sides)
                        } else {
                            let mid = (t - 2 * hs) / 2 / self.step * self.step;
                            let s = self.step;
                            [0, s, -s, 2 * s, -2 * s, 3 * s, -3 * s]
                                .into_iter()
                                .map(|o| mid + o)
                                .find(|&a| {
                                    a >= depth.0
                                        && t - a - 2 * hs >= depth.0
                                        && self.fits(qd, true, q + a + hs, &[sides.0, sides.1])
                                })
                                .map(|a| vec![a, t - a - 2 * hs])
                        };
                        rows.map(|rows| (right, border, rows))
                    });
                if let Some((right, border, rows)) = found {
                    let hb = self.half[border.index()];
                    let mut qa = q;
                    for (r, &d) in rows.iter().enumerate() {
                        let qb = qa + d;
                        let under = if r == 0 { low } else { qa - hs };
                        let over = if r + 1 == rows.len() { top } else { qb + hs };
                        if r + 1 < rows.len() {
                            self.lay(qd, true, over, (left, right + hb), RoadClass::Street);
                        }
                        // The first block at a diagonal: its corner is
                        // cut off as deep as the row, and it is as long
                        // as the others along its middle.
                        let mut leg = if slanted { d } else { 0 };
                        let mut cur = if slanted { qb + gap } else { p };
                        loop {
                            let least = if leg > 0 {
                                (lens.0 - leg / 2).max(self.apart) / self.step * self.step
                            } else {
                                lens.0
                            };
                            // The last block of the row is no stump.
                            let most = (lens.1 - leg / 2)
                                .max(least)
                                .min(right - cur - 2 * hs - lens.0 * 6 / 10);
                            if most < least {
                                break;
                            }
                            let range = (least, most, most);
                            let Some((e, class)) = self.choose(
                                rng,
                                qd,
                                false,
                                cur,
                                range,
                                (cross, true),
                                &[under, over],
                            ) else {
                                break;
                            };
                            let h = self.half[class.index()];
                            self.block(qd, (cur - leg, e), (qa, qb), leg);
                            self.lay(qd, false, e + h, (under, over), class);
                            cur = e + 2 * h;
                            leg = 0;
                        }
                        self.block(qd, (cur - leg, right), (qa, qb), leg);
                        qa = qb + 2 * hs;
                    }
                    self.lay(qd, false, right + hb, (low, top), border);
                    left = right + hb;
                    p = right + 2 * hb;
                    continue;
                }
            }
            // Blocks across the whole band, side by side.
            let mut cur = p;
            let mut right = None;
            let mut leg = if slanted { t } else { 0 };
            for i in 0..n {
                let last = i + 1 == n;
                let want = if last { RoadClass::Street } else { inner };
                let range = (depth.0, depth.1, depth.1 + self.apart);
                let Some((e, class)) = self.choose(rng, qd, false, cur, range, (want, true), &ends)
                else {
                    break;
                };
                let h = self.half[class.index()];
                self.block(qd, (cur - leg, e), (q, q + t), leg);
                self.lay(qd, false, e + h, (low, top), class);
                cur = e + 2 * h;
                leg = 0;
                right = Some(e + h);
                if last {
                    break;
                }
            }
            let Some(right) = right else {
                break;
            };
            left = right;
            p = cur;
        }
        left
    }

    /// Depths of the rows of a district whose blocks lie along the band,
    /// so that the streets between the rows fit the streets of the
    /// district before it.
    fn rows(
        &mut self,
        rng: &mut Rng,
        qd: &Quad,
        band: Band,
        (lo, hi): (i64, i64),
        sides: (i64, i64),
    ) -> Option<Vec<i64>> {
        let gap = 2 * self.half[1];
        // At a diagonal the streets of the other wedge leave fewer
        // places free: rows may be a little shallower or deeper there
        // rather than leave one deep block with a long slant.
        let slanted = sides.0 == DIAG;
        let (lo, hi) = if slanted {
            (lo - self.step, hi + 2 * self.step)
        } else {
            (lo, hi)
        };
        let tries = if slanted { 6 * ROW_TRIES } else { ROW_TRIES };
        let mut k = 1;
        while (band.t - gap * (k - 1)) / k > hi {
            k += 1;
        }
        if k > 1 && (band.t - gap * (k - 1)) / k < lo * 3 / 4 {
            k -= 1;
        }
        let land = band.t - gap * (k - 1);
        let units = land / self.step;
        // A band of an odd number of cells: one row is a cell deeper.
        let odd = land - units * self.step;
        let k = k as usize;
        for attempt in 0..tries {
            let mut rows = vec![units / k as i64; k];
            for _ in 0..units % k as i64 {
                rows[rng.below(k as u64) as usize] += 1;
            }
            // Rows differ in depth, as far as their measures allow.
            for _ in 0..2 * k {
                let (i, j) = (rng.below(k as u64) as usize, rng.below(k as u64) as usize);
                if i != j && (rows[i] - 1) * self.step >= lo && (rows[j] + 1) * self.step <= hi {
                    rows[i] -= 1;
                    rows[j] += 1;
                }
            }
            let mut rows: Vec<i64> = rows.iter().map(|&r| r * self.step).collect();
            rows[k - 1] += odd;
            let mut at = band.q;
            // T-junctions first; crossings with the streets of the
            // district before only if nothing else fits.
            let fit = rows[..k - 1].iter().all(|&r| {
                at += r + gap;
                let axis = at - gap / 2;
                self.fits(qd, true, axis, &[sides.0, sides.1])
                    && (attempt >= tries * 2 / 3 || !self.meets(qd, true, axis, &[sides.0]))
            });
            if fit {
                return Some(rows);
            }
        }
        if !slanted {
            return None;
        }
        // No even rows fit between the streets that end on the diagonal
        // from its other side: rather than leave one triangle as deep as
        // the band, with a middle no plot reaches, take row by row the
        // street that fits nearest to a row of the usual depth.
        let least = (lo * 3 / 4 / self.step).max(1) * self.step;
        let want = (3 * lo + hi) / 4;
        let (mut rows, mut from) = (Vec::new(), band.q);
        let end = band.q + band.t;
        loop {
            let most = end - from - gap - least;
            let fitting = |net: &Self, d: i64, crossing: bool| {
                let axis = from + d + gap / 2;
                net.fits(qd, true, axis, &[sides.0, sides.1])
                    && (crossing || !net.meets(qd, true, axis, &[sides.0]))
            };
            let depths = || {
                (0..)
                    .map(|i| least + i * self.step)
                    .take_while(|&d| d <= most)
            };
            let next = [false, true].into_iter().find_map(|crossing| {
                depths()
                    .filter(|&d| fitting(self, d, crossing))
                    .min_by_key(|&d| (d - want).abs())
            });
            let Some(d) = next else {
                break;
            };
            rows.push(d);
            from += d + gap;
        }
        rows.push(end - from);
        (rows.len() > 1).then_some(rows)
    }

    /// Building land that stands: inside the town, all of it dry with a
    /// street's width around it, and not too steep.
    fn stands(&mut self, land: Land) -> bool {
        let (a, b) = (land.a, land.b);
        let c = ((a.0 + b.0) / 2, (a.1 + b.1) / 2);
        if !self.inside(c) {
            return false;
        }
        let cell = self.site.cell;
        let around = self.half[1];
        let (x0, y0, x1, y1) = (a.0 - around, a.1 - around, b.0 + around, b.1 + around);
        let (nx, ny) = ((x1 - x0) / cell + 1, (y1 - y0) / cell + 1);
        let (mut least, mut most) = (i64::MAX, i64::MIN);
        for j in 0..=ny {
            for i in 0..=nx {
                let q = (x0 + (x1 - x0) * i / nx, y0 + (y1 - y0) * j / ny);
                if self.site.kind(q) != DRY {
                    return false;
                }
                let h = self.site.height(q);
                least = least.min(h);
                most = most.max(h);
            }
        }
        let across = (x1 - x0).max(y1 - y0);
        (most - least) * 1000 <= i64::from(self.p.max_slope_permille) * across
    }

    /// A through street may run on between two built parts: over open
    /// land, and over a river a bridge can cross.
    fn bridges(&mut self, vert: bool, c: i64, (a, b): (i64, i64)) -> bool {
        let cell = self.site.cell;
        let most = i64::from(self.p.bridge_max_m) * 10 + 2 * cell;
        if b - a > i64::from(self.p.net.gap_max_m) * 10 {
            return false;
        }
        let mut wet = 0;
        let mut v = a;
        while v <= b {
            match self.site.kind(if vert { (c, v) } else { (v, c) }) {
                SEA => return false,
                RIVER => wet += cell,
                _ => {}
            }
            v += cell;
        }
        wet <= most
    }

    /// The streets as lines: of every street the stretches that have
    /// standing land beside them.
    fn lines(&mut self) -> Vec<Line> {
        let blocks = std::mem::take(&mut self.blocks);
        // No land lies across a seam of the grid: a block that reaches
        // one ends at the street along it.
        let (south, north) = self.seams;
        let hs = self.half[1];
        let least = self.apart / 2;
        let standing: Vec<Land> = blocks
            .into_iter()
            .filter_map(|mut b| {
                let (lo, hi) = (south + hs, north - hs);
                if b.a.1 >= lo && b.b.1 <= hi {
                    return Some(b);
                }
                b.a.1 = b.a.1.max(lo);
                b.b.1 = b.b.1.min(hi);
                (b.cut.is_none() && b.b.1 - b.a.1 >= least).then_some(b)
            })
            .filter(|&b| self.stands(b))
            .collect();
        // Along a seam a street runs as far as land stands beside it.
        let mut seam_streets = Vec::new();
        for (seam, beside) in [(south, south + hs), (north, north - hs)] {
            let at: Vec<&Land> = standing
                .iter()
                .filter(|b| b.a.1 == beside || b.b.1 == beside)
                .collect();
            let (Some(x0), Some(x1)) = (
                at.iter().map(|b| b.a.0).min(),
                at.iter().map(|b| b.b.0).max(),
            ) else {
                continue;
            };
            seam_streets.push(Line {
                pts: vec![(x0 - 2 * hs, seam), (x1 + 2 * hs, seam)],
                class: RoadClass::Street,
                market: false,
            });
        }
        let half = self.radius * 3 / 2 + 1000;
        let mut grid = Grid::new(self.m.0, self.m.1, half, 640);
        for (i, b) in standing.iter().enumerate() {
            grid.insert(i as u32, b.a, b.b);
        }
        let mut near = Vec::new();
        let mut built = |q: P| {
            grid.query(q, q, &mut near);
            near.iter().any(|&i| standing[i as usize].holds(q))
        };
        let streets = std::mem::take(&mut self.streets);
        let mut lines = Vec::new();
        let mut quay_lines = Vec::new();
        for s in &streets {
            let mut cuts = vec![s.a, s.b];
            if let Some(j) = self.joints.get(&(u8::from(s.vert), s.c)) {
                cuts.extend(j.iter().copied().filter(|&v| s.a < v && v < s.b));
            }
            // A main road ends where the land carries it no farther, but
            // not just past a junction.
            if let Some((a, b)) = s.arm {
                for end in [a, b] {
                    if cuts.iter().all(|&v| (v - end).abs() >= self.apart) {
                        cuts.push(end);
                    }
                }
            }
            if s.quay {
                let mut v = s.a + self.apart;
                while v < s.b {
                    cuts.push(v);
                    v += self.apart;
                }
            }
            cuts.sort_unstable();
            cuts.dedup();
            let beside = self.half[s.class.index()] + self.step / 2;
            let mut keep: Vec<bool> = cuts
                .windows(2)
                .map(|w| {
                    let mid = (w[0] + w[1]) / 2;
                    // (no quay close beside a street of the net: that
                    // street is the one along the bank)
                    if s.quay
                        && streets.iter().any(|o| {
                            !o.quay && o.vert == s.vert && (o.c - s.c).abs() < self.apart && o.a <= w[1] && w[0] <= o.b
                        })
                    {
                        return false;
                    }
                    s.arm.is_some_and(|(a, b)| a <= w[0] && w[1] <= b)
                        || s.market
                        || [s.c - beside, s.c + beside]
                            .into_iter()
                            .any(|o| built(if s.vert { (o, mid) } else { (mid, o) }))
                })
                .collect();
            if s.through {
                let mut i = 0;
                while i < keep.len() {
                    let Some(from) = (i..keep.len())
                        .find(|&k| keep[k] && !keep.get(k + 1).copied().unwrap_or(true))
                    else {
                        break;
                    };
                    let Some(to) = (from + 1..keep.len()).find(|&k| keep[k]) else {
                        break;
                    };
                    if self.bridges(s.vert, s.c, (cuts[from + 1], cuts[to])) {
                        keep[from + 1..to].fill(true);
                    }
                    i = to;
                }
            }
            let mut i = 0;
            while i < keep.len() {
                if !keep[i] {
                    i += 1;
                    continue;
                }
                let from = i;
                while i < keep.len() && keep[i] {
                    i += 1;
                }
                let at = |v: i64| if s.vert { (s.c, v) } else { (v, s.c) };
                // Streets end at the seams.
                let (mut a, mut b) = (cuts[from], cuts[i]);
                if s.vert {
                    (a, b) = (a.max(south), b.min(north));
                } else if s.c <= south + 2 * hs || s.c >= north - 2 * hs {
                    continue;
                }
                if a >= b {
                    continue;
                }
                if s.quay {
                    quay_lines.push(lines.len());
                }
                lines.push(Line {
                    pts: vec![at(a), at(b)],
                    class: s.class,
                    market: s.market,
                });
            }
        }
        // A quay runs from one street that meets it to another: it never
        // ends blind on the bank.
        let reach = 0;
        loop {
            let mut changed = false;
            for &i in &quay_lines {
                let (a, b) = (lines[i].pts[0], lines[i].pts[1]);
                if a == b {
                    continue;
                }
                let vert = a.0 == b.0;
                let (c, from, to) = if vert { (a.0, a.1, b.1) } else { (a.1, a.0, b.0) };
                let met: Vec<i64> = lines
                    .iter()
                    .enumerate()
                    .filter(|&(k, l)| k != i && l.pts.len() == 2 && l.pts[0] != l.pts[1])
                    .filter_map(|(_, l)| {
                        let (p, q) = (l.pts[0], l.pts[1]);
                        let (oc, lo, hi) = match (vert, p.0 == q.0, p.1 == q.1) {
                            (true, _, true) => (p.1, p.0.min(q.0), p.0.max(q.0)),
                            (false, true, _) => (p.0, p.1.min(q.1), p.1.max(q.1)),
                            _ => return None,
                        };
                        (lo - reach <= c && c <= hi + reach && from <= oc && oc <= to).then_some(oc)
                    })
                    .collect();
                let ends = match (met.iter().min(), met.iter().max()) {
                    (Some(&lo), Some(&hi)) if hi - lo >= self.apart => (lo, hi),
                    _ => (from, from),
                };
                if ends != (from, to) {
                    changed = true;
                    lines[i].pts = if vert { vec![(c, ends.0), (c, ends.1)] } else { vec![(ends.0, c), (ends.1, c)] };
                }
            }
            if !changed {
                break;
            }
        }
        lines.retain(|l| l.pts.len() != 2 || l.pts[0] != l.pts[1]);
        // A diagonal runs from the market as far as land stands beside
        // it, without a gap.
        let hm = self.half[2];
        for (i, d) in self.diagonals.iter().enumerate() {
            let mut cuts = self.joints.get(&(2, i as i64)).cloned().unwrap_or_default();
            cuts.sort_unstable();
            cuts.dedup();
            let at = |v: i64| (d.o.0 + d.s.0 * v, d.o.1 + d.s.1 * v);
            let beside = self.half[1] * 2 + self.step;
            let last = cuts.windows(2).rposition(|w| {
                let mid = (w[0] + w[1]) / 2;
                [(beside, 0), (0, beside)]
                    .into_iter()
                    .any(|(dp, dq)| built((d.o.0 + d.s.0 * (mid + dp), d.o.1 + d.s.1 * (mid + dq))))
            });
            if let Some(last) = last {
                lines.push(Line {
                    pts: vec![at(-hm), at(cuts[last + 1])],
                    class: RoadClass::Street,
                    market: false,
                });
            }
        }
        lines.extend(seam_streets);
        lines
    }
}

/// Loosens the net of a town up with the measures of the data.
pub fn loosen(
    graph: &mut super::graph::Graph,
    rng: &mut Rng,
    p: &StreetGen,
    site: &Site<'_>,
    map: &mut SiteMap<'_, '_>,
    core: impl Fn(P) -> bool,
) {
    let n = &p.net;
    let dm = |m: u32| i64::from(m) * 10;
    let half = [RoadClass::Lane, RoadClass::Street, RoadClass::Main]
        .map(|c| i64::from(super::CityStreets::width_dm(p, c)) / 2);
    let cell = dm(site.module_m.max(1));
    let squares = match n.citizens_per_square {
        0 => 0,
        per => (site.population / per) as usize,
    };
    let l = super::graph::Loosen {
        court_percent: u64::from(n.court_percent),
        merge_percent: u64::from(n.merge_percent),
        cross_percent: u64::from(n.cross_percent),
        grown_percent: u64::from(n.grown_percent),
        court: dm(p.turn_square_m) / 2,
        lane_min: dm(p.dead_end_min_m),
        path_min: dm(n.path_min_m),
        // Estates keep their large blocks and their through streets.
        deep_max: dm(n.depth_m.1.1) + 4 * cell,
        long_max: dm(n.block_m.1.1) + 4 * cell,
        squares,
        square_side: (dm(n.square_side_m.0), dm(n.square_side_m.1)),
    };
    // Grown quarters: water within reach, or the land rises around.
    let reach = dm(n.grown_reach_m);
    let grown = |q: P| {
        let around = [
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
            (0, -1),
            (1, -1),
        ]
        .map(|(x, y)| (q.0 + x * reach, q.1 + y * reach));
        if around.iter().any(|&a| map.kind(a) != DRY) {
            return true;
        }
        let heights = around.map(|a| map.height(a));
        let rise = heights.iter().max().unwrap_or(&0) - heights.iter().min().unwrap_or(&0);
        rise * 1000 > i64::from(n.grown_slope_permille) * 2 * reach
    };
    graph.loosen(rng, half, cell, &l, core, grown);
}
