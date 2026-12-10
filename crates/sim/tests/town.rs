//! Streets, blocks and plots of generated cities.

use content::{BuildingForm, ContentSet};
use protocol::*;
use sim::Game;
use sim::town::{Access, BlockKind, CityStreets, RoadClass, RoadUse, Yard};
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

/// SVG of one city: roads by class, plots, houses, parks, square.
fn svg(st: &CityStreets, widths: [u32; 3]) -> String {
    // PP_SVG_DEBUG marks open row ends and land without a plot.
    let debug = std::env::var_os("PP_SVG_DEBUG").is_some();
    let xs = st.nodes.iter().map(|n| n.x_dm);
    let ys = st.nodes.iter().map(|n| n.y_dm);
    let (x0, x1) = (xs.clone().min().unwrap() - 300, xs.max().unwrap() + 300);
    let (y0, y1) = (ys.clone().min().unwrap() - 300, ys.max().unwrap() + 300);
    let mut out = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='{x0} {} {} {}' width='1600' height='{}'>\n<rect x='{x0}' y='{}' width='{}' height='{}' fill='#dfe3cf'/>\n<g transform='scale(1,-1)'>\n",
        -y1,
        x1 - x0,
        y1 - y0,
        1600 * (y1 - y0) / (x1 - x0),
        -y1,
        x1 - x0,
        y1 - y0
    );
    // Nine in ten houses stand nearer the middle than `far`; beyond it an
    // empty plot is open land held back for growth, not a gap in town.
    let m = st.nodes[0];
    let from_m = |x: i32, y: i32| f64::from(x - m.x_dm).hypot(f64::from(y - m.y_dm));
    let mut reach: Vec<f64> = st
        .plots
        .iter()
        .filter(|p| p.building.is_some())
        .map(|p| from_m(p.x_dm, p.y_dm))
        .collect();
    reach.sort_by(f64::total_cmp);
    let far = reach.get(reach.len() * 9 / 10).copied().unwrap_or(0.0);
    let mut lived_in = vec![false; st.blocks.len()];
    for p in st.plots.iter().filter(|p| p.building.is_some()) {
        if let Some(b) = p.block {
            lived_in[b as usize] = true;
        }
    }
    for (bi, b) in st.blocks.iter().enumerate() {
        let fill = match b.kind {
            BlockKind::Housing if !lived_in[bi] => "#dfe3cf",
            BlockKind::Market | BlockKind::Square => "#d8c9a8",
            BlockKind::Park => "#9cc47a",
            BlockKind::Green => "#b9d49a",
            BlockKind::Water => "#b9d49a",
            BlockKind::Rails => "#b5b0a8",
            // Land of a housing block that no plot holds is its common
            // inside: a paved court in the core, trees and grass outside.
            BlockKind::Housing if b.zone == content::Zone::Industry => "#a9afbd",
            BlockKind::Housing if b.zone == content::Zone::Trade => "#c6cad3",
            BlockKind::Housing if debug => "#c9b38c",
            BlockKind::Housing if b.central => "#cdc8bb",
            BlockKind::Housing => "#a6c58b",
        };
        let pts: Vec<String> = b
            .outline
            .iter()
            .map(|q| format!("{},{}", q.0, q.1))
            .collect();
        out += &format!("<polygon points='{}' fill='{fill}'/>\n", pts.join(" "));
    }
    for (ways, colour) in [(&st.canals, "#7fb3d5"), (&st.rails, "#6b6b6b")] {
        for w in ways {
            let pts: Vec<String> = w.pts.iter().map(|q| format!("{},{}", q.0, q.1)).collect();
            out += &format!("<polyline points='{}' fill='none' stroke='{colour}' stroke-width='{}'/>\n", pts.join(" "), w.width_dm);
        }
    }
    for p in &st.plots {
        let rect = |w: f64, d: f64, cx: f64, cy: f64| {
            let f = (f64::from(p.front_deg)).to_radians();
            let (vx, vy) = (-f.sin(), -f.cos()); // back
            let (ux, uy) = (vy, -vx);
            [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                .iter()
                .map(|(a, b)| {
                    format!(
                        "{:.0},{:.0}",
                        cx + a * w / 2.0 * ux + b * d / 2.0 * vx,
                        cy + a * w / 2.0 * uy + b * d / 2.0 * vy
                    )
                })
                .collect::<Vec<_>>()
                .join(" ")
        };
        // Yards as they look from above; a plot without a house is fallow.
        let fill = match (p.building.is_some(), p.yard) {
            (false, _) if from_m(p.x_dm, p.y_dm) >= far => "#dfe3cf",
            (false, _) => "#d9a58f",
            (_, Yard::Garden) => "#b4d296",
            (_, Yard::Paved) => "#d8d4c9",
            (_, Yard::Parking) => "#bfc0c6",
            (_, Yard::Garage) => "#c4b9a4",
        };
        let pts: Vec<String> = p
            .corners()
            .iter()
            .map(|q| format!("{},{}", q.0, q.1))
            .collect();
        out += &format!(
            "<polygon points='{}' fill='{fill}' stroke='#a09a88' stroke-width='{}'/>\n",
            pts.join(" "),
            if fill == "#dfe3cf" { 0 } else { 2 }
        );
        if let Some(h) = p.house {
            out += &format!(
                "<polygon points='{}' fill='{}'/>\n",
                rect(
                    f64::from(h.width_dm),
                    f64::from(h.depth_dm),
                    f64::from(h.x_dm),
                    f64::from(h.y_dm)
                ),
                match (
                    p.landmark,
                    p.corner,
                    debug && (p.open_left || p.open_right),
                    p.central
                ) {
                    (true, ..) => "#5b4a8a",
                    (_, true, ..) => "#6e2a1e",
                    (_, _, true, _) => "#2f6fb0",
                    (.., true) => "#a0523c",
                    _ => "#c07a55",
                }
            );
        }
        if let Some(o) = p.outbuilding {
            out += &format!(
                "<polygon points='{}' fill='{}'/>\n",
                rect(
                    f64::from(o.width_dm),
                    f64::from(o.depth_dm),
                    f64::from(o.x_dm),
                    f64::from(o.y_dm)
                ),
                match o.kind {
                    sim::town::OutbuildingKind::Shed => "#7d6a58",
                    sim::town::OutbuildingKind::RearHouse => "#b5653f",
                }
            );
        }
    }
    for s in &st.segments {
        let (a, b) = (st.nodes[s.a as usize], st.nodes[s.b as usize]);
        let colour = match (s.bridge, s.built) {
            (true, _) => "#5a5a6a",
            (_, false) => "#c8c2b0",
            _ => "#fbfaf5",
        };
        out += &format!(
            "<line x1='{}' y1='{}' x2='{}' y2='{}' stroke='{colour}' stroke-width='{}' stroke-linecap='round'/>\n",
            a.x_dm,
            a.y_dm,
            b.x_dm,
            b.y_dm,
            widths[s.class.index()]
        );
    }
    let mut misses = Vec::new();
    if debug {
        fullness(st, &mut misses);
    }
    for (x, y) in misses {
        out += &format!("<circle cx='{x:.0}' cy='{y:.0}' r='9' fill='#e0206a'/>\n");
    }
    let mut marks = Vec::new();
    if debug {
        frontage(st, widths, &mut marks);
    }
    for (x, y, back) in marks {
        let fill = if back { "#111111" } else { "#ff00ff" };
        out += &format!("<circle cx='{x:.0}' cy='{y:.0}' r='16' fill='{fill}'/>\n");
    }
    out += "</g></svg>\n";
    out
}

#[test]
#[ignore = "writes SVG plans of cities to PP_SVG_DIR for a look by eye"]
fn dump_city_plans() {
    let dir = std::env::var("PP_SVG_DIR").expect("set PP_SVG_DIR");
    let g = game(5, 4, 60_000);
    let sg = &g.worldgen().streets;
    let widths =
        [RoadClass::Lane, RoadClass::Street, RoadClass::Main].map(|c| CityStreets::width_dm(sg, c));
    for (i, st) in g.state().streets.iter().enumerate().take(6) {
        std::fs::write(format!("{dir}/city{i}.svg"), svg(st, widths)).unwrap();
        println!(
            "city {i}: pop {} nodes {} segments {} blocks {} plots {} houses {}",
            g.state().cities[i].population,
            st.nodes.len(),
            st.segments.len(),
            st.blocks.len(),
            st.plots.len(),
            st.plots.iter().filter(|p| p.building.is_some()).count()
        );
    }
}

