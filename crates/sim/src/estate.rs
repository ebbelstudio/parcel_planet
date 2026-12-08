//! Land a firm buys with the lot tool (`docs/konzepte/grundstueckskauf.md`).
//!
//! A lot lies on the chart of a city. It has its own raster (`LotFrame`):
//! an origin and the heading of its length axis. Its rectangles are whole
//! metres in that frame and join edge to edge, so a firm can draw its own
//! shapes. Land in the water, on streets, on town plots or on another lot
//! cannot be bought. All values come from `balance/land.ron`.

use crate::game::Game;
use crate::town::geom::{self, P};
use crate::trig::{angle_of, dir};
use content::{LandBalance, SiteRule};
use protocol::{Account, Cents, CityId, CountryId, FirmId, LotFrame, LotId, LotRect, Tick};
use serde::{Deserialize, Serialize};

/// A bought lot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    pub id: LotId,
    pub owner: FirmId,
    pub city: CityId,
    pub country: CountryId,
    pub frame: LotFrame,
    pub rects: Vec<LotRect>,
    pub area_m2: u32,
    /// Price paid; land keeps this value in the balance sheet.
    pub price: Cents,
    pub bought: Tick,
}

/// Why a piece of a lot cannot be bought.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Problem {
    /// Rectangles too small, too large, overlapping, apart or off the raster.
    Shape,
    /// Beyond the fine ground of the city's chart.
    Outside,
    Water,
    Street,
    /// A plot, block, park or square of the town.
    Plot,
    /// Another lot, own or foreign.
    Lot,
    /// Wilderness, a country not in this game, or more than one country.
    Country,
    /// Abroad without a postal licence there.
    License,
}

/// A problem at a point (decimetres on the chart).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Spot {
    pub problem: Problem,
    pub at: P,
}

/// Fit of the lot for one kind of facility.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SiteFit {
    pub site: String,
    pub name_key: String,
    /// What is missing: size, slope, shore, road. Empty when it fits.
    pub missing: Vec<&'static str>,
}

/// Everything the buy dialog shows about a lot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Survey {
    pub area_m2: u32,
    pub country: Option<CountryId>,
    /// Ground price: this is what the lot costs.
    pub ground_cents: i64,
    /// Estimated cost of levelling, paid later when building.
    pub levelling_cents: i64,
    /// Highest minus lowest ground in the lot.
    pub rise_dm: i32,
    /// Distance from the lot to the nearest built street, if any is near.
    pub road_m: Option<u32>,
    /// Length of the lot's edge that borders the open sea.
    pub shore_m: u32,
    /// Problems in order; at most `MAX_SPOTS` with points.
    pub spots: Vec<Spot>,
    pub problem_count: u32,
    pub sites: Vec<SiteFit>,
}

impl Survey {
    pub fn ok(&self) -> bool {
        self.problem_count == 0
    }

    /// The first problem by kind, the reason a purchase is rejected.
    pub fn first_problem(&self) -> Option<Problem> {
        self.spots.iter().map(|s| s.problem).min()
    }
}

const MAX_SPOTS: usize = 64;
/// Most ground samples one survey takes; larger lots are sampled coarser.
const MAX_SAMPLES: i64 = 60_000;
/// Spacing of the country checks.
const COUNTRY_STEP_M: i64 = 32;
/// Rounding slack where a lot meets a street edge.
const TOUCH_DM: i64 = 5;
/// How far roads are searched for snapping and access.
const ROAD_SEARCH_M: i64 = 400;

/// Unit axes of a frame, scale 1024: u (length) and v (90° clockwise).
fn axes(deg: i64) -> (P, P) {
    (dir(deg), dir(deg + 90))
}

/// Chart point (dm) of frame coordinates in decimetres.
fn to_chart(f: &LotFrame, u_dm: i64, v_dm: i64) -> P {
    let (a, b) = axes(i64::from(f.deg));
    (
        i64::from(f.x_dm) + (a.0 * u_dm + b.0 * v_dm) / 1024,
        i64::from(f.y_dm) + (a.1 * u_dm + b.1 * v_dm) / 1024,
    )
}

