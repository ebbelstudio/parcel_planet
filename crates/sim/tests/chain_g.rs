//! Track G: lines and the firm networks, through commands and queries.
//! Line runs with sites follow once track B gives its sites.

use content::ContentSet;
use protocol::chain::{Departure, TransportMode};
use protocol::*;
use serde_json::json;
use sim::Game;
use std::sync::{Arc, OnceLock};

fn content() -> Arc<ContentSet> {
    static CONTENT: OnceLock<Arc<ContentSet>> = OnceLock::new();
    CONTENT
        .get_or_init(|| Arc::new(ContentSet::load_repo_default().expect("valid content").content))
        .clone()
}

fn new_game() -> Game {
    let mut s = GameSettings::new(11, SetupId::new("small_test").unwrap());
    s.firms = 2;
    Game::new(s, content()).expect("game starts").0
}

fn apply(g: &mut Game, firm: u32, command: Command) -> CommandOutcome {
    let env = CommandEnvelope { version: COMMAND_VERSION, tick: g.tick(), firm: FirmId(firm), seq: 0, command };
    g.apply(&env)
}

fn rejected(outcome: CommandOutcome) -> RejectCode {
    match outcome {
        CommandOutcome::Rejected { reject } => reject.code,
        CommandOutcome::Accepted { events } => panic!("accepted: {events:?}"),
    }
}

#[test]
fn line_commands_refuse_unknown_lines_and_sites_and_change_nothing() {
    let mut g = new_game();
    let before = g.checksum();
    let set = Command::LineSet {
        line: None,
        from: SiteId(1),
        to: SiteId(2),
        mode: TransportMode::Road,
        departures: vec![Departure { minute: 22 * 60, weekdays: 0, cutoff_minutes: None }],
        cutoff_minutes: 30,
        vehicle: None,
        driver: None,
    };
    assert_eq!(rejected(apply(&mut g, 0, set)), RejectCode::LineSetUnknownSite);
    assert_eq!(rejected(apply(&mut g, 0, Command::LineRemove { line: LineId(7) })), RejectCode::UnknownLine);
    assert_eq!(g.checksum(), before);
}

#[test]
fn line_and_network_queries_answer() {
    let g = new_game();
    let info = g.query("line.info", &json!({"line": 7})).expect("line.info");
    assert_eq!(info["implemented"], true);
    assert_eq!(info["line"], json!(null));
    let net = g.query("firm.network", &json!({"firm": 0})).expect("firm.network");
    assert_eq!(net["implemented"], true);
    assert_eq!(net["lines"], json!([]));
    let table = g.query("route.table", &json!({"site": 1})).expect("route.table");
    assert_eq!(table["implemented"], true);
    assert_eq!(table["rows"], json!([]));
}

// ----- with sites (track B) and post codes (track A) -----

use protocol::chain::{LineState, RentKind};
use protocol::{BuildingId, Event, FirmId};
use serde_json::Value;
use sim::chain::site::Contents;
use sim::chain::site::testkit as tk;
use sim::chain::testkit::World;

const F1: u32 = 0;
const F2: u32 = 1;

fn accepted(outcome: CommandOutcome) -> Vec<EventEnvelope> {
    match outcome {
        CommandOutcome::Accepted { events } => events,
        CommandOutcome::Rejected { reject } => panic!("rejected: {reject:?}"),
    }
}

/// A shop (not a kiosk) of a city that no site uses yet.
fn shop(g: &Game, city: u32) -> BuildingId {
    let v = g.query("city.buildings", &json!({ "city": city })).unwrap();
    v["buildings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| {
            let t = b["type"].as_str().unwrap();
            t.starts_with("shop_") && t != "shop_kiosk"
        })
        .map(|b| BuildingId(b["building"].as_u64().unwrap() as u32))
        .find(|&b| {
            (0..2).flat_map(|f| sim::chain::site::sites_of(g, FirmId(f)))
                .all(|s| sim::chain::site::building_of(g, s.id) != Some(b))
        })
        .expect("a free shop")
}

