//! Street networks and plots of a city.
//!
//! European towns instead of a grid: main roads run out from the centre and
//! follow the terrain, side streets and lanes branch off at varying angles and
//! end where they meet another road, rivers are crossed on short bridges.
//! Along every road the frontage is cut into plots: narrow attached plots
//! with a small back yard in the centre of larger cities (houses wall to
//! wall), wider plots with front and back gardens elsewhere, some of them
//! semi-detached pairs. Parks stay free of plots and side streets.
//!
//! The network is laid out at once for the larger city the town can grow
//! into. Every segment and plot has a growth stage (distance bands from the
//! centre); the town starts with the stages its citizens need and grows
//! into the rest later. Main roads lead to the neighbouring cities and the
//! port. Approach after Parish & Müller 2001 (growing segments with local
//! join rules), Galin et al. 2011 (terrain cost), Weber et al. 2009 (growth
//! over time) and Vanegas et al. 2012 (frontage parcels); see the design
//! document.
//!
//! All lengths are decimetres on the city's cube face, integer only and
//! deterministic for a seed.

use crate::rng::Rng;
use crate::terrain::{Terrain, nearest_river};
use crate::trig::{angle_of, dir};
use crate::world::River;
use content::{Ground, PlotStyle, StreetGen};
use protocol::ids::CityId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadClass {
    Lane,
    Street,
    Main,
}

impl RoadClass {
    pub fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoadNode {
    pub x_dm: i32,
    pub y_dm: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoadSegment {
    pub a: u32,
    pub b: u32,
    pub class: RoadClass,
    pub bridge: bool,
    /// Growth stage: distance band of the segment from the centre.
    pub stage: u16,
    /// Exists already (false: reserved for later growth).
    pub built: bool,
}

/// The house on a plot (set when a building is placed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct House {
    pub x_dm: i32,
    pub y_dm: i32,
    pub width_dm: u32,
    pub depth_dm: u32,
}

/// A plot: a rectangle with its front on a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plot {
    /// Centre of the plot.
    pub x_dm: i32,
    pub y_dm: i32,
    /// Compass direction the front faces (towards the road), degrees.
    pub front_deg: u16,
    /// Along the road and away from it.
    pub width_dm: u32,
    pub depth_dm: u32,
    /// Front garden; 0 means the house stands on the pavement line.
    pub front_dm: u32,
    /// Largest house that fits (width, depth).
    pub house_max_dm: (u32, u32),
    /// -1: the house leans to the left neighbour (seen from the road), 1 to
    /// the right one (semi-detached pairs), 0 centred.
    pub house_side: i8,
    /// Houses stand wall to wall with the neighbours.
    pub attached: bool,
    /// Corner plot: at a junction or at the open end of a row.
    pub corner: bool,
    /// Large plot facing the market square, for a town hall or church.
    pub landmark: bool,
    /// Attached neighbours in the same row, seen from the road.
    pub left: Option<u32>,
    pub right: Option<u32>,
    /// A side wall of the house is exposed: no house stands on that side
    /// in the row. Set once buildings are placed (`mark_row_ends`).
    pub open_left: bool,
    pub open_right: bool,
    /// In the dense centre.
    pub central: bool,
    /// Road segment the front lies on.
    pub segment: u32,
    /// Growth stage: distance band from the centre.
    pub stage: u16,
    /// Building index (global) once a building stands here.
    pub building: Option<u32>,
    pub house: Option<House>,
}

/// A park: kept free of plots and side streets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Park {
    pub x_dm: i32,
    pub y_dm: i32,
    pub radius_dm: u32,
}

/// Market square in the centre of larger cities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Square {
    pub x_dm: i32,
    pub y_dm: i32,
    pub radius_dm: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityStreets {
    pub city: CityId,
    pub face: u8,
    pub square: Option<Square>,
    /// Radius of the dense centre; 0 for towns without one.
    pub centre_radius_dm: u32,
    pub parks: Vec<Park>,
    pub nodes: Vec<RoadNode>,
    pub segments: Vec<RoadSegment>,
    pub plots: Vec<Plot>,
}

impl CityStreets {
    /// Road width in decimetres for a class.
    pub fn width_dm(p: &StreetGen, class: RoadClass) -> u32 {
        let (l, s, m) = p.width_m;
        [l, s, m][class.index()] * 10
    }
}

/// Uniform grid of item ids over a square around the city centre.
struct Grid {
    x0: i64,
    y0: i64,
    cell: i64,
    n: i64,
    cells: Vec<Vec<u32>>,
}

impl Grid {
    fn new(cx: i64, cy: i64, half: i64, cell: i64) -> Self {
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

    fn insert(&mut self, id: u32, x0: i64, y0: i64, x1: i64, y1: i64) {
        let (a, b, c, d) = self.range(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1));
        for gy in b..=d {
            for gx in a..=c {
                self.cells[(gy * self.n + gx) as usize].push(id);
            }
        }
    }

    /// Ids in the cells touching a box, possibly repeated.
    fn query(&self, x0: i64, y0: i64, x1: i64, y1: i64, out: &mut Vec<u32>) {
        out.clear();
        let (a, b, c, d) = self.range(x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1));
        for gy in b..=d {
            for gx in a..=c {
                out.extend_from_slice(&self.cells[(gy * self.n + gx) as usize]);
            }
        }
        out.sort_unstable();
        out.dedup();
    }
}

enum Step {
    /// A new free end: growth may go on from here.
    Free(u32),
    /// Met the network at this node: growth stops (or turns along).
    Joined(u32),
}

struct Builder<'t, 'a> {
    p: &'t StreetGen,
    t: &'t Terrain<'a>,
    face: u8,
    cx: i64,
    cy: i64,
    /// Limit for side streets; main roads run a little farther.
    radius: i64,
    centre_radius: i64,
    square: Option<Square>,
    parks: Vec<Park>,
    nodes: Vec<(i64, i64)>,
    segs: Vec<RoadSegment>,
    grid: Grid,
    buf: Vec<u32>,
}

fn dist2(a: (i64, i64), b: (i64, i64)) -> i64 {
    (a.0 - b.0) * (a.0 - b.0) + (a.1 - b.1) * (a.1 - b.1)
}

fn cross(o: (i64, i64), a: (i64, i64), b: (i64, i64)) -> i64 {
    (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
}

/// Closest point on segment a-b to p.
fn project(a: (i64, i64), b: (i64, i64), p: (i64, i64)) -> (i64, i64) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    if len2 == 0 {
        return a;
    }
    let t = ((p.0 - a.0) * dx + (p.1 - a.1) * dy).clamp(0, len2);
    (a.0 + dx * t / len2, a.1 + dy * t / len2)
}

