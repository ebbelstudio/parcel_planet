//! Oblique city camera: looks down at a focus point on the ground, can pan,
//! zoom and turn. Mouse: left drag pans, right drag turns and tilts, wheel
//! zooms. Keys: WASD or arrows pan, Q/E turn, R/F tilt.

use super::frame::WorldFrame;
use super::style::WorldStyle;
use super::terrain::HeightGrid;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use serde_json::{Value, json};

/// The traveller the camera keeps in view (`world.follow`); any manual
/// camera move ends it.
#[derive(Component, Clone, Copy, Debug)]
pub struct Following(pub Entity);

#[derive(Component, Clone, Debug, PartialEq)]
pub struct CityCamera {
    /// Point on the ground the camera looks at, scene x and z.
    pub focus: Vec2,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub distance_m: f32,
}

/// Named camera positions of the test interface (`camera.set`).
#[cfg(test)]
pub const PRESETS: [&str; 4] = ["city_overview", "street", "city_low", "harbour"];

impl CityCamera {
    pub fn start(style: &WorldStyle) -> Self {
        Self {
            focus: Vec2::ZERO,
            yaw_deg: 30.0,
            pitch_deg: style.camera.pitch_deg,
            distance_m: style.camera.start_distance_m,
        }
    }

    pub fn preset(name: &str, style: &WorldStyle, city_extent_m: f32) -> Option<Self> {
        let c = &style.camera;
        Some(match name {
            "city_overview" => Self {
                focus: Vec2::ZERO,
                yaw_deg: 30.0,
                pitch_deg: 55.0,
                distance_m: (city_extent_m * 1.6).clamp(c.min_distance_m, c.max_distance_m),
            },
            "city_low" => Self {
                focus: Vec2::ZERO,
                yaw_deg: 30.0,
                pitch_deg: c.pitch_deg,
                distance_m: c.start_distance_m,
            },
            "street" => Self {
                // On the street east of the central plot.
                focus: Vec2::new(20.0, -10.0),
                yaw_deg: 20.0,
                pitch_deg: 32.0,
                distance_m: 70.0,
            },
            _ => return None,
        })
    }

    /// Looking out over the roadstead from the land behind the port.
    pub fn harbour(h: &super::sea::Harbour, frame: WorldFrame) -> Self {
        let (x, y) = h.offshore(215.0, 0.0);
        let p = frame.to_scene(x, y, 0.0);
        let (dx, dy) = h.seaward();
        Self {
            focus: Vec2::new(p.x, p.z),
            yaw_deg: (-dx as f32).atan2(dy as f32).to_degrees(),
            pitch_deg: 24.0,
            distance_m: 170.0,
        }
    }

    pub fn transform(&self, ground: f32) -> Transform {
        let target = Vec3::new(self.focus.x, ground, self.focus.y);
        let rot = Quat::from_euler(
            EulerRot::YXZ,
            self.yaw_deg.to_radians(),
            -self.pitch_deg.to_radians(),
            0.0,
        );
        let eye = target + rot * Vec3::new(0.0, 0.0, self.distance_m);
        Transform::from_translation(eye).looking_at(target, Vec3::Y)
    }

    pub fn to_json(&self) -> Value {
        json!({
            "focus_x": self.focus.x,
            "focus_z": self.focus.y,
            "yaw_deg": self.yaw_deg,
            "pitch_deg": self.pitch_deg,
            "distance_m": self.distance_m,
        })
    }
}

