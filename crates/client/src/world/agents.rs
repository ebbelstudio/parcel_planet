//! Citizens on their way: every `citizen.departed` event of the shown city
//! puts a figure (on foot) or a vehicle (car, bus) on the streets, which
//! moves between the departure tick and the arrival tick and disappears with
//! `citizen.arrived`. The simulation decides; the view only interpolates.

use super::frame::WorldFrame;
use super::models::WantsModel;
use super::roads::along;
use super::style::{Palette, WorldStyle};
use super::terrain::HeightGrid;
use super::{CityView, GameLink, SimEvents};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use protocol::{Event, TravelMode};
use serde_json::json;

#[derive(Component, Debug)]
pub struct Traveller {
    pub citizen: u64,
    pub path: Vec<(f64, f64)>,
    pub depart: f64,
    pub arrival: f64,
    pub mode: TravelMode,
}

/// Wheels of the placeholder vehicles, turned by speed.
#[derive(Component)]
pub struct Wheel {
    pub radius: f32,
}

#[derive(Resource, Default)]
pub struct Travellers {
    pub by_citizen: HashMap<u64, Entity>,
    /// Wealth class per citizen (0 poor, 1 middle, 2 wealthy), asked once.
    classes: HashMap<u64, u8>,
    pub departures_seen: u64,
    pub dropped_over_limit: u64,
}

/// Shared meshes and materials of the placeholder vehicles.
#[derive(Resource)]
pub struct VehicleKit {
    car_body: Handle<Mesh>,
    car_cabin: Handle<Mesh>,
    bus_body: Handle<Mesh>,
    bus_windows: Handle<Mesh>,
    wheel: Handle<Mesh>,
    car_paint: Vec<Handle<StandardMaterial>>,
    bus_paint: Handle<StandardMaterial>,
    window: Handle<StandardMaterial>,
    tyre: Handle<StandardMaterial>,
}

const WHEEL_RADIUS: f32 = 0.36;

impl VehicleKit {
    pub fn new(
        style: &WorldStyle,
        palette: &Palette,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
    ) -> Self {
        let mut paint = |id: &str, rough: f32| {
            materials.add(StandardMaterial {
                base_color: palette.get(id),
                perceptual_roughness: rough,
                ..default()
            })
        };
        Self {
            car_body: meshes.add(Cuboid::new(1.8, 0.75, 4.2)),
            car_cabin: meshes.add(Cuboid::new(1.6, 0.62, 2.1)),
            bus_body: meshes.add(Cuboid::new(2.5, 2.2, 10.5)),
            bus_windows: meshes.add(Cuboid::new(2.56, 0.8, 9.2)),
            wheel: meshes.add(Cylinder::new(WHEEL_RADIUS, 0.3)),
            car_paint: style.car_colors.iter().map(|c| paint(c, 0.55)).collect(),
            bus_paint: paint(&style.bus_color, 0.6),
            window: paint(&style.window_color, 0.2),
            tyre: paint(&style.tyre_color, 0.9),
        }
    }

    fn spawn(&self, parent: &mut ChildSpawnerCommands, mode: TravelMode, citizen: u64) {
        let (body, top, paint, length, width, body_y, top_y, top_z) = match mode {
            TravelMode::Bus => (
                &self.bus_body,
                &self.bus_windows,
                self.bus_paint.clone(),
                10.5,
                2.5,
                1.5,
                2.1,
                0.3,
            ),
            _ => (
                &self.car_body,
                &self.car_cabin,
                self.car_paint[citizen as usize % self.car_paint.len().max(1)].clone(),
                4.2,
                1.8,
                0.72,
                1.38,
                -0.25,
            ),
        };
        parent.spawn((
            Mesh3d(body.clone()),
            MeshMaterial3d(paint),
            Transform::from_xyz(0.0, body_y, 0.0),
        ));
        parent.spawn((
            Mesh3d(top.clone()),
            MeshMaterial3d(self.window.clone()),
            Transform::from_xyz(0.0, top_y, top_z),
        ));
        let axle = length * 0.5 - 0.9;
        for (x, z) in [(1.0, 1.0), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
            parent.spawn((
                Mesh3d(self.wheel.clone()),
                MeshMaterial3d(self.tyre.clone()),
                Transform::from_xyz(x * (width * 0.5 - 0.1), WHEEL_RADIUS, z * axle)
                    .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                Wheel {
                    radius: WHEEL_RADIUS,
                },
            ));
        }
    }
}

