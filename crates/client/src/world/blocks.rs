//! Blocks of the city view that hold no houses (`city.blocks`): the market
//! square is paved with a fountain; a park on the building grid gets paths
//! in the grid (0 and 45 degrees) from an entrance on every street side,
//! a round path in a large park, a middle by kind (square with a fountain,
//! playground, small square with benches), benches and trees; a small
//! green gets a lawn and a tree. Block outlines run along the street centre
//! lines, so the view draws them moved in by `block_inset_m`.
//!
//! A block's own frame: centred on the outline's centroid, x east, z south
//! (scene orientation, no turn). Display only.

use super::poly;
use super::style::PlotStyle;
use procgen::mesh::Place;
use procgen::Kit;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Housing,
    Market,
    Park,
    Green,
    /// A small square of the street net: paved, trees in pits, benches.
    Square,
    /// A canal between its quays.
    Water,
    /// A railway line between the lanes beside it.
    Rails,
}

/// One block in face metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: Kind,
    pub central: bool,
    pub area_m2: f32,
    pub outline: Vec<(f64, f64)>,
    /// Building land on the planet grid, if the block is a grid rectangle.
    pub cell: Option<Cell>,
    /// What the game makes of a park, if it names it.
    pub park: Option<Park>,
}

/// A block's land on the building grid, face metres: south-west and
/// north-east corner, the legs of the 45-degree corner cuts (south-west,
/// south-east, north-east, north-west) and which sides (south, east,
/// north, west) face a street.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub lo: (f64, f64),
    pub hi: (f64, f64),
    pub cut: [f64; 4],
    pub streets: [bool; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParkKind {
    Meadow,
    Playground,
    Fountain,
}

/// An entrance (face metres) and its way in (block frame), if named.
pub type Entrance = ((f64, f64), Option<[f32; 2]>);

/// A park as the game names it: its kind and entrances (face metres,
/// with the way in, block frame, if the game names the side).
#[derive(Clone, Debug, PartialEq)]
pub struct Park {
    pub kind: ParkKind,
    pub entrances: Vec<Entrance>,
}

/// The way into a park from an entrance on a side (s, e, n, w or a cut
/// corner sw, se, ne, nw), in the block frame (x east, z south).
fn inward(side: &str) -> Option<[f32; 2]> {
    let h = std::f32::consts::FRAC_1_SQRT_2;
    Some(match side {
        "s" => [0.0, -1.0],
        "n" => [0.0, 1.0],
        "e" => [-1.0, 0.0],
        "w" => [1.0, 0.0],
        "sw" => [h, -h],
        "se" => [-h, -h],
        "ne" => [-h, h],
        "nw" => [h, h],
        _ => return None,
    })
}

impl Block {
    pub fn list(v: &Value) -> Vec<Block> {
        v["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|b| Block {
                kind: match b["kind"].as_str().unwrap_or_default() {
                    "market" => Kind::Market,
                    "park" => Kind::Park,
                    "green" => Kind::Green,
                    "square" => Kind::Square,
                    "water" => Kind::Water,
                    "rails" => Kind::Rails,
                    _ => Kind::Housing,
                },
                central: b["central"].as_bool().unwrap_or(false),
                area_m2: b["area_m2"].as_f64().unwrap_or(0.0) as f32,
                outline: b["outline"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|p| (p[0].as_f64().unwrap_or(0.0) / 10.0, p[1].as_f64().unwrap_or(0.0) / 10.0))
                    .collect(),
                cell: Cell::read(&b["cell"]),
                park: b["park"].is_object().then(|| Park {
                    kind: ParkKind::from_key(b["park"]["kind"].as_str().unwrap_or_default()),
                    entrances: b["park"]["entrances"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|e| ((e["x_dm"].as_f64().unwrap_or(0.0) / 10.0, e["y_dm"].as_f64().unwrap_or(0.0) / 10.0), inward(e["side"].as_str().unwrap_or_default())))
                        .collect(),
                }),
            })
            .collect()
    }

    /// Centroid of the outline corners, face metres.
    pub fn anchor(&self) -> (f64, f64) {
        let n = self.outline.len().max(1) as f64;
        (
            self.outline.iter().map(|p| p.0).sum::<f64>() / n,
            self.outline.iter().map(|p| p.1).sum::<f64>() / n,
        )
    }

    fn local(&self, p: (f64, f64)) -> [f32; 2] {
        let a = self.anchor();
        [(p.0 - a.0) as f32, -((p.1 - a.1) as f32)]
    }

    pub fn face(&self, p: [f32; 2]) -> (f64, f64) {
        let a = self.anchor();
        (a.0 + f64::from(p[0]), a.1 - f64::from(p[1]))
    }
}

impl Cell {
    fn read(v: &Value) -> Option<Cell> {
        let r = &v["rect"];
        let dm = |x: &Value| x.as_f64().map(|x| x / 10.0);
        let (x, y, w, h) = (dm(&r["x_dm"])?, dm(&r["y_dm"])?, dm(&r["w_dm"])?, dm(&r["h_dm"])?);
        let side = |i: usize| v["sides"][i].is_object();
        let cut = |i: usize| v["cut"][i].as_f64().unwrap_or(0.0) / 10.0;
        Some(Cell { lo: (x, y), hi: (x + w, y + h), cut: [cut(0), cut(1), cut(2), cut(3)], streets: [side(0), side(1), side(2), side(3)] })
    }
}

impl ParkKind {
    pub fn from_key(key: &str) -> ParkKind {
        match key {
            "playground" => ParkKind::Playground,
            "fountain" => ParkKind::Fountain,
            _ => ParkKind::Meadow,
        }
    }
}

/// The layout of a park in the block frame: path segments, the middle
/// (kind, centre, half size), benches (position, turn so +Z faces the
/// path) and the room trees keep clear of.
#[derive(Clone, Debug, Default)]
pub struct ParkPlan {
    pub paths: Vec<[[f32; 2]; 2]>,
    pub kind: Option<ParkKind>,
    pub middle: [f32; 2],
    pub half: [f32; 2],
    pub benches: Vec<([f32; 2], f32)>,
}

