//! Track G (Spur G), section S5: lines with timetable and cut-off, line trucks (uses engine/timetable).
//!
//! Owned by track G. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).
//!
//! A line is a round with one vehicle (decision 51): it leaves its start
//! site at each departure of its timetable (local time of the start site,
//! weekdays per departure, decision 52), drives to the other site, turns
//! round and drives back. Each departure has a cut-off; what is ready at
//! the gate by then goes along, express first when space is short
//! (decision 48), and on the way back full containers before empty ones
//! above the own need of the site (decision 49). A line runs even when
//! empty (decision 50). Slowness comes only from the timetable: nothing in
//! this file knows a firm or the state post (G-23, G-70).

use super::network::{self, LinkSpec};
use super::{Cx, Out};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::chain::{
    ChuteTarget, Conveyance, Departure, Dock, LineCancelReason, LineInfoView, LineRow,
    LineState as RunState, LineTrip, Place, TransportMode, UnitStatus,
};
use protocol::{
    CitizenId, CityId, EventId, FirmId, LineId, Reject, RejectCode, SiteId, Tick, UnitId,
    VehicleId,
};
use crate::query::QueryError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `LineState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 2;

/// State of track G. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineState {
    /// Id of the next new line.
    pub next_id: u32,
    pub lines: BTreeMap<LineId, Line>,
    /// The trip of each line under way.
    pub trips: BTreeMap<LineId, Trip>,
    /// Lines whose vehicle stands at the far site, waiting for the return.
    pub at_far: std::collections::BTreeSet<LineId>,
}

/// A line vehicle under way with its load.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    pub vehicle: VehicleId,
    pub driver: CitizenId,
    /// The return trip of the round.
    pub back: bool,
    /// Where the trip goes.
    pub to: SiteId,
    pub departed: Tick,
    pub arrives: Tick,
    pub units: Vec<UnitId>,
}

/// A line of a firm between two of its sites.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub firm: FirmId,
    pub from: SiteId,
    pub to: SiteId,
    /// City of the start site: its local time sets the departures.
    pub from_city: CityId,
    pub mode: TransportMode,
    /// Departures in local minutes of the start site, sorted, no repeats.
    pub departures: Vec<Departure>,
    /// Cut-off before each departure in minutes (decision 45).
    pub cutoff_minutes: u16,
    /// Planned travel time one way on a free road, in ticks.
    pub drive_ticks: u64,
    /// Vehicle of the round (decision 51); none until one is assigned.
    pub vehicle: Option<VehicleId>,
    /// Driver of the round; none until one is assigned.
    pub driver: Option<CitizenId>,
}

/// Game values of the lines, from `balance/lines.ron` (G-66).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRules {
    /// Time to load or unload one roll cage, in seconds.
    pub rollcage_load_seconds: u64,
    /// Roll cages one line vehicle takes at most (turn-round time).
    pub vehicle_slots: u64,
    /// Planned handling time of a site after an arrival, in minutes.
    pub site_handling_minutes: u64,
}

impl LineRules {
    /// The values of the acceptance criteria, for tests without content.
    #[cfg(test)]
    const INTERIM: LineRules = LineRules {
        rollcage_load_seconds: 60,
        vehicle_slots: 18,
        site_handling_minutes: 60,
    };

    /// Ticks the vehicle stands at the far site: unload and load a full
    /// vehicle.
    pub fn turn_ticks(&self, seconds_per_tick: u64) -> u64 {
        (2 * self.vehicle_slots * self.rollcage_load_seconds).div_ceil(seconds_per_tick.max(1))
    }
}

/// The rules of the game's lines.
pub(crate) fn rules(g: &Game) -> LineRules {
    let b = &g.content().chain.lines;
    LineRules {
        rollcage_load_seconds: u64::from(b.rollcage_load_seconds),
        vehicle_slots: u64::from(b.turn_rollcages),
        site_handling_minutes: u64::from(b.site_handling_minutes),
    }
}

// ----- time -----

/// Period of all timetables: one game week in ticks.
pub(crate) fn period(g: &Game) -> u64 {
    let c = &g.rules.clock;
    c.days_per_week * c.ticks_per_day
}

/// Clock values the timetable needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Week {
    pub ticks_per_day: u64,
    pub days_per_week: u64,
    pub seconds_per_tick: u64,
}

impl Week {
    pub fn of(g: &Game) -> Week {
        let c = &g.rules.clock;
        Week {
            ticks_per_day: c.ticks_per_day,
            days_per_week: c.days_per_week,
            seconds_per_tick: c.seconds_per_tick,
        }
    }

    pub fn period(self) -> u64 {
        self.ticks_per_day * self.days_per_week
    }

    /// Ticks of whole minutes, rounded up.
    pub fn minutes(self, minutes: u64) -> u64 {
        (minutes * 60).div_ceil(self.seconds_per_tick.max(1))
    }

    /// Whether `weekdays` holds weekday `day` (bit 0 = first day). No bit
    /// set means every day (decision 52: daily by default).
    pub fn runs_on(self, weekdays: u8, day: u64) -> bool {
        weekdays == 0 || weekdays & (1 << day) != 0
    }

    /// The departures of a timetable as world ticks inside the period,
    /// sorted. `offset_minutes` is how far the start site's local time is
    /// ahead of world time.
    pub fn world_departures(self, deps: &[Departure], offset_minutes: i32) -> Vec<u64> {
        let period = self.period() as i64;
        let offset = i64::from(offset_minutes) * 60 / self.seconds_per_tick.max(1) as i64;
        let mut out: Vec<u64> = deps
            .iter()
            .flat_map(|d| {
                (0..self.days_per_week)
                    .filter(move |&day| self.runs_on(d.weekdays, day))
                    .map(move |day| {
                        let local = (day * self.ticks_per_day + self.minutes(u64::from(d.minute))) as i64;
                        (local - offset).rem_euclid(period) as u64
                    })
            })
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}

/// The two directions of every line as links of the firm networks.
pub(crate) fn link_specs(g: &Game) -> Vec<(FirmId, LinkSpec)> {
    let week = Week::of(g);
    let turn = rules(g).turn_ticks(week.seconds_per_tick);
    g.state
        .chain
        .line
        .lines
        .iter()
        .flat_map(|(&id, l)| {
            let offset = g.local.offset_minutes(l.from_city.index());
            specs(id, l, week, offset, turn).into_iter().map(move |s| (l.firm, s))
        })
        .collect()
}

/// Outbound and return link of one line. The return leaves the far site
/// after the drive and the turn-round time.
pub fn specs(id: LineId, l: &Line, week: Week, offset_minutes: i32, turn: u64) -> [LinkSpec; 2] {
    let out = week.world_departures(&l.departures, offset_minutes);
    let period = week.period();
    let mut back: Vec<u64> = out.iter().map(|&d| (d + l.drive_ticks + turn) % period).collect();
    back.sort_unstable();
    let cutoff = week.minutes(u64::from(l.cutoff_minutes));
    let spec = |back_trip: bool, departures: Vec<u64>| LinkSpec {
        line: id,
        back: back_trip,
        from: if back_trip { l.to } else { l.from },
        to: if back_trip { l.from } else { l.to },
        mode: l.mode,
        duration: l.drive_ticks.max(1),
        cutoff,
        cost: 0,
        departures,
    };
    [spec(false, out), spec(true, back)]
}

// ----- line.set -----

/// A site as `line.set` needs it. Provided by track B (`site.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SiteRef {
    pub firm: FirmId,
    pub city: CityId,
    /// Loading gates with an access road (G-12).
    pub docks: u16,
}