/// A depot: a rented shop with a loading gate and delivery vans, so it
/// takes lines and delivers its district (`loading: false` leaves the gate out).
fn depot(g: &mut Game, firm: u32, city: u32, loading: bool) -> SiteId {
    let b = shop(g, city);
    tk::with_vacant_shop(g, b);
    let site = accepted(apply(g, firm, Command::SiteRent { building: b, kind: RentKind::Shop }))
        .iter()
        .find_map(|e| match e.event {
            Event::SiteRented { site, .. } => Some(site),
            _ => None,
        })
        .expect("site.rented");
    tk::with_contents(g, site, Contents { loading, ..Contents::default() });
    tk::with_vehicles(g, site, 2);
    site
}

fn line_set(from: SiteId, to: SiteId) -> Command {
    Command::LineSet {
        line: None,
        from,
        to,
        mode: TransportMode::Road,
        departures: vec![Departure { minute: 22 * 60, weekdays: 0, cutoff_minutes: None }],
        cutoff_minutes: 30,
        vehicle: None,
        driver: None,
    }
}

fn table(g: &Game, site: SiteId) -> Vec<Value> {
    let v = g.query("route.table", &json!({ "site": site.0 })).expect("route.table");
    v["rows"].as_array().unwrap().clone()
}

#[test]
fn a_line_between_two_depots_routes_the_far_district_and_removing_it_ends_that() {
    let mut g = World::TwoCities.game(2, content()).expect("chain_two_cities");
    let a = depot(&mut g, F1, 0, true);
    let b = depot(&mut g, F1, 1, true);
    // Without a line each depot only reaches its own district.
    let own = table(&g, a);
    assert_eq!(own.len(), 2, "{own:?}");
    let here: Vec<_> = own.iter().filter(|r| r["next_site"] == json!(a.0)).collect();
    assert_eq!(here.len(), 1, "{own:?}");
    assert!(own.iter().any(|r| r["reachable"] == json!(false)), "{own:?}");

    let events = accepted(apply(&mut g, F1, line_set(a, b)));
    let line = events
        .iter()
        .find_map(|e| match e.event {
            Event::LineChanged { line, .. } => Some(line),
            _ => None,
        })
        .expect("line.changed");
    let rows = table(&g, a);
    let far = rows.iter().find(|r| r["next_site"] == json!(b.0)).expect("far district");
    assert_eq!(far["line"], json!(line.0));
    assert_eq!(far["reachable"], json!(true));
    assert!(far["next_cutoff"].as_u64().unwrap() < far["next_departure"].as_u64().unwrap());
    // The return trip routes the other way.
    assert!(table(&g, b).iter().any(|r| r["next_site"] == json!(a.0) && r["reachable"] == json!(true)));

    let net = g.query("firm.network", &json!({"firm": F1})).unwrap();
    assert_eq!(net["sites"].as_array().unwrap().len(), 2, "{net}");
    let row = &net["lines"][0];
    assert_eq!(row["arrivals"].as_array().unwrap().len(), 1, "{row}");
    // No vehicle yet: the line is set up but does not run.
    assert_eq!(row["state"], serde_json::to_value(LineState::Inactive).unwrap());
    let info = g.query("line.info", &json!({"line": line.0})).unwrap();
    assert_eq!(info["line"], *row);

    accepted(apply(&mut g, F1, Command::LineRemove { line }));
    assert!(table(&g, a).iter().all(|r| r["next_site"] != json!(b.0)));
    assert_eq!(g.query("line.info", &json!({"line": line.0})).unwrap()["line"], json!(null));
    assert!(g.check_invariants().is_empty());
}

