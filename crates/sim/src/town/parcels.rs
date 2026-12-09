//! Plots along the edges of the blocks.
//!
//! Every block is walked once around with the block on the left. Stretches
//! of its edge between two corners are filled with plots. A plot is a
//! four-cornered piece of the block: its front follows the street, its
//! sides stand square to the street where they start (so they fan out or
//! close in on a bend, and neighbours share them), and its back lies in
//! the middle of the block, where the plots of the street behind begin.
//! Corners of blocks in the centre get a corner plot with two fronts.

use super::geom::{
    Grid, P, along, angle_diff, convex_overlap, cross, crossing, dist, dist2, in_core, inside, length,
    poly_segment_dist2, step,
};
use super::graph::{Face, Graph};
use super::site::{DRY, SiteMap};
use super::{Access, Block, BlockKind, CityStreets, Plot, RoadClass, Yard};
use crate::rng::Rng;
use crate::trig::{angle_of, dir};
use content::{PlotStyle, StreetGen};

pub struct Input<'i> {
    pub p: &'i StreetGen,
    pub m: P,
    pub radius: i64,
    pub centre_radius: i64,
    pub graph: &'i Graph,
    pub faces: &'i [Face],
    pub block_of_face: &'i [Option<u32>],
    pub blocks: &'i [Block],
    /// Index of the first road segment of each edge.
    pub first_seg: &'i [u32],
    pub landmarks: u8,
    /// Frontage the detached buildings of the town ask for, one entry
    /// each; empty: the widths of the plot style.
    pub fronts_m: &'i [u32],
    /// The same for the buildings in rows; empty: the centre widths.
    pub row_fronts_m: &'i [u32],
    /// The same for the buildings of the trade and industrial estates.
    pub estate_fronts_m: &'i [u32],
    /// Plots the halls of the estates ask for, the largest first.
    pub hall_plots: &'i [super::HallPlot],
    /// Module of the building grid (docs/konzepte/bauraster.md).
    pub module_m: u32,
}

/// Overlap between plots and with roads that still counts as touching.
const TOL_DM: i64 = 5;
/// Tangent of the largest bend a frontage runs through without a break,
/// per mille (50 degrees): plots fan out round gentler bends.
const STRAIGHT_PERMILLE: i64 = 1192;
/// The direction of a street at a point is taken over this far each way.
const TANGENT_DM: i64 = 20;
/// Corners between 30 and 150 degrees get a corner plot: the cosine of
/// the sharpest, per mille.
const CORNER_COS_PERMILLE: i64 = 866;

struct Placer<'i, 's, 't, 'a> {
    inp: &'i Input<'i>,
    map: &'s mut SiteMap<'t, 'a>,
    plots: Vec<Plot>,
    /// The block in work belongs to a trade or industrial estate.
    estate: bool,
    /// The land in work is the open edge of the town, not a block.
    open: bool,
    /// Which of the hall plots are cut already.
    halls_cut: Vec<bool>,
    quads: Vec<[P; 4]>,
    grid: Grid,
    /// Road segments as (a, b, half width).
    roads: Vec<(P, P, i64)>,
    road_grid: Grid,
    near: Vec<u32>,
    /// Plots that keep the outline they were cut with.
    fixed: Vec<bool>,
    /// Plots in an estate: they grow only with both back corners at once,
    /// so that a hall's rectangle stays one.
    rect: Vec<bool>,
    /// A plot that is being reshaped and may overlap its old self.
    skip: Option<u32>,
    /// Plot widths in dm, sorted, without doubles: outside and centre.
    widths: [Vec<i64>; 2],
    /// Module of the building grid in dm.
    module: i64,
    /// Row widths in dm to draw from: one for each building that looks
    /// for a place in a row, else the centre widths as listed.
    row_picks: Vec<i64>,
}

/// One stretch of a block edge between two corners.
struct Chain {
    pts: Vec<P>,
    total: i64,
    /// Global road segment of each stretch between two points.
    segs: Vec<u32>,
    half: i64,
    /// Arc length range that lies on the market square.
    market: Option<(i64, i64)>,
}

/// Where a side of a plot leaves the street: the point on the frontage,
/// the compass direction into the block and how deep the plot may be.
#[derive(Clone, Copy)]
struct Side {
    f: P,
    back_deg: i64,
    depth: i64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Wall to wall; a town house fills its plot and has no yard.
    Row {
        town: bool,
    },
    /// Two fronts where a block turns from one street into the next.
    Corner,
    Landmark,
    Detached {
        side: i8,
    },
    /// The plot of a hall in an estate: of a fixed depth, with land free
    /// before the hall, to each side and behind it (dm).
    Hall {
        depth: i64,
        front: i64,
        side: i64,
        back: i64,
    },
}

