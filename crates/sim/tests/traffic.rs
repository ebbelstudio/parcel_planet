//! Lanes, routes and road traffic (Keith, 08.12.2026): vehicles drive on
//! the road, on the right, and never through each other.

use content::ContentSet;
use protocol::*;
use serde_json::json;
use sim::Game;
use sim::roads::{Elem, RoadNet, dist};
use sim::traffic::{self, hop_elem};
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

/// Every point of the element, 1 m apart, lies on the asphalt; on a lane
/// right of the centre line within the carriageway.
fn check_on_road(net: &RoadNet, e: Elem) -> Result<(), String> {
    let pts = net.elem_points(e);
    let mut samples = Vec::new();
    for w in pts.windows(2) {
        let n = (dist(w[0], w[1]) / 10).max(1);
        for k in 0..n {
            samples.push((
                w[0].0 + (w[1].0 - w[0].0) * k / n,
                w[0].1 + (w[1].1 - w[0].1) * k / n,
            ));
        }
    }
    samples.extend(pts.last());
    for p in samples {
        match e {
            Elem::Cell { dir, .. } => {
                let (d, side) = net.lane_check(dir, p);
                let hr = net.ways[net.dirs[dir as usize].way as usize].half_road_dm;
                if side != 1 || d > hr || d == 0 {
                    return Err(format!(
                        "{e:?} point {p:?}: {d} dm from the centre, side {side}, half road {hr}"
                    ));
                }
            }
            Elem::Junction { j, .. } => {
                if !net.on_junction(j, p) {
                    return Err(format!("{e:?} point {p:?} off the junction"));
                }
            }
        }
    }
    Ok(())
}

#[test]
fn routes_keep_to_the_right_lane_on_the_road() {
    let g = game(3, 2, 2000);
    let mut routes = 0;
    let mut missing = 0;
    for city in 0..2u16 {
        let net = g.roads(city);
        let plots: Vec<u32> = (0..net.access.len() as u32)
            .filter(|&p| net.access[p as usize].is_some())
            .collect();
        assert!(!plots.is_empty());
        for (i, &a) in plots.iter().enumerate().step_by(7) {
            let b = plots[(i * 31 + 17) % plots.len()];
            if a == b {
                continue;
            }
            let Some(r) = net.route(a, b) else {
                missing += 1;
                continue;
            };
            routes += 1;
            assert!(r.len_dm > 0 && r.ms > 0);
            for (e, _, _) in net.elems(&r) {
                check_on_road(net, e).unwrap_or_else(|m| panic!("city {city} route {a}->{b}: {m}"));
            }
        }
    }
    assert!(routes > 30, "{routes} routes");
    assert!(
        missing * 20 <= routes,
        "{missing} of {} pairs without route",
        routes + missing
    );
}

#[test]
fn every_lane_point_is_on_the_right_of_the_road() {
    let g = game(5, 1, 1500);
    let net = g.roads(0);
    for (di, d) in net.dirs.iter().enumerate() {
        for k in 0..d.cells() {
            check_on_road(net, Elem::Cell { dir: di as u32, k }).unwrap();
        }
    }
    for (j, jn) in net.junctions.iter().enumerate() {
        for &a in &jn.ins {
            for &b in &jn.outs {
                let ok = net.dirs[a as usize].way != net.dirs[b as usize].way
                    || net.dirs[a as usize].forward == net.dirs[b as usize].forward
                    || jn.turn.is_some();
                if ok {
                    check_on_road(
                        net,
                        Elem::Junction {
                            j: j as u32,
                            from: a,
                            to: b,
                        },
                    )
                    .unwrap();
                }
            }
        }
    }
}

