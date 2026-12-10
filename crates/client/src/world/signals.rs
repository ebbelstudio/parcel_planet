//! Traffic lights that switch with the game: the view draws the lights
//! (`streets`), the game plans their phases (`junction.signals`). Each drawn
//! light is matched to the game's junction and arm it stands on; the lamp of
//! the current phase glows (red, amber at the end of the green, green).
//! A drawn light the game has no signal for stays dark. Display only.

use super::streets::SignalHead;
use super::style::{Palette, SignalStyle};
use super::GameLink;
use bevy::prelude::*;
use serde_json::{json, Value};

/// The phase plan of one arm of a signalled junction, game milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub cycle_ms: u64,
    pub offset_ms: u64,
    pub green_from_ms: u64,
    pub green_ms: u64,
    /// After the green the junction clears (`car_clear_ms`): amber, then all red.
    pub clear_ms: u64,
}

impl Plan {
    /// Lamp lit at `ms`: 0 red, 1 amber, 2 green. The game's green shows
    /// green; the first `amber_share` of its clearing phase amber, the rest
    /// of it red (all red while the junction empties).
    pub fn lamp(&self, ms: u64, amber_share: f32) -> usize {
        let phase = (ms + self.offset_ms) % self.cycle_ms.max(1);
        if phase < self.green_from_ms {
            return 0;
        }
        let into = phase - self.green_from_ms;
        let amber = (self.clear_ms as f32 * amber_share) as u64;
        if into < self.green_ms {
            2
        } else if into < self.green_ms + amber {
            1
        } else {
            0
        }
    }
}

/// One signal of the game: junction centre (face metres) and per arm its
/// heading away from the junction (compass degrees) and plan.
#[derive(Clone, Debug)]
pub struct GameSignal {
    pub at: (f64, f64),
    pub arms: Vec<(f64, Plan)>,
}

/// Reads a `junction.signals` answer.
pub fn read(v: &Value) -> Vec<GameSignal> {
    v["signals"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let n = |k: &str| s[k].as_u64();
            let (cycle_ms, offset_ms, green_ms) = (n("cycle_ms")?, n("offset_ms")?, n("car_green_ms")?);
            let clear_ms = n("car_clear_ms").unwrap_or(0);
            let arms = s["arms"]
                .as_array()?
                .iter()
                .filter_map(|a| Some((a["heading_deg"].as_f64()?, Plan { cycle_ms, offset_ms, green_from_ms: a["green_from_ms"].as_u64()?, green_ms, clear_ms })))
                .collect();
            Some(GameSignal { at: (s["at"][0].as_f64()? / 10.0, s["at"][1].as_f64()? / 10.0), arms })
        })
        .collect()
}

/// Compass degrees (clockwise from north, +y) of a face direction.
fn compass(dx: f64, dy: f64) -> f64 {
    dx.atan2(dy).to_degrees().rem_euclid(360.0)
}

/// The plan of the game's arm a drawn light stands on: the nearest signal
/// within `match_m` of its junction (face metres), then the arm closest in
/// heading within `match_deg`.
pub fn plan_for(junction: (f64, f64), arm: (f64, f64), signals: &[GameSignal], match_m: f64, match_deg: f64) -> Option<Plan> {
    let s = signals
        .iter()
        .map(|s| ((s.at.0 - junction.0).hypot(s.at.1 - junction.1), s))
        .filter(|(d, _)| *d <= match_m)
        .min_by(|a, b| a.0.total_cmp(&b.0))?
        .1;
    let heading = compass(arm.0, arm.1);
    let off = |h: f64| {
        let d = (h - heading).rem_euclid(360.0);
        d.min(360.0 - d)
    };
    s.arms.iter().filter(|(h, _)| off(*h) <= match_deg).min_by(|a, b| off(a.0).total_cmp(&off(b.0))).map(|a| a.1)
}

/// A drawn light that follows the game: its plan and its three lamps.
#[derive(Component)]
pub struct Light {
    plan: Plan,
    lamps: [Entity; 3],
    lit: Option<usize>,
}

/// Lights drawn and lights that follow a signal of the game.
#[derive(Resource, Default, Debug)]
pub struct SignalStats {
    pub drawn: usize,
    pub following: usize,
    /// Junctions with lights that follow the game (scene x, z).
    pub junctions: Vec<[f32; 2]>,
}

