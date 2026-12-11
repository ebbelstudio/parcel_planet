//! Picture of the shipment chain (track N of `docs/specs/sendungskette.md`):
//! what the chain queries report, drawn in the world view. Parcels in the
//! hands of figures, parcels on doorsteps; queues, sites, harbour and the
//! following camera come in later steps (`docs/specs/sendungskette-abnahme/spur-n.md`).
//!
//! The view only reads the game and never sends a command (guard
//! `chain_view_sends_no_commands`). Its source is either the running game
//! (`parcel.list`) or a fixture with the answers of the queries
//! (`--chain-fixture`, `chain.fixture`), while the simulation does not move
//! shipments yet. Values live in `crates/client/chain-style.ron`, sizes of
//! the parcels in `assets/pipeline/procgen.ron`, distances in the view-range
//! table of `world-style.ron`.

pub mod fixture;
pub mod follow;
pub mod place;
pub mod style;

use std::path::{Path, PathBuf};

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use protocol::chain::{ParcelListView, ParcelRow, Place};
use serde_json::{Value, json};

use super::agents::{Role, Travellers, citizen_model};
use super::anim::{self, Carried, Figure, Motion};
use super::house_doors::HouseDoors;
use super::select::Houses;
use super::style::WorldStyle;
use super::{CityView, GameLink};
use fixture::Fixture;
use place::{Look, doorstep_stack, queue_line};
use style::ChainStyle;

/// The clip of the figure library with this name.
pub fn clip(name: &str) -> Option<&'static str> {
    anim::CLIPS.into_iter().find(|c| *c == name)
}

pub struct ChainPlugin {
    pub root: PathBuf,
    /// Fixture to read instead of the game (`--chain-fixture`).
    pub fixture: Option<PathBuf>,
}

impl Plugin for ChainPlugin {
    fn build(&self, app: &mut App) {
        let root = self.root.clone();
        let fixture = self.fixture.clone();
        app.add_systems(Startup, move |world: &mut World| {
            let Some(ranges) = world.get_resource::<WorldStyle>().map(|s| s.view_ranges.clone()) else {
                return;
            };
            let style = match ChainStyle::builtin(&ranges) {
                Ok(s) => s,
                Err(err) => {
                    error!(system = "client", code = "E-CLIENT-0013", error = %err, "chain view disabled");
                    return;
                }
            };
            let mut chain = ChainView::new(root.clone(), style);
            if let Some(path) = &fixture
                && let Err(err) = chain.load(Some(path))
            {
                error!(system = "client", code = "E-CLIENT-0020", error = %err, "chain fixture not read");
            }
            world.insert_resource(chain);
        })
        .init_resource::<follow::ParcelSelection>()
        .add_systems(Update, refresh.run_if(resource_exists::<ChainView>).run_if(resource_exists::<CityView>))
        .add_systems(Update, (follow::keep.before(super::camera::keep_following), follow::draw).after(refresh));
    }
}

/// Where the shipments come from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Game,
    Fixture { path: PathBuf, data: Box<Fixture> },
}

