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
use super::roads::StreetNet;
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
    /// Length of the vehicle, metres: the plan gives its front, the model
    /// stands with its middle half this far behind.
    pub length: f64,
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
    /// Departures by bus (the passengers ride the shared buses).
    pub bus_riders: u64,
    /// The ways already running when the view started were taken over
    /// (Prüfbericht 09.12.2026: they were missing until their arrival).
    adopted: bool,
    /// Travellers taken over that way.
    pub adopted_count: u64,
}

/// A citizen setting off (from an event, or already on the way when the
/// view started).
struct Departure {
    citizen: u64,
    from: u64,
    to: u64,
    mode: TravelMode,
    depart: f64,
    arrival: f64,
}

/// Citizens of the shown city already on their way: from `city.walkers`,
/// with the plan of each (`citizen.walk`, `citizen.get`).
fn running_ways(link: &GameLink) -> Vec<Departure> {
    let Ok(v) = link.query("city.walkers", &json!({"city": link.city})) else {
        return Vec::new();
    };
    let ms_per_tick = f64::from(link.seconds_per_tick) * 1000.0;
    let mut out = Vec::new();
    for p in v["people"].as_array().into_iter().flatten() {
        let Some(citizen) = p["citizen"].as_u64() else { continue };
        let Ok(w) = link.query("citizen.walk", &json!({"citizen": citizen})) else { continue };
        let Ok(c) = link.query("citizen.get", &json!({"citizen": citizen})) else { continue };
        let w = &w["walk"];
        let mode = match c["travel_mode"].as_str() {
            Some("car") => TravelMode::Car,
            Some("bus") => TravelMode::Bus,
            _ => TravelMode::Walk,
        };
        let (Some(from), Some(to), Some(d), Some(a)) = (w["from"].as_u64(), w["to"].as_u64(), w["depart_ms"].as_f64(), w["arrive_ms"].as_f64()) else {
            continue;
        };
        out.push(Departure { citizen, from, to, mode, depart: d / ms_per_tick, arrival: (a / ms_per_tick).ceil() });
    }
    out
}

/// Buses of the game's lines in the shown city, by bus id.
#[derive(Resource, Default)]
pub struct Buses {
    pub by_bus: HashMap<u64, Entity>,
    last_tick: Option<u64>,
}

/// Each tick: a bus for every bus of the game on the road in the shown
/// city, driving its planned run (`bus.trip`); buses that left the road go.
pub fn sync_buses(
    mut commands: Commands,
    link: Res<GameLink>,
    (style, palette): (Res<WorldStyle>, Res<Palette>),
    mut buses: ResMut<Buses>,
) {
    let tick = link.session.tick().0;
    if buses.last_tick == Some(tick) {
        return;
    }
    buses.last_tick = Some(tick);
    let Ok(v) = link.query("city.buses", &json!({"city": link.city})) else {
        return;
    };
    let now: Vec<u64> = v["buses"].as_array().into_iter().flatten().filter_map(|b| b["bus"].as_u64()).collect();
    let gone: Vec<u64> = buses.by_bus.keys().filter(|b| !now.contains(b)).copied().collect();
    for b in gone {
        if let Some(e) = buses.by_bus.remove(&b) {
            commands.entity(e).despawn();
        }
    }
    let ms_per_tick = f64::from(link.seconds_per_tick) * 1000.0;
    for b in now {
        if buses.by_bus.contains_key(&b) {
            continue;
        }
        let Some(trip) = link.query("bus.trip", &json!({"bus": b})).ok().and_then(|v| Trip::read(&v)) else {
            continue;
        };
        let (Some(first), Some(last)) = (trip.pieces.first(), trip.pieces.last()) else {
            continue;
        };
        let (depart, arrival) = (first.in_ms / ms_per_tick, last.out_ms / ms_per_tick);
        let traveller = Traveller {
            citizen: b,
            trip: Some(trip),
            length: f64::from(style.bus_length_m),
            path: Vec::new(),
            depart,
            arrival: arrival.max(depart + 1.0),
            mode: TravelMode::Bus,
        };
        let e = commands
            .spawn((
                traveller,
                Transform::default(),
                Visibility::default(),
                WantsModel { id: bus_model(b).to_owned() },
                CarDoor::default(),
                Tint {
                    material: PAINT,
                    color: palette.get(&style.bus_color),
                },
            ))
            .id();
        buses.by_bus.insert(b, e);
    }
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

/// What a figure does on its way, so it gets a model that can show it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// Only walks, waits and stands.
    Walk,
    /// Carries a bag.
    Carry,
    /// Sits at the wheel (no children).
    Drive,
}

