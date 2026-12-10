//! The planet's ground in tiles that get finer near the camera: each cube
//! face of the planet grid is a quadtree, a tile splits in four when the
//! camera comes closer than `tile_split` tile edges, down to
//! `tile_max_level` (level 12: tiles of about 134 m with a point every
//! 4 m, as fine as the city's own terrain). Every tile has the same number
//! of points (`world.tile`, heights, water and ground kinds), so near and
//! far ground cost the same.
//!
//! A tile shows only when all four of its children are there; until then
//! its parent stands in, so there are no holes and no overlaps. New tiles
//! are built a few per frame (`tile_budget_ms`), coarse ones first; edges
//! hang down a little against cracks between levels.
//!
//! Points are placed as the camera sees the ground (`globe_view`): on the
//! city's flat map near the city, on the sphere further out, blended over
//! `CityGround::fade_m`. Under the city ground the tiles drop below the
//! city's own terrain. Display only.

use super::GameLink;
use super::camera::CityCamera;
use super::globe_view::{CityGround, Planet, PlanetPart, face_dir};
use super::style::{GlobeViewStyle, Palette, WorldStyle};
use bevy::asset::RenderAssetUsages;
use bevy::light::NotShadowCaster;
use bevy::math::DVec3;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::time::Instant;

/// One tile of the planet grid: cube face, level and place on the face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileKey {
    pub face: u8,
    pub level: u8,
    pub x: u32,
    pub y: u32,
}

impl TileKey {
    pub fn root(face: u8) -> TileKey {
        TileKey { face, level: 0, x: 0, y: 0 }
    }

    pub fn children(self) -> [TileKey; 4] {
        let (l, x, y) = (self.level + 1, self.x * 2, self.y * 2);
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| TileKey { face: self.face, level: l, x: x + i, y: y + j })
    }

    /// Face coordinates (-1 to 1) of corner `k` of `n` steps along the
    /// tile's edge.
    fn at(self, t: u32, k: u32, n: u32) -> f64 {
        let den = f64::from(n) * f64::from(1u32 << self.level);
        2.0 * (f64::from(t) * f64::from(n) + f64::from(k)) / den - 1.0
    }

    /// Planet direction of the tile's middle.
    pub fn centre(self) -> DVec3 {
        face_dir(usize::from(self.face), self.at(self.x, 1, 2), self.at(self.y, 1, 2))
    }

    /// Length of the tile's edge on the sphere, metres.
    pub fn edge_m(self, radius: f64) -> f64 {
        radius * std::f64::consts::FRAC_PI_2 / f64::from(1u32 << self.level)
    }
}

/// The ground of one tile as `world.tile` gives it: `(n + 1)²` points,
/// rows along v, the ground surface or the water surface over it.
#[derive(Clone, Debug, PartialEq)]
pub struct TileGround {
    pub n: u32,
    pub height_m: Vec<f32>,
    /// Water depth over the ground, 0 on land.
    pub depth_m: Vec<f32>,
    pub ground: Vec<u8>,
}

impl TileGround {
    pub fn from_query(v: &Value) -> Option<TileGround> {
        let n = u32::try_from(v["n"].as_u64()?).ok()?;
        let side = n as usize + 1;
        let rows = |name: &str| -> Option<Vec<Value>> {
            let r = v[name].as_array()?;
            (r.len() == side).then(|| r.iter().flat_map(|row| row.as_array().cloned().unwrap_or_default()).collect())
        };
        let heights = rows("height_dm")?;
        let waters = rows("water_dm")?;
        let ground: Vec<u8> = v["ground"].as_array()?.iter().flat_map(|r| r.as_str().unwrap_or_default().bytes()).collect();
        if heights.len() != side * side || waters.len() != side * side || ground.len() != side * side {
            return None;
        }
        let mut height_m = Vec::with_capacity(side * side);
        let mut depth_m = Vec::with_capacity(side * side);
        for (h, w) in heights.iter().zip(&waters) {
            let h = h.as_f64()? as f32 / 10.0;
            match w.as_f64() {
                Some(w) if w as f32 / 10.0 > h => {
                    height_m.push(w as f32 / 10.0);
                    depth_m.push(w as f32 / 10.0 - h);
                }
                _ => {
                    height_m.push(h);
                    depth_m.push(0.0);
                }
            }
        }
        Some(TileGround { n, height_m, depth_m, ground })
    }
}

