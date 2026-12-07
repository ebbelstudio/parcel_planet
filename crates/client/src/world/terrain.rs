//! Terrain of the shown area: heights and ground kinds from the simulation's
//! `terrain.patch` query, turned into faceted low-poly chunks. The ground
//! textures (`assets/terrain/<ground>.png`) are blended per vertex by the
//! terrain shader; rivers get their own animated water surface.

use super::frame::WorldFrame;
use super::roads::RoadCells;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::AsBindGroup;
use bevy::shader::ShaderRef;
use serde_json::{Value, json};

/// Ground kinds in the order of the blend weights (vertex colour rgba, then uv_b xy).
pub const GROUNDS: [&str; 6] = ["grass", "soil", "sand", "rock", "snow", "water"];
pub const WATER: u8 = 5;

/// Samples per `terrain.patch` request side (the query allows 65,536 samples).
const PATCH_SAMPLES: usize = 250;

/// Heights and ground kinds on a regular grid of the shown area.
#[derive(Resource, Clone, Debug)]
pub struct HeightGrid {
    /// Face metres of sample (0, 0).
    pub x0: i64,
    pub y0: i64,
    pub step: i64,
    /// Samples per side (cells + 1).
    pub nx: usize,
    pub ny: usize,
    pub height_m: Vec<f32>,
    pub ground: Vec<u8>,
}

impl HeightGrid {
    /// Load the area `x0..x0 + cells_x * step` (and y) with as few queries as possible.
    pub fn load(
        query: &mut impl FnMut(&str, &Value) -> Result<Value, String>,
        face: u8,
        x0: i64,
        y0: i64,
        cells_x: usize,
        cells_y: usize,
        step: i64,
    ) -> Result<Self, String> {
        let (nx, ny) = (cells_x + 1, cells_y + 1);
        let mut grid = HeightGrid {
            x0,
            y0,
            step,
            nx,
            ny,
            height_m: vec![0.0; nx * ny],
            ground: vec![0; nx * ny],
        };
        for ty in (0..ny).step_by(PATCH_SAMPLES) {
            for tx in (0..nx).step_by(PATCH_SAMPLES) {
                let (w, h) = (PATCH_SAMPLES.min(nx - tx), PATCH_SAMPLES.min(ny - ty));
                let patch = query(
                    "terrain.patch",
                    &json!({
                        "face": face,
                        "x": x0 + tx as i64 * step,
                        "y": y0 + ty as i64 * step,
                        "w": w as i64 * step,
                        "h": h as i64 * step,
                        "step": step,
                    }),
                )?;
                grid.fill(&patch, tx, ty, w, h)?;
            }
        }
        Ok(grid)
    }

    fn fill(&mut self, patch: &Value, tx: usize, ty: usize, w: usize, h: usize) -> Result<(), String> {
        let legend = patch["legend"].as_object().ok_or("terrain.patch: no legend")?;
        let mut kinds = [0u8; 128];
        for (letter, name) in legend {
            let index = GROUNDS
                .iter()
                .position(|g| Some(*g) == name.as_str())
                .ok_or_else(|| format!("terrain.patch: unknown ground {name}"))?;
            if let Some(b) = letter.bytes().next() {
                kinds[usize::from(b & 0x7f)] = index as u8;
            }
        }
        let rows = patch["rows"].as_array().ok_or("terrain.patch: no rows")?;
        let heights = patch["height_dm"].as_array().ok_or("terrain.patch: no heights")?;
        if rows.len() != h || heights.len() != h {
            return Err(format!("terrain.patch: {} rows, expected {h}", rows.len()));
        }
        for (j, (row, hrow)) in rows.iter().zip(heights).enumerate() {
            let letters = row.as_str().unwrap_or_default().as_bytes();
            let hs = hrow.as_array().ok_or("terrain.patch: bad height row")?;
            if letters.len() != w || hs.len() != w {
                return Err("terrain.patch: row length".into());
            }
            for i in 0..w {
                let k = (ty + j) * self.nx + tx + i;
                self.ground[k] = kinds[usize::from(letters[i] & 0x7f)];
                self.height_m[k] = hs[i].as_f64().unwrap_or_default() as f32 / 10.0;
            }
        }
        Ok(())
    }

    pub fn cells_x(&self) -> usize {
        self.nx - 1
    }

    pub fn cells_y(&self) -> usize {
        self.ny - 1
    }

    fn h(&self, i: usize, j: usize) -> f32 {
        self.height_m[j * self.nx + i]
    }

    pub fn ground_at(&self, i: usize, j: usize) -> u8 {
        self.ground[j * self.nx + i]
    }