/// Frame coordinates (dm) of a chart point (dm).
fn to_frame(f: &LotFrame, p: P) -> P {
    let (a, b) = axes(i64::from(f.deg));
    let (dx, dy) = (p.0 - i64::from(f.x_dm), p.1 - i64::from(f.y_dm));
    ((dx * a.0 + dy * a.1) / 1024, (dx * b.0 + dy * b.1) / 1024)
}

/// The point of a rectangle nearest to a chart point, so a problem is
/// marked on the lot itself and not where its cause lies.
fn clamp_into(f: &LotFrame, r: &LotRect, p: P) -> P {
    let (u, v) = to_frame(f, p);
    let (u0, v0) = (i64::from(r.u_m) * 10, i64::from(r.v_m) * 10);
    let (u1, v1) = (u0 + i64::from(r.len_m) * 10, v0 + i64::from(r.wid_m) * 10);
    to_chart(f, u.clamp(u0, u1), v.clamp(v0, v1))
}

/// Corners of a rectangle on the chart, in decimetres.
pub fn corners(f: &LotFrame, r: &LotRect) -> [P; 4] {
    let (u0, v0) = (i64::from(r.u_m) * 10, i64::from(r.v_m) * 10);
    let (u1, v1) = (u0 + i64::from(r.len_m) * 10, v0 + i64::from(r.wid_m) * 10);
    [
        to_chart(f, u0, v0),
        to_chart(f, u1, v0),
        to_chart(f, u1, v1),
        to_chart(f, u0, v1),
    ]
}

pub fn area_m2(rects: &[LotRect]) -> u64 {
    rects
        .iter()
        .map(|r| u64::from(r.len_m) * u64::from(r.wid_m))
        .sum()
}

/// Shared edge length of two rectangles in metres (0 if they only meet at
/// a corner or not at all).
fn shared_edge_m(a: &LotRect, b: &LotRect) -> i64 {
    let span = |a0: i32, a1: u32, b0: i32, b1: u32| {
        let lo = a0.max(b0);
        let hi = (a0 + a1 as i32).min(b0 + b1 as i32);
        i64::from(hi - lo)
    };
    let (au1, av1) = (a.u_m + a.len_m as i32, a.v_m + a.wid_m as i32);
    let (bu1, bv1) = (b.u_m + b.len_m as i32, b.v_m + b.wid_m as i32);
    if au1 == b.u_m || bu1 == a.u_m {
        span(a.v_m, a.wid_m, b.v_m, b.wid_m).max(0)
    } else if av1 == b.v_m || bv1 == a.v_m {
        span(a.u_m, a.len_m, b.u_m, b.len_m).max(0)
    } else {
        0
    }
}

fn overlaps(a: &LotRect, b: &LotRect) -> bool {
    a.u_m < b.u_m + b.len_m as i32
        && b.u_m < a.u_m + a.len_m as i32
        && a.v_m < b.v_m + b.wid_m as i32
        && b.v_m < a.v_m + a.wid_m as i32
}

/// The rectangles form one valid shape: sizes, raster, no overlap, joined.
pub fn shape_ok(b: &LandBalance, frame: &LotFrame, rects: &[LotRect]) -> bool {
    let fine = b.fine_m as i32;
    if rects.is_empty() || rects.len() > b.max_rects as usize || frame.deg >= 360 {
        return false;
    }
    for r in rects {
        let sides = [r.len_m, r.wid_m];
        if sides.iter().any(|&s| s < b.min_side_m || s > b.max_side_m)
            || [r.u_m, r.v_m, r.len_m as i32, r.wid_m as i32]
                .iter()
                .any(|v| v.rem_euclid(fine) != 0)
        {
            return false;
        }
    }
    for i in 0..rects.len() {
        for j in i + 1..rects.len() {
            if overlaps(&rects[i], &rects[j]) {
                return false;
            }
        }
    }
    // Joined: every rectangle reachable over shared edges from the first.
    let mut seen = vec![false; rects.len()];
    let mut stack = vec![0];
    seen[0] = true;
    while let Some(i) = stack.pop() {
        for j in 0..rects.len() {
            if !seen[j] && shared_edge_m(&rects[i], &rects[j]) >= i64::from(b.fine_m) {
                seen[j] = true;
                stack.push(j);
            }
        }
    }
    seen.iter().all(|&s| s)
}