/// Generated cities in the sample format of `tools/city-samples`, so the
/// same script that measures real towns (`analyze.py`) measures ours.
/// Coordinates are metres written as degrees around latitude 0.
#[test]
#[ignore = "writes generated cities to PP_SAMPLES_DIR for tools/city-samples/analyze.py"]
fn dump_city_samples() {
    use serde_json::json;
    let dir = std::env::var("PP_SAMPLES_DIR").expect("set PP_SAMPLES_DIR");
    let ll = |x_dm: f64, y_dm: f64| json!([y_dm / 10.0 / 110_540.0, x_dm / 10.0 / 111_320.0]);
    for (seed, cities, citizens) in [
        (5, 4, 60_000),
        (6, 4, 60_000),
        (7, 4, 24_000),
        (8, 4, 24_000),
        (9, 4, 8_000),
        (10, 4, 8_000),
    ] {
        let g = game(seed, cities, citizens);
        for (i, st) in g.state().streets.iter().enumerate() {
            let m = st.nodes[0];
            let rel = |x: i32, y: i32| ll(f64::from(x - m.x_dm), f64::from(y - m.y_dm));
            let population = g.state().cities[i].population;
            let class = match population {
                0..2_000 => "village",
                2_000..10_000 => "small_town",
                10_000..50_000 => "town",
                _ => "city",
            };
            let reach = st
                .segments
                .iter()
                .filter(|s| s.built)
                .flat_map(|s| [s.a, s.b])
                .map(|n| {
                    let n = st.nodes[n as usize];
                    f64::from(n.x_dm - m.x_dm).hypot(f64::from(n.y_dm - m.y_dm)) / 10.0
                })
                .fold(0.0, f64::max);
            let roads: Vec<_> = st
                .segments
                .iter()
                .enumerate()
                .filter(|(_, s)| s.built)
                .map(|(k, s)| {
                    let (a, b) = (st.nodes[s.a as usize], st.nodes[s.b as usize]);
                    let highway = match s.class {
                        RoadClass::Main => "secondary",
                        RoadClass::Street => "residential",
                        RoadClass::Lane => "living_street",
                    };
                    json!({"id": k, "tags": {"highway": highway}, "nodes": [s.a, s.b],
                           "pts": [rel(a.x_dm, a.y_dm), rel(b.x_dm, b.y_dm)]})
                })
                .collect();
            let buildings: Vec<_> = st
                .plots
                .iter()
                .enumerate()
                .filter(|(_, p)| p.house.is_some())
                .map(|(k, p)| {
                    let mut ring: Vec<_> = house_corners(p)
                        .iter()
                        .map(|c| ll(c.0 - f64::from(m.x_dm), c.1 - f64::from(m.y_dm)))
                        .collect();
                    ring.push(ring[0].clone());
                    let tags = if p.landmark {
                        json!({"building": "yes", "amenity": "townhall"})
                    } else {
                        json!({"building": "yes"})
                    };
                    json!({"id": k, "tags": tags, "pts": ring})
                })
                .collect();
            let features: Vec<_> = st
                .blocks
                .iter()
                .enumerate()
                .filter_map(|(k, b)| {
                    let tags = match b.kind {
                        BlockKind::Market | BlockKind::Square => json!({"place": "square"}),
                        BlockKind::Park => json!({"leisure": "park"}),
                        BlockKind::Green => json!({"landuse": "grass"}),
                        BlockKind::Water => json!({"waterway": "canal"}),
                        BlockKind::Rails => json!({"landuse": "railway"}),
                        BlockKind::Housing => return None,
                    };
                    let mut ring: Vec<_> = b.outline.iter().map(|q| rel(q.0, q.1)).collect();
                    ring.push(ring[0].clone());
                    Some(json!({"id": k, "tags": tags, "pts": ring}))
                })
                .collect();
            let sample = json!({
                "place": {"id": i, "name": format!("gen-{seed}-{i}"), "place": "town", "population": population,
                          "class": class, "radius_m": (reach + 60.0).round(), "lat": 0.0, "lon": 0.0},
                "region": "generator", "source": "sim::town",
                "roads": roads, "buildings": buildings, "features": features, "nodes": [],
            });
            std::fs::write(
                format!("{dir}/generator__{seed}_{i}.json"),
                sample.to_string(),
            )
            .unwrap();
            println!(
                "gen-{seed}-{i}: pop {population} reach {reach:.0} m houses {}",
                st.plots.iter().filter(|p| p.house.is_some()).count()
            );
        }
    }
}

/// Twice the signed area of a plot outline.
fn area2(q: &[(i32, i32); 4]) -> i64 {
    (0..4)
        .map(|i| {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            i64::from(a.0) * i64::from(b.1) - i64::from(a.1) * i64::from(b.0)
        })
        .sum()
}

/// Whether a point lies inside a convex, counter-clockwise outline, with
/// some slack in dm.
fn within(q: &[(i32, i32); 4], p: (f64, f64), slack: f64) -> bool {
    (0..4).all(|i| {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let (ax, ay) = (f64::from(a.0), f64::from(a.1));
        let (dx, dy) = (f64::from(b.0) - ax, f64::from(b.1) - ay);
        let len = dx.hypot(dy).max(1.0);
        (dx * (p.1 - ay) - dy * (p.0 - ax)) / len >= -slack
    })
}

/// Corners of the house on a plot.
fn house_corners(p: &sim::town::Plot) -> Vec<(f64, f64)> {
    let h = p.house.expect("house");
    let f = f64::from(p.front_deg).to_radians();
    let (vx, vy) = (-f.sin(), -f.cos());
    let (ux, uy) = (vy, -vx);
    let (w, d) = (f64::from(h.width_dm) / 2.0, f64::from(h.depth_dm) / 2.0);
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
        .iter()
        .map(|(a, b)| {
            (
                f64::from(h.x_dm) + a * w * ux + b * d * vx,
                f64::from(h.y_dm) + a * w * uy + b * d * vy,
            )
        })
        .collect()
}

