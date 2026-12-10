//! Day and night in the city view: the sun follows the game clock across
//! the sky, dusk dims the sun, the ambient light, sky and fog towards the
//! night colours, and at night the lamp heads glow and throw pools of light
//! on the street. Display only; the game time comes from the session.

use super::style::{DaylightStyle, Palette, WorldStyle};
use super::GameLink;
use bevy::color::Mix;
use bevy::prelude::*;
use serde_json::{json, Value};

/// Marks the sun of the city view (not the minimap's light).
#[derive(Component)]
pub struct Sun;

/// Time of day as drawn. `hour_override` holds the view at an hour (test
/// interface); otherwise the hour follows the game clock.
#[derive(Resource, Default)]
pub struct Daylight {
    pub hour_override: Option<f32>,
    pub hour: f32,
    /// 0 by day, 1 at night.
    pub night: f32,
}

/// Materials whose look depends on the night.
#[derive(Resource)]
pub struct NightMaterials {
    pub glow: Handle<StandardMaterial>,
    pub pool: Handle<StandardMaterial>,
}

impl NightMaterials {
    pub fn new(materials: &mut Assets<StandardMaterial>) -> Self {
        // lamp heads: vertex colours, glowing through `emissive`
        let glow = materials.add(StandardMaterial { unlit: false, ..default() });
        // pools of light: added onto the ground, faded by vertex alpha
        let pool = materials.add(StandardMaterial {
            base_color: Color::NONE,
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        });
        Self { glow, pool }
    }
}

/// Sun elevation (degrees, negative below the horizon) at `hour`: a sine arc
/// from sunrise to sunset, mirrored below the horizon at night.
pub fn elevation_deg(s: &DaylightStyle, hour: f32) -> f32 {
    let day_len = (s.sunset_hour - s.sunrise_hour).max(1.0);
    let t = (hour - s.sunrise_hour).rem_euclid(24.0);
    if t <= day_len {
        s.max_elevation_deg * (std::f32::consts::PI * t / day_len).sin()
    } else {
        -s.max_elevation_deg * (std::f32::consts::PI * (t - day_len) / (24.0 - day_len)).sin()
    }
}

/// The light the sunlit ground throws back at walls in the shade: it comes
/// from where the sun shines to and rises a little, so the ground itself
/// gets none of it.
#[derive(Component)]
pub struct Fill;

/// Rotation of the fill light for the sun's azimuth: against the sun, rising by `rise_deg`.
pub fn fill_rotation(sun_azimuth_deg: f32, rise_deg: f32) -> Quat {
    Quat::from_euler(EulerRot::YXZ, (sun_azimuth_deg + 180.0).to_radians(), rise_deg.to_radians(), 0.0)
}