/// A street segment near the lot: ends in dm and half its width.
struct Street {
    a: P,
    b: P,
    half_dm: i64,
    built: bool,
}

impl Game {
    fn land_balance(&self) -> &LandBalance {
        &self.content.balance.land
    }

    fn street_half_widths(&self) -> [i64; 3] {
        use crate::town::{CityStreets, RoadClass};
        let sg = &self.worldgen().streets;
        [RoadClass::Lane, RoadClass::Street, RoadClass::Main]
            .map(|c| i64::from(CityStreets::width_dm(sg, c)) / 2)
    }

    /// Streets of a city whose bounding box comes within `margin_dm` of the
    /// box `lo..hi`.
    fn streets_near(&self, city: usize, lo: P, hi: P, margin_dm: i64) -> Vec<Street> {
        let st = &self.state.streets[city];
        let halves = self.street_half_widths();
        st.segments
            .iter()
            .filter_map(|s| {
                let (na, nb) = (&st.nodes[s.a as usize], &st.nodes[s.b as usize]);
                let a = (i64::from(na.x_dm), i64::from(na.y_dm));
                let b = (i64::from(nb.x_dm), i64::from(nb.y_dm));
                let half_dm = halves[s.class.index()];
                let m = margin_dm + half_dm;
                (a.0.max(b.0) >= lo.0 - m
                    && a.0.min(b.0) <= hi.0 + m
                    && a.1.max(b.1) >= lo.1 - m
                    && a.1.min(b.1) <= hi.1 + m)
                    .then_some(Street {
                        a,
                        b,
                        half_dm,
                        built: s.built,
                    })
            })
            .collect()
    }

    /// Country of the game at a chart point; `None` in the wilderness, in
    /// the sea and in countries without a city in this game.
    fn country_at(&self, city: usize, p: P) -> Option<CountryId> {
        let land = &self.land;
        let chart = &land.charts.get(city)?.chart;
        let pos = planet::site::ChartPos {
            x_dm: p.0.clamp(-(1 << 30), 1 << 30) as i32,
            y_dm: p.1.clamp(-(1 << 30), 1 << 30) as i32,
        };
        let cell = land.world.grid.cell_of(chart.on_sphere(pos));
        let pc = *land.world.country.get(cell as usize)?;
        land.towns
            .iter()
            .position(|&t| land.world.cities[t as usize].country == pc)
            .map(|ci| self.state.cities[ci].country)
    }

