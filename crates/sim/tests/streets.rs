//! Streets and plots of generated cities.

use content::{BuildingForm, ContentSet};
use protocol::*;
use sim::Game;
use sim::streets::{CityStreets, RoadClass};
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
    let xs = st.nodes.iter().map(|n| n.x_dm);
    let ys = st.nodes.iter().map(|n| n.y_dm);
    let (x0, x1) = (xs.clone().min().unwrap() - 300, xs.max().unwrap() + 300);
    let (y0, y1) = (ys.clone().min().unwrap() - 300, ys.max().unwrap() + 300);
    let mut out = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='{x0} {} {} {}' width='1600' height='{}'>\n<rect x='{x0}' y='{}' width='{}' height='{}' fill='#e8e4d8'/>\n<g transform='scale(1,-1)'>\n",
        -y1,
        x1 - x0,
        y1 - y0,
        1600 * (y1 - y0) / (x1 - x0),
        -y1,
        x1 - x0,
        y1 - y0
    );
    for k in &st.parks {
        out += &format!(
            "<circle cx='{}' cy='{}' r='{}' fill='#9cc47a'/>\n",
            k.x_dm, k.y_dm, k.radius_dm
        );
    }
    if let Some(s) = st.square {
        out += &format!(
            "<circle cx='{}' cy='{}' r='{}' fill='#d8c9a8'/>\n",
            s.x_dm, s.y_dm, s.radius_dm
        );
    }
    for p in &st.plots {
        let poly = |w: f64, d: f64, cx: f64, cy: f64| {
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
        let fill = if p.building.is_some() {
            if p.central { "#efe6cf" } else { "#cfe0b4" }
        } else {
            "#ddd8c6"
        };
        out += &format!(
            "<polygon points='{}' fill='{fill}' stroke='#a09a88' stroke-width='2'/>\n",
            poly(
                f64::from(p.width_dm),
                f64::from(p.depth_dm),
                f64::from(p.x_dm),
                f64::from(p.y_dm)
            )
        );
        if let Some(h) = p.house {
            out += &format!(
                "<polygon points='{}' fill='{}'/>\n",
                poly(
                    f64::from(h.width_dm),
                    f64::from(h.depth_dm),
                    f64::from(h.x_dm),
                    f64::from(h.y_dm)
                ),
                match (p.landmark, p.corner, p.open_left || p.open_right, p.central) {
                    (true, ..) => "#5b4a8a",
                    (_, true, ..) => "#6e2a1e",
                    (_, _, true, _) => "#2f6fb0",
                    (.., true) => "#a0523c",
                    _ => "#c07a55",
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
    out += "</g></svg>\n";
    out
}

#[test]
#[ignore = "writes SVG plans of cities to PP_SVG_DIR for a look by eye"]
fn dump_city_plans() {
    let dir = std::env::var("PP_SVG_DIR").expect("set PP_SVG_DIR");
    let g = game(5, 12, 60_000);
    let sg = &g.worldgen().streets;
    let widths =
        [RoadClass::Lane, RoadClass::Street, RoadClass::Main].map(|c| CityStreets::width_dm(sg, c));
    for (i, st) in g.state().streets.iter().enumerate().take(6) {
        std::fs::write(format!("{dir}/city{i}.svg"), svg(st, widths)).unwrap();
        println!(
            "city {i}: pop {} nodes {} segments {} plots {} houses {}",
            g.state().cities[i].population,
            st.nodes.len(),
            st.segments.len(),
            st.plots.len(),
            st.plots.iter().filter(|p| p.building.is_some()).count()
        );
    }
}

#[test]
fn cities_get_streets_plots_and_houses() {
    let g = game(7, 4, 20_000);
    let st = g.state();
    let sg = &g.worldgen().streets;
    assert_eq!(st.streets.len(), st.cities.len());
    for (b_index, b) in st.buildings.iter().enumerate() {
        let layout = &st.streets[b.city.index()];
        let plot = &layout.plots[b.plot as usize];
        assert_eq!(plot.building, Some(b_index as u32));
        let house = plot.house.expect("a building has a house");
        // The house stands inside its plot.
        let (dx, dy) = (
            i64::from(house.x_dm - plot.x_dm),
            i64::from(house.y_dm - plot.y_dm),
        );
        let reach = i64::from(plot.width_dm.max(plot.depth_dm));
        assert!(dx * dx + dy * dy <= reach * reach, "{plot:?} {house:?}");
        assert!(house.width_dm <= plot.house_max_dm.0 && house.depth_dm <= plot.house_max_dm.1);
        // Its road exists already.
        assert!(layout.segments[plot.segment as usize].built, "{plot:?}");
        assert_eq!(b.pos.face, layout.face);
    }
    for (layout, city) in st.streets.iter().zip(&st.cities) {
        assert_eq!(layout.city, city.id);
        let has_centre = city.population >= sg.centre.min_population;
        assert_eq!(layout.square.is_some(), has_centre, "{}", city.population);
        for p in layout.plots.iter().filter(|p| !p.landmark) {
            let style = if p.central {
                &sg.centre.plots
            } else {
                &sg.plots
            };
            assert!(p.central <= has_centre);
            assert_eq!(p.attached, style.attached);
            if !p.corner {
                assert!(style.widths_m.iter().any(|w| w * 10 >= p.width_dm), "{p:?}");
            }
            assert!(p.front_dm >= style.front_m.0 * 10 && p.front_dm <= style.front_m.1 * 10);
        }
        // Main roads, side streets and lanes; some reserve for growth.
        for class in [RoadClass::Main, RoadClass::Street, RoadClass::Lane] {
            assert!(
                layout.segments.iter().any(|s| s.class == class),
                "{class:?} missing"
            );
        }
        assert!(layout.plots.iter().any(|p| p.building.is_none()));
    }
    // Forms: rows and corners only on attached plots and filling their
    // width, landmarks only at the square.
    let types: Vec<&content::Building> = g.content().buildings.values().collect();
    let mut rows = 0;
    let mut landmarks = 0;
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
        assert_eq!(t.form, want, "{} on {plot:?}", t.id);
        if plot.attached {
            assert_eq!(plot.house.unwrap().width_dm, plot.width_dm);
            assert!(t.footprint_m.0 * 10 <= plot.width_dm);
        }
        rows += usize::from(t.form == BuildingForm::Row);
        landmarks += usize::from(t.form == BuildingForm::Landmark);
    }
    assert!(
        rows > 0 && landmarks > 0,
        "rows {rows} landmarks {landmarks}"
    );
    // Haus an Haus: most row houses have a neighbour on both sides.
    let inner = st
        .streets
        .iter()
        .flat_map(|l| &l.plots)
        .filter(|p| p.attached && p.building.is_some() && !p.open_left && !p.open_right)
        .count();
    assert!(inner * 3 > rows, "inner {inner} of {rows} row houses");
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
    assert!(
        st.streets.iter().any(|l| l.square.is_some()),
        "no city with a centre"
    );
}

#[test]
fn street_layouts_are_deterministic_and_queryable() {
    let (a, b) = (game(3, 6, 12_000), game(3, 6, 12_000));
    assert_eq!(a.state().streets, b.state().streets);
    let c = game(4, 6, 12_000);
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
    assert!(
        a.query("city.plots", &serde_json::json!({"city": 99}))
            .is_err()
    );
}
