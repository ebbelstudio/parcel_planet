//! Track C (Spur C), section S3: pickup and delivery tours: stop list, cargo space, driver, carrying.
//!
//! Owned by track C. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! A tour is event-driven: the state keeps the next tick at which each tour
//! or site has something to do (`wake`, `cutoffs`), and `step` looks only at
//! those. A tour between two such ticks costs nothing (C-88).
//!
//! Course of a delivery tour (station 11, main run 11):
//!
//! 1. At the cutoff (`tour_cutoff_minute`, local time of the site's city)
//!    every delivery site splits the addresses of the shipments in its store
//!    into one district per tour (vehicle with driver), orders the stops
//!    and packs the cargo space, last stop first (`cargo`, `district`).
//! 2. `tour.started`: the loaded shipments go into the vehicle, state
//!    `out_for_delivery`; what does not fit stays in the store.
//! 3. Drive to each stop (street time), work the stop (`timing::plan`),
//!    `tour.stop_done`; the outcome of each shipment is decided at arrival:
//!    letter into the house mailbox, parcel handed over if the recipient is
//!    at home, else on the doorstep (`delivery`), a valuable back; a
//!    business takes parcels at its ramp in the operator hours.
//! 4. Back at the site: what is left goes into the store, `tour.ended`.
//!
//! Until track B has driver posts (interim, see `drivers`): the drivers are
//! the post holders of the site whose shift runs now. Vehicles get a home
//! site from `assign_vehicles` (C owns the fleet's delivery vehicles).

pub mod cargo;
pub mod district;
pub mod timing;

use super::parcel;
use super::site;
use super::{Cx, Out};
use crate::citizens::State as CitizenState;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::{QueryError, arg_u64};
use crate::world::WorldPos;
use content::ShipmentKind;
use protocol::chain::{
    DeliveryKind, ParcelStatus, PartyKind, Place, SiteRole, StepRow, StopStep, TourEndReason, TourInfoView,
    TourKind, TourStop, TourStopRow,
};
use protocol::{
    BuildingId, Cause, CitizenId, Event, EventId, FirmId, ParcelId, Reject, RejectCode, SiteId,
    Tick, TourId, TravelMode, VehicleId,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use timing::{Carried, Door, Handling, Step, StopWork};

/// Save format of this track's state. Raise it by one whenever
/// `TourState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// Rule names in `Cause::Rule` of this track.
const RULE_CUTOFF: &str = "tour.cutoff";

/// State of track C. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TourState {
    next_tour: u32,
    /// Running tours and the tours that ended since the last day change.
    tours: BTreeMap<TourId, Tour>,
    /// Next tick at which a running tour acts.
    wake: BTreeSet<(Tick, TourId)>,
    /// Next cutoff of every site, as (tick, site) and by site.
    cutoffs: BTreeSet<(Tick, SiteId)>,
    cutoff_of: BTreeMap<SiteId, Tick>,
    /// Home site of each vehicle the fleet gave one.
    home: BTreeMap<VehicleId, SiteId>,
    /// Number of vehicles in the game at the last assignment.
    fleet_seen: u32,
}

/// Where a tour is in its course.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Leg {
    /// Driving to stop `next_stop`.
    Driving,
    /// Working at stop `next_stop`.
    AtStop,
    /// Driving back to the site.
    Returning,
    Ended,
}

/// One tour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tour {
    pub id: TourId,
    pub firm: FirmId,
    pub site: SiteId,
    pub kind: TourKind,
    pub district: u16,
    pub vehicle: VehicleId,
    pub driver: CitizenId,
    pub started: Tick,
    /// End of the driver's shift: no new stop that would end after it.
    pub shift_end: Tick,
    /// Shipments are in tour order in the cargo space (C-17).
    pub sorted: bool,
    pub stops: Vec<Stop>,
    pub next_stop: u16,
    pub leg: Leg,
    /// Shipments of the district that did not fit (C-13).
    pub left_behind: Vec<ParcelId>,
    /// Stops left out at the end of the shift (C-20).
    pub missed: u16,
    pub ended: Option<(Tick, TourEndReason)>,
}

/// A stop of a tour.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stop {
    pub at: TourStop,
    /// Shipments for this stop that are in the vehicle.
    pub parcels: Vec<ParcelId>,
    pub arrive: Option<Tick>,
    pub done: Option<Tick>,
    /// Steps of the stop with their street milliseconds (C-29).
    pub steps: Vec<(Step, u64)>,
    pub counts: StopCounts,
}

/// Outcome of a stop per kind (C-52).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StopCounts {
    pub handed_over: u32,
    pub mailbox: u32,
    pub ramp: u32,
    pub dropped: u32,
    pub back: u32,
}

impl StopCounts {
    pub fn total(&self) -> u32 {
        self.handed_over + self.mailbox + self.ramp + self.dropped + self.back
    }