    /// The frame and rectangles of the lot tool for drags on a city's chart
    /// (`from`, `to` in metres). The first drag sets the frame: along a
    /// built street within reach, flush with its edge; else along the
    /// contour lines of a slope; else north. `turn` adds 15° steps; `deg`
    /// sets the heading outright. Rectangles are at least `min_side_m`.
    pub fn lot_layout(
        &self,
        city: usize,
        drags: &[(P, P)],
        turn: i64,
        deg: Option<i64>,
        fine: bool,
    ) -> (LotFrame, Vec<LotRect>) {
        let b = self.land_balance();
        let step = i64::from(if fine { b.fine_m } else { b.cell_m }).max(1);
        let Some(&(from, _)) = drags.first() else {
            return (LotFrame { x_dm: 0, y_dm: 0, deg: 0 }, Vec::new());
        };
        let a_dm = (from.0 * 10, from.1 * 10);
        let mut frame = LotFrame {
            x_dm: a_dm.0 as i32,
            y_dm: a_dm.1 as i32,
            deg: 0,
        };
        let snap = i64::from(b.road_snap_m) * 10;
        let mut flush = false;
        let near = self
            .streets_near(city, a_dm, a_dm, snap)
            .into_iter()
            .filter(|s| s.built)
            .map(|s| {
                let p = geom::project(s.a, s.b, a_dm);
                (geom::dist(p, a_dm) - s.half_dm, p, s)
            })
            .filter(|(d, _, _)| *d <= snap)
            .min_by_key(|(d, _, _)| *d);
        if let Some(d) = deg {
            frame.deg = d.rem_euclid(360) as u16;
        } else if turn == 0
            && let Some((_, foot, s)) = near
        {
            // u along the street; the drag start's side of the street is +v
            // or -v. The lot's edge v = 0 runs along the street edge.
            let deg = angle_of(s.b.0 - s.a.0, s.b.1 - s.a.1).rem_euclid(180);
            let (_, bv) = axes(deg);
            let side = if (a_dm.0 - foot.0) * bv.0 + (a_dm.1 - foot.1) * bv.1 >= 0 {
                1
            } else {
                -1
            };
            flush = true;
            frame = LotFrame {
                x_dm: (foot.0 + side * bv.0 * s.half_dm / 1024) as i32,
                y_dm: (foot.1 + side * bv.1 * s.half_dm / 1024) as i32,
                deg: deg as u16,
            };
        } else {
            frame.deg = (self.slope_heading(city, from, b) + 15 * turn).rem_euclid(360) as u16;
        }
        let rects = drags
            .iter()
            .enumerate()
            .map(|(i, &(p, q))| {
                let (pu, pv) = to_frame(&frame, (p.0 * 10, p.1 * 10));
                // The main rectangle starts at the street edge.
                let pv = if flush && i == 0 { 0 } else { pv };
                let (qu, qv) = to_frame(&frame, (q.0 * 10, q.1 * 10));
                let lo = |x: i64, y: i64| (x.min(y)).div_euclid(step * 10) * step;
                let hi = |x: i64, y: i64| (x.max(y) + step * 10 - 1).div_euclid(step * 10) * step;
                let least = (i64::from(b.min_side_m) + step - 1) / step * step;
                let (u0, u1) = (lo(pu, qu), hi(pu, qu).max(lo(pu, qu) + least));
                let (v0, v1) = (lo(pv, qv), hi(pv, qv).max(lo(pv, qv) + least));
                let max = i64::from(b.max_side_m);
                LotRect {
                    u_m: u0 as i32,
                    v_m: v0 as i32,
                    len_m: (u1 - u0).min(max) as u32,
                    wid_m: (v1 - v0).min(max) as u32,
                }
            })
            .collect();
        (frame, rects)
    }

    /// Heading of the contour lines at a point, or north on flat ground.
    fn slope_heading(&self, city: usize, at: P, b: &LandBalance) -> i64 {
        const D: i64 = 10;
        let h = |dx: i64, dy: i64| {
            i64::from(self.land.spot(city as u8, at.0 + dx, at.1 + dy).height_dm)
        };
        let (gx, gy) = (h(D, 0) - h(-D, 0), h(0, D) - h(0, -D));
        // Rise in dm over 2·D m; permille = rise / (20·D) · 1000.
        let permille = (gx * gx + gy * gy).isqrt() * 1000 / (20 * D);
        if permille >= i64::from(b.slope_align_permille) {
            // Contour lines run across the gradient.
            (angle_of(gx, gy) + 90).rem_euclid(180)
        } else {
            0
        }
    }