/// Why `line.set` is refused. Every value maps to one rejection code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineError {
    UnknownLine,
    NotOwnLine,
    SameSite,
    UnknownSite(SiteId),
    NotOwnSite(SiteId),
    NoDock(SiteId),
    NoDeparture,
    BadTime,
    ModeUnavailable,
    NoRoad,
    TimetableOverlap,
}

impl LineError {
    /// The rejection of the command.
    pub fn reject(self) -> Reject {
        Reject::new(match self {
            LineError::UnknownLine => RejectCode::UnknownLine,
            LineError::NotOwnLine => RejectCode::NotOwner,
            LineError::NotOwnSite(_) => RejectCode::LineSetNotOwnSite,
            LineError::SameSite => RejectCode::LineSetSameSite,
            LineError::UnknownSite(_) => RejectCode::LineSetUnknownSite,
            LineError::NoDock(_) => RejectCode::LineSetNoDock,
            LineError::NoDeparture => RejectCode::LineSetNoDeparture,
            LineError::BadTime => RejectCode::LineSetBadTime,
            LineError::ModeUnavailable => RejectCode::LineSetModeUnavailable,
            LineError::NoRoad => RejectCode::LineSetNoRoad,
            LineError::TimetableOverlap => RejectCode::LineSetTimetableOverlap,
        })
    }
}