#[test]
fn cities_get_streets_blocks_plots_and_houses() {
    let g = game(7, 4, 30_000);
    let st = g.state();
    let sg = &g.worldgen().streets;
    assert_eq!(st.streets.len(), st.cities.len());
    for (b_index, b) in st.buildings.iter().enumerate() {
        let layout = &st.streets[b.city.index()];
        let plot = &layout.plots[b.plot as usize];
        // (A business on the ground floor shares the plot of its house.)
        let me = Some(b_index as u32);
        assert!(plot.building == me || plot.ground_building == me);
        let house = plot.house.expect("a building has a house");
        assert!(house.width_dm <= plot.house_max_dm.0 && house.depth_dm <= plot.house_max_dm.1);
        // A garage or parking behind the house has a way in from the
        // street (Keith, 07.12.2026).
        use sim::town::{Access, Yard};
        let cars = matches!(plot.yard, Yard::Garage | Yard::Parking);
        assert_eq!(cars, plot.access != Access::None, "{plot:?}");
        match plot.access {
            Access::Drive => {
                let free = plot.width_dm - house.width_dm;
                let beside = if plot.house_side == 0 { free / 2 } else { free };
                assert!(!plot.attached && beside >= sg.drive_m * 10, "{plot:?}");
            }
            Access::Passage => {
                assert!(plot.attached && house.width_dm >= sg.passage_house_m * 10);
            }
            Access::None => {}
        }
        // The house stands on its plot, which follows the street.
        for c in house_corners(plot) {
            assert!(within(&plot.corners(), c, 12.0), "{plot:?} {c:?}");
        }
        // Its road exists already.
        assert!(layout.segments[plot.segment as usize].built, "{plot:?}");
        assert_eq!(b.pos.face, layout.face);
    }
    let cell = g.worldgen().build_grid.module_m as i32 * 10;
    for (layout, city) in st.streets.iter().zip(&st.cities) {
        assert_eq!(layout.city, city.id.0);
        let has_centre = city.population >= sg.centre.min_population;
        // (A town whose middle lies on a bank has no room for a market.)
        assert!(layout.square.is_some() <= has_centre, "{}", city.population);
        for p in &layout.plots {
            // Four corners, counter-clockwise, never folded over.
            assert!(area2(&p.corners()) > 0, "{p:?}");
            assert!(p.central <= has_centre);
            if let Some(b) = p.block {
                assert_eq!(layout.blocks[b as usize].kind, BlockKind::Housing);
            }
            // A rectangle on points of the building grid, its front on
            // the side it faces (Bauraster, 09.12.2026): of whole cells,
            // or turned by 45 degrees along a diagonal street.
            let o = p.corners();
            let (xs, ys) = (o.map(|q| q.0), o.map(|q| q.1));
            for v in xs.iter().chain(&ys) {
                assert_eq!(v.rem_euclid(cell), 0, "{p:?}");
            }
            let (e, g) = (
                (o[1].0 - o[0].0, o[1].1 - o[0].1),
                (o[3].0 - o[0].0, o[3].1 - o[0].1),
            );
            assert_eq!(e.0 * g.0 + e.1 * g.1, 0, "{p:?}");
            assert_eq!((o[2].0 - o[1].0, o[2].1 - o[1].1), g, "{p:?}");
            if p.front_deg % 90 == 0 {
                assert!(e.0 == 0 || e.1 == 0, "{p:?}");
            } else {
                assert_eq!(p.front_deg % 90, 45, "{p:?}");
                assert_eq!(e.0.abs(), e.1.abs(), "{p:?}");
            }
            // The front faces away from the plot.
            let f = sim::trig::dir(i64::from(p.front_deg));
            assert!(i64::from(g.0) * f.0 + i64::from(g.1) * f.1 < 0, "{p:?}");
        }
        // (The plots of an estate are as deep as its halls need them.)
        let estate = |p: &sim::town::Plot| {
            p.block
                .is_some_and(|b| layout.blocks[b as usize].zone >= content::Zone::Trade)
        };
        for p in layout.plots.iter().filter(|p| !p.landmark && !estate(p)) {
            // Rows stand in the centre only.
            let style = if p.attached {
                &sg.centre.plots
            } else {
                &sg.plots
            };
            assert!(p.attached <= has_centre, "{p:?}");
            // Depths between the shallowest and the deepest style: plots
            // on the edge of the centre take the room of either.
            let lo = sg.centre.plots.depth_min_m.min(sg.plots.depth_min_m) * 10;
            // (Plots reach the middle of blocks up to two shallow plots and a lane deep.)
            let hi = sg
                .centre
                .plots
                .depth_max_m
                .max(sg.plots.depth_max_m)
                .max(2 * sg.plots.depth_min_m + 10)
                * 10;
            // (Town houses take no more land than they stand on.)
            let town = p.attached && p.yard == sim::town::Yard::Paved;
            assert!(p.depth_dm >= lo || p.corner || town, "{p:?}");
            // (Inside a block a plot reaches the middle, however deep.)
            assert!(p.depth_dm <= hi || p.block.is_some(), "{p:?}");
            assert!(p.front_dm >= style.front_m.0 * 10 && p.front_dm <= style.front_m.1 * 10);
        }
        // No two plots share ground: the middles of their houses and of
        // their outlines lie in no other plot nearby.
        let mid = |p: &sim::town::Plot| {
            let o = p.corners();
            (
                o.iter().map(|q| f64::from(q.0)).sum::<f64>() / 4.0,
                o.iter().map(|q| f64::from(q.1)).sum::<f64>() / 4.0,
            )
        };
        let mut cells: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        for (i, p) in layout.plots.iter().enumerate() {
            let m = mid(p);
            cells
                .entry(((m.0 / 600.0).floor() as i64, (m.1 / 600.0).floor() as i64))
                .or_default()
                .push(i);
        }
        for (i, p) in layout.plots.iter().enumerate() {
            let m = mid(p);
            let (cx, cy) = ((m.0 / 600.0).floor() as i64, (m.1 / 600.0).floor() as i64);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for &j in cells.get(&(cx + dx, cy + dy)).into_iter().flatten() {
                        assert!(
                            i == j || !within(&layout.plots[j].corners(), m, -8.0),
                            "plots {i} and {j} overlap"
                        );
                    }
                }
            }
        }
        // One net: every junction is reached from the first, over all
        // streets and over the built ones alone.
        for built_only in [false, true] {
            let used: Vec<_> = layout
                .segments
                .iter()
                .filter(|s| s.built || !built_only)
                .collect();
            let mut part: Vec<usize> = (0..layout.nodes.len()).collect();
            fn find(part: &mut [usize], mut i: usize) -> usize {
                while part[i] != i {
                    part[i] = part[part[i]];
                    i = part[i];
                }
                i
            }
            for s in &used {
                let (a, b) = (find(&mut part, s.a as usize), find(&mut part, s.b as usize));
                part[a.max(b)] = a.min(b);
            }
            let roots: std::collections::BTreeSet<usize> = used
                .iter()
                .flat_map(|s| [s.a as usize, s.b as usize])
                .map(|n| find(&mut part, n))
                .collect();
            assert_eq!(roots.len(), 1, "net in pieces (built only: {built_only})");
        }
        // Streets, blocks between them, and some reserve for growth.
        for class in [RoadClass::Main, RoadClass::Street] {
            assert!(
                layout.segments.iter().any(|s| s.class == class),
                "{class:?} missing"
            );
        }
        assert!(layout.blocks.iter().any(|b| b.kind == BlockKind::Housing));
        assert!(layout.plots.iter().any(|p| p.building.is_none()));
        // The town is dense: little built street for each house, and no
        // empty plots between the houses (Keith, 07.12.2026).
        let (per_house, holes) = density(layout);
        assert!(per_house <= 220, "{per_house} dm of built street per house");
        // (Towns of 5,000 draw between 7 and 36 per mille with the same
        // values, by the reserve streets at their edge.)
        assert!(
            holes <= 40,
            "{holes} per mille of the plots in town are empty"
        );
        // Some yards have a shed, some deep plots a rear house; each
        // stands on its plot, behind the house (Stadtmuster, 08.12.2026).
        // (A hall has its yard and no shed.)
        let houses = layout
            .plots
            .iter()
            .filter(|p| p.house.is_some() && p.hall_yard.is_none())
            .count();
        let (mut sheds, mut rear) = (0, 0);
        for p in &layout.plots {
            let Some(o) = p.outbuilding else { continue };
            let house = p.house.expect("an outbuilding stands behind a house");
            match o.kind {
                sim::town::OutbuildingKind::Shed => sheds += 1,
                sim::town::OutbuildingKind::RearHouse => rear += 1,
            }
            assert!(within(
                &p.corners(),
                (f64::from(o.x_dm), f64::from(o.y_dm)),
                0.0
            ));
            let apart = f64::from(o.x_dm - house.x_dm).hypot(f64::from(o.y_dm - house.y_dm));
            assert!(
                apart >= f64::from(house.depth_dm + o.depth_dm) / 2.0 + 15.0,
                "{p:?}"
            );
        }
        if houses >= 300 {
            let (sheds, rear) = (sheds * 1000 / houses, rear * 1000 / houses);
            println!("outbuildings: sheds {sheds} rear houses {rear} per mille of the houses");
            assert!(
                (100..=300).contains(&sheds),
                "{sheds} sheds per 1000 houses"
            );
            assert!(
                (30..=160).contains(&rear),
                "{rear} rear houses per 1000 houses"
            );
        }
        // In the centre houses face the street on both sides: few street
        // sides show backs of plots or no plot at all (Keith, 08.12.2026).
        if layout.centre_radius_dm > 0 {
            let widths = [RoadClass::Lane, RoadClass::Street, RoadClass::Main]
                .map(|c| CityStreets::width_dm(sg, c));
            let (front, back, none) = frontage(layout, widths, &mut Vec::new());
            println!("frontage {front} {back} {none}");
            assert!(front >= 760, "front {front}, back {back}, none {none}");
        }
    }
    // Not every house has a garden: garages and parking spaces as well.
    for yard in [Yard::Garden, Yard::Garage, Yard::Parking, Yard::Paved] {
        let n = st
            .streets
            .iter()
            .flat_map(|l| &l.plots)
            .filter(|p| p.yard == yard)
            .count();
        assert!(n > 0, "no plot with {yard:?}");
    }
    // Forms: rows and corners only on attached plots and filling their
    // width, landmarks only at the square.
    let types: Vec<&content::Building> = g.content().buildings.values().collect();
    let mut rows = 0;
    let mut landmarks = 0;
    let mut trades = 0;
    let mut corners = 0;
    let mut stands = 0;
    let mut flats = (0, 0);
    for b in &st.buildings {
        let layout = &st.streets[b.city.index()];
        let plot = &layout.plots[b.plot as usize];
        let t = types[b.type_index as usize];
        let want = match (plot.landmark, plot.attached, plot.corner) {
            (true, _, _) => BuildingForm::Landmark,
            (false, true, true) => BuildingForm::Corner,
            (false, true, false) => BuildingForm::Row,
            (false, false, _) => BuildingForm::Detached,
        };
        // Shops and workshops stand in rows too; homes there are row
        // and corner houses, or blocks of flats and large houses that
        // fill the width of their plot (closed streets, Keith 08.12.2026).
        let in_row = plot.attached && !plot.corner && t.form == BuildingForm::Detached;
        let flat = t.id.as_str().starts_with("home_apartment");
        let trade = in_row || (plot.attached && flat);
        trades += usize::from(in_row && t.kind != content::BuildingKind::Home);
        // (A corner too skewed for a corner house holds a row house.)
        let stand_in = plot.attached && plot.corner && t.form == BuildingForm::Row;
        // (A corner too sharp for any house is a small square with a
        // kiosk, Keith 08.12.2026.)
        let square = plot.corner && t.kind == content::BuildingKind::Shop;
        stands += usize::from(square);
        assert!(
            t.form == want || trade || stand_in || square,
            "{} on {plot:?}",
            t.id
        );
        if plot.attached && !square {
            assert_eq!(plot.house.unwrap().width_dm, plot.house_max_dm.0);
            assert!(t.footprint_m.0 * 10 <= plot.width_dm + 10);
        }
        if flat {
            flats.0 += 1;
            flats.1 += usize::from(!plot.attached);
        }
        corners += usize::from(t.form == BuildingForm::Corner);
        rows += usize::from(t.form == BuildingForm::Row);
        landmarks += usize::from(t.form == BuildingForm::Landmark);
    }
    assert!(
        rows > 0 && landmarks > 0 && trades > 0 && corners > 0,
        "rows {rows} landmarks {landmarks} shops in rows {trades} corner houses {corners}"
    );
    // Blocks of flats stand in rows; the edge of town is for
    // single-family houses (Keith 08.12.2026).
    // Building grid (docs/konzepte/bauraster.md): plot fronts and depths
    // in whole modules.
    let module = i64::from(
        g.content()
            .worldgen
            .values()
            .next()
            .unwrap()
            .build_grid
            .module_m,
    ) * 10;
    let all = st
        .streets
        .iter()
        .flat_map(|l| &l.plots)
        .filter(|p| !p.landmark);
    let (mut n, mut on_w, mut on_d) = (0, 0, 0);
    for p in all {
        n += 1;
        // (The front is measured as a chord: 3 dm off on bends count.)
        on_w += i64::from((i64::from(p.width_dm) + 3) % module <= 6);
        on_d += i64::from(i64::from(p.depth_dm) % module == 0);
    }
    let (on_w, on_d) = (on_w * 1000 / n, on_d * 1000 / n);
    println!("grid: fronts {on_w} depths {on_d} per mille in whole modules");
    // Plots on bends and plots that took a rest of the front are off;
    // stationing along the street axis is the next stage.
    assert!(
        on_w >= 600 && on_d >= 900,
        "fronts {on_w} depths {on_d} per mille on the building grid"
    );
    // No corner of a block stays an empty lawn (Keith, 08.12.2026): a
    // corner plot holds a house, or it is a paved square, most of them
    // with a kiosk.
    let (mut corner_plots, mut built) = (0, 0);
    for p in st
        .streets
        .iter()
        .flat_map(|l| &l.plots)
        .filter(|p| p.corner)
    {
        corner_plots += 1;
        built += usize::from(p.building.is_some());
        assert!(
            p.building.is_some() || p.yard == Yard::Paved,
            "an empty corner: {p:?}"
        );
    }
    println!("corner plots {corner_plots}, built {built}, kiosks on sharp corners {stands}");
    assert!(
        built * 100 >= corner_plots * 95,
        "{built} of {corner_plots} corner plots hold a building"
    );
    println!("flats {} of them free-standing {}", flats.0, flats.1);
    assert!(
        flats.0 > 0 && flats.1 * 10 <= flats.0,
        "{} of {} blocks of flats stand free",
        flats.1,
        flats.0
    );
    // Haus an Haus: most row houses have a neighbour on both sides.
    let inner = st
        .streets
        .iter()
        .flat_map(|l| &l.plots)
        .filter(|p| p.attached && p.building.is_some() && !p.open_left && !p.open_right)
        .count();
    assert!(inner * 2 > rows, "inner {inner} of {rows} row houses");
    // Exposed side walls: exactly where the row has no house next door.
    for layout in &st.streets {
        let built = |n: Option<u32>| n.is_some_and(|i| layout.plots[i as usize].building.is_some());
        for (i, p) in layout.plots.iter().enumerate() {
            if let Some(n) = p.left {
                assert_eq!(layout.plots[n as usize].right, Some(i as u32));
            }
            if let Some(n) = p.right {
                assert_eq!(layout.plots[n as usize].left, Some(i as u32));
            }
            let on = p.attached && p.building.is_some();
            assert_eq!(p.open_left, on && !built(p.left), "{p:?}");
            assert_eq!(p.open_right, on && !built(p.right), "{p:?}");
        }
    }
    assert!(st.streets.iter().any(|l| !l.parks.is_empty()));
    // Parks in the dense centre as well, not only at the edge of town.
    let core_parks = st
        .streets
        .iter()
        .flat_map(|l| &l.blocks)
        .filter(|b| b.kind == BlockKind::Park && b.central)
        .count();
    println!("{core_parks} parks in a dense centre");
    assert!(core_parks > 0, "no park in a dense centre");
    assert!(
        st.streets.iter().any(|l| l.square.is_some()),
        "no city with a centre"
    );
}

#[test]
fn street_layouts_are_deterministic_and_queryable() {
    let (a, b) = (game(3, 4, 12_000), game(3, 4, 12_000));
    assert_eq!(a.state().streets, b.state().streets);
    let c = game(4, 4, 12_000);
    assert_ne!(a.state().streets[0].segments, c.state().streets[0].segments);
    let streets = a
        .query("city.streets", &serde_json::json!({"city": 0}))
        .unwrap();
    assert_eq!(
        streets["segments"].as_array().unwrap().len(),
        a.state().streets[0].segments.len()
    );
    assert!(streets["width_dm"]["main"].as_u64().unwrap() > 0);
    let plots = a
        .query("city.plots", &serde_json::json!({"city": 0}))
        .unwrap();
    let list = plots["plots"].as_array().unwrap();
    assert_eq!(list.len(), a.state().streets[0].plots.len());
    assert_eq!(list[3]["id"], 3);
    assert_eq!(list[3]["outline"].as_array().unwrap().len(), 4);
    let blocks = a
        .query("city.blocks", &serde_json::json!({"city": 0}))
        .unwrap();
    let list = blocks["blocks"].as_array().unwrap();
    assert_eq!(list.len(), a.state().streets[0].blocks.len());
    assert!(list[0]["outline"].as_array().unwrap().len() >= 3);
    assert!(
        a.query("city.plots", &serde_json::json!({"city": 99}))
            .is_err()
    );
}