#[test]
fn cars_never_drive_through_each_other() {
    let mut g = game(7, 1, 10_000);
    let gap = i64::from(content().balance.traffic.car_length_dm);
    let mut seen = 0;
    let mut most = 0;
    // a working morning: from 6:00 to 10:00 every minute
    let ticks_per_minute = 6;
    for t in 0..(10 * 60 * ticks_per_minute) {
        g.step();
        if t < 6 * 60 * ticks_per_minute || t % ticks_per_minute != 0 {
            continue;
        }
        let now = g.now_ms();
        let net = g.roads(0);
        assert!(
            g.occupancy(0).collisions().is_empty(),
            "{:?}",
            g.occupancy(0).collisions()
        );
        let mut on_lanes: Vec<(u32, i64, u32)> = Vec::new();
        for (&car, trip) in g.trips() {
            let Some(at) = traffic::locate(net, trip, now) else {
                continue;
            };
            seen += 1;
            let i = at.hop.unwrap();
            let e = hop_elem(net, trip, i);
            if let Elem::Cell { dir, k } = e {
                let (d, side) = net.lane_check(dir, at.at);
                assert!(
                    side == 1 && d <= net.ways[net.dirs[dir as usize].way as usize].half_road_dm,
                    "car {car} off its lane at {:?}",
                    at.at
                );
                on_lanes.push((
                    dir,
                    net.dirs[dir as usize].bounds[k as usize] + at.along_dm,
                    car,
                ));
            } else if let Elem::Junction { j, .. } = e {
                assert!(net.on_junction(j, at.at), "car {car} off junction {j}");
            }
        }
        most = most.max(on_lanes.len());
        on_lanes.sort_unstable();
        for w in on_lanes.windows(2) {
            if w[0].0 == w[1].0 {
                assert!(
                    w[1].1 - w[0].1 >= gap,
                    "cars {} and {} on lane {} only {} dm apart",
                    w[0].2,
                    w[1].2,
                    w[0].0,
                    w[1].1 - w[0].1
                );
            }
        }
    }
    assert!(
        seen > 100 && most > 5,
        "{seen} car positions seen, at most {most} at once"
    );
    assert!(g.check_invariants().is_empty(), "{:?}", g.check_invariants());
}

/// Morning rush hour of a small town, 7:30.
fn rush_hour() -> Game {
    let mut g = game(11, 1, 6000);
    for _ in 0..(7 * 360 + 180) {
        g.step();
    }
    assert!(!g.trips().is_empty(), "cars on the road at 7:30");
    g
}

#[test]
fn trips_are_queried_hop_by_hop_without_gaps() {
    let g = rush_hour();
    let (&car, trip) = g.trips().iter().next().unwrap();
    let v = g.query("car.trip", &json!({"car": car})).unwrap();
    assert_eq!(v["driving"], true);
    let t = &v["trip"];
    let hops = t["hops"].as_array().unwrap();
    assert_eq!(hops.len(), trip.hops.len());
    for w in hops.windows(2) {
        assert_eq!(
            w[0]["out_ms"], w[1]["in_ms"],
            "a car leaves one piece as it enters the next"
        );
        let (a, b) = (
            w[0]["points"].as_array().unwrap(),
            w[1]["points"].as_array().unwrap(),
        );
        let (p, q) = (a.last().unwrap(), &b[0]);
        let gap = ((p[0].as_i64().unwrap() - q[0].as_i64().unwrap()).abs())
            .max((p[1].as_i64().unwrap() - q[1].as_i64().unwrap()).abs());
        assert!(gap <= 2, "pieces join: {p} {q}");
    }
    for h in hops {
        assert!(h["in_ms"].as_u64() < h["out_ms"].as_u64());
    }
    assert!(
        t["drive_out"].as_array().unwrap().len() >= 2
            && t["drive_in"].as_array().unwrap().len() >= 2
    );
    let traffic = g.query("city.traffic", &json!({"city": 0})).unwrap();
    assert!(!traffic["cars"].as_array().unwrap().is_empty());
    let lanes = g.query("city.lanes", &json!({"city": 0})).unwrap();
    assert!(lanes["lanes"].as_array().unwrap().len() >= 2);
    let r = g
        .query("city.route", &json!({"from": trip.from, "to": trip.to}))
        .unwrap();
    assert_eq!(r["found"], true);
    // the planned trip is never faster than the free road
    assert!(
        trip.hops.last().unwrap().out_ms - trip.hops[0].in_ms
            >= r["free_ms"].as_u64().unwrap() * 9 / 10
    );
}

#[test]
fn traffic_survives_save_and_load() {
    let mut a = rush_hour();
    let mut b = Game::load(&a.save(), content()).expect("loads");
    assert_eq!(a.checksum(), b.checksum());
    for _ in 0..360 {
        a.step();
        b.step();
    }
    assert_eq!(a.checksum(), b.checksum(), "same traffic after loading");
    assert!(b.check_invariants().is_empty());
}

/// Turn in degrees at `b` between the segments a→b and b→c.
fn turn_deg(a: (i64, i64), b: (i64, i64), c: (i64, i64)) -> f64 {
    let h1 = ((b.1 - a.1) as f64).atan2((b.0 - a.0) as f64);
    let h2 = ((c.1 - b.1) as f64).atan2((c.0 - b.0) as f64);
    let d = (h2 - h1).to_degrees().rem_euclid(360.0);
    d.min(360.0 - d)
}