#[test]
fn lines_need_own_open_sites_with_a_gate_and_a_road() {
    let mut g = World::TwoCities.game(2, content()).expect("chain_two_cities");
    let a = depot(&mut g, F1, 0, true);
    let b = depot(&mut g, F1, 1, false);
    let before = g.checksum();
    assert_eq!(rejected(apply(&mut g, F1, line_set(a, b))), RejectCode::LineSetNoDock);
    assert_eq!(rejected(apply(&mut g, F1, line_set(a, a))), RejectCode::LineSetSameSite);
    assert_eq!(rejected(apply(&mut g, F2, line_set(a, b))), RejectCode::LineSetNotOwnSite);
    assert_eq!(g.checksum(), before);
    // With a gate the line is set; another firm cannot remove it.
    tk::with_contents(&mut g, b, Contents { loading: true, ..Contents::default() });
    accepted(apply(&mut g, F1, line_set(a, b)));
    assert_eq!(rejected(apply(&mut g, F2, Command::LineRemove { line: LineId(0) })), RejectCode::NotOwner);
}

// ----- the line run -----

use sim::chain::line::testkit as lk;

fn buy_van(g: &mut Game, firm: u32) -> VehicleId {
    let model = VehicleModelId::new("postvan_a").unwrap();
    accepted(apply(g, firm, Command::VehicleBuy { model }))
        .iter()
        .find_map(|e| match e.event {
            Event::VehiclePurchased { vehicle, .. } => Some(vehicle),
            _ => None,
        })
        .expect("vehicle.purchased")
}

fn run_until(g: &mut Game, ticks: u64, mut stop: impl FnMut(&Event) -> bool) -> Vec<EventEnvelope> {
    let mut seen = Vec::new();
    for _ in 0..ticks {
        let events = g.step();
        let done = events.iter().any(|e| stop(&e.event));
        seen.extend(events);
        if done {
            break;
        }
    }
    seen
}

fn unit_at(g: &Game, unit: UnitId) -> Value {
    g.query("unit.info", &json!({"unit": unit.0})).expect("unit.info")
}

/// A depot that runs a line: no counter (the shop's jobs go to the driver
/// posts), opening 05:00 to 21:00, a van and every post hired (as track C's
/// test town). Returns the site, the van and its driver.
fn line_depot(g: &mut Game, city: u32) -> (SiteId, VehicleId, CitizenId) {
    let site = depot(g, F1, city, true);
    tk::with_contents(g, site, Contents { loading: true, customer_door: true, store_cells: 2000, ..Contents::default() });
    tk::with_vehicles(g, site, 1);
    let hours = vec![protocol::chain::Shift { start_minute: 300, minutes: 960, weekdays: 0x7f }];
    accepted(apply(g, F1, Command::SiteSetHours { site, hours }));
    let van = buy_van(g, F1);
    g.step(); // the van gets its home site and the site its driver posts
    let count = sim::chain::staff::post_rows(g, site).len() as u16;
    accepted(apply(g, F1, Command::StaffHire { site, count }));
    let driver = sim::chain::staff::post_rows(g, site)
        .into_iter()
        .find(|r| sim::chain::staff::post_kind(r.post) == sim::chain::staff::PostKind::Driver)
        .and_then(|r| r.citizen)
        .expect("a hired driver");
    (site, van, driver)
}

fn crewed(from: SiteId, to: SiteId, van: VehicleId, driver: CitizenId, minute: u16) -> Command {
    Command::LineSet {
        line: None,
        from,
        to,
        mode: TransportMode::Road,
        departures: vec![Departure { minute, weekdays: 0, cutoff_minutes: None }],
        cutoff_minutes: 30,
        vehicle: Some(van),
        driver: Some(driver),
    }
}