/// What `line.set` asks for, with everything it reads from the world.
#[derive(Clone, Debug)]
pub struct LineRequest<'a> {
    pub firm: FirmId,
    /// Owner of the line to change, if it is a change.
    pub existing: Option<Option<FirmId>>,
    pub from: SiteId,
    pub to: SiteId,
    pub from_site: Option<SiteRef>,
    pub to_site: Option<SiteRef>,
    pub mode: TransportMode,
    pub departures: &'a [Departure],
    pub cutoff_minutes: u16,
    /// Free-road travel time in ticks, `None` when no road joins the sites.
    pub drive_ticks: Option<u64>,
}

/// Check a `line.set` and return the new line. Pure: the world is read by
/// the caller.
pub fn validate(r: &LineRequest, week: Week, turn: u64) -> Result<Line, LineError> {
    match r.existing {
        Some(None) => return Err(LineError::UnknownLine),
        Some(Some(owner)) if owner != r.firm => return Err(LineError::NotOwnLine),
        _ => {}
    }
    if r.from == r.to {
        return Err(LineError::SameSite);
    }
    let mut ends = [(r.from, r.from_site), (r.to, r.to_site)].into_iter().map(|(id, s)| {
        let s = s.ok_or(LineError::UnknownSite(id))?;
        if s.firm != r.firm {
            return Err(LineError::NotOwnSite(id));
        }
        if s.docks == 0 {
            return Err(LineError::NoDock(id));
        }
        Ok(s)
    });
    let from = ends.next().expect("two ends")?;
    ends.next().expect("two ends")?;
    if r.departures.is_empty() {
        return Err(LineError::NoDeparture);
    }
    let day_minutes = week.ticks_per_day * week.seconds_per_tick / 60;
    let all_days = (1u16 << week.days_per_week) - 1;
    if r.departures
        .iter()
        .any(|d| u64::from(d.minute) >= day_minutes || u16::from(d.weekdays) > all_days)
        || u64::from(r.cutoff_minutes) >= day_minutes
    {
        return Err(LineError::BadTime);
    }
    // Only roads in track G; rail, sea and air are track H (G-49).
    if r.mode != TransportMode::Road {
        return Err(LineError::ModeUnavailable);
    }
    let drive = r.drive_ticks.ok_or(LineError::NoRoad)?.max(1);
    let mut departures = r.departures.to_vec();
    departures.sort_unstable();
    departures.dedup();
    // One vehicle drives the round: two departures must lie at least one
    // round apart (G-13). Offsets do not change distances.
    let deps = week.world_departures(&departures, 0);
    let round = 2 * drive + turn;
    let period = week.period();
    let tight = deps.len() > 1 && (0..deps.len()).any(|i| {
        let next = deps.get(i + 1).copied().unwrap_or(deps[0] + period);
        next - deps[i] < round
    });
    if tight || (deps.len() == 1 && period < round) {
        return Err(LineError::TimetableOverlap);
    }
    Ok(Line {
        firm: r.firm,
        from: r.from,
        to: r.to,
        from_city: from.city,
        mode: r.mode,
        departures,
        cutoff_minutes: r.cutoff_minutes,
        drive_ticks: drive,
        vehicle: None,
        driver: None,
    })
}

/// A site of the world as `line.set` reads it (track B). A site that is
/// closing takes no new line.
pub(crate) fn site_ref(g: &Game, site: SiteId) -> Option<SiteRef> {
    let s = super::site::site(g, site).filter(|s| !s.closing)?;
    Some(SiteRef {
        firm: s.firm,
        city: s.city,
        docks: u16::from(s.contents.loading),
    })
}

/// Free-road travel time between two sites in ticks (G-30). Within a city
/// the street distance between the sites (their city centre while one has
/// no position); between cities the planet's road network. `None` when no
/// road joins them.
pub(crate) fn drive_ticks(g: &Game, from: SiteId, to: SiteId) -> Option<u64> {
    use super::site::{city_of, position};
    let (a, b) = (city_of(g, from)?, city_of(g, to)?);
    if a == b {
        let centre = g.state.cities[a.index()].center;
        let pa = position(g, from).unwrap_or(centre);
        let pb = position(g, to).unwrap_or(centre);
        return Some(g.rules.travel_ticks(pa.manhattan_m(pb), protocol::TravelMode::Car));
    }
    let (ta, tb) = (*g.land.towns.get(a.index())?, *g.land.towns.get(b.index())?);
    let route = g.land.network().route(&g.land.world, ta, tb, Some(planet::network::Mode::Road))?;
    let seconds = u64::try_from(route.minutes).ok()? * 60;
    Some(seconds.div_ceil(g.rules.clock.seconds_per_tick.max(1)).max(1))
}

// ----- loading -----

/// A container ready at a gate, as the loading sees it (track E).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub unit: UnitId,
    /// Holds at least one express shipment.
    pub express: bool,
    /// An empty roll cage going back.
    pub empty: bool,
    /// When it was put at the gate.
    pub ready: Tick,
}