    /// Check a lot for a firm: ground, streets, plots, other lots, country,
    /// price and fit per facility kind.
    pub fn survey_lot(
        &self,
        firm: FirmId,
        city: usize,
        frame: &LotFrame,
        rects: &[LotRect],
    ) -> Survey {
        let b = self.land_balance();
        let mut spots: Vec<Spot> = Vec::new();
        let mut count = 0u32;
        let mut flag = |spots: &mut Vec<Spot>, problem: Problem, at: P| {
            count += 1;
            if spots.len() < MAX_SPOTS {
                spots.push(Spot { problem, at });
            }
        };
        let area = area_m2(rects);
        if !shape_ok(b, frame, rects) {
            flag(&mut spots, Problem::Shape, (i64::from(frame.x_dm), i64::from(frame.y_dm)));
        }
        let polys: Vec<[P; 4]> = rects.iter().map(|r| corners(frame, r)).collect();
        let all = polys.iter().flatten();
        let lo = (
            all.clone().map(|p| p.0).min().unwrap_or(0),
            all.clone().map(|p| p.1).min().unwrap_or(0),
        );
        let hi = (
            all.clone().map(|p| p.0).max().unwrap_or(0),
            all.map(|p| p.1).max().unwrap_or(0),
        );
        let half_dm = self.land.half_m(city as u8) * 10;
        if lo.0 < -half_dm || lo.1 < -half_dm || hi.0 > half_dm || hi.1 > half_dm {
            flag(&mut spots, Problem::Outside, lo);
        }
        let area_i = i64::try_from(area).unwrap_or(i64::MAX);
        let shape_bad = spots.iter().any(|s| matches!(s.problem, Problem::Shape | Problem::Outside));
        // Too large or broken shapes are not sampled: the answer would come
        // late and mean nothing.
        if shape_bad || area_i > i64::from(b.max_side_m) * i64::from(b.max_side_m) * i64::from(b.max_rects) {
            return self.finish(b, area, None, 0, 0, 0, None, 0, spots, count, rects);
        }

        // Streets, town plots, blocks, parks and other lots.
        let streets = self.streets_near(city, lo, hi, ROAD_SEARCH_M * 10);
        let st = &self.state.streets[city];
        for s in &streets {
            for (rect, poly) in rects.iter().zip(&polys) {
                // Touching the street edge is fine (flush lots).
                let edge = (s.half_dm - TOUCH_DM).max(0);
                if geom::poly_segment_dist2(poly, s.a, s.b) < edge * edge {
                    let mid = ((poly[0].0 + poly[2].0) / 2, (poly[0].1 + poly[2].1) / 2);
                    let on = geom::project(s.a, s.b, mid);
                    flag(&mut spots, Problem::Street, clamp_into(frame, rect, on));
                }
            }
        }
        let in_box = |pts: &[P]| {
            pts.iter().map(|p| p.0).max() >= Some(lo.0)
                && pts.iter().map(|p| p.0).min() <= Some(hi.0)
                && pts.iter().map(|p| p.1).max() >= Some(lo.1)
                && pts.iter().map(|p| p.1).min() <= Some(hi.1)
        };
        for plot in &st.plots {
            let c: Vec<P> = plot
                .corners()
                .iter()
                .map(|&(x, y)| (i64::from(x), i64::from(y)))
                .collect();
            if !in_box(&c) {
                continue;
            }
            let (cx, cy) = (i64::from(plot.x_dm), i64::from(plot.y_dm));
            if let Some((rect, _)) = rects.iter().zip(&polys).find(|(_, p)| geom::convex_overlap(&p[..], &c, 0)) {
                flag(&mut spots, Problem::Plot, clamp_into(frame, rect, (cx, cy)));
            }
        }
        for other in &self.state.lots {
            if usize::from(other.city.0) != city {
                continue;
            }
            for r in &other.rects {
                let c = corners(&other.frame, r);
                if let Some((rect, _)) = rects.iter().zip(&polys).find(|(_, p)| geom::convex_overlap(&p[..], &c, 0)) {
                    let mid = ((c[0].0 + c[2].0) / 2, (c[0].1 + c[2].1) / 2);
                    flag(&mut spots, Problem::Lot, clamp_into(frame, rect, mid));
                }
            }
        }

        // Ground samples: water, blocks and the town's open spaces, height.
        let mut s_m = i64::from(b.sample_m).max(1);
        while area_i / (s_m * s_m) > MAX_SAMPLES {
            s_m += i64::from(b.fine_m).max(1);
        }
        let blocks: Vec<Vec<P>> = st
            .blocks
            .iter()
            .map(|bl| bl.outline.iter().map(|&(x, y)| (i64::from(x), i64::from(y))).collect::<Vec<P>>())
            .filter(|o: &Vec<P>| in_box(o))
            .collect();
        let rounds: Vec<(P, i64)> = st
            .parks
            .iter()
            .map(|p| ((i64::from(p.x_dm), i64::from(p.y_dm)), i64::from(p.radius_dm)))
            .chain(st.square.iter().map(|q| ((i64::from(q.x_dm), i64::from(q.y_dm)), i64::from(q.radius_dm))))
            .collect();
        let centre = &self.state.cities[city].center;
        let centre_dm = (i64::from(centre.x_m) * 10, i64::from(centre.y_m) * 10);
        let radius_dm = i64::from(b.centre_radius_m) * 10;
        let (mut hmin, mut hmax, mut hsum, mut n) = (i64::MAX, i64::MIN, 0i64, 0i64);
        let mut heights: Vec<i64> = Vec::new();
        let mut weight_sum = 0i64;
        for rect in rects {
            let mut u = i64::from(rect.u_m) * 10 + s_m * 5;
            let u_end = i64::from(rect.u_m + rect.len_m as i32) * 10;
            while u < u_end {
                let mut v = i64::from(rect.v_m) * 10 + s_m * 5;
                let v_end = i64::from(rect.v_m + rect.wid_m as i32) * 10;
                while v < v_end {
                    let p = to_chart(frame, u, v);
                    let spot = self.land.spot(city as u8, p.0 / 10, p.1 / 10);
                    if spot.water_dm.is_some() || self.land.is_water(city as u8, p.0 / 10, p.1 / 10) {
                        flag(&mut spots, Problem::Water, p);
                    } else if blocks.iter().any(|o| geom::inside(o, p))
                        || rounds.iter().any(|&(c, rad)| geom::dist2(c, p) < rad * rad)
                    {
                        flag(&mut spots, Problem::Plot, p);
                    }
                    let h = i64::from(spot.height_dm);
                    hmin = hmin.min(h);
                    hmax = hmax.max(h);
                    hsum += h;
                    n += 1;
                    heights.push(h);
                    let d = geom::dist(p, centre_dm);
                    weight_sum += 1000 + i64::from(b.centre_extra_permille) * (radius_dm - d).max(0) / radius_dm;
                    v += s_m * 10;
                }
                u += s_m * 10;
            }
        }

        // One country, and the right to buy there.
        let mut country: Option<Option<CountryId>> = None;
        for (rect, poly) in rects.iter().zip(&polys) {
            let mut pts: Vec<P> = poly.to_vec();
            let step = COUNTRY_STEP_M * 10;
            let mut u = i64::from(rect.u_m) * 10;
            while u <= i64::from(rect.u_m + rect.len_m as i32) * 10 {
                let mut v = i64::from(rect.v_m) * 10;
                while v <= i64::from(rect.v_m + rect.wid_m as i32) * 10 {
                    pts.push(to_chart(frame, u, v));
                    v += step;
                }
                u += step;
            }
            for p in pts {
                let c = self.country_at(city, p);
                match country {
                    None => country = Some(c),
                    Some(prev) if prev != c || c.is_none() => {
                        flag(&mut spots, Problem::Country, p);
                        country = Some(prev.or(c));
                    }
                    _ => {}
                }
            }
        }
        let country = country.flatten();
        match country {
            None => flag(&mut spots, Problem::Country, lo),
            Some(c) => {
                let home = self.home_country(firm);
                let licensed = self.state.licensing.get(firm, c).is_some_and(|l| l.active);
                if c != home && !licensed {
                    flag(&mut spots, Problem::License, lo);
                }
            }
        }

        // Access and shore.
        let road_dm = streets
            .iter()
            .filter(|s| s.built)
            .flat_map(|s| polys.iter().map(move |p| geom::poly_segment_dist2(p, s.a, s.b).isqrt() - s.half_dm))
            .min()
            .filter(|&d| d <= ROAD_SEARCH_M * 10)
            .map(|d| (d.max(0) / 10) as u32);
        let shore_m = self.shore_m(city, frame, rects, s_m, b);

        let n = n.max(1);
        let mean = hsum / n;
        let cut_dm_m2: i64 = heights.iter().map(|h| (h - mean).abs()).sum::<i64>() * s_m * s_m;
        let levelling = cut_dm_m2 / 10 * b.levelling_cents_per_m3;
        let road_extra = if road_dm.is_some_and(|d| d <= b.road_near_m) {
            i64::from(b.road_extra_permille)
        } else {
            0
        };
        // Average price factor over the samples, applied to the whole area.
        let factor = weight_sum / n + road_extra;
        let ground = area_i * b.price_cents_per_m2 * factor / 1000;
        let rise = if hmax >= hmin { (hmax - hmin) as i32 } else { 0 };
        self.finish(b, area, country, ground, levelling, rise, road_dm, shore_m, spots, count, rects)
    }