/// Snaps a face coordinate to the 2 m lines of the building grid.
fn snap2(v: f64) -> f64 {
    (v / 2.0).round() * 2.0
}

/// Lays out a park on its grid rectangle: entrances from the game or in
/// the middle of each street side (two on a long side), the middle at the
/// rectangle's centre on a 2 m line, a straight path inwards from every
/// entrance that turns at a right angle onto the middle, and a round path
/// with 45-degree corners where the park is large enough.
pub fn park_plan(block: &Block, style: &PlotStyle, seed: u64, key: u64, lawn: &[[f32; 2]]) -> Option<ParkPlan> {
    let cell = block.cell?;
    let (lo, hi) = (cell.lo, cell.hi);
    let (w, d) = ((hi.0 - lo.0) as f32, (hi.1 - lo.1) as f32);
    if w < 8.0 || d < 8.0 {
        return None;
    }
    let area = w * d;
    let kind = match &block.park {
        Some(p) => p.kind,
        None => {
            let roll = (hash(seed, key, 0x7061_726b) % 100) as u8;
            let [m, p, _] = style.park_kind_percent;
            if roll < m {
                ParkKind::Meadow
            } else if roll < m.saturating_add(p) {
                ParkKind::Playground
            } else {
                ParkKind::Fountain
            }
        }
    };
    let kind = match kind {
        ParkKind::Fountain if area < style.park_fountain_min_m2 => ParkKind::Meadow,
        ParkKind::Playground if area < style.park_playground_min_m2 => ParkKind::Meadow,
        k => k,
    };
    let mid_face = (snap2((lo.0 + hi.0) / 2.0), snap2((lo.1 + hi.1) / 2.0));
    let mid = block.local(mid_face);
    // entrances on the edge, each with its way in (block frame)
    let mut ways: Vec<([f32; 2], [f32; 2])> = Vec::new();
    match &block.park {
        Some(p) if !p.entrances.is_empty() => {
            for &(e, side) in &p.entrances {
                let at = block.local(e);
                if let Some(dir) = side {
                    ways.push((at, dir));
                    continue;
                }
                // inwards: along the axis the entrance lies farthest out on, or diagonal at a cut
                let (dx, dz) = (mid[0] - at[0], mid[1] - at[1]);
                let on_x = (e.0 - lo.0).abs() < 0.5 || (e.0 - hi.0).abs() < 0.5;
                let on_y = (e.1 - lo.1).abs() < 0.5 || (e.1 - hi.1).abs() < 0.5;
                let dir = match (on_x, on_y) {
                    (true, false) => [dx.signum(), 0.0],
                    (false, true) => [0.0, dz.signum()],
                    _ => [dx.signum() * std::f32::consts::FRAC_1_SQRT_2, dz.signum() * std::f32::consts::FRAC_1_SQRT_2],
                };
                ways.push((at, dir));
            }
        }
        _ => {
            // south, east, north, west: (start, end, inward) in face metres
            let sides = [
                ((lo.0, lo.1), (hi.0, lo.1), (0.0, 1.0)),
                ((hi.0, lo.1), (hi.0, hi.1), (-1.0, 0.0)),
                ((lo.0, hi.1), (hi.0, hi.1), (0.0, -1.0)),
                ((lo.0, lo.1), (lo.0, hi.1), (1.0, 0.0)),
            ];
            for (i, &(a, b, n)) in sides.iter().enumerate() {
                if !cell.streets[i] {
                    continue;
                }
                let len = ((b.0 - a.0) + (b.1 - a.1)) as f32;
                let ts: &[f64] = if len > style.park_entrance_split_m { &[1.0 / 3.0, 2.0 / 3.0] } else { &[0.5] };
                for &t in ts {
                    let e = (snap2(a.0 + (b.0 - a.0) * t), snap2(a.1 + (b.1 - a.1) * t));
                    // face north is block -z
                    ways.push((block.local(e), [n.0 as f32, -(n.1 as f32)]));
                }
            }
        }
    }
    let mut plan = ParkPlan { kind: Some(kind), middle: mid, ..Default::default() };
    // the middle by kind, long side along the longer side of the park
    let room = [w / 2.0 - style.park_ring_inset_m, d / 2.0 - style.park_ring_inset_m];
    let half = match kind {
        ParkKind::Fountain => [style.park_plaza_m / 2.0; 2],
        ParkKind::Playground => {
            let [a, b] = style.park_playground_m;
            if w >= d { [a / 2.0, b / 2.0] } else { [b / 2.0, a / 2.0] }
        }
        ParkKind::Meadow => [style.park_meadow_plaza_m / 2.0; 2],
    };
    let fit = |h: f32, r: f32| (h.min(r.max(style.park_meadow_plaza_m / 2.0)) / 1.0).floor();
    plan.half = [fit(half[0], room[0]), fit(half[1], room[1])];
    // the round path where the park is large enough, clear of the middle
    let inset = style.park_ring_inset_m;
    let (rx, rz) = (w / 2.0 - inset, d / 2.0 - inset);
    let rc = block.local(((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0));
    let mut ring: Vec<[f32; 2]> = Vec::new();
    if w.min(d) >= style.park_ring_min_m && rx - plan.half[0] >= 4.0 && rz - plan.half[1] >= 4.0 {
        let c = style.park_ring_chamfer_m;
        ring = [[-rx + c, -rz], [rx - c, -rz], [rx, -rz + c], [rx, rz - c], [rx - c, rz], [-rx + c, rz], [-rx, rz - c], [-rx, -rz + c]]
            .iter()
            .map(|p| [rc[0] + p[0], rc[1] + p[1]])
            .collect();
        for i in 0..ring.len() {
            plan.paths.push([ring[i], ring[(i + 1) % ring.len()]]);
        }
        // four paths along the axes from the round path to the middle
        for dir in [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0f32]] {
            if let Some(hit) = ray_hit(mid, dir, &ring) {
                plan.paths.push([mid, hit]);
            }
        }
    }
    // in from each entrance, starting at the edge of the lawn (the
    // sidewalk may begin before or after the land of the grid): to the
    // round path, else at a right angle onto the middle
    for (at, dir) in ways {
        let inside = [at[0] + dir[0] * 4.0, at[1] + dir[1] * 4.0];
        let start = ray_hit(inside, [-dir[0], -dir[1]], lawn).unwrap_or(at);
        if let Some(hit) = (!ring.is_empty()).then(|| ray_hit(at, dir, &ring)).flatten() {
            plan.paths.push([start, hit]);
            continue;
        }
        let bend = if dir[0] != 0.0 && dir[1] != 0.0 {
            // diagonal: 45 degrees until level with the middle on one axis
            let t = (mid[0] - at[0]).abs().min((mid[1] - at[1]).abs());
            [at[0] + dir[0] * t * std::f32::consts::SQRT_2, at[1] + dir[1] * t * std::f32::consts::SQRT_2]
        } else if dir[0] != 0.0 {
            [mid[0], at[1]]
        } else {
            [at[0], mid[1]]
        };
        plan.paths.push([start, bend]);
        if (bend[0] - mid[0]).abs() + (bend[1] - mid[1]).abs() > 0.1 {
            plan.paths.push([bend, mid]);
        }
    }
    // benches on the long straights of the round path, facing it from inside
    for i in (0..ring.len()).step_by(2) {
        let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let n = (len / style.park_bench_every_m).floor() as usize;
        let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
        let inward = [dir[1], -dir[0]];
        let inward = if (rc[0] - a[0]) * inward[0] + (rc[1] - a[1]) * inward[1] > 0.0 { inward } else { [-inward[0], -inward[1]] };
        for k in 1..=n {
            let t = len * k as f32 / (n + 1) as f32;
            let off = style.park_path_w_m / 2.0 + 0.6;
            let p = [a[0] + dir[0] * t + inward[0] * off, a[1] + dir[1] * t + inward[1] * off];
            // not where another path joins
            if plan.paths.iter().filter(|s| dist_to_segment(p, s[0], s[1]) < style.park_path_w_m / 2.0 + 1.5).count() == 1 {
                plan.benches.push((p, (-inward[0]).atan2(-inward[1])));
            }
        }
    }
    // benches round the middle, facing it
    let (hx, hz) = (plan.half[0], plan.half[1]);
    let gap = 1.2;
    for (p, f) in [([mid[0], mid[1] - hz - gap], [0.0, 1.0]), ([mid[0], mid[1] + hz + gap], [0.0, -1.0]), ([mid[0] - hx - gap, mid[1]], [1.0, 0.0]), ([mid[0] + hx + gap, mid[1]], [-1.0f32, 0.0f32])] {
        // not on a path
        let q = [p[0] + 1.6 * f[1], p[1] - 1.6 * f[0]];
        if plan.paths.iter().all(|s| dist_to_segment(q, s[0], s[1]) > style.park_path_w_m / 2.0 + 0.9) {
            plan.benches.push((q, f[0].atan2(f[1])));
        }
    }
    Some(plan)
}

