//! Track H of the shipment chain: public trips, terminals and customs
//! (docs/specs/sendungskette-abnahme/spur-h.md).

use protocol::chain::TransportMode;
use protocol::ids::ParcelTierId;
use protocol::{
    COMMAND_VERSION, CityId, Command, CommandEnvelope, CommandOutcome, CountryId, Event,
    EventEnvelope, FirmId, ParcelId, RejectCode, Tick, UnitId, VoyageId,
};
use serde_json::{Value, json};
use sim::chain::terminal::{Shipment, testkit::hand_in_unit};
use sim::chain::testkit::World;
use sim::Game;
use std::sync::Arc;

fn content() -> Arc<content::ContentSet> {
    Arc::new(content::ContentSet::load_repo_default().expect("content").content)
}

fn game() -> Game {
    let mut g = World::TwoStates.game(3, content()).expect("world");
    g.step();
    g
}

fn send(g: &mut Game, firm: u32, command: Command) -> Result<Vec<EventEnvelope>, RejectCode> {
    let env = CommandEnvelope {
        version: COMMAND_VERSION,
        tick: g.tick(),
        firm: FirmId(firm),
        seq: 0,
        command,
    };
    match g.apply(&env) {
        CommandOutcome::Accepted { events } => Ok(events),
        CommandOutcome::Rejected { reject } => Err(reject.code),
    }
}

fn voyages(g: &Game, mode: &str) -> Vec<Value> {
    g.query("voyage.list", &json!({"mode": mode})).unwrap()["voyages"]
        .as_array()
        .unwrap()
        .clone()
}

fn country(g: &Game, city: u64) -> u64 {
    g.query("city.list", &json!({})).unwrap()["cities"][city as usize]["country"]
        .as_u64()
        .unwrap()
}

/// The first sea trip from a city of country A to one of country B that
/// leaves at least a day from now.
fn sea_trip(g: &Game) -> Value {
    let day = 8640;
    voyages(g, "sea")
        .into_iter()
        .find(|v| {
            country(g, v["from_city"].as_u64().unwrap()) != country(g, v["to_city"].as_u64().unwrap())
                && v["departs"].as_u64().unwrap() > g.tick().0 + day
        })
        .expect("a sea trip between the two states")
}

fn shipments(n: u64, origin: u64, dest: u64, first: u64) -> Vec<Shipment> {
    (0..n)
        .map(|i| Shipment {
            parcel: ParcelId(first + i),
            tier: ParcelTierId::new(if i % 4 == 0 { "letter" } else { "m" }).unwrap(),
            origin: CountryId(origin as u16),
            dest: CountryId(dest as u16),
            contraband: false,
        })
        .collect()
}

fn run_until(g: &mut Game, limit: u64, mut stop: impl FnMut(&EventEnvelope) -> bool) -> Vec<EventEnvelope> {
    let mut all = Vec::new();
    for _ in 0..limit {
        let evs = g.step();
        let done = evs.iter().any(&mut stop);
        all.extend(evs);
        if done {
            break;
        }
    }
    all
}

// H-02, H-03, H-05
#[test]
fn public_trips_follow_the_network_and_the_timetable() {
    let g = game();
    let sea = voyages(&g, "sea");
    assert!(!sea.is_empty(), "the test world has a sea lane between its states");
    assert!(sea.iter().all(|v| v["free_slots"] == 16));
    for mode in ["rail", "air"] {
        assert!(voyages(&g, mode).iter().all(|v| v["from_city"] != v["to_city"]));
    }
    // a pure function of data and time
    let mut a = game();
    let mut b = game();
    for _ in 0..8640 * 2 {
        a.step();
        b.step();
    }
    assert_eq!(voyages(&a, "sea"), voyages(&b, "sea"));
    assert_eq!(a.checksum(), b.checksum());
}

// H-06, H-07, H-08, H-28
#[test]
fn booking_places_pays_the_carrier_and_never_overbooks() {
    let mut g = game();
    let trip = sea_trip(&g);
    let id = VoyageId(trip["voyage"].as_u64().unwrap() as u32);
    let book = |n| Command::SlotBook {
        mode: TransportMode::Sea,
        voyage: id,
        slots: n,
    };
    let events = send(&mut g, 0, book(1)).expect("booked");
    let paid: Vec<_> = events
        .iter()
        .filter_map(|e| match &e.event {
            Event::MoneyTransferred { amount, .. } => Some(amount.0),
            _ => None,
        })
        .collect();
    assert_eq!(paid.len(), 1);
    assert!(paid[0] > 0);
    // the other firm pays the same price
    let events = send(&mut g, 1, book(1)).expect("booked");
    assert!(events.iter().any(|e| matches!(&e.event, Event::MoneyTransferred { amount, .. } if amount.0 == paid[0])));
    for _ in 0..14 {
        send(&mut g, 2, book(1)).expect("still room");
    }
    assert_eq!(send(&mut g, 2, book(1)), Err(RejectCode::SlotBookNoFreeSlot));
    assert_eq!(
        send(&mut g, 0, Command::SlotBook { mode: TransportMode::Sea, voyage: VoyageId(999_999), slots: 1 }),
        Err(RejectCode::UnknownVoyage)
    );
    assert!(g.check_invariants().is_empty());
}

