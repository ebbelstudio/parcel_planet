//! Orbit camera (engine crate, no game knowledge).
//!
//! The camera looks down at a focus point on the ground from a distance,
//! turned by a yaw and tilted by a pitch. Mouse: left drag pans, right drag
//! turns and tilts, wheel zooms. Keys: WASD or arrows pan, Q/E turn, R/F
//! tilt, +/- zoom. Pan speed grows with distance, so it feels the same at
//! every zoom, from the street up to orbit.
//!
//! The game owns the surface: [`OrbitCamera::step`] takes a pan function,
//! so a flat map adds the step and a planet moves the focus along great
//! circles. Placing the camera over a curved surface is also the game's
//! ([`OrbitCamera::transform`] covers flat ground).

use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

/// Limits and speeds, from the game's data.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrbitSettings {
    /// Pitch at start.
    pub pitch_deg: f32,
    pub min_pitch_deg: f32,
    pub max_pitch_deg: f32,
    pub start_distance_m: f32,
    pub min_distance_m: f32,
    pub max_distance_m: f32,
    /// Distance factor per wheel line.
    pub zoom_factor: f32,
    /// Pan speed as a share of the distance per second.
    pub pan_speed: f32,
    pub rotate_speed_deg: f32,
    pub fov_deg: f32,
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct OrbitCamera {
    /// Point on the ground the camera looks at, scene x and z.
    pub focus: Vec2,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub distance_m: f32,
}

/// One frame of player input, read from Bevy's input resources.
#[derive(Clone, Debug, Default)]
pub struct OrbitInput {
    /// Pan direction from keys, screen axes (x right, y down).
    pub keys_pan: Vec2,
    /// Mouse movement while the left button is held.
    pub drag: Vec2,
    /// Mouse movement while the right button is held.
    pub turn_drag: Vec2,
    /// Turn from keys: +1 left (Q), -1 right (E).
    pub keys_turn: f32,
    /// Tilt from keys: +1 up (R), -1 down (F).
    pub keys_tilt: f32,
    /// Wheel lines, positive towards the ground.
    pub wheel_lines: f32,
    /// Zoom from keys: +1 in (=), -1 out (-).
    pub keys_zoom: f32,
}

impl OrbitInput {
    pub fn read(
        keys: &ButtonInput<KeyCode>,
        buttons: &ButtonInput<MouseButton>,
        motion: &AccumulatedMouseMotion,
        scroll: &AccumulatedMouseScroll,
    ) -> Self {
        let axis = |pairs: &[(KeyCode, f32)]| pairs.iter().filter(|(k, _)| keys.pressed(*k)).map(|(_, v)| v).sum::<f32>();
        let keys_pan = Vec2::new(
            axis(&[(KeyCode::KeyA, -1.0), (KeyCode::ArrowLeft, -1.0), (KeyCode::KeyD, 1.0), (KeyCode::ArrowRight, 1.0)]),
            axis(&[(KeyCode::KeyW, -1.0), (KeyCode::ArrowUp, -1.0), (KeyCode::KeyS, 1.0), (KeyCode::ArrowDown, 1.0)]),
        );
        Self {
            keys_pan,
            drag: if buttons.pressed(MouseButton::Left) { motion.delta } else { Vec2::ZERO },
            turn_drag: if buttons.pressed(MouseButton::Right) { motion.delta } else { Vec2::ZERO },
            keys_turn: axis(&[(KeyCode::KeyQ, 1.0), (KeyCode::KeyE, -1.0)]),
            keys_tilt: axis(&[(KeyCode::KeyR, 1.0), (KeyCode::KeyF, -1.0)]),
            wheel_lines: match scroll.unit {
                MouseScrollUnit::Line => scroll.delta.y,
                MouseScrollUnit::Pixel => scroll.delta.y / 40.0,
            },
            keys_zoom: axis(&[(KeyCode::Equal, 1.0), (KeyCode::Minus, -1.0)]),
        }
    }
}

impl OrbitCamera {
    /// At the origin, turned 30°, at the start pitch and distance.
    pub fn start(s: &OrbitSettings) -> Self {
        Self { focus: Vec2::ZERO, yaw_deg: 30.0, pitch_deg: s.pitch_deg, distance_m: s.start_distance_m }
    }

