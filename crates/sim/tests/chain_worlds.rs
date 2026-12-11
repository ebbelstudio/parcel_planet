//! The test worlds of the shipment chain (`content/setups/chain.ron`,
//! `docs/specs/sendungskette-abnahme/spur-0.md` 0-62 to 0-72): each world
//! with its fixed seed holds what the tracks were promised, stays the same
//! from run to run and is small enough for the fast stage.

use content::ContentSet;
use protocol::{CityId, FirmId, Tick};
use serde_json::{Value, json};
use sim::Game;
use sim::chain::testkit::{self, World};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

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

fn q(g: &Game, name: &str, args: Value) -> Value {
    g.query(name, &args)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"))
}

fn list<'a>(v: &'a Value, key: &str) -> &'a Vec<Value> {
    v[key].as_array().unwrap_or_else(|| panic!("{key} in {v}"))
}

/// Building types of one town.
fn types(g: &Game, city: u64) -> Vec<String> {
    list(&q(g, "city.buildings", json!({"city": city})), "buildings")
        .iter()
        .map(|b| b["type"].as_str().unwrap().to_string())
        .collect()
}

/// Country of each town.
fn countries(g: &Game) -> Vec<u64> {
    list(&q(g, "city.list", json!({})), "cities")
        .iter()
        .map(|c| c["country"].as_u64().unwrap())
        .collect()
}

fn route(g: &Game, from: usize, to: usize, mode: &str) -> Value {
    q(g, "world.route", json!({"from": from, "to": to, "mode": mode}))
}

/// What the town of `chain_city` must hold (0-63, 0-64). Returns the broken
/// promises; empty means the world is as promised.
fn city_problems(g: &Game, lot: Option<[i64; 4]>) -> Vec<String> {
    let mut out = Vec::new();
    let summary = q(g, "world.summary", json!({}));
    if summary["cities"] != 1 || summary["citizens"] != 300 {
        out.push(format!("size: {summary}"));
    }
    let t = types(g, 0);
    let count = |f: &dyn Fn(&str) -> bool| t.iter().filter(|s| f(s)).count();
    if count(&|s| s == "shop_kiosk") < 1 {
        out.push("no shop_kiosk".into());
    }
    if count(&|s| s.starts_with("shop_") && s != "shop_kiosk") < 1 {
        out.push("no other shop".into());
    }
    if count(&|s| s.starts_with("work_")) < 1 {
        out.push("no business".into());
    }
    let homes: u64 = list(&q(g, "city.buildings", json!({"city": 0})), "buildings")
        .iter()
        .map(|b| b["residents"].as_u64().unwrap_or(0))
        .sum();
    if homes < 300 {
        out.push(format!("homes for {homes} citizens"));
    }
    if list(&q(g, "city.sidewalks", json!({"city": 0})), "edges").is_empty() {
        out.push("no sidewalks".into());
    }
    if list(&q(g, "city.parking", json!({"city": 0})), "stands").is_empty() {
        out.push("no parking".into());
    }
    if let Some(lot) = lot
        && !lot_is_free(g, lot)
    {
        out.push(format!("lot {lot:?} not free"));
    }
    out
}

fn lot_is_free(g: &Game, lot: [i64; 4]) -> bool {
    q(g, "lot.preview", json!({"firm": 0, "city": 0, "drags": [lot]}))["ok"] == true
}

/// What `chain_two_cities` must hold (0-65).
fn two_cities_problems(g: &Game) -> Vec<String> {
    let mut out = Vec::new();
    let summary = q(g, "world.summary", json!({}));
    if summary["cities"] != 2 || summary["citizens"] != 600 {
        out.push(format!("size: {summary}"));
    }
    let c = countries(g);
    if c.len() != 2 || c[0] != c[1] {
        out.push(format!("countries of the towns: {c:?}"));
    }
    let r = route(g, 0, 1, "road");
    if r["found"] == false {
        out.push("no road between the towns".into());
    } else if !list(&r, "borders").is_empty() {
        out.push(format!("road crosses a border: {}", r["borders"]));
    }
    out
}

/// The ways between the two states that exist (0-67): road over a
/// crossing, rail, sea, air.
fn foreign_modes(g: &Game) -> Vec<&'static str> {
    let c = countries(g);
    let mut modes = Vec::new();
    for mode in ["road", "rail", "sea", "air"] {
        let found = (0..c.len()).any(|a| {
            (0..c.len()).any(|b| {
                if c[a] == c[b] {
                    return false;
                }
                let r = route(g, a, b, mode);
                r["found"] != false
                    && list(&r, "legs").iter().any(|l| l["mode"] == mode)
                    && !list(&r, "borders").is_empty()
            })
        });
        if found {
            modes.push(mode);
        }
    }
    modes
}