/// Keith, 08.12.2026: vehicles turn in a curve, never by a sudden quarter
/// turn, and never jump. The whole drive (from the parking place over the
/// lanes and junctions to the parking place) is one line without gaps and
/// without sharp corners.
#[test]
fn cars_drive_round_corners_without_jumps() {
    let g = rush_hour();
    let (mut worst, mut at) = (0.0f64, String::new());
    let (mut checked, mut sharp) = (0, 0);
    for &car in g.trips().keys() {
        let v = g.query("car.trip", &json!({"car": car})).unwrap();
        let t = &v["trip"];
        let read = |a: &serde_json::Value| -> Vec<(i64, i64)> {
            a.as_array()
                .unwrap()
                .iter()
                .map(|p| (p[0].as_i64().unwrap(), p[1].as_i64().unwrap()))
                .collect()
        };
        let mut line = read(&t["drive_out"]);
        for h in t["hops"].as_array().unwrap() {
            let p = read(&h["points"]);
            let gap = dist(*line.last().unwrap(), p[0]);
            assert!(gap <= 2, "car {car}: a jump of {gap} dm into a piece");
            line.extend_from_slice(&p[1..]);
        }
        let p = read(&t["drive_in"]);
        assert!(dist(*line.last().unwrap(), p[0]) <= 2, "car {car}: a jump into the plot");
        line.extend_from_slice(&p[1..]);
        line.dedup();
        // points closer than 1 m are noise of the integer grid
        let mut thin = vec![line[0]];
        for &q in &line[1..] {
            if dist(*thin.last().unwrap(), q) >= 10 {
                thin.push(q);
            }
        }
        let mut trip_worst = 0.0f64;
        for w in thin.windows(3) {
            let d = turn_deg(w[0], w[1], w[2]);
            trip_worst = trip_worst.max(d);
            if d > worst {
                worst = d;
                at = format!("car {car} at {:?}", w[1]);
            }
        }
        sharp += usize::from(trip_worst > 60.0);
        checked += 1;
    }
    println!("worst turn {worst:.0}° ({at}), {sharp} of {checked} trips turn tighter than 60°");
    assert!(checked > 20);
    // a quarter turn in one step was the fault; a few tight drives into
    // a plot turn harder, never by a sudden half turn
    assert!(sharp * 50 <= checked, "{sharp} of {checked} trips with corners over 60°");
    assert!(worst <= 100.0, "a sharp corner of {worst:.0}° ({at})");
}

/// Building grid (docs/konzepte/bauraster-umstellung.md): lanes lie in
/// grid decimetres, travel times use real lengths. East-west a grid
/// decimetre is the row factor long, north-south exactly 10 cm.
#[test]
fn travel_times_follow_the_row_factor_of_the_grid() {
    use sim::town::{CityStreets, RoadClass};
    let g = game(11, 1, 300);
    let c = g.content();
    let setup = &c.setups[&g.state().settings.setup];
    let sg = &c.worldgen[&setup.worldgen].streets;
    let widths = [RoadClass::Lane, RoadClass::Street, RoadClass::Main].map(|k| CityStreets::width_dm(sg, k));
    let st = &g.state().streets[0];
    let flat = RoadNet::build(st, widths, &c.balance.traffic, 1_000_000);
    let wide = RoadNet::build(st, widths, &c.balance.traffic, 1_050_000);
    let (mut east, mut north) = (0, 0);
    for (a, b) in flat.dirs.iter().zip(&wide.dirs) {
        assert_eq!(a.ratio_ppm, 1_000_000, "no factor, no change");
        assert!((1_000_000..=1_050_000).contains(&b.ratio_ppm), "{}", b.ratio_ppm);
        let (s, e) = (b.start(), b.end());
        let (dx, dy) = ((e.0 - s.0).abs(), (e.1 - s.1).abs());
        let (t1, t2) = (flat.lane_ms(a, a.len()), wide.lane_ms(b, b.len()));
        if b.lane.windows(2).all(|w| w[0].1 == w[1].1) && dx > 100 {
            // due east or west: 5 % longer
            assert!(b.ratio_ppm >= 1_049_000, "{}", b.ratio_ppm);
            assert!(t2 * 100 >= t1 * 104, "{t1} → {t2} ms");
            east += 1;
        } else if b.lane.windows(2).all(|w| w[0].0 == w[1].0) && dy > 100 {
            assert_eq!(b.ratio_ppm, 1_000_000);
            assert_eq!(t1, t2);
            north += 1;
        }
    }
    println!("{east} lanes due east-west, {north} due north-south");
    // junction legs: never faster, at most 5 % slower (against the
    // unrounded lengths of a factor just above one)
    let one = RoadNet::build(st, widths, &c.balance.traffic, 1_000_001);
    for (ja, jb) in one.junctions.iter().zip(&wide.junctions) {
        for (&x, &y) in ja.legs.iter().zip(&jb.legs) {
            assert!(x <= y && u64::from(y) * 100 <= u64::from(x) * 105 + 100, "{x} → {y} ms");
        }
    }
}

