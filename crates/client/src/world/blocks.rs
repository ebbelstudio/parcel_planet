//! Blocks of the city view that hold no houses (`city.blocks`): the market
//! square is paved with a fountain, parks get a lawn, slab paths from the
//! middle to the longest edges, a pond in a large park and trees, a small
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
}

/// One block in face metres.
#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub kind: Kind,
    pub central: bool,
    pub area_m2: f32,
    pub outline: Vec<(f64, f64)>,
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

/// What the view puts on a block: the draped mesh in the block frame,
/// trees (model index into `park_trees`) and props (model id) at face
/// positions, and the area where no scatter may stand (face metres).
#[derive(Default)]
pub struct BlockParts {
    pub mesh: procgen::Mesh,
    pub trees: Vec<((f64, f64), usize)>,
    pub props: Vec<(String, (f64, f64))>,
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
    let inset = if block.kind == Kind::Market { style.market_inset_m } else { style.block_inset_m };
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
            let y = kit.num("road.curb_height");
            poly::fill(&mut out.mesh, &area, y, kit.color("road.sidewalk"));
            let centre = fountain.map(|f| block.local(f)).filter(|&c| poly::contains(&area, c));
            if let Some(c) = centre.or(middle_inside.then_some(mid)) {
                let side = style.market_joints_m;
                let joints = procgen::town::paving_joints(kit, side, side, y + kit.num("road.paint_lift"));
                out.mesh.extend_placed(&joints, &Place::at([c[0], 0.0, c[1]]));
                if let Some(prop) = style.park_props.first() {
                    out.props.push((prop.clone(), block.face(c)));
                }
            }
        }
        Kind::Park | Kind::Green => {
            poly::fill(&mut out.mesh, &area, lawn_y, kit.color("garden.lawn"));
            let mut paths: Vec<[[f32; 2]; 2]> = Vec::new();
            if block.kind == Kind::Park && middle_inside {
                // paths from the middle to the three longest edges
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
                if block.area_m2 >= style.pond_min_m2 {
                    let r = (block.area_m2.sqrt() * 0.08).min(9.0);
                    let at = [mid[0] + r * 1.6, mid[1] + r * 1.6];
                    if poly::contains(&area, at) {
                        out.mesh.extend_placed(&procgen::town::pond(kit, seed, r, key), &Place::at([at[0], 0.0, at[1]]));
                        paths.push([at, at]);
                    }
                }
                if let Some(prop) = style.park_props.get(1) {
                    out.props.push((prop.clone(), block.face([mid[0] - 6.0, mid[1]])));
                }
            }
            // trees on a loose grid inside, clear of the paths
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
                    let clear = paths.iter().all(|s| dist_to_segment(p, s[0], s[1]) > 3.5);
                    if poly::contains(&inner, p) && clear && (h >> 16) % 10 < 7 {
                        out.trees.push((block.face(p), (h >> 24) as usize));
                    }
                    i += 1;
                    x += spacing;
                }
                z += spacing;
            }
        }
        Kind::Housing => {}
    }
    out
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
        assert_eq!(m.props.len(), 1);
        assert!(m.mesh.normals.iter().all(|n| n[1] > 0.99), "the market faces up");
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