/// Keith, 09.12.2026: a park is more than a lawn. Every park of the grid
/// tells the view what it is and where its paths begin: an entrance on
/// every side with a street, on the edge of its land and on a grid line.
#[test]
fn parks_have_a_kind_and_entrances_on_their_streets() {
    let g = game(5, 4, 60_000);
    let module = content().worldgen["default"].build_grid.module_m as i64 * 10;
    let mut kinds = std::collections::BTreeSet::new();
    let mut parks = 0;
    for city in 0..g.state().streets.len() {
        let blocks = g
            .query("city.blocks", &serde_json::json!({"city": city}))
            .unwrap();
        let again = g
            .query("city.blocks", &serde_json::json!({"city": city}))
            .unwrap();
        assert_eq!(blocks, again);
        for (b, v) in g.state().streets[city]
            .blocks
            .iter()
            .zip(blocks["blocks"].as_array().unwrap())
        {
            let Some(cell) = b.cell.filter(|_| b.kind == BlockKind::Park) else {
                assert!(v.get("park").is_none(), "{v}");
                continue;
            };
            parks += 1;
            let park = &v["park"];
            let kind = park["kind"].as_str().expect("a kind").to_string();
            assert!(["meadow", "playground", "fountain"].contains(&kind.as_str()));
            kinds.insert(kind);
            let entrances = park["entrances"].as_array().unwrap();
            let r = cell.rect;
            let (x0, x1) = (i64::from(r.x_dm), i64::from(r.x_dm + r.w_dm));
            let (y0, y1) = (i64::from(r.y_dm), i64::from(r.y_dm + r.h_dm));
            for (k, side) in ["s", "e", "n", "w"].into_iter().enumerate() {
                let n = entrances.iter().filter(|e| e["side"] == side).count();
                assert_eq!(n > 0, cell.sides[k].is_some(), "side {side} of {v}");
                assert!(n <= 2);
            }
            for e in entrances {
                let (x, y) = (e["x_dm"].as_i64().unwrap(), e["y_dm"].as_i64().unwrap());
                let on_edge = match e["side"].as_str().unwrap() {
                    "s" => y == y0 && x > x0 && x < x1 && x % module == 0,
                    "n" => y == y1 && x > x0 && x < x1 && x % module == 0,
                    "w" => x == x0 && y > y0 && y < y1 && y % module == 0,
                    "e" => x == x1 && y > y0 && y < y1 && y % module == 0,
                    _ => x > x0 && x < x1 && y > y0 && y < y1,
                };
                assert!(on_edge, "{e} of {r:?}");
            }
        }
    }
    assert!(parks >= 4, "{parks} parks");
    assert!(kinds.len() >= 2, "parks differ: {kinds:?}");
}

/// How full the built blocks of a city are, per mille: (points inside
/// the blocks that lie on a plot, points just behind the street edge all
/// round the blocks that lie on a plot), and open row ends per 100 row
/// houses.
fn fullness(st: &CityStreets, misses: &mut Vec<(f64, f64)>) -> (i64, i64, i64) {
    let mut cells: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
    for (i, p) in st.plots.iter().enumerate() {
        let c = p.corners();
        let (x0, x1) = (
            c.iter().map(|q| q.0).min().unwrap(),
            c.iter().map(|q| q.0).max().unwrap(),
        );
        let (y0, y1) = (
            c.iter().map(|q| q.1).min().unwrap(),
            c.iter().map(|q| q.1).max().unwrap(),
        );
        for cx in x0.div_euclid(400)..=x1.div_euclid(400) {
            for cy in y0.div_euclid(400)..=y1.div_euclid(400) {
                cells.entry((cx, cy)).or_default().push(i);
            }
        }
    }
    let on_plot = |x: f64, y: f64| {
        cells
            .get(&((x as i32).div_euclid(400), (y as i32).div_euclid(400)))
            .is_some_and(|l| {
                l.iter()
                    .any(|&i| within(&st.plots[i].corners(), (x, y), 3.0))
            })
    };
    let mut built = vec![false; st.blocks.len()];
    for p in st.plots.iter().filter(|p| p.building.is_some()) {
        if let Some(b) = p.block {
            built[b as usize] = true;
        }
    }
    let (mut inner, mut inner_on, mut edge, mut edge_on) = (0i64, 0i64, 0i64, 0i64);
    // (Estates are cut in rectangles; the wedges between them stay green,
    // Keith 08.12.2026.)
    for (b, _) in st
        .blocks
        .iter()
        .zip(&built)
        .filter(|(b, built)| **built && b.zone < content::Zone::Trade)
    {
        let o: Vec<(f64, f64)> = b
            .outline
            .iter()
            .map(|q| (f64::from(q.0), f64::from(q.1)))
            .collect();
        let k = o.len();
        let dist_edge = |x: f64, y: f64| {
            (0..k)
                .map(|j| {
                    let (a, c) = (o[j], o[(j + 1) % k]);
                    let (dx, dy) = (c.0 - a.0, c.1 - a.1);
                    let t = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy).max(1.0))
                        .clamp(0.0, 1.0);
                    (x - a.0 - t * dx).hypot(y - a.1 - t * dy)
                })
                .fold(f64::MAX, f64::min)
        };
        let inside = |x: f64, y: f64| {
            let mut odd = false;
            for j in 0..k {
                let (a, c) = (o[j], o[(j + 1) % k]);
                if (a.1 > y) != (c.1 > y) && x < a.0 + (y - a.1) / (c.1 - a.1) * (c.0 - a.0) {
                    odd = !odd;
                }
            }
            odd
        };
        let (x0, x1) = (
            o.iter().map(|q| q.0).fold(f64::MAX, f64::min),
            o.iter().map(|q| q.0).fold(f64::MIN, f64::max),
        );
        let (y0, y1) = (
            o.iter().map(|q| q.1).fold(f64::MAX, f64::min),
            o.iter().map(|q| q.1).fold(f64::MIN, f64::max),
        );
        // A point every 4 m; the outline runs in the middle of the
        // streets, so the first 8 m belong to the street.
        let mut y = y0;
        while y < y1 {
            let mut x = x0;
            while x < x1 {
                if inside(x, y) {
                    let d = dist_edge(x, y);
                    if d >= 80.0 {
                        let on = i64::from(on_plot(x, y));
                        if on == 0 {
                            misses.push((x, y));
                        }
                        inner += 1;
                        inner_on += on;
                        if d < 120.0 {
                            edge += 1;
                            edge_on += on;
                        }
                    }
                }
                x += 40.0;
            }
            y += 40.0;
        }
    }
    let rows = st
        .plots
        .iter()
        .filter(|p| p.attached && p.building.is_some())
        .count() as i64;
    let open = st
        .plots
        .iter()
        .map(|p| i64::from(p.open_left) + i64::from(p.open_right))
        .sum::<i64>();
    (
        if inner == 0 {
            1000
        } else {
            inner_on * 1000 / inner
        },
        if edge == 0 {
            1000
        } else {
            edge_on * 1000 / edge
        },
        open * 100 / rows.max(1),
    )
}

/// Built street per building in dm, and the share of plots without a
/// building among those nearer the middle than the outer tenth of the
/// houses, per mille.
fn density(st: &CityStreets) -> (i64, i64) {
    let len: f64 = st
        .segments
        .iter()
        .filter(|s| s.built)
        .map(|s| {
            let (a, b) = (st.nodes[s.a as usize], st.nodes[s.b as usize]);
            f64::from(a.x_dm - b.x_dm).hypot(f64::from(a.y_dm - b.y_dm))
        })
        .sum();
    let houses = st.plots.iter().filter(|p| p.building.is_some()).count() as i64;
    let m = st.nodes[0];
    let d = |p: &sim::town::Plot| f64::from(p.x_dm - m.x_dm).hypot(f64::from(p.y_dm - m.y_dm));
    // Nine in ten houses stand nearer the middle than this.
    let mut built: Vec<f64> = st
        .plots
        .iter()
        .filter(|p| p.building.is_some())
        .map(d)
        .collect();
    built.sort_by(f64::total_cmp);
    let far = built.get(built.len() * 9 / 10).copied().unwrap_or(0.0);
    // (Land left over in a trade or industrial estate is a green strip
    // between the yards, drawn as such: no hole between houses.)
    let estate = |p: &sim::town::Plot| {
        p.block
            .is_some_and(|b| st.blocks[b as usize].zone >= content::Zone::Trade)
    };
    let inner: Vec<_> = st
        .plots
        .iter()
        .filter(|p| d(p) < far && !estate(p))
        .collect();
    let empty = inner.iter().filter(|p| p.building.is_none()).count() as i64;
    (
        len as i64 / houses.max(1),
        empty * 1000 / (inner.len() as i64).max(1),
    )
}

