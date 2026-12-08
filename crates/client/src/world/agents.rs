//! Citizens on their way: every `citizen.departed` event of the shown city
//! puts a figure (on foot) or a vehicle (car, bus) on the streets, which
//! moves between the departure tick and the arrival tick and disappears with
//! `citizen.arrived`. The simulation decides; the view only interpolates.
//! Figures on foot are skinned ([`anim::Figure`]): they walk with the walking
//! clip, run by the distance they cover, and stand once they have arrived.
//! Where the game plans the way on foot (`citizen.walk`), a figure follows
//! it leg by leg ([`Walker`]): out of the door, along the sidewalks, waiting
//! at signals, over the crossings, to the car and from it, in at the door;
//! while its owner drives, the figure is hidden and the car moves.

use super::anim::{self, Figure, FigureLibrary, Motion};
use super::doors::CarDoor;
use super::frame::WorldFrame;
use super::models::{Tint, WantsModel, Wheel};
use super::style::Palette;
use super::roads::along;
use super::style::WorldStyle;
use super::terrain::HeightGrid;
use super::parked::ParkedCars;
use super::trip::Trip;
use super::walk::Walk;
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
    /// The planned drive on the lanes (cars whose plots lie on a street).
    pub trip: Option<Trip>,
}

/// A figure that follows the way the game planned on foot.
#[derive(Component, Debug)]
pub struct Walker {
    pub citizen: u64,
    pub walk: Walk,
    /// Arrival tick (the figure goes when the citizen arrives).
    pub arrival: f64,
    /// The car the figure drives (its door opens while getting in and out).
    pub vehicle: Option<Entity>,
}

#[derive(Resource, Default)]
pub struct Travellers {
    pub by_citizen: HashMap<u64, Entity>,
    /// Figures of citizens who drive or take the bus (walking to the car
    /// or the stop and from it); walkers on foot are their own traveller.
    pub walkers: HashMap<u64, Entity>,
    /// Wealth class per citizen (0 poor, 1 middle, 2 wealthy), asked once.
    classes: HashMap<u64, u8>,
    pub departures_seen: u64,
    pub dropped_over_limit: u64,
}

/// Model id of a citizen's car: `veh_car_<wealth>_<a–c>`, fixed by the citizen id.
pub fn car_model(citizen: u64, class: u8) -> String {
    let wealth = WEALTH[usize::from(class.min(2))];
    let variant = char::from(b'a' + (citizen % 3) as u8);
    format!("veh_car_{wealth}_{variant}")
}

/// Bus model: the 12 m bus, every third trip the midibus.
pub fn bus_model(citizen: u64) -> &'static str {
    if citizen % 3 == 2 { "veh_bus_b" } else { "veh_bus_a" }
}

const WEALTH: [&str; 3] = ["poor", "mid", "rich"];

/// Material that takes the paint colour on vehicle models.
pub const PAINT: &str = "firm_primary";

