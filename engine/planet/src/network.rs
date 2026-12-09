//! The public long-distance network of a world: roads with their classes,
//! border crossings, trunk rail lines, sea lanes and air routes, as a small
//! graph for routes and customs. Everything follows from the `World`, so
//! nothing of it is stored.

use crate::cube::{Grid, NONE, V3, length, normalize, sub};
use crate::generate::{Biome, NO_COUNTRY, World, ring};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashSet};

/// Values of the network from `content/worldgen`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetParams {
    /// Steepest rail line, per mille.
    pub rail_max_rise_permille: u32,
    /// The trunk line takes a town along for at most this much detour.
    pub rail_detour_percent: u32,
    /// Stations a country should have, if it has that many towns.
    pub rail_stations: usize,
    /// An airport lies this far outside its town (least, most).
    pub airport_ring_m: (i64, i64),
    /// The largest town beside the capital gets the second airport of the
    /// country, if it is further than this by road from the capital ...
    pub second_airport_road_m: i64,
    /// ... and the country has at least this many towns.
    pub second_airport_min_towns: usize,
    /// Cost of a sea cell that already carries a lane, per mille.
    pub lane_reuse_permille: u32,
    /// Cost of a sea cell next to land, per mille.
    pub shallow_cost_permille: u32,
    /// Speeds for travel times: road, rail, sea, air.
    pub speed_kmh: [u32; 4],
}