/// Keith, 08.12.2026: the ground floor of a house with flats above can
/// hold a kiosk, a shop or a small workshop. Every house has its storeys.
#[test]
fn shops_move_into_ground_floors_and_houses_have_storeys() {
    let g = game(5, 2, 30_000);
    let st = g.state();
    let types: Vec<&content::Building> = g.content().buildings.values().collect();
    let mut seen = vec![0u32; st.buildings.len()];
    let (mut tenants, mut uses) = (0, std::collections::BTreeSet::new());
    let sg = &g.worldgen().streets;
    // Storeys of row houses: in the middle, in between, beyond the centre.
    let mut heights = [(0u32, 0u32); 3];
    // Plots with a garden and all plots: in the middle, in between, outside.
    let mut gardens = [(0u32, 0u32); 3];
    for layout in &st.streets {
        for (pi, plot) in layout.plots.iter().enumerate() {
            let Some(b) = plot.building else {
                assert_eq!((plot.storeys, plot.ground_building), (0, None), "{plot:?}");
                continue;
            };
            seen[b as usize] += 1;
            let t = types[st.buildings[b as usize].type_index as usize];
            // Rows are higher towards the middle of the town.
            let m = layout.nodes[0];
            let far = f64::from(plot.x_dm - m.x_dm).hypot(f64::from(plot.y_dm - m.y_dm))
                / f64::from(layout.centre_radius_dm.max(1));
            let rings = &sg.centre.storey_rings;
            let top = rings.iter().map(|r| r.1).max().unwrap_or(0);
            let extra = if plot.attached { top } else { 0 };
            assert!(
                plot.storeys >= t.storeys.0 && plot.storeys <= t.storeys.1.max(2) + extra,
                "{} {plot:?}",
                t.id
            );
            // (An estate has yards to work in, no gardens.)
            let estate = plot
                .block
                .is_some_and(|b| layout.blocks[b as usize].zone >= content::Zone::Trade);
            if !plot.landmark && !estate {
                // (Outside: beyond the core of rows. The town on the grid
                // is compact, its houses with gardens begin there.)
                let ring = if far <= 0.4 {
                    0
                } else {
                    usize::from(!plot.central) + 1
                };
                gardens[ring].0 += u32::from(plot.yard == Yard::Garden);
                gardens[ring].1 += 1;
            }
            if plot.attached && !plot.landmark && plot.storeys >= 2 {
                let ring = if far <= 0.3 {
                    0
                } else if far >= 1.05 {
                    2
                } else {
                    1
                };
                heights[ring].0 += u32::from(plot.storeys);
                heights[ring].1 += 1;
            }
            let Some(gb) = plot.ground_building else {
                continue;
            };
            seen[gb as usize] += 1;
            tenants += 1;
            uses.insert(plot.ground_use);
            let tenant = &st.buildings[gb as usize];
            let tt = types[tenant.type_index as usize];
            // Flats above, the business below, both on this plot.
            assert_eq!(t.kind, content::BuildingKind::Home, "{} {plot:?}", t.id);
            assert!(
                plot.attached && !plot.corner && plot.storeys >= 2,
                "{plot:?}"
            );
            assert_ne!(plot.ground_use, content::GroundUse::Home);
            assert_ne!(tt.kind, content::BuildingKind::Home, "{}", tt.id);
            assert_eq!(tenant.plot as usize, pi);
            assert!(
                tt.footprint_m.0 * 10 <= plot.house.unwrap().width_dm,
                "{} {plot:?}",
                tt.id
            );
        }
    }
    // Every building stands on exactly one plot, alone or as a ground floor.
    assert!(seen.iter().all(|&n| n == 1));
    println!("ground floors with a business: {tenants}, uses {uses:?}");
    // The middle of the town is sealed, gardens lie outside (Keith, 08.12.2026).
    let green = gardens.map(|(g, n)| g * 1000 / n.max(1));
    println!(
        "plots with a garden per mille: middle {} between {} outside {}",
        green[0], green[1], green[2]
    );
    assert!(
        gardens[0].1 > 0
            && green[0] <= 50
            && (gardens[2].1 < 50 || (green[2] >= 4 * green[1].max(1) / 3 && green[2] >= 300)),
        "gardens per mille of the plots: middle {}, between {}, outside {}",
        green[0],
        green[1],
        green[2]
    );
    // Higher in the middle than at the edge of the centre (Keith, 08.12.2026).
    let mean = heights.map(|(sum, n)| sum * 10 / n.max(1));
    println!(
        "storeys of row houses x10: middle {} between {} beyond {}",
        mean[0], mean[1], mean[2]
    );
    assert!(
        heights[0].1 > 0 && mean[0] >= 40 && mean[0] > mean[1],
        "row houses in the middle have {} tenths of a storey, further out {}",
        mean[0],
        mean[1]
    );
    assert!(
        tenants >= 20 && uses.len() >= 2,
        "{tenants} ground floors, uses {uses:?}"
    );
}

/// Keith, 08.12.2026: zones as in European towns, no home between two
/// factories. Estates take no homes, industry stands in its estate only
/// and never borders housing, and most of the trade stands in the estate.
#[test]
fn zones_keep_homes_and_industry_apart() {
    use content::{BuildingKind, Zone};
    {
        let c = (*content()).clone();
        let mut s = GameSettings::new(5, SetupId::new("small_test").unwrap());
        s.cities = Some(3);
        s.citizens = Some(45_000);
        let g = Game::new(s, Arc::new(c)).expect("game starts").0;
        let st = g.state();
        let types: Vec<&content::Building> = g.content().buildings.values().collect();
        // Buildings on trade and on industrial land, zoned buildings of
        // towns with an estate in all and those of them in the estate.
        let (mut trade, mut industrial, mut zoned, mut home) = (0, 0, 0, 0);
        for layout in &st.streets {
            let zone_of = |p: &sim::town::Plot| {
                p.block
                    .map_or(Zone::Housing, |b| layout.blocks[b as usize].zone)
            };
            let estates = layout.blocks.iter().any(|b| b.zone >= Zone::Trade);
            // Blocks that share a side.
            let mut at: std::collections::HashMap<_, Vec<usize>> = Default::default();
            for (i, b) in layout.blocks.iter().enumerate() {
                for k in 0..b.outline.len() {
                    let (p, q) = (b.outline[k], b.outline[(k + 1) % b.outline.len()]);
                    at.entry((p.min(q), p.max(q))).or_default().push(i);
                }
            }
            for shared in at.values() {
                for &i in shared {
                    for &j in shared {
                        let (a, b) = (&layout.blocks[i], &layout.blocks[j]);
                        assert!(
                            !(a.zone == Zone::Industry
                                && b.zone == Zone::Housing
                                && b.kind == BlockKind::Housing),
                            "industry borders housing in city {:?}",
                            layout.city
                        );
                    }
                }
            }
            for plot in layout.plots.iter().filter(|p| p.building.is_some()) {
                let zone = zone_of(plot);
                let ids = [plot.building, plot.ground_building];
                for b in ids.into_iter().flatten() {
                    let t = types[st.buildings[b as usize].type_index as usize];
                    if zone >= Zone::Trade {
                        assert_ne!(t.kind, BuildingKind::Home, "{} in an estate", t.id);
                        assert!(!plot.attached, "a row in an estate");
                    }
                    trade += usize::from(zone == Zone::Trade);
                    industrial += usize::from(zone == Zone::Industry);
                    if t.zone == Some(Zone::Industry) {
                        assert!(zone >= Zone::Trade, "{} outside the estates", t.id);
                    }
                    // (A workshop in a row of the town, or under flats,
                    // is at home there: only what stands free counts.)
                    let free = !plot.attached && plot.ground_building != Some(b);
                    if estates && t.zone.is_some() && free {
                        zoned += 1;
                        home += usize::from(zone >= Zone::Trade);
                    }
                }
            }
        }
        // Halls: in an estate only, as large as the plot lets them be
        // but never below their least size, with a side to load on; a
        // supermarket keeps its car park before the door.
        let sg = &g.worldgen().streets;
        let mut halls = std::collections::BTreeSet::new();
        let mut stalls = (0u32, 0u32, 0u32);
        for (bi, b) in st.buildings.iter().enumerate() {
            let t = types[b.type_index as usize];
            let layout = &st.streets[b.city.index()];
            let plot = &layout.plots[b.plot as usize];
            // Businesses on their own plot: a yard with parking spaces
            // for staff and customers, never a garden around a hall or
            // a workshop, and no more spaces than the yard holds.
            let own = plot.building == Some(bi as u32) && !plot.attached;
            let works = t.hall.is_some() || t.ground == Some(content::GroundUse::Workshop);
            if own && works {
                assert!(
                    !matches!(plot.yard, Yard::Garden | Yard::Garage),
                    "{} {plot:?}",
                    t.id
                );
                stalls.0 += u32::from(plot.stalls);
                stalls.1 += u32::from(plot.stalls > 0);
                stalls.2 += 1;
            }
            if t.kind == content::BuildingKind::Home || plot.attached {
                assert_eq!(plot.stalls, 0, "{} {plot:?}", t.id);
            }
            if let Some(h) = plot.house {
                let yard = (plot.width_dm * plot.depth_dm)
                    .saturating_sub(h.width_dm * h.depth_dm)
                    .max(plot.width_dm * plot.front_dm);
                assert!(
                    u32::from(plot.stalls) * sg.stall_m2 * 100 <= yard,
                    "{} {plot:?}",
                    t.id
                );
            }
            if t.hall == Some(content::HallTrade::Market) {
                assert!(plot.stalls >= 20, "a supermarket has a car park: {plot:?}");
            }
            let Some(trade) = t.hall else {
                assert!(plot.hall_yard.is_none(), "{} {plot:?}", t.id);
                continue;
            };
            halls.insert(trade);
            let zone = plot.block.map(|k| layout.blocks[k as usize].zone);
            assert!(zone >= Some(Zone::Trade), "{} outside the estates", t.id);
            let h = plot.house.expect("a hall stands");
            let (fw, fd) = t.footprint_m;
            let least = sg.hall_min_permille;
            assert!(
                h.width_dm <= fw * 10 && h.width_dm * 100 >= fw * least,
                "{} {h:?}",
                t.id
            );
            assert!(
                h.depth_dm <= fd * 10 && h.depth_dm * 100 >= fd * least,
                "{} {h:?}",
                t.id
            );
            assert!(plot.front_dm >= t.forecourt_m * 10, "{} {plot:?}", t.id);
            let market = trade == content::HallTrade::Market;
            let yard = if market {
                content::HallYard::Front
            } else {
                content::HallYard::Back
            };
            assert_eq!(plot.hall_yard, Some(yard));
        }
        assert_eq!(
            halls.len(),
            4,
            "workshop, warehouse, factory and supermarket: {halls:?}"
        );
        println!("halls built {halls:?}");
        println!(
            "halls and workshops on their own plot {}, with parking {}, spaces {}",
            stalls.2, stalls.1, stalls.0
        );
        assert!(
            stalls.1 * 10 >= stalls.2 * 9,
            "nearly every hall and workshop has parking spaces"
        );
        println!(
            "buildings on trade land {trade}, on industrial land \
             {industrial}; {home} of {zoned} zoned buildings stand in their estate"
        );
        assert!(trade > 0 && industrial > 0);
        assert!(home * 3 >= zoned * 2, "{home} of {zoned} in the estate");
    }
}

/// Keith, 07.12.2026: no empty land in closed blocks, no gaps along the
/// streets. The land of a built block belongs to its plots.
#[test]
fn built_blocks_are_full_of_plots() {
    let g = game(5, 4, 60_000);
    for (i, st) in g.state().streets.iter().enumerate() {
        let (inner, edge, open) = fullness(st, &mut Vec::new());
        assert!(
            inner >= 860,
            "city {i}: middle of the blocks {inner} per mille"
        );
        assert!(edge >= 690, "city {i}: along the streets {edge} per mille");
        assert!(
            open <= 80,
            "city {i}: {open} open row ends per 100 row houses"
        );
    }
}