/// The Tripo figures of the citizens (series pops/03), by sex and wealth
/// class (poor, middle, wealthy); the first ones weigh most.
const FEMALE: [&[&str]; 3] = [
    &["chr_pop_woman_a", "chr_pop_elder_f_a", "chr_pop_girl_a"],
    &["chr_pop_woman_a", "chr_pop_woman_dress_a", "chr_pop_elder_f_a", "chr_pop_girl_a"],
    &["chr_pop_woman_dress_a", "chr_pop_woman_a", "chr_pop_elder_f_a", "chr_pop_girl_a"],
];
const MALE: [&[&str]; 3] = [
    &["chr_pop_worker_a", "chr_pop_man_track_a", "chr_pop_man_cap_a", "chr_pop_man_coat_a", "chr_pop_elder_m_b", "chr_pop_teen_a", "chr_pop_boy_a"],
    &["chr_pop_man_a", "chr_pop_man_cap_a", "chr_pop_man_coat_a", "chr_pop_elder_m_a", "chr_pop_elder_m_b", "chr_pop_teen_a", "chr_pop_boy_a"],
    &["chr_pop_man_suit_a", "chr_pop_man_a", "chr_pop_man_coat_a", "chr_pop_elder_m_a", "chr_pop_teen_a", "chr_pop_boy_a"],
];
/// Children and teenagers: never at the wheel.
const YOUNG: [&str; 3] = ["chr_pop_girl_a", "chr_pop_boy_a", "chr_pop_teen_a"];
/// The parka is rigged for walking and standing only: no carrying, no
/// sitting (asset thread, 10.12.2026).
const WALK_ONLY: [&str; 1] = ["chr_pop_man_coat_a"];
/// Staff of shops, depots and offices.
// the views of shops, depots, customs and doorstep delivery take these up
#[allow(dead_code)]
pub const STAFF: [&str; 3] = ["chr_pop_staff_f_a", "chr_pop_staff_f_b", "chr_pop_staff_m_a"];
/// The customs officer.
// the views of shops, depots, customs and doorstep delivery take these up
#[allow(dead_code)]
pub const CUSTOMS: &str = "chr_pop_customs_a";
/// The courier who brings parcels to the door.
// the views of shops, depots, customs and doorstep delivery take these up
#[allow(dead_code)]
pub const COURIER: &str = "chr_pop_staff_m_a";

/// Model of a citizen, fixed by its id, sex (as the game: even ids are
/// women), wealth class and what it does on the way: the same citizen keeps
/// its model unless a role rules it out, then the next fitting one.
pub fn citizen_model(citizen: u64, class: u8, role: Role) -> String {
    let pool = if citizen.is_multiple_of(2) { FEMALE } else { MALE }[usize::from(class.min(2))];
    let fits = |m: &&str| match role {
        Role::Walk => true,
        Role::Carry => !WALK_ONLY.contains(m),
        Role::Drive => !WALK_ONLY.contains(m) && !YOUNG.contains(m),
    };
    // spread neighbouring ids over the pool (splitmix64 finaliser)
    let mut z = citizen.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    let start = ((z ^ (z >> 31)) % pool.len() as u64) as usize;
    (0..pool.len())
        .map(|k| pool[(start + k) % pool.len()])
        .find(|m| fits(m))
        .unwrap_or(pool[0])
        .to_owned()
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
    offset_edges(path, &vec![offset; path.len().saturating_sub(1)])
}

