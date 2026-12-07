//! Street surfaces from the procedural street kit (`procgen::roads`): the
//! view decides where streets go (`roads::PlotGrid::pieces`), procgen builds
//! the pieces with carriageway, curbs, sidewalks and markings. Pieces are
//! draped over the terrain and merged into one mesh per terrain chunk, drawn
//! with vertex colours and one shared material.

use super::frame::WorldFrame;
use super::roads::StreetPiece;
use super::terrain::HeightGrid;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use procgen::Kit;
use procgen::mesh::Place;
use procgen::roads::{RoadClass, RoadState};

/// Street class from its key in `world-style.ron` (`lane`, `street`, `main`, `avenue`).
pub fn class_of(key: &str) -> Option<RoadClass> {
    RoadClass::ALL.into_iter().find(|c| c.key() == key)
}

/// How the streets of a city are laid out and drawn.
#[derive(Clone, Copy)]
pub struct Layout {
    pub seed: u64,
    pub class: RoadClass,
    /// Distance between street centre lines (plot grid), metres.
    pub spacing: f64,
    /// Terrain cells per chunk side.
    pub chunk_cells: usize,
    /// Height above the terrain, metres.
    pub lift: f32,
}

/// Street meshes per terrain chunk.
pub fn build(
    kit: &Kit,
    layout: &Layout,
    pieces: &[StreetPiece],
    grid: &HeightGrid,
    frame: &WorldFrame,
) -> HashMap<(usize, usize), Mesh> {
    let Layout {
        seed,
        class,
        spacing,
        chunk_cells,
        lift,
    } = *layout;
    let width = f64::from(class.total_width(kit));
    let mut chunks: HashMap<(usize, usize), procgen::Mesh> = HashMap::default();
    for (n, piece) in pieces.iter().enumerate() {
        let key = n as u64;
        let (x, y, mesh, yaw) = match *piece {
            StreetPiece::Straight { x, y, along_x } => {
                let len = (spacing - width).max(0.0) as f32;
                let mesh = procgen::roads::straight(kit, seed, class, RoadState::Finished, len, key);
                // Pieces run along +Z; east-west streets turn +Z to +X.
                (x, y, mesh, if along_x { std::f32::consts::FRAC_PI_2 } else { 0.0 })
            }
            StreetPiece::Junction { x, y, arms } => {
                let mesh = procgen::roads::junction(kit, seed, class, RoadState::Finished, arms, key);
                (x as f64, y as f64, mesh, 0.0)
            }
        };
        let Some((i, j)) = grid.cell_of(x, y) else {
            continue;
        };
        let centre = frame.to_scene(x, y, 0.0);
        chunks
            .entry((i / chunk_cells, j / chunk_cells))
            .or_default()
            .extend_placed(&mesh, &Place::at([centre.x, 0.0, centre.z]).yaw(yaw));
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
