//! Track H (Spur H), section S6: terminals at harbours, stations and
//! airports. A unit comes through the gate on a truck, a crane lifts it into
//! the yard, onto the ship, train or plane it has a booked place on, and at
//! the far end off it into the yard again, where customs takes it
//! (`border.rs`). Every lift takes the time of the crane; no crane starts a
//! lift in a storm (`crane_stop_bft`).
//!
//! For now every firm handles through the public handling of the harbour,
//! station or airport (`public_handling` in `balance/shipping.ron`): a wait
//! at the gate, a price per unit and passage, and public cranes that serve
//! the waiting firms in turn. Terminals of a firm's own (sites with the role
//! transshipment, track B and K) join here with their cranes from
//! `content/grid_parts/chain.ron`; until sites exist there are none.
//!
//! Interface for the other tracks: `hand_in` (a unit reaches the gate of a
//! terminal), `ready_units` and `hand_out` (the units that passed customs
//! leave on a truck).
//!
//! Owned by track H.

use super::Out;
use super::voyage::{self, Phase};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::chain::{Conveyance, Dock, TransportMode};
use protocol::ids::{ParcelTierId, UnitKindId};
use protocol::{
    Account, Cause, Cents, CityId, CountryId, Event, EventId, FirmId, MoneyReason, ParcelId,
    Tick, UnitId, VoyageId,
};
use serde::{Deserialize, Serialize};

/// Save format of this track's state. Raise it by one whenever
/// `TerminalState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

const RULE_CRANE: &str = "terminal.crane";

/// A shipment in a unit, as customs sees it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shipment {
    pub parcel: ParcelId,
    pub tier: ParcelTierId,
    /// Country it was sent from and the country it goes to.
    pub origin: CountryId,
    pub dest: CountryId,
    /// Marked as contraband (only test states until smugglers exist,
    /// Keith 10.12.2026, question 57).
    pub contraband: bool,
}

/// Where a unit is in a terminal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    /// On its truck at the gate until the public handling lets it in.
    Gate { until: Tick },
    /// On its truck inside, waiting for a crane and a free spot.
    Truck,
    /// In the yard, waiting for its trip.
    Outbound,
    /// In the yard after its trip, at customs (`border.rs`).
    Customs,
    /// In the yard, cleared, waiting for a truck.
    Ready,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct YardUnit {
    pub unit: UnitId,
    pub firm: FirmId,
    pub kind: UnitKindId,
    /// City the unit goes to by ship, train or plane.
    pub to_city: CityId,
    pub shipments: Vec<Shipment>,
    pub stage: Stage,
    /// Tick it reached the gate, the yard or customs.
    pub since: Tick,
}

impl YardUnit {
    fn in_yard(&self) -> bool {
        matches!(self.stage, Stage::Outbound | Stage::Customs | Stage::Ready)
    }
}

/// What a crane is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lift {
    /// From a truck into the yard.
    In { unit: UnitId },
    /// From the yard aboard a trip.
    Load { unit: UnitId, voyage: VoyageId },
    /// From an arrived trip into the yard.
    Unload { unit: UnitId, voyage: VoyageId },
}

/// The public terminal of one mode in one city.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Yard {
    pub city: CityId,
    pub mode: TransportMode,
    pub units: Vec<YardUnit>,
    /// The lift under way and when it ends.
    pub lifting: Option<(Lift, Tick)>,
    /// Firm of the last lift: the next lift goes to the next firm.
    pub last_firm: Option<FirmId>,
    /// The crane is standing still in the storm.
    pub stopped: bool,
}

impl Yard {
    pub fn used_spots(&self) -> usize {
        let lifting_in = matches!(self.lifting, Some((Lift::In { .. } | Lift::Unload { .. }, _)));
        self.units.iter().filter(|u| u.in_yard()).count() + usize::from(lifting_in)
    }
}

/// State of track H's terminals. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerminalState {
    pub yards: Vec<Yard>,
    /// Units aboard trips with their shipments, until unloaded.
    pub aboard: Vec<(VoyageId, YardUnit)>,
}

/// A unit that reaches the gate of a terminal.
#[derive(Clone, Debug)]
pub struct HandIn {
    pub unit: UnitId,
    pub firm: FirmId,
    pub kind: UnitKindId,
    pub city: CityId,
    pub mode: TransportMode,
    pub to_city: CityId,
    pub shipments: Vec<Shipment>,
}