/// What one departure takes along.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadPlan {
    pub load: Vec<UnitId>,
    /// Full containers ready before the cut-off that did not fit (G-25).
    pub left_behind: Vec<UnitId>,
}

/// Plan the loading of one departure with `slots` places: only what was
/// ready by `cutoff` (G-20); full containers with express first (G-26),
/// then the other full ones in the order they were ready (G-38), then
/// empty ones, keeping `keep_empty` at the site for its own need (G-41).
pub fn plan_load(cands: &[Candidate], slots: usize, cutoff: Tick, keep_empty: usize) -> LoadPlan {
    let mut full: Vec<&Candidate> = cands.iter().filter(|c| !c.empty && c.ready <= cutoff).collect();
    full.sort_by_key(|c| (!c.express, c.ready, c.unit));
    let mut empty: Vec<&Candidate> = cands.iter().filter(|c| c.empty).collect();
    empty.sort_by_key(|c| c.unit);
    let spare = empty.len().saturating_sub(keep_empty);
    let mut plan = LoadPlan::default();
    for c in full {
        if plan.load.len() < slots {
            plan.load.push(c.unit);
        } else {
            plan.left_behind.push(c.unit);
        }
    }
    let room = slots - plan.load.len();
    plan.load.extend(empty.iter().take(spare.min(room)).map(|c| c.unit));
    plan
}

/// Ticks to load or unload `units` roll cages (G-28, G-53).
pub fn load_ticks(rules: &LineRules, units: u64, seconds_per_tick: u64) -> u64 {
    (units * rules.rollcage_load_seconds).div_ceil(seconds_per_tick.max(1))
}

// ----- hooks -----

/// Every tick: trips that are due arrive, then departures that are due
/// leave (decisions 50, 51).
pub(crate) fn step(g: &mut Game, tick: Tick, out: &mut Out) {
    let due: Vec<LineId> = g
        .state
        .chain
        .line
        .trips
        .iter()
        .filter(|(_, t)| t.arrives <= tick)
        .map(|(&id, _)| id)
        .collect();
    for id in due {
        arrive(g, id, out);
    }
    let week = Week::of(g);
    let now = tick.0 % week.period();
    let turn = rules(g).turn_ticks(week.seconds_per_tick);
    let mut leaving = Vec::new();
    for (&id, l) in &g.state.chain.line.lines {
        let offset = g.local.offset_minutes(l.from_city.index());
        for spec in specs(id, l, week, offset, turn) {
            if spec.departures.contains(&now) {
                leaving.push((id, spec.back));
            }
        }
    }
    for (id, back) in leaving {
        depart(g, id, back, tick, out);
    }
}

fn rule(name: &str) -> protocol::Cause {
    protocol::Cause::Rule { rule: name.to_string() }
}

/// A departure of a line from its start (`back` false) or far site. Falls
/// out with `line.cancelled` without vehicle, driver or an open site, or
/// while the vehicle is still under way (G-29, G-55, G-05).
fn depart(g: &mut Game, id: LineId, back: bool, tick: Tick, out: &mut Out) {
    let Some(l) = g.state.chain.line.lines.get(&id).cloned() else {
        return;
    };
    // The round alternates: out from the start, back once the vehicle
    // stands at the far site. A return with the vehicle at home is no
    // departure at all.
    if back != g.state.chain.line.at_far.contains(&id) {
        if back {
            return;
        }
        let reason = LineCancelReason::NoVehicle;
        out.push((rule("line.timetable"), protocol::Event::LineCancelled { line: id, reason }));
        return;
    }
    let (from, to) = if back { (l.to, l.from) } else { (l.from, l.to) };
    let open = |s| super::site::site(g, s).is_some_and(|s| !s.closing);
    let own_vehicle = l
        .vehicle
        .filter(|v| g.state.vehicles.iter().any(|r| r.id == *v && r.owner == l.firm));
    let reason = if !open(from) || !open(to) {
        Some(LineCancelReason::SiteClosed)
    } else if own_vehicle.is_none()
        || g.state.chain.line.trips.contains_key(&id)
        || g.state.chain.tour.running().any(|t| Some(t.vehicle) == own_vehicle)
    {
        Some(LineCancelReason::NoVehicle)
    } else if !l.driver.is_some_and(|d| {
        // The round starts with the driver's shift at the start site; the
        // return belongs to the same round.
        (back || super::staff::drivers_on_shift(g, from, tick).contains(&d))
            && !super::tour::driver_busy(g, d)
    }) {
        Some(LineCancelReason::NoDriver)
    } else {
        None
    };
    let (Some(vehicle), Some(driver), None) = (own_vehicle, l.driver, reason) else {
        let reason = reason.unwrap_or(LineCancelReason::NoVehicle);
        out.push((rule("line.timetable"), protocol::Event::LineCancelled { line: id, reason }));
        return;
    };
    let cands = candidates(g, &l, id, back, from, tick);
    let r = rules(g);
    let keep = usize::from(g.content().chain.lines.units_low_threshold);
    let plan = plan_load(&cands, r.vehicle_slots as usize, tick, keep);
    let cause = rule("line.timetable");
    for &unit in &plan.load {
        if let Some(u) = g.state.chain.units.units.get_mut(&unit) {
            u.state = UnitStatus::Loaded;
            u.at = Place::Vehicle(vehicle);
        }
        out.push((
            cause.clone(),
            protocol::Event::UnitLoaded { unit, at: Dock::Site(from), into: Conveyance::Vehicle(vehicle) },
        ));
    }
    let week = Week::of(g);
    let handling = load_ticks(&r, 2 * plan.load.len() as u64, week.seconds_per_tick);
    let arrives = Tick(tick.0 + l.drive_ticks.max(1) + handling);
    out.push((
        cause,
        protocol::Event::LineDeparted {
            line: id,
            vehicle,
            driver,
            units: plan.load.len() as u32,
            late_ticks: 0,
            left_behind: plan.left_behind.clone(),
        },
    ));
    g.state.chain.line.at_far.remove(&id);
    g.state.chain.line.trips.insert(
        id,
        Trip { vehicle, driver, back, to, departed: tick, arrives, units: plan.load },
    );
}

