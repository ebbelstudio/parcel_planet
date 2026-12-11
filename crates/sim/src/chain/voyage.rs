//! Track H (Spur H), section S6 and S7: the public shipping line, railway
//! and airline. They serve every sea, rail and air edge of the long
//! distance network between two cities of the game on a fixed timetable
//! (`balance/shipping.ron`), also half empty. Firms book places per trip
//! (`slot.book`) and pay when they book; a booking whose units miss the
//! cut-off moves once to the next trip of the same connection with a free
//! place (Keith, 10.12.2026, question 58). Storms slow ships at sea and keep
//! them in port.
//!
//! Every trip is a vessel of its own: the public fleets are big enough, so a
//! late ship never delays the next departure.
//!
//! Owned by track H. Names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use content::chain::shipping::{PublicCarrier, ShippingBalance};
use planet::network::{Mode as NetMode, NodeKind};
use protocol::chain::{TransportMode, VoyageListView, VoyageRow};
use protocol::{
    Account, Cause, Cents, CityId, CountryId, Event, EventId, FirmId, MoneyReason, Reject,
    RejectCode, SlotId, Tick, UnitId, VoyageId,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `VoyageState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// Rule names of the causes of this file.
const RULE_TIMETABLE: &str = "voyage.timetable";
const RULE_MISSED: &str = "voyage.missed_cutoff";

/// Normal speed of a trip: progress per tick, in thousandths of a tick.
const FULL: u64 = 1000;

/// A public connection between two cities: one edge of the network.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Connection {
    pub mode: TransportMode,
    pub from: CityId,
    pub to: CityId,
    /// Countries along the edge, origin first, destination last.
    pub countries: Vec<CountryId>,
    pub length_m: i64,
    /// Travel time of the edge, rounded up.
    pub minutes: u32,
}

/// One firm's places on a trip.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Booking {
    pub slot: SlotId,
    pub firm: FirmId,
    pub places: u16,
    /// Places a unit took.
    pub used: u16,
    /// Moved here from a trip whose cut-off its units missed: it lapses
    /// when they miss this one too.
    pub moved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Before departure: at the quay from `departs - berth`.
    Planned,
    /// At sea, on the rails or in the air.
    Underway {
        left: Tick,
        /// Thousandths of a tick at normal speed done so far.
        done: u64,
        /// Current speed in permille, read from the weather.
        speed_permille: u16,
        /// Next weather reading.
        next_reading: Tick,
    },
    Arrived { left: Tick, at: Tick },
}

/// One trip of a public ship, train or plane.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Voyage {
    pub id: VoyageId,
    /// Index into `VoyageState::connections`.
    pub connection: u16,
    pub departs: Tick,
    /// Planned arrival: departure plus the travel time of the edge.
    pub arrives: Tick,
    pub places: u16,
    pub price: Cents,
    pub bookings: Vec<Booking>,
    /// Units on board, in the order they were loaded.
    pub aboard: Vec<(FirmId, UnitId)>,
    pub phase: Phase,
}

impl Voyage {
    pub fn booked(&self) -> u16 {
        self.bookings.iter().map(|b| b.places).sum()
    }

    pub fn free(&self) -> u16 {
        self.places.saturating_sub(self.booked())
    }

    /// Places of `firm` not yet taken by a unit.
    pub fn open_places(&self, firm: FirmId) -> u16 {
        self.bookings
            .iter()
            .filter(|b| b.firm == firm)
            .map(|b| b.places - b.used)
            .sum()
    }

    /// Tick of the cut-off: units must be in the yard by then.
    pub fn cutoff(&self, carrier: &PublicCarrier, ticks_per_minute: impl Fn(u64) -> u64) -> Tick {
        Tick(self.departs.0.saturating_sub(ticks_per_minute(u64::from(carrier.cutoff_minutes))))
    }
}

/// State of track H's trips. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoyageState {
    /// Found on the first tick from the network of the world.
    pub connections: Vec<Connection>,
    pub found: bool,
    /// Trips are planned up to the end of this day (exclusive).
    pub planned_until_day: u64,
    /// Trips by id, in the order of their departure within a day.
    pub voyages: Vec<Voyage>,
    pub next_voyage: u32,
    pub next_slot: u32,
}

impl VoyageState {
    pub fn get(&self, id: VoyageId) -> Option<&Voyage> {
        // ids grow with the list: a binary search by id
        self.voyages
            .binary_search_by_key(&id, |v| v.id)
            .ok()
            .map(|i| &self.voyages[i])
    }

    pub fn get_mut(&mut self, id: VoyageId) -> Option<&mut Voyage> {
        self.voyages
            .binary_search_by_key(&id, |v| v.id)
            .ok()
            .map(|i| &mut self.voyages[i])
    }
}

pub(crate) fn mode_of(m: NetMode) -> TransportMode {
    match m {
        NetMode::Road => TransportMode::Road,
        NetMode::Rail => TransportMode::Rail,
        NetMode::Sea => TransportMode::Sea,
        NetMode::Air => TransportMode::Air,
    }
}

/// Public connections: every sea, rail and air edge whose two ends belong
/// to cities of the game (the town for sea and rail, its airport for air).
pub(crate) fn find_connections(g: &Game) -> Vec<Connection> {
    let net = g.land.network();
    // game city per town of the planet
    let mut city_of = vec![None; g.land.world.cities.len()];
    for c in &g.state.cities {
        city_of[usize::from(g.land.towns[c.id.index()])] = Some(c.id);
    }
    let mut country_of = vec![None; g.land.world.lead_biome.len()];
    for c in &g.state.cities {
        let town = &g.land.world.cities[usize::from(g.land.towns[c.id.index()])];
        country_of[usize::from(town.country)] = Some(c.country);
    }
    let end = |node: u16, mode: NetMode| -> Option<CityId> {
        match (net.nodes[usize::from(node)].kind, mode) {
            (NodeKind::Town(t), NetMode::Sea | NetMode::Rail) | (NodeKind::Airport(t), NetMode::Air) => {
                city_of.get(usize::from(t)).copied().flatten()
            }
            _ => None,
        }
    };
    let mut out = Vec::new();
    for e in &net.edges {
        if e.mode == NetMode::Road {
            continue;
        }
        let (Some(a), Some(b)) = (end(e.from, e.mode), end(e.to, e.mode)) else {
            continue;
        };
        if a == b {
            continue;
        }
        let mut countries: Vec<CountryId> = Vec::new();
        for &pc in &e.countries {
            if let Some(c) = country_of.get(usize::from(pc)).copied().flatten()
                && countries.last() != Some(&c)
            {
                countries.push(c);
            }
        }
        let (ca, cb) = (
            g.state.cities[a.index()].country,
            g.state.cities[b.index()].country,
        );
        if countries.first() != Some(&ca) {
            countries.insert(0, ca);
        }
        if countries.last() != Some(&cb) {
            countries.push(cb);
        }
        let minutes = (net.seconds(e).max(0) as u64).div_ceil(60);
        let mode = mode_of(e.mode);
        for (from, to, path) in [
            (a, b, countries.clone()),
            (b, a, countries.iter().rev().copied().collect()),
        ] {
            out.push(Connection {
                mode,
                from,
                to,
                countries: path,
                length_m: e.length_m,
                minutes: minutes.max(1) as u32,
            });
        }
    }
    // one connection per mode and pair of cities: the fastest edge
    out.sort_by_key(|c| (c.mode, c.from, c.to, c.minutes));
    out.dedup_by_key(|c| (c.mode, c.from, c.to));
    out
}

fn carrier(s: &ShippingBalance, mode: TransportMode) -> Option<&PublicCarrier> {
    s.carrier(mode)
}

/// Plan the trips of the days up to `until_day` (exclusive).
fn plan(g: &mut Game, until_day: u64) {
    let content = g.content.clone();
    let s = &content.chain.shipping;
    let clock = &g.rules.clock;
    let v = &mut g.state.chain.voyage;
    while v.planned_until_day < until_day {
        let day = v.planned_until_day;
        let weekday = clock.weekday(day);
        let mut today = Vec::new();
        for (ci, conn) in v.connections.iter().enumerate() {
            let Some(c) = carrier(s, conn.mode) else {
                continue;
            };
            if !c.weekdays.contains(&weekday) {
                continue;
            }
            for &m in &c.departure_minutes {
                let departs = clock.at(day, u64::from(m));
                today.push((departs, ci, c));
            }
        }
        today.sort_by_key(|&(t, ci, _)| (t, ci));
        for (departs, ci, c) in today {
            let conn = &v.connections[ci];
            let id = VoyageId(v.next_voyage);
            v.next_voyage += 1;
            v.voyages.push(Voyage {
                id,
                connection: ci as u16,
                departs,
                arrives: departs.plus(clock.minutes_to_ticks(u64::from(conn.minutes))),
                places: c.places(&content),
                price: Cents(c.slot_cents(conn.length_m)),
                bookings: Vec::new(),
                aboard: Vec::new(),
                phase: Phase::Planned,
            });
        }
        v.planned_until_day += 1;
    }
}

/// Drop trips that arrived more than `keep_days` ago.
fn prune(g: &mut Game, tick: Tick) {
    let keep = g.rules.clock.ticks_per_day * u64::from(g.content.chain.shipping.keep_days);
    g.state.chain.voyage.voyages.retain(|v| match v.phase {
        Phase::Arrived { at, .. } => at.0 + keep > tick.0,
        _ => true,
    });
}

/// Speed of a trip at a wind force: slowed from `ship_slow_bft` on.
pub fn speed_permille(s: &ShippingBalance, mode: TransportMode, wind_bft: u8) -> u16 {
    if mode == TransportMode::Sea && wind_bft >= s.ship_slow_bft {
        s.ship_slow_permille
    } else {
        1000
    }
}

/// Whether a ship may leave port in this wind.
pub fn may_leave(s: &ShippingBalance, mode: TransportMode, wind_bft: u8) -> bool {
    mode != TransportMode::Sea || wind_bft < s.crane_stop_bft
}

/// Wind force at a city's port, `probe_m` out to sea, at `second`.
pub(crate) fn wind_off_port(g: &Game, city: CityId, probe_m: u32, second: u64) -> u8 {
    let Some(port) = g.state.ports.iter().find(|p| p.city == city) else {
        // without a port the city centre stands for the coast
        let p = g.state.cities[city.index()].center;
        return g
            .terrain()
            .weather_at(p.face, i64::from(p.x_m), i64::from(p.y_m), second)
            .wind_bft;
    };
    let (dx, dy) = crate::trig::dir(i64::from(port.sea_dir_deg));
    let r = i64::from(probe_m);
    // length of a direction vector of the compass table (north)
    let unit = crate::trig::dir(0).1;
    let (x, y) = (
        i64::from(port.pos.x_m) + dx * r / unit,
        i64::from(port.pos.y_m) + dy * r / unit,
    );
    g.terrain().weather_at(port.pos.face, x, y, second).wind_bft
}

/// Every tick: plan ahead, start and move trips, drop old ones.
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    if !g.state.chain.voyage.found {
        let conns = find_connections(g);
        let v = &mut g.state.chain.voyage;
        v.connections = conns;
        v.found = true;
        v.planned_until_day = g.rules.clock.day(tick);
    }
    let horizon = g.rules.clock.day(tick) + u64::from(g.content.chain.shipping.plan_days);
    if g.state.chain.voyage.planned_until_day < horizon {
        plan(g, horizon);
        prune(g, tick);
    }
    move_trips(g, tick, out);
}

fn move_trips(g: &mut Game, tick: Tick, out: &mut Out) {
    let content = g.content.clone();
    let s = &content.chain.shipping;
    let spt = g.rules.clock.seconds_per_tick;
    let second = tick.0 * spt;
    let every = g.rules.clock.minutes_to_ticks(u64::from(s.weather_every_minutes));
    let cause = || Cause::Rule {
        rule: RULE_TIMETABLE.into(),
    };
    // trips are sorted by departure within a planned day; scan the ones
    // that may move now
    for i in 0..g.state.chain.voyage.voyages.len() {
        let (phase, departs, conn_i) = {
            let v = &g.state.chain.voyage.voyages[i];
            (v.phase.clone(), v.departs, usize::from(v.connection))
        };
        let conn = g.state.chain.voyage.connections[conn_i].clone();
        match phase {
            Phase::Planned if tick >= departs => {
                let wind = if conn.mode == TransportMode::Sea {
                    wind_off_port(g, conn.from, 0, second)
                } else {
                    0
                };
                if !may_leave(s, conn.mode, wind) {
                    continue;
                }
                let speed = speed_permille(
                    s,
                    conn.mode,
                    if conn.mode == TransportMode::Sea {
                        wind_off_port(g, conn.from, s.sea_probe_m, second)
                    } else {
                        0
                    },
                );
                let missed = {
                    let v = &mut g.state.chain.voyage.voyages[i];
                    v.phase = Phase::Underway {
                        left: tick,
                        done: 0,
                        speed_permille: speed,
                        next_reading: tick.plus(every),
                    };
                    // a trip nobody booked leaves without an event
                    if !v.bookings.is_empty() || !v.aboard.is_empty() {
                        out.push((
                            cause(),
                            Event::VoyageDeparted {
                                voyage: v.id,
                                mode: conn.mode,
                                units: v.aboard.len() as u32,
                            },
                        ));
                    }
                    let mut missed = Vec::new();
                    for b in &mut v.bookings {
                        let open = b.places - b.used;
                        if open > 0 {
                            if !b.moved {
                                missed.push((b.firm, b.slot, open));
                            }
                            // the places of the departed trip are spent
                            b.places = b.used;
                        }
                    }
                    v.bookings.retain(|b| b.places > 0);
                    missed
                };
                move_missed(g, i, conn_i, missed, out);
            }
            Phase::Underway {
                left,
                done,
                speed_permille: speed,
                next_reading,
            } => {
                let v = &g.state.chain.voyage.voyages[i];
                let need = (v.arrives.0 - v.departs.0) * FULL;
                let done = done + u64::from(speed);
                if done >= need {
                    let delay = tick.0.saturating_sub(v.arrives.0) as u32;
                    let (id, mode) = (v.id, conn.mode);
                    let booked = !v.bookings.is_empty() || !v.aboard.is_empty();
                    g.state.chain.voyage.voyages[i].phase = Phase::Arrived { left, at: tick };
                    if !booked {
                        continue;
                    }
                    out.push((
                        cause(),
                        Event::VoyageArrived {
                            voyage: id,
                            mode,
                            delay_ticks: delay,
                        },
                    ));
                    continue;
                }
                let (speed, next_reading) = if conn.mode == TransportMode::Sea && tick >= next_reading {
                    // first half near the port it left, then near its goal
                    let city = if done < need - done { conn.from } else { conn.to };
                    let wind = wind_off_port(g, city, s.sea_probe_m, second);
                    (speed_permille(s, conn.mode, wind), tick.plus(every))
                } else {
                    (speed, next_reading)
                };
                g.state.chain.voyage.voyages[i].phase = Phase::Underway {
                    left,
                    done,
                    speed_permille: speed,
                    next_reading,
                };
            }
            _ => {}
        }
    }
}

/// Places of a departed trip that no unit took move once to the next trip
/// of the same connection with free places.
fn move_missed(g: &mut Game, from: usize, conn: usize, missed: Vec<(FirmId, SlotId, u16)>, out: &mut Out) {
    let departs = g.state.chain.voyage.voyages[from].departs;
    for (firm, slot, mut places) in missed {
        let voyages = &mut g.state.chain.voyage.voyages;
        for v in voyages.iter_mut().filter(|v| {
            usize::from(v.connection) == conn && v.departs > departs && v.phase == Phase::Planned
        }) {
            let take = places.min(v.free());
            if take == 0 {
                continue;
            }
            v.bookings.push(Booking {
                slot,
                firm,
                places: take,
                used: 0,
                moved: true,
            });
            out.push((
                Cause::Rule {
                    rule: RULE_MISSED.into(),
                },
                Event::SlotBooked {
                    firm,
                    slot,
                    voyage: v.id,
                    slots: take,
                },
            ));
            places -= take;
            if places == 0 {
                break;
            }
        }
    }
}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks: bookings within the places, units aboard within bookings.
pub(crate) fn check(g: &Game, out: &mut Vec<InvariantViolation>) {
    for v in &g.state.chain.voyage.voyages {
        let used: u16 = v.bookings.iter().map(|b| b.used).sum();
        if v.booked() > v.places || v.aboard.len() > usize::from(used) || v.bookings.iter().any(|b| b.used > b.places) {
            out.push(InvariantViolation {
                code: "E-SIM-0200",
                rule: "voyage.places_respected",
                tick: g.state.tick.0,
                message: format!(
                    "voyage {}: {} places, {} booked, {} used, {} units aboard",
                    v.id.0,
                    v.places,
                    v.booked(),
                    used,
                    v.aboard.len()
                ),
            });
        }
    }
}

/// Book `amount` from one account to another with the event.
/// Books one payment through `Game::book` and returns its event; the
/// caller adds the cause.
pub(crate) fn pay(g: &mut Game, from: Account, to: Account, amount: Cents, reason: MoneyReason) -> Event {
    let mut out = Vec::new();
    g.book(from, to, amount, reason, Cause::WorldGen, &mut out);
    out.pop().expect("a booking has its event").1
}

/// Account of a public carrier: the treasury of the country it starts in,
/// whose money flows back through its budget.
pub(crate) fn carrier_account(g: &Game, conn: &Connection) -> Account {
    Account::Country(g.state.cities[conn.from.index()].country)
}

/// `slot.book`.
pub(crate) fn cmd_slot_book(
    g: &mut Game,
    cx: &mut Cx,
    mode: TransportMode,
    voyage: VoyageId,
    slots: u16,
) -> Result<(), Reject> {
    let unknown = || Reject::new(RejectCode::UnknownVoyage).arg("voyage", i64::from(voyage.0));
    let v = g.state.chain.voyage.get(voyage).ok_or_else(unknown)?;
    let conn = g.state.chain.voyage.connections[usize::from(v.connection)].clone();
    if conn.mode != mode {
        return Err(unknown());
    }
    let carrier = g
        .content
        .chain
        .shipping
        .carrier(mode)
        .ok_or_else(unknown)?;
    let clock = &g.rules.clock;
    let closed = v.phase != Phase::Planned || cx.tick >= v.cutoff(carrier, |m| clock.minutes_to_ticks(m));
    if slots == 0 || closed || v.free() < slots {
        return Err(Reject::new(RejectCode::SlotBookNoFreeSlot)
            .arg("voyage", i64::from(voyage.0))
            .arg("free", i64::from(if closed { 0 } else { v.free() })));
    }
    let price = Cents(v.price.0 * i64::from(slots));
    let cash = g.state.ledger.balance(&Account::Firm(cx.firm));
    if cash < price {
        return Err(Reject::new(RejectCode::SlotBookInsufficientFunds)
            .arg("needed", price.0)
            .arg("available", cash.0));
    }
    let to = carrier_account(g, &conn);
    let money = pay(g, Account::Firm(cx.firm), to, price, MoneyReason::SlotFee);
    cx.emit(money);
    let st = &mut g.state.chain.voyage;
    let slot = SlotId(st.next_slot);
    st.next_slot += 1;
    let v = st.get_mut(voyage).expect("checked above");
    v.bookings.push(Booking {
        slot,
        firm: cx.firm,
        places: slots,
        used: 0,
        moved: false,
    });
    cx.emit(Event::SlotBooked {
        firm: cx.firm,
        slot,
        voyage,
        slots,
    });
    Ok(())
}

/// Take one booked place of `firm` on `voyage` for `unit` (the crane put it
/// aboard). False when the firm has no open place there.
pub(crate) fn board(g: &mut Game, voyage: VoyageId, firm: FirmId, unit: UnitId) -> bool {
    let Some(v) = g.state.chain.voyage.get_mut(voyage) else {
        return false;
    };
    let Some(b) = v.bookings.iter_mut().find(|b| b.firm == firm && b.used < b.places) else {
        return false;
    };
    b.used += 1;
    v.aboard.push((firm, unit));
    true
}

/// `query.voyage.list`: all planned, running and recently arrived trips,
/// public for every firm. Filters: `mode`, `from`, `to` (city ids).
pub(crate) fn query_voyage_list(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let mode: Option<TransportMode> = match args.get("mode") {
        None | Some(Value::Null) => None,
        Some(m) => Some(serde_json::from_value(m.clone()).map_err(|_| {
            QueryError::InvalidArgument {
                name: "mode".into(),
                message: "expected road, rail, sea or air".into(),
            }
        })?),
    };
    let city = |name: &str| -> Result<Option<CityId>, QueryError> {
        match args.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(_) => Ok(Some(CityId(crate::query::arg_u64(args, name)? as u16))),
        }
    };
    let (from, to) = (city("from")?, city("to")?);
    let st = &g.state.chain.voyage;
    let clock = &g.rules.clock;
    let shipping = &g.content.chain.shipping;
    let voyages = st
        .voyages
        .iter()
        .filter_map(|v| {
            let c = &st.connections[usize::from(v.connection)];
            let keep = mode.is_none_or(|m| m == c.mode)
                && from.is_none_or(|f| f == c.from)
                && to.is_none_or(|t| t == c.to);
            if !keep {
                return None;
            }
            let cutoff = shipping
                .carrier(c.mode)
                .map_or(v.departs, |carrier| v.cutoff(carrier, |m| clock.minutes_to_ticks(m)));
            let need = (v.arrives.0 - v.departs.0).max(1) * FULL;
            let (progress_permille, delay_ticks) = match v.phase {
                Phase::Planned => (0, 0),
                Phase::Underway { done, .. } => ((done.min(need) * 1000 / need) as u16, 0),
                Phase::Arrived { at, .. } => (1000, at.0.saturating_sub(v.arrives.0) as u32),
            };
            Some(VoyageRow {
                voyage: v.id,
                mode: c.mode,
                from_city: c.from,
                to_city: c.to,
                departs: v.departs,
                arrives: match v.phase {
                    Phase::Arrived { at, .. } => at,
                    _ => v.arrives,
                },
                cutoff,
                slots_total: v.places,
                free_slots: if v.phase == Phase::Planned { v.free() } else { 0 },
                price: v.price,
                progress_permille,
                delay_ticks,
            })
        })
        .collect();
    Ok(serde_json::to_value(VoyageListView {
        implemented: true,
        voyages,
    })
    .expect("views serialize"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn balance() -> ShippingBalance {
        content::ContentSet::load_repo_default()
            .unwrap()
            .content
            .chain
            .shipping
            .clone()
    }

    #[test]
    fn storms_slow_ships_and_keep_them_in_port() {
        let s = balance();
        let sea = TransportMode::Sea;
        assert_eq!(speed_permille(&s, sea, s.ship_slow_bft - 1), 1000);
        assert_eq!(speed_permille(&s, sea, s.ship_slow_bft), s.ship_slow_permille);
        // trains and planes do not slow down
        assert_eq!(speed_permille(&s, TransportMode::Rail, 12), 1000);
        assert!(may_leave(&s, sea, s.crane_stop_bft - 1));
        assert!(!may_leave(&s, sea, s.crane_stop_bft));
        assert!(may_leave(&s, TransportMode::Air, 12));
    }
}
