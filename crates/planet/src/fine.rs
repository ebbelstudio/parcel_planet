//! Fine terrain of one city chart.
//!
//! The coarse planet knows a height, a water level and a river flag per cell
//! of about two kilometres. This module turns the cells around a city into
//! ground a town can be built on: a shore line with bays, beaches and
//! cliffs, lakes with a level surface, hills, and rivers that run in a bed
//! cut into a valley floor with their own water surface.
//!
//! Everything is a pure function of the world and the chart, in integers.
//! Heights are decimetres above sea level, chart coordinates decimetres.

use crate::chart::Chart;
use crate::cube::{NONE, length, normalize, sub};
use crate::generate::{Biome, World, ring};
use crate::noise::value3_at;
use crate::rng::splitmix64;
use crate::site::{ChartPos, Ground, GroundSample, RiverCourse, SiteGround};
use grid::GridPos;
use std::sync::OnceLock;

/// Fixed-point one of the blend fields.
const ONE: i64 = 1024;
pub const NO_LAKE: i32 = i32::MIN;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FineParams {
    /// Half the side of the square the chart covers; farther out the edge
    /// values repeat.
    pub half_m: i64,
    /// Spacing of the nodes that carry the coarse fields.
    pub node_m: i64,
    /// Hills: lattice spacing and height of the large and the small ones.
    pub hill_cell_m: i64,
    pub hill_amp_dm: i64,
    pub bump_cell_m: i64,
    pub bump_amp_dm: i64,
    /// Bays and headlands: lattice spacing and how far the shore swings, in
    /// thousandths of the way from a land cell to a sea cell.
    pub coast_cell_m: i64,
    pub coast_swing_permille: i64,
    /// Share of that way over which the land rises from the shore.
    pub shore_band_permille: i64,
    /// Lowest land behind the shore band.
    pub land_min_dm: i64,
    /// Land lower than the first ends in a beach, higher than the second in
    /// a cliff.
    pub beach_below_dm: i64,
    pub cliff_above_dm: i64,
    /// Deepest sea floor on a chart.
    pub sea_depth_max_dm: i64,
    pub lake_depth_dm: i64,
    /// Banks stand this high above the water.
    pub freeboard_dm: i64,
    /// Land this close above the water counts as shore.
    pub shore_kind_dm: i64,
    /// The town centre keeps dry ground within this radius.
    pub centre_pad_m: i64,
    /// River width per square root of the flow, in thousandths of a
    /// decimetre, and its limits.
    pub river_width_permille: i64,
    pub river_width_dm: (i64, i64),
    /// River depth in thousandths of the width, and its limits.
    pub river_depth_permille: i64,
    pub river_depth_dm: (i64, i64),
    /// The water lies this far below the valley floor.
    pub river_incision_dm: i64,
    /// Sloping bank beside the water and the slope up to the valley floor.
    pub bank_m: i64,
    pub bank_slope_m: i64,
    /// Hills start this far from the river.
    pub valley_m: i64,
    /// River bends: how far a river leaves the cell centres, in thousandths
    /// of the cell spacing.
    pub river_jitter_permille: i64,
}

impl Default for FineParams {
    fn default() -> Self {
        FineParams {
            half_m: 8_000,
            node_m: 128,
            hill_cell_m: 1_500,
            hill_amp_dm: 400,
            bump_cell_m: 120,
            bump_amp_dm: 30,
            coast_cell_m: 900,
            coast_swing_permille: 300,
            shore_band_permille: 450,
            land_min_dm: 20,
            beach_below_dm: 80,
            cliff_above_dm: 800,
            sea_depth_max_dm: 400,
            lake_depth_dm: 40,
            freeboard_dm: 6,
            shore_kind_dm: 8,
            centre_pad_m: 1_500,
            river_width_permille: 1_100,
            river_width_dm: (60, 1_200),
            river_depth_permille: 50,
            river_depth_dm: (8, 50),
            river_incision_dm: 12,
            bank_m: 8,
            bank_slope_m: 30,
            valley_m: 400,
            river_jitter_permille: 300,
        }
    }
}

/// Ground at one point, with what the caller needs to dress it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub height_dm: i32,
    pub ground: Ground,
    /// Water surface over river and standing water.
    pub water_dm: Option<i32>,
    /// Height of the hills at this point around their mean; rock and snow
    /// follow it.
    pub relief_dm: i32,
}

/// One straight piece of a river with its values at both ends.
#[derive(Clone, Copy, Debug)]
struct Seg {
    a: (i64, i64),
    b: (i64, i64),
    width: (i64, i64),
    depth: (i64, i64),
    water: (i64, i64),
}

/// River at the nearest point of its centre line.
struct Near {
    dist: i64,
    width: i64,
    depth: i64,
    water: i64,
}

/// Cells of the shore distance raster and of one tile of it.
const SHORE_CELL_DM: i64 = 320;
const TILE: i64 = 32;
/// Distances beyond this many raster cells are not told apart.
const HALO: i64 = 16;

pub struct Fine {
    pub chart: Chart,
    /// The chart's origin in space and every node relative to it, in
    /// decimetres: between the nodes the sphere is as good as flat (it
    /// bulges by millimetres), so points in space are read from these.
    centre: [i64; 3],
    points: Vec<[i32; 3]>,
    pub params: FineParams,
    seed: u64,
    half: i64,
    step: i64,
    /// Nodes per side.
    n: i64,
    /// Chart coordinate of node 0.
    origin: i64,
    /// Land (+) or sea (-), scale `ONE`.
    sign: Vec<i32>,
    land: Vec<i32>,
    depth: Vec<i32>,
    /// Lake (+) or not (-), scale `ONE`, and the level of the nearest lake.
    lake: Vec<i32>,
    level: Vec<i32>,
    segs: Vec<Seg>,
    /// Segment indices per bucket of `bucket` decimetres.
    buckets: Vec<Vec<u32>>,
    bucket: i64,
    bn: i64,
    courses: Vec<RiverCourse>,
    tiles: Vec<OnceLock<Vec<i32>>>,
    tn: i64,
}