/// Model id of a citizen: `chr_<wealth>_<f|m>_<a–h>`, fixed by the citizen id.
pub fn citizen_model(citizen: u64, class: u8) -> String {
    let wealth = WEALTH[usize::from(class.min(2))];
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

/// The path with its corners rounded by arcs of `radius` metres, so a
/// vehicle turns through a curve instead of swinging round on the spot.
fn round_corners(path: &[(f64, f64)], radius: f32) -> Vec<(f64, f64)> {
    let pts: Vec<[f32; 2]> = path.iter().map(|p| [p.0 as f32, p.1 as f32]).collect();
    super::poly::fillet(&pts, radius, TURN_MIN_DEG, TURN_STEP_DEG).into_iter().map(|p| (f64::from(p[0]), f64::from(p[1]))).collect()
}

/// Corners below this turn stay as they are; arcs are sampled this finely.
const TURN_MIN_DEG: f32 = 5.0;
const TURN_STEP_DEG: f32 = 5.0;

pub fn handle_events(
    mut commands: Commands,
    events: Res<SimEvents>,
    link: Res<GameLink>,
    view: Res<CityView>,
    (style, palette): (Res<WorldStyle>, Res<Palette>),
    mut travellers: ResMut<Travellers>,
    parked: Option<Res<ParkedCars>>,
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
                for old in [travellers.by_citizen.remove(&citizen), travellers.walkers.remove(&citizen)].into_iter().flatten() {
                    commands.entity(old).despawn();
                }
                if travellers.by_citizen.len() >= style.max_travellers {
                    travellers.dropped_over_limit += 1;
                    continue;
                }
                let offset = match mode {
                    TravelMode::Walk => view.walk_offset_m,
                    _ => view.drive_offset_m,
                };
                let radius = match mode {
                    TravelMode::Walk => style.walker_turn_radius_m,
                    _ => style.vehicle_turn_radius_m,
                };
                let path = round_corners(&offset_path(&view.net.path((a.0 as f64, a.1 as f64), (b.0 as f64, b.1 as f64)), f64::from(offset)), radius);
                // a car drives the plan of the game: out of the plot, along
                // the lanes, through the junctions and into the plot
                let trip = (*mode == TravelMode::Car)
                    .then(|| parked.as_ref()?.car_of.get(&citizen).copied())
                    .flatten()
                    .and_then(|car| link.query("car.trip", &json!({"car": car})).ok())
                    .and_then(|v| Trip::read(&v));
                let traveller = Traveller {
                    citizen,
                    trip,
                    path,
                    depart: env.tick.0 as f64,
                    arrival: (arrival.0 as f64).max(env.tick.0 as f64 + 1.0),
                    mode: *mode,
                };
                let class = class_of(&link, &mut travellers, citizen);
                let arrival_tick = traveller.arrival;
                let walk = link.query("citizen.walk", &json!({"citizen": citizen})).ok().and_then(|v| Walk::read(&v));
                let (model, paint) = match mode {
                    TravelMode::Walk => (citizen_model(citizen, class), None),
                    TravelMode::Bus => (bus_model(citizen).to_owned(), Some(&style.bus_color)),
                    TravelMode::Car => (
                        car_model(citizen, class),
                        style.car_colors.get(citizen as usize % style.car_colors.len().max(1)),
                    ),
                };
                let mut e = commands.spawn((traveller, Transform::default(), Visibility::default()));
                let figure = |model: String| (Figure { model }, Motion { clip: anim::WALK, time: (citizen % 97) as f32 * 0.37 });
                if *mode == TravelMode::Walk {
                    e.insert(figure(model));
                    if let Some(walk) = walk.clone() {
                        e.insert(Walker { citizen, walk, arrival: arrival_tick, vehicle: None });
                    }
                } else {
                    e.insert((WantsModel { id: model }, CarDoor::default()));
                }
                if let Some(paint) = paint {
                    e.insert(Tint {
                        material: PAINT,
                        color: palette.get(paint),
                    });
                }
                travellers.by_citizen.insert(citizen, e.id());
                // the way to the car or the stop and from it, on foot
                if *mode != TravelMode::Walk
                    && let Some(walk) = walk
                {
                    let vehicle = (*mode == TravelMode::Car).then_some(e.id());
                    let w = commands
                        .spawn((
                            Walker { citizen, walk, arrival: arrival_tick, vehicle },
                            figure(citizen_model(citizen, class)),
                            Transform::default(),
                            Visibility::default(),
                        ))
                        .id();
                    travellers.walkers.insert(citizen, w);
                }
            }
            Event::CitizenArrived { citizen, .. } => {
                let citizen = u64::from(citizen.0);
                for e in [travellers.by_citizen.remove(&citizen), travellers.walkers.remove(&citizen)].into_iter().flatten() {
                    commands.entity(e).despawn();
                }
            }
            _ => {}
        }
    }
}

/// Travellers that move by their path or trip (figures with a planned way
/// on foot move in [`move_walkers`]).
type Moving<'w, 's> = Query<'w, 's, (&'static Traveller, &'static mut Transform, Option<&'static Children>, Option<&'static mut Motion>), Without<Walker>>;

/// Moves every traveller to its place at the current (fractional) tick.
pub fn move_travellers(
    link: Res<GameLink>,
    grid: Res<HeightGrid>,
    frame: Res<WorldFrame>,
    library: Option<Res<FigureLibrary>>,
    mut travellers: Moving,
    mut wheels: Query<(&Wheel, &mut Transform), Without<Traveller>>,
) {
    let now = link.now();
    let now_ms = now * f64::from(link.seconds_per_tick) * 1000.0;
    for (t, mut transform, children, motion) in &mut travellers {
        let f = (now - t.depart) / (t.arrival - t.depart);
        let ((x, y), (dx, dy)) = match &t.trip {
            Some(trip) => trip.at(now_ms),
            None => along(&t.path, f),
        };
        let h = grid.height_at(x, y);
        let before = transform.translation;
        transform.translation = frame.to_scene(x, y, h);
        transform.rotation = WorldFrame::facing(dx as f32, dy as f32);
        let moved = before.distance(transform.translation);
        // walkers step by the distance they cover, so feet do not slide; a
        // jump (first placement, skipped ticks) is no step
        if let Some(mut m) = motion {
            if f >= 1.0 {
                if m.clip != anim::IDLE {
                    *m = Motion { clip: anim::IDLE, time: 0.0 };
                }
            } else if moved < 5.0 {
                let step = library.as_ref().map_or(moved, |l| l.walk_time(anim::WALK, moved));
                *m = Motion { clip: anim::WALK, time: m.time + step };
            }
            continue;
        }
        let Some(children) = children else { continue };
        if t.mode != TravelMode::Walk && moved > 0.0 && moved < 50.0 {
            for child in children.iter() {
                if let Ok((w, mut wt)) = wheels.get_mut(child) {
                    wt.rotate_local_x(moved / w.radius);
                }
            }
        }
    }
}