/// Model id of a citizen: `chr_<wealth>_<f|m>_<a–h>`, fixed by the citizen id.
pub fn citizen_model(citizen: u64, class: u8) -> String {
    let wealth = ["poor", "mid", "rich"][usize::from(class.min(2))];
    let sex = if citizen.is_multiple_of(2) { "f" } else { "m" };
    let variant = char::from(b'a' + ((citizen / 2) % 8) as u8);
    format!("chr_{wealth}_{sex}_{variant}")
}

fn class_of(link: &GameLink, travellers: &mut Travellers, citizen: u64) -> u8 {
    *travellers.classes.entry(citizen).or_insert_with(|| {
        link.query("citizen.get", &json!({"citizen": citizen}))
            .ok()
            .and_then(|v| v["class"].as_str().map(str::to_owned))
            .map_or(0, |c| match c.as_str() {
                "wealthy" => 2,
                "middle" => 1,
                _ => 0,
            })
    })
}

/// Shift a street path sideways (to the right of the direction of travel),
/// so walkers use the pavement and cars their lane.
fn offset_path(path: &[(f64, f64)], offset: f64) -> Vec<(f64, f64)> {
    if path.len() < 2 || offset == 0.0 {
        return path.to_vec();
    }
    let right = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-9);
        (dy / l, -dx / l)
    };
    let n = path.len();
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        // Interior points move along the sum of both neighbours' normals,
        // which keeps right angles right.
        let r_in = (k > 0).then(|| right(path[k - 1], path[k]));
        let r_out = (k + 1 < n).then(|| right(path[k], path[k + 1]));
        let (rx, ry) = match (r_in, r_out) {
            (Some(a), Some(b)) => (a.0 + b.0, a.1 + b.1),
            (Some(a), None) | (None, Some(a)) => a,
            (None, None) => (0.0, 0.0),
        };
        out.push((path[k].0 + rx * offset, path[k].1 + ry * offset));
    }
    out
}

pub fn handle_events(
    mut commands: Commands,
    events: Res<SimEvents>,
    link: Res<GameLink>,
    view: Res<CityView>,
    style: Res<WorldStyle>,
    kit: Res<VehicleKit>,
    mut travellers: ResMut<Travellers>,
) {
    for env in &events.0 {
        match &env.event {
            Event::CitizenDeparted {
                citizen,
                from,
                to,
                mode,
                arrival,
                ..
            } => {
                let (Some(&a), Some(&b)) = (
                    view.buildings.get(&u64::from(from.0)),
                    view.buildings.get(&u64::from(to.0)),
                ) else {
                    continue;
                };
                let citizen = u64::from(citizen.0);
                travellers.departures_seen += 1;
                if let Some(old) = travellers.by_citizen.remove(&citizen) {
                    commands.entity(old).despawn();
                }
                if travellers.by_citizen.len() >= style.max_travellers {
                    travellers.dropped_over_limit += 1;
                    continue;
                }
                let offset = match mode {
                    TravelMode::Walk => style.walk_offset_m,
                    _ => style.drive_offset_m,
                };
                let path = offset_path(&view.plots.path(a, b), f64::from(offset));
                let traveller = Traveller {
                    citizen,
                    path,
                    depart: env.tick.0 as f64,
                    arrival: (arrival.0 as f64).max(env.tick.0 as f64 + 1.0),
                    mode: *mode,
                };
                let mut e = commands.spawn((traveller, Transform::default(), Visibility::default()));
                match mode {
                    TravelMode::Walk => {
                        let class = class_of(&link, &mut travellers, citizen);
                        e.insert(WantsModel {
                            id: citizen_model(citizen, class),
                        });
                    }
                    other => {
                        let other = *other;
                        e.with_children(|c| kit.spawn(c, other, citizen));
                    }
                }
                travellers.by_citizen.insert(citizen, e.id());
            }
            Event::CitizenArrived { citizen, .. } => {
                if let Some(e) = travellers.by_citizen.remove(&u64::from(citizen.0)) {
                    commands.entity(e).despawn();
                }
            }
            _ => {}
        }
    }
}

