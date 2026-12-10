//! The sky around the planet: the haze before the horizon, the rim of the
//! atmosphere seen from space and the stars behind it
//! (`docs/specs/zoomstufen-und-kamera.md`). There is no mist over the
//! land: the ground only fades into the sky colour on its last stretch
//! before the horizon, which from the orbit is the planet's bright edge.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::Face;

use super::camera::CityCamera;
use super::globe_view::{Planet, PlanetPart};
use super::style::{GlobeViewStyle, Palette, SkyStyle, WorldStyle};

/// Where the ground fades into the sky for a camera `distance` from its
/// focus, looking down at `pitch` (radians): the distances to the start of
/// the fade and to the horizon, and the eye's height over the sphere.
pub fn horizon(radius: f64, distance: f64, pitch: f64, s: &SkyStyle) -> (f32, f32, f32) {
    let (up, along) = (distance * pitch.sin(), distance * pitch.cos());
    let h = ((radius + up).hypot(along) - radius).max(1.0);
    let edge = (2.0 * radius * h + h * h).sqrt().max(f64::from(s.horizon_min_m));
    // straight down the ground is `h` away: the fade lies in the stretch
    // between that and the horizon, so the land below the camera stays clear
    let near = h.min(edge);
    let start = near + (edge - near) * f64::from(s.horizon_fade_from);
    (start as f32, edge as f32, h as f32)
}

/// How much of space shows at a camera distance: 0 in the city, 1 in the orbit.
pub fn space_share(g: &GlobeViewStyle, distance: f32) -> f32 {
    let x = ((distance - g.space_from_m) / (g.space_full_m - g.space_from_m)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A shell of the atmosphere's rim; `alpha` is its full strength.
#[derive(Component)]
pub struct RimShell {
    alpha: f32,
}

/// The stars: one mesh on a unit sphere that follows the camera.
#[derive(Component)]
pub struct Stars;

/// Directions and sizes of the stars, the same every time.
fn star_field(count: usize, size: f32) -> Vec<(Vec3, f32, f32)> {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        // splitmix64
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    };
    (0..count)
        .map(|_| {
            // even over the sphere
            let (y, turn) = (next() * 2.0 - 1.0, next() * std::f32::consts::TAU);
            let r = (1.0 - y * y).sqrt();
            let bright = next();
            // few bright stars, many faint ones
            (Vec3::new(r * turn.cos(), y, r * turn.sin()), size * (0.5 + bright * bright), 0.35 + 0.65 * bright)
        })
        .collect()
}

fn star_mesh(count: usize, size: f32, color: Color) -> Mesh {
    let c = color.to_linear().to_f32_array();
    let (mut positions, mut colors, mut indices) = (Vec::new(), Vec::new(), Vec::new());
    for (dir, size, bright) in star_field(count, size) {
        // a small square facing the middle
        let side = dir.any_orthonormal_vector() * size;
        let other = dir.cross(side);
        let n = positions.len() as u32;
        for corner in [dir - side - other, dir + side - other, dir + side + other, dir - side + other] {
            positions.push(corner.to_array());
            colors.push([c[0], c[1], c[2], bright]);
        }
        // seen from inside
        indices.extend([n, n + 2, n + 1, n, n + 3, n + 2]);
    }
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_indices(Indices::U32(indices))
}

/// A material that only shows its colour: no light, no fog, see-through.
fn glow(color: Color, cull: Option<Face>) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        unlit: true,
        fog_enabled: false,
        alpha_mode: AlphaMode::Blend,
        cull_mode: cull,
        ..default()
    }
}