fn smooth(t: i64) -> i64 {
    let t = t.clamp(0, ONE);
    t * t * (3 * ONE - 2 * t) / (ONE * ONE)
}

fn lerp(a: i64, b: i64, t: i64) -> i64 {
    a + (b - a) * t / ONE
}

/// The planet's coarse values at a point, weighted over the cells around it.
#[derive(Clone, Copy, Debug)]
pub struct Coarse {
    /// Land (+) or sea (-), scale `ONE`.
    pub sign: i64,
    /// Mean height of the land cells and mean depth of the sea cells.
    pub land_dm: i64,
    pub depth_dm: i64,
    /// Lake (+) or not (-), scale `ONE`, and the level of the nearest lake
    /// (`NO_LAKE` without one).
    pub lake: i64,
    pub level: i32,
    /// Cell that contains the point.
    pub cell: u32,
}

/// Coarse values at a direction from the planet's centre (length `UNIT`).
/// `near` is scratch space; `weigh` sees every land cell with its weight.
pub fn coarse_at(
    world: &World,
    v: [i64; 3],
    sea_depth_max_dm: i64,
    near: &mut Vec<u32>,
    mut weigh: impl FnMut(usize, i64),
) -> Coarse {
    let grid = &world.grid;
    let c0 = grid.cell_of(v) as usize;
    near.clear();
    near.push(c0 as u32);
    for k in 0..8 {
        let a = grid.nbr[c0][k];
        if a == NONE {
            continue;
        }
        near.push(a);
        near.extend(grid.nbr[a as usize].iter().filter(|&&b| b != NONE));
    }
    near.sort_unstable();
    near.dedup();
    let sp = length(sub(grid.dirs[grid.nbr[c0][0] as usize], grid.dirs[c0]));
    let r2 = 4 * sp * sp;
    let (mut w_all, mut w_land, mut w_sea) = (0i64, 0i64, 0i64);
    let (mut s, mut land, mut depth, mut lake) = (0i64, 0i64, 0i64, 0i64);
    let mut level = (0i64, NO_LAKE);
    for &c in near.iter() {
        let c = c as usize;
        let d = sub(v, grid.dirs[c]);
        let d2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        if d2 >= r2 {
            continue;
        }
        let q = (r2 - d2) * ONE / r2;
        let w = q * q / ONE + 1;
        w_all += w;
        let h = i64::from(world.height_dm[c]);
        // A lake that is not below sea level lies in the land.
        let sink_lake = world.biome[c] == Biome::Lake && h > 0;
        if h > 0 {
            s += w;
            w_land += w;
            land += w * i64::from(world.surface_dm[c]);
            weigh(c, w);
        } else {
            s -= w;
            w_sea += w;
            depth += w * (-h).min(sea_depth_max_dm);
        }
        if sink_lake {
            lake += w;
            if w > level.0 {
                level = (w, world.surface_dm[c]);
            }
        } else {
            lake -= w;
        }
    }
    Coarse {
        sign: s * ONE / w_all,
        land_dm: if w_land > 0 { land / w_land } else { 0 },
        depth_dm: if w_sea > 0 { depth / w_sea } else { 0 },
        lake: lake * ONE / w_all,
        level: level.1,
        cell: c0 as u32,
    }
}

/// Seed of the fine noise fields of a world: the same for every chart and
/// for the globe, so hills and bays agree wherever they are read.
pub fn noise_seed(world: &World) -> u64 {
    splitmix64(world.seed ^ 0xF1_4E ^ u64::from(world.attempt) << 32)
}

/// How far the shore swings at a point in space, scale `ONE`.
pub fn swing(p: &FineParams, seed: u64, q: [i64; 3]) -> i64 {
    let cell = p.coast_cell_m * 10;
    let n = value3_at(seed ^ 11, q, cell) + value3_at(seed ^ 12, q, cell / 2) / 2;
    n * p.coast_swing_permille / 1500
}

/// The two noise fields of the hills at a point in space.
pub fn hill_noise(p: &FineParams, seed: u64, q: [i64; 3]) -> (i64, i64) {
    (
        value3_at(seed ^ 21, q, p.hill_cell_m * 10),
        value3_at(seed ^ 22, q, p.bump_cell_m * 10),
    )
}

/// Ground before any river bed is cut.
pub enum Base {
    /// Sea floor or lake.
    Water(Spot),
    Land {
        h: i64,
        shore: bool,
        relief: i64,
    },
}