/// Along the built streets of the centre: per mille of the street sides
/// with a house facing them, with a plot that turns its back or side to
/// them, and with no plot at all. Parks and the market do not count.
/// `marks` gets the places without a front (true: a back, false: nothing).
fn frontage(
    st: &CityStreets,
    widths: [u32; 3],
    marks: &mut Vec<(f64, f64, bool)>,
) -> (i64, i64, i64) {
    let mut cells: std::collections::HashMap<(i32, i32), Vec<usize>> = Default::default();
    for (i, p) in st.plots.iter().enumerate() {
        let c = p.corners();
        let (x0, x1) = (
            c.iter().map(|q| q.0).min().unwrap(),
            c.iter().map(|q| q.0).max().unwrap(),
        );
        let (y0, y1) = (
            c.iter().map(|q| q.1).min().unwrap(),
            c.iter().map(|q| q.1).max().unwrap(),
        );
        for cx in x0.div_euclid(400)..=x1.div_euclid(400) {
            for cy in y0.div_euclid(400)..=y1.div_euclid(400) {
                cells.entry((cx, cy)).or_default().push(i);
            }
        }
    }
    let open: Vec<Vec<(f64, f64)>> = st
        .blocks
        .iter()
        .filter(|b| b.kind != BlockKind::Housing)
        .map(|b| {
            b.outline
                .iter()
                .map(|q| (f64::from(q.0), f64::from(q.1)))
                .collect()
        })
        .collect();
    let inside = |o: &[(f64, f64)], x: f64, y: f64| {
        let mut odd = false;
        for i in 0..o.len() {
            let (a, b) = (o[i], o[(i + 1) % o.len()]);
            if (a.1 > y) != (b.1 > y) && x < a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0) {
                odd = !odd;
            }
        }
        odd
    };
    let m = st.nodes[0];
    let core = f64::from(st.centre_radius_dm) * 0.8;
    let (mut front, mut back, mut none) = (0i64, 0i64, 0i64);
    let roads: Vec<(f64, f64, f64, f64, f64)> = st
        .segments
        .iter()
        .map(|s| {
            let (a, b) = (st.nodes[s.a as usize], st.nodes[s.b as usize]);
            (
                f64::from(a.x_dm),
                f64::from(a.y_dm),
                f64::from(b.x_dm),
                f64::from(b.y_dm),
                f64::from(widths[s.class.index()]) / 2.0,
            )
        })
        .collect();
    let mut runs = [0i64; 3];
    for s in st.segments.iter().filter(|s| s.built) {
        let (a, b) = (st.nodes[s.a as usize], st.nodes[s.b as usize]);
        let (ax, ay) = (f64::from(a.x_dm), f64::from(a.y_dm));
        let (dx, dy) = (f64::from(b.x_dm) - ax, f64::from(b.y_dm) - ay);
        let len = dx.hypot(dy);
        let off = f64::from(widths[s.class.index()]) / 2.0 + 30.0;
        for side in [-1.0, 1.0] {
            let mut run = 0;
            let mut t = 20.0;
            while t < len - 20.0 {
                t += 40.0;
                {
                    let t = t - 40.0;
                    let (x, y) = (
                        ax + dx / len * t - dy / len * off * side,
                        ay + dy / len * t + dx / len * off * side,
                    );
                    if (x - f64::from(m.x_dm)).hypot(y - f64::from(m.y_dm)) > core
                        || open.iter().any(|o| inside(o, x, y))
                        || roads.iter().any(|&(px, py, qx, qy, half)| {
                            let (ex, ey) = (qx - px, qy - py);
                            let u = (((x - px) * ex + (y - py) * ey)
                                / (ex * ex + ey * ey).max(1.0))
                            .clamp(0.0, 1.0);
                            (x - px - u * ex).hypot(y - py - u * ey) < half + 10.0
                        })
                    {
                        run = 0;
                        continue;
                    }
                    let plot = cells
                        .get(&((x as i32).div_euclid(400), (y as i32).div_euclid(400)))
                        .and_then(|l| {
                            l.iter()
                                .find(|&&i| within(&st.plots[i].corners(), (x, y), 3.0))
                        });
                    match plot {
                        Some(&i) => {
                            let c = st.plots[i].corners();
                            let (fx, fy) = (f64::from(c[0].0), f64::from(c[0].1));
                            let (ex, ey) = (f64::from(c[1].0) - fx, f64::from(c[1].1) - fy);
                            let d = (ex * (y - fy) - ey * (x - fx)).abs() / ex.hypot(ey).max(1.0);
                            if d < 60.0 || st.plots[i].corner {
                                front += 1;
                            } else {
                                back += 1;
                                marks.push((x, y, true));
                            }
                        }
                        None => {
                            none += 1;
                            run += 1;
                            runs[match run {
                                1 => 0,
                                2..=3 => 1,
                                _ => 2,
                            }] += 1;
                            marks.push((x, y, false));
                            continue;
                        }
                    }
                    run = 0;
                }
            }
        }
    }
    if std::env::var_os("PP_RUNS").is_some() {
        println!(
            "none runs: first {} 2nd-3rd {} later {}",
            runs[0], runs[1], runs[2]
        );
    }
    let all = (front + back + none).max(1);
    (front * 1000 / all, back * 1000 / all, none * 1000 / all)
}

#[test]
#[ignore = "prints how full the blocks of some cities are"]
fn dump_fullness() {
    let g = game(5, 4, 60_000);
    let sg = &g.worldgen().streets;
    let widths =
        [RoadClass::Lane, RoadClass::Street, RoadClass::Main].map(|c| CityStreets::width_dm(sg, c));
    for (i, st) in g.state().streets.iter().enumerate() {
        let built = st.plots.iter().filter(|p| p.building.is_some()).count();
        let on_built = st
            .plots
            .iter()
            .filter(|p| st.segments[p.segment as usize].built)
            .count();
        println!(
            "city {i}: {:?} {:?} front/back/none {:?} plots {} with house {built} on built streets {on_built}",
            fullness(st, &mut Vec::new()),
            density(st),
            frontage(st, widths, &mut Vec::new()),
            st.plots.len()
        );
    }
}

/// Junctions of the built net: how many, how many with four arms or more,
/// how many with two arms closer than 50 degrees, and the dead ends.
fn junctions(st: &CityStreets) -> (usize, usize, usize, usize) {
    let n = st.nodes.len();
    let mut out: Vec<Vec<f64>> = vec![Vec::new(); n];
    for s in st.segments.iter().filter(|s| s.built) {
        let (a, b) = (st.nodes[s.a as usize], st.nodes[s.b as usize]);
        let ang = f64::from(b.y_dm - a.y_dm)
            .atan2(f64::from(b.x_dm - a.x_dm))
            .to_degrees();
        out[s.a as usize].push(ang);
        out[s.b as usize].push(ang + 180.0);
    }
    let (mut dead, mut junctions, mut acute, mut four) = (0, 0, 0, 0);
    for o in &mut out {
        match o.len() {
            0 | 2 => continue,
            1 => {
                dead += 1;
                continue;
            }
            _ => {}
        }
        junctions += 1;
        four += usize::from(o.len() >= 4);
        for a in o.iter_mut() {
            *a = a.rem_euclid(360.0);
        }
        o.sort_by(f64::total_cmp);
        let k = o.len();
        let least = (0..k)
            .map(|j| (o[(j + 1) % k] - o[j]).rem_euclid(360.0))
            .fold(f64::MAX, f64::min);
        acute += usize::from(least < 50.0);
    }
    (junctions, four, acute, dead)
}

/// Real towns meet in T-junctions close to a right angle
/// (docs/berichte/stadtmuster-osm.md, rules 2 and 3).
#[test]
fn streets_meet_in_junctions_close_to_square() {
    let g = game(5, 4, 60_000);
    for st in &g.state().streets {
        let (junctions, four, acute, _) = junctions(st);
        assert!(
            four * 100 <= junctions * 18,
            "{four} of {junctions} junctions have four arms"
        );
        assert!(
            acute * 100 <= junctions * 10,
            "{acute} of {junctions} junctions are acute"
        );
    }
}

#[test]
#[ignore = "prints figures about the street net of some cities"]
fn dump_net() {
    let g = game(5, 4, 60_000);
    for (i, st) in g.state().streets.iter().enumerate() {
        let (junctions, four, acute, dead) = junctions(st);
        let mut depths: Vec<(i64, bool)> = st
            .blocks
            .iter()
            .filter(|b| b.kind == BlockKind::Housing)
            .map(|b| {
                let k = b.outline.len();
                let (mut a2, mut per) = (0f64, 0f64);
                for j in 0..k {
                    let (p, q) = (b.outline[j], b.outline[(j + 1) % k]);
                    a2 += f64::from(p.0) * f64::from(q.1) - f64::from(q.0) * f64::from(p.1);
                    per += f64::from(q.0 - p.0).hypot(f64::from(q.1 - p.1));
                }
                ((a2.abs() / per) as i64 / 10, b.central)
            })
            .collect();
        depths.sort();
        let pick = |c: bool, q: usize| {
            let v: Vec<i64> = depths.iter().filter(|d| d.1 == c).map(|d| d.0).collect();
            if v.is_empty() {
                0
            } else {
                v[(v.len() - 1) * q / 100]
            }
        };
        println!(
            "city {i}: junctions {junctions} (four-way {four}, acute {acute}), dead ends {dead}, block depth m core {}/{}/{} outside {}/{}/{}",
            pick(true, 10),
            pick(true, 50),
            pick(true, 90),
            pick(false, 10),
            pick(false, 50),
            pick(false, 90),
        );
    }
}

/// Trade and industrial estates have larger blocks and a thinner net than
/// the rest of the town (docs/berichte/stadtmuster-gewerbe.md): the net
/// lays them out around the seat of the estate before the zones are set.
#[test]
fn estates_have_larger_blocks() {
    use content::Zone;
    let mut c = (*content()).clone();
    let w = c
        .buildings
        .values_mut()
        .find(|b| b.id.as_str() == "work_workshop");
    w.expect("workshops exist").zone = Some(Zone::Industry);
    let mut s = GameSettings::new(6, SetupId::new("small_test").unwrap());
    s.cities = Some(3);
    s.citizens = Some(45_000);
    let g = Game::new(s, Arc::new(c)).expect("game starts").0;
    let (mut estate, mut core) = ((0u64, 0u64), (0u64, 0u64));
    for layout in &g.state().streets {
        for b in layout
            .blocks
            .iter()
            .filter(|b| b.kind == BlockKind::Housing)
        {
            let sum = if b.zone >= Zone::Trade {
                &mut estate
            } else if b.central {
                &mut core
            } else {
                continue;
            };
            *sum = (sum.0 + u64::from(b.area_m2), sum.1 + 1);
        }
    }
    assert!(estate.1 >= 6 && core.1 >= 30, "{estate:?} {core:?}");
    let (estate, core) = (estate.0 / estate.1, core.0 / core.1);
    println!("mean block: estate {estate} m2, core {core} m2");
    assert!(estate >= 15_000, "estate blocks of {estate} m2");
    assert!(estate * 2 >= core * 3, "estate {estate} m2, core {core} m2");
}