/// Places every figure on its planned way at the current time: along the
/// leg, facing where it goes (or the crossing it waits for), hidden in the
/// car. The clip comes from the leg ([`anim::leg_motion`]); the driver's car
/// door opens while they get in and out ([`CarDoor`]).
pub fn move_walkers(
    link: Res<GameLink>,
    grid: Res<HeightGrid>,
    frame: Res<WorldFrame>,
    view: Res<CityView>,
    library: Option<Res<FigureLibrary>>,
    mut walkers: Query<(&Walker, &mut Transform, &mut Visibility, &mut Motion)>,
    mut doors: Query<&mut CarDoor>,
) {
    let now_ms = link.now() * f64::from(link.seconds_per_tick) * 1000.0;
    for (w, mut transform, mut visibility, mut motion) in &mut walkers {
        let pose = w.walk.at(now_ms);
        let shown = if pose.visible { Visibility::Inherited } else { Visibility::Hidden };
        visibility.set_if_neq(shown);
        let (x, y) = pose.at;
        let kind = w.walk.legs[pose.leg].kind.as_str();
        let lift = match kind {
            "walk" | "wait" => view.sidewalk_y_m,
            "cross" => view.carriageway_y_m,
            _ => 0.0,
        };
        transform.translation = frame.to_scene(x, y, grid.height_at(x, y) + lift);
        transform.rotation = WorldFrame::facing(pose.heading.0 as f32, pose.heading.1 as f32);
        let (in_leg, leg_ms) = (pose.ms_in_leg as f32, pose.leg_ms as f32);
        if let Some(library) = &library {
            motion.set_if_neq(anim::leg_motion(library, kind, in_leg, leg_ms, pose.walked_m as f32, w.walk.bag));
        }
        if let Some(mut door) = w.vehicle.and_then(|v| doors.get_mut(v).ok()) {
            let open = if matches!(kind, "board" | "alight") { anim::door_open(kind, in_leg, leg_ms) } else { 0.0 };
            door.set_if_neq(CarDoor { open });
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
    walkers: Query<(Entity, &Walker), Without<Traveller>>,
) {
    let now = link.now();
    for (e, t) in &query {
        if now > t.arrival + 60.0 {
            travellers.by_citizen.remove(&t.citizen);
            commands.entity(e).despawn();
        }
    }
    for (e, w) in &walkers {
        if now > w.arrival + 60.0 {
            travellers.walkers.remove(&w.citizen);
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
    fn vehicle_models_follow_the_naming_scheme() {
        assert_eq!(car_model(0, 0), "veh_car_poor_a");
        assert_eq!(car_model(4, 1), "veh_car_mid_b");
        assert_eq!(car_model(5, 7), "veh_car_rich_c");
        assert_eq!(bus_model(2), "veh_bus_b");
        assert_eq!(bus_model(3), "veh_bus_a");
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

    #[test]
    fn vehicles_turn_through_a_curve_not_on_the_spot() {
        let path = [(0.0, 0.0), (30.0, 0.0), (30.0, 30.0)];
        let round = round_corners(&path, 7.0);
        assert!(round.len() > 10, "the corner became an arc");
        // the heading never jumps by more than the sampling step
        let heading: Vec<f64> = round.windows(2).map(|w| (w[1].1 - w[0].1).atan2(w[1].0 - w[0].0)).collect();
        for h in heading.windows(2) {
            assert!((h[1] - h[0]).abs().to_degrees() <= f64::from(TURN_STEP_DEG) + 0.01, "{h:?}");
        }
        // the arc starts 7 m before the corner and keeps the ends
        assert_eq!(round[0], (0.0, 0.0));
        assert_eq!(*round.last().unwrap(), (30.0, 30.0));
        assert!(round.iter().any(|p| (p.0 - 23.0).abs() < 1e-3 && p.1.abs() < 1e-3));
    }
}
