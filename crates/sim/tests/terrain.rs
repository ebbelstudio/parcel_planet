//! Countries, biomes, rivers and terrain on small worlds.

use content::{ContentSet, Ground};
use protocol::*;
use serde_json::json;
use sim::Game;
use sim::terrain::nearest_river;
use std::collections::BTreeSet;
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

/// 12 cities with few citizens: two countries per face pair, fast to build.
fn game(seed: u64) -> Game {
    let mut s = GameSettings::new(seed, SetupId::new("small_test").unwrap());
    s.cities = Some(12);
    s.citizens = Some(1200);
    Game::new(s, content()).expect("game starts").0
}

#[test]
fn countries_have_biome_resources_and_a_workable_favoured_industry() {
    let c = content();
    let g = game(3);
    let st = g.state();
    assert!(st.countries.len() >= 2, "{}", st.countries.len());
    for country in &st.countries {
        let biome = &c.biomes[&country.biome];
        let industry = &c.industries[&country.favoured_industry];
        assert!(
            industry.inputs.iter().all(|r| biome.resources.contains(r)),
            "{country:?}"
        );
        // A country's cities share one face.
        let faces: BTreeSet<u8> = st
            .cities
            .iter()
            .filter(|city| city.country == country.id)
            .map(|city| city.center.face)
            .collect();
        assert_eq!(faces.len(), 1, "{country:?}");
    }
    let list = g.query("country.list", &json!({})).unwrap();
    assert_eq!(
        list["countries"].as_array().unwrap().len(),
        st.countries.len()
    );
}

#[test]
fn buildings_keep_clear_of_rivers_and_rivers_are_water() {
    let c = content();
    let g = game(5);
    let st = g.state();
    assert!(!st.rivers.is_empty());
    let t = &c.worldgen["default"].terrain;
    for b in &st.buildings {
        if let Some((d, r)) =
            nearest_river(&st.rivers, b.pos.face, b.pos.x_m.into(), b.pos.y_m.into())
        {
            assert!(d > u64::from(r.width_m / 2 + t.bank_width_m + t.plot_clearance_m));
        }
    }
    let terrain = g.terrain();
    for r in &st.rivers {
        for &(x, y) in &r.points {
            let s = terrain.sample(r.face, x.into(), y.into());
            assert_eq!(s.ground, Ground::Water, "river point ({x}, {y})");
        }
        // The bank beside the water is sand or soil.
        let (x, y) = r.points[r.points.len() / 2];
        let (x, y) = (i64::from(x), i64::from(y));
        let found = (0..=i64::from(r.width_m / 2 + t.bank_width_m))
            .rev()
            .find_map(|off| {
                let s = terrain.sample(r.face, x + off, y);
                nearest_river(&st.rivers, r.face, x + off, y)
                    .filter(|(d, _)| *d > u64::from(r.width_m / 2))
                    .map(|_| s.ground)
            });
        if let Some(ground) = found {
            assert!(matches!(ground, Ground::Sand | Ground::Soil), "{ground:?}");
        }
    }
}

#[test]
fn terrain_is_deterministic_and_varied() {
    let a = game(9);
    let b = game(9);
    let args = json!({"face": 0, "x": -1000, "y": -1000, "w": 2000, "h": 2000, "step": 25});
    let pa = a.query("terrain.patch", &args).unwrap();
    assert_eq!(pa, b.query("terrain.patch", &args).unwrap());
    // More than one ground kind and real height differences.
    let letters: BTreeSet<char> = pa["rows"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| r.as_str().unwrap().chars().collect::<Vec<_>>())
        .collect();
    assert!(letters.len() >= 2, "{letters:?}");
    let heights: Vec<i64> = pa["height_dm"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|r| r.as_array().unwrap().iter().map(|v| v.as_i64().unwrap()))
        .collect();
    assert!(heights.iter().max().unwrap() - heights.iter().min().unwrap() > 50);

    let sargs = json!({"face": 0, "x": -400, "y": -400, "w": 800, "h": 800});
    let sa = a.query("terrain.scatter", &sargs).unwrap();
    assert_eq!(sa, b.query("terrain.scatter", &sargs).unwrap());
    // Nothing stands on a building plot.
    let st = a.state();
    let types: Vec<&content::Building> = a.content().buildings.values().collect();
    for item in sa["items"].as_array().unwrap() {
        let (x, y) = (
            item["x_dm"].as_i64().unwrap(),
            item["y_dm"].as_i64().unwrap(),
        );
        for bld in st.buildings.iter().filter(|b| b.pos.face == 0) {
            let (fw, fd) = types[bld.type_index as usize].footprint_m;
            let dx = (x - i64::from(bld.pos.x_m) * 10).abs();
            let dy = (y - i64::from(bld.pos.y_m) * 10).abs();
            assert!(
                dx > i64::from(fw) * 5 || dy > i64::from(fd) * 5,
                "{item} on a building"
            );
        }
    }
}