/// Sea floor, lake or land with hills from the coarse values at a point.
/// `swing` moves the shore, `open` (scale `ONE`) is how far the hills may
/// rise here, `noise` gives the two hill fields when they are needed.
pub fn base(
    p: &FineParams,
    hill_amp_dm: i64,
    c: &Coarse,
    swing: i64,
    open: i64,
    noise: impl FnOnce() -> (i64, i64),
) -> Base {
    let s = c.sign + swing;
    let band = p.band();
    if s <= 0 {
        let t = (-s).min(band) * ONE / band;
        return Base::Water(Spot {
            height_dm: (-1 - c.depth_dm * smooth(t) / ONE) as i32,
            ground: Ground::Water,
            water_dm: Some(0),
            relief_dm: 0,
        });
    }
    let (hill, bump) = noise();
    let relief = hill * hill_amp_dm / ONE + bump * p.bump_amp_dm / ONE;
    let hills = (hill_amp_dm + p.bump_amp_dm + relief) * open / ONE;
    let mut h = (p.rise(s, c.land_dm) * (c.land_dm.max(p.land_min_dm) + hills) / ONE).max(1);
    let mut shore = s < band && h < p.shore_kind_dm;
    if c.level != NO_LAKE {
        let lake = c.lake + swing;
        let level = i64::from(c.level);
        if lake > 0 {
            let bed = level - 1 - p.lake_depth_dm * smooth(lake.min(band) * ONE / band) / ONE;
            return Base::Water(Spot {
                height_dm: h.min(bed) as i32,
                ground: Ground::Water,
                water_dm: Some(level as i32),
                relief_dm: 0,
            });
        }
        if lake > -band {
            // The shore rises from the water to the land around it.
            let t = smooth(-lake * ONE / band);
            h = level + (h.max(level + p.freeboard_dm) - level) * t / ONE;
            shore |= h < level + p.shore_kind_dm;
        }
    }
    Base::Land {
        h,
        shore,
        relief: relief * open / ONE,
    }
}

impl FineParams {
    fn band(&self) -> i64 {
        self.shore_band_permille * ONE / 1000
    }

    /// Share of its height the land has reached at this distance from the
    /// shore: low land rises like a beach, high land like a cliff.
    fn rise(&self, s: i64, land: i64) -> i64 {
        let t = s.min(self.band()) * ONE / self.band();
        let beach = smooth(t);
        let u = ONE - t;
        let cliff = ONE - u * u / ONE * u / ONE * u / ONE;
        let c = ((land - self.beach_below_dm) * ONE
            / (self.cliff_above_dm - self.beach_below_dm).max(1))
        .clamp(0, ONE);
        lerp(beach, cliff, c)
    }
}

impl Fine {
    /// Fine terrain around the centre of a coarse cell.
    pub fn at_cell(world: &World, cell: u32, params: &FineParams) -> Fine {
        let g = &world.build_grid;
        let origin = g.snap(
            g.locate_mm(world.grid.dirs[cell as usize]),
            grid::Step::Large,
        );
        Fine::new(world, origin, params)
    }

    /// Fine terrain around an origin on the building grid, usually that of
    /// a city. Chart points are offsets from it in grid decimetres.
    pub fn new(world: &World, origin: GridPos, params: &FineParams) -> Fine {
        let chart = Chart::new(&world.build_grid, origin);
        let centre = chart.on_sphere(ChartPos { x_dm: 0, y_dm: 0 });
        let cell = world.grid.cell_of(centre);
        let p = params.clone();
        let step = p.node_m * 10;
        let half = p.half_m * 10;
        let hn = half / step + 1;
        let n = 2 * hn + 1;
        let origin = -hn * step;
        let seed = noise_seed(world);
        let mut f = Fine {
            chart,
            centre,
            points: Vec::with_capacity((n * n) as usize),
            params: p,
            seed,
            half,
            step,
            n,
            origin,
            sign: Vec::with_capacity((n * n) as usize),
            land: Vec::with_capacity((n * n) as usize),
            depth: Vec::with_capacity((n * n) as usize),
            lake: Vec::with_capacity((n * n) as usize),
            level: Vec::with_capacity((n * n) as usize),
            segs: Vec::new(),
            buckets: Vec::new(),
            bucket: 2560,
            bn: 0,
            courses: Vec::new(),
            tiles: Vec::new(),
            tn: 0,
        };
        f.build_nodes(world);
        f.build_rivers(world, cell);
        let tn = (2 * half + TILE * SHORE_CELL_DM - 1) / (TILE * SHORE_CELL_DM);
        f.tn = tn;
        f.tiles = (0..tn * tn).map(|_| OnceLock::new()).collect();
        f
    }

    fn build_nodes(&mut self, world: &World) {
        let p = &self.params;
        let pad = p.centre_pad_m * 10;
        let mut near: Vec<u32> = Vec::with_capacity(81);
        for j in 0..self.n {
            for i in 0..self.n {
                let (x, y) = (self.origin + i * self.step, self.origin + j * self.step);
                let on = self.chart.on_sphere(ChartPos {
                    x_dm: x as i32,
                    y_dm: y as i32,
                });
                self.points
                    .push(std::array::from_fn(|k| (on[k] - self.centre[k]) as i32));
                let v = normalize(on);
                let c = coarse_at(world, v, p.sea_depth_max_dm, &mut near, |_, _| {});
                let mut s = c.sign;
                let mut lake = c.lake;
                // Dry ground under the town centre.
                let d2 = x * x + y * y;
                if d2 < pad * pad {
                    let q = (pad * pad - d2) * ONE / (pad * pad);
                    let lift = 900 * q / ONE * q / ONE;
                    s = s.max(lift);
                    lake = lake.min(-lift);
                }
                self.sign.push(s as i32);
                self.land.push(c.land_dm as i32);
                self.depth.push(c.depth_dm as i32);
                self.lake.push(lake as i32);
                self.level.push(c.level);
            }
        }
    }

    fn clamp(&self, at: ChartPos) -> (i64, i64) {
        (
            i64::from(at.x_dm).clamp(-self.half, self.half),
            i64::from(at.y_dm).clamp(-self.half, self.half),
        )
    }