/// Matches the drawn lights to the game's signals and puts a hidden glowing
/// lamp on each lens.
pub fn spawn(world: &mut World, link: &GameLink, heads: Vec<SignalHead>, frame: super::frame::WorldFrame, style: &SignalStyle, tag: Option<viewrange::Tag>) {
    let signals = link.query("junction.signals", &json!({"city": link.city})).map(|v| read(&v)).unwrap_or_default();
    let materials: Vec<Handle<StandardMaterial>> = {
        let colors: Vec<Color> = style.colors.iter().map(|c| world.resource::<Palette>().get(c)).collect();
        let mut assets = world.resource_mut::<Assets<StandardMaterial>>();
        colors
            .into_iter()
            .map(|c| assets.add(StandardMaterial { base_color: c, emissive: LinearRgba::from(c) * style.glow, unlit: true, ..default() }))
            .collect()
    };
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Sphere::new(style.lamp_radius_m).mesh().uv(8, 6));
    let mut stats = SignalStats { drawn: heads.len(), ..default() };
    for h in heads {
        let (jx, jy) = frame.to_face(Vec3::new(h.junction.x, 0.0, h.junction.y));
        // scene (x, z) to face (x, -z)
        let arm = (f64::from(h.arm.x), -f64::from(h.arm.y));
        let Some(plan) = plan_for((jx, jy), arm, &signals, f64::from(style.match_m), f64::from(style.match_deg)) else {
            continue;
        };
        stats.following += 1;
        let j = [h.junction.x.round(), h.junction.y.round()];
        if !stats.junctions.contains(&j) {
            stats.junctions.push(j);
        }
        let lamps = [0, 1, 2].map(|i| {
            let mut lamp = world.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(materials[i].clone()), Transform::from_translation(h.lamps[i]), Visibility::Hidden));
            if let Some(tag) = &tag {
                lamp.insert(tag.clone());
            }
            lamp.id()
        });
        world.spawn(Light { plan, lamps, lit: None });
    }
    world.insert_resource(stats);
}

/// Lights the lamp of the current phase of every light.
pub fn switch(link: Res<GameLink>, style: Res<super::style::WorldStyle>, mut lights: Query<&mut Light>, mut lamps: Query<&mut Visibility>) {
    let ms = (link.now() * f64::from(link.seconds_per_tick) * 1000.0).max(0.0) as u64;
    for mut l in &mut lights {
        let lamp = l.plan.lamp(ms, style.signals.amber_share);
        if l.lit == Some(lamp) {
            continue;
        }
        for (i, e) in l.lamps.iter().enumerate() {
            if let Ok(mut v) = lamps.get_mut(*e) {
                *v = if i == lamp { Visibility::Inherited } else { Visibility::Hidden };
            }
        }
        l.lit = Some(lamp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_show_green_then_amber_and_all_red_while_the_junction_clears() {
        let p = Plan { cycle_ms: 100, offset_ms: 10, green_from_ms: 20, green_ms: 40, clear_ms: 20 };
        // phase = ms + 10: green from phase 20 to 60, clearing to 80 (amber the first 3/4)
        assert_eq!(p.lamp(5, 0.75), 0);
        assert_eq!(p.lamp(10, 0.75), 2);
        assert_eq!(p.lamp(49, 0.75), 2);
        assert_eq!(p.lamp(50, 0.75), 1);
        assert_eq!(p.lamp(64, 0.75), 1);
        assert_eq!(p.lamp(65, 0.75), 0, "all red at the end of the clearing");
        assert_eq!(p.lamp(80, 0.75), 0);
        assert_eq!(p.lamp(110, 0.75), 2, "the cycle repeats");
    }

    #[test]
    fn drawn_lights_follow_the_nearest_junction_and_the_arm_they_stand_on() {
        let v = json!({"signals": [
            {"at": [1000, 0], "cycle_ms": 60, "offset_ms": 0, "car_green_ms": 15, "arms": [
                {"arm": 0, "heading_deg": 0, "green_from_ms": 0},
                {"arm": 1, "heading_deg": 90, "green_from_ms": 15},
                {"arm": 2, "heading_deg": 270, "green_from_ms": 30},
            ]},
        ]});
        let s = read(&v);
        // the light on the eastern arm (+x) of the junction at (100, 0)
        let p = plan_for((101.0, 1.0), (1.0, 0.0), &s, 4.0, 25.0).unwrap();
        assert_eq!(p.green_from_ms, 15);
        // northern arm
        assert_eq!(plan_for((100.0, 0.0), (0.1, 1.0), &s, 4.0, 25.0).unwrap().green_from_ms, 0);
        // no arm to the south, no junction far away
        assert!(plan_for((100.0, 0.0), (0.0, -1.0), &s, 4.0, 25.0).is_none());
        assert!(plan_for((0.0, 0.0), (1.0, 0.0), &s, 4.0, 25.0).is_none());
    }
}
