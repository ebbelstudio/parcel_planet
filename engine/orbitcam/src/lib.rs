//! Orbit camera (engine crate, no game knowledge).
//!
//! The camera looks down at a focus point on the ground from a distance,
//! turned by a yaw and tilted by a pitch. Mouse: left drag grabs the
//! ground, right drag turns and tilts, the wheel zooms towards the pointer.
//! Keys: WASD or arrows pan (Shift faster), Q/E turn, R/F tilt, +/- zoom,
//! N north up. Pan speed grows with distance, so it feels the same at
//! every zoom, from the street up to orbit, up to a top speed.
//!
//! The pitch follows the distance along a curve ([`PitchKnot`]): oblique
//! near the ground, straight down from far out. The player's tilt is an
//! offset to that curve and stays while zooming. Key and wheel input
//! glides: [`OrbitGlide`] eases it in and out.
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
    /// Top pan speed in metres per second (on a planet: a turn rate times
    /// the radius), so the orbit does not spin under the keys.
    #[serde(default = "no_limit")]
    pub max_pan_speed_m: f32,
    /// Pan speed factor while the fast key (Shift) is held.
    #[serde(default = "one")]
    pub fast_factor: f32,
    /// Farthest ground step of one zoom towards the pointer, metres.
    #[serde(default = "no_limit")]
    pub zoom_reach_m: f32,
    /// Key and wheel input eases in over `glide_start_s` and out over
    /// `glide_stop_s` seconds (0: at once).
    #[serde(default)]
    pub glide_start_s: f32,
    #[serde(default)]
    pub glide_stop_s: f32,
    /// Pitch by distance, nearest first; empty: `pitch_deg` everywhere.
    #[serde(default)]
    pub pitch_curve: Vec<PitchKnot>,
}

fn no_limit() -> f32 {
    f32::INFINITY
}

fn one() -> f32 {
    1.0
}

/// One point of the pitch curve: at `distance_m` the camera looks down by
/// `pitch_deg` on its own and the player may tilt it down to
/// `min_pitch_deg`. Between two knots both change smoothly with the
/// logarithm of the distance; before the first and after the last they
/// stay.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PitchKnot {
    pub distance_m: f32,
    pub pitch_deg: f32,
    pub min_pitch_deg: f32,
}

impl OrbitSettings {
    /// Pitch the camera takes on its own at `distance` and the flattest
    /// pitch allowed there.
    pub fn pitch_curve_at(&self, distance: f32) -> (f32, f32) {
        let Some(first) = self.pitch_curve.first() else {
            return (self.pitch_deg, self.min_pitch_deg);
        };
        let mut a = first;
        for b in &self.pitch_curve[1..] {
            if distance <= b.distance_m {
                let (la, lb) = (a.distance_m.max(1.0).ln(), b.distance_m.max(1.0).ln());
                let x = if lb > la { ((distance.max(1.0).ln() - la) / (lb - la)).clamp(0.0, 1.0) } else { 1.0 };
                let x = x * x * (3.0 - 2.0 * x);
                return (a.pitch_deg + (b.pitch_deg - a.pitch_deg) * x, a.min_pitch_deg + (b.min_pitch_deg - a.min_pitch_deg) * x);
            }
            a = b;
        }
        (a.pitch_deg, a.min_pitch_deg)
    }
}

#[derive(Component, Clone, Debug, PartialEq)]
pub struct OrbitCamera {
    /// Point on the ground the camera looks at, scene x and z.
    pub focus: Vec2,
    pub yaw_deg: f32,
    /// Pitch near the ground. Farther out the view pitch follows the pitch
    /// curve, shifted by what this differs from the start pitch
    /// ([`OrbitCamera::view_pitch`]).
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
    /// Fast pan (Shift).
    pub fast: bool,
    /// North up and the pitch back on its curve (N).
    pub north_up: bool,
    /// Pointer in the view, x right and y down from -1 to 1; the wheel
    /// zooms towards it.
    pub pointer: Option<Vec2>,
    /// Size of the view in pixels, for dragging the ground under the
    /// pointer; zero when unknown.
    pub view_px: Vec2,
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
            fast: keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]),
            north_up: keys.just_pressed(KeyCode::KeyN),
            pointer: None,
            view_px: Vec2::ZERO,
        }
    }

    /// With the pointer at `at` (pixels from the top left) in a view of
    /// `size` pixels.
    pub fn in_view(mut self, at: Option<Vec2>, size: Vec2) -> Self {
        self.view_px = size;
        self.pointer = at.filter(|_| size.x > 0.0 && size.y > 0.0).map(|p| p / size * 2.0 - Vec2::ONE);
        self
    }
}