/// One shipment as the view shows it.
#[derive(Clone, Debug, PartialEq)]
enum Want {
    /// Carried by a figure: one of the travellers of the game, or a figure
    /// of the fixture's stage standing at a door.
    InHand { row: ParcelRow, look: Look, holder: Holder },
    /// On the doorstep of a building, in front of its door.
    Doorstep { row: ParcelRow, look: Look, building: u64, at: Transform },
    /// Known but not drawn, with the reason.
    Undrawn { row: ParcelRow, reason: &'static str },
}

#[derive(Clone, Debug, PartialEq)]
enum Holder {
    Traveller(Entity),
    Stage { citizen: u64, at: Transform },
}

/// A citizen waiting in the line at a site's counter.
#[derive(Clone, Debug, PartialEq)]
struct QueueSpot {
    site: u32,
    building: u64,
    /// 0 is the front of the line.
    place: usize,
    citizen: u64,
    at: Transform,
    /// The citizen holds a shipment (drawn with it, `Want::InHand`).
    holds: bool,
}

/// An entity the view spawned for a shipment.
#[derive(Clone, Copy, Debug)]
struct Shown {
    parcel: u64,
    mesh: Entity,
    figure: Option<Entity>,
    /// Distance where the class of the picture is gone (view ranges).
    gone_m: f32,
}

/// Marks entities of the chain view.
#[derive(Component, Clone, Copy, Debug)]
pub struct ChainPiece {
    // read by the selection of shipments (N-65 to N-67)
    #[allow(dead_code)]
    pub parcel: u64,
}

#[derive(Resource)]
pub struct ChainView {
    root: PathBuf,
    pub style: ChainStyle,
    pub source: Source,
    wants: Vec<Want>,
    shown: Vec<Shown>,
    queues: Vec<QueueSpot>,
    /// Figures of the view without a shipment (waiting in a line).
    extras: Vec<Entity>,
    since_s: f32,
    dirty: bool,
    meshes: HashMap<(Look, u64), Handle<Mesh>>,
    material: Option<Handle<StandardMaterial>>,
    /// Whether `parcel.list` of the game has a body yet.
    implemented: bool,
}

impl ChainView {
    fn new(root: PathBuf, style: ChainStyle) -> Self {
        Self {
            root,
            style,
            source: Source::Game,
            wants: Vec::new(),
            shown: Vec::new(),
            queues: Vec::new(),
            extras: Vec::new(),
            since_s: 0.0,
            dirty: true,
            meshes: HashMap::default(),
            material: None,
            implemented: false,
        }
    }

    /// Reads a fixture (path relative to the repository root), or goes back
    /// to the game with `None`.
    pub fn load(&mut self, path: Option<&Path>) -> Result<Value, String> {
        self.source = match path {
            None => Source::Game,
            Some(p) => {
                let full = if p.is_absolute() { p.to_path_buf() } else { self.root.join(p) };
                let data = Fixture::read(&full)?;
                Source::Fixture { path: p.to_path_buf(), data: Box::new(data) }
            }
        };
        self.dirty = true;
        Ok(self.source_json())
    }