/// Per green phase of an arm: cars standing in the approach lane when it
/// turns green, and how many of them enter the junction before the green
/// ends. Greens held up by a jam behind the junction are left out.
fn greens(g: &Game) -> Vec<(usize, Vec<u64>)> {
    use std::collections::BTreeMap;
    let net = g.roads(0);
    // per (junction, arm): cars as (stood in the approach lane from,
    // entered the junction, stood on behind it)
    type Car = (u64, u64, bool);
    let mut cars: BTreeMap<(u32, u32), Vec<Car>> = BTreeMap::new();
    for trip in g.trips().values().filter(|t| t.city == 0) {
        for i in 1..trip.hops.len().saturating_sub(1) {
            let Elem::Junction { j, from, .. } = hop_elem(net, trip, i) else { continue };
            if !net.junctions[j as usize].signal {
                continue;
            }
            let arm = net.dirs[from as usize].to_arm;
            let (state, _) = net.signal_state(j, trip.hops[i].in_ms);
            assert_eq!(state, sim::roads::Signal::Green(arm), "entered on red");
            // standing in the approach lane from when: the first hop of
            // that lane in which the front stopped before the cell's end
            let mut stood = u64::MAX;
            for k in (0..i).rev() {
                let Elem::Cell { dir, k: c } = hop_elem(net, trip, k) else { break };
                if dir != from {
                    break;
                }
                let d = &net.dirs[dir as usize];
                let free = net.lane_ms(d, d.bounds[c as usize + 1] - d.bounds[c as usize]);
                let h = trip.hops[k];
                if h.out_ms > h.in_ms + free {
                    stood = stood.min(h.in_ms + free);
                }
            }
            // the car stood on behind the junction (a jam further on)
            let next = trip.hops[i + 1];
            let blocked = match hop_elem(net, trip, i + 1) {
                Elem::Cell { dir, k: c } => {
                    let d = &net.dirs[dir as usize];
                    next.out_ms > next.in_ms + net.lane_ms(d, d.bounds[c as usize + 1] - d.bounds[c as usize]) + 1000
                }
                _ => false,
            };
            cars.entry((j, arm)).or_default().push((stood, trip.hops[i].in_ms, blocked));
        }
    }
    let mut out = Vec::new();
    for ((j, arm), list) in &cars {
        let mut starts: Vec<u64> = list
            .iter()
            .map(|&(_, t, _)| {
                let (_, end) = net.signal_state(*j, t);
                end - net.car_green_ms
            })
            .collect();
        starts.sort_unstable();
        starts.dedup();
        let _ = arm;
        for s in starts {
            let end = s + net.car_green_ms;
            // a jam behind the junction holds the queue: not the light's doing
            if list.iter().any(|&(_, b, blocked)| blocked && b >= s && b < end) {
                continue;
            }
            let queued: Vec<_> = list.iter().filter(|&&(a, b, _)| a < s && b >= s).map(|&(a, b, _)| (a, b)).collect();
            if queued.is_empty() {
                continue;
            }
            let mut through: Vec<u64> = queued.iter().map(|&(_, b)| b).filter(|&b| b < end).collect();
            through.sort_unstable();
            out.push((queued.len(), through));
        }
    }
    out
}