/// Why a terminal turns a unit away at the gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No public ship, train or plane of this mode between the two cities.
    NoConnection,
    /// The carrier of this mode takes no unit of this kind (e.g. a
    /// container on a plane).
    UnitNotAllowed,
}

fn yard_index(g: &mut Game, city: CityId, mode: TransportMode) -> usize {
    let yards = &mut g.state.chain.terminal.yards;
    if let Some(i) = yards.iter().position(|y| y.city == city && y.mode == mode) {
        return i;
    }
    yards.push(Yard {
        city,
        mode,
        units: Vec::new(),
        lifting: None,
        last_firm: None,
        stopped: false,
    });
    yards.len() - 1
}

/// A unit reaches the gate of the public terminal of `mode` in `city`. It
/// pays the public handling and waits its time at the gate.
pub(crate) fn hand_in(g: &mut Game, tick: Tick, cause: &Cause, h: HandIn, out: &mut Out) -> Result<(), Refusal> {
    let content = g.content.clone();
    let s = &content.chain.shipping;
    let has_connection = g
        .state
        .chain
        .voyage
        .connections
        .iter()
        .any(|c| c.mode == h.mode && c.from == h.city && c.to == h.to_city);
    if !has_connection {
        return Err(Refusal::NoConnection);
    }
    let carrier = s.carrier(h.mode).ok_or(Refusal::NoConnection)?;
    if !carrier.units.contains(&h.kind) {
        return Err(Refusal::UnitNotAllowed);
    }
    let fee = Cents(s.public_handling.cents_per_unit);
    let to = Account::Country(g.state.cities[h.city.index()].country);
    let money = voyage::pay(g, Account::Firm(h.firm), to, fee, MoneyReason::Handling);
    out.push((cause.clone(), money));
    let wait = g
        .rules
        .clock
        .minutes_to_ticks(u64::from(s.public_handling.wait_minutes));
    let y = yard_index(g, h.city, h.mode);
    g.state.chain.terminal.yards[y].units.push(YardUnit {
        unit: h.unit,
        firm: h.firm,
        kind: h.kind,
        to_city: h.to_city,
        shipments: h.shipments,
        stage: Stage::Gate {
            until: tick.plus(wait),
        },
        since: tick,
    });
    Ok(())
}

/// Units of `firm` in the yard of `mode` in `city` that passed customs.
pub fn ready_units(g: &Game, city: CityId, mode: TransportMode, firm: FirmId) -> Vec<UnitId> {
    g.state
        .chain
        .terminal
        .yards
        .iter()
        .filter(|y| y.city == city && y.mode == mode)
        .flat_map(|y| &y.units)
        .filter(|u| u.firm == firm && u.stage == Stage::Ready)
        .map(|u| u.unit)
        .collect()
}

/// A truck takes a ready unit out of the yard; returns its shipments.
pub fn hand_out(g: &mut Game, unit: UnitId) -> Option<YardUnit> {
    for y in &mut g.state.chain.terminal.yards {
        if let Some(i) = y.units.iter().position(|u| u.unit == unit && u.stage == Stage::Ready) {
            return Some(y.units.remove(i));
        }
    }
    None
}

/// The unit with this id in any yard.
pub fn find(g: &Game, unit: UnitId) -> Option<(&Yard, &YardUnit)> {
    g.state
        .chain
        .terminal
        .yards
        .iter()
        .find_map(|y| y.units.iter().find(|u| u.unit == unit).map(|u| (y, u)))
}

/// Pick the candidate of the firm that is next after `last` in turn.
fn next_in_turn<T: Copy>(cands: &[(FirmId, T)], last: Option<FirmId>) -> Option<(FirmId, T)> {
    let after = cands.iter().filter(|(f, _)| last.is_none_or(|l| *f > l)).min_by_key(|(f, _)| *f);
    after
        .or_else(|| cands.iter().min_by_key(|(f, _)| *f))
        .copied()
}