    fn source_json(&self) -> Value {
        match &self.source {
            Source::Game => json!({"source": "game"}),
            Source::Fixture { path, data } => json!({"source": "fixture", "fixture": data.name, "path": path, "setup": data.setup, "seed": data.seed}),
        }
    }
}

/// Main door of a building: where it is (ground, scene) and the direction
/// out of the house, from the door leaf and the house box.
fn door_frame(world: &World, building: u64) -> Option<Transform> {
    let doors = world.get_resource::<HouseDoors>()?;
    let leaf = *doors.by_door.get(&(building, 0))?;
    let p = world.get::<GlobalTransform>(leaf)?.translation();
    let house = world.get_resource::<Houses>()?.of(building)?;
    let out = Vec3::new(p.x - house.base.x, 0.0, p.z - house.base.z).normalize_or_zero();
    if out == Vec3::ZERO {
        return None;
    }
    let at = Vec3::new(p.x, house.base.y, p.z);
    // the frame looks out of the house: +Z is out, +X to the right seen from outside
    Some(Transform::from_translation(at).looking_to(-out, Vec3::Y))
}

/// Buildings with a main door, sorted by id: the targets of fixture aliases.
fn door_buildings(world: &World) -> Vec<u64> {
    let Some(doors) = world.get_resource::<HouseDoors>() else { return Vec::new() };
    let mut b: Vec<u64> = doors.by_door.keys().filter(|(_, d)| *d == 0).map(|(b, _)| *b).collect();
    b.sort_unstable();
    b
}

/// What the view should show now.
/// Places in the lines of the fixture's sites, front first.
fn queue_spots(world: &World, style: &ChainStyle, fixture: &Fixture, real: impl Fn(u32) -> Option<u64>) -> Vec<QueueSpot> {
    let q = style.queue;
    let mut out = Vec::new();
    for site in &fixture.sites {
        let (Some(id), Some(b)) = (site.site, site.building.and_then(|b| real(b.0))) else { continue };
        let Some(door) = door_frame(world, b) else { continue };
        let line = queue_line(site.queue.len(), q.first_m, q.spacing_m, q.max_straight);
        for (place, citizen) in site.queue.iter().enumerate() {
            let p = line[place];
            // the first faces the door, every next one the back of the one ahead
            let ahead = if place == 0 { p - Vec3::Z } else { line[place - 1] };
            let d = ahead - p;
            let at = Transform::from_translation(door.transform_point(p)).with_rotation(door.rotation * Quat::from_rotation_y(d.x.atan2(d.z)));
            out.push(QueueSpot { site: id.0, building: b, place, citizen: u64::from(citizen.0), at, holds: false });
        }
    }
    out
}

fn wants(world: &World, chain: &mut ChainView) -> (Vec<Want>, Vec<QueueSpot>) {
    let (rows, fixture) = match &chain.source {
        Source::Fixture { data, .. } => {
            chain.implemented = true;
            (data.parcels.parcels.clone(), Some(data.as_ref().clone()))
        }
        Source::Game => {
            let list: ParcelListView = world
                .get_resource::<GameLink>()
                .and_then(|l| l.query("parcel.list", &json!({})).ok())
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            chain.implemented = list.implemented;
            (list.parcels, None)
        }
    };
    let doors = door_buildings(world);
    let real = |b: u32| -> Option<u64> {
        match &fixture {
            Some(f) => doors.get(*f.stage.buildings.get(&b)?).copied(),
            None => Some(u64::from(b)),
        }
    };
    let mut queues = match &fixture {
        Some(f) => queue_spots(world, &chain.style, f, real),
        // lines of the game: the figures of the agents, once site.info has bodies
        None => Vec::new(),
    };
    let mut out = Vec::with_capacity(rows.len());
    let mut steps: HashMap<u64, Vec<(ParcelRow, Look)>> = HashMap::default();
    for row in rows {
        let Some(look) = Look::of(row.tier.as_str()) else {
            out.push(Want::Undrawn { row, reason: "unknown_tier" });
            continue;
        };
        match row.at {
            Place::Citizen(c) => {
                let c = u64::from(c.0);
                let holder = match &fixture {
                    Some(_) if queues.iter().any(|q| q.citizen == c) => queues.iter_mut().find(|q| q.citizen == c).map(|q| {
                        q.holds = true;
                        Holder::Stage { citizen: c, at: q.at }
                    }),
                    Some(f) => f.stage.citizens.get(&(c as u32)).and_then(|spot| {
                        let door = door_frame(world, real(spot.building)?)?;
                        let local = Vec3::new(spot.side_m, 0.0, chain.style.figure.out_m);
                        let at = Transform::from_translation(door.transform_point(local))
                            .with_rotation(door.rotation * Quat::from_rotation_y(spot.turn_deg.to_radians()));
                        Some(Holder::Stage { citizen: c, at })
                    }),
                    None => world.get_resource::<Travellers>().and_then(|t| t.by_citizen.get(&c).or_else(|| t.walkers.get(&c)).copied()).map(Holder::Traveller),
                };
                match holder {
                    Some(holder) => out.push(Want::InHand { row, look, holder }),
                    None => out.push(Want::Undrawn { row, reason: "citizen_not_in_view" }),
                }
            }
            Place::Doorstep(b) => match real(b.0) {
                Some(b) => steps.entry(b).or_default().push((row, look)),
                None => out.push(Want::Undrawn { row, reason: "building_not_in_view" }),
            },
            Place::HouseMailbox(_) => out.push(Want::Undrawn { row, reason: "house_mailbox" }),
            _ => out.push(Want::Undrawn { row, reason: "place_not_drawn_yet" }),
        }
    }
    let kit = &world.resource::<CityView>().kit;
    let mut buildings: Vec<u64> = steps.keys().copied().collect();
    buildings.sort_unstable();
    for b in buildings {
        let mut list = steps.remove(&b).unwrap_or_default();
        list.sort_by_key(|(r, _)| r.parcel);
        let Some(door) = door_frame(world, b) else {
            out.extend(list.into_iter().map(|(row, _)| Want::Undrawn { row, reason: "building_not_in_view" }));
            continue;
        };
        let sizes: Vec<[f32; 3]> = list.iter().map(|(_, look)| size(kit, &chain.style, *look)).collect();
        let d = chain.style.doorstep;
        let spots = doorstep_stack(&sizes, d.out_m, d.gap_m, d.per_row);
        for ((row, look), p) in list.into_iter().zip(spots) {
            let at = Transform::from_translation(door.transform_point(p)).with_rotation(door.rotation);
            out.push(Want::Doorstep { row, look, building: b, at });
        }
    }
    out.sort_by_key(parcel_of);
    (out, queues)
}

fn parcel_of(w: &Want) -> u64 {
    let row = match w {
        Want::InHand { row, .. } | Want::Doorstep { row, .. } | Want::Undrawn { row, .. } => row,
    };
    row.parcel.0
}

/// Width, height, depth of a look.
fn size(kit: &procgen::Kit, style: &ChainStyle, look: Look) -> [f32; 3] {
    match look {
        Look::Parcel(t) => t.size(kit),
        // a letter lies flat: tier width and height as its top
        Look::Letter => [kit.num("parcel.xs.w"), style.letter.thickness_m, kit.num("parcel.xs.h")],
    }
}

fn look_mesh(kit: &procgen::Kit, style: &ChainStyle, look: Look, variant: u64) -> procgen::Mesh {
    match look {
        Look::Parcel(t) => procgen::cargo::parcel(kit, variant, t, variant),
        Look::Letter => {
            let [w, h, d] = size(kit, style, look);
            let mut m = procgen::Mesh::new();
            m.cuboid([-w / 2.0, 0.0, -d / 2.0], [w / 2.0, h, d / 2.0], kit.color(&style.letter.color), true);
            m
        }
    }
}

/// Reads the source every `refresh_s` and rebuilds the picture when it changed.
fn refresh(world: &mut World) {
    let dt = world.resource::<Time>().delta_secs();
    let Some(mut chain) = world.remove_resource::<ChainView>() else { return };
    chain.since_s += dt;
    if chain.dirty || chain.since_s >= chain.style.refresh_s {
        chain.since_s = 0.0;
        let (next, queues) = wants(world, &mut chain);
        if chain.dirty || next != chain.wants || queues != chain.queues {
            rebuild(world, &mut chain, next, queues);
        }
        chain.dirty = false;
    }
    world.insert_resource(chain);
}

fn rebuild(world: &mut World, chain: &mut ChainView, next: Vec<Want>, queues: Vec<QueueSpot>) {
    let old: Vec<Entity> = chain.shown.drain(..).flat_map(|s| [Some(s.mesh), s.figure]).flatten().chain(chain.extras.drain(..)).collect();
    for e in old {
        if let Ok(e) = world.get_entity_mut(e) {
            e.despawn();
        }
    }
    let waiting = clip(&chain.style.clips.empty_stand).unwrap_or(anim::IDLE);
    for q in queues.iter().filter(|q| !q.holds) {
        let f = world
            .spawn((Figure { model: citizen_model(q.citizen, 1, Role::Walk) }, Motion { clip: waiting, time: 0.0 }, q.at, Visibility::default(), ChainPiece { parcel: 0 }))
            .id();
        chain.extras.push(f);
    }
    chain.queues = queues;
    let kit = world.resource::<CityView>().kit.clone();
    let ranges = world.resource::<WorldStyle>().view_ranges.clone();
    let material = match &chain.material {
        Some(m) => m.clone(),
        None => {
            let m = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { perceptual_roughness: chain.style.roughness, ..default() });
            chain.material = Some(m.clone());
            m
        }
    };
    let carry = clip(&chain.style.clips.carry_stand).unwrap_or(anim::IDLE);
    let letter = clip(&chain.style.clips.letter_stand).unwrap_or(carry);
    for want in &next {
        let (row, look) = match want {
            Want::InHand { row, look, .. } | Want::Doorstep { row, look, .. } => (row, *look),
            Want::Undrawn { .. } => continue,
        };
        let parcel = row.parcel.0;
        // four variants of the tape per tier, picked by the parcel id
        let variant = parcel % 4;
        let mesh = match chain.meshes.get(&(look, variant)) {
            Some(h) => h.clone(),
            None => {
                let m = super::streets::to_bevy(&look_mesh(&kit, &chain.style, look, variant), &kit);
                let h = world.resource_mut::<Assets<Mesh>>().add(m);
                chain.meshes.insert((look, variant), h.clone());
                h
            }
        };
        let class = match look {
            Look::Letter => &chain.style.classes.letters,
            Look::Parcel(_) => &chain.style.classes.parcels,
        };
        let tag = ranges.tag(class, viewrange::Step::Whole);
        let gone_m = ranges.span(class, viewrange::Step::Whole).map_or(0.0, |(_, gone)| gone);
        let mut e = world.spawn((Mesh3d(mesh), MeshMaterial3d(material.clone()), ChainPiece { parcel }, Visibility::default()));
        if let Some(tag) = tag {
            e.insert(tag);
        }
        let mesh_entity = e.id();
        let mut figure = None;
        match want {
            Want::Doorstep { at, .. } => {
                world.entity_mut(mesh_entity).insert(*at);
            }
            Want::InHand { holder, .. } => {
                let holder_entity = match holder {
                    Holder::Traveller(e) => *e,
                    Holder::Stage { citizen, at } => {
                        let f = world
                            .spawn((
                                Figure { model: citizen_model(*citizen, 1, Role::Carry) },
                                Motion { clip: if look == Look::Letter { letter } else { carry }, time: 0.0 },
                                *at,
                                Visibility::default(),
                                ChainPiece { parcel },
                            ))
                            .id();
                        figure = Some(f);
                        f
                    }
                };
                // a letter in one hand, XL and every parcel with both (Keith, 10.12.2026)
                let carried = if look == Look::Letter { Carried::in_right_hand(holder_entity) } else { Carried::by(holder_entity) };
                world.entity_mut(mesh_entity).insert((Transform::default(), carried));
            }
            Want::Undrawn { .. } => {}
        }
        chain.shown.push(Shown { parcel, mesh: mesh_entity, figure, gone_m });
    }
    chain.wants = next;
}