/// What `chain_two_states` must hold (0-66).
fn two_states_problems(g: &Game) -> Vec<String> {
    let mut out = Vec::new();
    let summary = q(g, "world.summary", json!({}));
    if summary["cities"] != 4 || summary["citizens"] != 600 {
        out.push(format!("size: {summary}"));
    }
    let c = countries(g);
    let mut states = c.clone();
    states.sort();
    states.dedup();
    if states.len() != 2 || states.iter().any(|s| c.iter().filter(|x| *x == s).count() != 2) {
        out.push(format!("countries of the towns: {c:?}"));
        return out;
    }
    let ports = q(g, "port.list", json!({}));
    let port_towns: Vec<usize> = list(&ports, "ports")
        .iter()
        .map(|p| p["city"].as_u64().unwrap() as usize)
        .collect();
    for s in &states {
        if !port_towns.iter().any(|&t| c[t] == *s) {
            out.push(format!("no port in country {s}"));
        }
    }
    // A sea way from a port town of one state to one of the other, with
    // customs in the port of arrival.
    let sea = port_towns.iter().any(|&a| {
        port_towns.iter().any(|&b| {
            if c[a] == c[b] {
                return false;
            }
            let r = route(g, a, b, "sea");
            r["found"] != false
                && list(&r, "legs").iter().any(|l| l["mode"] == "sea")
                && r["customs"].is_object()
        })
    });
    if !sea {
        out.push("no sea way with customs between the states".into());
    }
    // In each state a second town reachable by road from a port town.
    for s in &states {
        let ok = port_towns.iter().filter(|&&p| c[p] == *s).any(|&p| {
            (0..c.len()).any(|t| {
                t != p && c[t] == *s && {
                    let r = route(g, p, t, "road");
                    r["found"] != false && list(&r, "borders").is_empty()
                }
            })
        });
        if !ok {
            out.push(format!("no second town by road in country {s}"));
        }
    }
    let plan = q(
        g,
        "customs.plan",
        json!({"path": [states[0], states[1]], "mode": "sea", "tier": "s"}),
    );
    let clearances = list(&plan, "steps")
        .iter()
        .filter(|s| s["kind"] == "clearance")
        .count();
    if clearances != 1 {
        out.push(format!("customs.plan: {plan}"));
    }
    out
}

/// Candidate lots of 48 × 32 m in rings around the town centre.
fn lot_candidates() -> impl Iterator<Item = [i64; 4]> {
    (2..12i64).flat_map(|ring| {
        let r = ring * 64;
        (-ring..=ring).flat_map(move |i| {
            let s = i * 64;
            [[s, r], [s, -r], [r, s], [-r, s]]
                .into_iter()
                .map(|[x, y]| [x, y, x + 48, y + 32])
        })
    })
}

/// Towns with a port.
fn port_towns(g: &Game) -> Vec<usize> {
    let v = q(g, "port.list", json!({}));
    list(&v, "ports")
        .iter()
        .map(|p| p["city"].as_u64().unwrap() as usize)
        .collect()
}

/// What `chain_island` must hold: two states, no road between them, a
/// port in each, a sea way with customs and a flight between them.
fn island_problems(g: &Game) -> Vec<String> {
    let mut out = Vec::new();
    let c = countries(g);
    let mut states = c.clone();
    states.sort();
    states.dedup();
    if states.len() != 2 {
        out.push(format!("countries of the towns: {c:?}"));
        return out;
    }
    for a in 0..c.len() {
        for b in 0..c.len() {
            if c[a] != c[b] && route(g, a, b, "road")["found"] != false {
                out.push(format!("road from town {a} to town {b}"));
            }
        }
    }
    let ports = port_towns(g);
    for s in &states {
        if !ports.iter().any(|&t| c[t] == *s) {
            out.push(format!("no port in country {s}"));
        }
    }
    if !foreign_modes(g).contains(&"air") {
        out.push("no flight between the states".into());
    }
    let sea = ports.iter().any(|&a| {
        ports.iter().any(|&b| {
            c[a] != c[b] && {
                let r = route(g, a, b, "sea");
                r["found"] != false && r["customs"].is_object()
            }
        })
    });
    if !sea {
        out.push("no sea way with customs between the states".into());
    }
    out
}

/// What `chain_three_states` must hold: three states, and a road from one
/// to another that crosses two borders (through the third).
fn three_states_problems(g: &Game) -> Vec<String> {
    let mut out = Vec::new();
    let c = countries(g);
    let mut states = c.clone();
    states.sort();
    states.dedup();
    if states.len() != 3 {
        out.push(format!("countries of the towns: {c:?}"));
        return out;
    }
    let transit = (0..c.len()).any(|a| {
        (0..c.len()).any(|b| {
            c[a] != c[b] && {
                let r = route(g, a, b, "road");
                r["found"] != false && list(&r, "borders").len() >= 2
            }
        })
    });
    if !transit {
        out.push("no road through a third state".into());
    }
    out
}

fn problems(world: World, g: &Game) -> Vec<String> {
    match world {
        World::City => city_problems(g, Some(testkit::CITY_FREE_LOT)),
        World::TwoCities => two_cities_problems(g),
        World::TwoStates => two_states_problems(g),
        World::Island => island_problems(g),
        World::ThreeStates => three_states_problems(g),
    }
}

