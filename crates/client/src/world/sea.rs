//! The sea in the city view.
//!
//! - A flat sea plane at sea level under the whole terrain: land lies above
//!   it, the sea floor below (worldgen: `terrain.patch` `sea_level_dm`).
//! - A moving wave patch (`procgen::sea`) off the city's harbour, waves from
//!   the game's weather at the port (`weather.at`), asked again every few
//!   seconds.
//! - A quay at the port and container ships at anchor in the roadstead that
//!   heave, pitch and roll with the water under their hull. The hulls are
//!   placeholders until the ship models exist (asset pipeline).

use super::frame::WorldFrame;
use super::style::WorldStyle;
use super::GameLink;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use procgen::cargo::{container, ContainerSize};
use procgen::mesh::{Mesh as PgMesh, Place, V3};
use procgen::rng::Rng;
use procgen::sea::{heading_from_course, Hull, HullResponse, SeaState, SeaSurface, ShipMotion};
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

/// Sea state of the view and its wave patch.
#[derive(Resource)]
pub struct Sea {
    kit: Kit,
    seed: u64,
    pub harbour: Option<Harbour>,
    pub state: SeaState,
    pub wind_from_deg: u16,
    /// Wind force set by the test interface (`world.sea`), instead of the weather.
    pub forced_bft: Option<u8>,
    surface: SeaSurface,
    /// Scene x, z of the wave patch centre.
    centre: Vec2,
    patch: Handle<Mesh>,
    since_weather_s: f32,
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
    let mut surface = SeaSurface::new(&kit, s.patch_m, s.patch_cells);
    let centre = harbour
        .map(|h| {
            let (x, y) = h.offshore(f64::from(s.patch_m) / 2.0, 0.0);
            let p = frame.to_scene(x, y, 0.0);
            Vec2::new(p.x, p.z)
        })
        .unwrap_or(Vec2::ZERO);
    surface.update(&state, centre.into(), 0.0);
    let patch = world.resource_mut::<Assets<Mesh>>().add(patch_to_bevy(&surface.mesh, &kit));
    let mut mats = world.resource_mut::<Assets<StandardMaterial>>();
    let sea_color = palette.get(&s.color);
    let blend = if s.alpha < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque };
    let plane_mat = mats.add(StandardMaterial {
        base_color: sea_color.with_alpha(s.alpha),
        perceptual_roughness: 0.25,
        alpha_mode: blend,
        ..default()
    });
    let wave_mat = mats.add(StandardMaterial {
        base_color: Color::WHITE.with_alpha(s.alpha),
        perceptual_roughness: 0.25,
        alpha_mode: blend,
        ..default()
    });
    let solid = mats.add(StandardMaterial { perceptual_roughness: 0.8, ..default() });

    // Flat sea out to the fog around the whole area, with a hole where the
    // wave patch lies, so no two water layers blend over each other.
    let (min, max) = area;
    let reach = Vec2::splat(style.fog_end_m);
    let hole = harbour.map(|_| (centre - Vec2::splat(s.patch_m / 2.0), centre + Vec2::splat(s.patch_m / 2.0)));
    let plane = plane_mesh(min - reach, max + reach, hole, -s.plane_below_m);
    let plane_mesh = world.resource_mut::<Assets<Mesh>>().add(plane);
    world.spawn((
        Mesh3d(plane_mesh),
        MeshMaterial3d(plane_mat),
        Transform::IDENTITY,
        bevy::light::NotShadowCaster,
        Name::new("sea plane"),
    ));
    if harbour.is_some() {
        world.spawn((
            Mesh3d(patch.clone()),
            MeshMaterial3d(wave_mat),
            Transform::from_xyz(centre.x, 0.0, centre.y),
            bevy::light::NotShadowCaster,
            Name::new("sea waves"),
        ));
    }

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
            let mesh = ship_mesh(&kit, &palette_indices(&kit, &style), seed, i as u64, hull);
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

    world.insert_resource(Sea {
        kit,
        seed,
        harbour,
        state,
        wind_from_deg: 0,
        forced_bft: None,
        surface,
        centre,
        patch,
        since_weather_s: f32::INFINITY,
    });
}

/// Palette indices of the placeholder hull: (hull, bottom, deck, house, windows).
fn palette_indices(kit: &Kit, style: &WorldStyle) -> [u8; 5] {
    let s = &style.sea;
    [&s.hull_color, &s.bottom_color, &s.deck_color, &s.house_color, &s.window_color]
        .map(|id| kit.palette.index(id).unwrap_or(0))
}

