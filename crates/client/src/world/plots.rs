//! Plots of the city view (`city.plots`) and what the view builds on them
//! besides the house: lawns, garden paths and fences around detached
//! houses, a firewall that closes an open row end, and parks
//! (`city.streets` parks) with lawn, paths, a pond and trees.
//!
//! A plot's own frame: +Z is the front (towards the street, `front_deg`),
//! +X to the left seen from the house (the procgen convention), the plot
//! centre at the origin. Display only: nothing here feeds back into the game.

use super::frame::WorldFrame;
use super::terrain::HeightGrid;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use procgen::linear::Boundary;
use procgen::mesh::Place;
use procgen::Kit;
use serde_json::Value;

/// One plot in face metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plot {
    pub id: u64,
    pub centre: (f64, f64),
    /// Compass bearing of the front: 0 is +y (north), clockwise.
    pub front_deg: f32,
    pub width: f32,
    pub depth: f32,
    pub attached: bool,
    pub central: bool,
    pub landmark: bool,
    pub open_left: bool,
    pub open_right: bool,
    pub building: Option<u64>,
    /// House centre (face metres), width along the street, depth.
    pub house: Option<((f64, f64), f32, f32)>,
}

impl Plot {
    pub fn list(v: &Value) -> Vec<Plot> {
        let m = |x: &Value| x.as_f64().unwrap_or(0.0) / 10.0;
        let flag = |p: &Value, k: &str| p[k].as_bool().unwrap_or(false);
        v["plots"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Plot {
                id: p["id"].as_u64().unwrap_or(0),
                centre: (m(&p["x_dm"]), m(&p["y_dm"])),
                front_deg: p["front_deg"].as_f64().unwrap_or(0.0) as f32,
                width: m(&p["width_dm"]) as f32,
                depth: m(&p["depth_dm"]) as f32,
                attached: flag(p, "attached"),
                central: flag(p, "central"),
                landmark: flag(p, "landmark"),
                open_left: flag(p, "open_left"),
                open_right: flag(p, "open_right"),
                building: p["building"].as_u64(),
                house: p["house"].is_object().then(|| {
                    let h = &p["house"];
                    ((m(&h["x_dm"]), m(&h["y_dm"])), m(&h["width_dm"]) as f32, m(&h["depth_dm"]) as f32)
                }),
            })
            .collect()
    }

    /// Unit vector of the front in face coordinates.
    pub fn front(&self) -> (f32, f32) {
        let a = self.front_deg.to_radians();
        (a.sin(), a.cos())
    }

    /// Rotation about +Y (procgen `Place` yaw) that turns +Z to the front.
    pub fn yaw(&self) -> f32 {
        let (dx, dy) = self.front();
        // face +y is scene -Z
        dx.atan2(-dy)
    }

    /// A face point in the plot's own frame (x, z).
    pub fn local(&self, p: (f64, f64)) -> [f32; 2] {
        let (sx, sz) = ((p.0 - self.centre.0) as f32, -((p.1 - self.centre.1) as f32));
        let (s, c) = self.yaw().sin_cos();
        // inverse of procgen's rot_y
        [sx * c - sz * s, sx * s + sz * c]
    }
}

/// A park of the city (`city.streets` parks), face metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Park {
    pub centre: (f64, f64),
    pub radius: f32,
}

impl Park {
    pub fn list(streets: &Value) -> Vec<Park> {
        streets["parks"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Park {
                centre: (
                    p["x_dm"].as_f64().unwrap_or(0.0) / 10.0,
                    p["y_dm"].as_f64().unwrap_or(0.0) / 10.0,
                ),
                radius: p["radius_dm"].as_f64().unwrap_or(0.0) as f32 / 10.0,
            })
            .collect()
    }
}

/// The market square (`city.streets` square): paved disc in its own frame
/// at sidewalk height with slab joints on the square inside it.
pub fn square(kit: &Kit, radius: f32) -> procgen::Mesh {
    let mut m = procgen::Mesh::new();
    let y = kit.num("road.curb_height");
    let paving = kit.color("road.sidewalk");
    let n = 32;
    let p = |i: usize| {
        let a = i as f32 / n as f32 * std::f32::consts::TAU;
        [radius * a.cos(), y, radius * a.sin()]
    };
    for i in 0..n {
        // counter-clockwise seen from above: centre, next, this
        m.tri([0.0, y, 0.0], p(i + 1), p(i), paving);
    }
    let side = radius * std::f32::consts::SQRT_2 * 0.98;
    m.extend(&procgen::town::paving_joints(kit, side, side, y + kit.num("road.paint_lift")));
    m
}

/// Places where no scatter object (tree, rock) may stand: houses, the
/// square, parks. Discs in face metres, bucketed for quick lookups.
/// Centre and radius, face metres.
type Disc = ((f64, f64), f64);