#[test]
fn terrain_queries_check_their_arguments() {
    let g = game(1);
    for args in [
        json!({"face": 6, "x": 0, "y": 0}),
        json!({"face": 0, "x": 0}),
        json!({"face": 0, "x": 0, "y": 0, "w": 100000, "h": 100000}),
        json!({"face": 0, "x": 0, "y": 0, "w": 0, "h": 10}),
    ] {
        let q = if args.get("w").is_some() {
            "terrain.patch"
        } else {
            "terrain.sample"
        };
        assert!(g.query(q, &args).is_err(), "{q} {args}");
    }
    assert!(g.query("terrain.rivers", &json!({"city": 99})).is_err());
}

#[test]
fn weather_is_deterministic_bounded_and_follows_the_biome() {
    let (a, b) = (game(4), game(4));
    let (ta, tb) = (a.terrain(), b.terrain());
    let mut seen_rain = BTreeSet::new();
    for city in &a.state().cities {
        let p = city.center;
        let biome = ta.biome_at(p.face, p.x_m.into(), p.y_m.into());
        for hour in 0..48u64 {
            let second = hour * 3600 + 1234;
            let w = ta.weather_at(p.face, p.x_m.into(), p.y_m.into(), second);
            assert_eq!(w, tb.weather_at(p.face, p.x_m.into(), p.y_m.into(), second));
            assert!(
                w.wind_bft <= 12 && w.wind_dir_deg < 360 && w.precipitation <= 3,
                "{w:?}"
            );
            let in_storm = !ta.storms_at(p.face, second).iter().all(|s| {
                let (dx, dy) = (i64::from(p.x_m) - s.x_m, i64::from(p.y_m) - s.y_m);
                dx * dx + dy * dy >= i64::from(s.radius_m).pow(2)
            });
            if !in_storm {
                let (lo, hi) = biome.wind_bft;
                assert!((lo..=hi).contains(&w.wind_bft), "{w:?} in {}", biome.id);
            }
            seen_rain.insert(w.precipitation);
        }
    }
    assert!(seen_rain.len() >= 2, "{seen_rain:?}");
}

#[test]
fn storms_move_and_raise_the_wind() {
    let g = game(2);
    let t = g.terrain();
    let wg = &content().worldgen["default"].weather;
    // Find a storm in the first days on any face.
    let (face, second, storm) = (0..6u8)
        .flat_map(|f| (0..96u64).map(move |h| (f, h * 3600)))
        .find_map(|(f, s)| t.storms_at(f, s).first().map(|st| (f, s, *st)))
        .expect("storms happen");
    assert!((wg.storm_radius_m.0..=wg.storm_radius_m.1).contains(&storm.radius_m));
    let w = t.weather_at(face, storm.x_m, storm.y_m, second);
    assert!(w.wind_bft >= wg.storm_bft, "{w:?}");
    assert_eq!(w.precipitation, 3);
    // Half an hour later the same storm has moved on.
    let later = t.storms_at(face, second + 1800);
    if let Some(s) = later
        .iter()
        .find(|s| s.radius_m == storm.radius_m && s.heading_deg == storm.heading_deg)
    {
        assert_ne!((s.x_m, s.y_m), (storm.x_m, storm.y_m));
    }
}

#[test]
fn weather_changes_are_reported_and_queryable() {
    let mut g = game(6);
    let mut changes = 0;
    // Step through one game day.
    while g.game_second() < 86_400 {
        for e in g.step() {
            if let Event::WeatherChanged {
                wind_bft,
                precipitation,
                ..
            } = e.event
            {
                assert!(wind_bft <= 12 && precipitation <= 3);
                changes += 1;
            }
        }
    }
    assert!(changes > 0, "no weather.changed in a day");
    let c = &g.state().cities[0];
    let w = g
        .query(
            "weather.at",
            &json!({"face": c.center.face, "x": c.center.x_m, "y": c.center.y_m}),
        )
        .unwrap();
    assert!(w["wind_bft"].as_u64().unwrap() <= 12);
    assert!(g.query("weather.storms", &json!({"face": 0})).unwrap()["storms"].is_array());
    assert!(g.query("weather.storms", &json!({"face": 7})).is_err());
    assert!(g.query("weather.at", &json!({"face": 0, "x": 1})).is_err());
}

#[test]
#[ignore = "prints a map for a look by eye"]
fn print_map() {
    let g = game(5);
    let c = &g.state().cities[0];
    let args = json!({"face": c.center.face, "x": c.center.x_m - 2000, "y": c.center.y_m - 1000,
        "w": 4000, "h": 2000, "step": 40});
    let p = g.query("terrain.patch", &args).unwrap();
    for r in p["rows"].as_array().unwrap() {
        println!("{}", r.as_str().unwrap());
    }
    println!("{}", g.query("country.list", &json!({})).unwrap());
}
