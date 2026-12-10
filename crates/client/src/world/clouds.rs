//! The cloud layer over the land (`docs/specs/zoomstufen-und-kamera.md`).
//!
//! Faceted clouds from the mesh kit float at one height on the sphere, in a
//! square that repeats around the camera focus and drifts with the game's
//! wind. A cloud close to the camera dissolves, so it never hangs before the
//! lens; its shadow stays, cast by a twin that only the sun sees. Key C and
//! `world.clouds` switch the layer off.

use bevy::camera::visibility::{RenderLayers, VisibilityRange};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use procgen::Kit;
use serde_json::{Value, json};

use super::camera::CityCamera;
use super::globe_view::{Planet, PlanetPart};
use super::style::{CloudStyle, WorldStyle};
use super::{GameLink, frame::WorldFrame};

/// Render layer of the shadow twins: the sun casts their shadows, no camera
/// draws them.
pub const SHADOW_LAYER: usize = 9;

/// One cloud of the layer; `index` is its place in the field.
#[derive(Component)]
pub struct Cloud {
    index: usize,
}

/// The layer's state.
#[derive(Resource)]
pub struct Clouds {
    kit: Kit,
    seed: u64,
    /// Switched off by the player (key C) or the test interface.
    pub on: bool,
    /// Share of the layer's clouds that fly, 0 to 1, from the weather.
    pub cover: f32,
    /// Set by the test interface instead of the weather.
    pub forced_cover: Option<f32>,
    /// Wind the clouds drift with, metres per second along scene x and z.
    wind: [f32; 2],
    since_weather_s: f32,
    /// Clouds flying now.
    pub flying: usize,
}

/// Share of the clouds that fly for the game's precipitation (0 dry to 3 heavy).
pub fn cover_for(style: &CloudStyle, precipitation: u64) -> f32 {
    style.cover_by_rain.get(precipitation as usize).or(style.cover_by_rain.last()).copied().unwrap_or(0.0).clamp(0.0, 1.0)
}

/// Wind towards scene x (east) and z (south) from its force and the compass
/// direction it comes from.
pub fn wind_vector(bft: u64, from_deg: u64, speed_per_bft: f32) -> [f32; 2] {
    let to = (from_deg as f32 + 180.0).to_radians();
    let speed = bft as f32 * speed_per_bft;
    [to.sin() * speed, -to.cos() * speed]
}

/// The copy of a place in the repeating square (side `area`) nearest to `focus`.
pub fn nearest_copy(at: f32, focus: f32, area: f32) -> f32 {
    focus + (at - focus + area / 2.0).rem_euclid(area) - area / 2.0
}

/// Builds the cloud meshes and the layer's entities, all hidden until the
/// first update places them.
pub fn spawn(world: &mut World, kit: &Kit, seed: u64) {
    let style = world.resource::<WorldStyle>().clouds.clone();
    let variants = (kit.num("cloud.variants") as u64).max(1);
    let meshes: Vec<Handle<Mesh>> = {
        let mut assets = world.resource_mut::<Assets<Mesh>>();
        (0..variants).map(|v| assets.add(super::streets::to_bevy(&procgen::sky::cloud(kit, seed, false, v), kit))).collect()
    };
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        ..default()
    });
    // gone close to the camera and far from it, each with a soft change
    let range = VisibilityRange {
        start_margin: style.dissolve_m.0..style.dissolve_m.1,
        end_margin: style.far_m.0..style.far_m.1,
        use_aabb: false,
    };
    let field = procgen::sky::cloud_field(kit, seed, [0.0, 0.0], style.area_m, 1.0, false, [0.0, 0.0], 0.0);
    for (index, c) in field.iter().enumerate().take(style.count) {
        let mesh = meshes[(c.variant % variants) as usize].clone();
        let seen = (
            PlanetPart,
            Cloud { index },
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            Visibility::Hidden,
            range.clone(),
            NotShadowCaster,
            NotShadowReceiver,
        );
        world.spawn(seen);
        world.spawn((
            PlanetPart,
            Cloud { index },
            Mesh3d(mesh),
            MeshMaterial3d(material.clone()),
            Transform::default(),
            Visibility::Hidden,
            // the shadow goes where the cloud goes far out, but stays below a dissolved one
            VisibilityRange { start_margin: 0.0..0.0, end_margin: style.far_m.0..style.far_m.1, use_aabb: false },
            RenderLayers::layer(SHADOW_LAYER),
        ));
    }
    world.insert_resource(Clouds {
        kit: kit.clone(),
        seed,
        on: true,
        cover: cover_for(&style, 0),
        forced_cover: None,
        wind: [0.0, 0.0],
        since_weather_s: f32::INFINITY,
        flying: 0,
    });
}

/// Key C switches the layer.
pub fn keys(keys: Res<ButtonInput<KeyCode>>, mut clouds: ResMut<Clouds>) {
    if keys.just_pressed(KeyCode::KeyC) {
        clouds.on = !clouds.on;
    }
}

/// Asks the weather over the city every few seconds: rain brings more
/// clouds, the wind moves them.
pub fn follow_weather(
    time: Res<Time>,
    style: Res<WorldStyle>,
    link: Option<Res<GameLink>>,
    frame: Option<Res<WorldFrame>>,
    mut clouds: ResMut<Clouds>,
) {
    clouds.since_weather_s += time.delta_secs();
    if clouds.since_weather_s < style.clouds.weather_every_s {
        return;
    }
    clouds.since_weather_s = 0.0;
    let (Some(link), Some(frame)) = (link, frame) else {
        return;
    };
    let Ok(w) = link.query("weather.at", &json!({"face": frame.face, "x": frame.cx, "y": frame.cy})) else {
        return;
    };
    clouds.wind = wind_vector(w["wind_bft"].as_u64().unwrap_or(0), w["wind_dir_deg"].as_u64().unwrap_or(0), style.clouds.drift_per_bft);
    if clouds.forced_cover.is_none() {
        clouds.cover = cover_for(&style.clouds, w["precipitation"].as_u64().unwrap_or(0));
    }
}