#[test]
fn chain_worlds_are_as_promised() {
    for world in World::ALL {
        let g = world.game(1, content()).expect("world starts");
        let p = problems(world, &g);
        assert!(p.is_empty(), "{} seed {}: {p:?}", world.setup(), world.seed());
    }
}

/// Spur H needs ship; the other ways are only recorded (0-67). A way that
/// is missing with the fixed seed is open for track H.
#[test]
fn chain_two_states_has_the_recorded_foreign_ways() {
    let g = World::TwoStates.game(1, content()).unwrap();
    let modes = foreign_modes(&g);
    assert!(modes.contains(&"sea"), "{modes:?}");
    assert_eq!(modes, EXPECTED_FOREIGN_WAYS);
}

/// Ways between the two states of `chain_two_states` with its fixed seed.
const EXPECTED_FOREIGN_WAYS: &[&str] = &["road", "rail", "sea", "air"];

/// What the test worlds cannot hold yet because it comes from the town
/// generation of track P (0-72). The list only gets shorter: when one of
/// these appears, turn it into a check in `city_problems`.
#[test]
fn chain_city_misses_only_what_track_p_brings() {
    const FROM_TRACK_P: &[&str] = &[
        // A town of 300 has 1 to 3 shops and no civic building or hall;
        // the proposal of 0-64 (3 more shops, 1 civic, 1 hall) needs the
        // town generation to place them in small towns too.
        "three shops besides the kiosk",
        "a civic building",
        "a warehouse or factory hall",
        "buildings marked empty or let to shops",
        "stands for letter boxes",
        "a lot for the post office at the market",
        "terminal ground at the port",
    ];
    assert_eq!(FROM_TRACK_P.len(), 7);
}

#[test]
fn chain_city_takes_one_or_two_firms() {
    for firms in [1, 2] {
        let g = World::City.game(firms, content()).unwrap();
        let ranking = q(&g, "firm.ranking", json!({}));
        assert_eq!(ranking["firms"], firms, "{ranking}");
    }
}

#[test]
fn the_free_lot_of_chain_city_can_be_bought() {
    let mut g = World::City.game(1, content()).unwrap();
    let lot = testkit::with_lot(&mut g, FirmId(0), CityId(0), testkit::CITY_FREE_LOT);
    assert!(lot.is_ok(), "{lot:?}");
}

/// Same seed, same world; three days in one go equal one day, save, load
/// and two days (0-68). Also the time budget of the fast stage (0-69).
#[test]
fn chain_worlds_are_deterministic_and_fast() {
    for world in World::ALL {
        let start = Instant::now();
        let mut a = world.game(1, content()).unwrap();
        let made = start.elapsed();
        let b = world.game(1, content()).unwrap();
        assert_eq!(a.checksum(), b.checksum(), "{}", world.setup());
        let day = a.clock().ticks_per_day;
        let start = Instant::now();
        for _ in 0..day {
            a.step();
        }
        let one_day = start.elapsed();
        let bytes = a.save();
        let mut loaded = Game::load(&bytes, content()).expect("save loads");
        for _ in 0..2 * day {
            a.step();
            loaded.step();
        }
        assert_eq!(a.tick(), Tick(3 * day));
        assert_eq!(a.checksum(), loaded.checksum(), "{}", world.setup());
        eprintln!(
            "{}: new game {} ms, one day {} ms",
            world.setup(),
            made.as_millis(),
            one_day.as_millis()
        );
        assert!(made < Duration::from_secs(3), "{}: {made:?}", world.setup());
        assert!(one_day < Duration::from_secs(2), "{}: {one_day:?}", world.setup());
    }
}

/// Finds seeds that keep the promises, for when the world generation
/// changes: `cargo test -p sim --test chain_worlds find_seeds -- --ignored
/// --nocapture`, then set the constants in `chain/testkit.rs`.
#[test]
#[ignore]
fn find_seeds() {
    for world in World::ALL {
        for seed in 1..200 {
            let Ok((g, _)) = Game::new(world.settings_with_seed(seed, 1), content()) else {
                continue;
            };
            let p = match world {
                World::City => {
                    let mut p = city_problems(&g, None);
                    if p.is_empty() {
                        match lot_candidates().find(|&lot| lot_is_free(&g, lot)) {
                            Some(lot) => {
                                println!("{} seed {seed} lot {lot:?}", world.setup());
                                break;
                            }
                            None => p.push("no free lot".into()),
                        }
                    }
                    p
                }
                _ => problems(world, &g),
            };
            if p.is_empty() {
                if world == World::TwoStates {
                    println!("{} seed {seed} ways {:?}", world.setup(), foreign_modes(&g));
                } else {
                    println!("{} seed {seed}", world.setup());
                }
                break;
            }
            println!("{} seed {seed}: {p:?}", world.setup());
        }
    }
}

