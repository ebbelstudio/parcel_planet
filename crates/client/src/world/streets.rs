//! Street surfaces from the procedural street kit (`procgen::roads`) along
//! the city's street network (`roads::StreetNet`): a straight piece on every
//! segment, narrowed to the width the game gives the street class, trimmed
//! where it meets others, and a junction plate at every node where streets
//! meet at any angle (asphalt fan, sidewalk wedges between the arms). Stop
//! lines mark where side streets meet a junction, lamps line the bigger
//! streets. Pieces are draped over the terrain and merged into one mesh per
//! terrain chunk, drawn with vertex colours and one shared material.

use super::frame::WorldFrame;
use super::roads::StreetNet;
use super::terrain::HeightGrid;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use procgen::mesh::{Place, V3};
use procgen::roads::{RoadClass, RoadState};
use procgen::Kit;

/// How the streets of a city are drawn.
#[derive(Clone, Copy)]
pub struct Layout {
    pub seed: u64,
    /// Terrain cells per chunk side.
    pub chunk_cells: usize,
    /// Height above the terrain, metres.
    pub lift: f32,
}

/// Street class from its key (`lane`, `street`, `main`, `avenue`).
pub fn class_of(key: &str) -> Option<RoadClass> {
    RoadClass::ALL.into_iter().find(|c| c.key() == key)
}

/// One arm of a junction in the scene plane: unit direction away from the
/// node, half carriageway and half full width (both as drawn).
#[derive(Clone, Copy, Debug)]
struct Arm {
    dir: Vec2,
    half_road: f32,
    half_width: f32,
}

/// Sideways scale that narrows the kit's cross-section to the game's width.
fn squeeze(kit: &Kit, class: RoadClass, width: f64) -> f32 {
    (width as f32 / class.total_width(kit)).clamp(0.3, 1.5)
}

/// How far the straight pieces stay back from a node so that neighbouring
/// arms do not overlap: the larger half width over tan(angle / 2) for every
/// pair of neighbouring arms.
fn trim(arms: &[Arm]) -> f32 {
    if arms.len() < 2 {
        return 0.0;
    }
    let mut t: f32 = 0.0;
    for i in 0..arms.len() {
        let (a, b) = (arms[i], arms[(i + 1) % arms.len()]);
        let angle = angle_between(a.dir, b.dir);
        if angle < std::f32::consts::PI - 1e-3 {
            t = t.max(a.half_width.max(b.half_width) / (angle / 2.0).tan().max(0.05));
        }
    }
    let widest = arms.iter().map(|a| a.half_width).fold(0.0, f32::max);
    t.min(3.0 * widest)
}

/// Counter-clockwise angle (scene x towards z) from `a` to `b`, 0..2π.
fn angle_between(a: Vec2, b: Vec2) -> f32 {
    (b.y.atan2(b.x) - a.y.atan2(a.x)).rem_euclid(std::f32::consts::TAU)
}

/// Adds a triangle facing up whatever the winding.
pub fn up_tri(m: &mut procgen::Mesh, a: V3, b: V3, c: V3, color: u8) {
    let cross_y = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
    if cross_y >= 0.0 {
        m.tri(a, b, c, color);
    } else {
        m.tri(a, c, b, color);
    }
}

/// Junction plate at the origin: asphalt between the carriageway ends of all
/// arms, sidewalk wedges between neighbouring arms. Arms sorted by angle.
fn junction_plate(kit: &Kit, arms: &[Arm], t: f32) -> procgen::Mesh {
    let mut m = procgen::Mesh::new();
    let road_y = kit.num("road.surface_height");
    let walk_y = kit.num("road.curb_height");
    let (asphalt, walk) = (kit.color("road.asphalt"), kit.color("road.sidewalk"));
    let at = |p: Vec2, y: f32| -> V3 { [p.x, y, p.y] };
    let left = |d: Vec2| Vec2::new(-d.y, d.x);
    let o = [0.0, road_y, 0.0];
    for i in 0..arms.len() {
        let (a, b) = (arms[i], arms[(i + 1) % arms.len()]);
        let (ca, cb) = (a.dir * t, b.dir * t);
        // the side of arm a facing arm b, and the side of b facing a
        let (na, nb) = (left(a.dir), -left(b.dir));
        let (ra, rb) = (ca + na * a.half_road, cb + nb * b.half_road);
        let (wa, wb) = (ca + na * a.half_width, cb + nb * b.half_width);
        up_tri(&mut m, o, at(ca - na * a.half_road, road_y), at(ra, road_y), asphalt);
        up_tri(&mut m, o, at(ra, road_y), at(rb, road_y), asphalt);
        if arms.len() > 1 {
            up_tri(&mut m, at(ra, walk_y), at(wa, walk_y), at(wb, walk_y), walk);
            up_tri(&mut m, at(ra, walk_y), at(wb, walk_y), at(rb, walk_y), walk);
        }
    }
    m
}