    /// The camera after one frame of input. `max_distance` may exceed the
    /// settings (orbit); `pan` moves the focus by a ground step in metres.
    pub fn step(
        &self,
        input: &OrbitInput,
        s: &OrbitSettings,
        dt: f32,
        max_distance: f32,
        pan: impl Fn(Vec2, Vec2) -> Vec2,
    ) -> Self {
        let mut next = self.clone();
        let yaw = next.yaw_deg.to_radians();
        let rotate = |v: Vec2| Vec2::new(v.x * yaw.cos() + v.y * yaw.sin(), -v.x * yaw.sin() + v.y * yaw.cos());
        let mut step = rotate(input.keys_pan.normalize_or_zero()) * s.pan_speed * next.distance_m * dt;
        // Drag the ground: about one screen height per camera distance.
        step -= rotate(input.drag) * next.distance_m * 0.0015;
        next.focus = pan(next.focus, step);

        let turn = s.rotate_speed_deg * dt;
        next.yaw_deg += input.keys_turn * turn - input.turn_drag.x * 0.25;
        next.pitch_deg += input.keys_tilt * turn * 0.5 + input.turn_drag.y * 0.15;

        if input.wheel_lines != 0.0 {
            next.distance_m /= s.zoom_factor.powf(input.wheel_lines);
        }
        if input.keys_zoom != 0.0 {
            next.distance_m /= s.zoom_factor.powf(input.keys_zoom * dt * 6.0);
        }
        next.pitch_deg = next.pitch_deg.clamp(s.min_pitch_deg, s.max_pitch_deg);
        next.distance_m = next.distance_m.clamp(s.min_distance_m, max_distance);
        next
    }

    /// Camera transform over flat ground at height `ground`.
    pub fn transform(&self, ground: f32) -> Transform {
        let target = Vec3::new(self.focus.x, ground, self.focus.y);
        let rot = Quat::from_euler(EulerRot::YXZ, self.yaw_deg.to_radians(), -self.pitch_deg.to_radians(), 0.0);
        let eye = target + rot * Vec3::new(0.0, 0.0, self.distance_m);
        Transform::from_translation(eye).looking_at(target, Vec3::Y)
    }

    /// State for a test interface.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> OrbitSettings {
        OrbitSettings {
            pitch_deg: 45.0,
            min_pitch_deg: 10.0,
            max_pitch_deg: 85.0,
            start_distance_m: 300.0,
            min_distance_m: 10.0,
            max_distance_m: 5_000.0,
            zoom_factor: 1.2,
            pan_speed: 1.0,
            rotate_speed_deg: 90.0,
            fov_deg: 40.0,
        }
    }

    #[test]
    fn camera_looks_down_at_the_focus() {
        let s = settings();
        let t = OrbitCamera::start(&s).transform(5.0);
        assert!(t.translation.y > 5.0);
        let ahead = t.forward().as_vec3();
        let to_focus = (Vec3::new(0.0, 5.0, 0.0) - t.translation).normalize();
        assert!(ahead.dot(to_focus) > 0.999);
    }

    #[test]
    fn no_input_changes_nothing() {
        let s = settings();
        let cam = OrbitCamera::start(&s);
        assert_eq!(cam.step(&OrbitInput::default(), &s, 0.016, s.max_distance_m, |f, d| f + d), cam);
    }

    #[test]
    fn pan_scales_with_distance_and_zoom_and_pitch_stay_in_limits() {
        let s = settings();
        let near = OrbitCamera { distance_m: 100.0, ..OrbitCamera::start(&s) };
        let far = OrbitCamera { distance_m: 1_000.0, ..near.clone() };
        let input = OrbitInput { keys_pan: Vec2::new(1.0, 0.0), ..default() };
        let flat = |f: Vec2, d: Vec2| f + d;
        let a = near.step(&input, &s, 1.0, s.max_distance_m, flat).focus.length();
        let b = far.step(&input, &s, 1.0, s.max_distance_m, flat).focus.length();
        assert!((b / a - 10.0).abs() < 1e-3, "{a} {b}");

        let wild = OrbitInput { wheel_lines: -100.0, turn_drag: Vec2::new(0.0, 10_000.0), ..default() };
        let out = near.step(&wild, &s, 0.016, 20_000.0, flat);
        assert_eq!(out.distance_m, 20_000.0);
        assert_eq!(out.pitch_deg, s.max_pitch_deg);
        let wild_in = OrbitInput { wheel_lines: 100.0, ..default() };
        assert_eq!(near.step(&wild_in, &s, 0.016, 20_000.0, flat).distance_m, s.min_distance_m);
    }
}
