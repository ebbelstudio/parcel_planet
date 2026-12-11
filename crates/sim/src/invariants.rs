//! Self-checks of the simulation. Each rule is its own function with a fixed
//! error code. Violations are logged as errors and returned to the caller,
//! who attaches the replay.

use crate::citizens::{NO_BUILDING, State as CitizenState};
use crate::game::Game;
use content::BuildingKind;
use protocol::Account;
use serde::Serialize;
use std::collections::BTreeSet;

/// Play in dm for people on the sidewalk band (`walk.safe`).
const WALK_PLAY_DM: i64 = 5;

/// One broken rule.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InvariantViolation {
    /// Fixed error code, e.g. `E-SIM-0001`.
    pub code: &'static str,
    pub rule: &'static str,
    pub tick: u64,
    pub message: String,
}

/// Rules with their codes, for the error code catalog.
pub const RULES: &[(&str, &str)] = &[
    ("E-SIM-0001", "money.conserved"),
    ("E-SIM-0002", "citizen.has_home"),
    ("E-SIM-0003", "vehicle.registry_consistent"),
    ("E-SIM-0004", "citizen.has_one_pending_event"),
    ("E-SIM-0005", "building.capacity_respected"),
    ("E-SIM-0006", "car.with_its_owner"),
    ("E-SIM-0007", "traffic.on_road"),
    ("E-SIM-0008", "traffic.no_overlap"),
    ("E-SIM-0009", "walk.safe"),
    ("E-SIM-0010", "traffic.red_light"),
    ("E-SIM-0011", "parking.stand"),
    // shipment chain (docs/specs/sendungskette.md, "Die Sendung")
    ("E-SIM-0012", "parcel.one_place"),
    ("E-SIM-0013", "parcel.no_silent_change"),
    ("E-SIM-0014", "capacity.respected"),
    ("E-SIM-0015", "chain.money_booked"),
    // track C
    ("E-SIM-0140", "loyalty.in_range"),
    ("E-SIM-0141", "tour.cargo_fits"),
    ("E-SIM-0142", "tour.one_at_a_time"),
    // track E (sorting.rs)
    ("E-SIM-0160", "sorting.network_consistent"),
    // track H: long-distance transport and customs
    ("E-SIM-0200", "voyage.places_respected"),
    ("E-SIM-0201", "terminal.unit_in_one_place"),
    ("E-SIM-0202", "terminal.yard_spots_respected"),
    ("E-SIM-0203", "customs.unit_at_a_post"),
    ("E-SIM-0204", "customs.lane_matches_units"),
];

impl Game {
    /// Run all self-checks now.
    pub fn check_invariants(&self) -> Vec<InvariantViolation> {
        let mut out = Vec::new();
        self.check_money(&mut out);
        self.check_homes(&mut out);
        self.check_vehicles(&mut out);
        self.check_schedule(&mut out);
        self.check_capacity(&mut out);
        self.check_cars(&mut out);
        self.check_traffic(&mut out);
        self.check_walks(&mut out);
        self.check_parking(&mut out);
        crate::chain::invariants(self, &mut out);
        for v in &out {
            tracing::error!(
                system = "sim",
                code = v.code,
                tick = v.tick,
                rule = v.rule,
                "{}",
                v.message
            );
        }
        out
    }

    pub(crate) fn violation(
        &self,
        out: &mut Vec<InvariantViolation>,
        code: &'static str,
        rule: &'static str,
        message: String,
    ) {
        out.push(InvariantViolation {
            code,
            rule,
            tick: self.state.tick.0,
            message,
        });
    }

    /// Money is only created by the mint: all balances plus the citizens'
    /// money add up to zero, and only the mint may be negative... except firms,
    /// which may be in debt.
    fn check_money(&self, out: &mut Vec<InvariantViolation>) {
        let accounts: i64 = self.state.ledger.balances.values().map(|c| c.0).sum();
        let citizens: i64 = self.state.citizens.wealth_cents.iter().sum();
        if accounts + citizens != 0 {
            self.violation(
                out,
                "E-SIM-0001",
                "money.conserved",
                format!("money supply is off by {} cents", accounts + citizens),
            );
        }
        for (account, amount) in &self.state.ledger.balances {
            // a business may go negative until the economy is simulated
            if amount.0 < 0
                && !matches!(
                    account,
                    Account::Mint | Account::Firm(_) | Account::Business(_)
                )
            {
                self.violation(
                    out,
                    "E-SIM-0001",
                    "money.conserved",
                    format!("account {account:?} is negative ({})", amount.0),
                );
            }
        }
    }