/// What the view puts on a block: the draped mesh in the block frame,
/// trees (model index into `park_trees`) and props (model id) at face
/// positions, and the area where no scatter may stand (face metres).
#[derive(Default)]
pub struct BlockParts {
    pub mesh: procgen::Mesh,
    pub trees: Vec<((f64, f64), usize)>,
    /// Model id, place and turn about the vertical axis.
    pub props: Vec<(String, (f64, f64), f32)>,
    pub keepout: Vec<(f64, f64)>,
}

/// Builds a block. A housing block shows only its common inside, the land
/// no plot takes (`plots`: plot outlines, face metres): a paved yard in the
/// town centre, elsewhere meadow with trees. `fountain` is the market
/// square's centre if the game names one.
pub fn build(kit: &Kit, seed: u64, block: &Block, key: u64, style: &PlotStyle, fountain: Option<(f64, f64)>, plots: &[Vec<(f64, f64)>]) -> BlockParts {
    let mut out = BlockParts::default();
    if block.outline.len() < 3 {
        return out;
    }
    let outline: Vec<[f32; 2]> = block.outline.iter().map(|&p| block.local(p)).collect();
    // the market paving meets the sidewalk at curb height, so it may reach closer
    let inset = if block.kind == Kind::Market { style.market_paving_inset_m } else { style.block_inset_m };
    let area = poly::inset(&outline, inset);
    if poly::area2(&area).abs() < 4.0 {
        return out;
    }
    if block.kind == Kind::Housing {
        housing_inside(kit, seed, block, key, style, &area, plots, &mut out);
        return out;
    }
    out.keepout = area.iter().map(|&p| block.face(p)).collect();
    let mid = poly::centroid(&area);
    let middle_inside = poly::contains(&area, mid);
    let lawn_y = kit.num("garden.lawn_height");
    match block.kind {
        Kind::Market => {
            // above the sidewalk it overlaps and that sidewalk's joints
            // (paint lift above it; nearer, they showed through in streaks),
            // its corners rounded like the curbs so that none reaches over
            // the asphalt (Keith's screenshots 09.12.2026)
            let y = kit.num("road.curb_height") + kit.num("road.paint_lift") * 3.0;
            let area = round_ring(&area, style.market_corner_radius_m);
            poly::fill(&mut out.mesh, &area, y, kit.color("road.sidewalk"));
            let centre = fountain.map(|f| block.local(f)).filter(|&c| poly::contains(&area, c));
            if let Some(c) = centre.or(middle_inside.then_some(mid)) {
                let side = style.market_joints_m;
                let joints = procgen::town::paving_joints(kit, side, side, y + kit.num("road.paint_lift"));
                out.mesh.extend_placed(&joints, &Place::at([c[0], 0.0, c[1]]));
                if let Some(prop) = style.park_props.first() {
                    out.props.push((prop.clone(), block.face(c), 0.0));
                }
                market_stalls(seed, block, key, style, &area, c, &mut out);
            }
        }
        Kind::Square => town_square(kit, seed, block, key, style, &area, &mut out),
        Kind::Park | Kind::Green => {
            poly::fill(&mut out.mesh, &area, lawn_y, kit.color("garden.lawn"));
            let plan = if block.kind == Kind::Park { park_plan(block, style, seed, key, &area) } else { None };
            let mut paths: Vec<[[f32; 2]; 2]> = Vec::new();
            let mut clear: Vec<[f32; 4]> = Vec::new();
            if let Some(plan) = &plan {
                draw_park(kit, seed, key, style, plan, lawn_y, &mut out);
                paths = plan.paths.clone();
                let (m, h) = (plan.middle, plan.half);
                clear.push([m[0] - h[0] - 3.0, m[1] - h[1] - 3.0, m[0] + h[0] + 3.0, m[1] + h[1] + 3.0]);
                for (b, _) in &plan.benches {
                    clear.push([b[0] - 2.0, b[1] - 2.0, b[0] + 2.0, b[1] + 2.0]);
                }
                if let (Some(ParkKind::Fountain), Some(prop)) = (plan.kind, style.park_props.first()) {
                    out.props.push((prop.clone(), block.face(m), 0.0));
                }
                if plan.kind == Some(ParkKind::Meadow) && block.area_m2 >= style.pond_min_m2 {
                    let r = (block.area_m2.sqrt() * 0.08).min(9.0);
                    // in the quarter between the middle and the round path
                    let at = [m[0] + h[0] + r + 4.0, m[1] + h[1] + r + 4.0];
                    if poly::contains(&poly::inset(&area, r + 2.0), at) && paths.iter().all(|s| dist_to_segment(at, s[0], s[1]) > r + 2.0) {
                        out.mesh.extend_placed(&procgen::town::pond(kit, seed, r, key), &Place::at([at[0], 0.0, at[1]]));
                        clear.push([at[0] - r - 2.0, at[1] - r - 2.0, at[0] + r + 2.0, at[1] + r + 2.0]);
                    }
                }
            } else if block.kind == Kind::Park && middle_inside {
                // a park off the grid: slab paths from the middle to the three longest edges
                let inner = poly::inset(&area, 1.0);
                let n = inner.len();
                let mut edges: Vec<usize> = (0..n).collect();
                let len = |i: usize| {
                    let (a, b) = (inner[i], inner[(i + 1) % n]);
                    (b[0] - a[0]).hypot(b[1] - a[1])
                };
                edges.sort_by(|&a, &b| len(b).total_cmp(&len(a)));
                for (k, &i) in edges.iter().take(3).enumerate() {
                    let (a, b) = (inner[i], inner[(i + 1) % n]);
                    let end = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
                    out.mesh.extend(&procgen::town::garden_path(kit, seed, &[mid, end], key * 8 + k as u64));
                    paths.push([mid, end]);
                }
            }
            // trees on a loose grid inside, clear of the paths, the middle and the benches
            let inner = poly::inset(&area, 2.0);
            let spacing = if block.kind == Kind::Park { style.park_tree_spacing_m } else { style.park_tree_spacing_m * 1.6 };
            let (min, max) = inner.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| {
                ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])])
            });
            let mut i = 0usize;
            let mut z = min[1] + spacing / 2.0;
            while z < max[1] {
                let mut x = min[0] + spacing / 2.0;
                while x < max[0] {
                    let h = hash(seed, key, i as u64);
                    let jitter = |s: u32| ((h >> s) & 0xff) as f32 / 255.0 - 0.5;
                    let p = [x + jitter(0) * spacing * 0.6, z + jitter(8) * spacing * 0.6];
                    let off_paths = paths.iter().all(|s| dist_to_segment(p, s[0], s[1]) > 3.5);
                    let off_rest = clear.iter().all(|c| p[0] < c[0] || p[0] > c[2] || p[1] < c[1] || p[1] > c[3]);
                    if poly::contains(&inner, p) && off_paths && off_rest && (h >> 16) % 10 < 7 {
                        out.trees.push((block.face(p), (h >> 24) as usize));
                    }
                    i += 1;
                    x += spacing;
                }
                z += spacing;
            }
        }
        // (the canal's walls and the tracks follow with the countryside)
        Kind::Water => poly::fill(&mut out.mesh, &area, lawn_y, kit.color("garden.pond")),
        Kind::Rails => poly::fill(&mut out.mesh, &area, lawn_y, kit.color("track.ballast")),
        Kind::Housing => {}
    }
    out
}