/// Eases key and wheel input in and out, so the camera glides: keys build
/// up and fade, wheel lines are paid out over a few frames. Mouse drags
/// pass through, the ground stays under the pointer.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct OrbitGlide {
    pan: Vec2,
    turn: f32,
    tilt: f32,
    zoom: f32,
    wheel_left: f32,
}

impl OrbitGlide {
    /// The input of this frame, eased.
    pub fn ease(&mut self, input: &OrbitInput, s: &OrbitSettings, dt: f32) -> OrbitInput {
        let towards = |now: f32, want: f32| {
            let tau = if want.abs() > now.abs() || want * now < 0.0 { s.glide_start_s } else { s.glide_stop_s };
            let next = if tau > 0.0 { want + (now - want) * (-dt / tau).exp() } else { want };
            // rest at the end, so a still camera stays unchanged
            if (next - want).abs() < 1e-3 { want } else { next }
        };
        let want = input.keys_pan.normalize_or_zero();
        self.pan = Vec2::new(towards(self.pan.x, want.x), towards(self.pan.y, want.y));
        self.turn = towards(self.turn, input.keys_turn);
        self.tilt = towards(self.tilt, input.keys_tilt);
        self.zoom = towards(self.zoom, input.keys_zoom);
        self.wheel_left += input.wheel_lines;
        let pay = if s.glide_stop_s > 0.0 && self.wheel_left.abs() > 0.02 {
            self.wheel_left * (1.0 - (-dt / s.glide_stop_s).exp())
        } else {
            self.wheel_left
        };
        self.wheel_left -= pay;
        OrbitInput { keys_pan: self.pan, keys_turn: self.turn, keys_tilt: self.tilt, keys_zoom: self.zoom, wheel_lines: pay, ..input.clone() }
    }

    /// Whether the camera has come to rest.
    pub fn at_rest(&self) -> bool {
        *self == Self::default()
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
        let speed = (s.pan_speed * next.distance_m * if input.fast { s.fast_factor } else { 1.0 }).min(s.max_pan_speed_m);
        let mut step = rotate(input.keys_pan.clamp_length_max(1.0)) * speed * dt;
        if input.drag != Vec2::ZERO {
            // the grabbed ground follows the pointer
            let pitch = self.view_pitch(s).to_radians();
            let per_px = if input.view_px.y > 0.0 { 2.0 * (s.fov_deg.to_radians() / 2.0).tan() / input.view_px.y } else { 0.0015 };
            let drag = Vec2::new(input.drag.x, input.drag.y / pitch.sin().max(0.2));
            step -= rotate(drag) * next.distance_m * per_px;
        }
        if step != Vec2::ZERO {
            next.focus = pan(next.focus, step);
        }

        let turn = s.rotate_speed_deg * dt;
        next.yaw_deg += input.keys_turn * turn - input.turn_drag.x * 0.25;
        let tilt = input.keys_tilt * turn * 0.5 + input.turn_drag.y * 0.15;
        if tilt != 0.0 {
            // tilt from what is seen, so no input is lost beyond a limit
            next.pitch_deg = next.pitch_for_view(self.view_pitch(s) + tilt, s);
        }
        if input.north_up {
            next.yaw_deg = 0.0;
            next.pitch_deg = s.pitch_deg;
        }

        if input.wheel_lines != 0.0 {
            next.distance_m /= s.zoom_factor.powf(input.wheel_lines);
        }
        if input.keys_zoom != 0.0 {
            next.distance_m /= s.zoom_factor.powf(input.keys_zoom * dt * 6.0);
        }
        next.distance_m = next.distance_m.clamp(s.min_distance_m, max_distance);
        if input.wheel_lines != 0.0
            && next.distance_m != self.distance_m
            && let Some(off) = input.pointer.and_then(|p| self.ground_under(p, input.view_px, s))
        {
            // the ground under the pointer stays under the pointer
            let shift = rotate(off) * (1.0 - next.distance_m / self.distance_m);
            next.focus = pan(next.focus, shift.clamp_length_max(s.zoom_reach_m));
        }
        next
    }