/// Proper crossing of p-q with a-b: the fraction along p-q (num, den).
fn crossing(p: (i64, i64), q: (i64, i64), a: (i64, i64), b: (i64, i64)) -> Option<(i64, i64)> {
    let d1 = cross(a, b, p);
    let d2 = cross(a, b, q);
    let d3 = cross(p, q, a);
    let d4 = cross(p, q, b);
    if ((d1 > 0) != (d2 > 0)) && d1 != 0 && d2 != 0 && ((d3 > 0) != (d4 > 0)) && d3 != 0 && d4 != 0
    {
        let num = d1.abs();
        let den = d1.abs() + d2.abs();
        Some((num, den))
    } else {
        None
    }
}

impl<'t, 'a> Builder<'t, 'a> {
    fn ground(&self, (x, y): (i64, i64)) -> (Ground, bool) {
        let (mx, my) = (x.div_euclid(10), y.div_euclid(10));
        let s = self.t.sample(self.face, mx, my);
        (
            s.ground,
            s.ground == Ground::Water && self.t.coast.is_sea(self.face, mx, my),
        )
    }

    /// Building land: not water, and clear of river banks and the shore.
    fn dry(&self, (x, y): (i64, i64)) -> bool {
        let (mx, my) = (x.div_euclid(10), y.div_euclid(10));
        let g = self.t.params;
        let clear = i64::from(g.plot_clearance_m);
        if self.t.coast.inland_m(self.face, mx, my) <= clear {
            return false;
        }
        let near_river = nearest_river(self.t.rivers, self.face, mx, my).is_some_and(|(d, r)| {
            d <= u64::from(r.width_m / 2 + g.bank_width_m + g.plot_clearance_m)
        });
        !near_river && self.t.sample(self.face, mx, my).ground != Ground::Water
    }

    fn height(&self, (x, y): (i64, i64)) -> i64 {
        i64::from(
            self.t
                .sample(self.face, x.div_euclid(10), y.div_euclid(10))
                .height_dm,
        )
    }

    fn in_park(&self, p: (i64, i64), margin: i64) -> bool {
        self.parks.iter().any(|k| {
            let r = i64::from(k.radius_dm) + margin;
            dist2(p, (i64::from(k.x_dm), i64::from(k.y_dm))) < r * r
        })
    }

    fn dist_to_centre(&self, p: (i64, i64)) -> i64 {
        dist2(p, (self.cx, self.cy)).isqrt()
    }

    fn add_node(&mut self, p: (i64, i64)) -> u32 {
        self.nodes.push(p);
        (self.nodes.len() - 1) as u32
    }

    fn connect(&mut self, a: u32, b: u32, class: RoadClass, bridge: bool) {
        if a == b
            || self
                .segs
                .iter()
                .rev()
                .take(64)
                .any(|s| (s.a == a && s.b == b) || (s.a == b && s.b == a))
        {
            return;
        }
        let (pa, pb) = (self.nodes[a as usize], self.nodes[b as usize]);
        self.segs.push(RoadSegment {
            a,
            b,
            class,
            bridge,
            stage: 0,
            built: false,
        });
        self.grid
            .insert((self.segs.len() - 1) as u32, pa.0, pa.1, pb.0, pb.1);
    }

    /// Split segment `s` at point `p` (near it); returns the node there.
    fn split(&mut self, s: u32, p: (i64, i64)) -> u32 {
        let seg = self.segs[s as usize];
        let (pa, pb) = (self.nodes[seg.a as usize], self.nodes[seg.b as usize]);
        let min = i64::from(self.p.junction_min_m) * 10;
        if dist2(p, pa) <= min * min {
            return seg.a;
        }
        if dist2(p, pb) <= min * min {
            return seg.b;
        }
        let n = self.add_node(p);
        self.segs[s as usize].b = n;
        self.segs.push(RoadSegment { a: n, ..seg });
        let id = (self.segs.len() - 1) as u32;
        self.grid.insert(id, p.0, p.1, pb.0, pb.1);
        n
    }

    fn incident(&self, s: &RoadSegment, n: u32) -> bool {
        s.a == n || s.b == n
    }

    /// Lay a road from node `from` towards `to`, joining the network where
    /// it crosses or comes close to it.
    fn add_road(&mut self, from: u32, to: (i64, i64), class: RoadClass, bridge: bool) -> Step {
        let p = self.nodes[from as usize];
        let snap = i64::from(self.p.snap_m) * 10;
        let mut ids = std::mem::take(&mut self.buf);
        self.grid.query(
            p.0.min(to.0) - snap,
            p.1.min(to.1) - snap,
            p.0.max(to.0) + snap,
            p.1.max(to.1) + snap,
            &mut ids,
        );
        // 1. The first crossing on the way.
        let mut best: Option<(i64, i64, u32)> = None;
        for &s in &ids {
            let seg = self.segs[s as usize];
            if self.incident(&seg, from) {
                continue;
            }
            let (a, b) = (self.nodes[seg.a as usize], self.nodes[seg.b as usize]);
            if let Some((num, den)) = crossing(p, to, a, b)
                && best.is_none_or(|(bn, bd, _)| num * bd < bn * den)
            {
                best = Some((num, den, s));
            }
        }
        let result = if let Some((num, den, s)) = best {
            let x = (
                p.0 + (to.0 - p.0) * num / den,
                p.1 + (to.1 - p.1) * num / den,
            );
            let n = self.split(s, x);
            self.connect(from, n, class, bridge);
            Step::Joined(n)
        } else {
            // 2. A node close to the end, 3. a road close to the end.
            let near_node = ids
                .iter()
                .flat_map(|&s| {
                    let seg = self.segs[s as usize];
                    [seg.a, seg.b]
                })
                .filter(|&n| n != from)
                .map(|n| (dist2(self.nodes[n as usize], to), n))
                .filter(|&(d, _)| d <= snap * snap)
                .min();
            if let Some((_, n)) = near_node {
                self.connect(from, n, class, bridge);
                Step::Joined(n)
            } else {
                let near_seg = ids
                    .iter()
                    .filter(|&&s| !self.incident(&self.segs[s as usize], from))
                    .map(|&s| {
                        let seg = self.segs[s as usize];
                        let q = project(self.nodes[seg.a as usize], self.nodes[seg.b as usize], to);
                        (dist2(q, to), s, q)
                    })
                    .filter(|&(d, _, _)| d <= snap * snap)
                    .min();
                if let Some((_, s, q)) = near_seg {
                    let n = self.split(s, q);
                    self.connect(from, n, class, bridge);
                    Step::Joined(n)
                } else {
                    let n = self.add_node(to);
                    self.connect(from, n, class, bridge);
                    Step::Free(n)
                }
            }
        };
        self.buf = ids;
        result
    }

