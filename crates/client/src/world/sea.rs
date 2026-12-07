//! The sea in the city view.
//!
//! - One sea surface at sea level (worldgen: `terrain.patch` `sea_level_dm`;
//!   land lies above it, the sea floor below): a grid around the camera,
//!   fine near the focus and coarser outwards, moved on the GPU by the same
//!   Gerstner waves as `procgen::sea` (`water.wesl`). Waves come from the
//!   game's weather at the port (`weather.at`), asked again every few seconds,
//!   and calm down in shallow water (depth map from the terrain).
//! - A quay at the port and container ships at anchor in the roadstead that
//!   heave, pitch and roll with the water under their hull. The hulls are
//!   placeholders until the ship models exist (asset pipeline).

use super::frame::WorldFrame;
use super::style::WorldStyle;
use super::GameLink;
use bevy::asset::RenderAssetUsages;
use super::terrain::HeightGrid;
use bevy::image::ImageSampler;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Extent3d, ShaderType, TextureDimension, TextureFormat};
use bevy::shader::ShaderRef;
use procgen::cargo::{container, ContainerSize};
use procgen::mesh::{Mesh as PgMesh, Place};
use procgen::rng::Rng;
use procgen::sea::{heading_from_course, Hull, HullResponse, SeaState, ShipMotion};
use procgen::Kit;
use serde_json::{json, Value};

/// The city's port (`port.list`): last land point on the shore and the
/// compass direction towards the open sea.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Harbour {
    pub port: u64,
    /// Face metres.
    pub shore: (f64, f64),
    pub sea_dir_deg: f32,
}

impl Harbour {
    /// The port of `city` on `face`, if it has one.
    pub fn of_city(ports: &Value, city: u64, face: u8) -> Option<Self> {
        ports["ports"].as_array()?.iter().find_map(|p| {
            let pos = &p["pos"];
            (p["city"].as_u64() == Some(city) && pos["face"].as_u64() == Some(u64::from(face)))
                .then(|| Harbour {
                    port: p["id"].as_u64().unwrap_or(0),
                    shore: (pos["x_m"].as_f64().unwrap_or(0.0), pos["y_m"].as_f64().unwrap_or(0.0)),
                    sea_dir_deg: p["sea_dir_deg"].as_f64().unwrap_or(0.0) as f32,
                })
        })
    }

    /// Unit vector towards the sea in face coordinates (north is +y).
    pub fn seaward(&self) -> (f64, f64) {
        let a = f64::from(self.sea_dir_deg).to_radians();
        (a.sin(), a.cos())
    }

    /// Face point `out` metres seaward of the shore and `side` metres to the
    /// right (seen from land).
    pub fn offshore(&self, out: f64, side: f64) -> (f64, f64) {
        let (dx, dy) = self.seaward();
        (self.shore.0 + dx * out + dy * side, self.shore.1 + dy * out - dx * side)
    }
}

/// Sea state of the view and its water material.
#[derive(Resource)]
pub struct Sea {
    kit: Kit,
    seed: u64,
    pub harbour: Option<Harbour>,
    pub state: SeaState,
    pub wind_from_deg: u16,
    /// Wind force set by the test interface (`world.sea`), instead of the weather.
    pub forced_bft: Option<u8>,
    material: Handle<WaterMaterial>,
    since_weather_s: f32,
}

/// The sea grid; it moves with the camera focus in whole steps.
#[derive(Component)]
pub struct SeaGrid {
    snap_m: f32,
}

/// A ship at anchor: rests at `base` and moves with the waves.
#[derive(Component)]
pub struct Ship {
    hull: Hull,
    response: HullResponse,
    motion: ShipMotion,
    base: Vec3,
    /// Heading in the `procgen::sea` convention.
    heading: f32,
    /// Bow direction in the scene, as a rotation about +Y.
    yaw: Quat,
}