/// Mouse and keyboard control.
#[allow(clippy::too_many_arguments)]
pub fn control(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    style: Res<WorldStyle>,
    planet: Option<Res<super::globe_view::Planet>>,
    mut cams: Query<&mut CityCamera>,
) {
    let Ok(mut cam) = cams.single_mut() else {
        return;
    };
    let c = &style.camera;
    let dt = time.delta_secs();
    let mut next = cam.clone();

    // Pan speed grows with distance, so it feels the same at every zoom.
    let pan = c.pan_speed * next.distance_m;
    let mut dir = Vec2::ZERO;
    for (key, d) in [
        (KeyCode::KeyW, Vec2::new(0.0, -1.0)),
        (KeyCode::ArrowUp, Vec2::new(0.0, -1.0)),
        (KeyCode::KeyS, Vec2::new(0.0, 1.0)),
        (KeyCode::ArrowDown, Vec2::new(0.0, 1.0)),
        (KeyCode::KeyA, Vec2::new(-1.0, 0.0)),
        (KeyCode::ArrowLeft, Vec2::new(-1.0, 0.0)),
        (KeyCode::KeyD, Vec2::new(1.0, 0.0)),
        (KeyCode::ArrowRight, Vec2::new(1.0, 0.0)),
    ] {
        if keys.pressed(key) {
            dir += d;
        }
    }
    let yaw = next.yaw_deg.to_radians();
    let rotate = |v: Vec2| Vec2::new(v.x * yaw.cos() + v.y * yaw.sin(), -v.x * yaw.sin() + v.y * yaw.cos());
    // on the planet the focus moves along great circles, under the pole lock
    let mut step = rotate(dir.normalize_or_zero()) * pan * dt;
    if buttons.pressed(MouseButton::Left) && motion.delta != Vec2::ZERO {
        // Drag the ground: about one screen height per camera distance.
        step -= rotate(motion.delta) * next.distance_m * 0.0015;
    }
    next.focus = match &planet {
        Some(p) => p.pan(next.focus, step),
        None => next.focus + step,
    };

    let turn = c.rotate_speed_deg * dt;
    if keys.pressed(KeyCode::KeyQ) {
        next.yaw_deg += turn;
    }
    if keys.pressed(KeyCode::KeyE) {
        next.yaw_deg -= turn;
    }
    if keys.pressed(KeyCode::KeyR) {
        next.pitch_deg += turn * 0.5;
    }
    if keys.pressed(KeyCode::KeyF) {
        next.pitch_deg -= turn * 0.5;
    }
    if buttons.pressed(MouseButton::Right) {
        next.yaw_deg -= motion.delta.x * 0.25;
        next.pitch_deg += motion.delta.y * 0.15;
    }

    let lines = match scroll.unit {
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
    };
    if lines != 0.0 {
        next.distance_m /= c.zoom_factor.powf(lines);
    }
    for (key, sign) in [(KeyCode::Equal, 1.0), (KeyCode::Minus, -1.0)] {
        if keys.pressed(key) {
            next.distance_m /= c.zoom_factor.powf(sign * dt * 6.0);
        }
    }

    next.pitch_deg = next.pitch_deg.clamp(c.min_pitch_deg, c.max_pitch_deg);
    next.distance_m = next.distance_m.clamp(c.min_distance_m, max_distance(&style, planet.is_some()));
    if next != *cam {
        *cam = next;
    }
}

/// Farthest camera distance: the orbit when the planet is shown.
pub fn max_distance(style: &WorldStyle, planet: bool) -> f32 {
    if planet { style.globe.max_distance_m.max(style.camera.max_distance_m) } else { style.camera.max_distance_m }
}