/// Shift each edge of a path to its right by its own offset (`offsets[k]`
/// for the edge from point k to k + 1). Where two edges meet, the point
/// moves along the mitre by the smaller of the two offsets, so it stays on
/// the narrower street: straight through it keeps its offset, at a right
/// angle the corner moves by √2 times it.
fn offset_edges(path: &[(f64, f64)], offsets: &[f64]) -> Vec<(f64, f64)> {
    let n = path.len();
    if n < 2 || offsets.iter().all(|o| *o == 0.0) {
        return path.to_vec();
    }
    let right = |a: (f64, f64), b: (f64, f64)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = dx.hypot(dy).max(1e-9);
        (dy / l, -dx / l)
    };
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let r_in = (k > 0).then(|| (right(path[k - 1], path[k]), offsets[k - 1]));
        let r_out = (k + 1 < n).then(|| (right(path[k], path[k + 1]), offsets[k]));
        let (rx, ry) = match (r_in, r_out) {
            (Some((a, oa)), Some((b, ob))) => {
                let (mx, my) = (a.0 + b.0, a.1 + b.1);
                let m = mx.hypot(my);
                if m < 1e-9 {
                    // the path turns back: no mitre
                    (b.0 * ob, b.1 * ob)
                } else {
                    let (mx, my) = (mx / m, my / m);
                    let stretch = 1.0 / (mx * a.0 + my * a.1).max(0.5);
                    let o = oa.min(ob) * stretch;
                    (mx * o, my * o)
                }
            }
            (Some((a, o)), None) | (None, Some((a, o))) => (a.0 * o, a.1 * o),
            (None, None) => (0.0, 0.0),
        };
        out.push((path[k].0 + rx, path[k].1 + ry));
    }
    out
}

/// A vehicle's way through the streets without a plan of the game (buses):
/// from the street node nearest its start to the one nearest its goal,
/// in the lane on the right; on a street too narrow for a lane each way
/// as far right as its carriageway lets a vehicle `half_width` wide.
pub fn drive_path(net: &StreetNet, kit: &procgen::Kit, from: (f64, f64), to: (f64, f64), half_width: f64) -> Vec<(f64, f64)> {
    let (Some(a), Some(b)) = (net.nearest(from.0, from.1), net.nearest(to.0, to.1)) else {
        return vec![from, to];
    };
    let mut nodes = net.route(a, b);
    if nodes.is_empty() {
        nodes = vec![a];
    }
    let path: Vec<(f64, f64)> = nodes.iter().map(|&n| net.nodes[n]).collect();
    let offsets: Vec<f64> = nodes
        .windows(2)
        .map(|w| {
            net.link(w[0], w[1]).map_or(0.0, |s| {
                let cw = f64::from(procgen::roads::Section::fit(kit, s.class, s.width as f32).carriageway);
                lane_offset(cw, half_width)
            })
        })
        .collect();
    offset_edges(&path, &offsets)
}

/// Distance of a vehicle's middle right of the centre line: the middle of
/// its lane, but never so far that it leaves the carriageway.
fn lane_offset(carriageway: f64, half_width: f64) -> f64 {
    (carriageway / 4.0).min(carriageway / 2.0 - half_width - LANE_MARGIN_M).max(0.0)
}