impl<'i> Placer<'i, '_, '_, '_> {
    /// The style lives in the content, not in the placer: callers may
    /// keep it while they place plots.
    fn style(&self, central: bool) -> &'i PlotStyle {
        let p = self.inp.p;
        if central { &p.centre.plots } else { &p.plots }
    }

    /// Least depth of a plot of either style, in decimetres.
    fn least_depth(&self) -> u32 {
        let p = self.inp.p;
        p.centre.plots.depth_min_m.min(p.plots.depth_min_m) * 10
    }

    fn central(&self, q: P) -> bool {
        // No rows in a trade or industrial estate.
        !self.estate
            && in_core(
                q,
                self.inp.m,
                self.inp.centre_radius,
                self.inp.p.centre.edge_swing_permille,
            )
    }

    /// Is the back of the plot too narrow for its front?
    fn tapered(&self, q: &[P; 4]) -> bool {
        dist(q[2], q[3]) * 1000 < dist(q[0], q[1]) * i64::from(self.inp.p.taper_min_permille)
    }

    /// Room behind the frontage at `f`: how deep a plot may be so that it
    /// ends where the plot from the street behind would end too. None
    /// where a house does not fit.
    fn depth(&mut self, ch: &Chain, f: P, back_deg: i64, want: Option<i64>) -> Option<i64> {
        let style = self.style(self.central(f));
        let (min, usual, max) = (
            i64::from(style.depth_min_m) * 10,
            i64::from(style.depth_m) * 10,
            i64::from(style.depth_max_m) * 10,
        );
        // Plots reach the middle of the block: blocks deeper than this
        // were split when the streets were laid out.
        // (In an estate they reach it however deep the block is: the
        // yards of the trade fill its middle.)
        let deep = if self.estate {
            i64::from(u16::MAX)
        } else {
            max.max(2 * min + 100)
        };
        let from = step(f, back_deg, TOL_DM);
        let to = step(f, back_deg, 2 * deep + 300);
        let ray = dir(back_deg);
        self.road_grid.query(from, to, &mut self.near);
        let hit = self
            .near
            .iter()
            .filter_map(|&s| {
                let (a, b, half) = self.roads[s as usize];
                let x = crossing(from, to, a, b)?;
                // How square the road lies to the ray, 0..=1024.
                let v = (b.0 - a.0, b.1 - a.1);
                let len = (v.0 * v.0 + v.1 * v.1).isqrt().max(1);
                let square = (ray.0 * v.1 - ray.1 * v.0).abs() / len;
                Some((dist(f, x) - half, square))
            })
            .min();
        if let Some(d) = want {
            // A landmark takes the depth it needs if the block has it.
            return hit
                .is_none_or(|(free, _)| free - 2 * TOL_DM >= d)
                .then_some(d);
        }
        let Some((free, square)) = hit else {
            return Some(usual);
        };
        // Both sides share the block; on a slanting road the border is
        // the line as far from one street as from the other.
        let shared = if self.open {
            (free * square / (1024 + square)).min(deep)
        } else {
            self.middle(ch, f, back_deg, free)
        };
        // A house and the least yard behind it.
        let shallow = min - i64::from(style.back_min_m) * 10 + 10;
        let half = (free - 2 * TOL_DM) / 2;
        if shared >= min {
            Some(shared)
        } else if style.attached && half >= shallow {
            // Too shallow for two plots of the usual depth: both streets
            // still get their row, with small yards back to back.
            Some(half.min(min))
        } else if free - 2 * TOL_DM >= min {
            // A shallow block holds one row only.
            Some((free - 2 * TOL_DM).min(deep))
        } else if style.strip_min_m > 0 && free - 2 * TOL_DM >= i64::from(style.strip_min_m) * 10 {
            // A strip between two streets: its houses reach from one
            // street to the other.
            Some(free - 2 * TOL_DM)
        } else {
            None
        }
    }

    /// How far a plot reaches into its block at `f`: up to where the
    /// land lies nearer to another street of the block than to its own.
    /// All plots of a block cut that way share the block without a rest.
    fn middle(&mut self, ch: &Chain, f: P, back_deg: i64, free: i64) -> i64 {
        let clear = |pl: &mut Self, d: i64| {
            let q = step(f, back_deg, d);
            let r = d + i64::from(CityStreets::width_dm(pl.inp.p, RoadClass::Main)) / 2;
            pl.road_grid
                .query((q.0 - r, q.1 - r), (q.0 + r, q.1 + r), &mut pl.near);
            pl.near.iter().all(|&s| {
                if ch.segs.contains(&s) {
                    return true;
                }
                let (a, b, half) = pl.roads[s as usize];
                let reach = d + half;
                segment_dist2(q, a, b) >= reach * reach
            })
        };
        let (mut lo, mut hi) = (0, free.max(0));
        while hi - lo > 2 {
            let mid = (lo + hi) / 2;
            if clear(self, mid) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// The frontage at arc length `s` of a chain: the point on the edge of
    /// the street and the compass direction square into the block.
    fn edge(&self, ch: &Chain, s: i64) -> (P, i64) {
        let (a, _) = along(&ch.pts, (s - TANGENT_DM).max(0));
        let (b, _) = along(&ch.pts, (s + TANGENT_DM).min(ch.total));
        let (at, _) = along(&ch.pts, s);
        // The block lies left of the walking direction.
        let back_deg = (angle_of(b.0 - a.0, b.1 - a.1) - 90).rem_euclid(360);
        (step(at, back_deg, ch.half), back_deg)
    }

    fn side(&mut self, ch: &Chain, s: i64, want: Option<i64>) -> Option<Side> {
        let (f, back_deg) = self.edge(ch, s);
        let depth = self.depth(ch, f, back_deg, want)?;
        Some(Side { f, back_deg, depth })
    }

    /// The plot is within reach and clear of other plots, of roads and of
    /// water.
    fn fits(&mut self, quad: &[P; 4]) -> bool {
        let (lo, hi) = bounds(quad);
        let reach = self.inp.radius * 5 / 4;
        if dist2(quad[0], self.inp.m) > reach * reach {
            return false;
        }
        self.grid.query(lo, hi, &mut self.near);
        if self
            .near
            .iter()
            .any(|&i| Some(i) != self.skip && convex_overlap(&self.quads[i as usize], quad, TOL_DM))
        {
            return false;
        }
        let widest = i64::from(CityStreets::width_dm(self.inp.p, RoadClass::Main)) / 2;
        self.road_grid.query(
            (lo.0 - widest, lo.1 - widest),
            (hi.0 + widest, hi.1 + widest),
            &mut self.near,
        );
        for &s in &self.near {
            let (a, b, half) = self.roads[s as usize];
            let half = half - TOL_DM;
            if a.0.max(b.0) + half < lo.0
                || a.0.min(b.0) - half > hi.0
                || a.1.max(b.1) + half < lo.1
                || a.1.min(b.1) - half > hi.1
            {
                continue;
            }
            if poly_segment_dist2(quad, a, b) < half * half {
                return false;
            }
        }
        let c = (
            quad.iter().map(|q| q.0).sum::<i64>() / 4,
            quad.iter().map(|q| q.1).sum::<i64>() / 4,
        );
        quad.iter().chain([&c]).all(|&q| self.map.kind(q) == DRY)
    }

    /// Add a plot with the given corners. `house_w` is the widest house,
    /// `depth` the depth of the rectangle on the front edge.
    #[allow(clippy::too_many_arguments)]
    fn push(
        &mut self,
        rng: &mut Rng,
        quad: [P; 4],
        block: Option<u32>,
        segment: u32,
        depth: i64,
        house_w: i64,
        kind: Kind,
        corner: bool,
        prev: Option<u32>,
    ) -> u32 {
        let p = self.inp.p;
        let (f0, f1) = (quad[0], quad[1]);
        let chord = dist(f0, f1);
        let back_deg = (angle_of(f1.0 - f0.0, f1.1 - f0.1) - 90).rem_euclid(360);
        let mid = ((f0.0 + f1.0) / 2, (f0.1 + f1.1) / 2);
        let c = step(mid, back_deg, depth / 2);
        let central = self.central(c);
        // The kind of plot decides, not which side of the centre's edge
        // its middle happens to lie on.
        let style = self.style(!matches!(kind, Kind::Detached { .. } | Kind::Hall { .. }));
        let (garden, garage, parking) = style.yard_permille;
        let back_min = i64::from(style.back_min_m) * 10;
        // The house is a rectangle on the front edge; it must stay inside
        // the plot, whose sides may close in towards the back.
        let deepest = room(&quad, 0, 0).3;
        let (front, max_w, max_d, side) = match kind {
            Kind::Landmark => {
                let max_d = depth.min(deepest) - 2 * back_min;
                let (l, h, chord, _) = room(&quad, back_min, back_min + max_d.max(0));
                let half = (chord / 2 - l).min(h - chord / 2);
                (back_min, (2 * half).min(house_w) - 2 * back_min, max_d, 0)
            }
            Kind::Corner => {
                // The corner house stands on the front of the street that
                // leaves, as wide as the plot is at its depth. A sharp
                // corner holds a shallower house: a kiosk at least.
                let full = i64::from(style.corner_m) * 10;
                let narrow = self.widths[1][0];
                let fit = |d: i64| {
                    let (l, h, chord, _) = room(&quad, 0, d);
                    let half = (chord / 2 - l).min(h - chord / 2);
                    (2 * half + 2 * TOL_DM).min(chord).min(house_w)
                };
                let d = [full, full * 2 / 3, 40]
                    .into_iter()
                    .find(|&d| fit(d) >= narrow.min(d))
                    .unwrap_or(full);
                (0, fit(d), d.min(deepest + TOL_DM), 0)
            }
            Kind::Row { town } => {
                let back_min = if town { 0 } else { back_min };
                // Deeper houses only where the row width holds that far.
                let short = i64::from(style.depth_min_m - style.back_min_m) * 10;
                // (Stepping along whole degrees may lose a decimetre or two.)
                let long = depth.min(deepest + TOL_DM) - back_min;
                let (l, h, chord, _) = room(&quad, 0, long.max(short));
                let holds = (chord / 2 - l).min(h - chord / 2) * 2 + 2 * TOL_DM >= house_w;
                (0, house_w, if holds { long } else { short.min(long) }, 0)
            }
            Kind::Hall {
                front, side, back, ..
            } => {
                let max_d = depth.min(deepest) - front - back;
                let (l, h, chord, _) = room(&quad, front, front + max_d.max(0));
                let half = (chord / 2 - l).min(h - chord / 2);
                (front, (2 * half - 2 * side).min(house_w), max_d, 0)
            }
            Kind::Detached { side } => {
                let (lo, hi) = style.front_m;
                let front = (i64::from(lo) + rng.below(u64::from(hi - lo) + 1) as i64) * 10;
                let gap = i64::from(style.side_min_m) * 10;
                // Plots are cut for houses of this depth: the width of the
                // house is what the plot holds that far back, however its
                // sides run behind it.
                let house_d =
                    i64::from(style.depth_min_m - style.front_m.1 - style.back_min_m) * 10;
                let max_d = (depth.min(deepest) - front - back_min).min(house_d);
                let (l, h, chord, _) = room(&quad, front, front + max_d.max(0));
                // Half of a pair stands on the shared border, if the plot
                // reaches that far all the way back.
                // (-1 stands at the end of the front, 1 at its start.)
                let side = match side {
                    1 if l > TOL_DM => 0,
                    -1 if h < chord - TOL_DM => 0,
                    s => s,
                };
                let max_w = match side {
                    1 => h - gap,
                    -1 => chord - l - gap,
                    _ => 2 * (chord / 2 - l).min(h - chord / 2) - 2 * gap,
                };
                (front, max_w.min(house_w), max_d, side)
            }
        };
        let id = self.plots.len() as u32;
        let (lo, hi) = bounds(&quad);
        self.grid.insert(id, lo, hi);
        self.quads.push(quad);
        self.fixed
            .push(matches!(kind, Kind::Row { town: true } | Kind::Corner | Kind::Hall { .. }) || (self.estate && !matches!(kind, Kind::Row { .. })));
        self.rect.push(matches!(kind, Kind::Hall { .. }) || (self.estate && !matches!(kind, Kind::Row { .. } | Kind::Corner | Kind::Landmark)));
        let attached = matches!(kind, Kind::Row { .. } | Kind::Corner);
        let band = i64::from(p.stage_m.max(1)) * 10;
        let roll = rng.below(1000) as u32;
        let yard = if matches!(kind, Kind::Row { town: true } | Kind::Hall { .. }) {
            Yard::Paved
        } else if kind == Kind::Landmark || roll < garden {
            Yard::Garden
        } else if roll < garden + garage {
            Yard::Garage
        } else if roll < garden + garage + parking {
            Yard::Parking
        } else {
            Yard::Paved
        };
        self.plots.push(Plot {
            outline: quad.map(|q| ((q.0 - c.0) as i16, (q.1 - c.1) as i16)),
            yard,
            access: Access::None,
            x_dm: c.0 as i32,
            y_dm: c.1 as i32,
            front_deg: (back_deg + 180).rem_euclid(360) as u16,
            width_dm: chord as u32,
            depth_dm: depth as u32,
            front_dm: front as u32,
            house_max_dm: (max_w.max(0) as u32, max_d.max(0) as u32),
            house_side: side,
            attached,
            corner,
            landmark: kind == Kind::Landmark,
            left: None,
            right: None,
            open_left: false,
            open_right: false,
            central,
            segment,
            block,
            stage: (dist(c, self.inp.m) / band).min(i64::from(u16::MAX)) as u16,
            building: None,
            house: None,
            outbuilding: None,
            storeys: 0,
            ground_use: content::GroundUse::Home,
            ground_building: None,
            hall_yard: None,
            stalls: 0,
        });
        if attached && let Some(l) = prev.filter(|&l| self.plots[l as usize].attached) {
            self.plots[l as usize].right = Some(id);
            self.plots[id as usize].left = Some(l);
        }
        id
    }

    /// Place one plot from arc length `s` whose house is `house_w` wide.
    /// Returns the plot and the frontage it took: more than the house
    /// width where the sides close in on a bend.
    #[allow(clippy::too_many_arguments)]
    fn place(
        &mut self,
        rng: &mut Rng,
        ch: &Chain,
        block: Option<u32>,
        s: i64,
        house_w: i64,
        limit: i64,
        kind: Kind,
        prev: Option<u32>,
    ) -> Option<(u32, i64)> {
        let p = self.inp.p;
        let fixed = match kind {
            Kind::Landmark => Some(i64::from(p.centre.landmark_plot_m.1) * 10),
            Kind::Hall { depth, .. } => Some(depth),
            _ => None,
        };
        let s0 = self.side(ch, s, fixed)?;
        let central = self.central(s0.f);
        let style = self.style(central);
        // The house must fit as far back as it reaches.
        let house_d = i64::from(style.depth_min_m - style.back_min_m) * 10;
        let mut w = house_w;
        let row = matches!(kind, Kind::Row { .. });
        let mut found = None;
        for round in 0..4 {
            if s + w > limit {
                return None;
            }
            let s1 = self.side(ch, s + w, fixed)?;
            let chord_deg = angle_of(s1.f.0 - s0.f.0, s1.f.1 - s0.f.1);
            let u = dir(chord_deg);
            let width_at = |d: i64| {
                let (a, b) = (step(s0.f, s0.back_deg, d), step(s1.f, s1.back_deg, d));
                ((b.0 - a.0) * u.0 + (b.1 - a.1) * u.1) / 1024
            };
            let narrowest = width_at(0).min(width_at(house_d));
            // On the inside of a bend the sides close in: the plot takes
            // more frontage until the house has its width at the back.
            if narrowest >= house_w || fixed.is_some() || (!row && round == 3) {
                found = Some((s1, narrowest));
                break;
            }
            w += house_w - narrowest + 1;
            w = (w + self.module - 1) / self.module * self.module;
            // A fan of a plot on a tight bend is no place for a house;
            // the neighbours take the land.
            if !row && w > house_w * 3 / 2 {
                return None;
            }
        }
        let (mut s1, narrowest) = found?;
        // A hall's plot is a rectangle square to the chord of its front, as
        // on a real estate: no wedges, its sides parallel (Keith, 08.12.2026).
        let square = matches!(kind, Kind::Hall { .. });
        let s0 = if square {
            let chord = angle_of(s1.f.0 - s0.f.0, s1.f.1 - s0.f.1);
            let back = [chord + 90, chord - 90]
                .map(|a| a.rem_euclid(360))
                .into_iter()
                .min_by_key(|&a| angle_diff(a, s0.back_deg))
                .unwrap_or(s0.back_deg);
            s1.back_deg = back;
            Side { back_deg: back, ..s0 }
        } else {
            s0
        };
        // A town house takes no more land than it stands on.
        // So does a row house on a plot of half a shallow block.
        let least = i64::from(style.depth_min_m) * 10;
        let shallow = row && s0.depth.min(s1.depth) < least;
        let town = if self.open {
            matches!(kind, Kind::Row { town: true }) || shallow
        } else {
            shallow
        };
        let kind = if row { Kind::Row { town } } else { kind };
        // Strips are for houses wall to wall only.
        if !row && fixed.is_none() && s0.depth.min(s1.depth) < i64::from(self.least_depth()) {
            return None;
        }
        // Rows start with the least depth and grow later, so that the row
        // of the street behind finds its room too.
        let cap = if town {
            house_d + 10
        } else if row && self.open {
            least
        } else {
            i64::MAX
        };
        let s0 = Side {
            depth: s0.depth.min(cap),
            ..s0
        };
        s1.depth = s1.depth.min(cap);
        // The hall's plot reaches on to the middle of the block (twice the
        // hall's depth at most), so that no wedge of land stays behind it.
        let reach = match kind {
            Kind::Hall { depth, .. } if !self.open => {
                let (a, b) = (self.depth(ch, s0.f, s0.back_deg, None), self.depth(ch, s1.f, s1.back_deg, None));
                a.zip(b).map(|(a, b)| a.min(b).min(depth * 2) / self.module * self.module).filter(|&r| r > depth)
            }
            _ => None,
        };
        let mut quad;
        let (mut d0, mut d1);
        loop {
            (d0, d1) = match fixed {
                Some(d) if s0.depth.min(s1.depth) >= d => {
                    let r = reach.unwrap_or(d);
                    (r, r)
                }
                Some(_) => return None,
                // One side much deeper than the other makes a spike.
                // Depths in whole modules of the building grid.
                None if self.open => {
                    let cap = s0.depth.min(s1.depth) * 3 / 2;
                    let m = self.module;
                    (s0.depth.min(cap) / m * m, s1.depth.min(cap) / m * m)
                }
                // A rectangle: both sides alike.
                None if square => {
                    let d = s0.depth.min(s1.depth);
                    (d, d)
                }
                // In a block every side reaches its middle, but one side
                // twice as deep as the other makes a spike there too.
                None => {
                    let cap = s0.depth.min(s1.depth) * 2;
                    (s0.depth.min(cap), s1.depth.min(cap))
                }
            };
            quad = [
                s0.f,
                s1.f,
                step(s1.f, s1.back_deg, d1),
                step(s0.f, s0.back_deg, d0),
            ];
            // On the inside of a bend the sides close in: the plot ends
            // before it becomes a spike, the far side takes the rest.
            if fixed.is_none() && !self.open {
                let least = i64::from(style.depth_min_m) * 10;
                while self.tapered(&quad) && d0.max(d1) > least {
                    (d0, d1) = (
                        (d0 * 9 / 10).max(least.min(d0)),
                        (d1 * 9 / 10).max(least.min(d1)),
                    );
                    quad[2] = step(s1.f, s1.back_deg, d1);
                    quad[3] = step(s0.f, s0.back_deg, d0);
                }
            }
            if !row {
                break;
            }
            // A row house stands in the middle of the front: widen the
            // plot until it fits between sides that close in askew.
            let (l, h, chord, _) = room(&quad, 0, house_d);
            if (chord / 2 - l).min(h - chord / 2) * 2 + 2 * TOL_DM >= house_w {
                break;
            }
            w += self.module;
            if w > 3 * house_w || s + w > limit {
                return None;
            }
            s1 = self.side(ch, s + w, fixed)?;
            s1.depth = s1.depth.min(cap);
        }
        // Sides that cross before the back make no plot.
        let sound = |q: &[P; 4]| dist2(q[2], q[3]) >= 30 * 30 && convex(q);
        if let (Some(d), Some(_)) = (fixed, reach)
            && (!sound(&quad) || !self.fits(&quad))
        {
            // Not so far back, then: the hall's own depth.
            (d0, d1) = (d, d);
            quad[2] = step(s1.f, s1.back_deg, d1);
            quad[3] = step(s0.f, s0.back_deg, d0);
        }
        if !sound(&quad) || !self.fits(&quad) {
            // Where the plots of another street are in the way, a plot of
            // the least depth may still fit; it grows later if it can.
            let least = i64::from(style.depth_min_m) * 10;
            if fixed.is_some() || d0.max(d1) <= least {
                return None;
            }
            (d0, d1) = (d0.min(least), d1.min(least));
            quad[2] = step(s1.f, s1.back_deg, d1);
            quad[3] = step(s0.f, s0.back_deg, d0);
            if !sound(&quad) || !self.fits(&quad) {
                return None;
            }
        }
        let (_, im) = along(&ch.pts, s + w / 2);
        let segment = ch.segs[im.min(ch.segs.len() - 1)];
        let house_w = if row { house_w } else { narrowest.min(w) };
        let id = self.push(
            rng,
            quad,
            block,
            segment,
            // The rectangle for the house in whole modules of the
            // building grid; the outline runs on to the middle.
            if let Kind::Hall { depth, .. } = kind {
                depth
            } else if fixed.is_some() {
                d0.min(d1)
            } else {
                d0.min(d1) / self.module * self.module
            },
            house_w,
            kind,
            false,
            prev,
        );
        Some((id, w))
    }

    /// Corner plot where the block turns from one street into the next:
    /// `take` of the frontage of both. `from` is where the frontage of the
    /// street that arrives ends for the corner, with its direction into
    /// the block; the last plot of that street ends on the same line.
    fn place_corner(
        &mut self,
        rng: &mut Rng,
        ch: &Chain,
        block: Option<u32>,
        s: i64,
        take: i64,
        from: (P, i64),
    ) -> Option<u32> {
        let (f0, _) = self.edge(ch, s);
        let (f1, back1) = self.edge(ch, s + take);
        let (p3, back3) = from;
        // Square into the block from both ends: the lines meet inside.
        let (na, nb) = (dir(back3), dir(back1));
        let den = na.0 * nb.1 - na.1 * nb.0;
        if den == 0 {
            return None;
        }
        let d = (f1.0 - p3.0, f1.1 - p3.1);
        let num = d.0 * nb.1 - d.1 * nb.0;
        let inner = (p3.0 + na.0 * num / den, p3.1 + na.1 * num / den);
        let quad = [f0, f1, inner, p3];
        let far = 3 * take;
        if dist2(inner, f1) > far * far
            || dist2(inner, p3) > far * far
            || !convex(&quad)
            || !self.fits(&quad)
        {
            return None;
        }
        let (_, im) = along(&ch.pts, s + take / 2);
        let segment = ch.segs[im.min(ch.segs.len() - 1)];
        let depth = dist(f0, p3).min(dist(f1, inner));
        Some(self.push(
            rng,
            quad,
            block,
            segment,
            depth,
            take,
            Kind::Corner,
            true,
            None,
        ))
    }

    /// Move one side of a plot along the frontage to arc length `to`, so
    /// that no strip too narrow for a plot of its own stays empty: the
    /// side at the end of its front, or the one at the start.
    fn extend(&mut self, id: u32, ch: &Chain, to: i64, end: bool) -> bool {
        // A hall's plot keeps its rectangle; the rest stays open land.
        if self.estate && self.fixed[id as usize] {
            return false;
        }
        let (f, back_deg) = self.edge(ch, to);
        let q = self.quads[id as usize];
        let old = if end {
            dist(q[1], q[2])
        } else {
            dist(q[0], q[3])
        };
        // As deep as the block allows there, else a shallower strip.
        let mut d = self
            .depth(ch, f, back_deg, None)
            .map_or(old, |d| d.min(old * 3 / 2));
        while d >= 60 {
            let back = step(f, back_deg, d);
            let quad = if end {
                [q[0], f, back, q[3]]
            } else {
                [f, q[1], q[2], back]
            };
            // The house stays where it is: the plot only gains land.
            let keeps = if end { [q[1], q[2]] } else { [q[0], q[3]] }
                .iter()
                .all(|&c| holds(&quad, c));
            if keeps && convex(&quad) && self.fits_as(id, &quad) {
                self.reshape(id, quad);
                return true;
            }
            d /= 2;
        }
        false
    }

    /// Whether a plot holds the point.
    fn owned(&mut self, q: P) -> bool {
        self.grid.query(q, q, &mut self.near);
        self.near.iter().any(|&i| holds(&self.quads[i as usize], q))
    }

    /// Whether the plot may take the outline `quad` instead of its own.
    fn fits_as(&mut self, id: u32, quad: &[P; 4]) -> bool {
        self.skip = Some(id);
        let ok = self.fits(quad);
        self.skip = None;
        ok
    }

    /// Give a plot a new outline. The house keeps its place: the middle
    /// and the depth of the plot stay as they were cut.
    fn reshape(&mut self, id: u32, quad: [P; 4]) {
        let before = bounds(&self.quads[id as usize]);
        self.quads[id as usize] = quad;
        let (lo, hi) = bounds(&quad);
        // The plot only grows: its old cells still hold it.
        if !self.grid.same_cells(before, (lo, hi)) {
            self.grid.insert(id, lo, hi);
        }
        let plot = &mut self.plots[id as usize];
        let c = (i64::from(plot.x_dm), i64::from(plot.y_dm));
        plot.outline = quad.map(|q| ((q.0 - c.0) as i16, (q.1 - c.1) as i16));
    }

    /// Let the plots that were cut short grow backwards into what is left
    /// of their blocks, a step each in turn, until they meet the plots
    /// behind them: no land stays without an owner.
    fn grow(&mut self) {
        const STEP_DM: i64 = 30;
        // A plot stays inside its block: where nothing stands in the way
        // (a block open to the country) it would grow without end.
        let outlines: Vec<Vec<P>> = self
            .inp
            .blocks
            .iter()
            .map(|b| {
                b.outline
                    .iter()
                    .map(|q| (i64::from(q.0), i64::from(q.1)))
                    .collect()
            })
            .collect();
        let mut active: Vec<u32> = (0..self.plots.len() as u32)
            .filter(|&i| (!self.fixed[i as usize] || self.rect[i as usize]) && self.plots[i as usize].block.is_some())
            .collect();
        while !active.is_empty() {
            let mut next = Vec::with_capacity(active.len());
            for &id in &active {
                let q = self.quads[id as usize];
                // A step further back along the side.
                let longer = |f: P, b: P| {
                    let len = dist(f, b).max(1);
                    Some((
                        b.0 + (b.0 - f.0) * STEP_DM / len,
                        b.1 + (b.1 - f.1) * STEP_DM / len,
                    ))
                };
                // Both back corners if they can, else the one that can:
                // a back that lies askew to the street behind fills up.
                let (b1, b0) = (longer(q[1], q[2]), longer(q[0], q[3]));
                let tries = [(b1, b0), (b1, Some(q[3])), (Some(q[2]), b0)];
                for (i, (b1, b0)) in tries.into_iter().enumerate() {
                    let (Some(b1), Some(b0)) = (b1, b0) else {
                        continue;
                    };
                    if i > 0 && self.rect[id as usize] {
                        break;
                    }
                    let quad = [q[0], q[1], b1, b0];
                    // One side may not run away from the other.
                    let (d1, d0) = (dist(q[1], b1), dist(q[0], b0));
                    let outline = &outlines[self.plots[id as usize].block.unwrap() as usize];
                    if (i > 0 && d1.max(d0) > 2 * d1.min(d0))
                        || dist2(b0, b1) < 30 * 30
                        || self.tapered(&quad)
                        || !inside(outline, b0)
                        || !inside(outline, b1)
                        || !convex(&quad)
                        || !self.fits_as(id, &quad)
                    {
                        continue;
                    }
                    self.reshape(id, quad);
                    next.push(id);
                    break;
                }
            }
            active = next;
        }
    }

    /// Fill the arc length range `a..b` of a chain with plots. `start` is
    /// the corner plot the stretch begins at, `end` the one it runs up to.
    #[allow(clippy::too_many_arguments)]
    fn fill(
        &mut self,
        rng: &mut Rng,
        ch: &Chain,
        block: Option<u32>,
        a: i64,
        b: i64,
        start: Option<u32>,
        end: Option<u32>,
    ) {
        // Building grid: plot sides stand at whole modules along the front.
        let m = self.module;
        let mut s = (a + m - 1) / m * m;
        let mut prev = start;
        // The last plot with nothing but its own land up to `s`.
        let mut last: Option<u32> = None;
        // Where frontage without a plot began.
        let mut gap: Option<i64> = None;
        let mut misses = 0u32;
        let mut pair_next = false;
        // Widths of a row ahead, so that it ends without a rest.
        let mut row: Vec<i64> = Vec::new();
        while s < b {
            let from = s;
            let (at, _) = along(&ch.pts, s);
            let central = self.central(at);
            let style = self.style(central);
            let left = b - s;
            let narrow = self.widths[usize::from(central)][0];
            if left < narrow {
                break;
            }
            // Land that the plots of another street hold already, as
            // behind a corner, needs no second look.
            let (f, back_deg) = self.edge(ch, s + narrow / 2);
            if self.owned(step(f, back_deg, 50)) {
                if pair_next {
                    self.unpair(prev);
                    pair_next = false;
                }
                (prev, last) = (None, None);
                row.clear();
                s += 20;
                continue;
            }
            if self.estate
                && let Some((id, took)) = self.place_hall(rng, ch, block, s, b, prev)
            {
                prev = Some(id);
                last = prev;
                misses = 0;
                if let Some(g) = gap.take() {
                    self.extend(id, ch, g, false);
                }
                s += took;
                continue;
            }
            let widths = &self.widths[usize::from(central)];
            if style.attached {
                if row.is_empty() {
                    // Widths at random, then widened step by step until
                    // less than one step is left over.
                    let mut rest = left;
                    while rest >= narrow {
                        let picks = if central { &self.row_picks } else { widths };
                        let fitting: Vec<i64> =
                            picks.iter().copied().filter(|&w| w <= rest).collect();
                        let w = fitting[rng.below(fitting.len() as u64) as usize];
                        row.push(w);
                        rest -= w;
                    }
                    'widen: loop {
                        for w in row.iter_mut() {
                            if let Some(&next) = widths.iter().find(|&&n| n > *w && n - *w <= rest)
                            {
                                rest -= next - *w;
                                *w = next;
                                continue 'widen;
                            }
                        }
                        break;
                    }
                    row.reverse();
                }
                let w = row.pop().unwrap_or(narrow);
                let town = rng.below(1000) < u64::from(style.townhouse_permille);
                match self.place(rng, ch, block, s, w, b, Kind::Row { town }, prev) {
                    Some((id, took)) => {
                        prev = Some(id);
                        last = prev;
                        misses = 0;
                        if let Some(g) = gap.take() {
                            self.extend(id, ch, g, false);
                        }
                        s += took;
                        // A plot that took more on a bend upsets the plan.
                        if took != w {
                            row.clear();
                        }
                    }
                    None => {
                        prev = None;
                        // A short step, so that the row goes on as soon
                        // as there is room; longer where nothing fits.
                        s = (s + (20 << misses.min(3))).min(b);
                        misses += 1;
                        last = last.filter(|&l| self.extend(l, ch, s, true));
                        gap = gap.or(last.is_none().then_some(from));
                        row.clear();
                    }
                }
                continue;
            }
            row.clear();
            let estate = self.estate;
            // As wide as one of the buildings that look for a plot.
            let wanted = if estate && !self.inp.estate_fronts_m.is_empty() {
                self.inp.estate_fronts_m
            } else if self.inp.fronts_m.is_empty() {
                &style.widths_m[..]
            } else {
                self.inp.fronts_m
            };
            let mut w = i64::from(wanted[rng.below(wanted.len() as u64) as usize]) * 10;
            if w > left {
                w = widths
                    .iter()
                    .copied()
                    .filter(|&w| w <= left)
                    .max()
                    .unwrap_or(narrow);
            }
            if rng.below(1000) < u64::from(style.wide_permille) {
                let wide = w * (130 + rng.below(71) as i64) / 100 / m * m;
                if left - wide >= narrow {
                    w = wide;
                }
            }
            // The last garden plot of a stretch takes what is left.
            if left - w < narrow {
                w = (left / m * m).max(w.min(left));
            }
            let side = if pair_next {
                1
            } else if !estate
                && rng.below(1000) < u64::from(style.pair_permille)
                && left - w >= narrow
            {
                -1
            } else {
                0
            };
            let second = pair_next;
            pair_next = side == -1;
            match self.place(rng, ch, block, s, w, b, Kind::Detached { side }, prev) {
                Some((id, took)) => {
                    prev = Some(id);
                    last = prev;
                    misses = 0;
                    if let Some(g) = gap.take() {
                        self.extend(id, ch, g, false);
                    }
                    s += took;
                }
                None => {
                    pair_next = false;
                    if second {
                        self.unpair(prev);
                    }
                    prev = None;
                    // Step on faster where nothing fits for long.
                    s = (s + (20 << misses.min(3))).min(b);
                    misses += 1;
                    // No room for a house: the garden before takes it.
                    last = last.filter(|&l| self.extend(l, ch, s, true));
                    gap = gap.or(last.is_none().then_some(from));
                }
            }
        }
        if pair_next {
            self.unpair(prev);
        }
        // What is left is too narrow for a plot: the last one takes it.
        if s < b {
            last = last.filter(|&l| self.extend(l, ch, b, true));
        }
        // A row that reaches the corner plot stands wall to wall with it.
        if let (Some(last), Some(e)) = (prev.filter(|_| prev == last), end)
            && self.plots[last as usize].attached
        {
            self.plots[last as usize].right = Some(e);
            self.plots[e as usize].left = Some(last);
        }
    }

    /// The plot of the largest hall still without one that fits at `s`:
    /// at its depth if the block has it, else shallower down to its least.
    fn place_hall(
        &mut self,
        rng: &mut Rng,
        ch: &Chain,
        block: Option<u32>,
        s: i64,
        limit: i64,
        prev: Option<u32>,
    ) -> Option<(u32, i64)> {
        let m = self.module;
        let mut tried: Option<super::HallPlot> = None;
        for i in 0..self.inp.hall_plots.len() {
            let h = self.inp.hall_plots[i];
            // (A size that did not fit here fits no better a second time.)
            if self.halls_cut[i] || tried == Some(h) {
                continue;
            }
            tried = Some(h);
            let w = i64::from(h.width_m) * 10 / m * m;
            let (deep, least) = (i64::from(h.depth_m) * 10, i64::from(h.depth_min_m) * 10);
            for depth in [deep, (deep + least) / 2, least] {
                let kind = Kind::Hall {
                    depth: depth / m * m,
                    front: i64::from(h.front_m) * 10,
                    side: i64::from(h.side_m) * 10,
                    back: i64::from(h.back_m) * 10,
                };
                if let Some(found) = self.place(rng, ch, block, s, w, limit, kind, prev) {
                    self.halls_cut[i] = true;
                    return Some(found);
                }
            }
        }
        None
    }

    /// A lone half of a pair stands in the middle of its plot.
    fn unpair(&mut self, plot: Option<u32>) {
        let Some(l) = plot.filter(|&l| self.plots[l as usize].house_side == -1) else {
            return;
        };
        let gap = self.style(self.plots[l as usize].central).side_min_m * 10;
        let p = &mut self.plots[l as usize];
        p.house_side = 0;
        p.house_max_dm.0 = p.house_max_dm.0.saturating_sub(gap);
    }
}

