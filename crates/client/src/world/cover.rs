//! Ground cover near the city centre from `procgen::nature::scatter_cover`:
//! grass tufts, clover and pebbles merged into one mesh per terrain chunk
//! (vertex colours, no shadows), flowers as instances of the asset
//! pipeline's flower model with their petal colour. Positions use face
//! metres, so the same spot always gets the same cover.

use super::frame::WorldFrame;
use super::roads::RoadCells;
use super::terrain::{GROUNDS, HeightGrid};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use procgen::Kit;
use procgen::mesh::Place;
use procgen::nature::{CoverPiece, Ground, FLOWER_ASSET, cover_mesh, scatter_cover};

/// Shape variants per cover piece, so instances do not look stamped.
const VARIANTS: u64 = 4;

/// Cover ground for a terrain ground kind (`terrain::GROUNDS`); snow and water carry none.
fn cover_ground(kind: u8) -> Option<Ground> {
    match GROUNDS.get(usize::from(kind)).copied() {
        Some("grass") => Some(Ground::Meadow),
        Some("soil") => Some(Ground::Dry),
        Some("sand") => Some(Ground::Beach),
        Some("rock") => Some(Ground::Rock),
        _ => None,
    }
}

pub struct Cover {
    /// Cover mesh per terrain chunk.
    pub chunks: HashMap<(usize, usize), Mesh>,
    /// Flower instances: model id, place and petal colour.
    pub flowers: Vec<(Transform, Color)>,
    pub pieces: usize,
}

/// Where cover grows: circles around the city centre, metres.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub radius: f64,
    pub flower_radius: f64,
    /// Terrain cells per chunk side.
    pub chunk_cells: usize,
}

/// Cover inside the reach of the city centre, outside streets, water and
/// `paved` ground.
pub fn build(
    kit: &Kit,
    seed: u64,
    grid: &HeightGrid,
    frame: &WorldFrame,
    roads: &RoadCells,
    paved: &super::plots::Keepout,
    reach: Reach,
) -> Cover {
    let Reach {
        radius,
        flower_radius,
        chunk_cells,
    } = reach;
    let shapes: HashMap<(CoverPiece, u64), procgen::Mesh> = CoverPiece::ALL
        .iter()
        .flat_map(|&p| (0..VARIANTS).map(move |v| (p, v)))
        .filter_map(|(p, v)| cover_mesh(kit, seed, p, v).map(|m| ((p, v), m)))
        .collect();
    let chunk_m = (chunk_cells as i64 * grid.step) as f64;
    let (cx, cy) = (frame.cx as f64, frame.cy as f64);
    let mut out = Cover {
        chunks: HashMap::default(),
        flowers: Vec::new(),
        pieces: 0,
    };
    let chunks_x = grid.cells_x() / chunk_cells;
    let chunks_y = grid.cells_y() / chunk_cells;
    for cj in 0..chunks_y {
        for ci in 0..chunks_x {
            let x0 = grid.x0 as f64 + ci as f64 * chunk_m;
            let y0 = grid.y0 as f64 + cj as f64 * chunk_m;
            // Nearest point of the chunk to the centre.
            let nx = cx.clamp(x0, x0 + chunk_m);
            let ny = cy.clamp(y0, y0 + chunk_m);
            if (nx - cx).hypot(ny - cy) > radius {
                continue;
            }
            let mut mesh = procgen::Mesh::new();
            // Only the ground kinds that occur in this chunk.
            let (i0, j0) = (ci * chunk_cells, cj * chunk_cells);
            let mut present = [false; 6];
            for j in j0..=j0 + chunk_cells {
                for i in i0..=i0 + chunk_cells {
                    if let Some(p) = present.get_mut(usize::from(grid.ground_at(i, j))) {
                        *p = true;
                    }
                }
            }
            let grounds = (0u8..6)
                .filter(|&k| present[usize::from(k)])
                .filter_map(cover_ground);
            for ground in grounds {
                let list = scatter_cover(
                    kit,
                    seed,
                    ground,
                    x0 as f32,
                    y0 as f32,
                    (x0 + chunk_m) as f32,
                    (y0 + chunk_m) as f32,
                );
                for c in list {
                    let (x, y) = (f64::from(c.pos[0]), f64::from(c.pos[2]));
                    let Some((i, j)) = grid.cell_of(x, y) else {
                        continue;
                    };
                    if cover_ground(grid.ground_at(i, j)) != Some(ground)
                        || (x - cx).hypot(y - cy) > radius
                        || roads.contains(i, j)
                        || grid.is_water(x, y)
                        || paved.contains(x, y)
                    {
                        continue;
                    }
                    let p = frame.to_scene(x, y, grid.height_at(x, y));
                    out.pieces += 1;
                    if c.piece == CoverPiece::Flower {
                        if (x - cx).hypot(y - cy) > flower_radius {
                            continue;
                        }
                        let [r, g, b, a] = kit.palette.linear(c.color);
                        out.flowers.push((
                            Transform::from_translation(p)
                                .with_rotation(Quat::from_rotation_y(c.yaw))
                                .with_scale(Vec3::splat(c.scale)),
                            Color::LinearRgba(LinearRgba::new(r, g, b, a)),
                        ));
                        continue;
                    }
                    let variant = (c.pos[0].to_bits() ^ c.pos[2].to_bits()) as u64 % VARIANTS;
                    if let Some(shape) = shapes.get(&(c.piece, variant)) {
                        let place = Place::at([p.x, p.y, p.z])
                            .yaw(c.yaw)
                            .scaled([c.scale; 3]);
                        mesh.extend_placed(shape, &place);
                    }
                }
            }
            if !mesh.is_empty() {
                out.chunks
                    .insert((ci, cj), super::streets::to_bevy(&mesh, kit));
            }
        }
    }
    out
}

/// Model id of cover flowers.
pub fn flower_model() -> &'static str {
    FLOWER_ASSET
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ground_kind_but_snow_and_water_carries_cover() {
        let kinds: Vec<_> = (0..GROUNDS.len() as u8).map(cover_ground).collect();
        assert_eq!(
            kinds,
            [
                Some(Ground::Meadow),
                Some(Ground::Dry),
                Some(Ground::Beach),
                Some(Ground::Rock),
                None,
                None
            ]
        );
    }
}