// Hauptlauf 7 bis 9: gate, yard, crane, trip, unloading, customs (H-11 to H-21, H-33 to H-39)
#[test]
fn containers_go_by_sea_and_are_cleared_once_at_the_far_end() {
    let mut g = game();
    let trip = sea_trip(&g);
    let (from, to) = (
        trip["from_city"].as_u64().unwrap(),
        trip["to_city"].as_u64().unwrap(),
    );
    let (ca, cb) = (country(&g, from), country(&g, to));
    let id = VoyageId(trip["voyage"].as_u64().unwrap() as u32);
    send(&mut g, 0, Command::SlotBook { mode: TransportMode::Sea, voyage: id, slots: 3 }).unwrap();
    let route = (CityId(from as u16), TransportMode::Sea, CityId(to as u16));
    for u in 0..3u64 {
        hand_in_unit(&mut g, FirmId(0), UnitId(9000 + u), "container_20", route, shipments(40, ca, cb, u * 100))
            .expect("the gate takes it");
    }
    let money_before = g.query("money.supply", &json!({})).unwrap();
    let events = run_until(&mut g, 8640 * 12, |e| matches!(e.event, Event::CustomsCleared { .. }));
    let mut events = events;
    events.extend(run_until(&mut g, 8640, |_| false));
    let loaded: Vec<_> = events
        .iter()
        .filter(|e| matches!(e.event, Event::UnitLoaded { .. }))
        .map(|e| e.tick.0)
        .collect();
    assert_eq!(loaded.len(), 3, "three lifts aboard");
    assert!(loaded.windows(2).all(|w| w[1] > w[0]), "one crane, one lift at a time");
    let departed = events
        .iter()
        .find_map(|e| match e.event {
            Event::VoyageDeparted { voyage, units, .. } if voyage == id => Some(units),
            _ => None,
        })
        .expect("the ship left");
    assert_eq!(departed, 3);
    let cleared: Vec<_> = events
        .iter()
        .filter_map(|e| match e.event {
            Event::CustomsCleared { unit, country, fee, .. } => Some((unit, country, fee)),
            _ => None,
        })
        .collect();
    assert_eq!(cleared.len(), 3, "once per container");
    assert!(cleared.iter().all(|(_, c, f)| u64::from(c.0) == cb && f.0 > 0));
    // the fee is the sum over the shipments, letters included
    let rates = g.query("customs.rates", &json!({})).unwrap();
    let rates = rates["countries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["country"].as_u64() == Some(cb))
        .unwrap()
        .clone();
    let fee_of = |tier: &str| {
        rates["fees"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["tier"] == tier)
            .unwrap()["fee_cents"]
            .as_i64()
            .unwrap()
    };
    assert_eq!(cleared[0].2.0, 10 * fee_of("letter") + 30 * fee_of("m"));
    assert_eq!(
        g.query("money.supply", &json!({})).unwrap()["balance_cents"],
        money_before["balance_cents"]
    );
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

// H-51 (gate part): a plane takes no container
#[test]
fn a_plane_takes_no_container() {
    let mut g = game();
    let Some(trip) = voyages(&g, "air").into_iter().next() else {
        return;
    };
    let route = (
        CityId(trip["from_city"].as_u64().unwrap() as u16),
        TransportMode::Air,
        CityId(trip["to_city"].as_u64().unwrap() as u16),
    );
    let refused = hand_in_unit(&mut g, FirmId(0), UnitId(1), "container_20", route, Vec::new());
    assert!(refused.is_err());
    assert!(hand_in_unit(&mut g, FirmId(0), UnitId(2), "roll_cage", route, Vec::new()).is_ok());
    let _ = Tick(0);
}

// H-38: nothing is cleared at home
#[test]
fn a_trip_at_home_sees_no_customs() {
    let mut g = game();
    let home = ["rail", "sea"].into_iter().find_map(|mode| {
        voyages(&g, mode).into_iter().find(|v| {
            country(&g, v["from_city"].as_u64().unwrap()) == country(&g, v["to_city"].as_u64().unwrap())
                && v["departs"].as_u64().unwrap() > g.tick().0 + 8640
        }).map(|v| (mode, v))
    });
    let Some((mode, trip)) = home else {
        return;
    };
    let mode = if mode == "rail" { TransportMode::Rail } else { TransportMode::Sea };
    let (from, to) = (trip["from_city"].as_u64().unwrap(), trip["to_city"].as_u64().unwrap());
    let c = country(&g, from);
    let id = VoyageId(trip["voyage"].as_u64().unwrap() as u32);
    send(&mut g, 0, Command::SlotBook { mode, voyage: id, slots: 1 }).unwrap();
    let route = (CityId(from as u16), mode, CityId(to as u16));
    hand_in_unit(&mut g, FirmId(0), UnitId(7000), "container_20", route, shipments(20, c, c, 0))
        .expect("the gate takes it");
    let mut events =
        run_until(&mut g, 8640 * 12, |e| matches!(e.event, Event::VoyageArrived { voyage, .. } if voyage == id));
    events.extend(run_until(&mut g, 8640, |_| false));
    let unloaded = events.iter().filter(|e| matches!(e.event, Event::UnitUnloaded { .. })).count();
    assert_eq!(unloaded, 2, "off the truck at home, off the trip at the far end");
    assert!(!events.iter().any(|e| matches!(e.event, Event::CustomsArrived { .. } | Event::CustomsCleared { .. })));
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}