    /// The counts as the contract reports them (`tour.stop_done`).
    pub fn report(&self) -> protocol::chain::StopCounts {
        let n = |v: u32| u16::try_from(v).unwrap_or(u16::MAX);
        protocol::chain::StopCounts {
            handed_over: n(self.handed_over + self.ramp),
            mailbox: n(self.mailbox),
            doorstep: n(self.dropped),
            returned_to_store: n(self.back),
            ..Default::default()
        }
    }
}

impl TourState {
    pub fn get(&self, id: TourId) -> Option<&Tour> {
        self.tours.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Tour> {
        self.tours.values()
    }

    /// Tours not yet ended.
    pub fn running(&self) -> impl Iterator<Item = &Tour> {
        self.tours.values().filter(|t| t.ended.is_none())
    }
}

/// True if the citizen drives a tour now (track B: not free for a post).
pub fn driver_busy(g: &Game, citizen: CitizenId) -> bool {
    g.state.chain.tour.running().any(|t| t.driver == citizen)
}

fn vehicle_busy(g: &Game, vehicle: VehicleId) -> bool {
    g.state.chain.tour.running().any(|t| t.vehicle == vehicle)
}

// ----- tick -----

/// Every tick: cutoffs that are due, then tours that are due.
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    schedule_new_sites(g, tick);
    // a vehicle was bought or sold: give it its home site at once, so the
    // site gets its driver posts (track B) before the first cutoff
    let fleet = g.state.vehicles.len() as u32;
    if fleet != g.state.chain.tour.fleet_seen {
        g.state.chain.tour.fleet_seen = fleet;
        let cause = Cause::Rule {
            rule: "tour.fleet".into(),
        };
        for f in 0..g.state.firms.len() as u32 {
            assign_vehicles(g, FirmId(f), &cause, out);
        }
    }
    while let Some(&(at, site)) = g.state.chain.tour.cutoffs.first() {
        if at > tick {
            break;
        }
        let st = &mut g.state.chain.tour;
        st.cutoffs.remove(&(at, site));
        st.cutoff_of.remove(&site);
        if site::site(g, site).is_some() {
            dispatch(g, out, site, tick);
            schedule_cutoff(g, site, Tick(tick.0 + 1));
        }
    }
    while let Some(&(at, id)) = g.state.chain.tour.wake.first() {
        if at > tick {
            break;
        }
        g.state.chain.tour.wake.remove(&(at, id));
        act(g, out, id, tick);
    }
}

/// Give every site that has no cutoff yet its next one. Sites are few
/// (one per branch of a firm), so this look is cheap.
fn schedule_new_sites(g: &mut Game, tick: Tick) {
    if g.state.chain.site.sites.len() == g.state.chain.tour.cutoff_of.len() {
        return;
    }
    let new: Vec<SiteId> = g
        .state
        .chain
        .site
        .sites
        .keys()
        .filter(|s| !g.state.chain.tour.cutoff_of.contains_key(s))
        .copied()
        .collect();
    for s in new {
        schedule_cutoff(g, s, tick);
    }
    // closed sites: drop their cutoffs at once so the counts stay equal
    let gone: Vec<SiteId> = g
        .state
        .chain
        .tour
        .cutoff_of
        .keys()
        .filter(|s| site::site(g, **s).is_none())
        .copied()
        .collect();
    for s in gone {
        let st = &mut g.state.chain.tour;
        if let Some(t) = st.cutoff_of.remove(&s) {
            st.cutoffs.remove(&(t, s));
        }
    }
}

/// Next cutoff of a site at or after `from` (local time of its city).
fn schedule_cutoff(g: &mut Game, site: SiteId, from: Tick) {
    let Some(city) = site::city_of(g, site) else {
        return;
    };
    let minute = u64::from(g.content.chain.delivery.tour_cutoff_minute);
    let day = g.local.day(city.index(), from);
    let mut at = g.local.at(&g.rules.clock, city.index(), day, minute);
    if at < from {
        at = g.local.at(&g.rules.clock, city.index(), day + 1, minute);
    }
    let st = &mut g.state.chain.tour;
    st.cutoffs.insert((at, site));
    st.cutoff_of.insert(site, at);
}

/// At the start of each day: forget tours that ended before it.
pub(crate) fn start_day(g: &mut Game, tick: Tick, _day_event: EventId, _out: &mut Out) {
    let keep = tick.0.saturating_sub(g.rules.clock.ticks_per_day);
    g.state
        .chain
        .tour
        .tours
        .retain(|_, t| t.ended.is_none_or(|(at, _)| at.0 >= keep));
}

// ----- building the tours (C-01 to C-06) -----

/// Position of a stop.
fn stop_pos(g: &Game, stop: TourStop) -> Option<WorldPos> {
    match stop {
        TourStop::Building(b) => g.state.buildings.get(b.index()).map(|b| b.pos),
        TourStop::Site(s) => site::position(g, s),
    }
}