/// Moves every traveller to its place at the current (fractional) tick.
pub fn move_travellers(
    link: Res<GameLink>,
    grid: Res<HeightGrid>,
    frame: Res<WorldFrame>,
    time: Res<Time>,
    mut travellers: Query<(&Traveller, &mut Transform, &Children)>,
    mut wheels: Query<(&Wheel, &mut Transform), Without<Traveller>>,
) {
    let now = link.now();
    let bob_phase = time.elapsed_secs() * 9.0;
    for (t, mut transform, children) in &mut travellers {
        let f = (now - t.depart) / (t.arrival - t.depart);
        let ((x, y), (dx, dy)) = along(&t.path, f);
        let mut h = grid.height_at(x, y);
        if t.mode == TravelMode::Walk && f < 1.0 {
            // A light step bounce (animation spec: slightly exaggerated, readable).
            h += (bob_phase + t.citizen as f32).sin().abs() * 0.06;
        }
        let before = transform.translation;
        transform.translation = frame.to_scene(x, y, h);
        transform.rotation = WorldFrame::facing(dx as f32, dy as f32);
        let moved = before.distance(transform.translation);
        if t.mode != TravelMode::Walk && moved > 0.0 && moved < 50.0 {
            for child in children.iter() {
                if let Ok((w, mut wt)) = wheels.get_mut(child) {
                    wt.rotate_local_y(-moved / w.radius);
                }
            }
        }
    }
}

/// Removes travellers of citizens whose arrival was missed (for example
/// when the view skipped ticks), so nobody stands on the street forever.
pub fn drop_stale(
    mut commands: Commands,
    link: Res<GameLink>,
    mut travellers: ResMut<Travellers>,
    query: Query<(Entity, &Traveller)>,
) {
    let now = link.now();
    for (e, t) in &query {
        if now > t.arrival + 60.0 {
            travellers.by_citizen.remove(&t.citizen);
            commands.entity(e).despawn();
        }
    }
}

/// Travellers on foot, by bus and by car.
pub fn count_by_mode<'a>(travellers: impl Iterator<Item = &'a Traveller>) -> [usize; 3] {
    let mut n = [0; 3];
    for t in travellers {
        n[match t.mode {
            TravelMode::Walk => 0,
            TravelMode::Bus => 1,
            TravelMode::Car => 2,
        }] += 1;
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn citizen_models_follow_the_naming_scheme() {
        assert_eq!(citizen_model(0, 0), "chr_poor_f_a");
        assert_eq!(citizen_model(3, 1), "chr_mid_m_b");
        assert_eq!(citizen_model(17, 2), "chr_rich_m_a");
        assert_eq!(citizen_model(15, 9), "chr_rich_m_h");
    }

    #[test]
    fn offset_keeps_right_angles_and_moves_right() {
        let path = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let p = offset_path(&path, 2.0);
        // Heading east, right is south (-y); then heading north, right is east (+x).
        assert_eq!(p[0], (0.0, -2.0));
        assert_eq!(p[1], (12.0, -2.0));
        assert_eq!(p[2], (12.0, 10.0));
    }
}