/// Every tick: gates open, cranes finish and start lifts.
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    let content = g.content.clone();
    let s = &content.chain.shipping;
    let second = tick.0 * g.rules.clock.seconds_per_tick;
    for y in 0..g.state.chain.terminal.yards.len() {
        // gates
        for u in &mut g.state.chain.terminal.yards[y].units {
            if let Stage::Gate { until } = u.stage
                && tick >= until
            {
                u.stage = Stage::Truck;
                u.since = tick;
            }
        }
        // a lift that ends now
        if let Some((lift, done)) = g.state.chain.terminal.yards[y].lifting
            && tick >= done
        {
            g.state.chain.terminal.yards[y].lifting = None;
            finish(g, y, lift, tick, out);
        }
        if g.state.chain.terminal.yards[y].lifting.is_some() {
            continue;
        }
        // the wind is read only when a crane could start
        let city = g.state.chain.terminal.yards[y].city;
        if !has_work(g, y, tick) {
            continue;
        }
        let wind = voyage::wind_off_port(g, city, 0, second);
        let stopped = wind >= s.crane_stop_bft;
        g.state.chain.terminal.yards[y].stopped = stopped;
        if stopped {
            continue;
        }
        if let Some(lift) = choose(g, y, tick) {
            let firm = match lift {
                Lift::In { unit } | Lift::Load { unit, .. } | Lift::Unload { unit, .. } => {
                    firm_of(g, y, unit, lift)
                }
            };
            let yd = &mut g.state.chain.terminal.yards[y];
            yd.last_firm = Some(firm);
            yd.lifting = Some((lift, tick.plus(lift_ticks(s, g.rules.clock.seconds_per_tick))));
        }
    }
}

/// Ticks of one lift of the public cranes.
fn lift_ticks(s: &content::chain::shipping::ShippingBalance, spt: u64) -> u64 {
    let per_hour = u64::from(s.public_handling.lifts_per_hour.max(1));
    (60 * 60_u64).div_ceil(per_hour).div_ceil(spt).max(1)
}

fn firm_of(g: &Game, y: usize, unit: UnitId, lift: Lift) -> FirmId {
    let yd = &g.state.chain.terminal.yards[y];
    if let Some(u) = yd.units.iter().find(|u| u.unit == unit) {
        return u.firm;
    }
    if let Lift::Unload { voyage, .. } = lift
        && let Some(v) = g.state.chain.voyage.get(voyage)
        && let Some((f, _)) = v.aboard.iter().find(|(_, u)| *u == unit)
    {
        return *f;
    }
    FirmId(0)
}

/// Trips at this yard's quay now: departing ones in their berth time, and
/// arrived ones with units aboard.
fn trips_here(g: &Game, y: usize, tick: Tick) -> (Vec<VoyageId>, Vec<VoyageId>) {
    let yd = &g.state.chain.terminal.yards[y];
    let st = &g.state.chain.voyage;
    let Some(carrier) = g.content.chain.shipping.carrier(yd.mode) else {
        return (Vec::new(), Vec::new());
    };
    let berth = g.rules.clock.minutes_to_ticks(u64::from(carrier.berth_minutes));
    let mut leaving = Vec::new();
    let mut arrived = Vec::new();
    for v in &st.voyages {
        let c = &st.connections[usize::from(v.connection)];
        if c.mode != yd.mode {
            continue;
        }
        match v.phase {
            Phase::Planned if c.from == yd.city && tick.0 + berth >= v.departs.0 => leaving.push(v.id),
            Phase::Arrived { .. } if c.to == yd.city && !v.aboard.is_empty() => arrived.push(v.id),
            _ => {}
        }
    }
    (leaving, arrived)
}

fn has_work(g: &Game, y: usize, tick: Tick) -> bool {
    let yd = &g.state.chain.terminal.yards[y];
    if yd.units.iter().any(|u| u.stage == Stage::Truck) {
        return true;
    }
    let (leaving, arrived) = trips_here(g, y, tick);
    !arrived.is_empty() || (!leaving.is_empty() && yd.units.iter().any(|u| u.stage == Stage::Outbound))
}