/// Sea plane, wave patch, quay and ships. Called once the terrain is known.
pub fn spawn(world: &mut World, kit: Kit, seed: u64, harbour: Option<Harbour>, area: (Vec2, Vec2)) {
    let style = world.resource::<WorldStyle>().clone();
    let palette = world.resource::<super::style::Palette>().clone();
    let frame = *world.resource::<WorldFrame>();
    let s = &style.sea;

    let state = SeaState::from_weather(&kit, seed, 0, 0, 0);
    let depth_map = {
        let grid = world.resource::<HeightGrid>();
        depth_image(grid, s.depth_scale_m)
    };
    let depth_map = world.resource_mut::<Assets<Image>>().add(depth_map);
    let (min, max) = area;
    let lin = |id: &str| -> Vec4 { palette.get(id).to_linear().to_vec4() };
    let ext = WaterExtension {
        params: WaterParams {
            waves_a: [Vec4::ZERO; MAX_WAVES],
            waves_b: [Vec4::ZERO; MAX_WAVES],
            misc: Vec4::ZERO,
            detail: Vec4::new(0.0, 0.0, 1.0, s.sky_reflection),
            area: Vec4::new(min.x, min.y, max.x - min.x, max.y - min.y),
            depth: Vec4::new(s.depth_scale_m, s.full_waves_depth_m, s.shore_foam_m, s.deep_color_depth_m),
            deep: lin(&s.deep_color),
            shallow: lin(&s.shallow_color),
            foam: lin(&s.foam_color),
            sky: lin(&style.sky_reflection_color).truncate().extend(s.sky_brightness),
            extra: Vec4::ZERO,
        },
        depth_map,
    };
    let material = world.resource_mut::<Assets<WaterMaterial>>().add(WaterMaterial {
        base: StandardMaterial { perceptual_roughness: 0.08, reflectance: 0.6, ..default() },
        extension: ext,
    });
    let grid_mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(sea_grid(s.grid_steps, s.inner_step_m, s.reach_m));
    world.spawn((
        Mesh3d(grid_mesh),
        MeshMaterial3d(material.clone()),
        Transform::IDENTITY,
        bevy::light::NotShadowCaster,
        bevy::camera::visibility::NoFrustumCulling,
        SeaGrid { snap_m: s.inner_step_m * 8.0 },
        Name::new("sea"),
    ));
    let solid = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial { perceptual_roughness: 0.8, ..default() });

    if let Some(h) = harbour {
        // Quay along the shore, water side towards the sea.
        let cells = (s.quay_m / kit.num("infra.cell")).round().max(1.0) as u32;
        let quay = procgen::infra::quay(&kit, seed, cells, h.port);
        let shore = frame.to_scene(h.shore.0, h.shore.1, 0.0);
        let (dx, dy) = h.seaward();
        // quay water face is +X: turn +X to the seaward direction
        let seaward_scene = Vec2::new(dx as f32, -(dy as f32));
        let yaw = f32::atan2(-seaward_scene.y, seaward_scene.x);
        let m = to_bevy(&quay, &kit);
        let handle = world.resource_mut::<Assets<Mesh>>().add(m);
        world.spawn((
            Mesh3d(handle),
            MeshMaterial3d(solid.clone()),
            Transform::from_translation(Vec3::new(shore.x, 0.0, shore.z))
                .with_rotation(Quat::from_rotation_y(yaw)),
            Name::new("quay"),
        ));

        for (i, spec) in s.ships.iter().enumerate() {
            let hull = Hull { length: spec.length_m, beam: spec.beam_m, draft: spec.draft_m };
            let (x, y) = h.offshore(f64::from(spec.out_m), f64::from(spec.side_m));
            let p = frame.to_scene(x, y, 0.0);
            // At anchor the bow points into the sea, turned a little per ship.
            let course = (h.sea_dir_deg + spec.turn_deg).rem_euclid(360.0);
            let a = course.to_radians();
            let yaw = Quat::from_rotation_y(f32::atan2(a.sin(), a.cos()) + std::f32::consts::PI);
            let mesh = ship_mesh(&kit, &palette_indices(&kit, &style), seed, i as u64, hull, spec.tiers);
            let handle = world.resource_mut::<Assets<Mesh>>().add(to_bevy(&mesh, &kit));
            world.spawn((
                Mesh3d(handle),
                MeshMaterial3d(solid.clone()),
                Transform::from_translation(p).with_rotation(yaw),
                Ship {
                    hull,
                    response: HullResponse::new(&kit, hull),
                    motion: ShipMotion::default(),
                    base: p,
                    heading: heading_from_course(course),
                    yaw,
                },
                Name::new(format!("ship {i}")),
            ));
        }
    }

    let mut sea = Sea {
        kit,
        seed,
        harbour,
        state,
        wind_from_deg: 0,
        forced_bft: None,
        material,
        since_weather_s: f32::INFINITY,
    };
    // calm until the first weather report
    sea.state = SeaState::from_weather(&sea.kit, seed, 0, 0, sea.harbour.map_or(0, |h| h.port));
    world.insert_resource(sea);
}