/// Free vehicles of a delivery site, in id order.
fn vehicles(g: &Game, site_id: SiteId) -> Vec<VehicleId> {
    g.state
        .chain
        .tour
        .home
        .iter()
        .filter(|(v, s)| **s == site_id && !vehicle_busy(g, **v))
        .map(|(v, _)| *v)
        .collect()
}

/// The fleet gives every vehicle of a firm a home site: a vehicle without
/// one (new, or its site closed) goes to the firm's site with a loading
/// point that has the fewest vehicles, the lowest id first; then every
/// site of the firm learns its number (`site::set_delivery_vehicles`).
/// Interim until the fleet thread has a command for it.
fn assign_vehicles(g: &mut Game, firm: FirmId, cause: &Cause, out: &mut Out) {
    let docks: Vec<SiteId> = site::sites_of(g, firm)
        .filter(|s| s.contents.loading && !s.closing)
        .map(|s| s.id)
        .collect();
    let st = &mut g.state.chain.tour;
    let owned: Vec<VehicleId> = g.state.firms[firm.index()].vehicles.clone();
    st.home.retain(|v, s| !owned.contains(v) || docks.contains(s));
    if docks.is_empty() {
        return;
    }
    for v in owned {
        if st.home.contains_key(&v) {
            continue;
        }
        let fewest = docks
            .iter()
            .min_by_key(|d| st.home.values().filter(|s| s == d).count())
            .copied()
            .expect("docks");
        st.home.insert(v, fewest);
    }
    let all: Vec<SiteId> = site::sites_of(g, firm).map(|s| s.id).collect();
    for s in all {
        let n = g.state.chain.tour.home.values().filter(|h| **h == s).count();
        let n = u16::try_from(n).unwrap_or(u16::MAX);
        let before = site::site(g, s).map_or(0, |x| x.contents.delivery_vehicles);
        if n != before {
            site::set_delivery_vehicles(g, s, n, cause, out);
        }
    }
}

/// Drivers of a site on shift at `tick` and not on a tour, with the end
/// of their shift (track B's driver posts, C-18, C-19).
fn drivers(g: &Game, site_id: SiteId, tick: Tick) -> Vec<(CitizenId, Tick)> {
    super::staff::drivers_on_shift(g, site_id, tick)
        .into_iter()
        .filter(|c| !driver_busy(g, *c))
        .filter_map(|c| Some((c, super::staff::shift_end(g, site_id, c, tick)?)))
        .collect()
}

/// Shipments a delivery site sends out today: in its store, carried by its
/// firm, for an address in its city, not waiting for collection.
fn to_deliver(g: &Game, site_id: SiteId) -> Vec<ParcelId> {
    let Some(s) = site::site(g, site_id) else {
        return Vec::new();
    };
    let (firm, city) = (s.firm, s.city);
    super::counter::store(g, site_id)
        .iter()
        .filter_map(|id| g.state.chain.parcel.get(*id))
        .filter(|p| p.carrier == firm)
        .filter(|p| {
            matches!(
                p.state,
                ParcelStatus::Accepted | ParcelStatus::InTransit | ParcelStatus::OutForDelivery
            )
        })
        .filter(|p| {
            g.state
                .buildings
                .get(p.recipient.address.index())
                .is_some_and(|b| b.city == city)
        })
        .filter(|p| !g.state.chain.counter.pickups.contains_key(&p.id))
        .map(|p| p.id)
        .collect()
}

/// The cutoff of a site: build and start its delivery tours.
fn dispatch(g: &mut Game, out: &mut Out, site_id: SiteId, tick: Tick) {
    let firm = site::site(g, site_id).expect("open").firm;
    let cause = Cause::Rule {
        rule: RULE_CUTOFF.into(),
    };
    assign_vehicles(g, firm, &cause, out);
    if !site::has_role(g, site_id, SiteRole::Delivery) {
        return;
    }
    let Some(origin) = site::position(g, site_id) else {
        return;
    };
    for v in vehicles(g, site_id) {
        let left: Vec<ParcelId> = g.state.chain.parcel.at(Place::Vehicle(v)).map(|p| p.id).collect();
        if !left.is_empty() {
            put_away(g, site_id, firm, &left, &[], &cause);
        }
    }
    let parcels = to_deliver(g, site_id);
    if parcels.is_empty() {
        return; // C-06: no tour without shipments
    }
    let vans = vehicles(g, site_id);
    let crew = drivers(g, site_id, tick);
    let n = vans.len().min(crew.len());
    if n == 0 {
        // C-19: the shipments stay in the store
        let reason = if vans.is_empty() {
            protocol::chain::TourHoldReason::NoVehicle
        } else {
            protocol::chain::TourHoldReason::NoDriver
        };
        out.push((
            cause,
            Event::TourHeld {
                site: site_id,
                district: 0,
                reason,
            },
        ));
        return;
    }
    // addresses of the shipments, one per building
    let mut by_building: BTreeMap<BuildingId, Vec<ParcelId>> = BTreeMap::new();
    for p in &parcels {
        let b = g.state.chain.parcel.get(*p).expect("listed").recipient.address;
        by_building.entry(b).or_default().push(*p);
    }
    let addresses: Vec<district::Address> = by_building
        .keys()
        .filter_map(|b| {
            let pos = g.state.buildings.get(b.index())?.pos;
            (pos.face == origin.face).then_some(district::Address {
                building: *b,
                x_m: pos.x_m,
                y_m: pos.y_m,
            })
        })
        .collect();
    let slices = district::split(origin.x_m, origin.y_m, &addresses, n as u16);
    for (d, ((vehicle, (driver, end)), _)) in vans.iter().zip(crew.iter()).zip(0..n).enumerate() {
        let mine: Vec<district::Address> = addresses
            .iter()
            .zip(&slices)
            .filter(|(_, s)| usize::from(**s) == d)
            .map(|(a, _)| *a)
            .collect();
        if mine.is_empty() {
            continue;
        }
        let order = district::order(origin.x_m, origin.y_m, &mine);
        let stops: Vec<(TourStop, Vec<ParcelId>)> = order
            .iter()
            .map(|b| (TourStop::Building(*b), by_building[b].clone()))
            .collect();
        start_tour(g, out, site_id, d as u16, *vehicle, *driver, *end, stops, tick);
    }
}