/// Where a ground point lies in the scene: on the city's flat map near
/// the city, on the sphere further out (as `globe_view::camera_transform`
/// places the camera); under the city ground a little lower.
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub planet: Planet,
    pub city: CityGround,
    pub inset_m: f32,
    pub city_sink_m: f32,
    pub water_sink_m: f32,
}

impl Placement {
    /// Scene point of planet direction `d` (planet axes) at height `h`,
    /// `water` when it is a water surface.
    pub fn point(&self, d: DVec3, h: f32, water: bool) -> DVec3 {
        let n = self.planet.to_scene * d;
        let f = self.planet.focus_of_dir(n);
        let out = self.city.outside(f);
        let mut h = f64::from(h);
        if water {
            h -= f64::from(self.water_sink_m);
        }
        let r = self.city.rect;
        let inside = f.x > r[0] + self.inset_m && f.x < r[2] - self.inset_m && f.y > r[1] + self.inset_m && f.y < r[3] - self.inset_m;
        if inside {
            h -= f64::from(self.city_sink_m);
        }
        let w = {
            let x = f64::from((out / self.city.fade_m).clamp(0.0, 1.0));
            x * x * (3.0 - 2.0 * x)
        };
        let sphere = self.planet.point(n, h);
        if w >= 1.0 {
            return sphere;
        }
        DVec3::new(f64::from(f.x), h, f64::from(f.y)).lerp(sphere, w)
    }
}

impl Placement {
    /// Whether the whole tile lies under the city's own terrain (no need
    /// to make it finer).
    pub fn under_city(&self, key: TileKey) -> bool {
        let r = self.city.rect;
        let m = self.inset_m;
        [(0, 0), (1, 0), (0, 1), (1, 1)].iter().all(|&(i, j)| {
            let d = face_dir(usize::from(key.face), key.at(key.x, i, 1), key.at(key.y, j, 1));
            let f = self.planet.focus_of_dir(self.planet.to_scene * d);
            f.x > r[0] + m && f.x < r[2] - m && f.y > r[1] + m && f.y < r[3] - m
        })
    }
}

/// Colours of the ground kinds, linear RGBA.
#[derive(Clone, Debug)]
pub struct TileColours {
    by_letter: [[f32; 4]; 128],
    deep: [f32; 4],
    deep_m: f32,
}

impl TileColours {
    pub fn new(style: &GlobeViewStyle, palette: &Palette) -> TileColours {
        let fallback = palette.get("meadow").to_linear().to_f32_array();
        let mut by_letter = [fallback; 128];
        for (letter, colour) in &style.grounds {
            if let Some(b) = letter.bytes().next() {
                by_letter[usize::from(b & 0x7f)] = palette.get(colour).to_linear().to_f32_array();
            }
        }
        TileColours { by_letter, deep: palette.get(&style.deep_water).to_linear().to_f32_array(), deep_m: style.deep_water_m }
    }

    fn of(&self, ground: [u8; 3], depth: f32) -> [f32; 4] {
        if depth > self.deep_m {
            return self.deep;
        }
        // the kind most corners share, else the first
        let g = if ground[1] == ground[2] { ground[1] } else { ground[0] };
        self.by_letter[usize::from(g & 0x7f)]
    }
}

