//! Land a firm buys with the lot tool (`docs/konzepte/grundstueckskauf.md`).
//!
//! A lot lies on the building grid of a city (`docs/konzepte/bauraster.md`):
//! its rectangles are whole metres in grid rows and columns, east and north
//! of the city's grid origin, and join edge to edge, so a firm can draw its
//! own shapes. A lot never turns, stays in one band of the planet grid (no
//! seam, no ice) and in one country. Land in the water, on streets, on town
//! plots or on another lot cannot be bought. All values come from
//! `balance/land.ron`.

use crate::game::Game;
use crate::town::geom::{self, P};
use content::{LandBalance, SiteRule};
use grid::{GridPos, GridRect, RectProblem};
use protocol::{Account, Cents, CityId, CountryId, FirmId, LotId, LotRect, Tick};
use serde::{Deserialize, Serialize};

/// A bought lot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lot {
    pub id: LotId,
    pub owner: FirmId,
    pub city: CityId,
    pub country: CountryId,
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
    /// Across a seam between two bands of the planet grid.
    Seam,
    /// On the ice cap of a pole.
    Ice,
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

/// A problem at a point (decimetres east and north of the city origin).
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
    /// Land tax per day once bought, with the firm's other land counted.
    pub tax_cents_per_day: i64,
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
/// How far roads are searched for access.
const ROAD_SEARCH_M: i64 = 400;

/// West, south, east and north edge of a rectangle in decimetres.
fn bounds(r: &LotRect) -> (i64, i64, i64, i64) {
    let (x0, y0) = (i64::from(r.x_m) * 10, i64::from(r.y_m) * 10);
    (
        x0,
        y0,
        x0 + i64::from(r.w_m) * 10,
        y0 + i64::from(r.h_m) * 10,
    )
}

/// The point of a rectangle nearest to a point, so a problem is marked on
/// the lot itself and not where its cause lies.
fn clamp_into(r: &LotRect, p: P) -> P {
    let (x0, y0, x1, y1) = bounds(r);
    (p.0.clamp(x0, x1), p.1.clamp(y0, y1))
}

fn centre(r: &LotRect) -> P {
    let (x0, y0, x1, y1) = bounds(r);
    ((x0 + x1) / 2, (y0 + y1) / 2)
}