/// The corners of the box around a plot.
/// Square of the distance from a point to a stretch of road.
fn segment_dist2(q: P, a: P, b: P) -> i64 {
    let (v, w) = ((b.0 - a.0, b.1 - a.1), (q.0 - a.0, q.1 - a.1));
    let len2 = v.0 * v.0 + v.1 * v.1;
    let t = (w.0 * v.0 + w.1 * v.1).clamp(0, len2);
    if len2 == 0 {
        return dist2(q, a);
    }
    let foot = (a.0 + v.0 * t / len2, a.1 + v.1 * t / len2);
    dist2(q, foot)
}

fn bounds(quad: &[P; 4]) -> (P, P) {
    (
        (
            quad.iter().map(|q| q.0).min().unwrap_or(0),
            quad.iter().map(|q| q.1).min().unwrap_or(0),
        ),
        (
            quad.iter().map(|q| q.0).max().unwrap_or(0),
            quad.iter().map(|q| q.1).max().unwrap_or(0),
        ),
    )
}

/// The point lies in the plot or within the tolerance of its edge.
fn holds(quad: &[P; 4], q: P) -> bool {
    (0..4).all(|i| {
        let (a, b) = (quad[i], quad[(i + 1) % 4]);
        cross(a, b, q) >= -TOL_DM * dist(a, b)
    })
}