/// Pack and start one tour.
#[allow(clippy::too_many_arguments)]
fn start_tour(
    g: &mut Game,
    out: &mut Out,
    site_id: SiteId,
    district: u16,
    vehicle: VehicleId,
    driver: CitizenId,
    shift_end: Tick,
    stops: Vec<(TourStop, Vec<ParcelId>)>,
    tick: Tick,
) {
    let firm = site::site(g, site_id).expect("site").firm;
    let model = &g.state.vehicles[vehicle.index()].model;
    let Some(dims) = g.content.vehicles.get(model).map(cargo::space_dims) else {
        return;
    };
    // last stop first into the cargo space
    let items: Vec<cargo::Item> = stops
        .iter()
        .rev()
        .flat_map(|(_, ps)| ps.iter())
        .map(|p| cargo::Item {
            parcel: *p,
            tier: g.state.chain.parcel.get(*p).expect("listed").tier.clone(),
        })
        .collect();
    let load = cargo::load(&g.content, dims, &items);
    let loaded: BTreeSet<ParcelId> = load.loaded().collect();
    let stops: Vec<Stop> = stops
        .into_iter()
        .map(|(at, ps)| Stop {
            at,
            parcels: ps.into_iter().filter(|p| loaded.contains(p)).collect(),
            arrive: None,
            done: None,
            steps: Vec::new(),
            counts: StopCounts::default(),
        })
        .filter(|s| !s.parcels.is_empty())
        .collect();
    if stops.is_empty() {
        return;
    }
    let st = &mut g.state.chain.tour;
    let id = TourId(st.next_tour);
    st.next_tour += 1;
    let loaded: Vec<ParcelId> = stops.iter().flat_map(|s| s.parcels.iter().copied()).collect();
    let cause = Cause::Rule {
        rule: RULE_CUTOFF.into(),
    };
    // out of the store list of track B; one event for the whole load below
    let mut sink = Out::new();
    let taken = super::counter::take(g, &mut sink, &cause, site_id, &loaded, Place::Vehicle(vehicle), firm, |p| {
        Event::ParcelCollected {
            parcel: p,
            at: Place::Vehicle(vehicle),
            carrier: firm,
            tour: id,
        }
    });
    if taken.len() != loaded.len() {
        return; // cannot happen: every shipment was read from the store
    }
    let moved = parcel::move_parcels(
        g,
        out,
        cause,
        &loaded,
        Place::Vehicle(vehicle),
        firm,
        ParcelStatus::OutForDelivery,
        Event::TourStarted {
            tour: id,
            vehicle,
            driver,
        },
    );
    if moved.is_err() {
        return;
    }
    let mut tour = Tour {
        id,
        firm,
        site: site_id,
        kind: TourKind::Delivery,
        district,
        vehicle,
        driver,
        started: tick,
        shift_end,
        sorted: true,
        stops,
        next_stop: 0,
        leg: Leg::Driving,
        left_behind: load.left_behind,
        missed: 0,
        ended: None,
    };
    let next = drive_on(g, &mut tour, tick);
    g.state.chain.tour.tours.insert(id, tour);
    g.state.chain.tour.wake.insert((next, id));
}

// ----- driving and stops -----

fn ticks(g: &Game, street_ms: u64) -> u64 {
    let slow = u64::from(g.content.chain.delivery.stop_slowdown);
    timing::to_ticks(street_ms, slow, g.rules.tick_ms)
}

fn drive_ticks(g: &Game, from: Option<WorldPos>, to: Option<WorldPos>) -> u64 {
    match (from, to) {
        (Some(a), Some(b)) => g.rules.travel_ticks(a.manhattan_m(b), TravelMode::Car),
        _ => 1,
    }
}