#[test]
fn a_line_runs_on_its_timetable_and_carries_what_is_bound_for_the_far_site() {
    let mut g = World::TwoCities.game(2, content()).expect("chain_two_cities");
    let (a, van, driver) = line_depot(&mut g, 0);
    let b = depot(&mut g, F1, 1, true);
    accepted(apply(&mut g, F1, crewed(a, b, van, driver, 12 * 60)));
    let bound = lk::with_roll_cage(&mut g, FirmId(F1), a, Some(b));
    let elsewhere = lk::with_roll_cage(&mut g, FirmId(F1), a, Some(a));
    let day = g.clock().ticks_per_day;

    let events = run_until(&mut g, day + 1, |e| matches!(e, Event::LineDeparted { .. } | Event::LineCancelled { .. }));
    let departed = events.iter().find_map(|e| match &e.event {
        Event::LineDeparted { vehicle, driver: d, units, .. } => Some((*vehicle, *d, *units, e.tick)),
        _ => None,
    });
    let (vehicle, by, units, at) = departed.unwrap_or_else(|| panic!("no departure: {:?}", events.iter().filter(|e| matches!(e.event, Event::LineCancelled { .. })).collect::<Vec<_>>()));
    assert_eq!((vehicle, by, units), (van, driver, 1));
    assert_eq!(unit_at(&g, bound)["state"], json!("loaded"));
    assert_eq!(unit_at(&g, elsewhere)["state"], json!("closed"));
    let info = g.query("line.info", &json!({"line": 0})).unwrap();
    assert!(info["trip"].is_object(), "{info}");

    let events = run_until(&mut g, day, |e| matches!(e, Event::LineArrived { .. }));
    let arrived = events.iter().find_map(|e| match &e.event {
        Event::LineArrived { site, units, .. } => Some((*site, *units, e.tick)),
        _ => None,
    });
    let (site, units, when) = arrived.expect("line.arrived");
    assert_eq!((site, units), (b, 1));
    assert!(when > at);
    let u = unit_at(&g, bound);
    assert_eq!(u["at"], serde_json::to_value(protocol::chain::Place::Store(b)).unwrap(), "{u}");
    assert!(g.check_invariants().is_empty());
}

#[test]
fn a_line_needs_an_own_suitable_free_vehicle_and_a_round_within_one_shift() {
    let mut g = World::TwoCities.game(2, content()).expect("chain_two_cities");
    let (a, van, driver) = line_depot(&mut g, 0);
    let b = depot(&mut g, F1, 1, true);
    let other = buy_van(&mut g, F2);
    assert_eq!(rejected(apply(&mut g, F1, crewed(a, b, other, driver, 720))), RejectCode::LineSetUnknownVehicle);
    let mut rail = crewed(a, b, van, driver, 720);
    if let Command::LineSet { mode, .. } = &mut rail {
        *mode = TransportMode::Rail;
    }
    // Rail is refused before the vehicle is looked at (no rail yet); the
    // class check is covered by `crew_check` for every mode.
    assert_eq!(rejected(apply(&mut g, F1, rail)), RejectCode::LineSetModeUnavailable);
    accepted(apply(&mut g, F1, crewed(a, b, van, driver, 720)));
    assert_eq!(rejected(apply(&mut g, F1, crewed(b, a, van, driver, 900))), RejectCode::LineSetVehicleBusy);
}

#[test]
fn without_a_vehicle_the_departure_falls_out_and_nothing_moves() {
    let mut g = World::TwoCities.game(2, content()).expect("chain_two_cities");
    let a = depot(&mut g, F1, 0, true);
    let b = depot(&mut g, F1, 1, true);
    accepted(apply(&mut g, F1, line_set(a, b)));
    let bound = lk::with_roll_cage(&mut g, FirmId(F1), a, Some(b));
    let day = g.clock().ticks_per_day;
    let events = run_until(&mut g, day + 1, |e| matches!(e, Event::LineCancelled { .. }));
    assert!(events.iter().any(|e| matches!(
        e.event,
        Event::LineCancelled { reason: protocol::chain::LineCancelReason::NoVehicle, .. }
    )));
    assert!(!events.iter().any(|e| matches!(e.event, Event::LineDeparted { .. })));
    assert_eq!(unit_at(&g, bound)["state"], json!("closed"));
}