/// The containers at `from` this departure may take: closed ones whose
/// next hop is this line in this direction, and empties for the far site
/// (G-37). Readiness is the tick of the departure until track E records
/// when a container was closed (G-20).
fn candidates(g: &Game, l: &Line, id: LineId, back: bool, from: SiteId, tick: Tick) -> Vec<Candidate> {
    g.state
        .chain
        .units
        .units
        .values()
        .filter(|u| u.firm == l.firm && u.site == from && u.at == Place::Store(from))
        .filter_map(|u| {
            let empty = u.state == UnitStatus::Empty;
            let takes = match (u.state, u.target) {
                (UnitStatus::Empty, _) => true,
                (UnitStatus::Closed, Some(ChuteTarget::Site(x))) => matches!(
                    network::next_to_site(g, l.firm, from, x, tick, false),
                    network::Next::Hop(h) if h.line == id && h.back == back
                ),
                _ => false,
            };
            takes.then_some(Candidate { unit: u.id, express: false, empty, ready: tick })
        })
        .collect()
}

/// A trip reaches its far site: the containers are unloaded into its store
/// and belong to its stock (G-33).
fn arrive(g: &mut Game, id: LineId, out: &mut Out) {
    let Some(trip) = g.state.chain.line.trips.remove(&id) else {
        return;
    };
    let site = trip.to;
    if !trip.back {
        g.state.chain.line.at_far.insert(id);
    }
    let cause = rule("line.timetable");
    for &unit in &trip.units {
        if let Some(u) = g.state.chain.units.units.get_mut(&unit) {
            u.state = if u.is_empty() { UnitStatus::Empty } else { UnitStatus::Closed };
            u.at = Place::Store(site);
            u.site = site;
        }
        out.push((
            cause.clone(),
            protocol::Event::UnitUnloaded { unit, at: Dock::Site(site), from: Conveyance::Vehicle(trip.vehicle) },
        ));
    }
    out.push((
        cause,
        protocol::Event::LineArrived {
            line: id,
            vehicle: trip.vehicle,
            site,
            units: trip.units.len() as u32,
            late_ticks: 0,
        },
    ));
}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `line.set`. Takes the fields of the command one by one like every
/// other command of the chain.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_line_set(
    g: &mut Game,
    cx: &mut Cx,
    line: Option<LineId>,
    from: SiteId,
    to: SiteId,
    mode: TransportMode,
    departures: &[Departure],
    cutoff_minutes: u16,
    vehicle: Option<VehicleId>,
    driver: Option<CitizenId>,
) -> Result<(), Reject> {
    let week = Week::of(g);
    let request = LineRequest {
        firm: cx.firm,
        existing: line.map(|id| g.state.chain.line.lines.get(&id).map(|l| l.firm)),
        from,
        to,
        from_site: site_ref(g, from),
        to_site: site_ref(g, to),
        mode,
        departures,
        cutoff_minutes,
        drive_ticks: drive_ticks(g, from, to),
    };
    let mut new = validate(&request, week, rules(g).turn_ticks(week.seconds_per_tick))
        .map_err(LineError::reject)?;
    crew_check(g, cx.firm, line, &new, vehicle, driver, week)?;
    new.vehicle = vehicle;
    new.driver = driver;
    let lines = &mut g.state.chain.line;
    let id = line.unwrap_or_else(|| {
        let id = LineId(lines.next_id);
        lines.next_id += 1;
        id
    });
    lines.lines.insert(id, new);
    network::invalidate(g);
    cx.emit(protocol::Event::LineChanged { line: id, from, to });
    Ok(())
}