    /// Coarse fields at a point: sign, land height, sea depth, lake sign and
    /// lake level.
    fn fields(&self, x: i64, y: i64) -> (i64, i64, i64, i64, i32) {
        let (fx, fy) = (x - self.origin, y - self.origin);
        let i = (fx / self.step).clamp(0, self.n - 2);
        let j = (fy / self.step).clamp(0, self.n - 2);
        let (u, v) = (fx - i * self.step, fy - j * self.step);
        let k = (j * self.n + i) as usize;
        let n = self.n as usize;
        let st = self.step;
        let bil = |f: &[i32]| {
            let (a, b, c, d) = (
                i64::from(f[k]),
                i64::from(f[k + 1]),
                i64::from(f[k + n]),
                i64::from(f[k + n + 1]),
            );
            let top = a * (st - u) + b * u;
            let bottom = c * (st - u) + d * u;
            (top * (st - v) + bottom * v) / (st * st)
        };
        let nearest = k + usize::from(2 * u >= st) + if 2 * v >= st { n } else { 0 };
        (
            bil(&self.sign),
            bil(&self.land),
            bil(&self.depth),
            bil(&self.lake),
            self.level[nearest],
        )
    }

    /// Point of the chart in space, decimetres from the planet's centre:
    /// the place the noise is read at.
    fn space(&self, x: i64, y: i64) -> [i64; 3] {
        let (fx, fy) = (x - self.origin, y - self.origin);
        let i = (fx / self.step).clamp(0, self.n - 2);
        let j = (fy / self.step).clamp(0, self.n - 2);
        let (u, v) = (fx - i * self.step, fy - j * self.step);
        let k = (j * self.n + i) as usize;
        let n = self.n as usize;
        let st = self.step;
        std::array::from_fn(|c| {
            let at = |k: usize| i64::from(self.points[k][c]);
            let top = at(k) * (st - u) + at(k + 1) * u;
            let bottom = at(k + n) * (st - u) + at(k + n + 1) * u;
            self.centre[c] + (top * (st - v) + bottom * v) / (st * st)
        })
    }

    fn swing(&self, q: [i64; 3]) -> i64 {
        swing(&self.params, self.seed, q)
    }

    /// Standing water: positive on land, zero or negative in the sea or a
    /// lake. Scale `ONE` is the way from a land cell to a water cell.
    pub fn margin(&self, at: ChartPos) -> i64 {
        let (x, y) = self.clamp(at);
        let (s, _, _, lake, level) = self.fields(x, y);
        let swing = self.swing(self.space(x, y));
        let sea = s + swing;
        if level == NO_LAKE {
            sea
        } else {
            sea.min(-(lake + swing))
        }
    }

    /// Sea or lake at this point.
    pub fn is_water(&self, at: ChartPos) -> bool {
        self.margin(at) <= 0
    }

    /// Open sea at this point, not a lake.
    pub fn is_sea(&self, at: ChartPos) -> bool {
        let (x, y) = self.clamp(at);
        self.fields(x, y).0 + self.swing(self.space(x, y)) <= 0
    }

    /// Height of the land from the coarse fields alone, without hills,
    /// lakes and rivers; 0 in the sea.
    fn plain(&self, x: i64, y: i64) -> i64 {
        let (s, land, _, _, _) = self.fields(x, y);
        let s = s + self.swing(self.space(x, y));
        if s <= 0 {
            return 0;
        }
        self.params.rise(s, land) * land.max(self.params.land_min_dm) / ONE
    }

    /// Ground at a point of the chart.
    pub fn spot(&self, at: ChartPos) -> Spot {
        let p = &self.params;
        let (x, y) = self.clamp(at);
        let (sign, land_dm, depth_dm, lake, level) = self.fields(x, y);
        let coarse = Coarse {
            sign,
            land_dm,
            depth_dm,
            lake,
            level,
            cell: NONE,
        };
        let q = self.space(x, y);
        let river = self.nearest(x, y);
        // Hills keep away from rivers: the valley floor is level.
        let open = river.as_ref().map_or(ONE, |r| {
            smooth((r.dist - r.width / 2 - p.bank_m * 10) * ONE / (p.valley_m * 10))
        });
        let (mut h, shore, relief) =
            match base(p, p.hill_amp_dm, &coarse, self.swing(q), open, || {
                hill_noise(p, self.seed, q)
            }) {
                Base::Water(spot) => return spot,
                Base::Land { h, shore, relief } => (h, shore, relief),
            };

        let mut ground = if shore { Ground::Shore } else { Ground::Dry };
        let mut water = None;
        if let Some(r) = river {
            let inner = r.width / 2;
            let bank = inner + p.bank_m * 10;
            let floor = r.water + p.freeboard_dm;
            if r.dist <= bank {
                let profile = if r.dist <= inner * 6 / 10 {
                    r.water - r.depth
                } else if r.dist <= inner {
                    r.water - r.depth * (inner - r.dist) / (inner * 4 / 10).max(1)
                } else {
                    r.water + p.freeboard_dm * (r.dist - inner) / (p.bank_m * 10).max(1)
                };
                h = h.min(profile);
                ground = Ground::Shore;
            } else if h > floor {
                // The deeper the river has cut in, the wider its slopes.
                let wide = (4 * (h - floor)).clamp(p.bank_slope_m * 10, self.reach());
                let t = smooth((r.dist - bank) * ONE / wide.max(1));
                h = floor + (h - floor) * t / ONE;
            }
            if h < r.water {
                ground = Ground::River;
                water = Some(r.water as i32);
            }
        }
        Spot {
            height_dm: h as i32,
            ground,
            water_dm: water,
            relief_dm: relief as i32,
        }
    }

    /// River pieces as the city generator reads them.
    pub fn rivers(&self) -> &[RiverCourse] {
        &self.courses
    }

    fn bucket_of(&self, x: i64, y: i64) -> Option<usize> {
        let (i, j) = (
            (x + self.half).div_euclid(self.bucket),
            (y + self.half).div_euclid(self.bucket),
        );
        (i >= 0 && j >= 0 && i < self.bn && j < self.bn).then(|| (j * self.bn + i) as usize)
    }