/// Places the clouds around the camera focus on the sphere.
pub fn update(
    time: Res<Time>,
    style: Res<WorldStyle>,
    planet: Option<Res<Planet>>,
    mut clouds: ResMut<Clouds>,
    cams: Query<&CityCamera>,
    mut parts: Query<(&Cloud, &mut Transform, &mut Visibility)>,
) {
    let (Some(planet), Ok(cam)) = (planet, cams.single()) else {
        return;
    };
    let s = &style.clouds;
    let cover = clouds.forced_cover.unwrap_or(clouds.cover);
    let flying = if clouds.on { (s.count as f32 * cover).round() as usize } else { 0 };
    clouds.flying = flying;
    if flying == 0 {
        for (_, _, mut v) in &mut parts {
            v.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let field = procgen::sky::cloud_field(&clouds.kit, clouds.seed, [0.0, 0.0], s.area_m, 1.0, false, clouds.wind, time.elapsed_secs());
    for (cloud, mut transform, mut v) in &mut parts {
        let Some(c) = field.get(cloud.index).filter(|_| cloud.index < flying) else {
            v.set_if_neq(Visibility::Hidden);
            continue;
        };
        let at = Vec2::new(nearest_copy(c.pos[0], cam.focus.x, s.area_m), nearest_copy(c.pos[2], cam.focus.y, s.area_m));
        let dir = planet.dir_of_focus(at);
        let (east, up, south) = planet.frame_at(dir);
        *transform = Transform {
            translation: planet.point(dir, f64::from(s.height_m)).as_vec3(),
            rotation: Quat::from_mat3(&Mat3::from_cols(east.as_vec3(), up.as_vec3(), south.as_vec3())),
            scale: Vec3::splat(c.scale * s.size),
        };
        v.set_if_neq(Visibility::Inherited);
    }
}

/// `world.clouds {on?, cover?}`: switches the layer and sets the share of
/// clouds that fly (`cover: null` follows the weather again).
pub fn set(world: &mut World, on: Option<bool>, cover: Option<Option<f32>>) -> Option<Value> {
    let mut clouds = world.get_resource_mut::<Clouds>()?;
    if let Some(on) = on {
        clouds.on = on;
    }
    if let Some(cover) = cover {
        clouds.forced_cover = cover.map(|c| c.clamp(0.0, 1.0));
        clouds.since_weather_s = f32::INFINITY;
    }
    // the answer shows the layer as set, not as last drawn
    let _ = world.run_system_cached(update);
    Some(state(world))
}

/// State for the test interface (`world.stats` → `clouds`).
pub fn state(world: &mut World) -> Value {
    let Some(clouds) = world.get_resource::<Clouds>() else {
        return Value::Null;
    };
    let base = json!({
        "on": clouds.on,
        "cover": clouds.forced_cover.unwrap_or(clouds.cover),
        "forced": clouds.forced_cover.is_some(),
        "flying": clouds.flying,
        "wind": clouds.wind,
    });
    // of the clouds flying, those the camera draws and those dissolved or out of sight
    let mut q = world.query_filtered::<(&Visibility, &ViewVisibility), (With<Cloud>, Without<RenderLayers>)>();
    let drawn = q.iter(world).filter(|(v, seen)| **v != Visibility::Hidden && seen.get()).count();
    let mut twins = world.query_filtered::<&Visibility, (With<Cloud>, With<RenderLayers>)>();
    let shadows = twins.iter(world).filter(|v| **v != Visibility::Hidden).count();
    let mut out = base;
    out["drawn"] = json!(drawn);
    out["shadow_casters"] = json!(shadows);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rain_brings_clouds_and_the_wind_carries_them() {
        let style = WorldStyle::builtin().unwrap().clouds;
        // never more than two fifths of the layer on a dry day (the picture stays readable)
        assert!(cover_for(&style, 0) <= 0.4);
        assert!(cover_for(&style, 3) > cover_for(&style, 1));
        assert_eq!(cover_for(&style, 9), cover_for(&style, 3));
        // wind from the north blows south (+z), from the west blows east (+x)
        let south = wind_vector(4, 0, 2.0);
        assert!(south[0].abs() < 1e-4 && (south[1] - 8.0).abs() < 1e-4, "{south:?}");
        let east = wind_vector(2, 270, 2.0);
        assert!((east[0] - 4.0).abs() < 1e-4 && east[1].abs() < 1e-4, "{east:?}");
    }

    #[test]
    fn the_cloud_square_repeats_around_the_focus() {
        // a cloud never lies more than half a square from the focus …
        for focus in [-70_000.0, 0.0, 12_345.0, 400_000.0] {
            for at in [-19_000.0, 0.0, 7_500.0, 19_999.0] {
                let x = nearest_copy(at, focus, 40_000.0);
                assert!((x - focus).abs() <= 20_000.0, "{x} {focus}");
                // … and stays on its own grid of copies
                assert!(((x - at) / 40_000.0 - ((x - at) / 40_000.0).round()).abs() < 1e-3);
            }
        }
        // near its own place it does not move with the camera
        assert_eq!(nearest_copy(5_000.0, 100.0, 40_000.0), 5_000.0);
        assert_eq!(nearest_copy(5_000.0, 9_000.0, 40_000.0), 5_000.0);
    }
}