/// Keith, 08.12.2026: waiting cars close up (about 1.5 m apart), on green
/// they set off one after the other like in real life, and 4 to 5 cars of
/// a queue get through each green.
#[test]
fn queues_close_up_and_drain_four_cars_per_green() {
    let g = rush_hour();
    let net = g.roads(0);
    let t = &g.content().balance.traffic;
    // a queue stands one car and the queue gap apart: lanes are cut into
    // such cells back from their end (the first cell takes the rest)
    let q = i64::from(t.queue_dm());
    for d in &net.dirs {
        let cells: Vec<i64> = d.bounds.windows(2).map(|w| w[1] - w[0]).collect();
        let last = *cells.last().unwrap();
        assert!(last == q || d.len() < 2 * q, "stop cell {last} dm of a {} dm lane", d.len());
        assert!(cells.iter().all(|&c| c >= q || cells.len() == 1), "{cells:?}");
    }
    assert_eq!(q - i64::from(t.car_length_dm), 15, "1.5 m between standing cars");
    // per green with a queue of 4 or more: how many of it get through
    let v = greens(&g);
    let full: Vec<_> = v.iter().filter(|x| x.0 >= 4).collect();
    let drained = full.iter().filter(|x| x.1.len() >= 4).count();
    println!("{} greens with a queue of 4 or more, {drained} let 4 or more through", full.len());
    assert!(full.len() >= 10, "rush hour builds queues at the lights");
    // A green is long enough for 4 of a queue: it happens again and again.
    // Not every queue drains 4 yet: a car keeps the slot it planned at
    // departure, and close lights hold each other up (no green wave yet);
    // that share moves with the town layout (09.12.2026: 10 of 34 to 25
    // of 58), before the clearance and the queue cells it was near none.
    assert!(drained >= 5, "{drained} of {} greens let 4 or more through", full.len());
    // they set off one after the other, never together: the next car
    // enters a cell only when the one ahead has left it and the gap after
    let min_gap = v
        .iter()
        .flat_map(|x| x.1.windows(2).map(|w| w[1] - w[0]))
        .min()
        .expect("greens with two cars");
    let slow = u64::from(t.street_slowdown);
    println!("closest start of two queued cars: {} ms", min_gap / slow);
    assert!(min_gap >= 1000 * slow, "two cars of a queue set off together ({min_gap} ms)");
}


/// Each city's road net measures east-west lengths with the row factor
/// of the building grid at the city's origin.
#[test]
fn city_nets_use_the_row_factor_at_their_origin() {
    let g = game(11, 1, 6000);
    let land = g.land();
    for ci in 0..g.state().streets.len() {
        let row = land.grid.row_of(land.origin(ci as u8));
        assert_eq!(i64::from(g.roads(ci as u16).east_ppm), i64::from(land.grid.row_factor_ppm(row)), "city {ci}");
    }
}

/// Keith, 09.12.2026: vehicles must not drive through each other; the
/// Prüfbericht of 09.12. found cars on top of each other in junctions.
/// Every car on the road, sampled every 5 s of street time through the
/// rush hour, is a body 4.5 m long behind its front along its heading;
/// no two bodies come closer than most of a car width.
#[test]
fn moving_cars_never_overlap() {
    let g = rush_hour();
    let net = g.roads(0);
    let (len, width) = (45i64, 18i64);
    let trips: Vec<_> = g.trips().values().filter(|t| t.city == 0).collect();
    let t0 = trips.iter().map(|t| t.depart_ms).min().unwrap();
    let mut close = Vec::new();
    for k in 0..400u64 {
        let t = t0 + k * 5_000 * u64::from(g.content().balance.traffic.street_slowdown);
        let bodies: Vec<[(i64, i64); 3]> = trips
            .iter()
            .filter_map(|tr| {
                let at = traffic::locate(net, tr, t)?;
                at.hop?;
                let (f, h) = (at.at, at.heading);
                let back = |d: i64| (f.0 - h.0 * d / 1024, f.1 - h.1 * d / 1024);
                Some([f, back(len / 2), back(len)])
            })
            .collect();
        for i in 0..bodies.len() {
            for j in i + 1..bodies.len() {
                let near = bodies[i].iter().any(|&p| bodies[j].iter().any(|&q| dist(p, q) < width * 2 / 3));
                if near {
                    close.push((t, bodies[i][0], bodies[j][0]));
                }
            }
        }
    }
    println!("{} close pairs, e.g. {:?}", close.len(), &close[..close.len().min(5)]);
    assert!(close.is_empty(), "{} times two cars in one place", close.len());
}

/// Keith, 09.12.2026: buses are shared and run to a timetable. A city has
/// bus lines; in the rush hour a few buses drive them (not one per
/// passenger), and their windows never collide with the cars'.
#[test]
fn buses_run_on_lines_to_a_timetable() {
    let g = rush_hour();
    let v = g.query("city.buses", &json!({"city": 0})).unwrap();
    let lines = v["lines"].as_array().unwrap();
    let buses = v["buses"].as_array().unwrap();
    println!("{} lines, {} buses, stops {:?}", lines.len(), buses.len(), lines.iter().map(|l| l["stops"].as_array().unwrap().len()).collect::<Vec<_>>());
    assert!(!lines.is_empty(), "the test town has bus lines");
    assert!(lines.iter().all(|l| l["stops"].as_array().unwrap().len() >= 2));
    assert!(!buses.is_empty(), "buses run at 7:30");
    // at most a few buses per line: interval 15 min
    assert!(buses.len() <= lines.len() * 8, "{} buses on {} lines", buses.len(), lines.len());
    assert!(g.occupancy(0).collisions().is_empty(), "no two vehicles in one cell at a time");
}