/// Draws a park plan into the block mesh: paths with round joints, the
/// middle (paved square, playground with a picket fence, small square)
/// and the benches.
fn draw_park(kit: &Kit, seed: u64, key: u64, style: &PlotStyle, plan: &ParkPlan, lawn_y: f32, out: &mut BlockParts) {
    // well above the lawn: both follow the ground, refined differently
    let path_y = lawn_y + kit.num("park.path_lift");
    let hw = style.park_path_w_m / 2.0;
    let color = kit.color("park.path");
    for [a, b] in &plan.paths {
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        if len < 1e-3 {
            continue;
        }
        let n = [-(b[1] - a[1]) / len * hw, (b[0] - a[0]) / len * hw];
        poly::fill(&mut out.mesh, &[[a[0] + n[0], a[1] + n[1]], [b[0] + n[0], b[1] + n[1]], [b[0] - n[0], b[1] - n[1]], [a[0] - n[0], a[1] - n[1]]], path_y, color);
        for p in [a, b] {
            if !plan.paths.iter().any(|s| (s[0] != *a || s[1] != *b) && (dist2(s[0], *p) < 0.01 || dist2(s[1], *p) < 0.01 || dist_to_segment(*p, s[0], s[1]) < 0.01)) {
                continue;
            }
            let joint: Vec<[f32; 2]> = (0..8).map(|i| {
                let t = std::f32::consts::TAU * (i as f32 + 0.5) / 8.0;
                [p[0] + hw * t.cos(), p[1] + hw * t.sin()]
            }).collect();
            poly::fill(&mut out.mesh, &joint, path_y, color);
        }
    }
    let (m, h) = (plan.middle, plan.half);
    let rect = [[m[0] - h[0], m[1] - h[1]], [m[0] + h[0], m[1] - h[1]], [m[0] + h[0], m[1] + h[1]], [m[0] - h[0], m[1] + h[1]]];
    let top = path_y + 0.01;
    match plan.kind {
        Some(ParkKind::Fountain) | Some(ParkKind::Meadow) => {
            poly::fill(&mut out.mesh, &rect, top, kit.color("road.sidewalk"));
            let joints = procgen::town::paving_joints(kit, 2.0 * h[0] - 0.4, 2.0 * h[1] - 0.4, top + kit.num("road.paint_lift"));
            out.mesh.extend_placed(&joints, &Place::at([m[0], 0.0, m[1]]));
        }
        Some(ParkKind::Playground) => {
            poly::fill(&mut out.mesh, &rect, top, kit.color("play.sand"));
            let gear = procgen::town::playground(kit, seed, 2.0 * h[0], 2.0 * h[1], key);
            out.mesh.extend_placed(&gear, &Place::at([m[0], top, m[1]]));
            // a picket fence round it, open where a path comes in
            let fence: Vec<[[f32; 2]; 2]> = (0..4).map(|i| [rect[i], rect[(i + 1) % 4]]).collect();
            for (i, [a, b]) in fence.iter().enumerate() {
                let len = (b[0] - a[0]).hypot(b[1] - a[1]);
                let dir = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
                // cut gaps where paths cross the side
                let mut cuts: Vec<f32> = plan.paths.iter().filter_map(|s| crossing(*a, *b, s[0], s[1])).collect();
                cuts.sort_by(f32::total_cmp);
                let mut from = 0.0;
                for t in cuts.into_iter().chain(std::iter::once(f32::MAX)) {
                    let (to, next) = if t == f32::MAX { (len, len) } else { ((t * len - hw - 0.3).max(0.0), (t * len + hw + 0.3).min(len)) };
                    if to - from > 0.6 {
                        let pts = [[a[0] + dir[0] * from, a[1] + dir[1] * from], [a[0] + dir[0] * to, a[1] + dir[1] * to]];
                        out.mesh.extend(&procgen::linear::boundary(kit, seed, procgen::linear::Boundary::Picket, &pts, 0, key * 64 + i as u64 * 8 + from as u64));
                    }
                    from = next;
                }
            }
        }
        None => {}
    }
    let bench = procgen::town::park_bench(kit);
    for &(p, yaw) in &plan.benches {
        out.mesh.extend_placed(&bench, &Place::at([p[0], path_y, p[1]]).yaw(yaw));
    }
}