    /// The pitch the camera looks down with: the pitch curve at its
    /// distance, shifted by the player's tilt, within the limits there.
    pub fn view_pitch(&self, s: &OrbitSettings) -> f32 {
        let (curve, min) = s.pitch_curve_at(self.distance_m);
        (curve + self.pitch_deg - s.pitch_deg).clamp(min.min(s.max_pitch_deg), s.max_pitch_deg)
    }

    /// The stored pitch that shows as view pitch `view` (kept within the
    /// limits) at this distance.
    pub fn pitch_for_view(&self, view: f32, s: &OrbitSettings) -> f32 {
        let (curve, min) = s.pitch_curve_at(self.distance_m);
        view.clamp(min.min(s.max_pitch_deg), s.max_pitch_deg) - curve + s.pitch_deg
    }

    /// Where the ground under view point `p` (x right, y down, -1 to 1)
    /// lies from the focus, in screen axes on the ground (x right, y
    /// towards the viewer), metres. `None` above the horizon. Flat ground.
    pub fn ground_under(&self, p: Vec2, view_px: Vec2, s: &OrbitSettings) -> Option<Vec2> {
        let pitch = self.view_pitch(s).to_radians();
        let half = (s.fov_deg.to_radians() / 2.0).tan();
        let aspect = if view_px.y > 0.0 { view_px.x / view_px.y } else { 1.0 };
        let (rx, ry) = (p.x * half * aspect, -p.y * half);
        let down = pitch.sin() - ry * pitch.cos();
        if down < 0.05 {
            return None;
        }
        let t = self.distance_m * pitch.sin() / down;
        let forward = t * ry * pitch.sin() - (self.distance_m - t) * pitch.cos();
        Some(Vec2::new(t * rx, -forward))
    }