/// Vehicle and driver of a line (G-15 to G-18): the firm's own vehicle of
/// a class that suits the mode, used by no other line, and a round trip
/// that fits into one shift of the driver.
fn crew_check(
    g: &Game,
    firm: FirmId,
    line: Option<LineId>,
    new: &Line,
    vehicle: Option<VehicleId>,
    driver: Option<CitizenId>,
    week: Week,
) -> Result<(), Reject> {
    use content::VehicleClass as C;
    if let Some(v) = vehicle {
        let Some(rec) = g.state.vehicles.iter().find(|r| r.id == v && r.owner == firm) else {
            return Err(Reject::new(RejectCode::LineSetUnknownVehicle));
        };
        let class = g.content().vehicles.get(&rec.model).map(|m| m.class);
        let suits = match new.mode {
            TransportMode::Road => matches!(class, Some(C::Van | C::Transporter | C::Truck)),
            TransportMode::Rail => class == Some(C::Wagon),
            TransportMode::Sea => class == Some(C::Ship),
            TransportMode::Air => class == Some(C::Plane),
        };
        if !suits {
            return Err(Reject::new(RejectCode::LineSetVehicleUnsuited));
        }
        let other = g.state.chain.line.lines.iter().any(|(&id, l)| Some(id) != line && l.vehicle == Some(v));
        if other {
            return Err(Reject::new(RejectCode::LineSetVehicleBusy));
        }
    }
    if driver.is_some() {
        let turn = rules(g).turn_ticks(week.seconds_per_tick);
        let round_minutes = (2 * new.drive_ticks + turn) * week.seconds_per_tick / 60;
        let shift = u64::from(g.content().balance.citizens.shift_minutes);
        if round_minutes > shift {
            return Err(Reject::new(RejectCode::LineSetShiftTooShort));
        }
    }
    Ok(())
}

/// `line.remove`: the line ends at once; shipments waiting for it are
/// routed anew with the next lookup.
pub(crate) fn cmd_line_remove(g: &mut Game, cx: &mut Cx, line: LineId) -> Result<(), Reject> {
    match g.state.chain.line.lines.get(&line) {
        None => return Err(LineError::UnknownLine.reject()),
        Some(l) if l.firm != cx.firm => return Err(LineError::NotOwnLine.reject()),
        Some(_) => {}
    }
    // A trip under way still drives to its end and unloads there: its
    // containers never stay in the vehicle.
    g.state.chain.line.lines.remove(&line);
    g.state.chain.line.at_far.remove(&line);
    network::invalidate(g);
    cx.emit(protocol::Event::LineRemoved { line });
    Ok(())
}

/// A line as `firm.network` and `line.info` show it. Arrivals are local
/// minutes of the far site.
pub(crate) fn row(g: &Game, id: LineId, l: &Line) -> LineRow {
    let week = Week::of(g);
    let to_city = site_ref(g, l.to).map_or(l.from_city, |s| s.city);
    let shift = i64::from(g.local.offset_minutes(to_city.index()))
        - i64::from(g.local.offset_minutes(l.from_city.index()));
    let drive_minutes = (l.drive_ticks * week.seconds_per_tick / 60) as i64;
    let arrivals = l
        .departures
        .iter()
        .map(|d| (i64::from(d.minute) + drive_minutes + shift).rem_euclid(24 * 60) as u16)
        .collect();
    let (state, reason) = match (l.vehicle, l.driver) {
        (None, _) => (RunState::Inactive, Some(protocol::chain::LineCancelReason::NoVehicle)),
        (_, None) => (RunState::Inactive, Some(protocol::chain::LineCancelReason::NoDriver)),
        _ => (RunState::Active, None),
    };
    LineRow {
        line: id,
        from: l.from,
        to: l.to,
        mode: l.mode,
        departures: l.departures.clone(),
        arrivals,
        cutoff_minutes: l.cutoff_minutes,
        vehicle: l.vehicle,
        driver: l.driver,
        state,
        reason,
    }
}