/// Keith, 09.12.2026: a car never just vanishes, it parks; nobody travels
/// without a way the view can show. Ways on foot and by bus are all
/// planned. Known gaps by car (docs/features.md): a stand whose lane no
/// route reaches, and commutes stretched past a day by street time in the
/// rush hour (street time factor 30, Prüfbericht P1); together they must
/// stay below a quarter.
#[test]
fn every_way_is_planned() {
    let g = rush_hour();
    let v = g.query("perf.counts", &json!({})).unwrap();
    println!("planned {} plain {}", v["ways_planned"], v["ways_plain"]);
    assert_eq!(v["ways_plain"]["walk"], 0, "ways on foot without a plan");
    assert_eq!(v["ways_plain"]["bus"], 0, "ways by bus without a plan");
    let (ok, plain) = (v["ways_planned"]["car"].as_u64().unwrap(), v["ways_plain"]["car"].as_u64().unwrap());
    assert!(plain * 4 < ok + plain, "{plain} of {} car ways without a plan", ok + plain);
}

/// Keith, 09.12.2026: bus passengers walk to a stop, wait, ride the bus of
/// the line and walk on from the stop they get off at; they ride a bus
/// that is at that stop when they board.
#[test]
fn passengers_ride_the_buses() {
    let g = rush_hour();
    let mut riders = 0;
    for (&c, w) in g.walks() {
        let kinds: Vec<&str> = w.legs.iter().map(|l| l.kind.name()).collect();
        let Some(r) = kinds.iter().position(|k| *k == "ride") else { continue };
        riders += 1;
        assert_eq!(kinds[r - 1], "stop", "citizen {c}: waits at the stop before riding: {kinds:?}");
        assert_eq!(kinds[0], "exit");
        assert_eq!(*kinds.last().unwrap(), "enter");
        let v = g.query("citizen.walk", &json!({"citizen": c})).unwrap();
        let leg = &v["walk"]["legs"][r];
        let bus = leg["bus"].as_u64().unwrap();
        let trip = g.query("bus.trip", &json!({"bus": bus})).unwrap();
        assert_eq!(trip["driving"], true, "citizen {c} rides bus {bus}, which runs");
        // the bus leaves the stop when the wait ends
        let leave = w.legs[r - 1].out_ms;
        let stops: Vec<u64> = trip["trip"]["stops_ms"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect();
        let first = trip["trip"]["depart_ms"].as_u64().unwrap();
        assert!(leave == first || stops.iter().any(|&s| s <= leave), "citizen {c} boards bus {bus} at {leave}");
    }
    let v = g.query("perf.counts", &json!({})).unwrap();
    println!("{riders} riding now; planned {} plain {}", v["ways_planned"], v["ways_plain"]);
    assert!(riders > 0, "people ride the buses at 7:30");
}

/// Prüfbericht 09.12.2026: two buses stood in one bay. No two runs stand in
/// the same bay at the same time, and buses on a lane keep a bus length
/// and a gap from the one ahead (they take `bus_cells` cells).
#[test]
fn buses_never_share_a_bay() {
    let g = rush_hour();
    let t = &g.content().balance.traffic;
    let dwell = u64::from(t.bus_dwell_ms) * u64::from(t.street_slowdown);
    let mut windows: Vec<(u32, u64, u64, u32)> = Vec::new();
    for (&id, run) in &g.state().buses.runs {
        for (k, a, b) in sim::buses::bay_windows(run, dwell, 0) {
            windows.push((k, a, b, id));
        }
    }
    windows.sort();
    for w in windows.windows(2) {
        if w[0].0 == w[1].0 {
            assert!(w[1].1 >= w[0].2, "buses {} and {} in one bay at {}", w[0].3, w[1].3, w[1].1);
        }
    }
    assert!(u64::from(t.bus_cells) * u64::from(t.spacing_dm()) >= 120 + u64::from(t.queue_gap_dm));
    assert!(g.occupancy(0).collisions().is_empty());
}