/// Palette indices of the placeholder hull: (hull, bottom, deck, house, windows).
fn palette_indices(kit: &Kit, style: &WorldStyle) -> [u8; 5] {
    let s = &style.sea;
    [&s.hull_color, &s.bottom_color, &s.deck_color, &s.house_color, &s.window_color]
        .map(|id| kit.palette.index(id).unwrap_or(0))
}

/// Placeholder container ship, bow at +Z, waterline at y = 0, in the game's
/// stylised scale (Keith 07.12.2026): a short hull with a pointed bow, a
/// deck house at the stern and neat full stacks of real-size 40 ft
/// containers, `tiers` high, as many bays and rows as the hull holds.
fn ship_mesh(kit: &Kit, colors: &[u8; 5], seed: u64, key: u64, hull: Hull, tiers: usize) -> PgMesh {
    let [hull_c, bottom_c, deck_c, house_c, window_c] = *colors;
    let mut m = PgMesh::new();
    let (hl, hb) = (hull.length / 2.0, hull.beam / 2.0);
    let freeboard = (hull.draft * 0.7).max(1.6);
    let bow = hl - hull.length * 0.18;
    // plan outline, counter-clockwise seen from above
    let outline: [[f32; 2]; 6] = [[-hb, -hl], [hb, -hl], [hb, bow], [0.0, hl], [-hb, bow], [-hb, -hl]];
    let band = |m: &mut PgMesh, y0: f32, y1: f32, c: u8| {
        for w in outline.windows(2) {
            let (a, b) = (w[0], w[1]);
            m.quad([a[0], y0, a[1]], [b[0], y0, b[1]], [b[0], y1, b[1]], [a[0], y1, a[1]], c);
        }
    };
    band(&mut m, -hull.draft, 0.0, bottom_c);
    band(&mut m, 0.0, freeboard, hull_c);
    m.quad([-hb, freeboard, -hl], [hb, freeboard, -hl], [hb, freeboard, bow], [-hb, freeboard, bow], deck_c);
    m.tri([-hb, freeboard, bow], [hb, freeboard, bow], [0.0, freeboard, hl], deck_c);

    // deck house at the stern: block with a window band and a funnel
    let house_l = (hull.length * 0.12).max(5.0);
    let house_h = 6.5;
    let z0 = -hl + 1.0;
    m.cuboid([-hb * 0.85, freeboard, z0], [hb * 0.85, freeboard + house_h, z0 + house_l], house_c, false);
    m.cuboid(
        [-hb * 0.87, freeboard + house_h - 2.0, z0 + house_l - 0.4],
        [hb * 0.87, freeboard + house_h - 0.8, z0 + house_l + 0.05],
        window_c,
        false,
    );
    m.cuboid([-0.8, freeboard + house_h, z0 + 0.8], [0.8, freeboard + house_h + 2.2, z0 + 2.6], hull_c, false);

    // container stacks between the deck house and the bow, full and even
    let [cw, ch, cl] = ContainerSize::Ft40.size(kit);
    let gap = 0.3;
    let rows = (((hull.beam - 1.0) + gap) / (cw + gap)).floor().max(1.0) as usize;
    let start = z0 + house_l + 1.0;
    let bays = ((bow - 0.5 - start + gap) / (cl + gap)).floor().max(0.0) as usize;
    let mut rng = Rng::for_object(seed, "ship.stacks", &[key]);
    let colours = kit.colors("container.paint");
    for bay in 0..bays {
        let z = start + bay as f32 * (cl + gap) + cl / 2.0;
        for row in 0..rows {
            let x = (row as f32 - (rows as f32 - 1.0) / 2.0) * (cw + gap);
            for tier in 0..tiers {
                let paint = *rng.pick(colours);
                let b = container(kit, seed, ContainerSize::Ft40, Some(paint), key * 64 + (bay * 8 + row * 2 + tier) as u64);
                m.extend_placed(&b, &Place::at([x, freeboard + tier as f32 * ch, z]));
            }
        }
    }
    m
}