    /// Nearest river within its reach, if any.
    fn nearest(&self, x: i64, y: i64) -> Option<Near> {
        let list = &self.buckets[self.bucket_of(x, y)?];
        let mut best: Option<(i64, i64, &Seg)> = None;
        for &i in list {
            let g = &self.segs[i as usize];
            let (dx, dy) = (g.b.0 - g.a.0, g.b.1 - g.a.1);
            let len2 = (dx * dx + dy * dy).max(1);
            let t = ((x - g.a.0) * dx + (y - g.a.1) * dy).clamp(0, len2);
            let (qx, qy) = (g.a.0 + dx * t / len2, g.a.1 + dy * t / len2);
            let d2 = (x - qx) * (x - qx) + (y - qy) * (y - qy);
            if best.is_none_or(|(b, _, _)| d2 < b) {
                best = Some((d2, t * ONE / len2, g));
            }
        }
        let (d2, t, g) = best?;
        let near = Near {
            dist: d2.isqrt(),
            width: lerp(g.width.0, g.width.1, t),
            depth: lerp(g.depth.0, g.depth.1, t),
            water: lerp(g.water.0, g.water.1, t),
        };
        (near.dist <= near.width / 2 + self.reach()).then_some(near)
    }

    /// How far beyond its water a river shapes the ground.
    fn reach(&self) -> i64 {
        let p = &self.params;
        (p.bank_m + p.valley_m.max(p.bank_slope_m)) * 10
    }

