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
use sim::roads::{dist, lateral};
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
    // 09.12.2026: no stand in the first cell after a junction (no route
    // reaches it), so a few more cars stand at their plot front
    assert!(with * 100 >= all * 90, "{with} of {all} parked cars on a stand");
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
        // from a car in the street on the sidewalk, not straight through
        // the block; from a car on the plot round the house
        let plot = &g.state().streets[0].plots[g.state().buildings[w.to as usize].plot as usize];
        for l in &w.legs[i + 1..] {
            let LegKind::Path { from, to } = l.kind else { continue };
            let foreign = stand.plot != g.state().buildings[w.to as usize].plot;
            if stand.walk.is_some() || foreign {
                assert!(dist(from, to) <= 400 || !foreign && stand.walk.is_none(), "a straight walk of {} dm", dist(from, to));
            } else if let Some(h) = plot.house.filter(|h| h.width_dm + 40 <= plot.width_dm) {
                // (a house as wide as its plot is crossed by a back door)
                let (sn, cs) = sim::trig::dir(i64::from(plot.front_deg));
                for k in 1..10 {
                    let q = (from.0 + (to.0 - from.0) * k / 10, from.1 + (to.1 - from.1) * k / 10);
                    let rel = (q.0 - i64::from(h.x_dm), q.1 - i64::from(h.y_dm));
                    let fwd = (rel.0 * sn + rel.1 * cs).abs() / 1024;
                    let side = (rel.0 * cs - rel.1 * sn).abs() / 1024;
                    assert!(
                        fwd + 5 >= i64::from(h.depth_dm) / 2 || side + 5 >= i64::from(h.width_dm) / 2,
                        "the way from the {:?} stand runs through the house at {q:?} ({from:?} to {to:?}, house {h:?}, front {} deg, via {:?}, plot {:?})",
                        stand.kind,
                        plot.front_deg, stand.via, (plot.x_dm, plot.y_dm, plot.width_dm, plot.depth_dm, plot.front_dm)
                    );
                }
            }
        }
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

/// Businesses park their staff and customers on their own stalls (town
/// generation gives the number, `Plot::stalls`): in the yard, or before
/// the house without a drive; never on the house.
#[test]
fn business_stalls_are_lot_stands_off_the_house() {
    let g = game(11, 6000);
    let st = &g.state().streets[0];
    let net = g.roads(0);
    let (mut want, mut got) = (0usize, 0usize);
    for (pi, p) in st.plots.iter().enumerate() {
        if p.stalls == 0 {
            continue;
        }
        want += usize::from(p.stalls);
        let stands = &net.stands.on_plot[pi];
        assert!(stands.len() <= usize::from(p.stalls), "plot {pi}: more stands than stalls");
        got += stands.len();
        let Some(h) = p.house else { continue };
        for &i in stands {
            let s = &net.stands.list[i as usize];
            assert_eq!(s.kind, StandKind::Lot);
            // the car's centre is not inside the house
            let (s_deg, c_deg) = sim::trig::dir(i64::from(p.front_deg));
            let rel = (s.at.0 - i64::from(h.x_dm), s.at.1 - i64::from(h.y_dm));
            let fwd = (rel.0 * s_deg + rel.1 * c_deg).abs() / 1024;
            let side = (rel.0 * c_deg - rel.1 * s_deg).abs() / 1024;
            assert!(
                fwd >= i64::from(h.depth_dm) / 2 || side >= i64::from(h.width_dm) / 2,
                "plot {pi}: stall {:?} on the house",
                s.at
            );
        }
    }
    assert!(want > 0, "the test town has businesses with stalls");
    assert!(got * 10 >= want * 8, "{got} of {want} stalls laid out");
}

/// Two parked cars never overlap: every pair of stands (bus bays aside)
/// keeps the car rectangles apart (Keith, 09.12.2026: vans stood in each
/// other). Checked in the test town and in a large town.
#[test]
fn stands_never_overlap() {
    let large = game(7, 20_000);
    for g in [morning(), &large] {
        let t = &g.content().balance.traffic;
        let (hl, hw) = (f64::from(t.car_length_dm) / 2.0, f64::from(t.car_width_dm) / 2.0);
        let v = g.query("city.parking", &json!({"city": 0})).unwrap();
            let kinds: Vec<String> = v["stands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["kind"] != "bus_bay")
            .map(|s| format!("{} {}°", s["kind"].as_str().unwrap(), s["heading_deg"]))
            .collect();
        let cars: Vec<((f64, f64), f64)> = v["stands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["kind"] != "bus_bay")
            .map(|s| {
                let p = (s["x_dm"].as_f64().unwrap(), s["y_dm"].as_f64().unwrap());
                (p, s["heading_deg"].as_f64().unwrap().to_radians())
            })
            .collect();
        let axes = |a: f64| [(a.sin(), a.cos()), (a.cos(), -a.sin())];
        let mut bad = Vec::new();
        for i in 0..cars.len() {
            for j in i + 1..cars.len() {
                let (a, b) = (cars[i], cars[j]);
                let d = (b.0.0 - a.0.0, b.0.1 - a.0.1);
                if d.0.abs() > 60.0 || d.1.abs() > 60.0 {
                    continue;
                }
                let (ea, eb) = (axes(a.1), axes(b.1));
                let r = |e: [(f64, f64); 2], n: (f64, f64)| {
                    hl * (e[0].0 * n.0 + e[0].1 * n.1).abs() + hw * (e[1].0 * n.0 + e[1].1 * n.1).abs()
                };
                let hit = ea.iter().chain(eb.iter()).all(|&n| (d.0 * n.0 + d.1 * n.1).abs() < r(ea, n) + r(eb, n) - 0.5);
                if hit {
                    bad.push((a.0, b.0, kinds[i].clone(), kinds[j].clone()));
                }
            }
        }
        assert!(bad.is_empty(), "{} pairs of stands overlap, e.g. {:?}", bad.len(), &bad[..bad.len().min(4)]);
    }
}
