//! Countries, biomes, rivers, shores and terrain on the small test planet.

use content::{ContentSet, Ground};
use protocol::*;
use serde_json::{Value, json};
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

/// All four towns of the test planet with few citizens: two countries,
/// fast to build.
fn game(seed: u64) -> Game {
    let mut s = GameSettings::new(seed, SetupId::new("small_test").unwrap());
    s.cities = Some(4);
    s.citizens = Some(600);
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
        assert!(st.cities.iter().any(|city| city.country == country.id));
    }
    // Every city is the anchor of its own chart.
    for (i, city) in st.cities.iter().enumerate() {
        assert_eq!(
            (city.center.face, city.center.x_m, city.center.y_m),
            (i as u8, 0, 0)
        );
    }
    let list = g.query("country.list", &json!({})).unwrap();
    assert_eq!(
        list["countries"].as_array().unwrap().len(),
        st.countries.len()
    );
}

#[test]
fn buildings_keep_clear_of_water_and_rivers_run_in_a_bed() {
    let c = content();
    let t = &c.worldgen["default"].terrain;
    let mut river_points = 0;
    for seed in [5, 6, 7] {
        let g = game(seed);
        let st = g.state();
        let terrain = g.terrain();
        for b in &st.buildings {
            let (x, y) = (i64::from(b.pos.x_m), i64::from(b.pos.y_m));
            let s = terrain.sample(b.pos.face, x, y);
            assert!(
                s.ground != Ground::Water && s.height_dm > 0 && s.water_dm.is_none(),
                "building in the water at {:?}: {s:?}",
                b.pos
            );
            if let Some((d, r)) = nearest_river(&st.rivers, b.pos.face, x, y) {
                assert!(d > u64::from(r.width_m / 2 + t.bank_width_m + t.plot_clearance_m));
            }
        }
        let half = g.land().half_m(0);
        for r in &st.rivers {
            for &(x, y) in &r.points {
                let (x, y) = (i64::from(x), i64::from(y));
                if x.abs() >= half || y.abs() >= half {
                    continue;
                }
                river_points += 1;
                // The bed lies below its own water surface.
                let s = terrain.sample(r.face, x, y);
                assert_eq!(s.ground, Ground::Water, "river point ({x}, {y})");
                let level = s.water_dm.expect("water has a level");
                assert!(s.height_dm < level && level >= 0, "{s:?}");
                // Dry ground beside the river stands above that water. The
                // probe lies a little up or down the stream, where the water
                // has a slightly different level, hence the allowance.
                for off in [-1, 1] {
                    let reach = i64::from(r.width_m) + i64::from(t.bank_width_m) + 5;
                    let side = terrain.sample(r.face, x + off * reach, y + off * reach);
                    if side.ground != Ground::Water {
                        assert!(side.height_dm >= level - 10, "{side:?} beside {s:?}");
                    }
                }
            }
        }
    }
    assert!(
        river_points > 0,
        "no river near any town of the test worlds"
    );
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
        json!({"face": 4, "x": 0, "y": 0}),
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
    let (face, second, storm) = (0..4u8)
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
fn towns_stand_on_land_and_the_sea_lies_below_it() {
    let g = game(8);
    let st = g.state();
    let t = g.terrain();
    let fine = &content().worldgen["default"].terrain.fine;
    for city in &st.cities {
        let p = city.center;
        assert!(
            !t.coast.is_sea(p.face, p.x_m.into(), p.y_m.into()),
            "{}",
            city.name
        );
    }
    for b in &st.buildings {
        let inland = t
            .coast
            .inland_m(b.pos.face, b.pos.x_m.into(), b.pos.y_m.into());
        assert!(inland > 0, "building in the sea at {:?}", b.pos);
    }
    // A coarse grid over every chart: land above its water, sea floor below.
    let (mut land, mut sea) = (0, 0);
    for face in 0..st.cities.len() as u8 {
        for gy in -15..=15 {
            for gx in -15..=15 {
                let (x, y) = (gx * 500, gy * 500);
                let s = t.sample(face, x, y);
                if t.coast.is_sea(face, x, y) {
                    assert_eq!(s.ground, Ground::Water);
                    let level = s.water_dm.expect("standing water has a level");
                    assert!(s.height_dm < level, "floor at {s:?}");
                    assert!(s.height_dm >= -(fine.sea_depth_max_dm as i32) - 1 || level > 0);
                    assert!(t.coast.inland_m(face, x, y) <= 0);
                    sea += 1;
                } else {
                    if s.ground != Ground::Water {
                        assert!(
                            s.height_dm > 0 && s.water_dm.is_none(),
                            "land below the sea at {face} {x} {y}: {s:?}"
                        );
                    }
                    assert!(t.coast.inland_m(face, x, y) > 0);
                    land += 1;
                }
            }
        }
    }
    assert!(land > 0 && sea > 0, "land {land}, sea {sea}");
    let p = g
        .query(
            "terrain.patch",
            &json!({"face": 0, "x": 0, "y": 0, "w": 100, "h": 100, "step": 50}),
        )
        .unwrap();
    assert_eq!(p["sea_level_dm"], 0);
    assert_eq!(p["water_dm"].as_array().unwrap().len(), 2);
    // Out at sea in front of a port.
    let port = &st.ports[0];
    let rad = f64::from(port.sea_dir_deg).to_radians();
    let (x, y) = (
        i64::from(port.pos.x_m) + (rad.sin() * 300.0) as i64,
        i64::from(port.pos.y_m) + (rad.cos() * 300.0) as i64,
    );
    let far = g
        .query(
            "terrain.sample",
            &json!({"face": port.pos.face, "x": x, "y": y}),
        )
        .unwrap();
    assert_eq!(far["sea"], true, "{far}");
    assert!(far["inland_m"].as_i64().unwrap() < 0);
    assert_eq!(far["water_dm"], 0);
}

#[test]
fn every_country_has_a_port_on_its_shore() {
    let (g, h) = (game(11), game(11));
    let st = g.state();
    let t = g.terrain();
    let o = &content().worldgen["default"].ocean;
    assert_eq!(st.ports, h.state().ports);
    for country in &st.countries {
        assert!(
            st.ports.iter().any(|p| p.country == country.id),
            "{country:?} has no port"
        );
    }
    for (i, p) in st.ports.iter().enumerate() {
        assert_eq!(p.id.index(), i);
        let city = &st.cities[p.city.index()];
        assert_eq!(city.country, p.country);
        assert_eq!(p.pos.face, city.center.face);
        let (x, y) = (i64::from(p.pos.x_m), i64::from(p.pos.y_m));
        assert!(!t.coast.is_sea(p.pos.face, x, y), "port {i} on the water");
        // One step further out to sea is water.
        let rad = f64::from(p.sea_dir_deg).to_radians();
        let step = f64::from(o.port_step_m) * 1.5;
        let (sx, sy) = (x + (rad.sin() * step) as i64, y + (rad.cos() * step) as i64);
        assert!(
            t.coast.is_sea(p.pos.face, sx, sy),
            "port {i} not at the shore: {p:?}"
        );
        assert!(i64::from(p.coast_m) <= g.land().half_m(p.pos.face));
    }
    let list = g.query("port.list", &json!({})).unwrap();
    assert_eq!(list["ports"].as_array().unwrap().len(), st.ports.len());
}

#[test]
fn wind_is_stronger_over_the_sea() {
    let g = game(4);
    let t = g.terrain();
    let wg = &content().worldgen["default"].weather;
    let port = &g.state().ports[0];
    // Out at sea in front of the port.
    let rad = f64::from(port.sea_dir_deg).to_radians();
    let (x, y) = (
        i64::from(port.pos.x_m) + (rad.sin() * 300.0) as i64,
        i64::from(port.pos.y_m) + (rad.cos() * 300.0) as i64,
    );
    let face = port.pos.face;
    assert!(t.coast.is_sea(face, x, y));
    let biome_here = t.biome_at(face, x, y);
    for hour in 0..24 {
        let w = t.weather_at(face, x, y, hour * 3600);
        assert!(
            w.wind_bft >= biome_here.wind_bft.0 + wg.sea_wind_bonus_bft,
            "{w:?}"
        );
    }
}

#[test]
fn the_globe_shows_the_planet_and_its_cities() {
    let g = game(3);
    let globe = g.query("world.globe", &json!({"n": 16})).unwrap();
    assert_eq!(globe["n"], 16);
    assert_eq!(globe["radius_m"], 25_000);
    let faces = globe["faces"].as_array().unwrap();
    assert_eq!(faces.len(), 6);
    let legend = globe["legend"].as_object().unwrap();
    let mut letters = BTreeSet::new();
    for f in faces {
        let rows = f["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 16);
        assert_eq!(f["height_dm"].as_array().unwrap().len(), 16);
        for r in rows {
            let r = r.as_str().unwrap();
            assert_eq!(r.len(), 16);
            letters.extend(r.chars());
        }
    }
    assert!(letters.len() >= 3 && letters.contains(&'o'), "{letters:?}");
    assert!(letters.iter().all(|l| legend.contains_key(&l.to_string())));
    let cities = globe["cities"].as_array().unwrap();
    assert_eq!(cities.len(), g.state().cities.len());
    for c in cities {
        let d: Vec<i64> = c["dir"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_i64().unwrap())
            .collect();
        let len2: i64 = d.iter().map(|v| v * v).sum();
        assert!((len2 - 1_000_000_000_000).abs() < 10_000_000_000, "{d:?}");
    }
    assert!(cities.iter().any(|c| c["capital"] == true));
    assert_eq!(globe, g.query("world.globe", &json!({"n": 16})).unwrap());
    assert!(g.query("world.globe", &json!({"n": 7})).is_err());
    assert_eq!(g.query("world.globe", &json!({})).unwrap()["n"], 64);
}

#[test]
fn a_save_game_brings_its_planet_back() {
    let g = game(12);
    let loaded = Game::load(&g.save(), content()).expect("loads");
    assert_eq!(loaded.checksum(), g.checksum());
    let args = json!({"face": 1, "x": -300, "y": -300, "w": 600, "h": 600, "step": 30});
    assert_eq!(
        loaded.query("terrain.patch", &args).unwrap(),
        g.query("terrain.patch", &args).unwrap()
    );
}

#[test]
#[ignore = "prints a map for a look by eye"]
fn print_world() {
    let g = game(5);
    let t = g.terrain();
    for face in 0..g.state().cities.len() as u8 {
        println!("chart of city {face}");
        for gy in (-30..=30).rev() {
            let row: String = (-30..=30)
                .map(|gx| {
                    let (x, y) = (gx * 250, gy * 250);
                    if (x, y) == (0, 0) {
                        'C'
                    } else if g.state().ports.iter().any(|p| {
                        p.pos.face == face
                            && (i64::from(p.pos.x_m) - x).abs() < 125
                            && (i64::from(p.pos.y_m) - y).abs() < 125
                    }) {
                        'P'
                    } else if t.coast.is_sea(face, x, y) {
                        '~'
                    } else {
                        t.sample(face, x, y).ground.letter()
                    }
                })
                .collect();
            println!("{row}");
        }
    }
    println!("{}", serde_json::to_string(&g.state().ports).unwrap());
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

#[test]
fn countries_and_borders_can_be_drawn() {
    let g = game(5);
    let countries = g.query("world.countries", &json!({})).unwrap();
    let list = countries["countries"].as_array().unwrap();
    assert_eq!(list.len(), g.state().countries.len());
    let mut codes = BTreeSet::new();
    let mut colours = BTreeSet::new();
    for c in list {
        let code = c["code"].as_str().unwrap();
        assert_eq!(code.chars().count(), 3, "{code}");
        assert!(codes.insert(code.to_string()), "code {code} twice");
        assert!(colours.insert(c["colour"].as_u64().unwrap()));
        assert!(c["colour"].as_u64().unwrap() < countries["colours"].as_u64().unwrap());
        assert!(c["capital"].is_u64());
        assert!(c["area_km2"].as_u64().unwrap() > 0);
        // Districts count from 1 within a country.
        let cities = c["cities"].as_array().unwrap();
        assert!(!cities.is_empty());
        assert_eq!(cities[0]["district"], 1);
    }

    let borders = g.query("world.borders", &json!({"coast": true})).unwrap();
    let lines = borders["lines"].as_array().unwrap();
    assert!(!lines.is_empty());
    let kinds = ["river", "ridge", "open", "coast", "wilderness"];
    for l in lines {
        for s in l["sections"].as_array().unwrap() {
            assert!(kinds.contains(&s["kind"].as_str().unwrap()));
            for p in s["points"].as_array().unwrap() {
                // Points lie on the unit sphere, in millionths.
                let len2: i64 = p
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_i64().unwrap().pow(2))
                    .sum();
                assert!((len2 - 1_000_000_000_000).abs() < 20_000_000, "{p}");
            }
        }
    }
    // Without the coast only land borders are left, and a far level is thinner.
    let land = g.query("world.borders", &json!({})).unwrap();
    assert!(land["lines"].as_array().unwrap().len() < lines.len());
    let count = |v: &serde_json::Value| -> usize {
        v["lines"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|l| l["sections"].as_array().unwrap())
            .map(|s| s["points"].as_array().unwrap().len())
            .sum()
    };
    let far = g
        .query("world.borders", &json!({"coast": true, "level": 3}))
        .unwrap();
    assert!(count(&far) * 3 < count(&borders));
    assert!(g.query("world.borders", &json!({"level": 9})).is_err());

    // The globe shows countries and districts as layers.
    let globe = g
        .query("world.globe", &json!({"n": 16, "layer": "country"}))
        .unwrap();
    let text: String = globe["faces"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|f| f["rows"].as_array().unwrap())
        .map(|r| r.as_str().unwrap())
        .collect();
    assert!(text.contains('0') && text.contains('.'));
    assert!(g.query("world.globe", &json!({"layer": "roads"})).is_err());
}

#[test]
fn charts_lie_on_the_globe_and_points_go_there_and_back() {
    let g = game(5);
    let charts = g.query("world.charts", &json!({})).unwrap();
    let radius_dm = charts["radius_m"].as_i64().unwrap() * 10;
    let unit = charts["unit"].as_i64().unwrap() as f64;
    let list = charts["charts"].as_array().unwrap();
    assert_eq!(list.len(), g.state().cities.len());
    let v3 = |v: &Value| -> [f64; 3] {
        let a = v.as_array().unwrap();
        [0, 1, 2].map(|k| a[k].as_f64().unwrap())
    };
    for c in list {
        let city = c["city"].as_u64().unwrap();
        let (origin, east, north) = (v3(&c["origin_dm"]), v3(&c["east"]), v3(&c["north"]));
        let half_dm = c["half_m"].as_i64().unwrap() * 10;
        // The axes are unit vectors at right angles on the sphere's tangent.
        let dot = |a: [f64; 3], b: [f64; 3]| (0..3).map(|k| a[k] * b[k]).sum::<f64>();
        assert!((dot(east, east).sqrt() / unit - 1.0).abs() < 1e-4);
        assert!((dot(east, north) / unit / unit).abs() < 1e-4);
        assert!((dot(origin, east) / unit / radius_dm as f64).abs() < 1e-4);
        assert!((dot(origin, origin).sqrt() - radius_dm as f64).abs() < 10.0);

        // The town stands on its chart and has a footprint around the anchor.
        let foot = &c["footprint"];
        let (built, planned) = (
            foot["radius_dm"].as_i64().unwrap(),
            foot["planned_radius_dm"].as_i64().unwrap(),
        );
        assert!(built > 1_000 && built <= planned && planned <= 2 * half_dm, "{foot}");
        let outline = foot["outline"].as_array().unwrap();
        assert!(outline.len() >= 3);
        assert_eq!(outline.len(), foot["outline_dirs"].as_array().unwrap().len());
        // Counter-clockwise and convex.
        let pt = |k: usize| {
            let p = &outline[k % outline.len()];
            (p[0].as_i64().unwrap(), p[1].as_i64().unwrap())
        };
        for k in 0..outline.len() {
            let (o, a, b) = (pt(k), pt(k + 1), pt(k + 2));
            assert!((a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0) > 0);
        }

        // Chart to globe and back, at the anchor, in town and at the edge.
        for (x, y) in [(0, 0), (12_340, -5_670), (-half_dm, half_dm), (half_dm, -77)] {
            let there = g
                .query("world.locate", &json!({"city": city, "x_dm": x, "y_dm": y}))
                .unwrap();
            let chart = &there["chart"];
            assert_eq!(chart["city"], city, "{there}");
            assert_eq!(chart["inside"], true);
            assert_eq!((chart["x_dm"].as_i64(), chart["y_dm"].as_i64()), (Some(x), Some(y)));

            // The formula of the catalogue gives the same point in space.
            let flat: [f64; 3] =
                std::array::from_fn(|k| origin[k] + (east[k] * x as f64 + north[k] * y as f64) / unit);
            let len = dot(flat, flat).sqrt();
            let up = radius_dm as f64 + there["height_dm"].as_f64().unwrap();
            let surface = v3(&there["surface_dm"]);
            for k in 0..3 {
                assert!((flat[k] / len * up - surface[k]).abs() <= 10.0, "{there}");
            }

            // From that point in space back to the same place.
            let back = g
                .query("world.locate", &json!({"pos_dm": there["surface_dm"]}))
                .unwrap();
            let chart = &back["chart"];
            // Towns stand so close on the small test planet that the edge
            // of a chart lies on the chart of a neighbour.
            if x.abs() < half_dm / 4 && y.abs() < half_dm / 4 {
                assert_eq!(chart["city"], city);
            }
            if chart["city"] == city {
                let (bx, by) = (chart["x_dm"].as_i64().unwrap(), chart["y_dm"].as_i64().unwrap());
                assert!((bx - x).abs() <= 10 && (by - y).abs() <= 10, "({x}, {y}) -> ({bx}, {by})");
            }

            // On the chart the globe has the ground of the city.
            if x % 10 == 0 && y % 10 == 0 {
                let town = g
                    .query("terrain.sample", &json!({"face": city, "x": x / 10, "y": y / 10}))
                    .unwrap();
                let (a, b) = (
                    there["height_dm"].as_i64().unwrap(),
                    town["height_dm"].as_i64().unwrap(),
                );
                assert!((a - b).abs() <= 3, "({x}, {y}): globe {a}, chart {b}");
                assert_eq!(there["ground"] == "water", town["ground"] == "water");
            }
        }
    }
    // The far side of the planet belongs to no chart; bad points are refused.
    let c0 = v3(&list[0]["origin_dm"]);
    let far = g
        .query("world.locate", &json!({"pos_dm": [-c0[0] as i64, -c0[1] as i64, -c0[2] as i64]}))
        .unwrap();
    assert!(far["chart"].is_null() || far["chart"]["city"] != list[0]["city"]);
    assert!(g.query("world.locate", &json!({"pos_dm": [0, 0, 0]})).is_err());
    assert!(g.query("world.locate", &json!({"city": 0, "x_dm": 1 << 30, "y_dm": 0})).is_err());
    assert!(g.query("world.locate", &json!({"city": 99, "x_dm": 0, "y_dm": 0})).is_err());
}

#[test]
fn globe_tiles_join_each_other_and_the_ground_of_the_cities() {
    let g = game(5);
    let tile = |args: Value| g.query("world.tile", &args).unwrap();
    let rows = |t: &Value, key: &str| -> Vec<Vec<Value>> {
        t[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| match r {
                Value::String(s) => s.chars().map(|c| json!(c.to_string())).collect(),
                other => other.as_array().unwrap().clone(),
            })
            .collect()
    };
    // Neighbours on one level share an edge, in every layer.
    let (a, b) = (
        tile(json!({"face": 0, "level": 3, "x": 2, "y": 5, "n": 8})),
        tile(json!({"face": 0, "level": 3, "x": 3, "y": 5, "n": 8})),
    );
    for key in ["height_dm", "water_dm", "ground", "biome"] {
        let (ra, rb) = (rows(&a, key), rows(&b, key));
        assert_eq!(ra.len(), 9);
        for j in 0..9 {
            assert_eq!(ra[j].len(), 9);
            assert_eq!(ra[j][8], rb[j][0], "{key} row {j}");
        }
    }
    // The level above carries every second corner of the finer tile.
    let fine = tile(json!({"face": 0, "level": 4, "x": 4, "y": 10, "n": 8}));
    let (ha, hf) = (rows(&a, "height_dm"), rows(&fine, "height_dm"));
    for j in 0..=4 {
        for i in 0..=4 {
            assert_eq!(ha[j][i], hf[2 * j][2 * i]);
        }
    }
    // Land and sea both show on a whole face, water lies below its surface.
    let face = tile(json!({"face": 0, "level": 0, "x": 0, "y": 0, "n": 32, "dirs": true}));
    let (h, w) = (rows(&face, "height_dm"), rows(&face, "water_dm"));
    assert_eq!(rows(&face, "dirs").len(), 33);
    let mut wet = 0;
    for j in 0..33 {
        for i in 0..33 {
            match w[j][i].as_i64() {
                Some(level) => {
                    wet += 1;
                    assert!(h[j][i].as_i64().unwrap() < level);
                }
                None => assert!(h[j][i].as_i64().unwrap() > 0),
            }
        }
    }
    assert!(wet > 0 && wet < 33 * 33, "{wet} wet corners");

    // A fine tile over a city: the corners on the chart are the city's
    // ground, and the ground has no step where the chart ends.
    let charts = g.query("world.charts", &json!({})).unwrap();
    let chart = &charts["charts"][0];
    let (half_dm, blend_dm) = (
        chart["half_m"].as_i64().unwrap() * 10,
        charts["blend_m"].as_i64().unwrap() * 10,
    );
    let at = |x: i64, y: i64| {
        g.query("world.locate", &json!({"city": chart["city"], "x_dm": x, "y_dm": y}))
            .unwrap()
    };
    // Walk east out of the chart through the band, 20 m at a time.
    let edge = at(half_dm, 0);
    let east = edge["surface_dm"].as_array().unwrap().clone();
    let origin = chart["origin_dm"].as_array().unwrap();
    let step: Vec<i64> = (0..3)
        .map(|k| (east[k].as_i64().unwrap() - origin[k].as_i64().unwrap()) * 200 / half_dm)
        .collect();
    let mut last = edge["height_dm"].as_i64().unwrap();
    let (mut shares, mut left) = (Vec::new(), false);
    for n in 1..=(blend_dm / 200 + 20) {
        let pos: Vec<i64> = (0..3).map(|k| east[k].as_i64().unwrap() + step[k] * n).collect();
        let p = g.query("world.locate", &json!({"pos_dm": pos})).unwrap();
        let h = p["height_dm"].as_i64().unwrap();
        assert!((h - last).abs() <= 150, "step {n}: {last} -> {h}");
        last = h;
        // On the small test planet the chart of a neighbour may begin here.
        let own = p["chart"]["city"] == chart["city"];
        match p["chart"]["share_permille"].as_i64().filter(|_| own) {
            Some(s) => {
                assert!(!left);
                assert_eq!(p["chart"]["inside"], false);
                shares.push(s);
            }
            None => left = true,
        }
    }
    assert!(left, "the band ends");
    assert!(shares.windows(2).all(|w| w[0] >= w[1]) && shares[0] > 900, "{shares:?}");
    assert!(*shares.last().unwrap() < 100);

    // The tile that holds the anchor names the city.
    let dir = at(0, 0)["dir"].as_array().unwrap().clone();
    let d: Vec<f64> = dir.iter().map(|v| v.as_f64().unwrap()).collect();
    let mut found = false;
    for f in 0..6 {
        let t = tile(json!({"face": f, "level": 0, "x": 0, "y": 0, "n": 2}));
        let n: Vec<f64> = t["axes"]["normal"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
        let along = (0..3).map(|k| d[k] * n[k]).sum::<f64>();
        if along >= d.iter().map(|v| v.abs()).fold(0.0, f64::max) - 0.5 {
            found |= t["cities"].as_array().unwrap().contains(&chart["city"]);
        }
    }
    assert!(found, "no face tile names the city");

    for bad in [
        json!({"face": 6, "level": 0, "x": 0, "y": 0}),
        json!({"face": 0, "level": 15, "x": 0, "y": 0}),
        json!({"face": 0, "level": 2, "x": 4, "y": 0}),
        json!({"face": 0, "level": 2, "x": 0, "y": 0, "n": 12}),
    ] {
        assert!(g.query("world.tile", &bad).is_err(), "{bad}");
    }
}

#[test]
fn network_routes_and_facilities_can_be_asked() {
    let g = game(5);
    let net = g.query("world.network", &json!({})).unwrap();
    let nodes = net["nodes"].as_array().unwrap();
    let edges = net["edges"].as_array().unwrap();
    assert!(!edges.is_empty());
    let ids: BTreeSet<u64> = nodes.iter().map(|n| n["id"].as_u64().unwrap()).collect();
    for e in edges {
        assert!(ids.contains(&e["from"].as_u64().unwrap()));
        assert!(ids.contains(&e["to"].as_u64().unwrap()));
        assert!(e["length_m"].as_i64().unwrap() > 0);
        assert_eq!(e["class"].is_string(), e["mode"] == "road", "{e}");
        assert_eq!(
            e["points"].as_array().unwrap().is_empty(),
            e["mode"] == "air"
        );
    }
    for (name, holds) in net["promises"].as_object().unwrap() {
        assert_eq!(holds, true, "promise {name}");
    }
    // Filters: one mode only, and no lines on request.
    let rail = g
        .query("world.network", &json!({"mode": "rail", "points": false}))
        .unwrap();
    for e in rail["edges"].as_array().unwrap() {
        assert_eq!(e["mode"], "rail");
        assert!(e.get("points").is_none());
    }
    assert!(g.query("world.network", &json!({"mode": "foot"})).is_err());

    // Every pair of cities has a route; customs are due once, abroad only.
    let cities = g.state().cities.clone();
    for a in &cities {
        for b in &cities {
            if a.id == b.id {
                continue;
            }
            let r = g
                .query("world.route", &json!({"from": a.id, "to": b.id}))
                .unwrap();
            assert_eq!(r["found"], true, "{} to {}", a.id.0, b.id.0);
            assert!(r["minutes"].as_i64().unwrap() > 0);
            let borders = r["borders"].as_array().unwrap();
            let customs = borders.iter().filter(|x| x["customs"] == true).count();
            assert_eq!(customs, usize::from(a.country != b.country), "{r}");
            assert_eq!(r["customs_at"].is_null(), a.country == b.country);
            // A road route is never faster than the fastest route.
            let road = g
                .query(
                    "world.route",
                    &json!({"from": a.id, "to": b.id, "mode": "road"}),
                )
                .unwrap();
            if road["found"] == true {
                assert!(road["minutes"].as_i64() >= r["minutes"].as_i64());
                for leg in road["legs"].as_array().unwrap() {
                    assert_eq!(leg["mode"], "road");
                }
                // On the road customs stand at a border crossing.
                if a.country != b.country {
                    assert_eq!(road["customs_at"]["kind"], "crossing", "{road}");
                    assert_eq!(road["customs"]["post"], "road");
                }
            }
            // The route names what customs cost: once the fee of the
            // country of destination, nothing at home, and the time of the
            // clearance plus the checks on the way.
            let priced = g
                .query(
                    "world.route",
                    &json!({"from": a.id, "to": b.id, "tier": "m", "firm": 0}),
                )
                .unwrap();
            let c = &priced["customs"];
            let wait = c["minutes"].as_i64().unwrap();
            assert_eq!(
                priced["minutes_with_customs"].as_i64().unwrap(),
                priced["minutes"].as_i64().unwrap() + wait
            );
            if a.country == b.country {
                assert_eq!(c["fee_cents"], 0, "{priced}");
            } else {
                let rates = g.query("customs.rates", &json!({})).unwrap();
                let fee = &rates["countries"][b.country.index()]["fees"][3];
                assert_eq!(
                    (&fee["tier"], &c["fee_cents"]),
                    (&json!("m"), &fee["fee_cents"])
                );
                assert!(wait >= 30, "a clearance takes time: {priced}");
                assert!(c["delivery"].is_string());
            }
        }
    }
    assert!(
        g.query("world.route", &json!({"from": 0, "to": 99}))
            .is_err()
    );

    let all = g.query("world.facilities", &json!({})).unwrap();
    let list = all["facilities"].as_array().unwrap();
    for kind in ["port", "airport"] {
        assert!(list.iter().any(|f| f["kind"] == kind), "no {kind}");
    }
    let airports = g
        .query("world.facilities", &json!({"kind": "airport"}))
        .unwrap();
    for f in airports["facilities"].as_array().unwrap() {
        assert_eq!(f["kind"], "airport");
        assert_eq!(f["owner"], "public");
    }
    assert!(
        g.query("world.facilities", &json!({"kind": "shed"}))
            .is_err()
    );
}