    fn build_rivers(&mut self, world: &World, centre: u32) {
        let grid = &world.grid;
        let p = self.params.clone();
        let spacing_m = grid.dist_m(centre, grid.nbr[centre as usize][0]).max(1);
        let rings = ((p.half_m + p.valley_m) / spacing_m + 3) as u32;
        let mut local: Vec<u32> = ring(grid, centre, rings).into_iter().map(|c| c.0).collect();
        local.sort_unstable();
        let is_local = |c: u32| local.binary_search(&c).is_ok();
        let sink_lake = |c: usize| world.biome[c] == Biome::Lake && world.height_dm[c] > 0;
        // Standing water a river can run into, with its level.
        let standing = |c: usize| {
            if sink_lake(c) {
                Some(i64::from(world.surface_dm[c]))
            } else if world.height_dm[c] <= 0 {
                Some(0)
            } else {
                None
            }
        };

        // Where the river passes each cell: off the centre, so that it bends.
        let node = |c: u32| -> Option<(i64, i64)> {
            let cu = c as usize;
            let (d, e, n) = (
                grid.dirs[cu],
                grid.dirs[grid.nbr[cu][0] as usize],
                grid.dirs[grid.nbr[cu][2] as usize],
            );
            let h = splitmix64(self.seed ^ 31 ^ u64::from(c) << 8);
            let j = p.river_jitter_permille;
            let (mut jx, mut jy) = (
                (h % 2001) as i64 * j / 1000 - j,
                ((h >> 20) % 2001) as i64 * j / 1000 - j,
            );
            if c == centre || standing(cu).is_some() {
                // Past the town centre, and straight into standing water.
                (jx, jy) = if c == centre {
                    (
                        if jx < 0 { -350 } else { 350 },
                        if jy < 0 { -350 } else { 350 },
                    )
                } else {
                    (0, 0)
                };
            }
            let v: [i64; 3] =
                std::array::from_fn(|k| d[k] + ((e[k] - d[k]) * jx + (n[k] - d[k]) * jy) / 1000);
            let at = self.chart.project(v);
            Some((i64::from(at.x_dm), i64::from(at.y_dm)))
        };

        let mut rivers: Vec<u32> = local
            .iter()
            .copied()
            .filter(|&c| world.river[c as usize])
            .collect();
        rivers.sort_by_key(|&c| (world.flow[c as usize], c));
        let slot = |c: u32| rivers.iter().position(|&r| r == c);
        // Water level per river cell: just below the valley floor, never
        // rising downstream, never below the water it runs into.
        let mut level: Vec<i64> = rivers
            .iter()
            .map(|&c| {
                let coarse = i64::from(world.surface_dm[c as usize]);
                // Past the edge the fine ground is not known: the river
                // keeps the level of the edge it comes from or goes to,
                // so that it does not fall off the chart.
                let here = node(c).map_or(coarse, |(x, y)| {
                    self.plain(
                        x.clamp(-self.half, self.half),
                        y.clamp(-self.half, self.half),
                    )
                });
                here - p.river_incision_dm
            })
            .collect();
        for &c in &local {
            let cu = c as usize;
            if let (true, Some(i)) = (sink_lake(cu), slot(world.downhill[cu])) {
                level[i] = level[i].min(i64::from(world.surface_dm[cu]));
            }
        }
        for i in 0..rivers.len() {
            if let Some(d) = slot(world.downhill[rivers[i] as usize]) {
                level[d] = level[d].min(level[i]);
            }
        }
        for i in (0..rivers.len()).rev() {
            let d = world.downhill[rivers[i] as usize];
            let below = if d == NONE {
                Some(0)
            } else {
                standing(d as usize).or_else(|| slot(d).map(|k| level[k]))
            };
            if let Some(b) = below {
                level[i] = level[i].max(b);
            }
        }
        let width = |c: u32| {
            (i64::from(world.flow[c as usize]).isqrt() * p.river_width_permille / 1000)
                .clamp(p.river_width_dm.0, p.river_width_dm.1)
        };
        let depth = |w: i64| {
            (w * p.river_depth_permille / 1000).clamp(p.river_depth_dm.0, p.river_depth_dm.1)
        };
        // Upstream neighbour with the most water, per river cell.
        let mut main: Vec<Option<u32>> = vec![None; rivers.len()];
        for &c in &rivers {
            if let Some(d) = slot(world.downhill[c as usize])
                && main[d].is_none_or(|m| (world.flow[m as usize], m) < (world.flow[c as usize], c))
            {
                main[d] = Some(c);
            }
        }

        // One curve per step downstream, from cell to cell.
        struct Edge {
            from: u32,
            to: u32,
            water: (i64, i64),
            width: (i64, i64),
        }
        let mut edges: Vec<Edge> = Vec::new();
        for (i, &c) in rivers.iter().enumerate() {
            let d = world.downhill[c as usize];
            if d == NONE || !is_local(d) {
                continue;
            }
            let (w, to_level, to_width) = match (standing(d as usize), slot(d)) {
                (Some(l), _) => (width(c), l, width(c)),
                (None, Some(k)) => {
                    let joins = main[k] == Some(c);
                    (width(c), level[k], if joins { width(d) } else { width(c) })
                }
                _ => continue,
            };
            edges.push(Edge {
                from: c,
                to: d,
                water: (level[i], to_level),
                width: (w, to_width),
            });
        }
        // Lake outlets: from the lake into the river below.
        for &c in &local {
            let cu = c as usize;
            if let (true, Some(k)) = (sink_lake(cu), slot(world.downhill[cu])) {
                let d = world.downhill[cu];
                edges.push(Edge {
                    from: c,
                    to: d,
                    water: (i64::from(world.surface_dm[cu]), level[k]),
                    width: (width(d), width(d)),
                });
            }
        }

        self.bn = (2 * self.half + self.bucket - 1) / self.bucket;
        self.buckets = vec![Vec::new(); (self.bn * self.bn) as usize];
        for e in &edges {
            let (Some(a), Some(b)) = (node(e.from), node(e.to)) else {
                continue;
            };
            // Tangents as in a Catmull-Rom spline: along the main stream.
            let before = slot(e.from)
                .and_then(|i| main[i])
                .and_then(node)
                .unwrap_or(a);
            let down = world.downhill[e.to as usize];
            let after = if down != NONE && is_local(down) && standing(e.to as usize).is_none() {
                node(down).unwrap_or(b)
            } else {
                b
            };
            let stem = slot(e.to).and_then(|k| main[k]).and_then(node).unwrap_or(a);
            let m0 = ((b.0 - before.0) / 2, (b.1 - before.1) / 2);
            let m1 = ((after.0 - stem.0) / 2, (after.1 - stem.1) / 2);
            const STEPS: i64 = 16;
            let mut course = RiverCourse {
                line: Vec::new(),
                width_dm: Vec::new(),
                depth_dm: Vec::new(),
                water_dm: Vec::new(),
            };
            let mut prev: Option<((i64, i64), i64, i64)> = None;
            for k in 0..=STEPS {
                let (k2, k3) = (k * k, k * k * k);
                let d3 = STEPS * STEPS * STEPS;
                let h00 = 2 * k3 - 3 * STEPS * k2 + d3;
                let h10 = k3 - 2 * STEPS * k2 + STEPS * STEPS * k;
                let h01 = -2 * k3 + 3 * STEPS * k2;
                let h11 = k3 - STEPS * k2;
                let at = (
                    (h00 * a.0 + h10 * m0.0 + h01 * b.0 + h11 * m1.0) / d3,
                    (h00 * a.1 + h10 * m0.1 + h01 * b.1 + h11 * m1.1) / d3,
                );
                let t = k * ONE / STEPS;
                let w = lerp(e.width.0, e.width.1, t);
                // The water follows the ground under the river's own
                // course, never rising, and reaches the level of the next
                // cell at the end.
                let water = match prev {
                    None => e.water.0,
                    Some(_) if k == STEPS => e.water.1,
                    Some((_, _, above)) if at.0.abs() <= self.half && at.1.abs() <= self.half => {
                        above
                            .min(self.plain(at.0, at.1) - p.river_incision_dm)
                            .max(e.water.1)
                    }
                    Some((_, _, above)) => above.min(lerp(e.water.0, e.water.1, t)).max(e.water.1),
                };
                course.line.push(ChartPos {
                    x_dm: at.0.clamp(-(1 << 30), 1 << 30) as i32,
                    y_dm: at.1.clamp(-(1 << 30), 1 << 30) as i32,
                });
                course.width_dm.push(w as u16);
                course.depth_dm.push(depth(w) as u16);
                course.water_dm.push(water as i32);
                if let Some((pa, pw, pl)) = prev {
                    let seg = Seg {
                        a: pa,
                        b: at,
                        width: (pw, w),
                        depth: (depth(pw), depth(w)),
                        water: (pl, water),
                    };
                    let r = pw.max(w) / 2 + self.reach();
                    let (x0, x1) = (pa.0.min(at.0) - r, pa.0.max(at.0) + r);
                    let (y0, y1) = (pa.1.min(at.1) - r, pa.1.max(at.1) + r);
                    let idx =
                        |v: i64| ((v + self.half).div_euclid(self.bucket)).clamp(0, self.bn - 1);
                    if x1 >= -self.half && x0 <= self.half && y1 >= -self.half && y0 <= self.half {
                        let id = self.segs.len() as u32;
                        self.segs.push(seg);
                        for j in idx(y0)..=idx(y1) {
                            for i in idx(x0)..=idx(x1) {
                                self.buckets[(j * self.bn + i) as usize].push(id);
                            }
                        }
                    }
                }
                prev = Some((at, w, water));
            }
            let m = self.half + self.reach();
            if course
                .line
                .iter()
                .any(|q| i64::from(q.x_dm).abs() <= m && i64::from(q.y_dm).abs() <= m)
            {
                self.courses.push(course);
            }
        }
    }