    fn check_homes(&self, out: &mut Vec<InvariantViolation>) {
        let c = &self.state.citizens;
        let mut bad = 0usize;
        let mut first = None;
        for (i, &home) in c.home.iter().enumerate() {
            let ok = home != NO_BUILDING
                && self
                    .state
                    .buildings
                    .get(home as usize)
                    .is_some_and(|b| b.kind == BuildingKind::Home);
            if !ok {
                bad += 1;
                first.get_or_insert(i);
            }
        }
        if bad > 0 {
            self.violation(
                out,
                "E-SIM-0002",
                "citizen.has_home",
                format!("{bad} citizens without a valid home, first {first:?}"),
            );
        }
    }

    fn check_vehicles(&self, out: &mut Vec<InvariantViolation>) {
        let mut owned = BTreeSet::new();
        for firm in &self.state.firms {
            for v in &firm.vehicles {
                if !owned.insert(*v) {
                    self.violation(
                        out,
                        "E-SIM-0003",
                        "vehicle.registry_consistent",
                        format!("vehicle {v} is listed twice"),
                    );
                }
                match self.state.vehicles.get(v.index()) {
                    Some(r) if r.owner == firm.id => {}
                    _ => self.violation(
                        out,
                        "E-SIM-0003",
                        "vehicle.registry_consistent",
                        format!("vehicle {v} of firm {} has a wrong record", firm.id),
                    ),
                }
            }
        }
        for (i, r) in self.state.vehicles.iter().enumerate() {
            if r.id.index() != i {
                self.violation(
                    out,
                    "E-SIM-0003",
                    "vehicle.registry_consistent",
                    format!("vehicle record {i} has id {}", r.id),
                );
            }
            if !owned.contains(&r.id) {
                self.violation(
                    out,
                    "E-SIM-0003",
                    "vehicle.registry_consistent",
                    format!("vehicle {} disappeared from its owner", r.id),
                );
            }
        }
    }

    fn check_schedule(&self, out: &mut Vec<InvariantViolation>) {
        let c = &self.state.citizens;
        let now = self.state.tick.0;
        let stale = c.next_tick.iter().filter(|&&t| t <= now).count();
        if stale > 0 {
            self.violation(
                out,
                "E-SIM-0004",
                "citizen.has_one_pending_event",
                format!("{stale} citizens have no future event"),
            );
        }
        if self.queued_events() != c.len() {
            self.violation(
                out,
                "E-SIM-0004",
                "citizen.has_one_pending_event",
                format!(
                    "queue holds {} events for {} citizens",
                    self.queued_events(),
                    c.len()
                ),
            );
        }
    }

    /// Every car has exactly one owner and is where the owner is: parked
    /// at the owner's building, or on the road with them.
    fn check_cars(&self, out: &mut Vec<InvariantViolation>) {
        let cars = &self.state.cars;
        let cit = &self.state.citizens;
        let mut bad = 0usize;
        let mut first = String::new();
        for car in 0..cars.len() {
            let owner = cars.owner[car] as usize;
            let travelling = cit.state.get(owner) == Some(&(CitizenState::Travelling as u8));
            let ok = cit.car.get(owner) == Some(&(car as u32))
                && if travelling {
                    cars.parked_at[car] == NO_BUILDING
                } else {
                    cars.parked_at[car] == cit.location[owner]
                };
            if !ok {
                bad += 1;
                if first.is_empty() {
                    first = format!("car {car} of citizen {owner}");
                }
            }
        }
        let owners = cit
            .car
            .iter()
            .filter(|&&c| c != crate::cars::NO_CAR)
            .count();
        if owners != cars.len() {
            bad += 1;
            first = format!("{owners} owners for {} cars", cars.len());
        }
        if bad > 0 {
            self.violation(
                out,
                "E-SIM-0006",
                "car.with_its_owner",
                format!("{bad} cars are not with their owner, first: {first}"),
            );
        }
    }