#[derive(Default)]
pub struct Keepout {
    cells: HashMap<(i64, i64), Vec<Disc>>,
}

impl Keepout {
    const CELL: f64 = 32.0;

    pub fn add(&mut self, c: (f64, f64), r: f64) {
        let k = |v: f64| (v / Self::CELL).floor() as i64;
        for i in k(c.0 - r)..=k(c.0 + r) {
            for j in k(c.1 - r)..=k(c.1 + r) {
                self.cells.entry((i, j)).or_default().push((c, r));
            }
        }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        let key = ((x / Self::CELL).floor() as i64, (y / Self::CELL).floor() as i64);
        self.cells
            .get(&key)
            .is_some_and(|l| l.iter().any(|&(c, r)| (c.0 - x).hypot(c.1 - y) < r))
    }
}

/// Firewall closing an open row end, in the house model's frame (front +Z,
/// pivot bottom centre): a wall `thickness` thick against the side wall at
/// x = `side` · w/2 (+1 left, -1 right seen from the house), as deep as the
/// house, up to `eave` high with a gable to `ridge` in the middle. Covers the
/// ragged edge the row models leave where the neighbour would stand.
#[derive(Clone, Copy, Debug)]
pub struct EndWall {
    /// House footprint: width along the street, depth.
    pub w: f32,
    pub d: f32,
    pub eave: f32,
    pub ridge: f32,
    pub side: f32,
    pub thickness: f32,
    pub facade: u8,
}

pub fn end_wall(kit: &Kit, wall: EndWall) -> procgen::Mesh {
    let EndWall { w, d, eave, ridge, side, thickness, facade } = wall;
    let (x0, x1) = if side > 0.0 { (w / 2.0, w / 2.0 + thickness) } else { (-w / 2.0 - thickness, -w / 2.0) };
    let (z0, z1) = (-d / 2.0, d / 2.0);
    let mut m = procgen::town::gap_filler(kit, &[[x0, z0], [x1, z0], [x1, z1], [x0, z1]], eave, facade);
    // gable on top: a triangular prism along x
    let cap = kit.darker(facade, 1);
    let centre = [(x0 + x1) / 2.0, (eave + ridge) / 2.0, 0.0];
    for x in [x0, x1] {
        m.convex_tri([x, eave, z0], [x, eave, z1], [x, ridge, 0.0], centre, facade);
    }
    m.convex_quad([[x0, eave, z0], [x1, eave, z0], [x1, ridge, 0.0], [x0, ridge, 0.0]], centre, cap);
    m.convex_quad([[x0, eave, z1], [x1, eave, z1], [x1, ridge, 0.0], [x0, ridge, 0.0]], centre, cap);
    m
}

/// Garden of a detached house in the plot frame: lawn over the plot, a
/// slab path from the street to the front door, a fence or hedge along the
/// sides and the back and a low fence along the front with a gap for the path.
pub fn garden(kit: &Kit, seed: u64, plot: &Plot) -> procgen::Mesh {
    let mut m = procgen::Mesh::new();
    let (w, d) = (plot.width - 0.3, plot.depth - 0.3);
    m.extend(&procgen::town::lawn(kit, w, d));
    let (hw, hd) = (w / 2.0, d / 2.0);
    if let Some((h, _, house_d)) = plot.house {
        let c = plot.local(h);
        let door = [c[0], c[1] + house_d / 2.0 + 0.3];
        if hd - door[1] > 0.8 {
            m.extend(&procgen::town::garden_path(kit, seed, &[door, [c[0], hd]], plot.id));
            let gap = 0.9;
            let kind = if plot.id.is_multiple_of(3) { Boundary::Hedge } else { Boundary::Picket };
            let back = [[-hw, hd], [-hw, -hd], [hw, -hd], [hw, hd]];
            m.extend(&procgen::linear::boundary(kit, seed, kind, &back, 0, plot.id * 4));
            for (n, pts) in [[[-hw, hd], [c[0] - gap, hd]], [[c[0] + gap, hd], [hw, hd]]].iter().enumerate() {
                if (pts[1][0] - pts[0][0]).abs() > 0.5 {
                    m.extend(&procgen::linear::boundary(kit, seed, Boundary::Picket, pts, 0, plot.id * 4 + 1 + n as u64));
                }
            }
        }
    }
    m
}

/// Park in its own frame: lawn square, two crossing slab paths, a pond in the
/// middle of a large park. Trees come as model instances (`park_trees`).
pub fn park(kit: &Kit, seed: u64, park: &Park, key: u64) -> procgen::Mesh {
    let mut m = procgen::Mesh::new();
    let side = park.radius * 1.5;
    m.extend(&procgen::town::lawn(kit, side, side));
    let h = side / 2.0 - 0.5;
    m.extend(&procgen::town::garden_path(kit, seed, &[[-h, 0.0], [h, 0.0]], key * 4));
    m.extend(&procgen::town::garden_path(kit, seed, &[[0.0, -h], [0.0, h]], key * 4 + 1));
    if park.radius > 15.0 {
        let pond = procgen::town::pond(kit, seed, park.radius * 0.18, key);
        m.extend_placed(&pond, &Place::at([side * 0.22, 0.0, side * 0.22]));
    }
    m
}