    /// Grow a road from `start` with a heading; returns its nodes in order.
    fn grow(
        &mut self,
        rng: &mut Rng,
        start: u32,
        mut heading: i64,
        class: RoadClass,
        max_len: i64,
    ) -> Vec<u32> {
        let p = self.p;
        let ci = class.index();
        let tuple = |t: (u32, u32, u32)| i64::from([t.0, t.1, t.2][ci]);
        let (turn, jitter, hold) = (tuple(p.turn_deg), tuple(p.jitter), tuple(p.heading_cost));
        let goal = heading;
        let step = i64::from(p.step_m) * 10;
        let limit = if class == RoadClass::Main {
            self.radius * 6 / 5
        } else {
            self.radius
        };
        let mut path = vec![start];
        let mut cur = start;
        let mut len = 0;
        while len < max_len && self.segs.len() < p.max_segments as usize {
            let here = self.nodes[cur as usize];
            let h0 = self.height(here);
            let mut choice: Option<(i64, i64, (i64, i64), bool)> = None;
            for k in -2..=2 {
                let hd = heading + turn * k / 2;
                let (dx, dy) = dir(hd);
                let to = (here.0 + dx * step / 1024, here.1 + dy * step / 1024);
                if self.dist_to_centre(to) > limit
                    || (class != RoadClass::Main && self.in_park(to, 0))
                    || self.square_blocks(here, to)
                {
                    continue;
                }
                let (ground, sea) = self.ground(to);
                let (to, bridge) = if ground != Ground::Water {
                    (to, false)
                } else if sea || class == RoadClass::Lane {
                    continue;
                } else {
                    // A river: look for the far bank.
                    let max = i64::from(p.bridge_max_m) * 10;
                    let found = (1..=max / 50).map(|m| m * 50).find_map(|d| {
                        let q = (
                            here.0 + dx * (step + d) / 1024,
                            here.1 + dy * (step + d) / 1024,
                        );
                        (self.ground(q).0 != Ground::Water).then_some(q)
                    });
                    match found {
                        Some(q) => (q, true),
                        None => continue,
                    }
                };
                let off = (hd - goal).rem_euclid(360);
                let cost = (self.height(to) - h0).abs() * i64::from(p.slope_cost)
                    + (turn * k / 2).abs() * i64::from(p.turn_cost)
                    + off.min(360 - off) * hold
                    + rng.below(jitter as u64 + 1) as i64;
                if choice.is_none_or(|c| cost < c.0) {
                    choice = Some((cost, hd, to, bridge));
                }
            }
            let Some((_, hd, to, bridge)) = choice else {
                break;
            };
            heading = hd;
            len += dist2(here, to).isqrt();
            match self.add_road(cur, to, class, bridge) {
                Step::Free(n) => {
                    path.push(n);
                    cur = n;
                }
                Step::Joined(n) => {
                    path.push(n);
                    break;
                }
            }
        }
        path
    }

    /// Roads do not cut across the market square.
    fn square_blocks(&self, a: (i64, i64), b: (i64, i64)) -> bool {
        self.square.is_some_and(|s| {
            let c = (i64::from(s.x_dm), i64::from(s.y_dm));
            let r = i64::from(s.radius_dm) - 10;
            dist2(project(a, b, c), c) < r * r
        })
    }

    /// Some road comes closer than `r` to `c`.
    fn road_within(&mut self, c: (i64, i64), r: i64) -> bool {
        let mut ids = std::mem::take(&mut self.buf);
        self.grid
            .query(c.0 - r, c.1 - r, c.0 + r, c.1 + r, &mut ids);
        let hit = ids.iter().any(|&s| {
            let seg = self.segs[s as usize];
            let q = project(self.nodes[seg.a as usize], self.nodes[seg.b as usize], c);
            dist2(q, c) < r * r
        });
        self.buf = ids;
        hit
    }

    /// Node on the road near `p` (splitting a segment if needed).
    fn attach(&mut self, p: (i64, i64)) -> Option<u32> {
        let mut ids = std::mem::take(&mut self.buf);
        self.grid
            .query(p.0 - 20, p.1 - 20, p.0 + 20, p.1 + 20, &mut ids);
        let best = ids
            .iter()
            .map(|&s| {
                let seg = self.segs[s as usize];
                let q = project(self.nodes[seg.a as usize], self.nodes[seg.b as usize], p);
                (dist2(q, p), s, q)
            })
            .min();
        self.buf = ids;
        let (d, s, q) = best?;
        (d <= 400).then(|| self.split(s, q))
    }
}

/// Front corners of row neighbours closer than this (1.5 m) meet.
const ROW_JOIN_DM: i64 = 15;

/// How far a landmark plot may step back from the square per try (4 m).
const LANDMARK_STEP_BACK_DM: i64 = 40;

/// Rivers whose bounding box lies farther than this from the city are left
/// out of its terrain view; far wider than any river with its banks.
const NEAR_RIVER_MARGIN_M: i64 = 2000;

/// Walks a chain by arc length; cheap for nearby queries.
struct Cursor {
    i: usize,
    acc: i64,
}

impl Cursor {
    fn at(
        &mut self,
        points: &[(i64, i64)],
        lens: &[i64],
        s: i64,
    ) -> ((i64, i64), (i64, i64), usize) {
        while self.i > 0 && s < self.acc {
            self.i -= 1;
            self.acc -= lens[self.i];
        }
        while self.i + 2 < points.len() && s > self.acc + lens[self.i] {
            self.acc += lens[self.i];
            self.i += 1;
        }
        let (a, b, l) = (points[self.i], points[self.i + 1], lens[self.i]);
        let t = (s - self.acc).clamp(0, l);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let p = if l == 0 {
            a
        } else {
            (a.0 + dx * t / l, a.1 + dy * t / l)
        };
        (p, (dx, dy), self.i)
    }
}

/// Where and how large a city is laid out.
pub struct Site<'a> {
    pub city: CityId,
    pub face: u8,
    pub centre_m: (i32, i32),
    pub population: u32,
    /// Side streets stay within this radius.
    pub radius_m: u32,
    /// Compass headings the first main roads take (neighbours, port).
    pub towards: &'a [i64],
    /// Landmark plots to lay out around the square.
    pub landmarks: u8,
}