/// Four corners counter-clockwise without a dent or a fold.
fn convex(quad: &[P; 4]) -> bool {
    (0..4).all(|i| cross(quad[i], quad[(i + 1) % 4], quad[(i + 2) % 4]) > 0)
}

/// Room for a house on a plot, measured on its front edge: the stretch
/// (from, to) along the front that lies inside the plot everywhere between
/// the depths `v0` and `v1`, the length of the front and the depth at which
/// the nearer back corner lies.
fn room(quad: &[P; 4], v0: i64, v1: i64) -> (i64, i64, i64, i64) {
    let (f0, f1) = (quad[0], quad[1]);
    let chord = dist(f0, f1).max(1);
    let (ux, uy) = (f1.0 - f0.0, f1.1 - f0.1);
    // Along the front and square to it, into the plot.
    let local = |q: P| {
        let (dx, dy) = (q.0 - f0.0, q.1 - f0.1);
        (
            (dx * ux + dy * uy) / chord,
            (dx * uy - dy * ux).abs() / chord,
        )
    };
    let (b1, b0) = (local(quad[2]), local(quad[3]));
    let left = |v: i64| b0.0 * v / b0.1.max(1);
    let right = |v: i64| chord + (b1.0 - chord) * v / b1.1.max(1);
    (
        left(v0).max(left(v1)),
        right(v0).min(right(v1)),
        chord,
        b0.1.min(b1.1),
    )
}