/// `world.chain`: what the chain view draws now.
pub fn report(world: &mut World) -> Option<Value> {
    let selection = follow::report(world);
    let chain = world.get_resource::<ChainView>()?;
    let eye = world
        .iter_entities()
        .find_map(|e| Some((e.get::<Camera>()?.is_active, e.get::<GlobalTransform>()?.translation())).filter(|(a, _)| *a).map(|(_, t)| t));
    let entry = |s: &Shown| -> Value {
        let at = world.get::<GlobalTransform>(s.mesh).map(|t| t.translation());
        // in the picture (frustum) and within the class's distance; the
        // visibility range fades by distance but leaves ViewVisibility set
        let distance = at.zip(eye).map(|(a, b)| a.distance(b));
        let drawn = world.get::<ViewVisibility>(s.mesh).is_some_and(|v| v.get()) && distance.is_some_and(|d| d <= s.gone_m);
        json!({
            "pos": at.map(|p| [p.x, p.y, p.z]),
            "distance_m": distance,
            "drawn": drawn,
        })
    };
    let shown: HashMap<u64, &Shown> = chain.shown.iter().map(|s| (s.parcel, s)).collect();
    let (mut in_hand, mut on_threshold, mut undrawn) = (Vec::new(), Vec::new(), Vec::new());
    for w in &chain.wants {
        let p = parcel_of(w);
        let base = |row: &ParcelRow| json!({"parcel": p, "tier": row.tier.as_str(), "state": row.state, "at": row.at, "service": row.service, "carrier": row.carrier});
        match w {
            Want::InHand { row, holder, .. } => {
                let mut v = base(row);
                if let Some(s) = shown.get(&p) {
                    merge(&mut v, entry(s));
                }
                let (stage, citizen) = match holder {
                    Holder::Stage { citizen, .. } => (true, Some(*citizen)),
                    Holder::Traveller(_) => (false, match row.at { Place::Citizen(c) => Some(u64::from(c.0)), _ => None }),
                };
                let letter = Look::of(row.tier.as_str()) == Some(Look::Letter);
                let clip = if letter { &chain.style.clips.letter_stand } else { &chain.style.clips.carry_stand };
                merge(&mut v, json!({"citizen": citizen, "stage_figure": stage, "clip": clip, "one_hand": letter}));
                in_hand.push(v);
            }
            Want::Doorstep { row, building, .. } => {
                let mut v = base(row);
                if let Some(s) = shown.get(&p) {
                    merge(&mut v, entry(s));
                }
                merge(&mut v, json!({"building": building}));
                on_threshold.push(v);
            }
            Want::Undrawn { row, reason } => {
                let mut v = base(row);
                merge(&mut v, json!({"reason": reason, "drawn": false}));
                undrawn.push(v);
            }
        }
    }
    let sites: Vec<&protocol::chain::SiteInfoView> = match &chain.source {
        Source::Fixture { data, .. } => data.sites.iter().collect(),
        Source::Game => Vec::new(),
    };
    let queues: Vec<Value> = sites
        .iter()
        .map(|site| {
            let id = site.site.map(|s| s.0);
            let places: Vec<Value> = chain
                .queues
                .iter()
                .filter(|q| Some(q.site) == id)
                .map(|q| json!({"place": q.place, "citizen": q.citizen, "holds": q.holds, "pos": [q.at.translation.x, q.at.translation.y, q.at.translation.z]}))
                .collect();
            json!({"site": id, "building": chain.queues.iter().find(|q| Some(q.site) == id).map(|q| q.building), "open": site.open, "waiting": site.queue.len(), "drawn": places.len(), "places": places})
        })
        .collect();
    let drawn = |l: &[Value]| l.iter().filter(|v| v["drawn"] == true).count();
    let mut out = chain.source_json();
    merge(&mut out, json!({
        "implemented": chain.implemented,
        "parcels": chain.wants.len(),
        "drawn": drawn(&in_hand) + drawn(&on_threshold),
        "entities": chain.shown.iter().map(|s| 1 + usize::from(s.figure.is_some())).sum::<usize>() + chain.extras.len(),
        "queues": queues,
        "in_hand": in_hand,
        "on_threshold": on_threshold,
        "undrawn": undrawn,
        "selection": selection,
    }));
    Some(out)
}

fn merge(into: &mut Value, from: Value) {
    if let (Value::Object(a), Value::Object(b)) = (into, from) {
        a.extend(b);
    }
}

/// `chain.fixture`: read a fixture or go back to the game.
pub fn set_fixture(world: &mut World, path: Option<PathBuf>) -> Result<Value, String> {
    let mut chain = world.get_resource_mut::<ChainView>().ok_or("chain.fixture needs the world view")?;
    chain.load(path.as_deref())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_style_checks_against_the_world_style() {
        let world = WorldStyle::builtin().expect("world style");
        let style = ChainStyle::builtin(&world.view_ranges).expect("chain style");
        assert!(clip(&style.clips.carry_walk).is_some());
    }
}