/// Generate streets, parks and plots for one city. Plots carry no
/// buildings yet.
pub fn generate(t: &Terrain<'_>, p: &StreetGen, rng: &mut Rng, site: &Site<'_>) -> CityStreets {
    let Site {
        city,
        face,
        centre_m,
        population,
        radius_m,
        towards,
        landmarks,
    } = *site;
    let (cx, cy) = (i64::from(centre_m.0) * 10, i64::from(centre_m.1) * 10);
    let radius = i64::from(radius_m) * 10;
    let has_centre = population >= p.centre.min_population;
    let centre_radius = if has_centre {
        radius * i64::from(p.centre.radius_permille) / 1000
    } else {
        0
    };
    let square = has_centre.then(|| Square {
        x_dm: cx as i32,
        y_dm: cy as i32,
        radius_dm: p.centre.square_radius_m * 10,
    });
    // Only rivers near the city: every terrain sample searches the nearest
    // river, and the rest of the face can never be the nearest one within
    // reach of a bank (all points sampled here lie within 1.5 radii).
    let reach_m = radius * 3 / 20 + 100 + NEAR_RIVER_MARGIN_M;
    let (mx, my) = (cx / 10, cy / 10);
    let near_rivers: Vec<River> = t
        .rivers
        .iter()
        .filter(|r| {
            let (x0, y0, x1, y1) = r.bbox;
            r.face == face
                && i64::from(x0) <= mx + reach_m
                && i64::from(x1) >= mx - reach_m
                && i64::from(y0) <= my + reach_m
                && i64::from(y1) >= my - reach_m
        })
        .cloned()
        .collect();
    let near = Terrain {
        rivers: &near_rivers,
        coast: t.coast.clone(),
        ..*t
    };
    let t = &near;
    let mut b = Builder {
        p,
        t,
        face,
        cx,
        cy,
        radius,
        centre_radius,
        square,
        parks: Vec::new(),
        nodes: Vec::new(),
        segs: Vec::new(),
        grid: Grid::new(cx, cy, radius * 3 / 2 + 1000, 500),
        buf: Vec::new(),
    };

    // Headings: first towards neighbouring cities and the port, the rest
    // spread into the gaps.
    let (lo, hi) = p.main_roads;
    let mains = (lo + rng.below(u64::from(hi - lo) + 1) as u32) as usize;
    let mut headings: Vec<i64> = towards.iter().map(|h| h.rem_euclid(360)).collect();
    headings.dedup_by(|a, b| (*a - *b).rem_euclid(360).min((*b - *a).rem_euclid(360)) < 40);
    let base = headings.first().copied().unwrap_or(rng.below(360) as i64);
    while headings.len() < mains.max(1) {
        // Middle of the widest gap.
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
    let mut starts: Vec<(u32, i64)> = Vec::new();
    if let Some(sq) = square {
        // A street around the square; the main roads start on it.
        let r =
            i64::from(sq.radius_dm) + i64::from(CityStreets::width_dm(p, RoadClass::Street)) / 2;
        let ring: Vec<u32> = (0..8)
            .map(|k| {
                let (dx, dy) = dir(base + k * 45);
                b.add_node((cx + dx * r / 1024, cy + dy * r / 1024))
            })
            .collect();
        for k in 0..8 {
            b.connect(ring[k], ring[(k + 1) % 8], RoadClass::Street, false);
        }
        for &h in &headings {
            let k = ((h - base).rem_euclid(360) * 8 + 180) / 360 % 8;
            starts.push((ring[k as usize], h));
        }
    } else {
        let c = b.add_node((cx, cy));
        for &h in &headings {
            starts.push((c, h));
        }
    }
    let mut queue: std::collections::VecDeque<(Vec<u32>, RoadClass, u32)> = Default::default();
    for (start, h) in starts {
        let path = b.grow(rng, start, h, RoadClass::Main, radius * 2);
        queue.push_back((path, RoadClass::Main, 0));
    }

    // Parks between the main roads: about one per `citizens_per_park`,
    // the last one by chance.
    let per = u64::from(p.citizens_per_park.max(1));
    let parks =
        u64::from(population) / per + u64::from(rng.below(per) < u64::from(population) % per);
    for _ in 0..parks {
        for _ in 0..8 {
            let r = i64::from(p.park_radius_m.0)
                + rng.below(u64::from(p.park_radius_m.1 - p.park_radius_m.0) + 1) as i64;
            let r = r * 10;
            let (dx, dy) = dir(rng.below(360) as i64);
            let d = centre_radius + r + rng.below((radius / 3).max(1) as u64) as i64;
            let c = (cx + dx * d / 1024, cy + dy * d / 1024);
            let wet = [(0, 0), (r, 0), (-r, 0), (0, r), (0, -r)]
                .iter()
                .any(|o| b.ground((c.0 + o.0, c.1 + o.1)).0 == Ground::Water);
            if !wet && d + r < radius && !b.in_park(c, r + 200) && !b.road_within(c, r + 100) {
                b.parks.push(Park {
                    x_dm: c.0 as i32,
                    y_dm: c.1 as i32,
                    radius_dm: r as u32,
                });
                break;
            }
        }
    }

    // Main roads leave the square (or the centre point) in all directions.
    // Side streets and lanes branch off on both sides at block distances.
    while let Some((path, class, depth)) = queue.pop_front() {
        if b.segs.len() >= p.max_segments as usize || path.len() < 2 {
            continue;
        }
        let points: Vec<(i64, i64)> = path.iter().map(|&n| b.nodes[n as usize]).collect();
        let lens: Vec<i64> = points
            .windows(2)
            .map(|w| dist2(w[0], w[1]).isqrt())
            .collect();
        let total: i64 = lens.iter().sum();
        for side in [-1i64, 1] {
            let mut cur = Cursor { i: 0, acc: 0 };
            let mut s = 0;
            loop {
                let here = cur.at(&points, &lens, s).0;
                let style = if b.dist_to_centre(here) < centre_radius {
                    &p.centre.plots
                } else {
                    &p.plots
                };
                let (blo, bhi) = style.block_m;
                s += (i64::from(blo) + rng.below(u64::from(bhi - blo) + 1) as i64) * 10;
                if s >= total - i64::from(blo) * 5 {
                    break;
                }
                let (at, (dx, dy), _) = cur.at(&points, &lens, s);
                if b.dist_to_centre(at) > radius || b.in_park(at, 0) {
                    continue;
                }
                let central = b.dist_to_centre(at) < centre_radius;
                let child = match (class, central) {
                    (_, true) => RoadClass::Lane,
                    (RoadClass::Main, false) => RoadClass::Street,
                    (RoadClass::Street, false) => RoadClass::Lane,
                    (RoadClass::Lane, false) => continue,
                };
                if class == RoadClass::Lane && depth >= p.max_depth {
                    continue;
                }
                let Some(start) = b.attach(at) else {
                    continue;
                };
                let swing = i64::from(p.branch_swing_deg);
                let h =
                    angle_of(dx, dy) + side * 90 + rng.below((2 * swing + 1) as u64) as i64 - swing;
                let (llo, lhi) = if child == RoadClass::Lane {
                    p.lane_length_m
                } else {
                    p.street_length_m
                };
                let len = (i64::from(llo) + rng.below(u64::from(lhi - llo) + 1) as i64) * 10;
                let grown = b.grow(rng, start, h, child, len);
                queue.push_back((grown, child, depth + 1));
            }
        }
    }

    let band = i64::from(p.stage_m.max(1)) * 10;
    for i in 0..b.segs.len() {
        let seg = b.segs[i];
        let (pa, pb) = (b.nodes[seg.a as usize], b.nodes[seg.b as usize]);
        let mid = ((pa.0 + pb.0) / 2, (pa.1 + pb.1) / 2);
        b.segs[i].stage = (b.dist_to_centre(mid) / band).min(i64::from(u16::MAX)) as u16;
    }
    let mut plots = cut_plots(&mut b, rng, landmarks);
    for plot in &mut plots {
        let c = (i64::from(plot.x_dm), i64::from(plot.y_dm));
        plot.stage = (b.dist_to_centre(c) / band).min(i64::from(u16::MAX)) as u16;
    }
    CityStreets {
        city,
        face,
        square,
        centre_radius_dm: centre_radius as u32,
        parks: b.parks,
        nodes: b
            .nodes
            .iter()
            .map(|&(x, y)| RoadNode {
                x_dm: x as i32,
                y_dm: y as i32,
            })
            .collect(),
        segments: b.segs,
        plots,
    }
}

/// Plot as an oriented rectangle: centre, unit vectors along the road and
/// away from it (× 1024), half extents.
#[derive(Clone, Copy)]
struct Rect {
    c: (i64, i64),
    u: (i64, i64),
    v: (i64, i64),
    hw: i64,
    hd: i64,
}

impl Rect {
    fn overlaps(&self, o: &Rect, tol: i64) -> bool {
        let d = (o.c.0 - self.c.0, o.c.1 - self.c.1);
        let dot = |a: (i64, i64), b: (i64, i64)| a.0 * b.0 + a.1 * b.1;
        for axis in [self.u, self.v, o.u, o.v] {
            let dist = dot(d, axis).abs();
            // Unit vectors are × 1024, so their dot products are × 1024².
            let ra = (self.hw * dot(self.u, axis).abs() + self.hd * dot(self.v, axis).abs()) / 1024;
            let rb = (o.hw * dot(o.u, axis).abs() + o.hd * dot(o.v, axis).abs()) / 1024;
            if dist + tol * 1024 >= ra + rb {
                return false;
            }
        }
        true
    }

    /// Distance from a point to the rectangle (0 inside).
    fn dist(&self, p: (i64, i64)) -> i64 {
        let d = (p.0 - self.c.0, p.1 - self.c.1);
        let du = ((d.0 * self.u.0 + d.1 * self.u.1) / 1024).abs();
        let dv = ((d.0 * self.v.0 + d.1 * self.v.1) / 1024).abs();
        let (eu, ev) = ((du - self.hw).max(0), (dv - self.hd).max(0));
        (eu * eu + ev * ev).isqrt()
    }

    /// Point in local coordinates (along u, along v), decimetres.
    fn local(&self, p: (i64, i64)) -> (i64, i64) {
        let d = (p.0 - self.c.0, p.1 - self.c.1);
        (
            (d.0 * self.u.0 + d.1 * self.u.1) / 1024,
            (d.0 * self.v.0 + d.1 * self.v.1) / 1024,
        )
    }

    /// Squared distance from a segment to the rectangle (0 if they touch).
    fn dist2_segment(&self, a: (i64, i64), b: (i64, i64)) -> i64 {
        let (la, lb) = (self.local(a), self.local(b));
        let box_d2 = |p: (i64, i64)| {
            let (eu, ev) = ((p.0.abs() - self.hw).max(0), (p.1.abs() - self.hd).max(0));
            eu * eu + ev * ev
        };
        let (da, db) = (box_d2(la), box_d2(lb));
        if da == 0 || db == 0 {
            return 0;
        }
        let k = [
            (-self.hw, -self.hd),
            (self.hw, -self.hd),
            (self.hw, self.hd),
            (-self.hw, self.hd),
        ];
        for i in 0..4 {
            if crossing(la, lb, k[i], k[(i + 1) % 4]).is_some() {
                return 0;
            }
        }
        k.iter()
            .map(|&c| dist2(project(la, lb, c), c))
            .chain([da, db])
            .min()
            .unwrap_or(0)
    }

    fn corners(&self) -> [(i64, i64); 4] {
        let f = |su: i64, sv: i64| {
            (
                self.c.0 + (su * self.hw * self.u.0 + sv * self.hd * self.v.0) / 1024,
                self.c.1 + (su * self.hw * self.u.1 + sv * self.hd * self.v.1) / 1024,
            )
        };
        [f(-1, -1), f(1, -1), f(1, 1), f(-1, 1)]
    }
}

/// Building land sampled once per cell of `DRY_CELL_DM`: plot corners of
/// neighbouring candidates fall into the same cells again and again.
const DRY_CELL_DM: i64 = 30;

struct DryCache {
    x0: i64,
    y0: i64,
    n: i64,
    /// 0 unknown, 1 dry, 2 wet.
    cells: Vec<u8>,
}

impl DryCache {
    fn new(cx: i64, cy: i64, half: i64) -> Self {
        let n = 2 * half / DRY_CELL_DM + 1;
        DryCache {
            x0: cx - half,
            y0: cy - half,
            n,
            cells: vec![0; (n * n) as usize],
        }
    }

    fn dry(&mut self, b: &Builder<'_, '_>, (x, y): (i64, i64)) -> bool {
        let (i, j) = (
            (x - self.x0).div_euclid(DRY_CELL_DM),
            (y - self.y0).div_euclid(DRY_CELL_DM),
        );
        if i < 0 || j < 0 || i >= self.n || j >= self.n {
            return b.dry((x, y));
        }
        let k = (j * self.n + i) as usize;
        if self.cells[k] == 0 {
            let centre = (
                self.x0 + i * DRY_CELL_DM + DRY_CELL_DM / 2,
                self.y0 + j * DRY_CELL_DM + DRY_CELL_DM / 2,
            );
            self.cells[k] = if b.dry(centre) { 1 } else { 2 };
        }
        self.cells[k] == 1
    }
}

/// Cut the frontage of every road into plots.
fn cut_plots(b: &mut Builder<'_, '_>, rng: &mut Rng, landmarks: u8) -> Vec<Plot> {
    let p = b.p;
    // Chains: runs of segments of one class through nodes with two roads.
    let mut degree = vec![0u32; b.nodes.len()];
    let mut adj: Vec<Vec<u32>> = vec![Vec::new(); b.nodes.len()];
    for (i, s) in b.segs.iter().enumerate() {
        degree[s.a as usize] += 1;
        degree[s.b as usize] += 1;
        adj[s.a as usize].push(i as u32);
        adj[s.b as usize].push(i as u32);
    }
    let mut used = vec![false; b.segs.len()];
    let mut chains: Vec<(Vec<u32>, Vec<u32>)> = Vec::new(); // nodes, segments
    for start in 0..b.segs.len() {
        if used[start] || b.segs[start].bridge {
            continue;
        }
        used[start] = true;
        let class = b.segs[start].class;
        let mut nodes = vec![b.segs[start].a, b.segs[start].b];
        let mut segs = vec![start as u32];
        for forward in [true, false] {
            loop {
                let end = if forward {
                    *nodes.last().unwrap()
                } else {
                    nodes[0]
                };
                if degree[end as usize] != 2 {
                    break;
                }
                let Some(&next) = adj[end as usize].iter().find(|&&s| {
                    !used[s as usize]
                        && b.segs[s as usize].class == class
                        && !b.segs[s as usize].bridge
                }) else {
                    break;
                };
                used[next as usize] = true;
                let s = b.segs[next as usize];
                let other = if s.a == end { s.b } else { s.a };
                if forward {
                    nodes.push(other);
                    segs.push(next);
                } else {
                    nodes.insert(0, other);
                    segs.insert(0, next);
                }
            }
        }
        chains.push((nodes, segs));
    }

    let mut plots: Vec<Plot> = Vec::new();

    let half = b.radius * 3 / 2 + 1000;
    let mut pl = Placer {
        grid: Grid::new(b.cx, b.cy, half, 300),
        rects: Vec::new(),
        near: Vec::new(),
        near_segs: Vec::new(),
        dry: DryCache::new(b.cx, b.cy, half),
        tol: 3,
    };

    // Landmarks first: large plots around the square, facing it.
    if let Some(sq) = b.square {
        let street = i64::from(CityStreets::width_dm(p, RoadClass::Street));
        let (w, d) = p.centre.landmark_plot_m;
        let (w, d) = (i64::from(w) * 10, i64::from(d) * 10);
        let ring = i64::from(sq.radius_dm) + street / 2;
        let dist = ring + street / 2 + d / 2;
        let c0 = (i64::from(sq.x_dm), i64::from(sq.y_dm));
        let mut placed = 0;
        // Facing the square, stepping back a little where the main roads
        // leave no room right at the ring.
        for k in 0..96 {
            if placed >= landmarks {
                break;
            }
            let (a, back) = (k % 24 * 15, k / 24 * LANDMARK_STEP_BACK_DM);
            let out = dir(a);
            let dist = dist + back;
            let rect = Rect {
                c: (c0.0 + out.0 * dist / 1024, c0.1 + out.1 * dist / 1024),
                u: dir(a + 90),
                v: out,
                hw: w / 2,
                hd: d / 2,
            };
            if !pl.fits(b, &rect, None) {
                continue;
            }
            let front = (c0.0 + out.0 * ring / 1024, c0.1 + out.1 * ring / 1024);
            let segment = (0..b.segs.len())
                .min_by_key(|&i| {
                    let s = b.segs[i];
                    let (pa, pb) = (b.nodes[s.a as usize], b.nodes[s.b as usize]);
                    (dist2(project(pa, pb, front), front), i)
                })
                .unwrap_or(0) as u32;
            // The yard behind a house of the centre is the margin all round.
            let margin = i64::from(p.centre.plots.back_min_m) * 10;
            let id = plots.len() as u32;
            pl.add(id, rect);
            plots.push(Plot {
                x_dm: rect.c.0 as i32,
                y_dm: rect.c.1 as i32,
                front_deg: ((a + 180) % 360) as u16,
                width_dm: w as u32,
                depth_dm: d as u32,
                front_dm: margin as u32,
                house_max_dm: ((w - 2 * margin) as u32, (d - 2 * margin) as u32),
                house_side: 0,
                attached: false,
                corner: false,
                landmark: true,
                left: None,
                right: None,
                open_left: false,
                open_right: false,
                central: true,
                segment,
                stage: 0,
                building: None,
                house: None,
            });
            placed += 1;
        }
    }
    for (nodes, segs) in &chains {
        let class = b.segs[segs[0] as usize].class;
        let road_half = i64::from(CityStreets::width_dm(p, class)) / 2;
        let points: Vec<(i64, i64)> = nodes.iter().map(|&n| b.nodes[n as usize]).collect();
        let lens: Vec<i64> = points
            .windows(2)
            .map(|w| dist2(w[0], w[1]).isqrt())
            .collect();
        let total: i64 = lens.iter().sum();
        let headings: Vec<i64> = points
            .windows(2)
            .map(|w| angle_of(w[1].0 - w[0].0, w[1].1 - w[0].1))
            .collect();
        let chain = Chain {
            points: &points,
            lens: &lens,
            headings: &headings,
        };
        let (first, last) = (nodes[0], *nodes.last().expect("chains have nodes"));
        let n = points.len();
        let start_dir = (points[1].0 - points[0].0, points[1].1 - points[0].1);
        let end_dir = (
            points[n - 1].0 - points[n - 2].0,
            points[n - 1].1 - points[n - 2].1,
        );
        for side in [-1i64, 1] {
            // A row stops at a road that joins on its own side, and at a
            // dead end; a road joining across the street lets it run on.
            let closes = |node: u32, d: (i64, i64), own: u32| {
                degree[node as usize] == 1
                    || adj[node as usize].iter().any(|&si| {
                        if si == own {
                            return false;
                        }
                        let sg = b.segs[si as usize];
                        let other = if sg.a == node { sg.b } else { sg.a };
                        let (o, c) = (b.nodes[other as usize], b.nodes[node as usize]);
                        let r = (o.0 - c.0, o.1 - c.1);
                        let cr = d.0 * r.1 - d.1 * r.0;
                        // Right of travel is a negative cross product.
                        let on_side = if side == 1 { cr < 0 } else { cr > 0 };
                        let (dd, rr) = (d.0 * d.0 + d.1 * d.1, r.0 * r.0 + r.1 * r.1);
                        on_side && 4 * cr * cr > dd * rr
                    })
            };
            let start_closed = closes(first, start_dir, segs[0]);
            let end_closed = closes(last, end_dir, *segs.last().expect("chains have segments"));
            let mut cur = Cursor { i: 0, acc: 0 };
            let mut s = 0;
            let mut pair_next = false;
            let mut miss = 0;
            // Plot placed just before in this row; None after a gap.
            let mut run_prev: Option<u32> = None;
            let mut run_start = 0;
            let mut corner_failed = false;
            while s < total {
                let (at, _, _) = cur.at(&points, &lens, s);
                let central = b.dist_to_centre(at) < b.centre_radius;
                let style: &PlotStyle = if central { &p.centre.plots } else { &p.plots };
                let left = total - s;
                // Rows open and close with a corner house where a road
                // joins on their side; rows cut short elsewhere get one
                // when they end (below).
                let corner = style.attached
                    && style.corner_m > 0
                    && !corner_failed
                    && ((s == 0 && start_closed)
                        || (end_closed && left < i64::from(style.corner_m) * 10 + 60));
                let width = if corner {
                    i64::from(style.corner_m) * 10
                } else {
                    i64::from(style.widths_m[rng.below(style.widths_m.len() as u64) as usize]) * 10
                };
                if width > left && corner {
                    // No room for a corner house: try a plain one.
                    corner_failed = true;
                    continue;
                }
                // Near the end, the widest plot that still fits: plot widths
                // stay those of the style, so row houses fill them exactly.
                let width = if width > left {
                    match style
                        .widths_m
                        .iter()
                        .map(|&w| i64::from(w) * 10)
                        .filter(|&w| w <= left)
                        .max()
                    {
                        Some(w) => w,
                        None => break,
                    }
                } else {
                    width
                };
                let depth = i64::from(style.depth_m) * 10;
                let (rect, back_deg, seg_i) =
                    frontage(&chain, &mut cur, side, road_half, s, width, depth);
                // On a bend the yards of row neighbours meet at an angle;
                // their back corners may overlap.
                let skip = run_prev.filter(|_| style.attached);
                if pl.fits(b, &rect, skip) {
                    let (front_lo, front_hi) = style.front_m;
                    let front = (i64::from(front_lo)
                        + rng.below(u64::from(front_hi - front_lo) + 1) as i64)
                        * 10;
                    let side_min = i64::from(style.side_min_m) * 10;
                    let pair_here = pair_next;
                    pair_next = false;
                    let house_side = if style.attached {
                        0
                    } else if pair_here {
                        // Second house of a pair leans back to the first.
                        -1
                    } else if rng.below(1000) < u64::from(style.pair_permille) {
                        pair_next = true;
                        1
                    } else {
                        0
                    };
                    let max_w = if style.attached {
                        width
                    } else if house_side == 0 {
                        width - 2 * side_min
                    } else {
                        width - side_min
                    };
                    let max_d = depth - front - i64::from(style.back_min_m) * 10;
                    let id = plots.len() as u32;
                    let c = rect.c;
                    pl.add(id, rect);
                    plots.push(Plot {
                        x_dm: c.0 as i32,
                        y_dm: c.1 as i32,
                        front_deg: (back_deg + 180).rem_euclid(360) as u16,
                        width_dm: width as u32,
                        depth_dm: depth as u32,
                        front_dm: front as u32,
                        house_max_dm: (max_w.max(0) as u32, max_d.max(0) as u32),
                        house_side,
                        attached: style.attached,
                        corner,
                        landmark: false,
                        left: None,
                        right: None,
                        open_left: false,
                        open_right: false,
                        central,
                        segment: segs[seg_i.min(segs.len() - 1)],
                        stage: 0,
                        building: None,
                        house: None,
                    });
                    run_prev = Some(id);
                    run_start = s;
                    corner_failed = false;
                    s += width;
                    miss = 0;
                } else if corner && !corner_failed {
                    // A corner house does not fit here: try a plain one.
                    corner_failed = true;
                } else {
                    // The row ends here: close it with a corner house where
                    // the last plot can grow to one.
                    if let Some(last) = run_prev.filter(|&i| {
                        let p = &plots[i as usize];
                        p.attached && !p.corner && style.corner_m > 0
                    }) {
                        let cw = i64::from(style.corner_m) * 10;
                        if run_start + cw <= total {
                            let (rect, _, seg_i) =
                                frontage(&chain, &mut cur, side, road_half, run_start, cw, depth);
                            if pl.fits(b, &rect, Some(last)) {
                                pl.replace(last, rect);
                                let p = &mut plots[last as usize];
                                p.x_dm = rect.c.0 as i32;
                                p.y_dm = rect.c.1 as i32;
                                p.width_dm = cw as u32;
                                p.house_max_dm.0 = cw as u32;
                                p.corner = true;
                                p.segment = segs[seg_i.min(segs.len() - 1)];
                                s = run_start + cw;
                            }
                        }
                    }
                    // Behind a junction or a bend the next fit is usually
                    // a few metres on: search finely first, then coarser.
                    pair_next = false;
                    run_prev = None;
                    corner_failed = false;
                    s += 20 << miss.min(2);
                    miss += 1;
                }
            }
        }
    }
    link_rows(&mut plots, &pl);
    plots
}

/// Link attached plots that stand wall to wall, also across junctions where
/// a road joins on the other side: a plot's front left corner meets the
/// front right corner of its left neighbour.
fn link_rows(plots: &mut [Plot], pl: &Placer) {
    // Front corners seen from the road: left and right.
    let fronts: Vec<((i64, i64), (i64, i64))> = pl
        .rects
        .iter()
        .map(|r| {
            // Facing the plot from the road, its right is clockwise from
            // the back direction: v rotated by +90° compass.
            let right = (r.v.1, -r.v.0);
            let f = |su: i64| {
                (
                    r.c.0 + (su * r.hw * right.0 - r.hd * r.v.0) / 1024,
                    r.c.1 + (su * r.hw * right.1 - r.hd * r.v.1) / 1024,
                )
            };
            (f(-1), f(1))
        })
        .collect();
    let mut grid = Grid::new(0, 0, 0, 1);
    if let (Some(x0), Some(x1), Some(y0), Some(y1)) = (
        fronts.iter().map(|f| f.0.0).min(),
        fronts.iter().map(|f| f.0.0).max(),
        fronts.iter().map(|f| f.0.1).min(),
        fronts.iter().map(|f| f.0.1).max(),
    ) {
        let half = (x1 - x0).max(y1 - y0) / 2 + 100;
        grid = Grid::new((x0 + x1) / 2, (y0 + y1) / 2, half, 200);
    }
    for (i, f) in fronts.iter().enumerate() {
        if plots[i].attached {
            grid.insert(i as u32, f.0.0, f.0.1, f.0.0, f.0.1);
        }
    }
    let mut near = Vec::new();
    for i in 0..plots.len() {
        if !plots[i].attached {
            continue;
        }
        let r = fronts[i].1;
        grid.query(
            r.0 - ROW_JOIN_DM,
            r.1 - ROW_JOIN_DM,
            r.0 + ROW_JOIN_DM,
            r.1 + ROW_JOIN_DM,
            &mut near,
        );
        // Nearest front-left corner of another plot that meets this
        // front-right corner: that plot is the right neighbour.
        if let Some(&j) = near
            .iter()
            .filter(|&&j| j as usize != i && plots[j as usize].left.is_none())
            .filter(|&&j| dist2(fronts[j as usize].0, r) <= ROW_JOIN_DM * ROW_JOIN_DM)
            .min_by_key(|&&j| (dist2(fronts[j as usize].0, r), j))
        {
            plots[i].right = Some(j);
            plots[j as usize].left = Some(i as u32);
        }
    }
}

/// Plots laid out so far, with the lookups that test a new one.
struct Placer {
    grid: Grid,
    rects: Vec<Rect>,
    near: Vec<u32>,
    near_segs: Vec<u32>,
    dry: DryCache,
    /// Overlap tolerance, decimetres.
    tol: i64,
}

impl Placer {
    fn add(&mut self, id: u32, rect: Rect) {
        self.index(id, &rect);
        self.rects.push(rect);
    }

    fn replace(&mut self, id: u32, rect: Rect) {
        self.index(id, &rect);
        self.rects[id as usize] = rect;
    }

    fn index(&mut self, id: u32, rect: &Rect) {
        let ext = rect.hw + rect.hd;
        let c = rect.c;
        self.grid
            .insert(id, c.0 - ext, c.1 - ext, c.0 + ext, c.1 + ext);
    }

    /// The plot is within reach, clear of the square, parks, other plots
    /// (except `skip`), roads and water.
    fn fits(&mut self, b: &Builder<'_, '_>, rect: &Rect, skip: Option<u32>) -> bool {
        let tol = self.tol;
        let ext = rect.hw + rect.hd;
        let (x0, y0, x1, y1) = (
            rect.c.0 - ext,
            rect.c.1 - ext,
            rect.c.0 + ext,
            rect.c.1 + ext,
        );
        let reach = b.radius * 3 / 2;
        if dist2(rect.c, (b.cx, b.cy)) > reach * reach {
            return false;
        }
        if let Some(sq) = b.square {
            let c = (i64::from(sq.x_dm), i64::from(sq.y_dm));
            if rect.dist(c) < i64::from(sq.radius_dm) {
                return false;
            }
        }
        if b.parks
            .iter()
            .any(|k| rect.dist((i64::from(k.x_dm), i64::from(k.y_dm))) < i64::from(k.radius_dm))
        {
            return false;
        }
        self.grid.query(x0, y0, x1, y1, &mut self.near);
        if self
            .near
            .iter()
            .any(|&i| Some(i) != skip && self.rects[i as usize].overlaps(rect, tol))
        {
            return false;
        }
        // Roads: keep half their width clear of the plot.
        let widest = i64::from(CityStreets::width_dm(b.p, RoadClass::Main)) / 2;
        b.grid.query(
            x0 - widest,
            y0 - widest,
            x1 + widest,
            y1 + widest,
            &mut self.near_segs,
        );
        for &s in self.near_segs.iter() {
            let seg = b.segs[s as usize];
            let half = i64::from(CityStreets::width_dm(b.p, seg.class)) / 2 - tol;
            let (pa, pb) = (b.nodes[seg.a as usize], b.nodes[seg.b as usize]);
            // Cheap box test first: most segments of the cells are far away.
            if pa.0.max(pb.0) + half < x0
                || pa.0.min(pb.0) - half > x1
                || pa.1.max(pb.1) + half < y0
                || pa.1.min(pb.1) - half > y1
            {
                continue;
            }
            if half > 0 && rect.dist2_segment(pa, pb) < half * half {
                return false;
            }
        }
        let mut pts = rect.corners().to_vec();
        pts.push(rect.c);
        pts.iter().all(|&q| self.dry.dry(b, q))
    }
}

/// A chain of road segments for cutting plots along it.
struct Chain<'c> {
    points: &'c [(i64, i64)],
    lens: &'c [i64],
    /// Compass heading of each segment.
    headings: &'c [i64],
}