/// Containers a placeholder ship of this hull carries.
#[cfg(test)]
fn ship_capacity(kit: &Kit, hull: Hull, tiers: usize) -> usize {
    let [cw, _, cl] = ContainerSize::Ft40.size(kit);
    let gap = 0.3;
    let rows = (((hull.beam - 1.0) + gap) / (cw + gap)).floor().max(1.0) as usize;
    let hl = hull.length / 2.0;
    let start = -hl + 1.0 + (hull.length * 0.12).max(5.0) + 1.0;
    let bow = hl - hull.length * 0.18;
    let bays = ((bow - 0.5 - start + gap) / (cl + gap)).floor().max(0.0) as usize;
    bays * rows * tiers
}

fn to_bevy(mesh: &PgMesh, kit: &Kit) -> Mesh {
    super::streets::to_bevy(mesh, kit)
}

/// Asks the weather at the port every few seconds and rebuilds the waves
/// when wind force or direction changed.
pub fn follow_weather(
    time: Res<Time>,
    style: Res<WorldStyle>,
    link: Option<Res<GameLink>>,
    frame: Res<WorldFrame>,
    mut sea: ResMut<Sea>,
) {
    sea.since_weather_s += time.delta_secs();
    if sea.since_weather_s < style.sea.weather_every_s {
        return;
    }
    sea.since_weather_s = 0.0;
    let Some(h) = sea.harbour else {
        return;
    };
    let (bft, from) = match sea.forced_bft {
        Some(b) => (b, sea.wind_from_deg),
        None => {
            let Some(link) = link else {
                return;
            };
            let (x, y) = h.offshore(f64::from(style.sea.roadstead_m) / 2.0, 0.0);
            let w = link.query(
                "weather.at",
                &json!({"face": frame.face, "x": x.round() as i64, "y": y.round() as i64}),
            );
            match w {
                Ok(w) => (
                    w["wind_bft"].as_u64().unwrap_or(0).min(12) as u8,
                    w["wind_dir_deg"].as_u64().unwrap_or(0) as u16,
                ),
                Err(err) => {
                    warn!(system = "client", code = "E-CLIENT-0016", error = %err, "weather query failed");
                    return;
                }
            }
        }
    };
    set_wind(&mut sea, bft, from);
}

fn set_wind(sea: &mut Sea, bft: u8, from_deg: u16) {
    if sea.state.beaufort == bft && sea.wind_from_deg == from_deg {
        return;
    }
    sea.wind_from_deg = from_deg;
    sea.state = SeaState::from_weather(&sea.kit, sea.seed, bft, from_deg, sea.harbour.map_or(0, |h| h.port));
}