/// The nearest point where a ray from `from` along `dir` meets the closed
/// ring of `pts`.
fn ray_hit(from: [f32; 2], dir: [f32; 2], pts: &[[f32; 2]]) -> Option<[f32; 2]> {
    let far = [from[0] + dir[0] * 1e4, from[1] + dir[1] * 1e4];
    (0..pts.len())
        .filter_map(|i| crossing(from, far, pts[i], pts[(i + 1) % pts.len()]))
        .min_by(f32::total_cmp)
        .map(|t| [from[0] + (far[0] - from[0]) * t, from[1] + (far[1] - from[1]) * t])
}

fn dist2(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)
}

/// Where segment c-d crosses segment a-b, as a share of a-b.
fn crossing(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> Option<f32> {
    let r = [b[0] - a[0], b[1] - a[1]];
    let s = [d[0] - c[0], d[1] - c[1]];
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-6 {
        return None;
    }
    let t = ((c[0] - a[0]) * s[1] - (c[1] - a[1]) * s[0]) / den;
    let u = ((c[0] - a[0]) * r[1] - (c[1] - a[1]) * r[0]) / den;
    ((0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u)).then_some(t)
}

/// The common inside of a housing block: a meadow with trees that keep
/// `inside_tree_clear_m` from every plot. In the town centre the ground
/// under the block is bare soil, so a central block gets its own lawn
/// (`block.courtyard`) where no plot lies: the paved yards behind the
/// houses and a green courtyard garden between them, as in old town blocks.
#[allow(clippy::too_many_arguments)]
fn housing_inside(kit: &Kit, seed: u64, block: &Block, key: u64, style: &PlotStyle, area: &[[f32; 2]], plots: &[Vec<(f64, f64)>], out: &mut BlockParts) {
    let lots: Vec<Vec<[f32; 2]>> = plots.iter().map(|o| o.iter().map(|&p| block.local(p)).collect()).collect();
    if block.central {
        courtyard_lawn(&mut out.mesh, area, &lots, style.courtyard_row_m, kit.num("garden.lawn_height") / 4.0, kit.color("block.courtyard"));
    }
    let share = style.inside_tree_percent;
    let clear = style.inside_tree_clear_m;
    let free = |p: [f32; 2]| {
        let probes = [[0.0, 0.0], [clear, 0.0], [-clear, 0.0], [0.0, clear], [0.0, -clear]];
        probes.iter().all(|d| {
            let q = [p[0] + d[0], p[1] + d[1]];
            poly::contains(area, q) && lots.iter().all(|l| !poly::contains(l, q))
        })
    };
    let spacing = style.inside_tree_spacing_m;
    let (min, max) = area.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| {
        ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])])
    });
    let mut i = 0u64;
    let mut z = min[1] + spacing / 2.0;
    while z < max[1] {
        let mut x = min[0] + spacing / 2.0;
        while x < max[0] {
            let h = hash(seed, key, 5000 + i);
            let jitter = |s: u32| ((h >> s) & 0xff) as f32 / 255.0 - 0.5;
            let p = [x + jitter(0) * spacing * 0.7, z + jitter(8) * spacing * 0.7];
            if (h >> 16) % 100 < u64::from(share) && free(p) {
                out.trees.push((block.face(p), (h >> 24) as usize));
            }
            i += 1;
            x += spacing;
        }
        z += spacing;
    }
}