impl NetParams {
    pub fn standard() -> NetParams {
        NetParams {
            rail_max_rise_permille: 25,
            rail_detour_percent: 30,
            rail_stations: 3,
            airport_ring_m: (5_000, 10_000),
            second_airport_road_m: 150_000,
            second_airport_min_towns: 3,
            lane_reuse_permille: 600,
            shallow_cost_permille: 1_500,
            speed_kmh: [70, 80, 25, 100],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mode {
    Road,
    Rail,
    Sea,
    Air,
}

impl Mode {
    pub const ALL: [Mode; 4] = [Mode::Road, Mode::Rail, Mode::Sea, Mode::Air];

    pub fn name(self) -> &'static str {
        match self {
            Mode::Road => "road",
            Mode::Rail => "rail",
            Mode::Sea => "sea",
            Mode::Air => "air",
        }
    }

    pub fn parse(s: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.name() == s)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// The junction of a town with the long-distance roads; its station
    /// and harbour belong to it.
    Town(u16),
    /// Roads meet outside a town.
    Junction,
    /// Border crossing, index into `World::crossings`.
    Crossing(u16),
    /// Airport of the town.
    Airport(u16),
}

impl NodeKind {
    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Town(_) => "town",
            NodeKind::Junction => "junction",
            NodeKind::Crossing(_) => "crossing",
            NodeKind::Airport(_) => "airport",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Node {
    pub kind: NodeKind,
    pub cell: u32,
    /// Country of the cell; the lower one at a crossing, `NO_COUNTRY` in
    /// the wilderness.
    pub country: u8,
}

#[derive(Clone, Debug)]
pub struct Edge {
    pub mode: Mode,
    /// Road class: expressway instead of highway.
    pub expressway: bool,
    pub from: u16,
    pub to: u16,
    pub length_m: i64,
    /// Coarse cells from `from` to `to`; empty for air routes, which
    /// follow the great circle.
    pub path: Vec<u32>,
    /// Countries along the way from `from` to `to`, wilderness left out.
    pub countries: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FacilityKind {
    Port,
    Station,
    Airport,
    Crossing,
    RailCrossing,
}

impl FacilityKind {
    pub fn name(self) -> &'static str {
        match self {
            FacilityKind::Port => "port",
            FacilityKind::Station => "station",
            FacilityKind::Airport => "airport",
            FacilityKind::Crossing => "crossing",
            FacilityKind::RailCrossing => "rail_crossing",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Facility {
    pub kind: FacilityKind,
    /// Town it belongs to; none for crossings.
    pub town: Option<u16>,
    pub cell: u32,
    pub node: u16,
    /// One country, or the two of a crossing.
    pub countries: (u8, u8),
}

/// The promises of the network; a world should keep all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NetChecks {
    /// Every town reaches every other town of its land mass by road.
    pub roads_join_land_masses: bool,
    /// Every town reaches its capital by road or by sea.
    pub towns_reach_capital: bool,
    pub land_masses_have_port: bool,
    pub countries_have_port: bool,
    pub countries_have_airport: bool,
    /// Three stations, or every town of a country without land neighbours.
    pub countries_have_stations: bool,
    /// Every land border has its crossings and a road through each.
    pub borders_have_crossings: bool,
    /// Every pair of towns has a route on some mode.
    pub all_towns_joined: bool,
}

impl NetChecks {
    pub fn valid(&self) -> bool {
        self.roads_join_land_masses
            && self.towns_reach_capital
            && self.land_masses_have_port
            && self.countries_have_port
            && self.countries_have_airport
            && self.countries_have_stations
            && self.borders_have_crossings
            && self.all_towns_joined
    }

    pub fn list(&self) -> [(&'static str, bool); 8] {
        [
            ("roads_join_land_masses", self.roads_join_land_masses),
            ("towns_reach_capital", self.towns_reach_capital),
            ("land_masses_have_port", self.land_masses_have_port),
            ("countries_have_port", self.countries_have_port),
            ("countries_have_airport", self.countries_have_airport),
            ("countries_have_stations", self.countries_have_stations),
            ("borders_have_crossings", self.borders_have_crossings),
            ("all_towns_joined", self.all_towns_joined),
        ]
    }
}

#[derive(Clone, Debug)]
pub struct Network {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    /// Node of each town.
    pub town_node: Vec<u16>,
    /// Towns with a station.
    pub station: Vec<bool>,
    pub facilities: Vec<Facility>,
    pub checks: NetChecks,
    /// Edges at each node.
    adj: Vec<Vec<u32>>,
    speed_kmh: [u32; 4],
}

/// A country changes along a route.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BorderEvent {
    pub from: u8,
    pub to: u8,
    /// Where the shipment is checked: the crossing on the road, else the
    /// station, harbour or airport where the leg ends.
    pub node: u16,
    /// Customs are due here: the entry into the country of destination.
    /// Everything else is a short transit check.
    pub customs: bool,
}

#[derive(Clone, Debug)]
pub struct Route {
    /// Edges in order, with the direction they are travelled.
    pub legs: Vec<(u32, bool)>,
    pub length_m: i64,
    /// Travel time without handling and customs.
    pub minutes: i64,
    /// Changes of the mode on the way.
    pub transfers: u32,
    pub borders: Vec<BorderEvent>,
}

fn is_sea(w: &World, c: usize) -> bool {
    w.height_dm[c] <= 0 && w.biome[c] != Biome::Lake
}

fn is_ground(w: &World, c: usize) -> bool {
    w.landmass[c] != NONE && w.biome[c] != Biome::Lake
}

/// Length of the arc between two directions.
fn arc_m(grid: &Grid, a: V3, b: V3, depth: u32) -> i64 {
    if depth == 0 {
        return (length(sub(a, b)) * grid.radius_m) >> 20;
    }
    let m = normalize([a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
    arc_m(grid, a, m, depth - 1) + arc_m(grid, m, b, depth - 1)
}

fn path_length(grid: &Grid, path: &[u32]) -> i64 {
    path.windows(2).map(|s| grid.dist_m(s[0], s[1])).sum()
}

fn countries_along(w: &World, path: &[u32]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for &c in path {
        let st = w.country[c as usize];
        if st != NO_COUNTRY && out.last() != Some(&st) {
            out.push(st);
        }
    }
    out
}

/// Cheapest rail line between two cells: never steeper than `max_rise_dm`
/// per straight step, across a border only at a road crossing, cheap along
/// rails that are there already.
fn trace_rail(
    w: &World,
    open: &HashSet<(u32, u32)>,
    max_rise_dm: u32,
    rail: &mut [bool],
    from: u32,
    to: u32,
) -> Option<Vec<u32>> {
    let grid = &w.grid;
    let mut cost = vec![u32::MAX; grid.cells()];
    let mut prev = vec![NONE; grid.cells()];
    let mut heap = BinaryHeap::new();
    cost[from as usize] = 0;
    heap.push(Reverse((0u32, from)));
    while let Some(Reverse((d, c))) = heap.pop() {
        if c == to {
            break;
        }
        if d > cost[c as usize] {
            continue;
        }
        for k in 0..8 {
            let n = grid.nbr[c as usize][k];
            if n == NONE || !is_ground(w, n as usize) {
                continue;
            }
            let nu = n as usize;
            let (here, there) = (w.country[c as usize], w.country[nu]);
            if here != there && here != NO_COUNTRY && there != NO_COUNTRY && !open.contains(&(c, n))
            {
                continue;
            }
            let len = if k % 2 == 0 { 100 } else { 141 };
            let rise = (w.surface_dm[nu] - w.surface_dm[c as usize]).unsigned_abs();
            if rise * 100 > max_rise_dm * len {
                continue;
            }
            let mut step = len
                + rise * rise / 400
                + if w.river[nu] && !w.river[c as usize] {
                    600
                } else {
                    0
                };
            if rail[nu] {
                step = step * 2 / 5;
            }
            let nd = d + step;
            if nd < cost[nu] {
                cost[nu] = nd;
                prev[nu] = c;
                heap.push(Reverse((nd, n)));
            }
        }
    }
    if cost[to as usize] == u32::MAX {
        return None;
    }
    let mut path = Vec::new();
    let mut c = to;
    while c != NONE {
        rail[c as usize] = true;
        path.push(c);
        c = prev[c as usize];
    }
    path.reverse();
    Some(path)
}

impl Network {
    pub fn build(w: &World, p: &NetParams) -> Network {
        let grid = &w.grid;
        let towns = w.cities.len();
        let mut net = Network {
            nodes: Vec::new(),
            edges: Vec::new(),
            town_node: Vec::new(),
            station: vec![false; towns],
            facilities: Vec::new(),
            checks: NetChecks::default(),
            adj: Vec::new(),
            speed_kmh: p.speed_kmh,
        };
        let open: HashSet<(u32, u32)> = w
            .crossings
            .iter()
            .flat_map(|x| [(x.a, x.b), (x.b, x.a)])
            .collect();

        // Nodes: towns, crossings, then the junctions of the roads.
        let mut node_at: BTreeMap<u32, u16> = BTreeMap::new();
        for (i, city) in w.cities.iter().enumerate() {
            node_at.insert(city.cell, net.nodes.len() as u16);
            net.town_node.push(net.nodes.len() as u16);
            net.nodes.push(Node {
                kind: NodeKind::Town(i as u16),
                cell: city.cell,
                country: city.country,
            });
        }
        // A crossing sits on its first cell; where a town stands there, on
        // the cell across.
        let mut crossing_node = Vec::new();
        for (i, x) in w.crossings.iter().enumerate() {
            let id = net.nodes.len() as u16;
            crossing_node.push(id);
            let cell = if node_at.contains_key(&x.a) { x.b } else { x.a };
            node_at.entry(cell).or_insert(id);
            net.nodes.push(Node {
                kind: NodeKind::Crossing(i as u16),
                cell,
                country: w.country[x.a as usize],
            });
        }

        // Roads: all steps of the links and approaches as one graph of
        // cells; a cell where it forks is a junction.
        let mut steps: BTreeSet<(u32, u32)> = BTreeSet::new();
        let lines = w
            .links
            .iter()
            .map(|l| &l.path)
            .chain(w.approaches.iter().map(|a| &a.2));
        for path in lines {
            for s in path.windows(2) {
                steps.insert((s[0].min(s[1]), s[0].max(s[1])));
            }
        }
        let mut next: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for &(a, b) in &steps {
            next.entry(a).or_default().push(b);
            next.entry(b).or_default().push(a);
        }
        for (&c, n) in &next {
            if n.len() != 2 && !node_at.contains_key(&c) {
                node_at.insert(c, net.nodes.len() as u16);
                net.nodes.push(Node {
                    kind: NodeKind::Junction,
                    cell: c,
                    country: w.country[c as usize],
                });
            }
        }
        for (&start, around) in &next {
            if !node_at.contains_key(&start) {
                continue;
            }
            for &second in around {
                let mut path = vec![start, second];
                let (mut before, mut here) = (start, second);
                while !node_at.contains_key(&here) {
                    let n = &next[&here];
                    let on = if n[0] == before { n[1] } else { n[0] };
                    before = here;
                    here = on;
                    path.push(here);
                }
                // Every stretch is found from both ends; keep one.
                if (start, second) > (here, before) {
                    continue;
                }
                let (from, to) = (node_at[&start], node_at[&here]);
                if from == to {
                    continue;
                }
                net.edges.push(Edge {
                    mode: Mode::Road,
                    expressway: false,
                    from,
                    to,
                    length_m: path_length(grid, &path),
                    countries: countries_along(w, &path),
                    path,
                });
            }
        }
        net.index();

        // Expressways: capital to the second town, and the corridor to the
        // capital of every neighbour with a land border.
        let capital_of = |st: u8| {
            (0..towns)
                .find(|&t| w.cities[t].country == st && w.cities[t].capital)
                .map(|t| t as u16)
        };
        let by_size = |st: u8| {
            let mut list: Vec<usize> = (0..towns)
                .filter(|&t| w.cities[t].country == st && !w.cities[t].capital)
                .collect();
            list.sort_by_key(|&t| (Reverse(w.cities[t].share_permille), t));
            list
        };
        let states = w.neighbours.len() as u8;
        let mut upgrade: Vec<u32> = Vec::new();
        for st in 0..states {
            let Some(cap) = capital_of(st) else { continue };
            let mut goals: Vec<u16> = by_size(st).first().map(|&t| t as u16).into_iter().collect();
            goals.extend(
                w.neighbours[st as usize]
                    .iter()
                    .filter(|&&o| o > st)
                    .filter_map(|&o| capital_of(o)),
            );
            for goal in goals {
                let way = net.search(
                    net.town_node[cap as usize],
                    net.town_node[goal as usize],
                    None,
                    &|e| e.mode == Mode::Road,
                    &|e| e.length_m,
                );
                upgrade.extend(way.into_iter().flatten().map(|(e, _)| e));
            }
        }
        for e in upgrade {
            net.edges[e as usize].expressway = true;
        }

        // Road distance from the capital, for the second airport.
        let road_m = |net: &Network, a: u16, b: u16| {
            net.search(
                net.town_node[a as usize],
                net.town_node[b as usize],
                None,
                &|e| e.mode == Mode::Road,
                &|e| e.length_m,
            )
            .map(|way| {
                way.iter()
                    .map(|&(e, _)| net.edges[e as usize].length_m)
                    .sum::<i64>()
            })
        };

        // Airports stand at large towns only: every capital has one. A
        // country with enough towns gets a second one at its largest
        // other town, if that town is far from the capital by road or
        // cannot be reached at all.
        let mut airport_towns: Vec<u16> = Vec::new();
        for st in 0..states {
            let Some(cap) = capital_of(st) else { continue };
            airport_towns.push(cap);
            let others = by_size(st);
            if others.len() + 1 < p.second_airport_min_towns {
                continue;
            }
            let Some(&second) = others.first() else {
                continue;
            };
            if road_m(&net, cap, second as u16).is_none_or(|m| m > p.second_airport_road_m) {
                airport_towns.push(second as u16);
            }
        }
        let cell_m = grid.radius_m * 157 / 100 / grid.n as i64;
        let reach = (p.airport_ring_m.1 / cell_m.max(1) + 1) as u32;
        let mut airports: Vec<u16> = Vec::new();
        for &t in &airport_towns {
            let city = &w.cities[t as usize];
            let flatness = |c: u32| {
                grid.nbr[c as usize]
                    .iter()
                    .filter(|&&n| n != NONE)
                    .map(|&n| (w.surface_dm[n as usize] - w.surface_dm[c as usize]).abs())
                    .max()
                    .unwrap_or(0)
            };
            let around = ring(grid, city.cell, reach);
            let free = |c: u32| {
                c != city.cell
                    && is_ground(w, c as usize)
                    && !w.river[c as usize]
                    && w.country[c as usize] == city.country
                    && w.cities.iter().all(|o| o.cell != c)
            };
            let in_ring = |c: u32| {
                let d = grid.dist_m(c, city.cell);
                d >= p.airport_ring_m.0 && d <= p.airport_ring_m.1
            };
            // Flat ground in the ring; on a cramped island whatever is near.
            let site = around
                .iter()
                .map(|&(c, _)| c)
                .filter(|&c| free(c) && in_ring(c))
                .min_by_key(|&c| (flatness(c), c))
                .or_else(|| {
                    around
                        .iter()
                        .map(|&(c, _)| c)
                        .filter(|&c| free(c))
                        .min_by_key(|&c| (grid.dist_m(c, city.cell), c))
                });
            let Some(site) = site else { continue };
            let id = net.nodes.len() as u16;
            net.nodes.push(Node {
                kind: NodeKind::Airport(t),
                cell: site,
                country: city.country,
            });
            net.facilities.push(Facility {
                kind: FacilityKind::Airport,
                town: Some(t),
                cell: site,
                node: id,
                countries: (city.country, city.country),
            });
            // The feeder road.
            net.edges.push(Edge {
                mode: Mode::Road,
                expressway: false,
                from: id,
                to: net.town_node[t as usize],
                length_m: grid.dist_m(site, city.cell),
                path: vec![site, city.cell],
                countries: vec![city.country],
            });
            airports.push(id);
        }
        for (i, &a) in airports.iter().enumerate() {
            for &b in &airports[i + 1..] {
                let (ca, cb) = (net.nodes[a as usize].cell, net.nodes[b as usize].cell);
                let (sa, sb) = (net.nodes[a as usize].country, net.nodes[b as usize].country);
                net.edges.push(Edge {
                    mode: Mode::Air,
                    expressway: false,
                    from: a,
                    to: b,
                    length_m: arc_m(grid, grid.dirs[ca as usize], grid.dirs[cb as usize], 4),
                    path: Vec::new(),
                    countries: if sa == sb { vec![sa] } else { vec![sa, sb] },
                });
            }
        }

        // Rail: per country a trunk line from the capital to the harbour
        // town, through every town that costs little detour.
        // Rise of a straight step in decimetres; the tracer scales it for
        // the diagonal.
        let rise_limit = (i64::from(p.rail_max_rise_permille) * cell_m / 100) as u32;
        let mut rail = vec![false; grid.cells()];
        let mut lines: Vec<(u16, u16, Vec<u32>)> = Vec::new();
        for st in 0..states {
            let Some(cap) = capital_of(st) else { continue };
            let others = by_size(st);
            let Some(&end) = others
                .iter()
                .find(|&&t| w.cities[t].port)
                .or(others.first())
            else {
                continue;
            };
            let cell = |t: usize| w.cities[t].cell;
            let mut line = vec![cap as usize, end];
            let base = grid.dist_m(cell(line[0]), cell(end));
            let total = |l: &[usize]| -> i64 {
                l.windows(2)
                    .map(|s| grid.dist_m(cell(s[0]), cell(s[1])))
                    .sum()
            };
            let mut left = Vec::new();
            for &t in others.iter().filter(|&&t| t != end) {
                let best = (1..line.len())
                    .map(|at| {
                        let mut l = line.clone();
                        l.insert(at, t);
                        (total(&l), at)
                    })
                    .min()
                    .unwrap_or((i64::MAX, 1));
                if best.0 * 100 <= base * i64::from(100 + p.rail_detour_percent) {
                    line.insert(best.1, t);
                } else {
                    left.push(t);
                }
            }
            // Lay the trunk; a town the line cannot reach drops out.
            let mut on_rail = vec![line[0]];
            for &t in &line[1..] {
                let last = *on_rail.last().unwrap_or(&line[0]);
                if let Some(path) = trace_rail(w, &open, rise_limit, &mut rail, cell(last), cell(t))
                {
                    lines.push((last as u16, t as u16, path));
                    on_rail.push(t);
                } else {
                    left.push(t);
                }
            }
            // Branch lines until the country has its stations.
            left.sort_unstable();
            left.dedup();
            while on_rail.len() < p.rail_stations {
                let near = left
                    .iter()
                    .flat_map(|&t| on_rail.iter().map(move |&s| (t, s)))
                    .min_by_key(|&(t, s)| (grid.dist_m(cell(t), cell(s)), t, s));
                let Some((t, s)) = near else { break };
                left.retain(|&o| o != t);
                if let Some(path) = trace_rail(w, &open, rise_limit, &mut rail, cell(s), cell(t)) {
                    lines.push((s as u16, t as u16, path));
                    on_rail.push(t);
                }
            }
            if on_rail.len() > 1 {
                for t in on_rail {
                    net.station[t] = true;
                }
            }
        }
        // Across each land border one line, between the nearest stations.
        let mut rail_crossings: Vec<u16> = Vec::new();
        for st in 0..states {
            for &other in w.neighbours[st as usize].iter().filter(|&&o| o > st) {
                let pair = (0..towns)
                    .filter(|&a| net.station[a] && w.cities[a].country == st)
                    .flat_map(|a| {
                        (0..towns)
                            .filter(|&b| net.station[b] && w.cities[b].country == other)
                            .map(move |b| (a, b))
                    })
                    .min_by_key(|&(a, b)| (grid.dist_m(w.cities[a].cell, w.cities[b].cell), a, b));
                let Some((a, b)) = pair else { continue };
                let Some(path) = trace_rail(
                    w,
                    &open,
                    rise_limit,
                    &mut rail,
                    w.cities[a].cell,
                    w.cities[b].cell,
                ) else {
                    continue;
                };
                for s in path.windows(2) {
                    let at = w.crossings.iter().position(|x| {
                        x.countries == (st, other)
                            && [(x.a, x.b), (x.b, x.a)].contains(&(s[0], s[1]))
                    });
                    if let Some(at) = at {
                        rail_crossings.push(at as u16);
                    }
                }
                lines.push((a as u16, b as u16, path));
            }
        }
        for (a, b, path) in lines {
            net.edges.push(Edge {
                mode: Mode::Rail,
                expressway: false,
                from: net.town_node[a as usize],
                to: net.town_node[b as usize],
                length_m: path_length(grid, &path),
                countries: countries_along(w, &path),
                path,
            });
        }

        // Sea lanes between all harbours over open water; a lane that is
        // there is cheap, so the lanes bundle and run through the straits.
        let shallow: Vec<bool> = (0..grid.cells())
            .map(|c| {
                [0, 2, 4, 6]
                    .iter()
                    .any(|&k| !is_sea(w, grid.nbr[c][k] as usize))
            })
            .collect();
        let ports: Vec<(usize, u32)> = (0..towns)
            .filter(|&t| w.cities[t].port)
            .filter_map(|t| {
                ring(grid, w.cities[t].cell, 8)
                    .into_iter()
                    .filter(|&(c, _)| is_sea(w, c as usize))
                    .min_by_key(|&(c, steps)| (steps, c))
                    .map(|(c, _)| (t, c))
            })
            .collect();
        let mut lane = vec![false; grid.cells()];
        for (i, &(town, water)) in ports.iter().enumerate() {
            if i + 1 == ports.len() {
                break;
            }
            let mut cost = vec![u32::MAX; grid.cells()];
            let mut prev = vec![NONE; grid.cells()];
            let mut heap = BinaryHeap::new();
            cost[water as usize] = 0;
            heap.push(Reverse((0u32, water)));
            while let Some(Reverse((d, c))) = heap.pop() {
                if d > cost[c as usize] {
                    continue;
                }
                for k in 0..8 {
                    let n = grid.nbr[c as usize][k];
                    if n == NONE || !is_sea(w, n as usize) {
                        continue;
                    }
                    let nu = n as usize;
                    let mut step = if k % 2 == 0 { 1000 } else { 1410 };
                    if shallow[nu] {
                        step = step * p.shallow_cost_permille / 1000;
                    }
                    if lane[nu] {
                        step = step * p.lane_reuse_permille / 1000;
                    }
                    let nd = d + step;
                    if nd < cost[nu] {
                        cost[nu] = nd;
                        prev[nu] = c;
                        heap.push(Reverse((nd, n)));
                    }
                }
            }
            for &(other, goal) in &ports[i + 1..] {
                if cost[goal as usize] == u32::MAX {
                    continue;
                }
                let mut path = Vec::new();
                let mut c = goal;
                while c != NONE {
                    lane[c as usize] = true;
                    path.push(c);
                    c = prev[c as usize];
                }
                path.reverse();
                let (sa, sb) = (w.cities[town].country, w.cities[other].country);
                net.edges.push(Edge {
                    mode: Mode::Sea,
                    expressway: false,
                    from: net.town_node[town],
                    to: net.town_node[other],
                    length_m: path_length(grid, &path),
                    path,
                    countries: if sa == sb { vec![sa] } else { vec![sa, sb] },
                });
            }
        }

        // Facilities in a fixed order: per town, then the crossings.
        let mut facilities = Vec::new();
        for (t, city) in w.cities.iter().enumerate() {
            let mut add = |kind| {
                facilities.push(Facility {
                    kind,
                    town: Some(t as u16),
                    cell: city.cell,
                    node: net.town_node[t],
                    countries: (city.country, city.country),
                })
            };
            if ports.iter().any(|&(port, _)| port == t) {
                add(FacilityKind::Port);
            }
            if net.station[t] {
                add(FacilityKind::Station);
            }
        }
        facilities.append(&mut net.facilities);
        rail_crossings.sort_unstable();
        rail_crossings.dedup();
        for (i, x) in w.crossings.iter().enumerate() {
            let rail_too = rail_crossings.contains(&(i as u16));
            for kind in [FacilityKind::Crossing, FacilityKind::RailCrossing] {
                if kind == FacilityKind::Crossing || rail_too {
                    facilities.push(Facility {
                        kind,
                        town: None,
                        cell: x.a,
                        node: crossing_node[i],
                        countries: x.countries,
                    });
                }
            }
        }
        net.facilities = facilities;
        net.index();
        net.checks = net.check(w, p);
        net
    }

    fn index(&mut self) {
        self.adj = vec![Vec::new(); self.nodes.len()];
        for (i, e) in self.edges.iter().enumerate() {
            self.adj[e.from as usize].push(i as u32);
            self.adj[e.to as usize].push(i as u32);
        }
    }

    /// Edges at a node.
    pub fn edges_at(&self, node: u16) -> &[u32] {
        &self.adj[node as usize]
    }

    /// Travel time on an edge in seconds.
    pub fn seconds(&self, e: &Edge) -> i64 {
        let speed = i64::from(self.speed_kmh[e.mode as usize].max(1));
        e.length_m * 36 / (speed * 10)
    }

    /// Cheapest way between two nodes over the edges `allow` lets through.
    /// With `main` the way must use at least one edge of that mode; roads
    /// then serve as feeders.
    fn search(
        &self,
        from: u16,
        to: u16,
        main: Option<Mode>,
        allow: &dyn Fn(&Edge) -> bool,
        weight: &dyn Fn(&Edge) -> i64,
    ) -> Option<Vec<(u32, bool)>> {
        // State: node, and whether the main mode was used.
        let start = from as usize * 2;
        let goal = to as usize * 2 + usize::from(main.is_some());
        let mut cost = vec![i64::MAX; self.nodes.len() * 2];
        let mut prev: Vec<(u32, u32)> = vec![(NONE, NONE); self.nodes.len() * 2];
        let mut heap = BinaryHeap::new();
        cost[start] = 0;
        heap.push(Reverse((0i64, start as u32)));
        while let Some(Reverse((d, s))) = heap.pop() {
            let s = s as usize;
            if s == goal {
                break;
            }
            if d > cost[s] {
                continue;
            }
            let (node, used) = (s / 2, s % 2);
            for &ei in &self.adj[node] {
                let e = &self.edges[ei as usize];
                if !allow(e) {
                    continue;
                }
                let other = if e.from as usize == node {
                    e.to
                } else {
                    e.from
                } as usize;
                let layer = if main == Some(e.mode) { 1 } else { used };
                let (n, nd) = (other * 2 + layer, d + weight(e).max(1));
                if nd < cost[n] {
                    cost[n] = nd;
                    prev[n] = (s as u32, ei);
                    heap.push(Reverse((nd, n as u32)));
                }
            }
        }
        if cost[goal] == i64::MAX {
            return None;
        }
        let mut legs = Vec::new();
        let mut s = goal;
        while s != start {
            let (before, ei) = prev[s];
            let e = &self.edges[ei as usize];
            legs.push((ei, e.from as usize == before as usize / 2));
            s = before as usize;
        }
        legs.reverse();
        Some(legs)
    }

    /// Fastest route between two towns. `mode` none: any means of
    /// transport; road: roads only; rail, sea or air: that mode carries
    /// the shipment and roads feed it.
    pub fn route(&self, w: &World, from: u16, to: u16, mode: Option<Mode>) -> Option<Route> {
        let main = mode.filter(|&m| m != Mode::Road);
        let legs = self.search(
            *self.town_node.get(from as usize)?,
            *self.town_node.get(to as usize)?,
            main,
            &|e| mode.is_none() || e.mode == Mode::Road || Some(e.mode) == mode,
            &|e| self.seconds(e),
        )?;
        let (home, dest) = (
            w.cities[from as usize].country,
            w.cities[to as usize].country,
        );
        let mut route = Route {
            legs: Vec::new(),
            length_m: 0,
            minutes: 0,
            transfers: 0,
            borders: Vec::new(),
        };
        let (mut seconds, mut here, mut last_mode) = (0, home, None);
        for &(ei, forward) in &legs {
            let e = &self.edges[ei as usize];
            route.length_m += e.length_m;
            seconds += self.seconds(e);
            if last_mode.is_some_and(|m| m != e.mode) {
                route.transfers += 1;
            }
            last_mode = Some(e.mode);
            let (start, end) = if forward {
                (e.from, e.to)
            } else {
                (e.to, e.from)
            };
            let mut along = e.countries.clone();
            if !forward {
                along.reverse();
            }
            // A road changes country at a crossing: the one the leg starts
            // from, if its first step is the step over the border, else
            // the one it ends at. Other modes are checked where the leg ends.
            let first = if forward {
                e.path.first().zip(e.path.get(1))
            } else {
                e.path.last().zip(e.path.iter().rev().nth(1))
            };
            let over_at_start = e.mode == Mode::Road
                && matches!(self.nodes[start as usize].kind, NodeKind::Crossing(_))
                && first.is_some_and(|(&a, &b)| {
                    let (a, b) = (w.country[a as usize], w.country[b as usize]);
                    a != b && a != NO_COUNTRY && b != NO_COUNTRY
                });
            // Out of the wilderness the road enters a country at the
            // crossing itself: the leg that leaves it already runs there.
            let entered_at_start = e.mode == Mode::Road
                && matches!(self.nodes[start as usize].kind, NodeKind::Crossing(_))
                && along.first().is_some_and(|&st| {
                    st != here && st == self.nodes[start as usize].country
                });
            let over_at_start = over_at_start || entered_at_start;
            let mut changes = 0;
            for &st in &along {
                if st == here {
                    continue;
                }
                changes += 1;
                route.borders.push(BorderEvent {
                    from: here,
                    to: st,
                    node: if over_at_start && changes == 1 {
                        start
                    } else {
                        end
                    },
                    customs: false,
                });
                here = st;
            }
        }
        if let Some(last) = route.borders.iter_mut().rev().find(|b| b.to == dest)
            && home != dest
        {
            last.customs = true;
        }
        route.minutes = (seconds + 59) / 60;
        route.legs = legs;
        Some(route)
    }

    fn check(&self, w: &World, p: &NetParams) -> NetChecks {
        let towns = w.cities.len();
        let joined = |allow: &dyn Fn(&Edge) -> bool| {
            // Groups of nodes that the allowed edges join.
            let mut group: Vec<usize> = (0..self.nodes.len()).collect();
            fn root(g: &mut [usize], mut a: usize) -> usize {
                while g[a] != a {
                    g[a] = g[g[a]];
                    a = g[a];
                }
                a
            }
            for e in self.edges.iter().filter(|e| allow(e)) {
                let (a, b) = (
                    root(&mut group, e.from as usize),
                    root(&mut group, e.to as usize),
                );
                group[a.max(b)] = a.min(b);
            }
            (0..towns)
                .map(|t| root(&mut group, self.town_node[t] as usize))
                .collect::<Vec<usize>>()
        };
        let by_road = joined(&|e| e.mode == Mode::Road);
        let by_road_or_sea = joined(&|e| e.mode == Mode::Road || e.mode == Mode::Sea);
        let by_any = joined(&|_| true);
        let mass = |t: usize| w.landmass[w.cities[t].cell as usize];
        let has = |kind: FacilityKind, pick: &dyn Fn(usize) -> bool| {
            self.facilities
                .iter()
                .any(|f| f.kind == kind && f.town.is_some_and(|t| pick(t as usize)))
        };
        let states = w.neighbours.len() as u8;
        let mut checks = NetChecks {
            roads_join_land_masses: (0..towns)
                .all(|a| (0..a).all(|b| mass(a) != mass(b) || by_road[a] == by_road[b])),
            towns_reach_capital: (0..towns).all(|a| {
                (0..towns).all(|b| {
                    !(w.cities[b].capital && w.cities[b].country == w.cities[a].country)
                        || by_road_or_sea[a] == by_road_or_sea[b]
                })
            }),
            land_masses_have_port: (0..towns)
                .all(|a| has(FacilityKind::Port, &|t| mass(t) == mass(a))),
            countries_have_port: true,
            countries_have_airport: true,
            countries_have_stations: true,
            borders_have_crossings: true,
            all_towns_joined: (0..towns).all(|a| by_any[a] == by_any[0]),
        };
        for st in 0..states {
            let of = |t: usize| w.cities[t].country == st;
            let count = (0..towns).filter(|&t| of(t)).count();
            checks.countries_have_port &= has(FacilityKind::Port, &of);
            checks.countries_have_airport &= has(FacilityKind::Airport, &of);
            let stations = (0..towns).filter(|&t| of(t) && self.station[t]).count();
            let island = w.neighbours[st as usize].is_empty();
            checks.countries_have_stations &= island || stations >= p.rail_stations.min(count);
            for &other in w.neighbours[st as usize].iter().filter(|&&o| o > st) {
                let n = w
                    .crossings
                    .iter()
                    .filter(|x| x.countries == (st, other) && x.road && !x.wild)
                    .count();
                checks.borders_have_crossings &= n >= 1;
            }
        }
        checks
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{attempt_world, tests::small};

    fn params() -> NetParams {
        NetParams {
            airport_ring_m: (1_000, 4_000),
            second_airport_road_m: 20_000,
            second_airport_min_towns: 2,
            rail_stations: 2,
            ..NetParams::standard()
        }
    }

    #[test]
    fn roads_cross_borders_only_at_crossings() {
        for seed in [1, 2, 3] {
            let w = attempt_world(seed, 0, &small());
            let open: HashSet<(u32, u32)> = w
                .crossings
                .iter()
                .flat_map(|x| [(x.a, x.b), (x.b, x.a)])
                .collect();
            for x in &w.crossings {
                assert!(x.countries.0 < x.countries.1);
                if x.wild {
                    assert_eq!(w.country[x.b as usize], NO_COUNTRY);
                    let inside = w.country[x.a as usize];
                    assert!(inside == x.countries.0 || inside == x.countries.1);
                } else {
                    assert_eq!(w.country[x.a as usize], x.countries.0);
                    assert_eq!(w.country[x.b as usize], x.countries.1);
                }
            }
            let paths = w
                .links
                .iter()
                .map(|l| &l.path)
                .chain(w.approaches.iter().map(|a| &a.2));
            for path in paths {
                for s in path.windows(2) {
                    let (a, b) = (w.country[s[0] as usize], w.country[s[1] as usize]);
                    if a != b && a != NO_COUNTRY && b != NO_COUNTRY {
                        assert!(open.contains(&(s[0], s[1])), "seed {seed}: green border");
                    }
                }
            }
            // One to three crossings per pair of neighbours.
            for (st, others) in w.neighbours.iter().enumerate() {
                for &o in others.iter().filter(|&&o| o as usize > st) {
                    let n = w
                        .crossings
                        .iter()
                        .filter(|x| x.countries == (st as u8, o) && !x.wild)
                        .count();
                    assert!((1..=3).contains(&n), "seed {seed}: {n} crossings");
                }
            }
        }
    }

    #[test]
    fn network_is_whole_and_routes_add_up() {
        for seed in [1, 2, 3] {
            let w = attempt_world(seed, 0, &small());
            let net = Network::build(&w, &params());
            assert_eq!(
                format!("{:?}", net.edges),
                format!("{:?}", Network::build(&w, &params()).edges)
            );
            for e in &net.edges {
                assert_ne!(e.from, e.to);
                assert!(e.length_m > 0, "{e:?}");
                if e.mode != Mode::Air {
                    assert!(e.path.len() >= 2);
                }
                if e.mode == Mode::Sea {
                    assert!(e.path.iter().all(|&c| is_sea(&w, c as usize)));
                }
            }
            for a in 0..w.cities.len() as u16 {
                for b in 0..w.cities.len() as u16 {
                    if a == b {
                        continue;
                    }
                    let Some(r) = net.route(&w, a, b, None) else {
                        assert!(!net.checks.all_towns_joined, "seed {seed}: {a} to {b}");
                        continue;
                    };
                    // Legs hang together from the one town to the other.
                    let mut at = net.town_node[a as usize];
                    for &(e, forward) in &r.legs {
                        let e = &net.edges[e as usize];
                        let (from, to) = if forward {
                            (e.from, e.to)
                        } else {
                            (e.to, e.from)
                        };
                        assert_eq!(from, at);
                        at = to;
                    }
                    assert_eq!(at, net.town_node[b as usize]);
                    let (home, dest) = (w.cities[a as usize].country, w.cities[b as usize].country);
                    // On the road every change of country has a crossing.
                    if let Some(road) = net.route(&w, a, b, Some(Mode::Road)) {
                        for x in &road.borders {
                            let kind = net.nodes[x.node as usize].kind;
                            assert!(
                                matches!(kind, NodeKind::Crossing(_)),
                                "seed {seed}: {road:?}"
                            );
                        }
                    }
                    // Customs once, and only abroad.
                    let customs = r.borders.iter().filter(|x| x.customs).count();
                    assert_eq!(customs, usize::from(home != dest), "seed {seed}: {r:?}");
                    assert_eq!(r.borders.last().map_or(home, |x| x.to), dest);
                    // No mode is faster than the fastest.
                    for mode in Mode::ALL {
                        if let Some(m) = net.route(&w, a, b, Some(mode)) {
                            assert!(m.minutes >= r.minutes);
                            if mode != Mode::Road {
                                assert!(
                                    m.legs
                                        .iter()
                                        .any(|&(e, _)| net.edges[e as usize].mode == mode)
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