/// `query.line.info`: one line with its trip under way; `line: null` when
/// there is no such line.
pub(crate) fn query_line_info(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let id = LineId(crate::query::arg_u64(args, "line")? as u32);
    let trip = g.state.chain.line.trips.get(&id).map(|t| {
        let total = t.arrives.0.saturating_sub(t.departed.0).max(1);
        let done = g.state.tick.0.saturating_sub(t.departed.0).min(total);
        LineTrip {
            vehicle: t.vehicle,
            driver: Some(t.driver),
            departed: t.departed,
            arrives: t.arrives,
            progress_permille: (done * 1000 / total) as u16,
        }
    });
    let view = LineInfoView {
        implemented: true,
        line: g.state.chain.line.lines.get(&id).map(|l| row(g, id, l)),
        trip,
    };
    Ok(serde_json::to_value(view).expect("views serialize"))
}

// Events of this track: `line.departed`, `line.arrived`, `line.changed`, `line.removed`.

#[cfg(feature = "testkit")]
pub mod testkit {
    use super::*;
    use protocol::UnitKindId;

    /// A roll cage of `firm` in the store of `site`: closed for `target`
    /// (stands in for track E's closing at the gate), or empty.
    pub fn with_roll_cage(g: &mut Game, firm: FirmId, site: SiteId, target: Option<SiteId>) -> UnitId {
        let units = &mut g.state.chain.units;
        let id = units.create(UnitKindId("roll_cage".into()), firm, site);
        let u = units.units.get_mut(&id).expect("just made");
        u.at = Place::Store(site);
        match target {
            Some(t) => {
                u.state = UnitStatus::Closed;
                u.target = Some(ChuteTarget::Site(t));
            }
            None => u.state = UnitStatus::Empty,
        }
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEEK: Week = Week {
        ticks_per_day: 8_640,
        days_per_week: 7,
        seconds_per_tick: 10,
    };
    const HOUR: u64 = 360;

    fn site(firm: u32) -> Option<SiteRef> {
        Some(SiteRef {
            firm: FirmId(firm),
            city: CityId(0),
            docks: 2,
        })
    }

    fn at(minute: u16) -> Departure {
        Departure { minute, weekdays: 0, cutoff_minutes: None }
    }

    fn request(deps: &[Departure]) -> LineRequest<'_> {
        LineRequest {
            firm: FirmId(1),
            existing: None,
            from: SiteId(1),
            to: SiteId(2),
            from_site: site(1),
            to_site: site(1),
            mode: TransportMode::Road,
            departures: deps,
            cutoff_minutes: 30,
            drive_ticks: Some(2 * HOUR),
        }
    }

    fn check(r: &LineRequest) -> Result<Line, LineError> {
        validate(r, WEEK, HOUR)
    }

    #[test]
    fn g06_a_valid_line_is_accepted_with_sorted_departures() {
        let deps = [at(22 * 60), at(10 * 60), at(22 * 60)];
        let line = check(&request(&deps)).unwrap();
        assert_eq!(line.departures, vec![at(10 * 60), at(22 * 60)]);
        assert_eq!(line.drive_ticks, 2 * HOUR);
    }

    #[test]
    fn g08_to_g14_and_g49_every_refusal_has_its_reason() {
        let deps = [at(22 * 60)];
        let mut r = request(&deps);
        r.to = SiteId(1);
        assert_eq!(check(&r), Err(LineError::SameSite));
        let mut r = request(&deps);
        r.to_site = None;
        assert_eq!(check(&r), Err(LineError::UnknownSite(SiteId(2))));
        let mut r = request(&deps);
        r.from_site = site(2);
        assert_eq!(check(&r), Err(LineError::NotOwnSite(SiteId(1))));
        let mut r = request(&deps);
        r.to_site = Some(SiteRef { docks: 0, ..site(1).unwrap() });
        assert_eq!(check(&r), Err(LineError::NoDock(SiteId(2))));
        let mut r = request(&deps);
        r.drive_ticks = None;
        assert_eq!(check(&r), Err(LineError::NoRoad));
        let mut r = request(&deps);
        r.mode = TransportMode::Rail;
        assert_eq!(check(&r), Err(LineError::ModeUnavailable));
        assert_eq!(check(&request(&[])), Err(LineError::NoDeparture));
        assert_eq!(check(&request(&[at(24 * 60)])), Err(LineError::BadTime));
        let bad_days = [Departure { minute: 0, weekdays: 0x80, cutoff_minutes: None }];
        assert_eq!(check(&request(&bad_days)), Err(LineError::BadTime));
        let mut r = request(&deps);
        r.cutoff_minutes = 24 * 60;
        assert_eq!(check(&r), Err(LineError::BadTime));
        // Round: 2 h out, 1 h turn, 2 h back = 5 h.
        assert_eq!(check(&request(&[at(600), at(899)])), Err(LineError::TimetableOverlap));
        assert!(check(&request(&[at(600), at(900)])).is_ok());
        // Across midnight too.
        assert_eq!(check(&request(&[at(22 * 60), at(120)])), Err(LineError::TimetableOverlap));
    }