/// The mesh of one tile: flat triangles in the colour of their ground,
/// edges hanging down by `skirt_m`; positions relative to the returned
/// anchor (scene point of the tile's middle).
pub fn tile_mesh(key: TileKey, ground: &TileGround, place: &Placement, colours: &TileColours, skirt_m: f64) -> (Mesh, DVec3) {
    let n = ground.n;
    let side = n as usize + 1;
    let anchor = place.point(key.centre(), 0.0, false);
    let mut pts = Vec::with_capacity(side * side);
    let mut ups = Vec::with_capacity(side * side);
    for j in 0..=n {
        for i in 0..=n {
            let k = j as usize * side + i as usize;
            let d = face_dir(usize::from(key.face), key.at(key.x, i, n), key.at(key.y, j, n));
            pts.push(place.point(d, ground.height_m[k], ground.depth_m[k] > 0.0));
            ups.push(place.planet.to_scene * d);
        }
    }
    let tris = (n * n * 2) as usize;
    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(tris * 3 + 4 * n as usize * 4);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(positions.capacity());
    let mut colors: Vec<[f32; 4]> = Vec::with_capacity(positions.capacity());
    let mut indices: Vec<u32> = Vec::with_capacity(tris * 3 + 4 * n as usize * 6);
    let local = |p: DVec3| (p - anchor).as_vec3().to_array();
    let tri = |ks: [usize; 3], positions: &mut Vec<[f32; 3]>, normals: &mut Vec<[f32; 3]>, colors: &mut Vec<[f32; 4]>, indices: &mut Vec<u32>| {
        let [a, b, c] = ks.map(|k| pts[k]);
        let mut nrm = (b - a).cross(c - a);
        let up = ups[ks[0]];
        let flip = nrm.dot(up) < 0.0;
        if flip {
            nrm = -nrm;
        }
        let nrm = nrm.try_normalize().unwrap_or(up).as_vec3().to_array();
        let depth = (ground.depth_m[ks[0]] + ground.depth_m[ks[1]] + ground.depth_m[ks[2]]) / 3.0;
        let colour = colours.of(ks.map(|k| ground.ground[k]), depth);
        let base = positions.len() as u32;
        for p in [a, b, c] {
            positions.push(local(p));
            normals.push(nrm);
            colors.push(colour);
        }
        indices.extend(if flip { [base, base + 2, base + 1] } else { [base, base + 1, base + 2] });
    };
    for j in 0..n as usize {
        for i in 0..n as usize {
            let (k00, k10, k01, k11) = (j * side + i, j * side + i + 1, (j + 1) * side + i, (j + 1) * side + i + 1);
            // alternate the diagonal so slopes do not all lean one way
            if (i + j) % 2 == 0 {
                tri([k00, k10, k11], &mut positions, &mut normals, &mut colors, &mut indices);
                tri([k00, k11, k01], &mut positions, &mut normals, &mut colors, &mut indices);
            } else {
                tri([k00, k10, k01], &mut positions, &mut normals, &mut colors, &mut indices);
                tri([k10, k11, k01], &mut positions, &mut normals, &mut colors, &mut indices);
            }
        }
    }
    // edges hang down against cracks to coarser neighbours
    let s = side - 1;
    let border: Vec<(usize, usize)> = (0..s)
        .map(|i| (i, i + 1))
        .chain((0..s).map(|j| (j * side + s, (j + 1) * side + s)))
        .chain((0..s).map(|i| (s * side + i + 1, s * side + i)))
        .chain((0..s).map(|j| ((j + 1) * side, j * side)))
        .collect();
    for (a, b) in border {
        let (pa, pb) = (pts[a], pts[b]);
        let (da, db) = (pa - ups[a] * skirt_m, pb - ups[b] * skirt_m);
        let up = ups[a].as_vec3().to_array();
        let colour = colours.of([ground.ground[a]; 3], ground.depth_m[a]);
        let base = positions.len() as u32;
        for p in [pa, pb, db, da] {
            positions.push(local(p));
            normals.push(up);
            colors.push(colour);
        }
        // seen from both sides
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3, base, base + 2, base + 1, base, base + 3, base + 2]);
    }
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices));
    (mesh, anchor)
}

/// A built tile in the scene.
#[derive(Component)]
pub struct PlanetTile;

struct Loaded {
    entity: Entity,
    /// Height of the tile's middle point, metres.
    middle_m: f32,
    mesh: Handle<Mesh>,
    shown: bool,
    last_used: u64,
}

/// The tiles built so far and what the last frame showed.
#[derive(Resource)]
pub struct PlanetTiles {
    material: Handle<StandardMaterial>,
    colours: TileColours,
    loaded: HashMap<TileKey, Loaded>,
    frame: u64,
    pub shown: usize,
    pub waiting: usize,
    pub finest: u8,
    pub build_ms: f32,
    pub failed: usize,
}