    /// Cars on the road stay on the asphalt, on lanes right of the centre
    /// line (E-SIM-0007), and never come closer than one car length to
    /// the one ahead; no two of them hold the same element at once
    /// (E-SIM-0008).
    fn check_traffic(&self, out: &mut Vec<InvariantViolation>) {
        use crate::roads::Elem;
        use crate::traffic::{hop_elem, locate};
        let now = self.now_ms();
        let car_len = i64::from(self.content.balance.traffic.car_length_dm);
        let (mut off, mut first_off) = (0, String::new());
        let (mut close, mut first_close) = (0, String::new());
        for city in 0..self.roads.len() {
            let net = &self.roads[city];
            for (e, a, b) in self.occupancy[city].collisions() {
                close += 1;
                if first_close.is_empty() {
                    first_close = format!(
                        "city {city} element {e}: cars {} and {} at once",
                        a.car, b.car
                    );
                }
            }
            let mut on_lanes: Vec<(u32, i64, u32)> = Vec::new();
            for (&car, trip) in self
                .state
                .cars
                .trips
                .iter()
                .filter(|t| usize::from(t.1.city) == city)
            {
                let Some(at) = locate(net, trip, now) else {
                    continue;
                };
                let e = hop_elem(net, trip, at.hop.unwrap_or(0));
                let ok = match e {
                    Elem::Cell { dir, k } => {
                        let (d, side) = net.lane_check(dir, at.at);
                        let hr = net.ways[net.dirs[dir as usize].way as usize].half_road_dm;
                        on_lanes.push((
                            dir,
                            net.dirs[dir as usize].bounds[k as usize] + at.along_dm,
                            car,
                        ));
                        side == 1 && d <= hr
                    }
                    Elem::Junction { j, .. } => net.on_junction(j, at.at),
                };
                if !ok {
                    off += 1;
                    if first_off.is_empty() {
                        first_off = format!("car {car} in city {city} at {:?} on {e:?}", at.at);
                    }
                }
            }
            on_lanes.sort_unstable();
            for w in on_lanes.windows(2) {
                if w[0].0 == w[1].0 && w[1].1 - w[0].1 < car_len {
                    close += 1;
                    if first_close.is_empty() {
                        first_close = format!(
                            "cars {} and {} in city {city} only {} dm apart on lane {}",
                            w[0].2,
                            w[1].2,
                            w[1].1 - w[0].1,
                            w[0].0
                        );
                    }
                }
            }
        }
        if off > 0 {
            self.violation(
                out,
                "E-SIM-0007",
                "traffic.on_road",
                format!("{off} cars off their lane, first: {first_off}"),
            );
        }
        if close > 0 {
            self.violation(
                out,
                "E-SIM-0008",
                "traffic.no_overlap",
                format!("{close} pairs of cars too close, first: {first_close}"),
            );
        }
    }

    /// People on foot keep to the sidewalk and cross only at crossings,
    /// in a gap between cars or in their green; cars enter junctions with
    /// lights only on green.
    fn check_parking(&self, out: &mut Vec<InvariantViolation>) {
        let (bad, first) = self.parking_faults();
        if bad > 0 {
            self.violation(
                out,
                "E-SIM-0011",
                "parking.stand",
                format!("{bad} faults with parking stands, first: {first}"),
            );
        }
    }