/// Places the camera: over the planet when it is shown, else with the
/// focus kept inside the loaded terrain.
#[allow(clippy::type_complexity)]
pub fn place(
    grid: Option<Res<HeightGrid>>,
    frame: Option<Res<WorldFrame>>,
    style: Res<WorldStyle>,
    globe: (Option<Res<super::globe_view::Planet>>, Option<Res<super::globe_view::PlanetGround>>, Option<Res<super::globe_view::CityGround>>),
    mut cams: Query<(&mut CityCamera, &mut Transform), Changed<CityCamera>>,
) {
    let (Some(grid), Some(frame)) = (grid, frame) else {
        return;
    };
    if let (Some(planet), Some(ground), Some(city)) = globe {
        for (cam, mut transform) in &mut cams {
            let (fx, fy) = frame.to_face(Vec3::new(cam.focus.x, 0.0, cam.focus.y));
            let h = grid.height_at(fx, fy).max(0.0);
            *transform = super::globe_view::camera_transform(&planet, &ground, &city, &cam, h, &style.globe);
        }
        return;
    }
    for (mut cam, mut transform) in &mut cams {
        let half_x = (grid.cells_x() as i64 * grid.step) as f32 / 2.0;
        let half_y = (grid.cells_y() as i64 * grid.step) as f32 / 2.0;
        let (gx, gy) = frame.to_face(Vec3::new(cam.focus.x, 0.0, cam.focus.y));
        let centre = (
            grid.x0 as f64 + f64::from(half_x),
            grid.y0 as f64 + f64::from(half_y),
        );
        let clamped = (
            gx.clamp(centre.0 - f64::from(half_x), centre.0 + f64::from(half_x)),
            gy.clamp(centre.1 - f64::from(half_y), centre.1 + f64::from(half_y)),
        );
        if clamped != (gx, gy) {
            let p = frame.to_scene(clamped.0, clamped.1, 0.0);
            cam.bypass_change_detection().focus = Vec2::new(p.x, p.z);
        }
        let (fx, fy) = frame.to_face(Vec3::new(cam.focus.x, 0.0, cam.focus.y));
        *transform = cam.transform(grid.height_at(fx, fy).max(0.0));
    }
}

/// Follows the traveller of `mode` (walk, bus, car) nearest to the camera
/// focus, from close by (test interface).
pub fn follow(world: &mut World, mode: &str) -> Option<Value> {
    let mode = match mode {
        "walk" => protocol::TravelMode::Walk,
        "bus" => protocol::TravelMode::Bus,
        "car" => protocol::TravelMode::Car,
        _ => return None,
    };
    let mut cams = world.query::<(Entity, &CityCamera)>();
    let (cam_entity, cam) = cams.single(world).ok()?;
    let focus = cam.focus;
    let mut q = world.query::<(Entity, &super::agents::Traveller, &GlobalTransform)>();
    let (target, citizen, pos) = q
        .iter(world)
        .filter(|(_, t, _)| t.mode == mode)
        .map(|(e, t, g)| (e, t.citizen, g.translation()))
        .min_by(|a, b| {
            let d = |p: Vec3| Vec2::new(p.x, p.z).distance(focus);
            d(a.2).total_cmp(&d(b.2))
        })?;
    let mut cam = world.get_mut::<CityCamera>(cam_entity)?;
    cam.focus = Vec2::new(pos.x, pos.z);
    cam.distance_m = cam.distance_m.min(60.0);
    cam.pitch_deg = 35.0;
    let json = cam.to_json();
    world.entity_mut(cam_entity).insert(Following(target));
    Some(json!({"citizen": citizen, "camera": json}))
}

/// Keeps the followed traveller in the middle; stops when it is gone or
/// the player moves the camera.
pub fn keep_following(
    mut commands: Commands,
    mut cams: Query<(Entity, &mut CityCamera, &Following)>,
    targets: Query<&Transform, Without<CityCamera>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
) {
    let Ok((entity, mut cam, following)) = cams.single_mut() else {
        return;
    };
    let manual = keys.get_pressed().next().is_some() || buttons.get_pressed().next().is_some();
    match targets.get(following.0) {
        Ok(t) if !manual => {
            let p = t.translation;
            cam.focus = Vec2::new(p.x, p.z);
        }
        _ => {
            commands.entity(entity).remove::<Following>();
        }
    }
}