impl PlanetTiles {
    pub fn new(material: Handle<StandardMaterial>, colours: TileColours) -> PlanetTiles {
        PlanetTiles { material, colours, loaded: HashMap::new(), frame: 0, shown: 0, waiting: 0, finest: 0, build_ms: 0.0, failed: 0 }
    }

    pub fn loaded(&self) -> usize {
        self.loaded.len()
    }
}

/// Asks the game for one tile and spawns it hidden.
#[allow(clippy::too_many_arguments)]
fn build(
    key: TileKey,
    link: &GameLink,
    style: &GlobeViewStyle,
    place: &Placement,
    tiles: &mut PlanetTiles,
    meshes: &mut Assets<Mesh>,
    commands: &mut Commands,
) -> bool {
    let answer = link.query("world.tile", &json!({"face": key.face, "level": key.level, "x": key.x, "y": key.y, "n": style.tile_n}));
    let Some(ground) = answer.ok().as_ref().and_then(TileGround::from_query) else {
        tiles.failed += 1;
        warn!(system = "client", face = key.face, level = key.level, x = key.x, y = key.y, "world.tile gave no ground");
        return false;
    };
    let skirt = key.edge_m(place.planet.radius) / f64::from(ground.n) * style.tile_skirt_steps;
    let (mesh, anchor) = tile_mesh(key, &ground, place, &tiles.colours, skirt);
    let mesh = meshes.add(mesh);
    let entity = commands
        .spawn((
            PlanetTile,
            PlanetPart,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(tiles.material.clone()),
            Transform::from_translation(anchor.as_vec3()),
            Visibility::Hidden,
            // the land casts no shadow but takes those of the clouds
            NotShadowCaster,
        ))
        .id();
    let side = ground.n as usize + 1;
    let middle_m = ground.height_m[side * side / 2];
    tiles.loaded.insert(key, Loaded { entity, middle_m, mesh, shown: false, last_used: tiles.frame });
    true
}

/// The six coarsest tiles, built at once so the planet is never empty.
pub fn spawn_roots(world: &mut World, place: &Placement) -> Option<()> {
    let style = world.resource::<WorldStyle>().globe.clone();
    let palette = world.resource::<Palette>().clone();
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.1,
        ..default()
    });
    let mut tiles = PlanetTiles::new(material, TileColours::new(&style, &palette));
    let mut built = 0;
    world.resource_scope(|world, mut meshes: Mut<Assets<Mesh>>| {
        let mut queue = bevy::ecs::world::CommandQueue::default();
        {
            let link = world.get_resource::<GameLink>()?;
            let mut commands = Commands::new(&mut queue, world);
            for f in 0..6 {
                if build(TileKey::root(f), link, &style, place, &mut tiles, &mut meshes, &mut commands) {
                    built += 1;
                }
            }
        }
        queue.apply(world);
        Some(())
    })?;
    if built < 6 {
        return None;
    }
    world.insert_resource(PlacementRes(*place));
    world.insert_resource(tiles);
    Some(())
}

/// The placement the tiles were built with.
#[derive(Resource, Clone, Copy)]
pub struct PlacementRes(pub Placement);

/// The camera's view as a cone: its eye, where it looks and the cosine
/// of half the cone's angle (the view's diagonal).
#[derive(Clone, Copy, Debug)]
pub struct ViewCone {
    pub eye: DVec3,
    pub forward: DVec3,
    pub half_angle: f64,
}

impl ViewCone {
    /// Whether a ball round `centre` of `radius` may be seen.
    fn sees(&self, centre: DVec3, radius: f64) -> bool {
        let to = centre - self.eye;
        let l = to.length();
        if l <= radius {
            return true;
        }
        let angle = (to / l).dot(self.forward).clamp(-1.0, 1.0).acos();
        angle - (radius / l).clamp(-1.0, 1.0).asin() < self.half_angle
    }
}