/// A small town square: paved flush with the sidewalk with joints, trees
/// in pits on a loose grid and benches beside them.
fn town_square(kit: &Kit, seed: u64, block: &Block, key: u64, style: &PlotStyle, area: &[[f32; 2]], out: &mut BlockParts) {
    let y = kit.num("road.curb_height");
    poly::fill(&mut out.mesh, area, y, kit.color("road.sidewalk"));
    let (min, max) = area.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
    let joints = procgen::town::paving_joints(kit, max[0] - min[0] - 1.0, max[1] - min[1] - 1.0, y + kit.num("road.paint_lift"));
    let mid = [(min[0] + max[0]) / 2.0, (min[1] + max[1]) / 2.0];
    out.mesh.extend_placed(&joints, &Place::at([mid[0], 0.0, mid[1]]));
    let inner = poly::inset(area, 2.5);
    let spacing = style.square_tree_spacing_m;
    let pit = style.courtyard_pit_m;
    let bench = procgen::town::park_bench(kit);
    let mut i = 0u64;
    let mut z = min[1] + spacing / 2.0;
    while z < max[1] {
        let mut x = min[0] + spacing / 2.0;
        while x < max[0] {
            let p = [x, z];
            if poly::contains(&inner, p) {
                let h = hash(seed, key, 7000 + i);
                poly::fill(&mut out.mesh, &[[p[0] - pit / 2.0, p[1] - pit / 2.0], [p[0] + pit / 2.0, p[1] - pit / 2.0], [p[0] + pit / 2.0, p[1] + pit / 2.0], [p[0] - pit / 2.0, p[1] + pit / 2.0]], y + 0.01, kit.color("garden.soil"));
                out.trees.push((block.face(p), (h >> 24) as usize));
                // a bench beside every other tree, facing the middle
                if i.is_multiple_of(2) {
                    let at = [p[0], p[1] + pit / 2.0 + 0.8];
                    let to = [mid[0] - at[0], mid[1] - at[1]];
                    if poly::contains(&inner, at) && to[0].hypot(to[1]) > 1.0 {
                        out.mesh.extend_placed(&bench, &Place::at([at[0], y, at[1]]).yaw(to[0].atan2(to[1])));
                    }
                }
            }
            i += 1;
            x += spacing;
        }
        z += spacing;
    }
}

/// Market stalls and umbrellas in rows across the square: back to back in
/// pairs of rows with a lane between the pairs, none within
/// `market_stall_clear_m` of the fountain at `centre`.
fn market_stalls(seed: u64, block: &Block, key: u64, style: &PlotStyle, area: &[[f32; 2]], centre: [f32; 2], out: &mut BlockParts) {
    if style.market_stalls.is_empty() {
        return;
    }
    let inner = poly::inset(area, 3.0);
    let (min, max) = inner.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]));
    let (sx, sz) = style.market_stall_spacing_m;
    let (mut z, mut row) = (min[1] + sz / 2.0, 0u64);
    while z < max[1] {
        let mut x = min[0] + sx / 2.0;
        let mut i = 0u64;
        while x < max[0] {
            let p = [x, z];
            let h = hash(seed, key, 9000 + row * 1000 + i);
            let far = (p[0] - centre[0]).hypot(p[1] - centre[1]) >= style.market_stall_clear_m;
            if far && poly::contains(&inner, p) && (h >> 16) % 100 < u64::from(style.market_stall_percent) {
                let id = &style.market_stalls[(h % style.market_stalls.len() as u64) as usize];
                // rows face each other across their lane
                let yaw = if row.is_multiple_of(2) { 0.0 } else { std::f32::consts::PI };
                out.props.push((id.clone(), block.face(p), yaw));
            }
            x += sx;
            i += 1;
        }
        z += sz;
        row += 1;
    }
}

/// Lawn on the part of `area` that no plot covers, in rows `row` deep (runs
/// of free row centres merged into one quad). Lawn and paved yards never lie
/// on top of each other: a few centimetres apart they flicker from afar.
fn courtyard_lawn(m: &mut procgen::Mesh, area: &[[f32; 2]], lots: &[Vec<[f32; 2]>], row: f32, y: f32, color: u8) {
    let bounds = |pts: &[[f32; 2]]| {
        pts.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])]))
    };
    let (min, max) = bounds(area);
    type Boxed<'a> = (&'a Vec<[f32; 2]>, ([f32; 2], [f32; 2]));
    let lots: Vec<Boxed> = lots.iter().map(|l| (l, bounds(l))).filter(|(_, (lo, hi))| hi[0] >= min[0] && lo[0] <= max[0] && hi[1] >= min[1] && lo[1] <= max[1]).collect();
    let mut z = min[1];
    while z < max[1] {
        let zc = z + row / 2.0;
        let near: Vec<&Vec<[f32; 2]>> = lots.iter().filter(|(_, (lo, hi))| lo[1] - row <= zc && hi[1] + row >= zc).map(|(l, _)| *l).collect();
        let free = |x: f32| poly::contains(area, [x, zc]) && !near.iter().any(|l| poly::contains(l, [x, zc]));
        let mut start: Option<f32> = None;
        let mut x = min[0];
        while x <= max[0] + row {
            let xc = x + row / 2.0;
            match (start, xc <= max[0] && free(xc)) {
                (None, true) => start = Some(x),
                (Some(x0), false) => {
                    super::streets::up_tri(m, [x0, y, z], [x0, y, z + row], [x, y, z + row], color);
                    super::streets::up_tri(m, [x0, y, z], [x, y, z + row], [x, y, z], color);
                    start = None;
                }
                _ => {}
            }
            x += row;
        }
        z += row;
    }
}

