//! Citizens on foot (Keith, 08.12.2026): they walk on the sidewalk, cross
//! at zebra crossings, wait at traffic lights, and get into and out of
//! their cars.

use content::ContentSet;
use protocol::*;
use serde_json::json;
use sim::Game;
use sim::pedestrians::LegKind;
use sim::roads::{Elem, lateral};
use sim::traffic::hop_elem;
use sim::walkways::EdgeKind;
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

fn game(seed: u64, cities: u16, citizens: u32) -> Game {
    let mut s = GameSettings::new(seed, SetupId::new("small_test").unwrap());
    s.cities = Some(cities);
    s.citizens = Some(citizens);
    Game::new(s, content()).expect("game starts").0
}

/// A small town at 7:30 in the morning, people on their way.
fn morning() -> &'static Game {
    static G: OnceLock<Game> = OnceLock::new();
    G.get_or_init(|| {
        let mut g = game(11, 1, 6000);
        for _ in 0..(7 * 360 + 180) {
            g.step();
        }
        g
    })
}

#[test]
fn sidewalks_run_on_both_sides_of_every_street() {
    let g = game(3, 2, 1000);
    for city in 0..2u16 {
        let net = g.roads(city);
        let w = &net.walk;
        for (wi, way) in net.ways.iter().enumerate() {
            for (side, &e) in w.side_edge[wi].iter().enumerate() {
                let edge = &w.edges[e as usize];
                assert_eq!(edge.kind, EdgeKind::Sidewalk);
                for &p in &edge.pts {
                    let (d, s) = lateral(&way.centre, p);
                    assert!(
                        d >= way.kerb_dm && d <= way.half_width_dm,
                        "way {wi} side {side}: {p:?} {d} dm from the centre, sidewalk from {} to {}",
                        way.kerb_dm,
                        way.half_width_dm
                    );
                    assert_eq!(s, if side == 0 { 1 } else { -1 }, "way {wi} side {side}");
                }
            }
        }
        // only a few sidewalks leave their band, where a way turns tighter
        // than the sidewalk allows
        let sides = net.ways.len() * 2;
        let tight: usize = net
            .ways
            .iter()
            .map(|w| w.squeezed.iter().filter(|&&s| s).count())
            .sum();
        assert!(
            tight * 20 <= sides,
            "city {city}: {tight} of {sides} sidewalks squeezed"
        );
        // crossings only at junctions of three or more arms, zebras not
        // on lanes, one per arm
        for e in &w.edges {
            if e.kind == EdgeKind::Crossing {
                let j = &net.junctions[e.junction as usize];
                assert!(j.arms.len() >= 3);
                let class = net.ways[e.way as usize].class;
                assert_eq!(e.zebra, class != sim::town::RoadClass::Lane);
            }
        }
        let crossings = w
            .edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Crossing)
            .count();
        let arms: usize = net
            .junctions
            .iter()
            .filter(|j| j.crossings)
            .map(|j| j.arms.len())
            .sum();
        assert_eq!(crossings, arms);
        // every plot on a street meets the sidewalk, and people find a way
        // between almost all of them
        let fronts: Vec<_> = w.fronts.iter().flatten().copied().collect();
        assert_eq!(
            fronts.len(),
            net.access.iter().filter(|a| a.is_some()).count()
        );
        let mut sc = Default::default();
        let (mut found, mut tried) = (0, 0);
        for (i, &a) in fronts.iter().enumerate().step_by(11) {
            let b = fronts[(i * 37 + 5) % fronts.len()];
            tried += 1;
            if let Some(steps) = w.route(&mut sc, a, b) {
                found += 1;
                // the steps join up
                for s in steps.windows(2) {
                    let (e0, e1) = (&w.edges[s[0].edge as usize], &w.edges[s[1].edge as usize]);
                    assert_eq!(e0.point(s[0].to_s), e1.point(s[1].from_s));
                }
            }
        }
        assert!(found * 100 >= tried * 95, "city {city}: {found} of {tried}");
    }
}