/// How far the frontage of two streets meeting at a corner stays back from
/// the junction: (on the street arriving, on the street leaving), then how
/// far the corner is from square (the cosine of its angle, per mille) if
/// the block turns a corner there fit for a corner plot.
fn corner(a: P, b: P, ha: i64, hb: i64) -> (i64, i64, Option<i64>) {
    let cr = a.0 * b.1 - a.1 * b.0;
    let dot = a.0 * b.0 + a.1 * b.1;
    let norm = (a.0 * a.0 + a.1 * a.1).isqrt() * (b.0 * b.0 + b.1 * b.1).isqrt();
    if cr <= 0 || (dot > 0 && cr * 1000 < STRAIGHT_PERMILLE * dot) || norm == 0 {
        return (0, 0, None);
    }
    let on_a = ((hb * norm - ha * dot) / cr).clamp(0, 400);
    let on_b = ((ha * norm - hb * dot) / cr).clamp(0, 400);
    // Between 30 and 150 degrees.
    let cos = dot.abs() * 1000 / norm;
    (on_a, on_b, (cos <= CORNER_COS_PERMILLE).then_some(cos))
}

/// One frontage of a block with what its ends are like.
struct Stretch {
    ch: Chain,
    /// Arc length range clear of the streets at both ends.
    a: i64,
    b: i64,
    /// Cosine per mille of the corner the stretch starts at, if it is one.
    corner: Option<i64>,
}