    /// Decimetres to the nearest sea or lake shore: positive on land,
    /// negative on the water, good to a few metres near the shore and
    /// capped at about half a kilometre.
    pub fn inland_dm(&self, at: ChartPos) -> i32 {
        let (x, y) = self.clamp(at);
        // Raster values sit at the cell centres.
        let (fx, fy) = (
            x + self.half - SHORE_CELL_DM / 2,
            y + self.half - SHORE_CELL_DM / 2,
        );
        let last = self.tn * TILE - 1;
        let (cx, cy) = (
            fx.div_euclid(SHORE_CELL_DM).clamp(0, last),
            fy.div_euclid(SHORE_CELL_DM).clamp(0, last),
        );
        let (ti, tj) = (cx / TILE, cy / TILE);
        let tile = self.tiles[(tj * self.tn + ti) as usize].get_or_init(|| self.shore_tile(ti, tj));
        let (u, v) = (
            (fx - cx * SHORE_CELL_DM).clamp(0, SHORE_CELL_DM),
            (fy - cy * SHORE_CELL_DM).clamp(0, SHORE_CELL_DM),
        );
        let k = ((cy - tj * TILE) * (TILE + 1) + cx - ti * TILE) as usize;
        let side = (TILE + 1) as usize;
        let c = SHORE_CELL_DM;
        let top = i64::from(tile[k]) * (c - u) + i64::from(tile[k + 1]) * u;
        let bottom = i64::from(tile[k + side]) * (c - u) + i64::from(tile[k + side + 1]) * u;
        let d = ((top * (c - v) + bottom * v) / (c * c)) as i32;
        if self.margin(at) > 0 { d.max(1) } else { -d }
    }

    /// Unsigned shore distances of one tile, from the water margin on a
    /// raster that reaches `HALO` cells beyond the tile.
    fn shore_tile(&self, ti: i64, tj: i64) -> Vec<i32> {
        let side = TILE + 2 * HALO;
        let cap = (HALO * SHORE_CELL_DM) as i32;
        let centre = |i: i64, j: i64| ChartPos {
            x_dm: ((ti * TILE + i - HALO) * SHORE_CELL_DM + SHORE_CELL_DM / 2 - self.half) as i32,
            y_dm: ((tj * TILE + j - HALO) * SHORE_CELL_DM + SHORE_CELL_DM / 2 - self.half) as i32,
        };
        let k = |i: i64, j: i64| (j * side + i) as usize;
        let mut margin = vec![0i64; (side * side) as usize];
        for j in 0..side {
            for i in 0..side {
                margin[k(i, j)] = self.margin(centre(i, j));
            }
        }
        let mut dist = vec![cap; (side * side) as usize];
        for j in 0..side {
            for i in 0..side {
                for (di, dj) in [(1, 0), (0, 1)] {
                    let (a, b) = (i + di, j + dj);
                    if a >= side || b >= side {
                        continue;
                    }
                    let (m0, m1) = (margin[k(i, j)], margin[k(a, b)]);
                    if (m0 > 0) == (m1 > 0) {
                        continue;
                    }
                    let d0 = (m0.abs() * SHORE_CELL_DM / (m0.abs() + m1.abs()).max(1)) as i32;
                    dist[k(i, j)] = dist[k(i, j)].min(d0);
                    dist[k(a, b)] = dist[k(a, b)].min(SHORE_CELL_DM as i32 - d0);
                }
            }
        }
        let (straight, diagonal) = (SHORE_CELL_DM as i32, (SHORE_CELL_DM * 1414 / 1000) as i32);
        let relax = |dist: &mut Vec<i32>, i: i64, j: i64, steps: [(i64, i64, i32); 4]| {
            for (di, dj, w) in steps {
                let (a, b) = (i + di, j + dj);
                if a >= 0 && b >= 0 && a < side && b < side {
                    let v = dist[k(a, b)] + w;
                    if v < dist[k(i, j)] {
                        dist[k(i, j)] = v;
                    }
                }
            }
        };
        for j in 0..side {
            for i in 0..side {
                relax(
                    &mut dist,
                    i,
                    j,
                    [
                        (-1, 0, straight),
                        (0, -1, straight),
                        (-1, -1, diagonal),
                        (1, -1, diagonal),
                    ],
                );
            }
        }
        for j in (0..side).rev() {
            for i in (0..side).rev() {
                relax(
                    &mut dist,
                    i,
                    j,
                    [
                        (1, 0, straight),
                        (0, 1, straight),
                        (1, 1, diagonal),
                        (-1, 1, diagonal),
                    ],
                );
            }
        }
        // One cell more on each axis, so that a lookup never leaves its tile.
        let mut out = Vec::with_capacity(((TILE + 1) * (TILE + 1)) as usize);
        for j in HALO..=HALO + TILE {
            for i in HALO..=HALO + TILE {
                out.push(dist[k(i, j)].min(cap));
            }
        }
        out
    }
}