/// Where the vehicle is when it leaves for its next leg: the last stop it
/// worked, else the site.
fn here(g: &Game, t: &Tour) -> Option<WorldPos> {
    match t.next_stop.checked_sub(1) {
        Some(i) => stop_pos(g, t.stops[usize::from(i)].at),
        None => site::position(g, t.site),
    }
}

/// Leave for the next stop, or for home when none is left or the shift
/// would end before the stop and the way back (C-20). Returns the tick of
/// the next action.
fn drive_on(g: &Game, t: &mut Tour, now: Tick) -> Tick {
    let from = here(g, t);
    let home = site::position(g, t.site);
    if let Some(stop) = t.stops.get(usize::from(t.next_stop)) {
        let to = stop_pos(g, stop.at);
        let arrive = now.0 + drive_ticks(g, from, to);
        let work = ticks(g, timing::total(&stop_plan(g, t, usize::from(t.next_stop), now, Some(Handling::HandOver))));
        let back = arrive + work + drive_ticks(g, to, home);
        if back <= t.shift_end.0 {
            t.leg = Leg::Driving;
            return Tick(arrive);
        }
        t.missed = (t.stops.len() - usize::from(t.next_stop)) as u16;
    }
    t.leg = Leg::Returning;
    Tick(now.0 + drive_ticks(g, from, home))
}

/// Act on a tour whose wake tick has come.
fn act(g: &mut Game, out: &mut Out, id: TourId, now: Tick) {
    let Some(mut t) = g.state.chain.tour.tours.remove(&id) else {
        return;
    };
    let next = match t.leg {
        Leg::Driving => Some(arrive(g, out, &mut t, now)),
        Leg::AtStop => {
            finish_stop(g, out, &mut t, now);
            Some(drive_on(g, &mut t, now))
        }
        Leg::Returning => {
            end_tour(g, out, &mut t, now);
            None
        }
        Leg::Ended => None,
    };
    if let Some(at) = next {
        g.state.chain.tour.wake.insert((Tick(at.0.max(now.0 + 1)), id));
    }
    g.state.chain.tour.tours.insert(id, t);
}

/// What happens to one parcel at its stop, decided at arrival (C-42 to
/// C-49); letters always go into the house mailbox (C-41).
fn handling(g: &Game, p: &protocol::chain::Parcel, now: Tick) -> Handling {
    let d = &g.content.chain.delivery;
    match p.recipient.kind {
        PartyKind::Citizen(c) => {
            let i = c.index();
            let cz = &g.state.citizens;
            let home = cz.home.get(i).copied();
            let at_home = CitizenState::from_u8(cz.state[i]) == CitizenState::AtHome
                && Some(cz.location[i]) == home;
            if at_home {
                Handling::HandOver
            } else if p.add_ons.contains(&d.valuable_add_on) {
                Handling::CarryBack
            } else {
                Handling::Drop
            }
        }
        PartyKind::Business | PartyKind::Authority => {
            let city = g.state.buildings[p.recipient.address.index()].city;
            if site::hours_cover(g, city, &site::rules(g).operator_hours, now) {
                Handling::Ramp
            } else {
                Handling::CarryBack
            }
        }
    }
}

fn is_letter(g: &Game, p: &protocol::chain::Parcel) -> bool {
    g.content
        .parcel_tiers
        .get(&p.tier)
        .is_some_and(|t| t.kind == ShipmentKind::Letter)
}

/// Arrival at a stop: plan its steps. Returns the tick it is done.
fn arrive(g: &mut Game, _out: &mut Out, t: &mut Tour, now: Tick) -> Tick {
    let i = usize::from(t.next_stop);
    let steps = stop_plan(g, t, i, now, None);
    let done = Tick(now.0 + ticks(g, timing::total(&steps)).max(1));
    let stop = &mut t.stops[i];
    stop.arrive = Some(now);
    stop.steps = steps;
    t.leg = Leg::AtStop;
    done
}

/// Steps of stop `i` with the outcome of each shipment at `now`, or, for
/// an estimate before arrival, with every parcel handed over.
fn stop_plan(g: &Game, t: &Tour, i: usize, now: Tick, assume: Option<Handling>) -> Vec<(Step, u64)> {
    let d = &g.content.chain.delivery;
    let traffic = &g.content.balance.traffic;
    let mut work = StopWork {
        walk_dm: d.times.curb_walk_dm,
        sorted: t.sorted,
        door: Door::NoRing,
        letters: 0,
        parcels: Vec::new(),
        roll_cage: false,
        postbox: false,
        alight_ms: traffic.alight_ms,
        board_ms: traffic.board_ms,
    };
    let mut nobody = false;
    for pid in &t.stops[i].parcels {
        let Some(p) = g.state.chain.parcel.get(*pid) else { continue };
        if p.at != Place::Vehicle(t.vehicle) {
            continue;
        }
        if is_letter(g, p) {
            work.letters += 1;
            continue;
        }
        let h = assume.unwrap_or_else(|| handling(g, p, now));
        if h == Handling::Drop || h == Handling::CarryBack {
            nobody |= matches!(p.recipient.kind, PartyKind::Citizen(_));
        }
        if h == Handling::HandOver {
            work.door = Door::Opens;
        }
        let tier = g.content.parcel_tiers.get(&p.tier);
        work.parcels.push(Carried {
            cells: tier.map_or(1, |t| cargo::tier_dims(t).volume()),
            grams: tier.map_or(0, |t| t.max_weight_g),
            handling: h,
        });
    }
    if work.door == Door::NoRing && nobody {
        work.door = Door::NobodyHome;
    }
    timing::plan(&work, &d.times, &d.carry)
}