/// What the camera should see: the tiles to show (each loaded) and the
/// missing ones to build next, coarse and near first. Tiles out of view
/// stay coarse. `height` gives the middle height of a loaded tile.
pub fn choose(
    view: &ViewCone,
    place: &Placement,
    style: &GlobeViewStyle,
    height: impl Fn(TileKey) -> Option<f32>,
) -> (Vec<TileKey>, Vec<TileKey>) {
    let has = |k: TileKey| height(k).is_some();
    let planet = &place.planet;
    let r = planet.radius;
    let eye = view.eye;
    let from_centre = eye - planet.centre();
    let up = from_centre.normalize_or(DVec3::Y);
    // the horizon seen from the eye, as an angle from the point below it
    let horizon = if from_centre.length() > r { (r / from_centre.length()).acos() } else { std::f64::consts::PI };
    let (mut show, mut want) = (Vec::new(), Vec::new());
    let mut stack: Vec<TileKey> = (0..6).map(TileKey::root).filter(|&k| has(k)).collect();
    while let Some(key) = stack.pop() {
        let edge = key.edge_m(r);
        let dir = planet.to_scene * key.centre();
        // tiles wholly behind the horizon are left out (mountains: a margin)
        let angle = dir.dot(up).clamp(-1.0, 1.0).acos();
        if key.level > 0 && angle - 0.75 * edge / r > horizon + 0.02 {
            continue;
        }
        let middle = place.point(key.centre(), height(key).unwrap_or(0.0), false);
        let near = (middle.distance(eye) - 0.75 * edge).max(0.0);
        let split = u32::from(key.level) < style.tile_min_level
            || (u32::from(key.level) < style.tile_max_level
                && near < style.tile_split * edge
                && view.sees(middle, 0.75 * edge + 2000.0)
                && !place.under_city(key));
        if !split {
            show.push(key);
            continue;
        }
        let kids = key.children();
        if kids.iter().all(|&k| has(k)) {
            stack.extend(kids);
        } else {
            show.push(key);
            want.extend(kids.iter().filter(|&&k| !has(k)).map(|&k| (k, near)));
        }
    }
    want.sort_by(|a: &(TileKey, f64), b| a.0.level.cmp(&b.0.level).then(a.1.total_cmp(&b.1)));
    (show, want.into_iter().map(|w| w.0).collect())
}

/// Each frame: choose the tiles for the camera, build missing ones within
/// the time budget, show and hide, and drop old ones beyond `tile_keep`.
#[allow(clippy::too_many_arguments)]
pub fn update(
    mut commands: Commands,
    style: Res<WorldStyle>,
    link: Option<Res<GameLink>>,
    place: Option<Res<PlacementRes>>,
    tiles: Option<ResMut<PlanetTiles>>,
    cams: Query<(&Transform, &Projection), With<CityCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut vis: Query<&mut Visibility, With<PlanetTile>>,
    mut last_view: Local<Option<(Transform, f64)>>,
) {
    let (Some(link), Some(place), Some(mut tiles), Ok((cam, projection))) = (link, place, tiles, cams.single()) else {
        return;
    };
    let g = &style.globe;
    let place = place.0;
    tiles.frame += 1;
    let half_angle = match projection {
        Projection::Perspective(p) => f64::from((p.fov / 2.0).tan() * p.aspect_ratio.hypot(1.0)).atan(),
        _ => std::f64::consts::PI,
    };
    // a camera at rest with every tile built and switched needs no new choice
    let seen = Some((*cam, half_angle));
    if *last_view == seen {
        return;
    }
    let view = ViewCone { eye: cam.translation.as_dvec3(), forward: cam.forward().as_vec3().as_dvec3(), half_angle };
    // build what is missing, coarse first, then choose again
    let (first_show, want) = choose(&view, &place, g, |k| tiles.loaded.get(&k).map(|t| t.middle_m));
    let start = Instant::now();
    let mut built = 0;
    for key in want.iter().copied() {
        if built > 0 && start.elapsed().as_secs_f32() * 1000.0 > g.tile_budget_ms {
            break;
        }
        if build(key, &link, g, &place, &mut tiles, &mut meshes, &mut commands) {
            built += 1;
        }
    }
    if built > 0 {
        tiles.build_ms = start.elapsed().as_secs_f32() * 1000.0 / built as f32;
    }
    // nothing built: the first choice still holds
    let (show, want) = if built > 0 { choose(&view, &place, g, |k| tiles.loaded.get(&k).map(|t| t.middle_m)) } else { (first_show, want) };
    let show: HashSet<TileKey> = show.into_iter().collect();
    let frame = tiles.frame;
    let mut settled = built == 0;
    for (key, t) in tiles.loaded.iter_mut() {
        let on = show.contains(key);
        if on {
            t.last_used = frame;
        }
        // a tile spawned this frame is switched on the next
        if on != t.shown {
            if let Ok(mut v) = vis.get_mut(t.entity) {
                *v = if on { Visibility::Inherited } else { Visibility::Hidden };
                t.shown = on;
            } else {
                settled = false;
            }
        }
    }
    *last_view = if settled && want.is_empty() { seen } else { None };
    tiles.shown = show.len();
    tiles.waiting = want.len();
    tiles.finest = show.iter().map(|k| k.level).max().unwrap_or(0);
    // the least recently used hidden tiles go first; the roots stay
    if tiles.loaded.len() > g.tile_keep {
        let mut old: Vec<(u64, TileKey)> = tiles.loaded.iter().filter(|(k, t)| !t.shown && k.level > 0).map(|(k, t)| (t.last_used, *k)).collect();
        old.sort_unstable();
        let extra = tiles.loaded.len() - g.tile_keep;
        for (_, key) in old.into_iter().take(extra) {
            if let Some(t) = tiles.loaded.remove(&key) {
                commands.entity(t.entity).despawn();
                meshes.remove(&t.mesh);
            }
        }
    }
}