impl SiteGround for Fine {
    fn sample(&self, at: ChartPos) -> GroundSample {
        let s = self.spot(at);
        const E: i32 = 80;
        let h = |dx: i32, dy: i32| {
            i64::from(
                self.spot(ChartPos {
                    x_dm: at.x_dm + dx,
                    y_dm: at.y_dm + dy,
                })
                .height_dm,
            )
        };
        let (gx, gy) = (h(E, 0) - h(-E, 0), h(0, E) - h(0, -E));
        let slope = (gx * gx + gy * gy).isqrt() * 1000 / i64::from(2 * E);
        GroundSample {
            height_dm: s.height_dm,
            slope_permille: slope.min(i64::from(u16::MAX)) as u16,
            ground: s.ground,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::attempt_world;
    use crate::generate::tests::small;

    fn at(x: i64, y: i64) -> ChartPos {
        ChartPos {
            x_dm: x as i32,
            y_dm: y as i32,
        }
    }

    /// Charts of all towns of a few small worlds, with a window that keeps
    /// the tests fast.
    fn charts() -> Vec<Fine> {
        let params = FineParams {
            half_m: 3_000,
            ..FineParams::default()
        };
        (1..=3)
            .flat_map(|seed| {
                let w = attempt_world(seed, 0, &small());
                w.cities
                    .iter()
                    .map(|c| Fine::new(&w, c.origin, &params))
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    #[test]
    fn same_world_same_ground() {
        let w = attempt_world(5, 0, &small());
        let p = FineParams::default();
        let (a, b) = (
            Fine::new(&w, w.cities[0].origin, &p),
            Fine::new(&w, w.cities[0].origin, &p),
        );
        for k in -40..40 {
            let q = at(k * 1_370, k * -910 + 333);
            assert_eq!(a.spot(q), b.spot(q));
            assert_eq!(a.inland_dm(q), b.inland_dm(q));
        }
        assert_eq!(a.rivers(), b.rivers());
    }

    #[test]
    fn town_centres_are_dry() {
        for f in charts() {
            for (x, y) in [(0, 0), (1_500, 0), (0, -1_500), (-1_000, 1_000)] {
                let s = f.spot(at(x, y));
                assert!(
                    matches!(s.ground, Ground::Dry | Ground::Shore) && s.height_dm > 0,
                    "{s:?} at {x},{y}"
                );
            }
            assert!(f.inland_dm(at(0, 0)) > 0);
        }
    }

    #[test]
    fn ground_has_no_steps() {
        for f in charts() {
            for line in 0..6i64 {
                let y = line * 9_000 - 22_000;
                let mut prev = f.spot(at(-30_000, y)).height_dm;
                for x in (-29_990..30_000).step_by(10) {
                    let h = f.spot(at(x, y)).height_dm;
                    assert!((h - prev).abs() <= 15, "step {prev} -> {h} at {x},{y}");
                    prev = h;
                }
            }
        }
    }

    #[test]
    fn water_lies_below_its_banks_and_runs_downhill() {
        let mut river_spots = 0;
        // Charts around river cells: one in the hills, one near the mouth.
        let params = FineParams {
            half_m: 3_000,
            ..FineParams::default()
        };
        let mut all = charts();
        for seed in 1..=3 {
            let w = attempt_world(seed, 0, &small());
            let rivers: Vec<u32> = (0..w.grid.cells() as u32)
                .filter(|&c| w.river[c as usize])
                .collect();
            for &c in rivers.iter().step_by((rivers.len() / 2).max(1)).take(2) {
                all.push(Fine::at_cell(&w, c, &params));
            }
        }
        for f in all {
            for c in f.rivers() {
                for w in c.water_dm.windows(2) {
                    assert!(w[1] <= w[0], "river rises: {:?}", c.water_dm);
                }
            }
            for j in -50..50i64 {
                for i in -50..50i64 {
                    let q = at(i * 600 + 7, j * 600 + 3);
                    let s = f.spot(q);
                    match s.ground {
                        Ground::Water => {
                            let level = s.water_dm.expect("standing water has a level");
                            assert!(s.height_dm < level, "{s:?}");
                            assert!(f.inland_dm(q) <= 0);
                        }
                        Ground::River => {
                            river_spots += 1;
                            assert!(s.height_dm < s.water_dm.expect("rivers have a level"));
                        }
                        Ground::Dry | Ground::Shore => {
                            assert_eq!(s.water_dm, None);
                            assert!(f.inland_dm(q) > 0);
                            // Land beside river water is not below it.
                            for (dx, dy) in [(40, 0), (-40, 0), (0, 40), (0, -40)] {
                                let n = f.spot(at(i * 600 + 7 + dx, j * 600 + 3 + dy));
                                if n.ground == Ground::River {
                                    let level = n.water_dm.expect("level");
                                    assert!(s.height_dm >= level - 3, "{s:?} beside {n:?}");
                                }
                            }
                        }
                    }
                }
            }
        }
        assert!(river_spots > 0, "no river in any test chart");
    }

    #[test]
    fn shore_distance_matches_the_shore() {
        let mut shores = 0;
        for f in charts() {
            for j in -20..20i64 {
                for i in -20..20i64 {
                    let q = at(i * 1_490 + 11, j * 1_490 - 5);
                    let d = i64::from(f.inland_dm(q));
                    if d.abs() >= 4_000 {
                        continue;
                    }
                    shores += 1;
                    // Somewhere on a circle a little wider than the distance
                    // the other side shows up, and nowhere well inside it.
                    let other = |r: i64| {
                        crate::chart::tests::CIRCLE.iter().any(|&(cx, cy)| {
                            f.is_water(at(
                                q.x_dm as i64 + cx * r / 1000,
                                q.y_dm as i64 + cy * r / 1000,
                            )) != (d <= 0)
                        })
                    };
                    assert!(
                        other(d.abs() * 13 / 10 + 400),
                        "no shore within {d} of {q:?}"
                    );
                    assert!(
                        d.abs() < 800 || !other(d.abs() * 6 / 10 - 300),
                        "shore much nearer than {d} at {q:?}"
                    );
                }
            }
        }
        assert!(shores > 0, "no shore in any test chart");
    }
}