/// Plot rectangle of `width` from arc length `s0` on one side of a chain,
/// with the heading away from the road and the segment it fronts.
fn frontage(
    ch: &Chain<'_>,
    cur: &mut Cursor,
    side: i64,
    road_half: i64,
    s0: i64,
    width: i64,
    depth: i64,
) -> (Rect, i64, usize) {
    let (mid, _, seg_i) = cur.at(ch.points, ch.lens, s0 + width / 2);
    let along_deg = ch.headings[seg_i];
    // Away from the road: right of travel for side 1, left for -1.
    let back_deg = along_deg + side * 90;
    let v = dir(back_deg);
    let u = if side == 1 {
        dir(along_deg)
    } else {
        dir(along_deg + 180)
    };
    let off = road_half + depth / 2;
    let rect = Rect {
        c: (mid.0 + v.0 * off / 1024, mid.1 + v.1 * off / 1024),
        u,
        v,
        hw: width / 2,
        hd: depth / 2,
    };
    (rect, back_deg, seg_i)
}

/// Mark the exposed side walls of attached houses: where the neighbouring
/// plot of the row is missing or still empty. The renderer closes them.
pub fn mark_row_ends(streets: &mut CityStreets) {
    let built: Vec<bool> = streets.plots.iter().map(|p| p.building.is_some()).collect();
    let open = |n: Option<u32>| n.is_none_or(|i| !built[i as usize]);
    for i in 0..streets.plots.len() {
        let p = streets.plots[i];
        let attached = p.attached && built[i];
        streets.plots[i].open_left = attached && open(p.left);
        streets.plots[i].open_right = attached && open(p.right);
    }
}

/// Put a house of `size_dm` (width, depth) on a free plot.
pub fn place_house(plot: &mut Plot, size_dm: (u32, u32)) -> House {
    let (w, d) = (i64::from(size_dm.0), i64::from(size_dm.1));
    let back = dir(i64::from(plot.front_deg) + 180);
    let along = dir(i64::from(plot.front_deg) - 90 + 180);
    // Local: u to the right seen from the road, v from the front edge back.
    let shift_u = i64::from(plot.house_side) * (i64::from(plot.width_dm) - w) / 2;
    let v = i64::from(plot.front_dm) + d / 2 - i64::from(plot.depth_dm) / 2;
    let x = i64::from(plot.x_dm) + (back.0 * v + along.0 * shift_u) / 1024;
    let y = i64::from(plot.y_dm) + (back.1 * v + along.1 * shift_u) / 1024;
    let house = House {
        x_dm: x as i32,
        y_dm: y as i32,
        width_dm: w as u32,
        depth_dm: d as u32,
    };
    plot.house = Some(house);
    house
}