/// The rim shells around the planet and the stars, hidden until the camera
/// leaves for space.
pub fn spawn(world: &mut World, planet: &Planet, style: &SkyStyle, palette: &Palette) {
    let rim = palette.get(&style.rim_color);
    let ball = world.resource_mut::<Assets<Mesh>>().add(Sphere::new(1.0).mesh().ico(6).expect("sphere"));
    let centre = planet.centre().as_vec3();
    for &(scale, alpha) in &style.rim_shells {
        // only the far half shows, around the planet's edge
        let material = world.resource_mut::<Assets<StandardMaterial>>().add(glow(rim.with_alpha(0.0), Some(Face::Front)));
        world.spawn((
            PlanetPart,
            RimShell { alpha },
            Mesh3d(ball.clone()),
            MeshMaterial3d(material),
            Transform::from_translation(centre).with_scale(Vec3::splat(planet.radius as f32 * scale)),
            Visibility::Hidden,
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
    let mesh = world.resource_mut::<Assets<Mesh>>().add(star_mesh(style.star_count, style.star_size, palette.get(&style.star_color)));
    let material = world.resource_mut::<Assets<StandardMaterial>>().add(glow(Color::WHITE.with_alpha(0.0), None));
    world.spawn((
        PlanetPart,
        Stars,
        Mesh3d(mesh),
        MeshMaterial3d(material),
        Transform::IDENTITY,
        Visibility::Hidden,
        bevy::camera::visibility::NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

/// Rim and stars come up with the share of space in the view; the stars
/// stay around the camera, just inside its far plane.
#[allow(clippy::type_complexity)]
pub fn update(
    style: Res<WorldStyle>,
    cams: Query<(&CityCamera, &Transform, &Projection)>,
    mut shells: Query<(&RimShell, &MeshMaterial3d<StandardMaterial>, &mut Visibility), Without<Stars>>,
    mut stars: Query<(&mut Transform, &MeshMaterial3d<StandardMaterial>, &mut Visibility), (With<Stars>, Without<CityCamera>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut last: Local<f32>,
) {
    let Ok((cam, at, projection)) = cams.single() else {
        return;
    };
    let share = space_share(&style.globe, cam.distance_m);
    if let (Ok((mut t, _, _)), Projection::Perspective(p)) = (stars.single_mut(), projection)
        && share > 0.0
    {
        t.translation = at.translation;
        t.scale = Vec3::splat(p.far * 0.9);
    }
    if (share - *last).abs() < 0.002 && (share > 0.0) == (*last > 0.0) {
        return;
    }
    *last = share;
    let shown = if share > 0.0 { Visibility::Inherited } else { Visibility::Hidden };
    // the rim is there as soon as the planet's edge is: early in the blend
    let rim = (share * 4.0).min(1.0);
    for (shell, material, mut v) in &mut shells {
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.base_color.set_alpha(shell.alpha * rim);
        }
        v.set_if_neq(shown);
    }
    for (_, material, mut v) in &mut stars {
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.base_color.set_alpha(share);
        }
        v.set_if_neq(shown);
    }
}

/// State for the test interface (`world.stats` → `view.globe.sky`).
pub fn state(world: &mut World) -> serde_json::Value {
    let Some(style) = world.get_resource::<WorldStyle>().cloned() else {
        return serde_json::Value::Null;
    };
    let distance = world.query::<&CityCamera>().single(world).ok().map(|c| c.distance_m);
    let fog = world.query::<&DistanceFog>().iter(world).next().map(|f| match f.falloff {
        FogFalloff::Linear { start, end } => (start, end),
        _ => (0.0, 0.0),
    });
    let rim = world.query::<(&RimShell, &Visibility)>().iter(world).filter(|(_, v)| **v != Visibility::Hidden).count();
    let stars = world.query_filtered::<&Visibility, With<Stars>>().iter(world).any(|v| *v != Visibility::Hidden);
    serde_json::json!({
        "space": distance.map(|d| space_share(&style.globe, d)),
        "haze_from_m": fog.map(|f| f.0),
        "horizon_m": fog.map(|f| f.1),
        "rim_shells": rim,
        "stars": stars,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sky() -> SkyStyle {
        WorldStyle::builtin().unwrap().globe.sky
    }

    #[test]
    fn the_ground_fades_only_on_its_last_stretch_before_the_horizon() {
        let (s, r) = (sky(), 350_141.0);
        // in the city the fade starts beyond the old mist (1.4 km)
        let (start, edge, h) = horizon(r, 500.0, 45f64.to_radians(), &s);
        assert!((h - 353.7).abs() < 1.0, "{h}");
        assert!((edge - 15_742.0).abs() < 20.0, "{edge}");
        assert!(start > 10_000.0 && start < edge);
        // close to the street the horizon is never nearer than its least distance
        let (start, edge, _) = horizon(r, 15.0, 20f64.to_radians(), &s);
        assert_eq!(edge, s.horizon_min_m);
        assert!(start > 1400.0, "{start}");
        // from the orbit only the planet's edge is in the fade: the ground
        // straight below (1,100 km away) is clear
        let (start, edge, h) = horizon(r, 1_100_000.0, 89f64.to_radians(), &s);
        assert!(start > h * 1.1 && start < edge, "{start} {h} {edge}");
    }

    #[test]
    fn space_comes_up_between_its_two_distances() {
        let g = WorldStyle::builtin().unwrap().globe;
        assert_eq!(space_share(&g, 2_000.0), 0.0);
        assert_eq!(space_share(&g, g.space_full_m), 1.0);
        let mid = space_share(&g, (g.space_from_m + g.space_full_m) / 2.0);
        assert!((mid - 0.5).abs() < 1e-3);
    }

    #[test]
    fn the_stars_are_spread_over_the_whole_sky_and_the_same_every_time() {
        let a = star_field(600, 0.002);
        assert_eq!(a, star_field(600, 0.002));
        assert!(a.iter().all(|(d, size, bright)| (d.length() - 1.0).abs() < 1e-4 && *size > 0.0 && *bright <= 1.0));
        // every eighth of the sphere has its share
        for corner in 0..8 {
            let sign = |bit: u32| if corner >> bit & 1 == 0 { 1.0 } else { -1.0 };
            let n = a.iter().filter(|(d, _, _)| d.x * sign(0) > 0.0 && d.y * sign(1) > 0.0 && d.z * sign(2) > 0.0).count();
            assert!((40..=115).contains(&n), "octant {corner}: {n}");
        }
        let mesh = star_mesh(600, 0.002, Color::WHITE);
        assert_eq!(mesh.count_vertices(), 2400);
    }
}