/// How dark it is at a sun elevation: 0 above `twilight_deg`, 1 below
/// minus `twilight_deg`, smooth in between.
pub fn night_at(s: &DaylightStyle, elevation: f32) -> f32 {
    let x = ((s.twilight_deg - elevation) / (2.0 * s.twilight_deg)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn update(
    link: Option<Res<GameLink>>,
    style: Res<WorldStyle>,
    palette: Res<Palette>,
    mut day: ResMut<Daylight>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut fill: Query<(&mut DirectionalLight, &mut Transform), (With<Fill>, Without<Sun>)>,
    mut fog: Query<&mut DistanceFog>,
    mut ambient: ResMut<GlobalAmbientLight>,
    mut clear: ResMut<ClearColor>,
    night_mats: Option<Res<NightMaterials>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Some(link) = link else {
        return;
    };
    let s = &style.daylight;
    let hour = day.hour_override.unwrap_or_else(|| link.hour());
    let e = elevation_deg(s, hour);
    let night = night_at(s, e);
    if (hour - day.hour).abs() < 1e-3 && (night - day.night).abs() < 1e-4 && !day.is_added() {
        return;
    }
    day.hour = hour;
    day.night = night;
    let mix = |a: &str, b: &str| palette.get(a).mix(&palette.get(b), night);
    for (mut light, mut transform) in &mut sun {
        // by day the sun, kept high enough for short shadows; at night the moon
        let elevation = e.max(s.min_elevation_deg).lerp(s.moon_elevation_deg, night);
        let azimuth = s.noon_azimuth_deg + (hour - 12.0) * 15.0;
        transform.rotation = Quat::from_euler(EulerRot::YXZ, azimuth.to_radians(), -elevation.to_radians(), 0.0);
        light.illuminance = style.sun_illuminance.lerp(s.moon_illuminance, night);
        light.color = mix(&style.sun_color, &s.moon_color);
    }
    for (mut light, mut transform) in &mut fill {
        let azimuth = s.noon_azimuth_deg + (hour - 12.0) * 15.0;
        transform.rotation = fill_rotation(azimuth, style.fill_rise_deg);
        light.illuminance = style.fill_illuminance * (1.0 - night);
    }
    ambient.brightness = style.ambient_brightness.lerp(s.night_ambient_brightness, night);
    ambient.color = mix(&style.sky_color, &s.night_sky_color);
    clear.0 = mix(&style.clear_color, &s.night_clear_color);
    for mut f in &mut fog {
        f.color = mix(&style.fog_color, &s.night_fog_color);
    }
    if let Some(m) = night_mats {
        if let Some(mut glow) = materials.get_mut(&m.glow) {
            glow.emissive = LinearRgba::from(palette.get(&s.lamp_color)) * (s.lamp_glow * night);
        }
        if let Some(mut pool) = materials.get_mut(&m.pool) {
            pool.base_color = palette.get(&s.lamp_color).with_alpha(s.pool_strength * night);
        }
    }
}

/// Shadow cascades for a camera `distance` (m) from its focus: the shadows
/// reach `shadow_reach` times as far (within `shadow_min_m` and
/// `shadow_distance_m`), the first cascade covers the focus. A fixed reach
/// of 900 m spread the maps so thin that shadows near the street came out
/// jagged (Keith's screenshot 09.12.2026).
pub fn cascades(style: &WorldStyle, distance: f32) -> bevy::light::CascadeShadowConfig {
    // far out the reach is not capped: the maps turn coarse, which the
    // clouds' shadows bear and nothing else needs there
    let cap = if distance >= style.clouds.shadows_from_m { f32::INFINITY } else { style.shadow_distance_m.max(style.shadow_min_m) };
    let reach = (distance * style.shadow_reach).clamp(style.shadow_min_m, cap);
    bevy::light::CascadeShadowConfigBuilder {
        num_cascades: 4,
        first_cascade_far_bound: (distance * 1.2).clamp(10.0, reach * 0.5),
        maximum_distance: reach,
        ..default()
    }
    .build()
}

/// Moves the shadow cascades with the camera distance (`cascades`); only
/// when the distance changed by more than a tenth.
pub fn fit_shadows(
    style: Res<WorldStyle>,
    cams: Query<&super::camera::CityCamera, Changed<super::camera::CityCamera>>,
    mut sun: Query<&mut bevy::light::CascadeShadowConfig, With<Sun>>,
    mut last: Local<f32>,
) {
    let Ok(cam) = cams.single() else {
        return;
    };
    let d = cam.distance_m;
    if *last > 0.0 && (d / *last - 1.0).abs() < 0.1 {
        return;
    }
    *last = d;
    for mut config in &mut sun {
        *config = cascades(&style, d);
    }
}

/// Holds the view at an hour (`Some`) or lets it follow the game clock.
pub fn set_hour(world: &mut World, hour: Option<f32>) -> Option<Value> {
    let mut day = world.get_resource_mut::<Daylight>()?;
    day.hour_override = hour.map(|h| h.rem_euclid(24.0));
    // apply at once, without waiting for the next frame
    let _ = world.run_system_cached(update);
    Some(state(world))
}

pub fn state(world: &World) -> Value {
    world.get_resource::<Daylight>().map_or(Value::Null, |d| {
        json!({"hour": d.hour, "night": d.night, "held": d.hour_override.is_some()})
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_rises_peaks_at_noon_of_the_day_and_sets() {
        let s = WorldStyle::builtin().unwrap().daylight;
        let mid = (s.sunrise_hour + s.sunset_hour) / 2.0;
        assert!(elevation_deg(&s, s.sunrise_hour).abs() < 1e-3);
        assert!((elevation_deg(&s, mid) - s.max_elevation_deg).abs() < 1e-3);
        assert!(elevation_deg(&s, s.sunset_hour).abs() < 1e-3);
        assert!(elevation_deg(&s, 2.0) < -10.0);
        assert_eq!(night_at(&s, 30.0), 0.0);
        assert_eq!(night_at(&s, -30.0), 1.0);
        let dusk = night_at(&s, 0.0);
        assert!(dusk > 0.4 && dusk < 0.6);
    }

    /// The fill light is what sunlit ground throws back: it shines against the
    /// sun and upwards, so walls in the shade get it and the ground gets none
    /// (the shadow on the pavement is calibrated without it).
    #[test]
    fn the_fill_light_shines_against_the_sun_and_never_on_the_ground() {
        let style = WorldStyle::builtin().unwrap();
        assert!(style.fill_rise_deg > 0.0);
        for azimuth in [0.0_f32, 75.0, 220.0, 310.0] {
            let sun = Quat::from_euler(
                EulerRot::YXZ,
                azimuth.to_radians(),
                -style.sun_elevation_deg.to_radians(),
                0.0,
            ) * Vec3::NEG_Z;
            let fill = fill_rotation(azimuth, style.fill_rise_deg) * Vec3::NEG_Z;
            assert!(sun.y < 0.0, "the sun shines down");
            assert!(fill.y > 0.0, "the fill light rises: {fill}");
            // level ground (normal up) faces away from it
            assert!(Vec3::Y.dot(-fill) < 0.0);
            // a wall turned away from the sun faces it
            let shaded_wall = Vec3::new(sun.x, 0.0, sun.z).normalize();
            assert!(shaded_wall.dot(-sun) < 0.0);
            assert!(shaded_wall.dot(-fill) > 0.9);
        }
    }
}