    /// Camera transform over flat ground at height `ground`.
    pub fn transform(&self, ground: f32, s: &OrbitSettings) -> Transform {
        let target = Vec3::new(self.focus.x, ground, self.focus.y);
        let rot = Quat::from_euler(EulerRot::YXZ, self.yaw_deg.to_radians(), -self.view_pitch(s).to_radians(), 0.0);
        let eye = target + rot * Vec3::new(0.0, 0.0, self.distance_m);
        Transform::from_translation(eye).with_rotation(rot)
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
            max_pitch_deg: 89.0,
            start_distance_m: 300.0,
            min_distance_m: 10.0,
            max_distance_m: 5_000.0,
            zoom_factor: 1.2,
            pan_speed: 1.0,
            rotate_speed_deg: 90.0,
            fov_deg: 40.0,
            max_pan_speed_m: f32::INFINITY,
            fast_factor: 3.0,
            zoom_reach_m: f32::INFINITY,
            glide_start_s: 0.0,
            glide_stop_s: 0.0,
            pitch_curve: Vec::new(),
        }
    }

    fn flat(f: Vec2, d: Vec2) -> Vec2 {
        f + d
    }

    /// Ground point (scene x, z) under view point `p`.
    fn ground(cam: &OrbitCamera, p: Vec2, view: Vec2, s: &OrbitSettings) -> Vec2 {
        let off = cam.ground_under(p, view, s).unwrap();
        let yaw = cam.yaw_deg.to_radians();
        cam.focus + Vec2::new(off.x * yaw.cos() + off.y * yaw.sin(), -off.x * yaw.sin() + off.y * yaw.cos())
    }

    #[test]
    fn camera_looks_down_at_the_focus() {
        let s = settings();
        let t = OrbitCamera::start(&s).transform(5.0, &s);
        assert!(t.translation.y > 5.0);
        let ahead = t.forward().as_vec3();
        let to_focus = (Vec3::new(0.0, 5.0, 0.0) - t.translation).normalize();
        assert!(ahead.dot(to_focus) > 0.999);
    }

    #[test]
    fn no_input_changes_nothing() {
        let s = settings();
        let cam = OrbitCamera::start(&s);
        assert_eq!(cam.step(&OrbitInput::default(), &s, 0.016, s.max_distance_m, flat), cam);
    }

    #[test]
    fn pan_scales_with_distance_and_zoom_and_pitch_stay_in_limits() {
        let s = settings();
        let near = OrbitCamera { distance_m: 100.0, ..OrbitCamera::start(&s) };
        let far = OrbitCamera { distance_m: 1_000.0, ..near.clone() };
        let input = OrbitInput { keys_pan: Vec2::new(1.0, 0.0), ..default() };
        let a = near.step(&input, &s, 1.0, s.max_distance_m, flat).focus.length();
        let b = far.step(&input, &s, 1.0, s.max_distance_m, flat).focus.length();
        assert!((b / a - 10.0).abs() < 1e-3, "{a} {b}");

        let wild = OrbitInput { wheel_lines: -100.0, turn_drag: Vec2::new(0.0, 10_000.0), ..default() };
        let out = near.step(&wild, &s, 0.016, 20_000.0, flat);
        assert_eq!(out.distance_m, 20_000.0);
        assert_eq!(out.view_pitch(&s), s.max_pitch_deg);
        let wild_in = OrbitInput { wheel_lines: 100.0, ..default() };
        assert_eq!(near.step(&wild_in, &s, 0.016, 20_000.0, flat).distance_m, s.min_distance_m);
    }

    #[test]
    fn pan_has_a_top_speed_and_a_fast_key() {
        let s = OrbitSettings { max_pan_speed_m: 2_000.0, ..settings() };
        let cam = OrbitCamera { distance_m: 500.0, ..OrbitCamera::start(&s) };
        let go = OrbitInput { keys_pan: Vec2::new(0.0, -1.0), ..default() };
        let fast = OrbitInput { fast: true, ..go.clone() };
        let step = |c: &OrbitCamera, i: &OrbitInput| c.step(i, &s, 1.0, 1.0e6, flat).focus.length();
        assert!((step(&cam, &go) - 500.0).abs() < 0.01);
        assert!((step(&cam, &fast) - 1_500.0).abs() < 0.01);
        let orbit = OrbitCamera { distance_m: 900_000.0, ..cam };
        assert!((step(&orbit, &go) - 2_000.0).abs() < 0.01);
        assert!((step(&orbit, &fast) - 2_000.0).abs() < 0.01);
    }

    #[test]
    fn the_pitch_follows_its_curve_and_keeps_the_players_tilt() {
        let knot = |distance_m, pitch_deg, min_pitch_deg| PitchKnot { distance_m, pitch_deg, min_pitch_deg };
        let s = OrbitSettings { pitch_curve: vec![knot(2_500.0, 45.0, 20.0), knot(40_000.0, 75.0, 20.0), knot(400_000.0, 89.0, 60.0)], ..settings() };
        let at = |distance_m: f32, pitch_deg: f32| OrbitCamera { distance_m, pitch_deg, ..OrbitCamera::start(&s) }.view_pitch(&s);
        assert_eq!(at(100.0, 45.0), 45.0);
        assert_eq!(at(2_500.0, 45.0), 45.0);
        assert!((at(40_000.0, 45.0) - 75.0).abs() < 1e-3);
        assert_eq!(at(1.0e6, 45.0), 89.0);
        let mid = at(10_000.0, 45.0);
        assert!(mid > 45.0 && mid < 75.0, "{mid}");
        // tilted 15 degrees flatter near the ground: still flatter far out,
        // but never under the limit there
        assert_eq!(at(100.0, 30.0), 30.0);
        assert!((at(40_000.0, 30.0) - 60.0).abs() < 1e-3);
        assert!((at(400_000.0, 30.0) - 74.0).abs() < 1e-3);
        assert_eq!(at(400_000.0, 0.0), 60.0);
        // tilting works from what is seen: one step up from the limit moves
        let low = OrbitCamera { distance_m: 400_000.0, pitch_deg: 0.0, ..OrbitCamera::start(&s) };
        let up = low.step(&OrbitInput { keys_tilt: 1.0, ..default() }, &s, 0.1, 1.0e6, flat);
        assert!((up.view_pitch(&s) - 64.5).abs() < 1e-3, "{}", up.view_pitch(&s));
        // N: north up and back on the curve
        let turned = OrbitCamera { yaw_deg: 70.0, ..low };
        let reset = turned.step(&OrbitInput { north_up: true, ..default() }, &s, 0.1, 1.0e6, flat);
        assert_eq!((reset.yaw_deg, reset.view_pitch(&s)), (0.0, 89.0));
    }

    #[test]
    fn the_wheel_zooms_towards_the_pointer() {
        let s = settings();
        let view = Vec2::new(1600.0, 900.0);
        for (pointer, yaw, pitch) in [(Vec2::new(0.6, 0.4), 30.0, 45.0), (Vec2::new(-0.8, -0.5), 200.0, 60.0), (Vec2::ZERO, 0.0, 45.0)] {
            let cam = OrbitCamera { focus: Vec2::new(40.0, -70.0), yaw_deg: yaw, pitch_deg: pitch, distance_m: 800.0 };
            let before = ground(&cam, pointer, view, &s);
            let input = OrbitInput { wheel_lines: 3.0, pointer: Some(pointer), view_px: view, ..default() };
            let next = cam.step(&input, &s, 0.016, s.max_distance_m, flat);
            assert!(next.distance_m < cam.distance_m);
            let after = ground(&next, pointer, view, &s);
            assert!(before.distance(after) < 0.01, "{pointer}: {before} -> {after}");
        }
        // above the horizon there is no ground to zoom to
        let low = OrbitCamera { pitch_deg: 12.0, ..OrbitCamera::start(&s) };
        assert!(low.ground_under(Vec2::new(0.0, -1.0), view, &s).is_none());
    }

    #[test]
    fn dragging_keeps_the_grabbed_ground_under_the_pointer() {
        let s = settings();
        let view = Vec2::new(1600.0, 900.0);
        let cam = OrbitCamera { focus: Vec2::new(10.0, 20.0), yaw_deg: 40.0, pitch_deg: 50.0, distance_m: 400.0 };
        // grabbed at the middle, dragged 60 px right and 40 px down
        let drag = Vec2::new(60.0, 40.0);
        let next = cam.step(&OrbitInput { drag, view_px: view, ..default() }, &s, 0.016, s.max_distance_m, flat);
        let now_at = drag / view * 2.0;
        let grabbed = ground(&cam, Vec2::ZERO, view, &s);
        // within a few pixels: the step is exact at the middle of the view
        assert!(ground(&next, now_at, view, &s).distance(grabbed) < 400.0 * 0.01, "{:?}", ground(&next, now_at, view, &s) - grabbed);
    }

    #[test]
    fn keys_and_wheel_glide_in_and_out() {
        let s = OrbitSettings { glide_start_s: 0.12, glide_stop_s: 0.25, ..settings() };
        let mut glide = OrbitGlide::default();
        let held = OrbitInput { keys_pan: Vec2::new(1.0, 0.0), ..default() };
        let first = glide.ease(&held, &s, 1.0 / 60.0).keys_pan.x;
        assert!(first > 0.05 && first < 0.3, "{first}");
        for _ in 0..60 {
            glide.ease(&held, &s, 1.0 / 60.0);
        }
        assert_eq!(glide.ease(&held, &s, 1.0 / 60.0).keys_pan.x, 1.0);
        // released: fades, then rests
        let coast = glide.ease(&OrbitInput::default(), &s, 1.0 / 60.0).keys_pan.x;
        assert!(coast > 0.8 && coast < 1.0, "{coast}");
        let mut frames = 0;
        while !glide.at_rest() {
            glide.ease(&OrbitInput::default(), &s, 1.0 / 60.0);
            frames += 1;
            assert!(frames < 200);
        }
        assert!(frames > 30, "{frames}");
        // a wheel turn is paid out in full over several frames
        let mut paid = glide.ease(&OrbitInput { wheel_lines: 2.0, ..default() }, &s, 1.0 / 60.0).wheel_lines;
        assert!(paid > 0.0 && paid < 1.0, "{paid}");
        for _ in 0..300 {
            paid += glide.ease(&OrbitInput::default(), &s, 1.0 / 60.0).wheel_lines;
        }
        assert!((paid - 2.0).abs() < 1e-4 && glide.at_rest(), "{paid}");
        // without glide times the input passes unchanged
        let plain = settings();
        let mut g = OrbitGlide::default();
        assert_eq!(g.ease(&held, &plain, 0.016).keys_pan, held.keys_pan);
        assert_eq!(g.ease(&OrbitInput { wheel_lines: 2.0, ..default() }, &plain, 0.016).wheel_lines, 2.0);
    }
}
