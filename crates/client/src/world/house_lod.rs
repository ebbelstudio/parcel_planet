//! Detail of the code-built houses by distance to the camera. Every house
//! is always in the view as its simplified body (`Design::simplified`, a
//! few dozen triangles, merged per terrain chunk). The full house with
//! frames, balconies, shop fronts and the door that opens is built only for
//! the chunks near the camera and dropped again when the camera leaves, so
//! memory follows what the camera can see and not the size of the city.

use super::house_doors;
use super::streets;
use super::style::WorldStyle;
use super::WorldMaterials;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use procgen::building::Design;
use procgen::mesh::Place;
use procgen::Kit;

/// A terrain chunk by its column and row.
pub type Key = (usize, usize);

/// One house of the kit where it stands in the scene.
pub struct Placed {
    pub design: Design,
    /// The game's building, for the door that opens.
    pub building: Option<u64>,
    pub at: Vec3,
    pub yaw: f32,
}

#[derive(Default)]
pub struct Chunk {
    pub houses: Vec<Placed>,
    /// Middle of the chunk's houses.
    centre: Vec3,
    /// The simplified houses, shown while the full ones are not built.
    simple: Option<Entity>,
    /// The full houses and their door leaves, empty while far.
    detail: Vec<Entity>,
    /// Buildings whose door leaf is in `detail`.
    doors: Vec<(u64, u32)>,
    /// Triangles of the full houses while they are built.
    detail_triangles: usize,
}

/// The kit's houses of the city by terrain chunk.
#[derive(Resource, Default)]
pub struct HouseLod {
    chunks: HashMap<(usize, usize), Chunk>,
    kit: Option<Kit>,
    seed: u64,
    /// Triangles of the simplified houses (always drawn) and of the full
    /// houses built at the moment.
    pub simple_triangles: usize,
    pub detail_triangles: usize,
}

impl HouseLod {
    pub fn new(kit: Kit, seed: u64) -> Self {
        Self { kit: Some(kit), seed, ..default() }
    }

    pub fn add(&mut self, chunk: (usize, usize), house: Placed) {
        self.chunks.entry(chunk).or_default().houses.push(house);
    }

    pub fn houses(&self) -> usize {
        self.chunks.values().map(|c| c.houses.len()).sum()
    }

    /// For `world.stats`.
    pub fn stats(&self) -> serde_json::Value {
        serde_json::json!({
            "chunks": self.chunks.len(),
            "chunks_detailed": self.chunks.values().filter(|c| !c.detail.is_empty()).count(),
            "houses": self.houses(),
            "simple_triangles": self.simple_triangles,
            "detail_triangles": self.detail_triangles,
        })
    }
}

/// Which chunks change: `(build, drop)`. A chunk within `near_m` of the eye
/// gets its full houses, at most `budget` chunks per call and the nearest
/// first; a chunk beyond `near_m * hold` loses them. Between the two a
/// chunk keeps what it has, so a camera at the edge does not flicker.
pub fn plan(chunks: &[(Key, Vec3, bool)], eye: Vec3, near_m: f32, hold: f32, budget: usize) -> (Vec<Key>, Vec<Key>) {
    let mut build: Vec<(f32, (usize, usize))> = Vec::new();
    let mut drop = Vec::new();
    for &(key, centre, detailed) in chunks {
        let d = centre.distance(eye);
        if !detailed && d < near_m {
            build.push((d, key));
        } else if detailed && d > near_m * hold.max(1.0) {
            drop.push(key);
        }
    }
    build.sort_by(|a, b| a.0.total_cmp(&b.0));
    (build.into_iter().take(budget).map(|b| b.1).collect(), drop)
}

/// Spawns the simplified houses of every chunk. Called once the city's
/// houses are all added.
pub fn spawn_simple(world: &mut World) {
    world.resource_scope(|world, mut lod: Mut<HouseLod>| {
        let Some(kit) = lod.kit.clone() else { return };
        let seed = lod.seed;
        let material = world.resource::<WorldMaterials>().road.clone();
        let mut triangles = 0;
        for (key, chunk) in lod.chunks.iter_mut() {
            let mut mesh = procgen::Mesh::new();
            let mut sum = Vec3::ZERO;
            for h in &chunk.houses {
                let body = procgen::building::build(&kit, seed, &h.design.simplified());
                mesh.extend_placed(&body, &Place::at([h.at.x, h.at.y, h.at.z]).yaw(h.yaw));
                sum += h.at;
            }
            chunk.centre = sum / chunk.houses.len().max(1) as f32;
            triangles += mesh.triangle_count();
            let handle = world.resource_mut::<Assets<Mesh>>().add(streets::to_bevy(&mesh, &kit));
            chunk.simple = Some(world.spawn((Mesh3d(handle), MeshMaterial3d(material.clone()), Transform::IDENTITY, Visibility::Visible, Name::new(format!("houses far {key:?}")))).id());
        }
        lod.simple_triangles = triangles;
    });
}