    /// Cell containing face point (x, y), if inside the grid.
    pub fn cell_of(&self, x: f64, y: f64) -> Option<(usize, usize)> {
        let fx = (x - self.x0 as f64) / self.step as f64;
        let fy = (y - self.y0 as f64) / self.step as f64;
        (fx >= 0.0 && fy >= 0.0 && fx < self.cells_x() as f64 && fy < self.cells_y() as f64)
            .then_some((fx as usize, fy as usize))
    }

    /// Height of the terrain surface at a face point, exactly on the mesh
    /// triangles (diagonal from corner (i, j) to (i + 1, j + 1)).
    pub fn height_at(&self, x: f64, y: f64) -> f32 {
        let fx = ((x - self.x0 as f64) / self.step as f64).clamp(0.0, self.cells_x() as f64 - 1e-6);
        let fy = ((y - self.y0 as f64) / self.step as f64).clamp(0.0, self.cells_y() as f64 - 1e-6);
        let (i, j) = (fx as usize, fy as usize);
        let (u, v) = ((fx - i as f64) as f32, (fy - j as f64) as f32);
        let (a, b, c, d) = (self.h(i, j), self.h(i + 1, j), self.h(i, j + 1), self.h(i + 1, j + 1));
        if u >= v {
            a + u * (b - a) + v * (d - b)
        } else {
            a + v * (c - a) + u * (d - c)
        }
    }

    /// Lowest terrain height under a rectangle (for setting buildings on slopes).
    pub fn min_height(&self, x: f64, y: f64, half_w: f64, half_d: f64) -> f32 {
        [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (0.0, 0.0)]
            .iter()
            .map(|(sx, sy)| self.height_at(x + sx * half_w, y + sy * half_d))
            .fold(f32::INFINITY, f32::min)
    }

    pub fn is_water(&self, x: f64, y: f64) -> bool {
        self.cell_of(x, y).is_some_and(|(i, j)| {
            [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)]
                .iter()
                .any(|&(a, b)| self.ground_at(a, b) == WATER)
        })
    }
}

/// Mesh of the terrain cells `i0..i1`, `j0..j1`: flat-shaded triangles with
/// per-vertex ground weights (colour = grass, soil, sand, rock; uv_b = snow, water).
pub fn terrain_mesh(grid: &HeightGrid, frame: &WorldFrame, i0: usize, j0: usize, i1: usize, j1: usize) -> Mesh {
    let mut b = MeshBuilder::default();
    for j in j0..j1 {
        for i in i0..i1 {
            let corner = |di: usize, dj: usize| {
                let (ci, cj) = (i + di, j + dj);
                let p = frame.grid_point(grid, ci, cj, grid.h(ci, cj));
                (p, weights(grid.ground_at(ci, cj)))
            };
            let (a, bb, c, d) = (corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1));
            b.triangle([a, bb, d]);
            b.triangle([a, d, c]);
        }
    }
    b.build()
}

/// Road surface over the road cells of a chunk, following the terrain
/// triangles exactly, lifted a little.
pub fn road_mesh(
    grid: &HeightGrid,
    frame: &WorldFrame,
    roads: &RoadCells,
    lift: f32,
    (i0, j0, i1, j1): (usize, usize, usize, usize),
) -> Option<Mesh> {
    let mut b = MeshBuilder::default();
    for j in j0..j1 {
        for i in i0..i1 {
            if !roads.contains(i, j) {
                continue;
            }
            let corner = |di: usize, dj: usize| {
                let (ci, cj) = (i + di, j + dj);
                (frame.grid_point(grid, ci, cj, grid.h(ci, cj) + lift), [0.0; 6])
            };
            let (a, bb, c, d) = (corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1));
            b.triangle([a, bb, d]);
            b.triangle([a, d, c]);
        }
    }
    (!b.positions.is_empty()).then(|| b.build_plain())
}

/// Water surface over the cells that touch water: river vertices are lifted
/// by `fill` above the bed, bank vertices sit just below the bank so the
/// terrain cuts a clean shore line.
pub fn water_mesh(
    grid: &HeightGrid,
    frame: &WorldFrame,
    fill: f32,
    (i0, j0, i1, j1): (usize, usize, usize, usize),
) -> Option<Mesh> {
    let mut b = MeshBuilder::default();
    for j in j0..j1 {
        for i in i0..i1 {
            let corners = [(i, j), (i + 1, j), (i, j + 1), (i + 1, j + 1)];
            if !corners.iter().any(|&(a, c)| grid.ground_at(a, c) == WATER) {
                continue;
            }
            let corner = |k: usize| {
                let (ci, cj) = corners[k];
                let h = grid.h(ci, cj);
                let h = if grid.ground_at(ci, cj) == WATER { h + fill } else { h - 0.25 };
                (frame.grid_point(grid, ci, cj, h), [0.0; 6])
            };
            let (a, bb, c, d) = (corner(0), corner(1), corner(2), corner(3));
            b.triangle([a, bb, d]);
            b.triangle([a, d, c]);
        }
    }
    (!b.positions.is_empty()).then(|| b.build_plain())
}