/// Tree places in a park (face metres): a ring inside the lawn's edge.
pub fn park_trees(park: &Park, key: u64) -> Vec<((f64, f64), usize)> {
    let r = f64::from(park.radius) * 0.62;
    let n = ((r * std::f64::consts::TAU) / 9.0).floor().max(3.0) as usize;
    (0..n)
        .map(|i| {
            let a = (i as f64 + 0.5) / n as f64 * std::f64::consts::TAU + key as f64;
            ((park.centre.0 + r * a.cos(), park.centre.1 + r * a.sin()), i)
        })
        .collect()
}

/// Draped meshes per terrain chunk: places each piece by its anchor (face
/// metres) in the scene and lifts every vertex onto the terrain.
#[derive(Default)]
pub struct Drape {
    pub chunks: HashMap<(usize, usize), procgen::Mesh>,
}

impl Drape {
    pub fn put(&mut self, grid: &HeightGrid, frame: &WorldFrame, chunk_cells: usize, anchor: (f64, f64), mesh: &procgen::Mesh, yaw: f32) {
        let Some((i, j)) = grid.cell_of(anchor.0, anchor.1) else {
            return;
        };
        let c = frame.to_scene(anchor.0, anchor.1, 0.0);
        self.chunks
            .entry((i / chunk_cells, j / chunk_cells))
            .or_default()
            .extend_placed(mesh, &Place::at([c.x, 0.0, c.z]).yaw(yaw));
    }

    pub fn finish(self, kit: &Kit, grid: &HeightGrid, frame: &WorldFrame, lift: f32) -> HashMap<(usize, usize), Mesh> {
        self.chunks
            .into_iter()
            .map(|(chunk, mut mesh)| {
                mesh.deform(|p| {
                    let (fx, fy) = frame.to_face(Vec3::new(p[0], 0.0, p[2]));
                    [p[0], p[1] + grid.height_at(fx, fy) + lift, p[2]]
                });
                (chunk, super::streets::to_bevy(&mesh, kit))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn plot(front_deg: f64) -> Plot {
        Plot::list(&json!({"plots": [{
            "id": 7, "x_dm": 1000, "y_dm": 2000, "front_deg": front_deg, "width_dm": 140, "depth_dm": 300,
            "attached": false, "open_left": true, "building": 3,
            "house": {"x_dm": 1000, "y_dm": 1950, "width_dm": 100, "depth_dm": 120},
        }]}))
        .remove(0)
    }

    #[test]
    fn plots_read_metres_and_the_front_points_along_the_bearing() {
        let p = plot(90.0);
        assert_eq!(p.centre, (100.0, 200.0));
        assert_eq!((p.width, p.depth), (14.0, 30.0));
        assert!(p.open_left && !p.open_right && p.building == Some(3));
        let (dx, dy) = p.front();
        assert!((dx - 1.0).abs() < 1e-6 && dy.abs() < 1e-6, "90 degrees is east");
        // a point 5 m in front of the centre lies at +Z in the plot frame
        let l = p.local((105.0, 200.0));
        assert!(l[0].abs() < 1e-4 && (l[1] - 5.0).abs() < 1e-4, "{l:?}");
        // the house 5 m south of a north-facing plot's centre lies at -Z
        let l = plot(0.0).local((100.0, 195.0));
        assert!(l[0].abs() < 1e-4 && (l[1] + 5.0).abs() < 1e-4, "{l:?}");
    }

    #[test]
    fn end_walls_stand_against_the_open_side_and_reach_the_ridge() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let b = end_wall(&kit, EndWall { w: 8.0, d: 12.0, eave: 11.0, ridge: 15.0, side: -1.0, thickness: 0.3, facade: 0 }).bounds().unwrap();
        assert!((b.max[0] + 4.0).abs() < 1e-4 && (b.min[0] + 4.3).abs() < 1e-4);
        assert!((b.max[1] - 15.0).abs() < 1e-4 && (b.size()[2] - 12.0).abs() < 1e-4);
        let g = garden(&kit, 1, &plot(0.0));
        assert!(g.triangle_count() > 20);
        let sq = square(&kit, 20.0);
        assert!(sq.normals.iter().all(|n| n[1] > 0.99), "the square faces up");
    }

    #[test]
    fn keepout_finds_discs_across_bucket_edges() {
        let mut k = Keepout::default();
        k.add((31.0, 0.0), 5.0);
        assert!(k.contains(34.0, 1.0) && k.contains(28.0, -1.0));
        assert!(!k.contains(40.0, 0.0));
    }
}