/// Street meshes per terrain chunk.
pub fn build(
    kit: &Kit,
    layout: &Layout,
    net: &StreetNet,
    grid: &HeightGrid,
    frame: &WorldFrame,
) -> HashMap<(usize, usize), Mesh> {
    let Layout { seed, chunk_cells, lift } = *layout;
    let scene = |n: usize| {
        let p = frame.to_scene(net.nodes[n].0, net.nodes[n].1, 0.0);
        Vec2::new(p.x, p.z)
    };
    // Arms and trim of every node.
    let mut arms: Vec<Vec<(usize, Arm)>> = vec![Vec::new(); net.nodes.len()];
    for (si, s) in net.segments.iter().enumerate() {
        let k = squeeze(kit, s.class, s.width);
        let half_road = s.class.carriageway(kit) / 2.0 * k;
        let half_width = s.width as f32 / 2.0;
        let d = (scene(s.b) - scene(s.a)).normalize_or_zero();
        arms[s.a].push((si, Arm { dir: d, half_road, half_width }));
        arms[s.b].push((si, Arm { dir: -d, half_road, half_width }));
    }
    for a in &mut arms {
        a.sort_by(|x, y| x.1.dir.y.atan2(x.1.dir.x).total_cmp(&y.1.dir.y.atan2(y.1.dir.x)));
    }
    let trims: Vec<f32> = arms
        .iter()
        .map(|a| trim(&a.iter().map(|x| x.1).collect::<Vec<_>>()))
        .collect();

    let mut chunks: HashMap<(usize, usize), procgen::Mesh> = HashMap::default();
    let mut put = |centre: Vec2, mesh: &procgen::Mesh, place: Place| {
        let (fx, fy) = frame.to_face(Vec3::new(centre.x, 0.0, centre.y));
        if let Some((i, j)) = grid.cell_of(fx, fy) {
            chunks
                .entry((i / chunk_cells, j / chunk_cells))
                .or_default()
                .extend_placed(mesh, &place);
        }
    };
    let marking_y = kit.num("road.surface_height") + kit.num("road.paint_lift");
    for (si, s) in net.segments.iter().enumerate() {
        let (pa, pb) = (scene(s.a), scene(s.b));
        let len = pa.distance(pb);
        if len < 0.1 {
            continue;
        }
        let d = (pb - pa) / len;
        let (mut ta, mut tb) = (trims[s.a], trims[s.b]);
        if ta + tb > len - 0.5 {
            let f = (len - 0.5).max(0.0) / (ta + tb);
            ta *= f;
            tb *= f;
        }
        let piece_len = len - ta - tb;
        let centre = pa + d * (ta + piece_len / 2.0);
        let yaw = d.x.atan2(d.y);
        let k = squeeze(kit, s.class, s.width);
        let mesh = procgen::roads::straight(kit, seed, s.class, RoadState::Finished, piece_len, si as u64);
        put(centre, &mesh, Place::at([centre.x, 0.0, centre.y]).yaw(yaw).scaled([k, 1.0, 1.0]));
        // lamps on one side of streets, on both sides of main roads
        if s.class != RoadClass::Lane && piece_len > 6.0 {
            let (a, b) = (pa + d * (ta + 2.0), pb - d * (tb + 2.0));
            let offset = s.width as f32 / 2.0 - 0.6;
            let mut sides = vec![[[a.x, a.y], [b.x, b.y]]];
            if s.class != RoadClass::Street {
                sides.push([[b.x, b.y], [a.x, a.y]]);
            }
            for (n, pts) in sides.iter().enumerate() {
                let lamps = procgen::linear::lamps_along(kit, seed, pts, offset, (si * 2 + n) as u64);
                put(centre, &lamps, Place::default());
            }
        }
    }
    for (node, list) in arms.iter().enumerate() {
        if list.len() < 2 {
            continue;
        }
        let c = scene(node);
        let a: Vec<Arm> = list.iter().map(|x| x.1).collect();
        let t = trims[node];
        put(c, &junction_plate(kit, &a, t), Place::at([c.x, 0.0, c.y]));
        // stop lines where smaller streets meet a junction of three or more
        let biggest = a.iter().map(|x| x.half_width).fold(0.0, f32::max);
        if a.len() >= 3 {
            for arm in a.iter().filter(|x| x.half_width < biggest) {
                let travel = -arm.dir;
                let yaw = travel.x.atan2(travel.y);
                // lane centre: half a lane to the right of travel (+X is left)
                let right = Vec2::new(-yaw.cos(), yaw.sin());
                let p = c + arm.dir * (t + 0.3) + right * (arm.half_road / 2.0);
                let line = procgen::town::stop_line(kit, arm.half_road * 0.9, marking_y);
                put(c, &line, Place::at([p.x, 0.0, p.y]).yaw(yaw));
            }
        }
    }
    chunks
        .into_iter()
        .map(|(chunk, mut mesh)| {
            mesh.deform(|p| {
                let (fx, fy) = frame.to_face(Vec3::new(p[0], 0.0, p[2]));
                [p[0], p[1] + grid.height_at(fx, fy) + lift, p[2]]
            });
            (chunk, to_bevy(&mesh, kit))
        })
        .collect()
}

/// Engine mesh with vertex colours (see the `procgen` crate docs).
pub fn to_bevy(mesh: &procgen::Mesh, kit: &Kit) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, mesh.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, mesh.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, mesh.linear_colors(&kit.palette))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arm(deg: f32, hw: f32) -> Arm {
        let a = deg.to_radians();
        Arm { dir: Vec2::new(a.cos(), a.sin()), half_road: hw / 2.0, half_width: hw }
    }

    #[test]
    fn straight_through_needs_no_trim_and_crossings_trim_by_half_width() {
        assert!(trim(&[arm(0.0, 5.0), arm(180.0, 5.0)]) < 1e-3);
        let t = trim(&[arm(0.0, 5.0), arm(90.0, 4.0), arm(180.0, 5.0), arm(270.0, 4.0)]);
        assert!((t - 5.0).abs() < 1e-3);
        // a sharp fork needs more room, but never more than three half widths
        let t = trim(&[arm(0.0, 5.0), arm(20.0, 5.0), arm(180.0, 5.0)]);
        assert!(t > 5.0 && t <= 15.0 + 1e-3);
    }

    #[test]
    fn junction_plates_face_up() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let m = junction_plate(&kit, &[arm(0.0, 5.0), arm(100.0, 4.0), arm(230.0, 6.0)], 6.0);
        assert!(!m.is_empty());
        assert!(m.normals.iter().all(|n| n[1] > 0.99));
    }
}