/// Hands time and waves to the water shader and moves the ships.
pub fn animate(
    time: Res<Time>,
    sea: Res<Sea>,
    mut materials: ResMut<Assets<WaterMaterial>>,
    mut ships: Query<(&mut Ship, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    let dt = time.delta_secs().min(0.25);
    if let Some(mut m) = materials.get_mut(&sea.material) {
        let p = &mut m.extension.params;
        let state = &sea.state;
        for (i, w) in state.waves.iter().take(MAX_WAVES).enumerate() {
            p.waves_a[i] = Vec4::new(w.dir[0], w.dir[1], w.k, w.omega);
            p.waves_b[i] = Vec4::new(w.amp, w.q, w.phase, 0.0);
        }
        let count = state.waves.len().min(MAX_WAVES);
        p.misc = Vec4::new(t, count as f32, state.max_height(), sea.kit.num("sea.foam_level"));
        let wind = Vec2::new(state.wind_dir.sin(), state.wind_dir.cos());
        let ripple = 0.25 + 0.12 * f32::from(state.beaufort);
        p.detail = Vec4::new(ripple, wind.x, wind.y, p.detail.w);
        // crest foam from fresh breeze on (Beaufort 5), full in a gale
        p.extra.x = ((f32::from(state.beaufort) - 4.0) / 4.0).clamp(0.0, 1.0);
    }
    for (mut ship, mut transform) in &mut ships {
        let ship = &mut *ship;
        let pos = [ship.base.x, ship.base.z];
        ship.motion.step(&sea.kit, &sea.state, ship.hull, &ship.response, pos, ship.heading, t, dt);
        transform.translation = ship.base + Vec3::Y * ship.motion.heave;
        // pitch bow up about the ship's beam axis, roll starboard down about its length
        transform.rotation = ship.yaw
            * Quat::from_rotation_x(-ship.motion.pitch)
            * Quat::from_rotation_z(ship.motion.roll);
    }
}

/// Keeps the sea grid under the camera focus, moved in whole steps so the
/// fine middle does not swim.
pub fn follow_camera(
    cams: Query<&super::camera::CityCamera>,
    mut grids: Query<(&SeaGrid, &mut Transform)>,
) {
    let Ok(cam) = cams.single() else {
        return;
    };
    for (grid, mut transform) in &mut grids {
        let snapped = (cam.focus / grid.snap_m).round() * grid.snap_m;
        if transform.translation.xz() != snapped {
            transform.translation = Vec3::new(snapped.x, 0.0, snapped.y);
        }
    }
}

/// Test interface `world.sea {beaufort, from_deg?}`: sets the view's sea
/// state (the game's weather stays as it is); `{beaufort: null}` follows the
/// weather again. Returns the sea state.
pub fn force(world: &mut World, beaufort: Option<u8>, from_deg: Option<u16>) -> Option<Value> {
    let ships = world.query::<&Ship>().iter(world).count();
    let mut sea = world.get_resource_mut::<Sea>()?;
    sea.forced_bft = beaufort.map(|b| b.min(12));
    if let Some(b) = sea.forced_bft {
        let from = from_deg.unwrap_or(sea.wind_from_deg) % 360;
        set_wind(&mut sea, b, from);
    } else {
        sea.since_weather_s = f32::INFINITY;
    }
    Some(stats(&sea, ships))
}

pub fn stats(sea: &Sea, ships: usize) -> Value {
    json!({
        "port": sea.harbour.map(|h| h.port),
        "beaufort": sea.state.beaufort,
        "wind_from_deg": sea.wind_from_deg,
        "wave_height_m": sea.state.hs,
        "forced": sea.forced_bft.is_some(),
        "ships": ships,
    })
}

/// Waves the shader takes (procgen uses `sea.wave_count`, at most this many).
pub const MAX_WAVES: usize = 8;

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct WaterParams {
    pub waves_a: [Vec4; MAX_WAVES],
    pub waves_b: [Vec4; MAX_WAVES],
    pub misc: Vec4,
    pub detail: Vec4,
    pub area: Vec4,
    pub depth: Vec4,
    pub deep: Vec4,
    pub shallow: Vec4,
    pub foam: Vec4,
    pub sky: Vec4,
    pub extra: Vec4,
}

/// Wave motion, depth colours, foam and sky reflection of the sea (`water.wesl`).
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct WaterExtension {
    #[uniform(100)]
    pub params: WaterParams,
    /// Water depth below sea level, red channel, `depth_scale_m` per unit.
    #[texture(101)]
    #[sampler(102)]
    pub depth_map: Handle<Image>,
}

pub type WaterMaterial = ExtendedMaterial<StandardMaterial, WaterExtension>;

impl MaterialExtension for WaterExtension {
    fn vertex_shader() -> ShaderRef {
        "embedded://pp_client/world/water.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "embedded://pp_client/world/water.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "embedded://pp_client/world/water_prepass.wesl".into()
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// Grid centred on the origin, `steps` cells from the middle to each side:
/// `inner` metres wide in the middle, growing evenly so the last line lies
/// `reach` metres out.
pub fn sea_grid(steps: usize, inner: f32, reach: f32) -> Mesh {
    let lines = grid_lines(steps, inner, reach);
    let n = lines.len();
    let mut positions = Vec::with_capacity(n * n);
    for &z in &lines {
        for &x in &lines {
            positions.push([x, 0.0, z]);
        }
    }
    let mut indices = Vec::with_capacity((n - 1) * (n - 1) * 6);
    for j in 0..n - 1 {
        for i in 0..n - 1 {
            let a = (j * n + i) as u32;
            let (b, c, d) = (a + 1, a + n as u32, a + n as u32 + 1);
            // counter-clockwise seen from above (+Y)
            indices.extend([a, c, d, a, d, b]);
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n * n])
        .with_inserted_indices(Indices::U32(indices))
}

/// Line positions from -reach to +reach: cell widths grow by a constant
/// factor from `inner` in the middle.
fn grid_lines(steps: usize, inner: f32, reach: f32) -> Vec<f32> {
    let steps = steps.max(1);
    // find the growth factor r with inner * (r^steps - 1) / (r - 1) = reach
    let total = |r: f32| if (r - 1.0).abs() < 1e-6 { inner * steps as f32 } else { inner * (r.powi(steps as i32) - 1.0) / (r - 1.0) };
    let (mut lo, mut hi) = (1.0f32, 2.0f32);
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if total(mid) < reach { lo = mid } else { hi = mid }
    }
    let r = (lo + hi) / 2.0;
    let mut half = vec![0.0f32];
    let mut w = inner;
    for _ in 0..steps {
        let next = half[half.len() - 1] + w;
        half.push(next);
        w *= r;
    }
    let mut lines: Vec<f32> = half.iter().rev().map(|v| -v).collect();
    lines.extend(half.iter().skip(1));
    lines
}

/// Water depth below sea level per terrain sample as an image in scene
/// orientation (+x right, +z down the rows), 0 on land.
fn depth_image(grid: &HeightGrid, scale_m: f32) -> Image {
    let (nx, ny) = (grid.cells_x() + 1, grid.cells_y() + 1);
    let mut data = vec![0u8; nx * ny];
    for row in 0..ny {
        // scene +z is face -y: the first row is the northern edge
        let j = ny - 1 - row;
        for i in 0..nx {
            let depth = (-grid.h(i, j)).max(0.0);
            data[row * nx + i] = ((depth / scale_m).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    let mut image = Image::new(
        Extent3d { width: nx as u32, height: ny as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn harbour_is_found_and_offshore_points_lie_seaward() {
        let ports = json!({"ports": [
            {"id": 3, "city": 1, "pos": {"face": 0, "x_m": 100, "y_m": 0}, "sea_dir_deg": 90.0, "coast_m": 10},
            {"id": 4, "city": 2, "pos": {"face": 0, "x_m": 0, "y_m": -50}, "sea_dir_deg": 180.0, "coast_m": 10},
        ]});
        assert_eq!(Harbour::of_city(&ports, 1, 1), None);
        let h = Harbour::of_city(&ports, 2, 0).unwrap();
        assert_eq!(h.port, 4);
        // sea to the south: out goes to -y, right (seen from land) is west
        let (x, y) = h.offshore(100.0, 10.0);
        assert!((x + 10.0).abs() < 1e-6 && (y + 150.0).abs() < 1e-6, "{x} {y}");
    }

    #[test]
    fn sea_grid_is_fine_in_the_middle_and_reaches_out() {
        let lines = grid_lines(100, 1.0, 6000.0);
        assert_eq!(lines.len(), 201);
        assert!((lines[100]).abs() < 1e-6);
        assert!((lines[101] - 1.0).abs() < 1e-4);
        assert!((lines[200] - 6000.0).abs() < 1.0, "{}", lines[200]);
        assert!((lines[0] + 6000.0).abs() < 1.0);
        assert!(lines.windows(2).all(|w| w[1] > w[0]));
    }

    #[test]
    fn placeholder_ships_carry_about_sixteen_containers() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let style = WorldStyle::builtin().unwrap();
        let big = &style.sea.ships[0];
        let hull = Hull { length: big.length_m, beam: big.beam_m, draft: big.draft_m };
        assert_eq!(ship_capacity(&kit, hull, big.tiers), 16, "Keith 07.12.2026: about 16 containers");
        for spec in &style.sea.ships {
            let hull = Hull { length: spec.length_m, beam: spec.beam_m, draft: spec.draft_m };
            assert!(ship_capacity(&kit, hull, spec.tiers) >= 4);
        }
        let m = ship_mesh(&kit, &[0, 1, 2, 3, 4], 1, 0, hull, big.tiers);
        let min_y = m.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let max_z = m.positions.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
        assert!((min_y + big.draft_m).abs() < 1e-3);
        assert!((max_z - big.length_m / 2.0).abs() < 1e-3);
    }
}