    fn check_walks(&self, out: &mut Vec<InvariantViolation>) {
        use crate::pedestrians::{LegKind, crossing_ok};
        use crate::roads::{Elem, lateral};
        use crate::traffic::hop_elem;
        use crate::walkways::EdgeKind;
        let now = self.now_ms();
        let (mut bad, mut first) = (0, String::new());
        for (&c, w) in &self.state.walks {
            let city = usize::from(w.city);
            let net = &self.roads[city];
            for l in &w.legs {
                let wrong = match l.kind {
                    LegKind::Cross { junction, edge, .. } => {
                        net.walk.edges[edge as usize].kind != EdgeKind::Crossing
                            || !crossing_ok(net, &self.occupancy[city], junction, l.in_ms, l.out_ms)
                    }
                    LegKind::Walk {
                        edge, from_s, to_s, ..
                    } if l.in_ms <= now && now < l.out_ms => {
                        let e = &net.walk.edges[edge as usize];
                        match e.kind {
                            EdgeKind::Crossing => true,
                            EdgeKind::Corner => false,
                            EdgeKind::Sidewalk
                                if net.ways[e.way as usize].squeezed
                                    [usize::from(net.walk.side_edge[e.way as usize][1] == edge)] =>
                            {
                                false
                            }
                            EdgeKind::Sidewalk => {
                                let way = &net.ways[e.way as usize];
                                let d = (l.out_ms - l.in_ms).max(1);
                                let s = from_s
                                    + (to_s - from_s) * (now - l.in_ms) as i64 / d as i64;
                                // half a metre of play: where a way ends in a
                                // short hook the sidewalk line cuts the bend
                                let (off, _) = lateral(&way.centre, e.point(s));
                                off < way.kerb_dm - WALK_PLAY_DM
                                    || off > way.half_width_dm + WALK_PLAY_DM
                            }
                        }
                    }
                    _ => false,
                };
                if wrong {
                    bad += 1;
                    if first.is_empty() {
                        first = format!(
                            "citizen {c} in city {city}: {} from {} to {} ms",
                            l.kind.name(),
                            l.in_ms,
                            l.out_ms
                        );
                    }
                }
            }
        }
        if bad > 0 {
            self.violation(
                out,
                "E-SIM-0009",
                "walk.safe",
                format!("{bad} legs off the sidewalk or across against traffic, first: {first}"),
            );
        }
        let headway = self.rules.headway_ms;
        let (mut red, mut first_red) = (0, String::new());
        for (&car, trip) in &self.state.cars.trips {
            let net = &self.roads[usize::from(trip.city)];
            for (i, h) in trip.hops.iter().enumerate() {
                if let Elem::Junction { j, from, .. } = hop_elem(net, trip, i)
                    && net.junctions[j as usize].signal
                {
                    let arm = net.dirs[from as usize].to_arm;
                    if net.signal_car(j, arm, h.in_ms, h.out_ms + headway - h.in_ms) != h.in_ms {
                        red += 1;
                        if first_red.is_empty() {
                            first_red = format!(
                                "car {car} into junction {j} of city {} at {} ms",
                                trip.city, h.in_ms
                            );
                        }
                    }
                }
            }
        }
        if red > 0 {
            self.violation(
                out,
                "E-SIM-0010",
                "traffic.red_light",
                format!("{red} cars into a junction on red, first: {first_red}"),
            );
        }
    }

    fn check_capacity(&self, out: &mut Vec<InvariantViolation>) {
        let types: Vec<&content::Building> = self.content.buildings.values().collect();
        let mut residents = vec![0u32; self.state.buildings.len()];
        let mut workers = vec![0u32; self.state.buildings.len()];
        let c = &self.state.citizens;
        for i in 0..c.len() {
            if let Some(r) = residents.get_mut(c.home[i] as usize) {
                *r += 1;
            }
            if let Some(w) = workers.get_mut(c.work[i] as usize) {
                *w += 1;
            }
        }
        for (i, b) in self.state.buildings.iter().enumerate() {
            let ty = types[b.type_index as usize];
            if residents[i] != b.residents || workers[i] != b.workers {
                self.violation(
                    out,
                    "E-SIM-0005",
                    "building.capacity_respected",
                    format!("building {i} counts do not match its citizens"),
                );
            }
            if b.residents > ty.residents || b.workers > ty.jobs {
                self.violation(
                    out,
                    "E-SIM-0005",
                    "building.capacity_respected",
                    format!("building {i} is over capacity"),
                );
            }
        }
    }
}