/// Moves the camera to a preset (test interface). `None` when there is no
/// world view or the preset is not a city preset.
/// Changes to a camera preset: any of focus, yaw, pitch and distance.
#[derive(Clone, Copy, Default, Debug)]
pub struct Adjust {
    pub focus_x: Option<f32>,
    pub focus_z: Option<f32>,
    pub yaw_deg: Option<f32>,
    pub pitch_deg: Option<f32>,
    pub distance_m: Option<f32>,
}

pub fn set_preset(world: &mut World, name: &str, adjust: Adjust) -> Option<Value> {
    let style = world.get_resource::<WorldStyle>()?.clone();
    let view = world.get_resource::<super::CityView>()?;
    let preset = if name == "harbour" {
        let frame = *world.get_resource::<WorldFrame>()?;
        CityCamera::harbour(&view.harbour?, frame)
    } else {
        CityCamera::preset(name, &style, view.extent_m)?
    };
    let c = &style.camera;
    let preset = CityCamera {
        focus: Vec2::new(adjust.focus_x.unwrap_or(preset.focus.x), adjust.focus_z.unwrap_or(preset.focus.y)),
        yaw_deg: adjust.yaw_deg.unwrap_or(preset.yaw_deg),
        pitch_deg: adjust.pitch_deg.map_or(preset.pitch_deg, |p| p.clamp(5.0, 89.0)),
        distance_m: adjust
            .distance_m
            .map_or(preset.distance_m, |d| d.clamp(c.min_distance_m, max_distance(&style, world.contains_resource::<super::globe_view::Planet>()))),
    };
    let mut q = world.query::<(Entity, &mut CityCamera)>();
    let (entity, mut cam) = q.single_mut(world).ok()?;
    *cam = preset;
    let out = cam.to_json();
    // a set camera stops following whoever it followed
    world.entity_mut(entity).remove::<Following>();
    Some(out)
}


/// Keeps the depth of field focused on the camera's focus point, for the
/// city camera and the photo camera that rides along with it.
pub fn focus_blur(
    style: Res<WorldStyle>,
    cams: Query<&CityCamera, Changed<CityCamera>>,
    mut lenses: Query<&mut bevy::post_process::dof::DepthOfField>,
) {
    let Ok(cam) = cams.single() else {
        return;
    };
    for mut dof in &mut lenses {
        aim(&mut dof, &style, cam.distance_m);
    }
}

/// Focus at `distance` with the aperture for that distance.
pub fn aim(dof: &mut bevy::post_process::dof::DepthOfField, style: &WorldStyle, distance: f32) {
    dof.focal_distance = distance;
    dof.aperture_f_stops = style.depth_of_field.aperture_f_stops
        * (style.camera.start_distance_m / distance.max(1.0)).max(1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_looks_down_at_the_focus() {
        let style = WorldStyle::builtin().unwrap();
        let cam = CityCamera::start(&style);
        let t = cam.transform(5.0);
        let focus = Vec3::new(cam.focus.x, 5.0, cam.focus.y);
        assert!((t.translation.distance(focus) - cam.distance_m).abs() < 0.01);
        assert!(t.translation.y > focus.y);
        let forward = t.forward();
        assert!((forward.dot((focus - t.translation).normalize()) - 1.0).abs() < 1e-4);
        for name in PRESETS.iter().filter(|n| **n != "harbour") {
            assert!(CityCamera::preset(name, &style, 800.0).is_some(), "{name}");
        }
        // The harbour preset looks seaward from the land behind the port.
        let h = crate::world::sea::Harbour { port: 0, shore: (0.0, -1000.0), sea_dir_deg: 180.0 };
        let frame = WorldFrame { face: 0, cx: 0, cy: 0 };
        let cam = CityCamera::harbour(&h, frame);
        let t = cam.transform(0.0);
        // sea to the south (scene +Z): the camera stands north of the focus
        assert!(t.translation.z < cam.focus.y, "{t:?}");
        assert!(CityCamera::preset("globe", &style, 800.0).is_none());
    }
}