#[test]
fn walkers_keep_to_the_sidewalk_and_cross_safely() {
    let mut g = game(7, 1, 6000);
    let (mut crossed, mut waited, mut at_lights, mut boarded) = (0, 0, 0, 0);
    let ticks_per_minute = 6;
    for t in 0..(9 * 60 * ticks_per_minute) {
        g.step();
        if t < 6 * 60 * ticks_per_minute || t % (10 * ticks_per_minute) != 0 {
            continue;
        }
        let v = g.check_invariants();
        assert!(v.is_empty(), "{v:?}");
        for w in g.walks().values() {
            assert_eq!(w.legs[0].in_ms, w.depart_ms);
            assert_eq!(w.legs.last().unwrap().out_ms, w.arrive_ms);
            for p in w.legs.windows(2) {
                assert_eq!(p[0].out_ms, p[1].in_ms, "legs follow each other");
            }
            for l in &w.legs {
                match l.kind {
                    LegKind::Cross { .. } => crossed += 1,
                    LegKind::Wait { signal, .. } => {
                        waited += 1;
                        at_lights += usize::from(signal);
                    }
                    LegKind::Board { .. } => boarded += 1,
                    _ => {}
                }
            }
        }
    }
    assert!(
        crossed > 20 && waited > 0 && boarded > 20,
        "{crossed} crossings, {waited} waits ({at_lights} at lights), {boarded} boardings"
    );
}

#[test]
fn drivers_walk_to_their_car_get_in_and_out() {
    let g = morning();
    let (&c, w) = g
        .walks()
        .iter()
        .find(|(_, w)| {
            w.legs
                .iter()
                .any(|l| matches!(l.kind, LegKind::Drive { .. }))
        })
        .expect("a driver on the way");
    let kinds: Vec<&str> = w
        .legs
        .iter()
        .map(|l| l.kind.name())
        // the way to and from the car may run over the sidewalks
        .filter(|k| !["path", "walk", "wait", "cross"].contains(k))
        .collect();
    assert_eq!(
        kinds,
        ["exit", "board", "drive", "alight", "enter"],
        "citizen {c}"
    );
    let drive = w
        .legs
        .iter()
        .find(|l| matches!(l.kind, LegKind::Drive { .. }))
        .unwrap();
    let LegKind::Drive { car } = drive.kind else {
        unreachable!()
    };
    let trip = &g.trips()[&car];
    assert_eq!(
        (drive.in_ms, drive.out_ms),
        (trip.depart_ms, trip.arrive_ms)
    );
    let v = g.query("citizen.walk", &json!({"citizen": c})).unwrap();
    assert_eq!(v["on_the_way"], true);
    let legs = v["walk"]["legs"].as_array().unwrap();
    assert_eq!(legs.len(), w.legs.len());
    assert_eq!(legs[0]["kind"], "exit");
    assert!(legs[0]["building"].is_u64());
}

#[test]
fn cars_enter_junctions_with_lights_only_on_green() {
    let g = morning();
    let net = g.roads(0);
    assert!(
        net.junctions.iter().any(|j| j.signal),
        "the test town has traffic lights"
    );
    let mut checked = 0;
    for trip in g.trips().values() {
        for (i, h) in trip.hops.iter().enumerate() {
            if let Elem::Junction { j, from, .. } = hop_elem(net, trip, i)
                && net.junctions[j as usize].signal
            {
                let (green, _) = net.signal_state(j, h.in_ms);
                assert_eq!(green, Some(net.dirs[from as usize].to_arm));
                checked += 1;
            }
        }
    }
    assert!(checked > 0, "cars pass traffic lights");
    let s = g.query("junction.signals", &json!({"city": 0})).unwrap();
    let lights = s["signals"].as_array().unwrap();
    assert!(!lights.is_empty());
    assert!(lights[0]["arms"].as_array().unwrap().len() >= 3);
}

#[test]
fn walk_queries_show_people_and_sidewalks() {
    let g = morning();
    let people = g.query("city.walkers", &json!({"city": 0})).unwrap();
    assert!(!people["people"].as_array().unwrap().is_empty());
    let sw = g.query("city.sidewalks", &json!({"city": 0})).unwrap();
    let edges = sw["edges"].as_array().unwrap();
    assert!(
        edges
            .iter()
            .any(|e| e["kind"] == "crossing" && e["zebra"] == true)
    );
    assert!(edges.iter().any(|e| e["kind"] == "corner"));
    assert!(!sw["fronts"].as_array().unwrap().is_empty());
}

#[test]
fn walks_survive_save_and_load() {
    let mut a = game(11, 1, 3000);
    for _ in 0..(7 * 360 + 180) {
        a.step();
    }
    assert!(!a.walks().is_empty());
    let mut b = Game::load(&a.save(), content()).expect("loads");
    assert_eq!(a.checksum(), b.checksum());
    for _ in 0..360 {
        a.step();
        b.step();
    }
    assert_eq!(a.checksum(), b.checksum(), "same walks after loading");
    assert!(b.check_invariants().is_empty());
}