/// Placeholder container ship, bow at +Z, waterline at y = 0: a hull with a
/// pointed bow, deck house at the stern and stacks of procgen containers.
fn ship_mesh(kit: &Kit, colors: &[u8; 5], seed: u64, key: u64, hull: Hull) -> PgMesh {
    let [hull_c, bottom_c, deck_c, house_c, window_c] = *colors;
    let mut m = PgMesh::new();
    let (hl, hb) = (hull.length / 2.0, hull.beam / 2.0);
    let freeboard = (hull.draft * 0.8).max(2.0);
    let bow = hl - hull.length * 0.14;
    // plan outline, counter-clockwise seen from above
    let outline: [[f32; 2]; 6] = [
        [-hb, -hl],
        [hb, -hl],
        [hb, bow],
        [0.0, hl],
        [-hb, bow],
        [-hb, -hl],
    ];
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

    // deck house at the stern
    let house_l = hull.length * 0.08;
    let house_h = (hull.length * 0.07).max(6.0);
    let z0 = -hl + hull.length * 0.04;
    m.cuboid([-hb * 0.8, freeboard, z0], [hb * 0.8, freeboard + house_h, z0 + house_l], house_c, false);
    m.cuboid(
        [-hb * 0.82, freeboard + house_h - 2.2, z0 - 0.05],
        [hb * 0.82, freeboard + house_h - 1.0, z0 + house_l + 0.05],
        window_c,
        false,
    );

    // container stacks between the deck house and the bow
    let [cw, ch, cl] = ContainerSize::Ft40.size(kit);
    let rows = ((hull.beam * 0.9) / (cw + 0.1)).floor().max(1.0) as usize;
    let start = z0 + house_l + 2.0;
    let bays = ((bow - 2.0 - start) / (cl + 0.6)).floor().max(0.0) as usize;
    let mut rng = Rng::for_object(seed, "ship.stacks", &[key]);
    let max_tiers = (hull.draft / 3.0).round().clamp(2.0, 6.0) as usize;
    let boxes: Vec<PgMesh> = (0..4).map(|v| container(kit, seed, ContainerSize::Ft40, None, key * 8 + v)).collect();
    for bay in 0..bays {
        let z = start + bay as f32 * (cl + 0.6) + cl / 2.0;
        for row in 0..rows {
            let x = (row as f32 - (rows as f32 - 1.0) / 2.0) * (cw + 0.1);
            let tiers = 1 + rng.below(max_tiers);
            for tier in 0..tiers {
                let b = &boxes[rng.below(boxes.len())];
                let at: V3 = [x, freeboard + tier as f32 * ch, z];
                m.extend_placed(b, &Place::at(at));
            }
        }
    }
    m
}

/// Flat rectangle `min`..`max` (scene x, z) at height `y`, without `hole`.
fn plane_mesh(min: Vec2, max: Vec2, hole: Option<(Vec2, Vec2)>, y: f32) -> Mesh {
    let mut rects = Vec::new();
    match hole {
        Some((a, b)) => {
            let (a, b) = (a.clamp(min, max), b.clamp(min, max));
            rects.push((min, Vec2::new(max.x, a.y)));
            rects.push((Vec2::new(min.x, b.y), max));
            rects.push((Vec2::new(min.x, a.y), Vec2::new(a.x, b.y)));
            rects.push((Vec2::new(b.x, a.y), Vec2::new(max.x, b.y)));
        }
        None => rects.push((min, max)),
    }
    let mut positions = Vec::new();
    for (a, b) in rects {
        let (p00, p10, p01, p11) = ([a.x, y, a.y], [b.x, y, a.y], [a.x, y, b.y], [b.x, y, b.y]);
        positions.extend([p00, p01, p11, p00, p11, p10]);
    }
    let n = positions.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; n])
}

fn to_bevy(mesh: &PgMesh, kit: &Kit) -> Mesh {
    super::streets::to_bevy(mesh, kit)
}

fn patch_to_bevy(mesh: &PgMesh, kit: &Kit) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, mesh.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, mesh.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, mesh.linear_colors(&kit.palette))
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
            let (x, y) = h.offshore(f64::from(style.sea.patch_m) / 2.0, 0.0);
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

/// Moves the wave patch and the ships.
pub fn animate(
    time: Res<Time>,
    mut sea: ResMut<Sea>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut ships: Query<(&mut Ship, &mut Transform)>,
) {
    let t = time.elapsed_secs();
    let dt = time.delta_secs().min(0.25);
    let sea = &mut *sea;
    if sea.harbour.is_none() {
        return;
    }
    sea.surface.update(&sea.state, sea.centre.into(), t);
    if let Some(mut mesh) = meshes.get_mut(&sea.patch) {
        let m = &sea.surface.mesh;
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, m.positions.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, m.normals.clone());
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, m.linear_colors(&sea.kit.palette));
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
    fn placeholder_ship_carries_containers_and_floats_at_its_draft() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let hull = Hull { length: 140.0, beam: 22.0, draft: 8.0 };
        let m = ship_mesh(&kit, &[0, 1, 2, 3, 4], 1, 0, hull);
        let min_y = m.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let max_z = m.positions.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
        assert!((min_y + 8.0).abs() < 1e-3);
        assert!((max_z - 70.0).abs() < 1e-3);
        assert!(m.triangle_count() > 10_000, "containers on deck: {}", m.triangle_count());
    }
}