/// Room kept between a vehicle and the curb, metres.
const LANE_MARGIN_M: f64 = 0.2;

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
    mut parked: Option<ResMut<ParkedCars>>,
) {
    let mut departures = Vec::new();
    if !travellers.adopted {
        travellers.adopted = true;
        departures = running_ways(&link);
        travellers.adopted_count = departures.len() as u64;
    }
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
                travellers.departures_seen += 1;
                departures.push(Departure {
                    citizen: u64::from(citizen.0),
                    from: u64::from(from.0),
                    to: u64::from(to.0),
                    mode: *mode,
                    depart: env.tick.0 as f64,
                    arrival: arrival.0 as f64,
                });
            }
            Event::CitizenArrived { citizen, .. } => {
                let citizen = u64::from(citizen.0);
                // a driver parked: the parked car takes over this frame
                if let Some(p) = parked.as_mut()
                    && p.car_of.contains_key(&citizen)
                {
                    p.read_now = true;
                }
                for e in [travellers.by_citizen.remove(&citizen), travellers.walkers.remove(&citizen)].into_iter().flatten() {
                    commands.entity(e).despawn();
                }
            }
            _ => {}
        }
    }
    for d in departures {
        let Departure { citizen, from, to, depart, .. } = d;
        let mode = &d.mode;
        let arrival_at = d.arrival;
        let (Some(&a), Some(&b)) = (view.buildings.get(&from), view.buildings.get(&to)) else {
            continue;
        };
        for old in [travellers.by_citizen.remove(&citizen), travellers.walkers.remove(&citizen)].into_iter().flatten() {
            commands.entity(old).despawn();
        }
        // bus passengers ride the shared buses of the lines
        // (`sync_buses`), not a bus of their own (Keith, 09.12.2026):
        // only the figure, on foot to the stop, waiting, hidden in
        // the bus and on foot from the stop
        if *mode == TravelMode::Bus {
            travellers.bus_riders += 1;
            if let Some(walk) = link.query("citizen.walk", &json!({"citizen": citizen})).ok().and_then(|v| Walk::read(&v)) {
                let class = class_of(&link, &mut travellers, citizen);
                let role = if walk.bag { Role::Carry } else { Role::Walk };
                let w = commands
                    .spawn((
                        Walker { citizen, walk, arrival: arrival_at, vehicle: None },
                        Figure { model: citizen_model(citizen, class, role) },
                        Motion { clip: anim::WALK, time: (citizen % 97) as f32 * 0.37 },
                        Transform::default(),
                        Visibility::default(),
                    ))
                    .id();
                travellers.walkers.insert(citizen, w);
            }
            continue;
        }
        if travellers.by_citizen.len() >= style.max_travellers {
            travellers.dropped_over_limit += 1;
            continue;
        }
        let radius = match mode {
            TravelMode::Walk => style.walker_turn_radius_m,
            _ => style.vehicle_turn_radius_m,
        };
        let (from_at, to_at) = ((a.0 as f64, a.1 as f64), (b.0 as f64, b.1 as f64));
        let path = match mode {
            TravelMode::Walk => offset_path(&view.net.path(from_at, to_at), f64::from(view.walk_offset_m)),
            TravelMode::Bus => drive_path(&view.net, &view.kit, from_at, to_at, f64::from(style.bus_half_width_m)),
            TravelMode::Car => drive_path(&view.net, &view.kit, from_at, to_at, f64::from(style.car_half_width_m)),
        };
        let path = round_corners(&path, radius);
        // a car drives the plan of the game: out of the plot, along
        // the lanes, through the junctions and into the plot
        if *mode == TravelMode::Car
            && let Some(p) = parked.as_mut()
        {
            // the car leaves its stand as the driver sets off
            p.read_now = true;
        }
        let car = parked.as_ref().and_then(|p| p.car_of.get(&citizen).copied()).or_else(|| {
            link.query("citizen.get", &json!({"citizen": citizen})).ok()?["car"].as_u64()
        });
        let trip = (*mode == TravelMode::Car)
            .then_some(car)
            .flatten()
            .and_then(|car| link.query("car.trip", &json!({"car": car})).ok())
            .and_then(|v| Trip::read(&v));
        let length = f64::from(link.session.game().content().balance.traffic.car_length_dm) / 10.0;
        let traveller = Traveller {
            citizen,
            trip,
            length,
            path,
            depart,
            arrival: arrival_at.max(depart + 1.0),
            mode: *mode,
        };
        let class = class_of(&link, &mut travellers, citizen);
        let arrival_tick = traveller.arrival;
        let walk = link.query("citizen.walk", &json!({"citizen": citizen})).ok().and_then(|v| Walk::read(&v));
        let role = match mode {
            TravelMode::Car => Role::Drive,
            _ if walk.as_ref().is_some_and(|w| w.bag) => Role::Carry,
            _ => Role::Walk,
        };
        let (model, paint) = match mode {
            TravelMode::Walk => (citizen_model(citizen, class, role), None),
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
                    figure(citizen_model(citizen, class, role)),
                    Transform::default(),
                    Visibility::default(),
                ))
                .id();
            travellers.walkers.insert(citizen, w);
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
            Some(trip) => trip.centre_at(now_ms, t.length),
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
            "walk" | "wait" | "stop" => view.sidewalk_y_m,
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
        // buses go with the game's bus list (`sync_buses`)
        if t.mode != TravelMode::Bus && now > t.arrival + 60.0 {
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
    fn citizen_models_fit_sex_and_role() {
        let lib: std::collections::HashSet<String> = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/models/chr"))
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok()?.strip_suffix("_v01.glb").map(str::to_owned))
            .collect();
        let mut used = std::collections::HashSet::new();
        for c in 0..2000u64 {
            for class in 0..3 {
                for role in [Role::Walk, Role::Carry, Role::Drive] {
                    let m = citizen_model(c, class, role);
                    assert!(lib.contains(&m), "{m} has no model");
                    // women are even ids, as in the game
                    let female = ["woman", "girl", "elder_f"].iter().any(|k| m.contains(k));
                    assert_eq!(female, c % 2 == 0, "{c}: {m}");
                    if role != Role::Walk {
                        assert!(!WALK_ONLY.contains(&m.as_str()), "{m} cannot carry or sit");
                    }
                    if role == Role::Drive {
                        assert!(!YOUNG.contains(&m.as_str()), "{m} at the wheel");
                    }
                    used.insert(m);
                }
                // a citizen keeps its model where the role allows it
                let walking = citizen_model(c, class, Role::Walk);
                if !WALK_ONLY.contains(&walking.as_str()) {
                    assert_eq!(walking, citizen_model(c, class, Role::Carry));
                }
            }
        }
        for m in STAFF.iter().chain([&CUSTOMS, &COURIER]) {
            assert!(lib.contains(*m), "{m} has no model");
        }
        assert_eq!(used.len(), 14, "every citizen figure is used: {used:?}");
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
    fn offset_stays_the_same_where_a_path_runs_straight_through_a_node() {
        let p = offset_path(&[(0.0, 0.0), (10.0, 0.0), (20.0, 0.0)], 2.0);
        assert_eq!(p, vec![(0.0, -2.0), (10.0, -2.0), (20.0, -2.0)]);
    }

    #[test]
    fn no_vehicle_touches_the_sidewalk_also_on_narrow_curved_streets() {
        use procgen::roads::{RoadClass, Section};
        use super::super::roads::Segment;
        let kit = procgen::Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        // a curved residential lane (many nodes along an arc of 60 m radius)
        // that runs into a straight main road
        let r = 60.0;
        let mut nodes: Vec<(f64, f64)> = (0..=20)
            .map(|i| {
                let a = std::f64::consts::FRAC_PI_2 * f64::from(i) / 20.0;
                (r - r * a.cos(), r * a.sin())
            })
            .collect();
        let end = nodes.len() - 1;
        nodes.push((r, r + 80.0));
        let lane_w = f64::from(RoadClass::Lane.total_width(&kit));
        let main_w = f64::from(RoadClass::Main.total_width(&kit));
        let mut segments: Vec<Segment> = (0..end).map(|i| Segment { a: i, b: i + 1, class: RoadClass::Lane, width: lane_w, bridge: false }).collect();
        segments.push(Segment { a: end, b: end + 1, class: RoadClass::Main, width: main_w, bridge: false });
        let net = StreetNet::new(nodes.clone(), segments.clone());
        // the inner corner where the lane meets the main road is rounded by
        // the curb radius, so a turning vehicle may sweep over it
        let style = super::super::style::WorldStyle::builtin().unwrap();
        let rc = f64::from(style.curb_radius_m);
        let unit = |v: (f64, f64)| {
            let l = v.0.hypot(v.1);
            (v.0 / l, v.1 / l)
        };
        let j = nodes[end];
        let u_lane = unit((nodes[end - 1].0 - j.0, nodes[end - 1].1 - j.1));
        let u_main = unit((nodes[end + 1].0 - j.0, nodes[end + 1].1 - j.1));
        let hm = f64::from(Section::fit(&kit, RoadClass::Main, main_w as f32).carriageway) / 2.0;
        let hl = f64::from(Section::fit(&kit, RoadClass::Lane, lane_w as f32).carriageway) / 2.0;
        let corner_room = |q: (f64, f64), half: f64| {
            let (dx, dy) = (q.0 - j.0, q.1 - j.1);
            let (a, b) = (dx * u_lane.0 + dy * u_lane.1, dx * u_main.0 + dy * u_main.1);
            if a <= 0.0 || b <= 0.0 {
                return f64::MIN;
            }
            let to_fillet = (a - hm - rc).hypot(b - hl - rc) - rc;
            (hm + rc - a).min(hl + rc - b).min(to_fillet) - half
        };
        for (half, name) in [(0.9, "car"), (1.3, "bus")] {
            for (from, to) in [(nodes[0], nodes[end + 1]), (nodes[end + 1], nodes[0])] {
                let path = round_corners(&drive_path(&net, &kit, from, to, half), 12.0);
                for p in &path {
                    // on the carriageway of some street, with the whole vehicle
                    let room = segments
                        .iter()
                        .map(|s| {
                            let line = [[nodes[s.a].0 as f32, nodes[s.a].1 as f32], [nodes[s.b].0 as f32, nodes[s.b].1 as f32]];
                            let d = f64::from(super::super::poly::distance_to(&line, [p.0 as f32, p.1 as f32]));
                            f64::from(Section::fit(&kit, s.class, s.width as f32).carriageway) / 2.0 - d - half
                        })
                        .fold(f64::MIN, f64::max)
                        .max(corner_room(*p, half));
                    assert!(room >= -1e-3, "{name} at {p:?} reaches {:.2} m beyond the carriageway", -room);
                }
            }
        }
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