/// Corners of a rectangle in decimetres, counter-clockwise from south-west.
pub fn corners(r: &LotRect) -> [P; 4] {
    let (x0, y0, x1, y1) = bounds(r);
    [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

pub fn area_m2(rects: &[LotRect]) -> u64 {
    rects
        .iter()
        .map(|r| u64::from(r.w_m) * u64::from(r.h_m))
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
    let (ax1, ay1) = (a.x_m + a.w_m as i32, a.y_m + a.h_m as i32);
    let (bx1, by1) = (b.x_m + b.w_m as i32, b.y_m + b.h_m as i32);
    if ax1 == b.x_m || bx1 == a.x_m {
        span(a.y_m, a.h_m, b.y_m, b.h_m).max(0)
    } else if ay1 == b.y_m || by1 == a.y_m {
        span(a.x_m, a.w_m, b.x_m, b.w_m).max(0)
    } else {
        0
    }
}

fn overlaps(a: &LotRect, b: &LotRect) -> bool {
    a.x_m < b.x_m + b.w_m as i32
        && b.x_m < a.x_m + a.w_m as i32
        && a.y_m < b.y_m + b.h_m as i32
        && b.y_m < a.y_m + a.h_m as i32
}

/// The rectangles form one valid shape: sizes, raster, no overlap, joined.
pub fn shape_ok(b: &LandBalance, rects: &[LotRect]) -> bool {
    let fine = b.fine_m as i32;
    if rects.is_empty() || rects.len() > b.max_rects as usize {
        return false;
    }
    for r in rects {
        let sides = [r.w_m, r.h_m];
        if sides.iter().any(|&s| s < b.min_side_m || s > b.max_side_m)
            || [r.x_m, r.y_m, r.w_m as i32, r.h_m as i32]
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

/// Rectangles snapped to the grid from drags (from, to in metres): every
/// drag covers the cells it touches in `step_m`, each side at least
/// `min_side_m` and at most `max_side_m`.
pub fn snap_drags(b: &LandBalance, drags: &[(P, P)], fine: bool) -> Vec<LotRect> {
    let step = i64::from(if fine { b.fine_m } else { b.cell_m }).max(1);
    let least = (i64::from(b.min_side_m) + step - 1) / step * step;
    let max = i64::from(b.max_side_m);
    let lo = |a: i64, c: i64| a.min(c).div_euclid(step) * step;
    let hi = |a: i64, c: i64| (a.max(c) + step - 1).div_euclid(step) * step;
    drags
        .iter()
        .map(|&(p, q)| {
            let (x0, y0) = (lo(p.0, q.0), lo(p.1, q.1));
            let (x1, y1) = (hi(p.0, q.0).max(x0 + least), hi(p.1, q.1).max(y0 + least));
            LotRect {
                x_m: x0 as i32,
                y_m: y0 as i32,
                w_m: (x1 - x0).min(max) as u32,
                h_m: (y1 - y0).min(max) as u32,
            }
        })
        .collect()
}

/// Where a lot breaks the planet grid: each rectangle and the whole lot must
/// lie in one band, off the ice. Points in decimetres from the origin.
pub fn grid_spots(g: &grid::PlanetGrid, origin: GridPos, rects: &[LotRect]) -> Vec<(Problem, P)> {
    let to_grid = |x0: i64, y0: i64, x1: i64, y1: i64| GridRect {
        at: g.offset(origin, x0 as i32, y0 as i32),
        w_dm: (x1 - x0) as i32,
        h_dm: (y1 - y0) as i32,
    };
    let seam_y = |row: i32| i64::from(row) * i64::from(g.row_dm()) - i64::from(origin.y_dm);
    let spot = |problem: RectProblem, r: &LotRect| -> (Problem, P) {
        let (x0, y0, x1, y1) = bounds(r);
        let mid_x = (x0 + x1) / 2;
        match problem {
            RectProblem::Seam(row) => (Problem::Seam, clamp_into(r, (mid_x, seam_y(row)))),
            // The edge towards the nearer pole.
            RectProblem::Ice => (
                Problem::Ice,
                (mid_x, if origin.y_dm >= 0 { y1 } else { y0 }),
            ),
            RectProblem::Size => (Problem::Shape, (x0, y0)),
            RectProblem::OffPlanet => (Problem::Outside, (x0, y0)),
        }
    };
    let mut out: Vec<(Problem, P)> = rects
        .iter()
        .filter_map(|r| {
            let (x0, y0, x1, y1) = bounds(r);
            g.check_rect(to_grid(x0, y0, x1, y1))
                .err()
                .map(|e| spot(e, r))
        })
        .collect();
    if out.is_empty() && rects.len() > 1 {
        // Every piece is fine but a seam may run between two of them.
        let b: Vec<_> = rects.iter().map(bounds).collect();
        let x0 = b.iter().map(|r| r.0).min().unwrap_or(0);
        let y0 = b.iter().map(|r| r.1).min().unwrap_or(0);
        let x1 = b.iter().map(|r| r.2).max().unwrap_or(0);
        let y1 = b.iter().map(|r| r.3).max().unwrap_or(0);
        if let Err(e) = g.check_rect(to_grid(x0, y0, x1, y1)) {
            let r = rects
                .iter()
                .min_by_key(|r| match e {
                    RectProblem::Seam(row) => {
                        let (_, ry0, _, ry1) = bounds(r);
                        (seam_y(row) - ry0).abs().min((seam_y(row) - ry1).abs())
                    }
                    _ => 0,
                })
                .unwrap_or(&rects[0]);
            out.push(spot(e, r));
        }
    }
    out
}

/// Two convex polygons overlap by more than `tol`.
fn convex_overlap(a: &[P], b: &[P], tol: i64) -> bool {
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
fn poly_segment_dist2(poly: &[P], a: P, b: P) -> i64 {
    if geom::inside(poly, a) || geom::inside(poly, b) {
        return 0;
    }
    let mut best = i64::MAX;
    for i in 0..poly.len() {
        let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
        if geom::crossing(a, b, p, q).is_some() {
            return 0;
        }
        best = best
            .min(geom::dist2(geom::project(a, b, p), p))
            .min(geom::dist2(geom::project(p, q, a), a))
            .min(geom::dist2(geom::project(p, q, b), b));
    }
    best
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

    /// Grid origin of a city. Stand-in for `Land::origin` of the
    /// Weltkugel thread, which gives the same 32-m point.
    pub fn city_origin(&self, city: usize) -> GridPos {
        let land = &self.land;
        let a = land.charts.get(city).map_or([0, 0, 1], |c| c.chart.anchor);
        land.grid.snap(land.grid.locate_mm(a), grid::Step::Large)
    }

    /// Check a lot for a firm: ground, streets, plots, other lots, country,
    /// price and fit per facility kind.
    pub fn survey_lot(&self, firm: FirmId, city: usize, rects: &[LotRect]) -> Survey {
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
        if !shape_ok(b, rects) {
            let at = rects.first().map_or((0, 0), |r| corners(r)[0]);
            flag(&mut spots, Problem::Shape, at);
        }
        let polys: Vec<[P; 4]> = rects.iter().map(corners).collect();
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
        for (problem, at) in grid_spots(&self.land.grid, self.city_origin(city), rects) {
            flag(&mut spots, problem, at);
        }
        let area_i = i64::try_from(area).unwrap_or(i64::MAX);
        let shape_bad = spots.iter().any(|s| {
            matches!(
                s.problem,
                Problem::Shape | Problem::Outside | Problem::Seam | Problem::Ice
            )
        });
        // Too large or broken shapes are not sampled: the answer would come
        // late and mean nothing.
        if shape_bad
            || area_i > i64::from(b.max_side_m) * i64::from(b.max_side_m) * i64::from(b.max_rects)
        {
            return self.finish(b, area, None, 0, 0, 0, None, 0, spots, count, rects);
        }

        // Streets, town plots, blocks, parks and other lots.
        let streets = self.streets_near(city, lo, hi, ROAD_SEARCH_M * 10);
        let st = &self.state.streets[city];
        for s in &streets {
            for (rect, poly) in rects.iter().zip(&polys) {
                // Touching the street edge is fine (flush lots).
                let edge = (s.half_dm - TOUCH_DM).max(0);
                if poly_segment_dist2(poly, s.a, s.b) < edge * edge {
                    let mid = ((poly[0].0 + poly[2].0) / 2, (poly[0].1 + poly[2].1) / 2);
                    let on = geom::project(s.a, s.b, mid);
                    flag(&mut spots, Problem::Street, clamp_into(rect, on));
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
            if let Some((rect, _)) = rects
                .iter()
                .zip(&polys)
                .find(|(_, p)| convex_overlap(&p[..], &c, 0))
            {
                flag(&mut spots, Problem::Plot, clamp_into(rect, (cx, cy)));
            }
        }
        for other in &self.state.lots {
            if usize::from(other.city.0) != city {
                continue;
            }
            for r in &other.rects {
                if let Some(rect) = rects.iter().find(|q| overlaps(q, r)) {
                    flag(&mut spots, Problem::Lot, clamp_into(rect, centre(r)));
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
            .map(|bl| {
                bl.outline
                    .iter()
                    .map(|&(x, y)| (i64::from(x), i64::from(y)))
                    .collect::<Vec<P>>()
            })
            .filter(|o: &Vec<P>| in_box(o))
            .collect();
        let rounds: Vec<(P, i64)> = st
            .parks
            .iter()
            .map(|p| {
                (
                    (i64::from(p.x_dm), i64::from(p.y_dm)),
                    i64::from(p.radius_dm),
                )
            })
            .chain(st.square.iter().map(|q| {
                (
                    (i64::from(q.x_dm), i64::from(q.y_dm)),
                    i64::from(q.radius_dm),
                )
            }))
            .collect();
        let centre = &self.state.cities[city].center;
        let centre_dm = (i64::from(centre.x_m) * 10, i64::from(centre.y_m) * 10);
        let radius_dm = i64::from(b.centre_radius_m) * 10;
        let (mut hmin, mut hmax, mut hsum, mut n) = (i64::MAX, i64::MIN, 0i64, 0i64);
        let mut heights: Vec<i64> = Vec::new();
        let mut weight_sum = 0i64;
        for rect in rects {
            let (x0, y0, x1, y1) = bounds(rect);
            let mut u = x0 + s_m * 5;
            while u < x1 {
                let mut v = y0 + s_m * 5;
                while v < y1 {
                    let p = (u, v);
                    let spot = self.land.spot(city as u8, p.0 / 10, p.1 / 10);
                    if spot.water_dm.is_some() || self.land.is_water(city as u8, p.0 / 10, p.1 / 10)
                    {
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
                    weight_sum += 1000
                        + i64::from(b.centre_extra_permille) * (radius_dm - d).max(0) / radius_dm;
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
            let (x0, y0, x1, y1) = bounds(rect);
            let mut u = x0;
            while u <= x1 {
                let mut v = y0;
                while v <= y1 {
                    pts.push((u, v));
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
            .flat_map(|s| {
                polys
                    .iter()
                    .map(move |p| poly_segment_dist2(p, s.a, s.b).isqrt() - s.half_dm)
            })
            .min()
            .filter(|&d| d <= ROAD_SEARCH_M * 10)
            .map(|d| (d.max(0) / 10) as u32);
        let shore_m = self.shore_m(city, rects, s_m, b);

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
        let rise = if hmax >= hmin {
            (hmax - hmin) as i32
        } else {
            0
        };
        let mut survey = self.finish(
            b, area, country, ground, levelling, rise, road_dm, shore_m, spots, count, rects,
        );
        let ppm = self.tax_ppm(self.land_area_m2(firm) + area);
        survey.tax_cents_per_day = ground.saturating_mul(ppm) / 1_000_000;
        survey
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
            tax_cents_per_day: 0,
            rise_dm: rise,
            road_m,
            shore_m,
            spots,
            problem_count: count,
            sites,
        }
    }

    /// Length of the lot's outer edge where the open sea lies just beyond.
    fn shore_m(&self, city: usize, rects: &[LotRect], s_m: i64, b: &LandBalance) -> u32 {
        let out = i64::from(b.cell_m) * 10;
        let inside_any = |u: i64, v: i64| {
            rects.iter().any(|r| {
                let (x0, y0, x1, y1) = bounds(r);
                u >= x0 && u < x1 && v >= y0 && v < y1
            })
        };
        let mut total = 0i64;
        for r in rects {
            let (u0, v0, u1, v1) = bounds(r);
            // Points just outside each edge, at sample spacing.
            let mut probe = |u: i64, v: i64| {
                if !inside_any(u, v) && self.land.is_sea(city as u8, u / 10, v / 10) {
                    total += s_m;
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
        rects: Vec<LotRect>,
        tick: Tick,
    ) -> Result<(Lot, Survey), protocol::Reject> {
        use protocol::{Reject, RejectCode};
        let survey = self.survey_lot(firm, city, &rects);
        if let Some(p) = survey.first_problem() {
            let code = match p {
                Problem::Shape => RejectCode::LotBuyBadShape,
                Problem::Outside => RejectCode::LotBuyOutsideMap,
                Problem::Seam => RejectCode::LotBuySeam,
                Problem::Ice => RejectCode::LotBuyIce,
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
        let country = survey
            .country
            .expect("a lot without problems has a country");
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
            rects,
            area_m2: survey.area_m2,
            price,
            bought: tick,
        };
        self.state.lots.push(lot.clone());
        Ok((lot, survey))
    }

    /// Daily land tax rate in millionths of the value for a firm that owns
    /// `area_m2` in all.
    fn tax_ppm(&self, area_m2: u64) -> i64 {
        let b = self.land_balance();
        let area = i64::try_from(area_m2).unwrap_or(i64::MAX);
        b.tax_ppm_per_day + b.tax_extra_ppm_per_km2.saturating_mul(area) / 1_000_000
    }

    /// Land a firm owns in all, in square metres.
    fn land_area_m2(&self, firm: FirmId) -> u64 {
        self.state
            .lots
            .iter()
            .filter(|l| l.owner == firm)
            .map(|l| u64::from(l.area_m2))
            .sum()
    }

    /// The land tax of one day: per firm and country, the amount owed on
    /// all its lots there (docs/konzepte/grundstueckskauf.md).
    pub(crate) fn land_taxes(&self) -> Vec<(FirmId, CountryId, Cents)> {
        let mut owed: std::collections::BTreeMap<(FirmId, CountryId), i64> = Default::default();
        for l in &self.state.lots {
            *owed.entry((l.owner, l.country)).or_default() += l.price.0;
        }
        owed.into_iter()
            .map(|((firm, country), value)| {
                let tax = value.saturating_mul(self.tax_ppm(self.land_area_m2(firm))) / 1_000_000;
                (firm, country, Cents(tax))
            })
            .filter(|(_, _, c)| c.0 > 0)
            .collect()
    }

    /// Land a firm owns, at the price paid.
    pub fn land_value(&self, firm: FirmId) -> i64 {
        self.state
            .lots
            .iter()
            .filter(|l| l.owner == firm)
            .map(|l| l.price.0)
            .sum()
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
    let big = rects
        .iter()
        .any(|r| r.w_m.max(r.h_m) >= rule.min_length_m && r.w_m.min(r.h_m) >= rule.min_width_m);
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
        LotRect {
            x_m: u,
            y_m: v,
            w_m: l,
            h_m: w,
        }
    }

    fn balance() -> LandBalance {
        content::ContentSet::load_repo_default()
            .unwrap()
            .content
            .balance
            .land
    }

    #[test]
    fn shapes_must_join_edge_to_edge_on_the_raster() {
        let b = balance();
        assert!(shape_ok(&b, &[r(0, 0, 96, 64), r(96, 16, 48, 32)]));
        // Only a corner in common.
        assert!(!shape_ok(&b, &[r(0, 0, 96, 64), r(96, 64, 48, 32)]));
        // Overlap.
        assert!(!shape_ok(&b, &[r(0, 0, 96, 64), r(80, 0, 48, 32)]));
        // Apart.
        assert!(!shape_ok(&b, &[r(0, 0, 96, 64), r(104, 0, 48, 32)]));
        // Off the fine raster, too narrow, nothing.
        assert!(!shape_ok(&b, &[r(1, 0, 96, 64)]));
        assert!(!shape_ok(&b, &[r(0, 0, 96, 8)]));
        assert!(!shape_ok(&b, &[]));
    }

    #[test]
    fn drags_snap_to_grid_cells_without_turning() {
        let b = balance();
        let cell = b.cell_m as i32;
        // A drag from east to west and north to south covers the same cells.
        let a = snap_drags(&b, &[((3, 5), (61, 41))], false);
        let c = snap_drags(&b, &[((61, 41), (3, 5))], false);
        assert_eq!(a, c);
        let q = a[0];
        assert_eq!((q.x_m.rem_euclid(cell), q.y_m.rem_euclid(cell)), (0, 0));
        assert!(q.x_m <= 3 && q.x_m + q.w_m as i32 > 61 && q.y_m <= 5 && q.y_m + q.h_m as i32 > 41);
        // A click makes the smallest lot; fine snapping takes the fine step.
        let p = snap_drags(&b, &[((-7, -7), (-7, -7))], true)[0];
        assert_eq!((p.w_m, p.h_m), (b.min_side_m, b.min_side_m));
        assert_eq!(p.x_m.rem_euclid(b.fine_m as i32), 0);
    }

    #[test]
    fn lots_stay_in_one_band_and_off_the_ice() {
        let g = grid::PlanetGrid::new(
            content::ContentSet::load_repo_default()
                .unwrap()
                .content
                .worldgen["default"]
                .planets["standard"]
                .grid_params(),
        );
        // Origin 64 m south of the first seam north of the equator.
        let seam = g.seams().into_iter().find(|&s| s > 0).unwrap();
        let origin = GridPos {
            x_dm: 0,
            y_dm: seam * g.row_dm() - 640,
        };
        assert!(grid_spots(&g, origin, &[r(0, 0, 64, 64)]).is_empty());
        let over = grid_spots(&g, origin, &[r(0, 32, 64, 64)]);
        assert_eq!(over.len(), 1);
        assert_eq!(over[0].0, Problem::Seam);
        // Marked on the seam line inside the lot.
        assert_eq!(over[0].1, (320, 640));
        // Two rectangles each in their own band, joined across the seam.
        let split = grid_spots(&g, origin, &[r(0, 0, 64, 64), r(0, 64, 64, 32)]);
        assert_eq!(
            split.iter().map(|s| s.0).collect::<Vec<_>>(),
            vec![Problem::Seam]
        );
        // The first row of the ice cap.
        let (_, hi) = g.rows();
        let ice_row = (0..hi).find(|&row| !g.buildable_row(row)).unwrap();
        let near_ice = GridPos {
            x_dm: 0,
            y_dm: ice_row * g.row_dm() - 320,
        };
        let ice = grid_spots(&g, near_ice, &[r(0, 0, 64, 64)]);
        assert!(matches!(ice[0].0, Problem::Ice | Problem::Seam), "{ice:?}");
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