/// End of the work at a stop: every shipment gets its outcome, then
/// `tour.stop_done` (C-52).
fn finish_stop(g: &mut Game, out: &mut Out, t: &mut Tour, now: Tick) {
    let i = usize::from(t.next_stop);
    let arrived = t.stops[i].arrive.unwrap_or(now);
    let cause = Cause::Rule {
        rule: format!("tour.{}.stop.{i}", t.id.0),
    };
    let mut counts = StopCounts::default();
    for pid in t.stops[i].parcels.clone() {
        let Some(p) = g.state.chain.parcel.get(pid) else { continue };
        if p.at != Place::Vehicle(t.vehicle) {
            continue;
        }
        let address = p.recipient.address;
        let outcome = if is_letter(g, p) {
            Some((Place::HouseMailbox(address), DeliveryKind::HouseMailbox))
        } else {
            match handling(g, p, arrived) {
                Handling::HandOver => match p.recipient.kind {
                    PartyKind::Citizen(c) => Some((Place::Citizen(c), DeliveryKind::HandedOver)),
                    _ => Some((Place::Doorstep(address), DeliveryKind::Ramp)),
                },
                Handling::Ramp => Some((Place::Doorstep(address), DeliveryKind::Ramp)),
                Handling::Drop => {
                    let ok = parcel::move_parcel(
                        g,
                        out,
                        cause.clone(),
                        pid,
                        Place::Doorstep(address),
                        t.firm,
                        ParcelStatus::OutForDelivery,
                        Event::ParcelDropped {
                            parcel: pid,
                            at: Place::Doorstep(address),
                            carrier: t.firm,
                        },
                    )
                    .is_ok();
                    if ok {
                        super::delivery::dropped(g, out, pid, address, t.driver, now);
                        counts.dropped += 1;
                    }
                    None
                }
                _ => {
                    counts.back += 1;
                    None
                }
            }
        };
        if let Some((to, kind)) = outcome {
            let delivered = parcel::next_event_id(g, out);
            let ok = parcel::move_parcel(
                g,
                out,
                cause.clone(),
                pid,
                to,
                t.firm,
                ParcelStatus::Delivered,
                Event::ParcelDelivered {
                    parcel: pid,
                    at: to,
                    carrier: t.firm,
                    kind,
                },
            )
            .is_ok();
            if ok {
                match kind {
                    DeliveryKind::HouseMailbox => counts.mailbox += 1,
                    DeliveryKind::Ramp => counts.ramp += 1,
                    _ => counts.handed_over += 1,
                }
                super::delivery::delivered(g, out, Cause::Event { id: delivered }, pid, kind, false);
            }
        }
    }
    let stop = &mut t.stops[i];
    stop.done = Some(now);
    stop.counts = counts;
    out.push((
        cause,
        Event::TourStopDone {
            tour: t.id,
            stop: t.next_stop,
            parcels: counts.total() - counts.back,
            outcome: protocol::chain::StopOutcome::Served,
            counts: counts.report(),
        },
    ));
    t.next_stop += 1;
}

/// Back at the site: what is still in the vehicle goes into the store
/// (C-39, C-11), `tour.ended` with what was left over.
fn end_tour(g: &mut Game, out: &mut Out, t: &mut Tour, now: Tick) {
    let back: Vec<ParcelId> = g
        .state
        .chain
        .parcel
        .at(Place::Vehicle(t.vehicle))
        .map(|p| p.id)
        .collect();
    let left_over = (back.len() + t.left_behind.len()) as u32;
    let reason = if t.missed > 0 {
        TourEndReason::ShiftEnd
    } else {
        TourEndReason::Done
    };
    let cause = Cause::Rule {
        rule: format!("tour.{}.home", t.id.0),
    };
    out.push((
        cause.clone(),
        Event::TourEnded {
            tour: t.id,
            left_over,
            reason,
            missed_stops: t.missed,
        },
    ));
    // C-46: a valuable whose stop was worked waits for its recipient
    let valuable = &g.content.chain.delivery.valuable_add_on;
    let waiting: Vec<ParcelId> = back
        .iter()
        .copied()
        .filter(|p| {
            g.state.chain.parcel.get(*p).is_some_and(|x| x.add_ons.contains(valuable))
                && t.stops.iter().any(|s| s.done.is_some() && s.parcels.contains(p))
        })
        .collect();
    put_away(g, t.site, t.firm, &back, &waiting, &cause);
    t.leg = Leg::Ended;
    t.ended = Some((now, reason));
}