/// Oddities of the street net (Keith, 08.12.2026: no streets like these):
/// junctions too close to one another, streets that meet at a sharp
/// angle, stubs, and streets that bend right at a junction.
#[derive(Debug, Default, Clone, Copy)]
struct Odd {
    junctions: usize,
    close: usize,
    sharp: usize,
    stubs: usize,
    bent: usize,
}

fn oddities(st: &CityStreets, apart_dm: f64, marks: &mut Vec<(i32, i32)>) -> Odd {
    let n = st.nodes.len();
    let mut next: Vec<Vec<u32>> = vec![Vec::new(); n];
    for s in st.segments.iter().filter(|s| s.built) {
        next[s.a as usize].push(s.b);
        next[s.b as usize].push(s.a);
    }
    let at = |i: u32| {
        let q = st.nodes[i as usize];
        (f64::from(q.x_dm), f64::from(q.y_dm))
    };
    let mut odd = Odd::default();
    let mut mark = |i: u32| {
        let q = st.nodes[i as usize];
        marks.push((q.x_dm, q.y_dm));
    };
    for j in 0..n as u32 {
        if next[j as usize].len() < 3 {
            continue;
        }
        odd.junctions += 1;
        let mut headings: Vec<(f64, bool)> = Vec::new();
        for &first in &next[j as usize] {
            // Along the street to the next junction or its end.
            let (mut prev, mut cur, mut len) = (j, first, 0.0);
            let (o, mut far) = (at(j), at(first));
            let mut turned = false;
            let start = (far.1 - o.1).atan2(far.0 - o.0);
            loop {
                let (a, b) = (at(prev), at(cur));
                let before = len;
                len += (b.0 - a.0).hypot(b.1 - a.1);
                if before < 120.0 {
                    far = b;
                }
                // A bend within 12 m of the junction.
                if before < 120.0 && before > 0.0 {
                    let h = (b.1 - a.1).atan2(b.0 - a.0);
                    let d = (h - start).rem_euclid(std::f64::consts::TAU);
                    if d.min(std::f64::consts::TAU - d).to_degrees() > 25.0 {
                        turned = true;
                    }
                }
                let out = &next[cur as usize];
                if out.len() != 2 {
                    break;
                }
                let step = if out[0] == prev { out[1] } else { out[0] };
                (prev, cur) = (cur, step);
                if cur == j {
                    break;
                }
            }
            let main = st.segments.iter().any(|s| {
                s.class == RoadClass::Main && ((s.a, s.b) == (j, first) || (s.a, s.b) == (first, j))
            });
            headings.push(((far.1 - o.1).atan2(far.0 - o.0).to_degrees(), main));
            let ends = next[cur as usize].len();
            // The market square keeps its corners, however short a side.
            let at_market = st.square.is_some_and(|sq| {
                [j, cur].iter().any(|&k| {
                    let q = st.nodes[k as usize];
                    f64::from(q.x_dm - sq.x_dm).hypot(f64::from(q.y_dm - sq.y_dm))
                        < f64::from(sq.radius_dm) * 2.0
                })
            });
            if ends >= 3 && cur > j && len < apart_dm && !at_market {
                odd.close += 1;
                mark(j);
            }
            if ends == 1 && len < 300.0 {
                odd.stubs += 1;
                mark(cur);
            }
            if turned {
                odd.bent += 1;
                mark(j);
            }
        }
        headings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let k = headings.len();
        // Two main roads may fork, and a street meets a diagonal street
        // at 45 degrees; every other pair is odd.
        let slanted = |h: f64| (h.rem_euclid(90.0) - 45.0).abs() < 1.0;
        if (0..k).any(|i| {
            let (a, b) = (headings[i], headings[(i + 1) % k]);
            let gap = (b.0 - a.0).rem_euclid(360.0);
            let planned = gap > 44.0 && (slanted(a.0) != slanted(b.0));
            gap < 55.0 && !(a.1 && b.1) && !planned
        }) {
            odd.sharp += 1;
            mark(j);
        }
    }
    odd
}

#[test]
fn streets_have_no_odd_junctions() {
    let g = game(5, 4, 60_000);
    for (i, st) in g.state().streets.iter().enumerate() {
        let apart = f64::from(g.worldgen().streets.junction_apart_m) * 10.0;
        let odd = oddities(st, apart, &mut Vec::new());
        println!("city {i}: {odd:?}");
        assert!(odd.junctions >= 40, "city {i}: {odd:?}");
        assert_eq!(odd.close, 0, "city {i}: junctions too close: {odd:?}");
        assert_eq!(odd.stubs, 0, "city {i}: stubs: {odd:?}");
        assert_eq!(odd.bent, 0, "city {i}: bends at a junction: {odd:?}");
        assert!(odd.sharp * 100 <= odd.junctions, "city {i}: sharp: {odd:?}");
    }
}

/// Depth of a block in metres: twice the distance from its deepest point
/// to the nearest street axis.
fn block_depth_m(b: &sim::town::Block) -> i64 {
    let o: Vec<(f64, f64)> = b
        .outline
        .iter()
        .map(|q| (f64::from(q.0), f64::from(q.1)))
        .collect();
    let n = o.len();
    let (x0, x1) = o
        .iter()
        .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.0), a.1.max(q.0)));
    let (y0, y1) = o
        .iter()
        .fold((f64::MAX, f64::MIN), |a, q| (a.0.min(q.1), a.1.max(q.1)));
    let mut best = 0.0f64;
    for i in 1..24 {
        for j in 1..24 {
            let p = (
                x0 + (x1 - x0) * f64::from(i) / 24.0,
                y0 + (y1 - y0) * f64::from(j) / 24.0,
            );
            let (mut inside, mut d) = (false, f64::MAX);
            for k in 0..n {
                let (a, c) = (o[k], o[(k + 1) % n]);
                if (a.1 > p.1) != (c.1 > p.1) && p.0 < (c.0 - a.0) * (p.1 - a.1) / (c.1 - a.1) + a.0
                {
                    inside = !inside;
                }
                let (vx, vy) = (c.0 - a.0, c.1 - a.1);
                let t = (((p.0 - a.0) * vx + (p.1 - a.1) * vy) / (vx * vx + vy * vy).max(1.0))
                    .clamp(0.0, 1.0);
                d = d.min((a.0 + t * vx - p.0).hypot(a.1 + t * vy - p.1));
            }
            if inside {
                best = best.max(d);
            }
        }
    }
    (best * 2.0 / 10.0) as i64
}

/// Keith, 08.12.2026: the centre is dense, so its blocks are narrow and
/// its plots short. Deep blocks of the core are split by lanes.
#[test]
fn core_blocks_are_shallow() {
    let g = game(5, 4, 60_000);
    let mut depths: Vec<i64> = g
        .state()
        .streets
        .iter()
        .flat_map(|st| st.blocks.iter())
        .filter(|b| b.kind == BlockKind::Housing && b.central && b.zone < content::Zone::Trade)
        .map(block_depth_m)
        .collect();
    depths.sort_unstable();
    let at = |p: usize| depths[depths.len() * p / 100];
    println!(
        "core blocks {}: depth p50 {} p90 {} p98 {} max {} m",
        depths.len(),
        at(50),
        at(90),
        at(98),
        depths[depths.len() - 1]
    );
    assert!(depths.len() >= 100, "{} core blocks", depths.len());
    // Without the lanes: p90 132 m, p98 223 m. The few deep ones left are
    // crooked blocks no straight lane fits through; which they are
    // changes with every change to the net.
    assert!(
        at(90) <= 95,
        "one core block in ten is deeper than {} m",
        at(90)
    );
    assert!(at(98) <= 170, "deepest core blocks {} m", at(98));
}

/// Streets say what they are for (Keith, 08.12.2026: a shopping street as
/// in Frankfurt; lorries in the estate): larger towns have one pedestrian
/// street from the market square, and the streets of the trade and
/// industrial estate are marked as its access streets.
#[test]
fn streets_are_marked_by_use() {
    let len_m = |st: &CityStreets, s: &sim::town::RoadSegment| {
        let (a, b) = (st.nodes[s.a as usize], st.nodes[s.b as usize]);
        (f64::from(a.x_dm - b.x_dm).hypot(f64::from(a.y_dm - b.y_dm)) / 10.0) as u32
    };
    let mut zones = 0;
    for citizens in [60_000, 8_000] {
        let g = game(5, 3, citizens);
        let ped = &g.worldgen().streets.pedestrian;
        for (st, city) in g.state().streets.iter().zip(&g.state().cities) {
            let citizens = city.population;
            let zone = citizens >= ped.min_citizens && st.square.is_some();
            let of = |u: RoadUse| st.segments.iter().filter(move |s| s.usage == u);
            let walk: u32 = of(RoadUse::Pedestrian).map(|s| len_m(st, s)).sum();
            let estate: u32 = of(RoadUse::Estate).map(|s| len_m(st, s)).sum();
            println!("{citizens} citizens: pedestrian {walk} m, estate {estate} m");
            // Widths stay as the grid laid them: a main road is never an
            // estate street.
            assert!(of(RoadUse::Estate).all(|s| s.class != RoadClass::Main));
            if !zone {
                assert_eq!(walk, 0, "a small town has no pedestrian zone");
                continue;
            }
            assert!(
                walk >= ped.length_m.0 * 2 / 3 && walk <= ped.length_m.1 + 150,
                "pedestrian zone of {walk} m"
            );
            // One street in one piece: all but two ends meet another piece.
            let mut ends = std::collections::BTreeMap::new();
            for s in of(RoadUse::Pedestrian) {
                *ends.entry(s.a).or_insert(0) += 1;
                *ends.entry(s.b).or_insert(0) += 1;
            }
            assert_eq!(ends.values().filter(|&&n| n == 1).count(), 2);
            assert!(ends.values().all(|&n| n <= 2));
            zones += 1;
            let trade = st.blocks.iter().any(|b| b.zone >= content::Zone::Trade);
            assert!(!trade || estate >= 300, "estate streets of {estate} m");
        }
    }
    assert!(zones >= 2, "{zones} towns with a pedestrian zone");
}