fn weights(ground: u8) -> [f32; 6] {
    let mut w = [0.0; 6];
    w[usize::from(ground).min(5)] = 1.0;
    w
}

#[derive(Default)]
struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    uvs_b: Vec<[f32; 2]>,
}

impl MeshBuilder {
    /// One flat-shaded triangle, wound counter-clockwise seen from above.
    fn triangle(&mut self, mut t: [(Vec3, [f32; 6]); 3]) {
        let mut n = (t[1].0 - t[0].0).cross(t[2].0 - t[0].0);
        if n.y < 0.0 {
            t.swap(1, 2);
            n = -n;
        }
        let n = n.normalize_or(Vec3::Y);
        for (p, w) in t {
            self.positions.push(p.into());
            self.normals.push(n.into());
            self.uvs.push([p.x, p.z]);
            self.colors.push([w[0], w[1], w[2], w[3]]);
            self.uvs_b.push([w[4], w[5]]);
        }
    }

    fn mesh(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>) -> Mesh {
        let n = positions.len() as u32;
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
            .with_inserted_indices(Indices::U32((0..n).collect()))
    }

    fn build(self) -> Mesh {
        Self::mesh(self.positions, self.normals, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.uvs_b)
    }

    fn build_plain(self) -> Mesh {
        Self::mesh(self.positions, self.normals, self.uvs)
    }
}

/// Blends the six ground textures by the per-vertex weights.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct TerrainExtension {
    /// x = metres per texture tile.
    #[uniform(100)]
    pub params: Vec4,
    #[texture(101)]
    #[sampler(102)]
    pub grass: Handle<Image>,
    #[texture(103)]
    #[sampler(104)]
    pub soil: Handle<Image>,
    #[texture(105)]
    #[sampler(106)]
    pub sand: Handle<Image>,
    #[texture(107)]
    #[sampler(108)]
    pub rock: Handle<Image>,
    #[texture(109)]
    #[sampler(110)]
    pub snow: Handle<Image>,
    #[texture(111)]
    #[sampler(112)]
    pub water: Handle<Image>,
}

pub type TerrainMaterial = ExtendedMaterial<StandardMaterial, TerrainExtension>;

pub const TERRAIN_SHADER: &str = "embedded://pp_client/world/terrain.wesl";

impl MaterialExtension for TerrainExtension {
    fn fragment_shader() -> ShaderRef {
        TERRAIN_SHADER.into()
    }
}

/// Load a ground texture so that it tiles.
pub fn load_tiling(assets: &AssetServer, path: String) -> Handle<Image> {
    assets
        .load_builder()
        .with_settings(|s: &mut ImageLoaderSettings| {
            s.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                address_mode_u: ImageAddressMode::Repeat,
                address_mode_v: ImageAddressMode::Repeat,
                ..ImageSamplerDescriptor::linear()
            });
        })
        .load(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> HeightGrid {
        // 3 × 3 samples, heights rise with x.
        HeightGrid {
            x0: 0,
            y0: 0,
            step: 4,
            nx: 3,
            ny: 3,
            height_m: vec![0.0, 1.0, 2.0, 0.0, 1.0, 2.0, 0.0, 1.0, 5.0],
            ground: vec![0, 0, 0, 0, WATER, 0, 0, 0, 0],
        }
    }

    #[test]
    fn height_matches_mesh_corners_and_interpolates() {
        let g = grid();
        assert_eq!(g.height_at(0.0, 0.0), 0.0);
        assert_eq!(g.height_at(4.0, 0.0), 1.0);
        assert!((g.height_at(2.0, 1.0) - 0.5).abs() < 1e-6);
        // Outside points clamp to the edge.
        assert_eq!(g.height_at(-50.0, 0.0), 0.0);
        assert!(g.is_water(1.0, 1.0));
        assert!(g.min_height(6.0, 6.0, 1.0, 1.0) <= g.height_at(6.0, 6.0));
    }

    #[test]
    fn terrain_mesh_faces_up_and_carries_weights() {
        let g = grid();
        let frame = WorldFrame { face: 0, cx: 4, cy: 4 };
        let mesh = terrain_mesh(&g, &frame, 0, 0, 2, 2);
        assert_eq!(mesh.count_vertices(), 2 * 2 * 2 * 3);
        let normals = mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
        assert!(normals.iter().all(|n| n[1] > 0.0));
        assert!(water_mesh(&g, &frame, 2.0, (0, 0, 2, 2)).is_some());
    }
}
