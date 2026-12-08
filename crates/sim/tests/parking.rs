//! Parking stands (Keith, 08.12.2026): parked cars stand in the parking
//! strip, on car parks, in yards or garages, never on the carriageway or
//! in a bus bay. Drivers get in and out where their car stands.

use content::ContentSet;
use protocol::*;
use serde_json::json;
use sim::Game;
use sim::cars::NO_STAND;
use sim::parking::StandKind;
use sim::pedestrians::LegKind;
use sim::roads::lateral;
use std::sync::{Arc, OnceLock};

fn content() -> Arc<ContentSet> {
    static CONTENT: OnceLock<Arc<ContentSet>> = OnceLock::new();
    CONTENT
        .get_or_init(|| {
            Arc::new(
                ContentSet::load_repo_default()
                    .expect("valid content")
                    .content,
            )
        })
        .clone()
}

fn game(seed: u64, citizens: u32) -> Game {
    let mut s = GameSettings::new(seed, SetupId::new("small_test").unwrap());
    s.cities = Some(1);
    s.citizens = Some(citizens);
    Game::new(s, content()).expect("game starts").0
}

/// A small town at 7:30 in the morning, people on their way.
fn morning() -> &'static Game {
    static G: OnceLock<Game> = OnceLock::new();
    G.get_or_init(|| {
        let mut g = game(11, 6000);
        for _ in 0..(7 * 360 + 180) {
            g.step();
        }
        g
    })
}

#[test]
fn street_stands_lie_beside_the_carriageway() {
    let g = game(3, 1000);
    let net = g.roads(0);
    let half_car = i64::from(content().balance.traffic.car_width_dm) / 2;
    let mut kinds = std::collections::BTreeSet::new();
    for s in &net.stands.list {
        kinds.insert(s.kind.name());
        if s.way == sim::roads::NONE {
            continue;
        }
        let way = &net.ways[s.way as usize];
        let (d, _) = lateral(&way.centre, s.at);
        assert!(
            d - half_car >= way.half_road_dm - 1,
            "{:?} stand at {:?}: {d} dm from the centre, carriageway {} dm",
            s.kind,
            s.at,
            way.half_road_dm
        );
        assert!(d <= way.half_width_dm, "{:?} stand beyond the sidewalk", s.kind);
    }
    for k in ["street_bay", "lot", "garage"] {
        assert!(kinds.contains(k), "the test town has {k} stands: {kinds:?}");
    }
}

#[test]
fn every_car_has_a_stand_and_none_takes_a_bus_bay() {
    let g = morning();
    let state = g.state();
    let parked = (0..state.cars.len()).filter(|&c| !g.trips().contains_key(&(c as u32)));
    let (mut with, mut all) = (0, 0);
    for c in parked {
        all += 1;
        with += usize::from(state.cars.stand[c] != NO_STAND);
    }
    assert!(with * 100 >= all * 95, "{with} of {all} parked cars on a stand");
    let v = g.query("city.parking", &json!({"city": 0})).unwrap();
    for s in v["stands"].as_array().unwrap() {
        if s["kind"] == "bus_bay" {
            assert!(s["car"].is_null(), "car on a bus bay: {s}");
        }
    }
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

#[test]
fn drivers_get_in_and_out_where_the_car_stands() {
    let g = morning();
    let net = g.roads(0);
    let mut checked = 0;
    for w in g.walks().values() {
        let Some(i) = w.legs.iter().position(|l| matches!(l.kind, LegKind::Alight { .. })) else {
            continue;
        };
        let LegKind::Alight { car } = w.legs[i].kind else {
            unreachable!()
        };
        let st = g.state().cars.stand[car as usize];
        if st == NO_STAND {
            continue;
        }
        let stand = &net.stands.list[st as usize];
        let LegKind::Path { from, .. } = w.legs[i + 1].kind else {
            panic!("a path follows getting out")
        };
        assert_eq!(from, stand.at, "the driver gets out at the {:?} stand", stand.kind);
        assert_ne!(stand.kind, StandKind::BusBay);
        checked += 1;
    }
    assert!(checked > 10, "only {checked} drivers checked");
}

#[test]
fn parking_survives_save_and_load() {
    let mut a = game(11, 3000);
    for _ in 0..(7 * 360 + 180) {
        a.step();
    }
    let mut b = Game::load(&a.save(), content()).expect("loads");
    assert_eq!(a.state().cars.stand, b.state().cars.stand);
    for _ in 0..360 {
        a.step();
        b.step();
    }
    assert_eq!(a.checksum(), b.checksum(), "same stands after loading");
    assert_eq!(
        a.query("city.parking", &json!({"city": 0})).unwrap(),
        b.query("city.parking", &json!({"city": 0})).unwrap()
    );
}