    #[allow(clippy::too_many_arguments)]
    fn finish(
        &self,
        b: &LandBalance,
        area: u64,
        country: Option<CountryId>,
        ground: i64,
        levelling: i64,
        rise: i32,
        road_m: Option<u32>,
        shore_m: u32,
        mut spots: Vec<Spot>,
        count: u32,
        rects: &[LotRect],
    ) -> Survey {
        spots.sort_by_key(|s| s.problem);
        let sites = b
            .sites
            .iter()
            .map(|rule| SiteFit {
                site: rule.id.clone(),
                name_key: rule.name_key.clone(),
                missing: site_missing(rule, rects, rise, road_m, shore_m),
            })
            .collect();
        Survey {
            area_m2: u32::try_from(area).unwrap_or(u32::MAX),
            country,
            ground_cents: ground,
            levelling_cents: levelling,
            rise_dm: rise,
            road_m,
            shore_m,
            spots,
            problem_count: count,
            sites,
        }
    }

    /// Length of the lot's outer edge where the open sea lies just beyond.
    fn shore_m(&self, city: usize, frame: &LotFrame, rects: &[LotRect], s_m: i64, b: &LandBalance) -> u32 {
        let out = i64::from(b.cell_m) * 10;
        let inside_any = |u: i64, v: i64| {
            rects.iter().any(|r| {
                u >= i64::from(r.u_m) * 10
                    && u < i64::from(r.u_m + r.len_m as i32) * 10
                    && v >= i64::from(r.v_m) * 10
                    && v < i64::from(r.v_m + r.wid_m as i32) * 10
            })
        };
        let mut total = 0i64;
        for r in rects {
            let (u0, v0) = (i64::from(r.u_m) * 10, i64::from(r.v_m) * 10);
            let (u1, v1) = (u0 + i64::from(r.len_m) * 10, v0 + i64::from(r.wid_m) * 10);
            // Points just outside each edge, at sample spacing.
            let mut probe = |u: i64, v: i64| {
                if !inside_any(u, v) {
                    let p = to_chart(frame, u, v);
                    if self.land.is_sea(city as u8, p.0 / 10, p.1 / 10) {
                        total += s_m;
                    }
                }
            };
            let mut t = s_m * 5;
            while t < u1 - u0 {
                probe(u0 + t, v0 - out);
                probe(u0 + t, v1 + out);
                t += s_m * 10;
            }
            let mut t = s_m * 5;
            while t < v1 - v0 {
                probe(u0 - out, v0 + t);
                probe(u1 + out, v0 + t);
                t += s_m * 10;
            }
        }
        total as u32
    }