/// Builds the full houses of the chunks near the camera and drops those of
/// the chunks it left.
pub fn update(world: &mut World) {
    if !world.contains_resource::<HouseLod>() {
        return;
    }
    // the city camera, not the minimap's globe camera
    let mut cameras = world.query_filtered::<&GlobalTransform, With<super::camera::CityCamera>>();
    let Some(eye) = cameras.iter(world).next().map(|t| t.translation()) else { return };
    let style = world.resource::<WorldStyle>();
    let detail = style.house_detail.clone();
    // the full house reaches as far as the first step of the buildings
    let Some(&near_m) = style.view_ranges.classes.get("buildings").and_then(|c| c.first()) else { return };
    world.resource_scope(|world, mut lod: Mut<HouseLod>| {
        let Some(kit) = lod.kit.clone() else { return };
        let seed = lod.seed;
        let state: Vec<_> = lod.chunks.iter().filter(|(_, c)| c.simple.is_some()).map(|(k, c)| (*k, c.centre, !c.detail.is_empty())).collect();
        let (build, drop) = plan(&state, eye, near_m, detail.hold, detail.chunks_per_frame);
        for key in drop {
            let Some(chunk) = lod.chunks.get_mut(&key) else { continue };
            for e in chunk.detail.drain(..) {
                world.entity_mut(e).despawn();
            }
            chunk.detail_triangles = 0;
            let doors = std::mem::take(&mut chunk.doors);
            if let Some(mut all) = world.get_resource_mut::<house_doors::HouseDoors>() {
                for d in doors {
                    all.by_door.remove(&d);
                }
            }
            if let Some(e) = chunk.simple {
                world.entity_mut(e).insert(Visibility::Visible);
            }
        }
        let material = world.resource::<WorldMaterials>().road.clone();
        for key in build {
            let Some(chunk) = lod.chunks.get_mut(&key) else { continue };
            let mut mesh = procgen::Mesh::new();
            for h in &chunk.houses {
                let house = procgen::building::build_parts(&kit, seed, &h.design);
                if let Some(leaf) = house_doors::place_house(world, &mut mesh, &kit, &house, h.building, h.at, h.yaw) {
                    chunk.detail.push(leaf);
                    chunk.doors.extend(h.building.map(|b| (b, 0)));
                }
            }
            chunk.detail_triangles = mesh.triangle_count();
            let handle = world.resource_mut::<Assets<Mesh>>().add(streets::to_bevy(&mesh, &kit));
            chunk.detail.push(world.spawn((Mesh3d(handle), MeshMaterial3d(material.clone()), Transform::IDENTITY, Name::new(format!("houses near {key:?}")))).id());
            if let Some(e) = chunk.simple {
                world.entity_mut(e).insert(Visibility::Hidden);
            }
        }
        lod.detail_triangles = lod.chunks.values().map(|c| c.detail_triangles).sum();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_chunks_get_detail_nearest_first_and_far_ones_lose_it() {
        let at = |x: f32| Vec3::new(x, 0.0, 0.0);
        let chunks = [((0, 0), at(100.0), false), ((1, 0), at(50.0), false), ((2, 0), at(900.0), false), ((3, 0), at(650.0), true), ((4, 0), at(800.0), true), ((5, 0), at(300.0), true)];
        let (build, drop) = plan(&chunks, Vec3::ZERO, 600.0, 1.15, 8);
        assert_eq!(build, vec![(1, 0), (0, 0)]);
        // 650 m is inside the hold band: it keeps its detail
        assert_eq!(drop, vec![(4, 0)]);
        // the budget cuts the builds of one frame, the nearest stays
        assert_eq!(plan(&chunks, Vec3::ZERO, 600.0, 1.15, 1).0, vec![(1, 0)]);
    }
}