/// Shipments in a vehicle back at its site go into the store (track B's
/// store list, C-11, C-39); a valuable nobody took waits there for its
/// recipient (C-46). The stations carry `cause`; the one event is the
/// caller's. What finds no room stays in the vehicle and is put away at
/// the next cutoff.
fn put_away(g: &mut Game, site_id: SiteId, firm: FirmId, parcels: &[ParcelId], waiting: &[ParcelId], cause: &Cause) {
    let mut sink = Out::new();
    for &p in parcels {
        let Some(x) = g.state.chain.parcel.get(p) else { continue };
        let event = Event::ParcelReturned {
            parcel: p,
            at: Place::Store(site_id),
            carrier: firm,
        };
        let result = match (waiting.contains(&p), x.recipient.kind) {
            (true, PartyKind::Citizen(c)) => {
                super::counter::put_for_pickup(g, &mut sink, cause.clone(), p, site_id, c, event).map(|_| ())
            }
            _ => super::counter::put_back(g, &mut sink, cause.clone(), p, site_id, event),
        };
        let _ = result; // no room: stays in the vehicle until the next cutoff
    }
}

// ----- self-checks -----

/// Self-checks of this track (codes in `crate::invariants::RULES`):
/// `tour.cargo_fits` (C-15): what a running tour's vehicle holds fits its
/// cargo space; `tour.one_at_a_time` (C-21): no driver and no vehicle in
/// two running tours.
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let mut drivers = BTreeSet::new();
    let mut vans = BTreeSet::new();
    for t in g.state.chain.tour.running() {
        if !drivers.insert(t.driver) || !vans.insert(t.vehicle) {
            out.push(violation(
                g,
                "E-SIM-0142",
                "tour.one_at_a_time",
                format!("driver {} or vehicle {} in two tours", t.driver.0, t.vehicle.0),
            ));
        }
        let model = &g.state.vehicles[t.vehicle.index()].model;
        let Some(dims) = g.content.vehicles.get(model).map(cargo::space_dims) else {
            continue;
        };
        let items: Vec<cargo::Item> = g
            .state
            .chain
            .parcel
            .at(Place::Vehicle(t.vehicle))
            .map(|p| cargo::Item {
                parcel: p.id,
                tier: p.tier.clone(),
            })
            .collect();
        let load = cargo::load(&g.content, dims, &items);
        if !load.left_behind.is_empty() {
            out.push(violation(
                g,
                "E-SIM-0141",
                "tour.cargo_fits",
                format!(
                    "vehicle {} of tour {} holds {} shipments, {} do not fit",
                    t.vehicle.0,
                    t.id.0,
                    items.len(),
                    load.left_behind.len()
                ),
            ));
        }
    }
}

fn violation(g: &Game, code: &'static str, rule: &'static str, message: String) -> InvariantViolation {
    InvariantViolation {
        code,
        rule,
        tick: g.state.tick.0,
        message,
    }
}

// ----- command and query -----

/// `route.set`: a new order of the stops not yet reached (C-07 to C-11).
/// The stops must be the same set as before; codes for unknown, doubled
/// and done stops come with the contract of track 0 (until then
/// `command.not_implemented` with the planned code in `why`).
pub(crate) fn cmd_route_set(
    g: &mut Game,
    cx: &mut Cx,
    id: TourId,
    stops: &[TourStop],
) -> Result<(), Reject> {
    let Some(t) = g.state.chain.tour.tours.get(&id).filter(|t| t.ended.is_none()) else {
        return Err(Reject::new(RejectCode::UnknownTour).arg("tour", i64::from(id.0)));
    };
    if t.firm != cx.firm {
        return Err(Reject::new(RejectCode::NotOwner).arg("tour", i64::from(id.0)));
    }
    let planned = |why: &str| Reject::new(RejectCode::NotImplemented).arg("why", why);
    // the stop driven to or worked keeps its place
    let busy = matches!(t.leg, Leg::AtStop | Leg::Driving);
    let first_open = (usize::from(t.next_stop) + usize::from(busy)).min(t.stops.len());
    let (done, open) = t.stops.split_at(first_open);
    let mut seen = BTreeSet::new();
    for s in stops {
        if !seen.insert(*s) {
            return Err(planned("route.set.duplicate_stop"));
        }
        if done.iter().any(|d| d.at == *s) {
            return Err(planned("route.set.stop_done"));
        }
        if !open.iter().any(|o| o.at == *s) {
            return Err(planned("route.set.unknown_stop"));
        }
    }
    // stops left out stay in the vehicle and come back (C-11)
    let mut new_open: Vec<Stop> = stops
        .iter()
        .map(|s| open.iter().find(|o| o.at == *s).expect("checked").clone())
        .collect();
    let mut all = done.to_vec();
    all.append(&mut new_open);
    let count = all.len() as u16;
    let t = g.state.chain.tour.tours.get_mut(&id).expect("checked");
    t.stops = all;
    cx.emit(Event::RouteChanged { tour: id, stops: count });
    Ok(())
}