pub fn cut(inp: &Input<'_>, map: &mut SiteMap<'_, '_>, rng: &mut Rng) -> Vec<Plot> {
    let half = inp.radius * 3 / 2 + 1000;
    let mut pl = Placer {
        inp,
        map,
        plots: Vec::new(),
        estate: false,
        open: true,
        halls_cut: vec![false; inp.hall_plots.len()],
        quads: Vec::new(),
        grid: Grid::new(inp.m.0, inp.m.1, half, 300),
        roads: Vec::new(),
        road_grid: Grid::new(inp.m.0, inp.m.1, half, 300),
        near: Vec::new(),
        fixed: Vec::new(),
        rect: Vec::new(),
        skip: None,
        module: i64::from(inp.module_m.max(1)) * 10,
        row_picks: if inp.row_fronts_m.is_empty() {
            &inp.p.centre.plots.widths_m[..]
        } else {
            inp.row_fronts_m
        }
        .iter()
        .map(|&w| i64::from(w) * 10)
        .collect(),
        widths: [
            if inp.fronts_m.is_empty() {
                &inp.p.plots.widths_m[..]
            } else {
                inp.fronts_m
            },
            &inp.p.centre.plots.widths_m[..],
        ]
        .map(|widths| {
            let mut w: Vec<i64> = widths.iter().map(|&w| i64::from(w) * 10).collect();
            w.sort_unstable();
            w.dedup();
            w
        }),
    };
    let g = inp.graph;
    for e in &g.edges {
        let hw = i64::from(CityStreets::width_dm(inp.p, e.class)) / 2;
        for w in e.shape.windows(2) {
            pl.road_grid.insert(pl.roads.len() as u32, w[0], w[1]);
            pl.roads.push((w[0], w[1], hw));
        }
    }
    let half_of =
        |h: (u32, bool)| i64::from(CityStreets::width_dm(inp.p, g.edges[h.0 as usize].class)) / 2;

    // Blocks from the centre outwards, the edge of the town last.
    let mut order: Vec<(i64, usize)> = inp
        .faces
        .iter()
        .enumerate()
        .map(|(fi, f)| {
            let key = match inp.block_of_face[fi] {
                None => i64::MAX,
                Some(_) => dist2(g.shape(f.edges[0])[0], inp.m),
            };
            (key, fi)
        })
        .collect();
    order.sort();
    let mut landmarks_left = inp.landmarks;
    // The sides of the market come first, so that houses face the square
    // and not the streets that lead away from it.
    for (market_round, &(_, fi)) in [true, false]
        .into_iter()
        .flat_map(|round| order.iter().map(move |o| (round, o)))
    {
        let f = &inp.faces[fi];
        let block = inp.block_of_face[fi];
        if block.is_some_and(|b| inp.blocks[b as usize].kind != BlockKind::Housing)
            || (market_round && !f.edges.iter().any(|h| g.edges[h.0 as usize].market))
        {
            continue;
        }
        pl.open = block.is_none();
        pl.estate = block.is_some_and(|b| inp.blocks[b as usize].zone >= content::Zone::Trade);
        let n = f.edges.len();
        let shapes: Vec<Vec<P>> = f.edges.iter().map(|&h| g.shape(h)).collect();
        let dir_in = |i: usize| {
            let s = &shapes[i];
            (s[1].0 - s[0].0, s[1].1 - s[0].1)
        };
        let dir_out = |i: usize| {
            let s = &shapes[i];
            let k = s.len();
            (s[k - 1].0 - s[k - 2].0, s[k - 1].1 - s[k - 2].1)
        };
        let class = |i: usize| g.edges[f.edges[i].0 as usize].class;
        // Joint before edge i: does the frontage break there?
        let breaks = |i: usize| {
            let prev = (i + n - 1) % n;
            let (a, b) = (dir_out(prev), dir_in(i));
            let cr = a.0 * b.1 - a.1 * b.0;
            let dot = a.0 * b.0 + a.1 * b.1;
            class(prev) != class(i) || dot <= 0 || cr.abs() * 1000 >= STRAIGHT_PERMILLE * dot
        };
        let first = (0..n).find(|&i| breaks(i)).unwrap_or(0);
        let mut stretches: Vec<Stretch> = Vec::new();
        let mut i = 0;
        while i < n {
            // Edges first+i ..= first+j form one chain.
            let mut j = i;
            while j + 1 < n && !breaks((first + j + 1) % n) {
                j += 1;
            }
            let ids: Vec<usize> = (i..=j).map(|k| (first + k) % n).collect();
            i = j + 1;
            let mut ch = Chain {
                pts: Vec::new(),
                total: 0,
                segs: Vec::new(),
                half: half_of(f.edges[ids[0]]),
                market: None,
            };
            for &k in &ids {
                let (e, rev) = f.edges[k];
                let s = &shapes[k];
                let from = length(&ch.pts);
                let skip = usize::from(!ch.pts.is_empty());
                ch.pts.extend_from_slice(&s[skip..]);
                let count = s.len() as u32 - 1;
                for q in 0..count {
                    ch.segs
                        .push(inp.first_seg[e as usize] + if rev { count - 1 - q } else { q });
                }
                if g.edges[e as usize].market {
                    let to = length(&ch.pts);
                    ch.market = Some(ch.market.map_or((from, to), |(a, _)| (a, to)));
                }
            }
            ch.total = length(&ch.pts);
            let (k0, k1) = (ids[0], ids[ids.len() - 1]);
            let (before, after) = ((k0 + n - 1) % n, (k1 + 1) % n);
            let (_, set_start, corner_start) = corner(
                dir_out(before),
                dir_in(k0),
                half_of(f.edges[before]),
                ch.half,
            );
            let (set_end, _, _) =
                corner(dir_out(k1), dir_in(after), ch.half, half_of(f.edges[after]));
            stretches.push(Stretch {
                a: set_start,
                b: ch.total - set_end,
                corner: corner_start,
                ch,
            });
        }
        if market_round {
            // A town hall or church in the middle of a side of the market,
            // rows on both sides of it.
            let lw = i64::from(inp.p.centre.landmark_plot_m.0) * 10;
            for st in &stretches {
                let Some((ma, mb)) = st.ch.market else {
                    continue;
                };
                let (ch, a, b) = (&st.ch, ma.max(st.a), mb.min(st.b));
                let s = (a + b - lw) / 2;
                if landmarks_left > 0
                    && b - a >= lw
                    && pl
                        .place(rng, ch, block, s, lw, b, Kind::Landmark, None)
                        .is_some()
                {
                    landmarks_left -= 1;
                    pl.fill(rng, ch, block, a, s, None, None);
                    pl.fill(rng, ch, block, s + lw, b, None, None);
                } else if b > a {
                    pl.fill(rng, ch, block, a, b, None, None);
                }
            }
            continue;
        }
        // Corner plots first: each takes the end of the frontage before
        // the corner and the start of the one after it.
        let m = stretches.len();
        let mut corners: Vec<Option<(u32, i64)>> = vec![None; m];
        for c in 0..m {
            let before = (c + m - 1) % m;
            let (here, there) = (&stretches[c], &stretches[before]);
            let style = pl.style(pl.central(here.ch.pts[0]));
            let Some(cos) = here.corner.filter(|_| before != c && style.attached) else {
                continue;
            };
            if style.corner_m == 0 {
                continue;
            }
            // More of both streets the further the corner is from square,
            // so that the corner house still fits.
            let take = i64::from(style.corner_m + style.back_min_m) * (10_000 + 6 * cos) / 1000;
            if here.a + take > here.b || there.b - take < there.a {
                continue;
            }
            let from = pl.edge(&there.ch, there.b - take);
            if let Some(id) = pl.place_corner(rng, &here.ch, block, here.a, take, from) {
                corners[c] = Some((id, take));
            }
        }
        for c in 0..m {
            let st = &stretches[c];
            let ch = &st.ch;
            let start = corners[c];
            let end = corners[(c + 1) % m].filter(|_| m > 1);
            let a = st.a + start.map_or(0, |(_, take)| take);
            let b = st.b - end.map_or(0, |(_, take)| take);
            if b <= a {
                continue;
            }
            let (start, end) = (start.map(|(id, _)| id), end.map(|(id, _)| id));
            pl.fill(rng, ch, block, a, b, start, end);
        }
    }
    pl.grow();
    pl.plots
}