    /// Buy a lot: the checks of `survey_lot`, then the ground price to the
    /// treasury of the country.
    pub(crate) fn buy_lot(
        &mut self,
        firm: FirmId,
        city: usize,
        frame: LotFrame,
        rects: Vec<LotRect>,
        tick: Tick,
    ) -> Result<(Lot, Survey), protocol::Reject> {
        use protocol::{Reject, RejectCode};
        let survey = self.survey_lot(firm, city, &frame, &rects);
        if let Some(p) = survey.first_problem() {
            let code = match p {
                Problem::Shape => RejectCode::LotBuyBadShape,
                Problem::Outside => RejectCode::LotBuyOutsideMap,
                Problem::Water => RejectCode::LotBuyWater,
                Problem::Street | Problem::Plot | Problem::Lot => RejectCode::LotBuyBlocked,
                Problem::Country => RejectCode::LotBuyNoCountry,
                Problem::License => RejectCode::LotBuyNoLicense,
            };
            let at = survey.spots[0].at;
            return Err(Reject::new(code)
                .arg("problems", i64::from(survey.problem_count))
                .arg("x", at.0 / 10)
                .arg("y", at.1 / 10));
        }
        let country = survey.country.expect("a lot without problems has a country");
        let price = Cents(survey.ground_cents);
        let cash = self.state.ledger.balance(&Account::Firm(firm));
        if cash < price {
            return Err(Reject::new(RejectCode::LotBuyInsufficientFunds)
                .arg("needed", price.0)
                .arg("available", cash.0));
        }
        let lot = Lot {
            id: LotId(self.state.lots.len() as u32),
            owner: firm,
            city: CityId(city as u16),
            country,
            frame,
            rects,
            area_m2: survey.area_m2,
            price,
            bought: tick,
        };
        self.state.lots.push(lot.clone());
        Ok((lot, survey))
    }