/// `query.tour.info` (C-93: another firm sees the vehicle and the stop it
/// is at, not the list and not the shipments). Fields beyond
/// `TourInfoView` for the owner: `leg`, `started`, `shift_end`, `missed`,
/// `ended`.
pub(crate) fn query_tour_info(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let Ok(id) = u32::try_from(arg_u64(args, "tour")?).map(TourId) else {
        return Err(QueryError::InvalidArgument {
            name: "tour".into(),
            message: "too large".into(),
        });
    };
    let Some(t) = g.state.chain.tour.get(id) else {
        return Ok(serde_json::to_value(TourInfoView {
            implemented: true,
            ..TourInfoView::default()
        })
        .expect("views serialize"));
    };
    let viewer = args.get("viewer").and_then(Value::as_u64);
    let own = viewer.is_none_or(|v| v == u64::from(t.firm.0));
    let rows = stop_rows(g, t);
    let now = g.state.tick;
    let step = (t.leg == Leg::AtStop)
        .then(|| rows.get(usize::from(t.next_stop)))
        .flatten()
        .and_then(|r| r.steps.iter().find(|s| s.begin <= now && now < s.end).map(|s| s.step));
    if !own {
        // another firm sees the vehicle, where it is and what the driver does (C-93)
        return Ok(serde_json::to_value(TourInfoView {
            implemented: true,
            tour: Some(t.id),
            vehicle: Some(t.vehicle),
            next_stop: t.next_stop,
            step,
            ..TourInfoView::default()
        })
        .expect("views serialize"));
    }
    let view = TourInfoView {
        implemented: true,
        tour: Some(t.id),
        site: Some(t.site),
        district: Some(t.district),
        kind: Some(t.kind),
        vehicle: Some(t.vehicle),
        driver: Some(t.driver),
        stops: t.stops.iter().map(|s| s.at).collect(),
        next_stop: t.next_stop,
        step,
        parcels: g.state.chain.parcel.at(Place::Vehicle(t.vehicle)).count() as u32,
        left_behind: t.left_behind.clone(),
        rows,
    };
    let mut v = serde_json::to_value(view).expect("views serialize");
    let extra = json!({
        "leg": t.leg,
        "started": t.started,
        "shift_end": t.shift_end,
        "missed": t.missed,
        "ended": t.ended,
    });
    if let (Some(o), Value::Object(e)) = (v.as_object_mut(), extra) {
        o.extend(e);
    }
    Ok(v)
}

/// The contract's step for one of the finer steps of the stop plan.
fn contract_step(s: Step) -> StopStep {
    match s {
        Step::Alight => StopStep::Alight,
        Step::CargoDoorOpen | Step::Search | Step::Load => StopStep::DoorOpen,
        Step::WalkThere | Step::WalkBack => StopStep::Walk,
        Step::Ring => StopStep::Ring,
        Step::DoorWait => StopStep::Wait,
        Step::HandOver | Step::Ramp | Step::RollCage | Step::Locker | Step::Counter => StopStep::HandOver,
        Step::Drop => StopStep::Drop,
        Step::Mailbox | Step::PostboxEmpty => StopStep::Mailbox,
        Step::CargoDoorClose => StopStep::DoorClose,
        Step::Board => StopStep::Board,
    }
}

/// Stops reached so far with their steps on the clock; neighbouring
/// steps that the contract names alike are one row.
fn stop_rows(g: &Game, t: &Tour) -> Vec<TourStopRow> {
    let mut rows = Vec::new();
    for (i, s) in t.stops.iter().enumerate() {
        let Some(begin) = s.arrive else { continue };
        let mut at = begin;
        let mut steps: Vec<StepRow> = Vec::new();
        for (step, ms) in &s.steps {
            let end = Tick(at.0 + ticks(g, *ms));
            let step = contract_step(*step);
            match steps.last_mut() {
                Some(last) if last.step == step => last.end = end,
                _ => steps.push(StepRow { step, begin: at, end }),
            }
            at = end;
        }
        rows.push(TourStopRow {
            stop: i as u16,
            parcels: s.parcels.clone(),
            begin,
            end: s.done.unwrap_or(at),
            steps,
        });
    }
    rows
}

// Events of this track: `parcel.collected`, `tour.started`, `tour.stop_done`, `tour.ended`, `route.changed`.

/// Content of the repository, loaded once for the unit tests of the track.
#[cfg(test)]
pub(crate) fn test_content() -> std::sync::Arc<content::ContentSet> {
    static C: std::sync::OnceLock<std::sync::Arc<content::ContentSet>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        std::sync::Arc::new(content::ContentSet::load_repo_default().expect("repository content loads").content)
    })
    .clone()
}

#[cfg(all(test, feature = "testkit"))]
mod run_tests;