/// State for the test interface (`view.stats` → `globe.tiles`).
pub fn state(world: &World) -> Value {
    let Some(t) = world.get_resource::<PlanetTiles>() else {
        return Value::Null;
    };
    json!({
        "loaded": t.loaded(),
        "shown": t.shown,
        "waiting": t.waiting,
        "finest_level": t.finest,
        "build_ms": t.build_ms,
        "failed": t.failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Placement {
        let lat = 30f64.to_radians();
        let up = DVec3::new(lat.cos(), 0.0, lat.sin());
        let north = DVec3::new((lat + 0.001).cos(), 0.0, (lat + 0.001).sin());
        let planet = Planet::new(350_000.0, up, north, 85.0).unwrap();
        Placement {
            planet,
            city: CityGround { rect: [-1500.0, -1500.0, 1500.0, 1500.0], fade_m: 3000.0 },
            inset_m: 6.0,
            city_sink_m: 4.0,
            water_sink_m: 3.0,
        }
    }

    fn style() -> GlobeViewStyle {
        WorldStyle::builtin().unwrap().globe
    }

    #[test]
    fn tiles_split_into_four_that_cover_their_parent() {
        let k = TileKey { face: 2, level: 3, x: 5, y: 1 };
        let kids = k.children();
        let mid = kids.iter().map(|c| c.centre()).sum::<DVec3>().normalize();
        assert!(mid.angle_between(k.centre()) < 1e-3, "{mid} {}", k.centre());
        // corners of the parent are corners of its children
        assert_eq!(k.at(k.x, 0, 8), kids[0].at(kids[0].x, 0, 8));
        assert_eq!(k.at(k.x, 8, 8), kids[1].at(kids[1].x, 8, 8));
        assert!((k.edge_m(350_000.0) - 2.0 * kids[0].edge_m(350_000.0)).abs() < 1e-6);
    }

    #[test]
    fn ground_points_meet_the_flat_city_and_drop_under_it() {
        let p = place();
        let d = |x: f32, z: f32| p.planet.to_scene.transpose() * p.planet.dir_of_focus(Vec2::new(x, z));
        // under the city: on the flat map, below the city's own ground
        let q = p.point(d(100.0, -200.0), 20.0, false);
        assert!(q.distance(DVec3::new(100.0, 16.0, -200.0)) < 0.01, "{q}");
        // at its edge: on the flat map at the true height
        let q = p.point(d(1500.0, 0.0), 20.0, false);
        assert!(q.distance(DVec3::new(1500.0, 20.0, 0.0)) < 0.01, "{q}");
        // far out: on the sphere
        let far = p.planet.dir_of_focus(Vec2::new(50_000.0, 0.0));
        let q = p.point(p.planet.to_scene.transpose() * far, 20.0, false);
        assert!(q.distance(p.planet.point(far, 20.0)) < 0.01, "{q}");
        // water lies a little lower than land
        let w = p.point(p.planet.to_scene.transpose() * far, 0.0, true);
        assert!((w - p.planet.centre()).length() < p.planet.radius - 2.9);
    }

    #[test]
    fn tiles_get_finer_near_the_camera_and_none_overlap() {
        let p = place();
        let s = style();
        // everything is there: the chosen tiles are leaves of one cut
        // outside the city, looking north
        let eye = DVec3::new(5000.0, 300.0, 400.0);
        let look = ViewCone { eye, forward: (DVec3::new(5000.0, 0.0, -200.0) - eye).normalize(), half_angle: 0.36 };
        let (show, want) = choose(&look, &p, &s, |_| Some(0.0));
        assert!(want.is_empty());
        let finest = show.iter().map(|k| k.level).max().unwrap();
        assert_eq!(u32::from(finest), s.tile_max_level);
        for a in &show {
            for b in &show {
                if a != b && a.face == b.face && a.level < b.level {
                    let shift = b.level - a.level;
                    assert!(!(b.x >> shift == a.x && b.y >> shift == a.y), "{a:?} covers {b:?}");
                }
            }
        }
        assert!(show.len() < 400, "{} tiles", show.len());
        // under the city the tiles stay coarse: its own terrain covers them
        let (city, _) = choose(&ViewCone { eye: DVec3::new(0.0, 300.0, 400.0), ..look }, &p, &s, |_| Some(0.0));
        assert!(city.iter().all(|&k| !p.under_city(k) || k.level <= 10), "{city:?}");
        assert!(city.iter().any(|&k| p.under_city(k)));
        // from the orbit few coarse tiles, the far side left out
        let (orbit, _) = choose(&ViewCone { eye: DVec3::new(0.0, 2.0e6, 0.0), forward: DVec3::NEG_Y, half_angle: 0.36 }, &p, &s, |_| Some(0.0));
        assert!(orbit.len() < 120 && orbit.iter().all(|k| k.level <= 4 && u32::from(k.level) >= s.tile_min_level), "{orbit:?}");
        // only the roots there: they show and their children are wanted, coarse first
        let (show, want) = choose(&look, &p, &s, |k| (k.level == 0).then_some(0.0));
        assert!(show.iter().all(|k| k.level == 0) && !want.is_empty());
        assert!(want.iter().all(|k| k.level == 1));
    }

    #[test]
    fn a_tile_answer_becomes_ground_with_water_surfaces() {
        let v = json!({
            "n": 2,
            "height_dm": [[10, 20, 30], [-50, 0, 10], [0, 0, 0]],
            "water_dm": [[null, null, null], [0, null, 40], [null, null, null]],
            "ground": ["ggr", "wgw", "sss"],
        });
        let g = TileGround::from_query(&v).unwrap();
        assert_eq!(g.height_m[0], 1.0);
        // the sea: surface at 0, 5 m deep
        assert_eq!((g.height_m[3], g.depth_m[3]), (0.0, 5.0));
        assert_eq!((g.height_m[5], g.depth_m[5]), (4.0, 3.0));
        assert_eq!(g.ground[2], b'r');
        assert!(TileGround::from_query(&json!({"n": 4, "height_dm": [], "water_dm": [], "ground": []})).is_none());
    }

    #[test]
    fn tile_meshes_face_outwards_with_their_edges_hanging_down() {
        let p = place();
        let s = style();
        let n = 4;
        let side = (n + 1) as usize;
        let g = TileGround { n, height_m: vec![50.0; side * side], depth_m: vec![0.0; side * side], ground: vec![b'g'; side * side] };
        let palette = Palette::default();
        let colours = TileColours::new(&s, &palette);
        let key = TileKey { face: 0, level: 6, x: 32, y: 40 };
        let (mesh, anchor) = tile_mesh(key, &g, &p, &colours, 10.0);
        let up = (anchor - p.planet.centre()).normalize().as_vec3();
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(normals)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL) else {
            panic!("normals")
        };
        let ground = (n * n * 2 * 3) as usize;
        assert!(normals[..ground].iter().all(|v| Vec3::from(*v).dot(up) > 0.9));
        assert_eq!(mesh.count_vertices(), ground + 4 * n as usize * 4);
    }
}