/// The next lift: loading a departing trip first, then unloading an
/// arrived one, then trucks into the yard; among the firms in turn.
fn choose(g: &Game, y: usize, tick: Tick) -> Option<Lift> {
    let yd = &g.state.chain.terminal.yards[y];
    let carrier = g.content.chain.shipping.carrier(yd.mode)?;
    let spots = usize::from(g.content.chain.shipping.public_handling.yard_spots);
    let (leaving, arrived) = trips_here(g, y, tick);
    let st = &g.state.chain.voyage;
    // load
    let mut load = Vec::new();
    for id in &leaving {
        let v = st.get(*id)?;
        let to = st.connections[usize::from(v.connection)].to;
        let cutoff = v.cutoff(carrier, |m| g.rules.clock.minutes_to_ticks(m));
        for u in yd.units.iter().filter(|u| {
            u.stage == Stage::Outbound && u.to_city == to && u.since <= cutoff && v.open_places(u.firm) > 0
        }) {
            if !load.iter().any(|(f, _): &(FirmId, Lift)| *f == u.firm) {
                load.push((u.firm, Lift::Load { unit: u.unit, voyage: *id }));
            }
        }
    }
    if let Some((_, l)) = next_in_turn(&load, yd.last_firm) {
        return Some(l);
    }
    let free = yd.used_spots() < spots;
    if !free {
        return None;
    }
    // unload
    let mut unload = Vec::new();
    for id in &arrived {
        let v = st.get(*id)?;
        for &(f, u) in &v.aboard {
            if !unload.iter().any(|(ff, _): &(FirmId, Lift)| *ff == f) {
                unload.push((f, Lift::Unload { unit: u, voyage: *id }));
            }
        }
    }
    if let Some((_, l)) = next_in_turn(&unload, yd.last_firm) {
        return Some(l);
    }
    // trucks
    let mut trucks = Vec::new();
    for u in yd.units.iter().filter(|u| u.stage == Stage::Truck) {
        if !trucks.iter().any(|(f, _): &(FirmId, Lift)| *f == u.firm) {
            trucks.push((u.firm, Lift::In { unit: u.unit }));
        }
    }
    next_in_turn(&trucks, yd.last_firm).map(|(_, l)| l)
}

fn finish(g: &mut Game, y: usize, lift: Lift, tick: Tick, out: &mut Out) {
    let cause = Cause::Rule {
        rule: RULE_CRANE.into(),
    };
    let dock = Dock::Terminal {
        city: g.state.chain.terminal.yards[y].city,
        mode: g.state.chain.terminal.yards[y].mode,
    };
    match lift {
        Lift::In { unit } => {
            if let Some(u) = g.state.chain.terminal.yards[y].units.iter_mut().find(|u| u.unit == unit) {
                u.stage = Stage::Outbound;
                u.since = tick;
                out.push((
                    cause,
                    Event::UnitUnloaded {
                        unit,
                        at: dock,
                        from: Conveyance::Vehicle(protocol::VehicleId(u32::MAX)),
                    },
                ));
            }
        }
        Lift::Load { unit, voyage } => {
            let Some(i) = g.state.chain.terminal.yards[y].units.iter().position(|u| u.unit == unit) else {
                return;
            };
            let firm = g.state.chain.terminal.yards[y].units[i].firm;
            // the trip may have left during the lift: the unit stays
            let still = g
                .state
                .chain
                .voyage
                .get(voyage)
                .is_some_and(|v| v.phase == Phase::Planned);
            if still && voyage::board(g, voyage, firm, unit) {
                let yu = g.state.chain.terminal.yards[y].units.remove(i);
                g.state.chain.terminal.aboard_push(voyage, yu);
                // the yard at the far end unloads it
                let to = g.state.chain.voyage.get(voyage).map(|v| {
                    g.state.chain.voyage.connections[usize::from(v.connection)].to
                });
                if let Some(to) = to {
                    let mode = g.state.chain.terminal.yards[y].mode;
                    yard_index(g, to, mode);
                }
                out.push((
                    cause,
                    Event::UnitLoaded {
                        unit,
                        at: dock,
                        into: Conveyance::Voyage(voyage),
                    },
                ));
            }
        }
        Lift::Unload { unit, voyage } => {
            let Some(v) = g.state.chain.voyage.get_mut(voyage) else {
                return;
            };
            let Some(pos) = v.aboard.iter().position(|(_, u)| *u == unit) else {
                return;
            };
            v.aboard.remove(pos);
            let Some(mut yu) = g.state.chain.terminal.take_aboard(voyage, unit) else {
                return;
            };
            yu.stage = Stage::Customs;
            yu.since = tick;
            let firm = yu.firm;
            g.state.chain.terminal.yards[y].units.push(yu);
            out.push((
                cause.clone(),
                Event::UnitUnloaded {
                    unit,
                    at: dock,
                    from: Conveyance::Voyage(voyage),
                },
            ));
            // the public handling of the far end
            let fee = Cents(g.content.chain.shipping.public_handling.cents_per_unit);
            let city = g.state.chain.terminal.yards[y].city;
            let to = Account::Country(g.state.cities[city.index()].country);
            let money = voyage::pay(g, Account::Firm(firm), to, fee, MoneyReason::Handling);
            out.push((cause, money));
            super::border::present(g, y, unit, tick, out);
        }
    }
}