    #[test]
    fn changing_a_line_needs_an_own_existing_line() {
        let deps = [at(60)];
        let mut r = request(&deps);
        r.existing = Some(None);
        assert_eq!(check(&r), Err(LineError::UnknownLine));
        r.existing = Some(Some(FirmId(2)));
        assert_eq!(check(&r), Err(LineError::NotOwnLine));
        r.existing = Some(Some(FirmId(1)));
        assert!(check(&r).is_ok());
    }

    #[test]
    fn refusals_map_to_rejection_codes() {
        assert_eq!(LineError::SameSite.reject().code, RejectCode::LineSetSameSite);
        assert_eq!(LineError::UnknownLine.reject().code, RejectCode::UnknownLine);
        assert_eq!(LineError::NotOwnSite(SiteId(1)).reject().code, RejectCode::LineSetNotOwnSite);
        assert_eq!(LineError::UnknownSite(SiteId(1)).reject().code, RejectCode::LineSetUnknownSite);
        assert_eq!(LineError::NoRoad.reject().code, RejectCode::LineSetNoRoad);
    }

    #[test]
    fn local_departures_become_world_ticks_on_their_weekdays() {
        // 22:00 local, two hours ahead of world time: 20:00 world.
        let daily = WEEK.world_departures(&[at(22 * 60)], 120);
        assert_eq!(daily.len(), 7);
        assert_eq!(daily[0], 20 * HOUR);
        // 01:00 local, two hours ahead: 23:00 world the day before; the
        // first day's departure wraps to the end of the week.
        let early = WEEK.world_departures(&[Departure { minute: 60, weekdays: 1, cutoff_minutes: None }], 120);
        assert_eq!(early, vec![WEEK.period() - HOUR]);
        // Workdays only (bits 0..=4).
        assert_eq!(WEEK.world_departures(&[Departure { minute: 0, weekdays: 0x1f, cutoff_minutes: None }], 0).len(), 5);
    }

    #[test]
    fn the_return_trip_leaves_after_drive_and_turn() {
        let line = check(&request(&[at(22 * 60)])).unwrap();
        let [out, back] = specs(LineId(4), &line, WEEK, 0, HOUR);
        assert_eq!((out.from, out.to, back.from, back.to), (SiteId(1), SiteId(2), SiteId(2), SiteId(1)));
        assert_eq!(back.departures[0], HOUR, "22:00 + 2 h + 1 h = 01:00");
        assert_eq!(out.cutoff, HOUR / 2);
        assert_eq!(super::network::link(LineId(4), true).0, 9);
    }

    fn cand(unit: u64, express: bool, empty: bool, ready: u64) -> Candidate {
        Candidate {
            unit: UnitId(unit),
            express,
            empty,
            ready: Tick(ready),
        }
    }

    #[test]
    fn g20_g25_g26_express_first_late_ones_stay_and_overflow_is_left_behind() {
        let cands = [
            cand(1, false, false, 10),
            cand(2, false, false, 20),
            cand(3, true, false, 30),
            cand(4, true, false, 200),
        ];
        let plan = plan_load(&cands, 2, Tick(100), 0);
        assert_eq!(plan.load, vec![UnitId(3), UnitId(1)]);
        assert_eq!(plan.left_behind, vec![UnitId(2)]);
    }

    #[test]
    fn g37_g38_g41_empties_after_full_ones_and_above_the_own_need() {
        let mut cands: Vec<Candidate> = (10..20).map(|u| cand(u, false, true, 0)).collect();
        cands.push(cand(1, false, false, 0));
        let plan = plan_load(&cands, 6, Tick(0), 4);
        assert_eq!(plan.load[0], UnitId(1));
        assert_eq!(plan.load.len(), 6);
        let few = plan_load(&cands, 18, Tick(0), 4);
        assert_eq!(few.load.len(), 1 + 6, "keeps 4 of the 10 empties");
        assert!(few.left_behind.is_empty());
    }

    #[test]
    fn g28_loading_time_grows_with_the_containers() {
        let r = LineRules::INTERIM;
        assert_eq!(load_ticks(&r, 6, 10), 6 * load_ticks(&r, 1, 10));
    }
}