    /// Land a firm owns, at the price paid.
    pub fn land_value(&self, firm: FirmId) -> i64 {
        self.state.lots.iter().filter(|l| l.owner == firm).map(|l| l.price.0).sum()
    }
}

/// What a lot lacks for a facility kind: size, slope, shore, road.
fn site_missing(
    rule: &SiteRule,
    rects: &[LotRect],
    rise_dm: i32,
    road_m: Option<u32>,
    shore_m: u32,
) -> Vec<&'static str> {
    let mut out = Vec::new();
    let big = rects.iter().any(|r| {
        r.len_m.max(r.wid_m) >= rule.min_length_m && r.len_m.min(r.wid_m) >= rule.min_width_m
    });
    if !big {
        out.push("size");
    }
    if rise_dm > rule.max_rise_dm as i32 {
        out.push("slope");
    }
    if shore_m < rule.shore_m {
        out.push("shore");
    }
    if rule.road_m > 0 && road_m.is_none_or(|d| d > rule.road_m) {
        out.push("road");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(u: i32, v: i32, l: u32, w: u32) -> LotRect {
        LotRect { u_m: u, v_m: v, len_m: l, wid_m: w }
    }

    fn balance() -> LandBalance {
        content::ContentSet::load_repo_default().unwrap().content.balance.land
    }

    #[test]
    fn shapes_must_join_edge_to_edge_on_the_raster() {
        let b = balance();
        let f = LotFrame { x_dm: 0, y_dm: 0, deg: 30 };
        assert!(shape_ok(&b, &f, &[r(0, 0, 96, 64), r(96, 16, 48, 32)]));
        // Only a corner in common.
        assert!(!shape_ok(&b, &f, &[r(0, 0, 96, 64), r(96, 64, 48, 32)]));
        // Overlap.
        assert!(!shape_ok(&b, &f, &[r(0, 0, 96, 64), r(80, 0, 48, 32)]));
        // Apart.
        assert!(!shape_ok(&b, &f, &[r(0, 0, 96, 64), r(104, 0, 48, 32)]));
        // Off the fine raster, too narrow, nothing.
        assert!(!shape_ok(&b, &f, &[r(1, 0, 96, 64)]));
        assert!(!shape_ok(&b, &f, &[r(0, 0, 96, 8)]));
        assert!(!shape_ok(&b, &f, &[]));
    }

    #[test]
    fn frame_coordinates_go_there_and_back() {
        let f = LotFrame { x_dm: 1234, y_dm: -560, deg: 37 };
        for (u, v) in [(0, 0), (960, 0), (0, 640), (-320, 480)] {
            let p = to_chart(&f, u, v);
            let (u2, v2) = to_frame(&f, p);
            assert!((u2 - u).abs() <= 2 && (v2 - v).abs() <= 2, "{u},{v} -> {u2},{v2}");
        }
        // v lies 90° clockwise of u: north frame, v points east.
        let n = LotFrame { x_dm: 0, y_dm: 0, deg: 0 };
        assert_eq!(to_chart(&n, 0, 100), (100, 0));
    }

    #[test]
    fn site_needs_size_slope_shore_and_road() {
        let rule = SiteRule {
            id: "seaport".into(),
            name_key: "site-seaport".into(),
            min_length_m: 200,
            min_width_m: 120,
            max_rise_dm: 30,
            shore_m: 120,
            road_m: 40,
        };
        assert!(site_missing(&rule, &[r(0, 0, 120, 200)], 10, Some(5), 150).is_empty());
        assert_eq!(
            site_missing(&rule, &[r(0, 0, 100, 200)], 40, None, 0),
            vec!["size", "slope", "shore", "road"]
        );
    }
}