impl TerminalState {
    /// Units aboard trips keep their shipments here until unloaded.
    fn aboard_push(&mut self, voyage: VoyageId, u: YardUnit) {
        self.aboard.push((voyage, u));
    }

    fn take_aboard(&mut self, voyage: VoyageId, unit: UnitId) -> Option<YardUnit> {
        let i = self
            .aboard
            .iter()
            .position(|(v, u)| *v == voyage && u.unit == unit)?;
        Some(self.aboard.remove(i).1)
    }
}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks: every unit at one place; no yard over its spots.
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    let spots = usize::from(g.content.chain.shipping.public_handling.yard_spots);
    let mut seen: Vec<UnitId> = Vec::new();
    let mut twice = Vec::new();
    let t = &g.state.chain.terminal;
    for u in t.yards.iter().flat_map(|y| &y.units).chain(t.aboard.iter().map(|(_, u)| u)) {
        if seen.contains(&u.unit) {
            twice.push(u.unit);
        }
        seen.push(u.unit);
    }
    for unit in twice {
        out.push(InvariantViolation {
            code: "E-SIM-0201",
            rule: "terminal.unit_in_one_place",
            tick: g.state.tick.0,
            message: format!("unit {} is at two places of the terminals", unit.0),
        });
    }
    for y in &t.yards {
        if y.used_spots() > spots {
            out.push(InvariantViolation {
                code: "E-SIM-0202",
                rule: "terminal.yard_spots_respected",
                tick: g.state.tick.0,
                message: format!(
                    "yard of {:?} in city {}: {} units on {} spots",
                    y.mode,
                    y.city.0,
                    y.used_spots(),
                    spots
                ),
            });
        }
    }
    // units aboard trips match what the trips carry
    for (v, u) in &t.aboard {
        let carried = g
            .state
            .chain
            .voyage
            .get(*v)
            .is_some_and(|tr| tr.aboard.iter().any(|(_, x)| *x == u.unit));
        if !carried {
            out.push(InvariantViolation {
                code: "E-SIM-0201",
                rule: "terminal.unit_in_one_place",
                tick: g.state.tick.0,
                message: format!("unit {} is aboard voyage {} that does not carry it", u.unit.0, v.0),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crane_serves_the_firms_in_turn() {
        let c = [(FirmId(1), 10), (FirmId(2), 20), (FirmId(4), 40)];
        assert_eq!(next_in_turn(&c, None), Some((FirmId(1), 10)));
        assert_eq!(next_in_turn(&c, Some(FirmId(1))), Some((FirmId(2), 20)));
        assert_eq!(next_in_turn(&c, Some(FirmId(2))), Some((FirmId(4), 40)));
        assert_eq!(next_in_turn(&c, Some(FirmId(4))), Some((FirmId(1), 10)));
        assert_eq!(next_in_turn::<u8>(&[], Some(FirmId(4))), None);
    }
}

/// Test states of track H (feature `testkit`): units handed in at a gate
/// as the container drive of track G will do.
#[cfg(feature = "testkit")]
pub mod testkit {
    use super::*;

    /// Hand a unit of `kind` with `shipments` in at the public terminal of
    /// `mode` in `city`, bound for `to_city`. The trips must be planned
    /// (one tick after the start).
    pub fn hand_in_unit(
        g: &mut Game,
        firm: FirmId,
        unit: UnitId,
        kind: &str,
        (city, mode, to_city): (CityId, TransportMode, CityId),
        shipments: Vec<Shipment>,
    ) -> Result<Out, Refusal> {
        let mut out = Vec::new();
        let tick = g.state.tick;
        let cause = Cause::Rule {
            rule: "testkit.hand_in".into(),
        };
        hand_in(
            g,
            tick,
            &cause,
            HandIn {
                unit,
                firm,
                kind: UnitKindId::new(kind).expect("unit kind id"),
                city,
                mode,
                to_city,
                shipments,
            },
            &mut out,
        )?;
        Ok(out)
    }
}