/// The closed ring `pts` with every corner rounded by `radius` (`poly::fillet`).
fn round_ring(pts: &[[f32; 2]], radius: f32) -> Vec<[f32; 2]> {
    let n = pts.len();
    if n < 3 || radius <= 0.0 {
        return pts.to_vec();
    }
    // open the ring in the middle of its first edge, so every corner is inside
    let mid = [(pts[0][0] + pts[1][0]) / 2.0, (pts[0][1] + pts[1][1]) / 2.0];
    let mut open = vec![mid];
    open.extend_from_slice(&pts[1..]);
    open.extend([pts[0], mid]);
    let mut out = poly::fillet(&open, radius, 20.0, 10.0);
    out.pop();
    out
}

fn hash(seed: u64, key: u64, i: u64) -> u64 {
    let mut h = seed ^ key.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ i.wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^ (h >> 29)
}

fn dist_to_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l2 = d[0] * d[0] + d[1] * d[1];
    let t = if l2 < 1e-9 { 0.0 } else { (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0) };
    (p[0] - a[0] - d[0] * t).hypot(p[1] - a[1] - d[1] * t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn block(kind: &str) -> Block {
        Block::list(&json!({"blocks": [{
            "kind": kind, "central": true, "area_m2": 6400,
            "outline": [[0, 0], [800, 0], [800, 800], [0, 800]],
        }]}))
        .remove(0)
    }

    #[test]
    fn blocks_read_metres_and_parks_get_lawn_paths_and_trees() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let style = crate::world::style::WorldStyle::builtin().unwrap()
            .plots;
        let b = block("park");
        assert_eq!((b.kind, b.anchor()), (Kind::Park, (40.0, 40.0)));
        let p = build(&kit, 1, &b, 0, &style, None, &[]);
        assert!(p.mesh.triangle_count() > 10 && !p.trees.is_empty());
        // trees and the keepout stay inside the moved-in outline
        let lo = style.block_inset_m as f64;
        assert!(p.trees.iter().all(|(t, _)| t.0 > lo && t.0 < 80.0 - lo && t.1 > lo && t.1 < 80.0 - lo));
        assert_eq!(p.keepout.len(), 4);
        let m = build(&kit, 1, &block("market"), 1, &style, Some((40.0, 40.0)), &[]);
        // the fountain in the middle, stalls in rows around it
        assert_eq!(m.props[0], (style.park_props[0].clone(), (40.0, 40.0), 0.0));
        assert!(m.props.len() > 8, "{} market props", m.props.len());
        assert!(m.props[1..].iter().all(|(id, at, _)| style.market_stalls.contains(id) && (at.0 - 40.0).hypot(at.1 - 40.0) >= f64::from(style.market_stall_clear_m)));
        assert!(m.mesh.normals.iter().all(|n| n[1] > 0.99), "the market faces up");
        // Keith's screenshot 09.12.2026: square corners stuck out over the
        // rounded curbs and the paving flickered with the sidewalk below
        let curb = kit.num("road.curb_height");
        assert!(m.mesh.positions.iter().all(|p| p[1] > curb), "the market lies above the sidewalk");
        // local metres round the block's middle: a corner at ±(40 - inset)
        let c = 40.0 - style.market_paving_inset_m;
        assert!(
            m.mesh.positions.iter().all(|p| (p[0].abs() - c).hypot(p[2].abs() - c) > 1.0),
            "the market's corners are rounded"
        );
        // a central housing block is a lawn under its plots, in the lawn
        // colour, below the yards and with as many trees as elsewhere
        let central = build(&kit, 1, &block("housing"), 2, &style, None, &[]);
        assert!(!central.mesh.is_empty() && !central.trees.is_empty());
        assert!(central.mesh.colors.iter().all(|&c| c == kit.color("block.courtyard")));
        assert!(central.mesh.normals.iter().all(|n| n[1] > 0.99), "the courtyard lawn faces up");
        // ... and leaves out the plots: none of its faces lies on one
        let plots = [vec![(0.0, 0.0), (80.0, 0.0), (80.0, 40.0), (0.0, 40.0)]];
        let lawn = build(&kit, 1, &block("housing"), 2, &style, None, &plots).mesh;
        let b = block("housing");
        let tris = lawn.positions.as_chunks::<3>().0;
        assert!(!tris.is_empty());
        for t in tris {
            let c = [(t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][2] + t[1][2] + t[2][2]) / 3.0];
            assert!(!poly::contains(&plots[0].iter().map(|&p| b.local(p)).collect::<Vec<_>>(), c), "lawn under a plot at {c:?}");
        }
    }

    fn grid_park(kind: &str, w_dm: i32, h_dm: i32, sides: [bool; 4]) -> Block {
        let side = |s: bool| if s { json!({"class": "street", "usage": "mixed", "segment": 0}) } else { Value::Null };
        Block::list(&json!({"blocks": [{
            "kind": "park", "central": false, "area_m2": w_dm * h_dm / 100,
            "outline": [[-50, -50], [w_dm + 50, -50], [w_dm + 50, h_dm + 50], [-50, h_dm + 50]],
            "cell": {"rect": {"x_dm": 0, "y_dm": 0, "w_dm": w_dm, "h_dm": h_dm}, "cut": [0, 0, 0, 0],
                     "sides": sides.map(side), "diagonals": [null, null, null, null]},
            "park": if kind.is_empty() { Value::Null } else { json!({"kind": kind, "entrances": []}) },
        }]}))
        .remove(0)
    }

    /// The lawn of a test park: 2 m beyond its grid land.
    fn lawn(b: &Block) -> Vec<[f32; 2]> {
        poly::inset(&b.outline.iter().map(|&p| b.local(p)).collect::<Vec<_>>(), 3.0)
    }

    #[test]
    fn grid_parks_get_entrances_on_street_sides_paths_in_the_grid_and_a_middle() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let style = crate::world::style::WorldStyle::builtin().unwrap().plots;
        // 80 by 60 m, streets on three sides
        let b = grid_park("playground", 800, 600, [true, true, true, false]);
        assert!(b.cell.is_some() && b.park.as_ref().map(|p| p.kind) == Some(ParkKind::Playground));
        let plan = park_plan(&b, &style, 1, 7, &lawn(&b)).expect("a plan");
        assert_eq!(plan.kind, Some(ParkKind::Playground));
        // every path runs at 0, 90 or 45 degrees
        for [a, c] in &plan.paths {
            let (dx, dz) = ((c[0] - a[0]).abs(), (c[1] - a[1]).abs());
            assert!(dx < 1e-3 || dz < 1e-3 || (dx - dz).abs() < 1e-3, "{a:?} {c:?}");
        }
        // the ways in reach out over the edge on every street side, none on the west
        let land = |p: [f32; 2]| b.face(p);
        let outside = |s: &[[f32; 2]; 2]| { let f = land(s[0]); f.0 < 0.0 || f.0 > 80.0 || f.1 < 0.0 || f.1 > 60.0 };
        let ways: Vec<(f64, f64)> = plan.paths.iter().filter(|s| outside(s)).map(|s| land(s[0])).collect();
        assert_eq!(ways.len(), 5, "two on the 80 m sides, one on the east: {ways:?}");
        assert!(ways.iter().all(|w| w.0 > 0.0), "no entrance on the west: {ways:?}");
        // the middle sits on 2 m lines, the round path keeps clear of it
        let m = land(plan.middle);
        assert!((m.0 / 2.0).fract().abs() < 1e-6 && (m.1 / 2.0).fract().abs() < 1e-6, "{m:?}");
        assert!(plan.paths.len() >= 3 + 8, "ways plus the round path: {}", plan.paths.len());
        assert!(!plan.benches.is_empty());
        let parts = build(&kit, 1, &b, 7, &style, None, &[]);
        assert!(!parts.trees.is_empty());
        let (lo, hi) = ([plan.middle[0] - plan.half[0], plan.middle[1] - plan.half[1]], [plan.middle[0] + plan.half[0], plan.middle[1] + plan.half[1]]);
        assert!(parts.trees.iter().all(|(t, _)| { let p = b.local(*t); p[0] < lo[0] || p[0] > hi[0] || p[1] < lo[1] || p[1] > hi[1] }), "no tree on the playground");
        // a small park has no round path and falls back from a fountain to a small square
        let small = grid_park("fountain", 300, 300, [true; 4]);
        let plan = park_plan(&small, &style, 1, 8, &lawn(&small)).unwrap();
        assert_eq!(plan.kind, Some(ParkKind::Meadow));
        let out_small = |s: &&[[f32; 2]; 2]| { let f = small.face(s[0]); f.0 < 0.0 || f.0 > 30.0 || f.1 < 0.0 || f.1 > 30.0 };
        assert_eq!(plan.paths.iter().filter(out_small).count(), 4);
        // entrances the game names, also at a cut corner, lead in at 45 degrees there
        let mut named = grid_park("meadow", 800, 600, [true; 4]);
        named.park.as_mut().unwrap().entrances = vec![((40.0, 0.0), inward("s")), ((0.0, 4.0), inward("sw"))];
        let plan = park_plan(&named, &style, 1, 10, &lawn(&named)).unwrap();
        let south = plan.paths.iter().find(|s| named.face(s[0]).1 < 0.0 && named.face(s[0]).0 > 0.0).expect("way in from the south");
        assert!(named.face(south[1]).1 > named.face(south[0]).1 && (south[1][0] - south[0][0]).abs() < 1e-3, "south entrance leads north");
        let diag = plan.paths.iter().find(|s| named.face(s[0]).0 < 0.0).expect("way in from the cut corner");
        assert!(((diag[1][0] - diag[0][0]).abs() - (diag[1][1] - diag[0][1]).abs()).abs() < 1e-3, "45 degrees: {diag:?}");
        // without a name from the game the kind still comes out the same every time
        let free = grid_park("", 800, 600, [true; 4]);
        assert_eq!(park_plan(&free, &style, 1, 9, &lawn(&free)).unwrap().kind, park_plan(&free, &style, 1, 9, &lawn(&free)).unwrap().kind);
    }

    #[test]
    fn small_squares_are_paved_with_trees_and_benches() {
        // a town square is paved flush with the sidewalk, with trees
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let style = crate::world::style::WorldStyle::builtin().unwrap().plots;
        let b = block("square");
        assert_eq!(b.kind, Kind::Square);
        let p = build(&kit, 1, &b, 4, &style, None, &[]);
        assert!(!p.trees.is_empty() && !p.keepout.is_empty());
        assert!(p.mesh.colors.contains(&kit.color("road.sidewalk")));
    }

    #[test]
    fn the_inside_of_a_housing_block_is_meadow_with_trees_clear_of_the_plots() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let style = crate::world::style::WorldStyle::builtin().unwrap().plots;
        let mut b = block("housing");
        b.central = false;
        // plots take the south half of the 80 m block
        let plots = [vec![(0.0, 0.0), (80.0, 0.0), (80.0, 40.0), (0.0, 40.0)]];
        let p = build(&kit, 1, &b, 3, &style, None, &plots);
        assert!(p.mesh.is_empty() && p.keepout.is_empty());
        assert!(!p.trees.is_empty());
        assert!(p.trees.iter().all(|((_, y), _)| *y >= 40.0 + f64::from(style.inside_tree_clear_m) - 1e-3));
    }
}