/// A block that is open to the country let its plots grow without end
/// until the geometry overflowed (seed 6, 08.12.2026).
#[test]
fn plots_stay_inside_their_block() {
    let g = game(6, 4, 60_000);
    // No spikes (Keith, 08.12.2026: plots on the inside of a bend ran
    // together to a point): hardly a plot in a block is at its back
    // narrower than half its front, or has one side twice the other.
    let (mut plots, mut spikes) = (0, 0);
    for st in &g.state().streets {
        for p in &st.plots {
            assert!(p.depth_dm < 5_000, "plot {} dm deep", p.depth_dm);
        }
        let d = |a: (i16, i16), b: (i16, i16)| f64::from(a.0 - b.0).hypot(f64::from(a.1 - b.1));
        for p in st
            .plots
            .iter()
            .filter(|p| p.block.is_some() && !p.landmark && !p.corner)
        {
            let o = p.outline;
            let (s0, s1) = (d(o[0], o[3]), d(o[1], o[2]));
            plots += 1;
            spikes += usize::from(
                d(o[2], o[3]) * 1000.0 < d(o[0], o[1]) * 450.0
                    || s0.max(s1) > 2.0 * s0.min(s1) + 30.0,
            );
        }
    }
    println!("spikes: {spikes} of {plots} plots in blocks");
    assert!(
        spikes * 100 <= plots,
        "{spikes} of {plots} plots are spikes"
    );
}

/// A hall stands on a rectangle square to its street, never on a wedge
/// left over between bent plot lines (Keith, 08.12.2026). The plots cut
/// for halls are rectangles; a hall that takes another plot of the estate
/// may still stand askew, until plots are whole cell rectangles of the
/// building grid (docs/konzepte/bauraster-umstellung.md). The share only
/// shrinks.
#[test]
fn hall_plots_are_rectangles_square_to_the_street() {
    let g = game(5, 3, 45_000);
    let (mut halls, mut skew) = (0, Vec::new());
    for st in &g.state().streets {
        for p in st.plots.iter().filter(|p| p.hall_yard.is_some()) {
            halls += 1;
            let c: Vec<(f64, f64)> = p
                .outline
                .iter()
                .map(|&(x, y)| (f64::from(x), f64::from(y)))
                .collect();
            let worst = (0..4)
                .map(|i| {
                    let (a, b, d) = (c[(i + 3) % 4], c[i], c[(i + 1) % 4]);
                    let (u, v) = ((a.0 - b.0, a.1 - b.1), (d.0 - b.0, d.1 - b.1));
                    let cos = (u.0 * v.0 + u.1 * v.1) / (u.0.hypot(u.1) * v.0.hypot(v.1)).max(1e-9);
                    (90.0 - cos.clamp(-1.0, 1.0).acos().to_degrees()).abs()
                })
                .fold(0.0, f64::max);
            // (Cell rectangles of the building grid: exactly square.)
            if worst > 0.01 {
                skew.push((p.segment, worst.round()));
            }
        }
    }
    println!("{} of {halls} hall plots askew", skew.len());
    assert!(halls >= 10, "{halls} halls");
    assert!(
        skew.is_empty(),
        "{} of {halls} hall plots are not square: {skew:?}",
        skew.len()
    );
}

/// A house may face a footpath, but its plot belongs to a street cars
/// drive on, near enough to walk from the car, and has no drive.
#[test]
fn plots_at_footpaths_belong_to_a_street_nearby() {
    let g = game(5, 4, 60_000);
    let mut seen = 0;
    for st in &g.state().streets {
        for p in &st.plots {
            let s = st.segments[p.segment as usize];
            assert!(
                s.usage != RoadUse::Footpath,
                "plot at {:?}",
                (p.x_dm, p.y_dm)
            );
            if !p.on_path {
                continue;
            }
            seen += 1;
            assert_eq!(
                p.access,
                Access::None,
                "no car reaches {:?}",
                (p.x_dm, p.y_dm)
            );
            let (a, b) = (st.nodes[s.a as usize], st.nodes[s.b as usize]);
            let (ax, ay) = (f64::from(a.x_dm), f64::from(a.y_dm));
            let (dx, dy) = (f64::from(b.x_dm) - ax, f64::from(b.y_dm) - ay);
            let (px, py) = (f64::from(p.x_dm) - ax, f64::from(p.y_dm) - ay);
            let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            let far = (px - t * dx).hypot(py - t * dy) / 10.0;
            assert!(
                far <= 60.0,
                "{far:.0} m from its street: {:?}",
                (p.x_dm, p.y_dm)
            );
        }
    }
    assert!(seen > 10, "{seen} plots at footpaths");
}

/// Along a diagonal street the houses face it (Keith, 09.12.2026): their
/// plots are turned by 45 degrees, belong to a stretch of the diagonal
/// street right before their front, and the houses stand on them.
#[test]
fn plots_along_a_diagonal_street_face_it() {
    let g = game(5, 4, 60_000);
    let mut turned = 0;
    for st in &g.state().streets {
        // (At a corner cut off without a street the plots face a square.)
        for p in st.plots.iter().filter(|p| p.front_deg % 90 != 0 && !p.on_path) {
            turned += 1;
            let s = &st.segments[p.segment as usize];
            let (a, b) = (st.nodes[s.a as usize], st.nodes[s.b as usize]);
            let d = (i64::from(b.x_dm - a.x_dm), i64::from(b.y_dm - a.y_dm));
            assert!(s.usage != RoadUse::Footpath, "{p:?}");
            // The street runs along the front.
            let o = p.corners();
            let e = (i64::from(o[1].0 - o[0].0), i64::from(o[1].1 - o[0].1));
            assert_eq!(d.0 * e.1 - d.1 * e.0, 0, "{p:?} {a:?} {b:?}");
            // It passes before the front, no farther than across its
            // pavement and verge.
            let mid = (
                f64::from(o[0].0 + o[1].0) / 2.0 - f64::from(a.x_dm),
                f64::from(o[0].1 + o[1].1) / 2.0 - f64::from(a.y_dm),
            );
            let len = (d.0 as f64).hypot(d.1 as f64);
            let off = (mid.0 * d.1 as f64 - mid.1 * d.0 as f64).abs() / len;
            let at = (mid.0 * d.0 as f64 + mid.1 * d.1 as f64) / len;
            assert!(off <= 300.0, "{p:?} is {off} dm from its street");
            assert!(
                at >= -300.0 && at <= len + 300.0,
                "{p:?} lies past its street"
            );
            if p.house.is_some() {
                for c in house_corners(p) {
                    assert!(within(&o, c, 12.0), "{p:?} {c:?}");
                }
            }
        }
    }
    println!("{turned} plots turned to a diagonal street");
    assert!(turned >= 8, "{turned} plots along diagonal streets");
}

/// Five to seven storeys stand in the middle only from 15,000 citizens;
/// a smaller town has rows of four storeys at most (Keith, 10.12.2026).
#[test]
fn only_large_towns_build_high_in_the_middle() {
    let g = game(5, 4, 60_000);
    let (small_below, small_max) = g.worldgen().streets.centre.small_town_storeys;
    assert!(small_below > 0 && small_max > 0);
    let (mut large, mut small) = (0, 0);
    for (city, st) in g.state().cities.iter().zip(&g.state().streets) {
        let rows = st.plots.iter().filter(|p| p.building.is_some() && p.attached && !p.landmark);
        let highest = rows.map(|p| p.storeys).max().unwrap_or(0);
        if city.population < small_below {
            small += 1;
            assert!(highest <= small_max, "town of {} citizens has {highest} storeys", city.population);
        } else {
            large += 1;
            assert!((5..=7).contains(&highest), "town of {} citizens has {highest} storeys", city.population);
        }
    }
    assert!(large > 0 && small > 0, "{large} large and {small} small towns");
}

/// Every town large enough for one has exactly one sorting centre of the
/// state post, in its trade or industrial estate (Keith, 10.12.2026).
#[test]
fn every_town_has_one_sorting_centre_of_the_state_post() {
    let g = game(5, 4, 60_000);
    let id = g.worldgen().sorting_centre.clone().expect("worldgen names the sorting centre");
    let st = g.state();
    for (ci, streets) in st.streets.iter().enumerate() {
        let here: Vec<_> = streets
            .plots
            .iter()
            .filter(|p| p.building.is_some_and(|b| g.content().buildings.keys().nth(usize::from(st.buildings[b as usize].type_index)) == Some(&id)))
            .collect();
        let wanted = usize::from(st.cities[ci].population >= g.content().buildings[&id].min_population);
        assert_eq!(here.len(), wanted, "town {ci} has {} sorting centres", here.len());
        if wanted == 0 {
            continue;
        }
        let block = here[0].block.expect("stands in a block");
        assert!(streets.blocks[block as usize].zone >= content::Zone::Trade, "town {ci}: sorting centre outside the estate");
    }
}

/// Every town with a railway line has exactly one station, close to
/// the line (Keith, 10.12.2026).
#[test]
fn a_town_with_a_railway_line_has_one_station_at_the_line() {
    let g = game(5, 4, 60_000);
    let id = g.worldgen().station.clone().expect("worldgen names the station");
    let st = g.state();
    let mut seen = 0;
    for (ci, streets) in st.streets.iter().enumerate() {
        let here: Vec<_> = streets
            .plots
            .iter()
            .filter(|p| p.building.is_some_and(|b| g.content().buildings.keys().nth(usize::from(st.buildings[b as usize].type_index)) == Some(&id)))
            .collect();
        assert_eq!(here.len(), usize::from(!streets.rails.is_empty()), "town {ci} has {} stations", here.len());
        let Some(p) = here.first() else { continue };
        seen += 1;
        let far = streets
            .rails
            .iter()
            .flat_map(|r| r.pts.windows(2))
            .map(|w| {
                let (ax, ay) = (f64::from(w[0].0), f64::from(w[0].1));
                let (dx, dy) = (f64::from(w[1].0) - ax, f64::from(w[1].1) - ay);
                let (px, py) = (f64::from(p.x_dm) - ax, f64::from(p.y_dm) - ay);
                let t = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                (px - t * dx).hypot(py - t * dy) / 10.0
            })
            .fold(f64::MAX, f64::min);
        assert!(far <= 150.0, "town {ci}: the station stands {far:.0} m from the line");
    }
    assert!(seen > 0, "no town with a railway line");
}
