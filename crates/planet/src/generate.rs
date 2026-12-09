//! The generator pipeline on the coarse grid: plates, heights, climate,
//! erosion and rivers, biomes, countries, cities and roads.
//!
//! Heights are decimetres above sea level, temperatures tenths of a degree,
//! distances metres. Every queue breaks ties by cell number, so the result
//! does not depend on anything but the seed and the parameters.

use crate::cube::{Grid, NONE, UNIT, V3, cross, dot, length, normalize, sub};
use crate::noise::{fbm, value3};
use crate::rng::Rng;
use grid::{GridPos, PlanetGrid, Step};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet, VecDeque};

#[derive(Clone, Debug)]
pub struct Params {
    pub radius_m: i64,
    /// Coarse cells per face edge.
    pub cells: usize,
    pub land_permille: u32,
    pub plates: usize,
    pub countries: usize,
    pub cities_per_country: usize,
    pub capital_spacing_m: i64,
    pub city_spacing_m: (i64, i64),
    /// Radius around a capital whose land decides its lead biome.
    pub capital_region_m: i64,
    /// A capital has a harbour shore within this distance over land.
    pub coast_reach_m: i64,
    /// Towns closer than this get a direct road if the detour is long.
    pub shortcut_m: i64,
    /// A town keeps this distance from the border to another country.
    pub border_clearance_m: i64,
    /// One road crossing per this length of a land border, ...
    pub crossing_per_border_m: i64,
    /// ... at least one and at most this many, ...
    pub crossings_max: usize,
    /// ... this far apart.
    pub crossing_spacing_m: i64,
    /// Largest buildable area of a country.
    pub country_area_km2: u64,
    /// Buildable land of the lead biome a capital region needs.
    pub lead_biome_km2: u32,
    pub peak_dm: i32,
    pub erosion_rounds: u32,
    /// Demand the checks of the full planet; off for small test planets,
    /// which only need their towns.
    pub strict: bool,
    /// The building grid of the planet: towns stand in one of its bands.
    pub grid: grid::Params,
    /// A town centre keeps this distance from the seams of the building
    /// grid and from the ice caps.
    pub seam_clearance_m: i64,
}

impl Default for Params {
    fn default() -> Self {
        Params {
            radius_m: 350_141,
            cells: 256,
            land_permille: 320,
            plates: 14,
            countries: 6,
            cities_per_country: 4,
            capital_spacing_m: 200_000,
            city_spacing_m: (70_000, 160_000),
            capital_region_m: 60_000,
            coast_reach_m: 100_000,
            shortcut_m: 180_000,
            border_clearance_m: 10_000,
            crossing_per_border_m: 120_000,
            crossings_max: 3,
            crossing_spacing_m: 60_000,
            country_area_km2: 40_000,
            lead_biome_km2: 800,
            peak_dm: 25_000,
            erosion_rounds: 8,
            strict: true,
            grid: grid::Params {
                radius_m: 350_141,
                rows_per_quarter: 275_000,
                module_m: 2,
                tolerance_permille: 50,
                col_multiple: 384,
                meridians: 24,
                seam_rows: 16,
                ice_row: 231_344,
            },
            seam_clearance_m: 3_000,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Biome {
    Ocean,
    Lake,
    Ice,
    Alpine,
    Boreal,
    Temperate,
    Arid,
    Tropical,
}

/// The five biomes people live in, in a fixed order.
pub const HABITABLE: [Biome; 5] = [
    Biome::Temperate,
    Biome::Boreal,
    Biome::Arid,
    Biome::Tropical,
    Biome::Alpine,
];

#[derive(Clone, Debug)]
pub struct City {
    pub cell: u32,
    /// Origin of the town on the building grid, on a line of the large
    /// step: its local coordinates count from here.
    pub origin: GridPos,
    pub country: u8,
    pub capital: bool,
    pub port: bool,
    /// Population share within the country, per mille.
    pub share_permille: u32,
}

/// A place where roads may cross the border between two countries.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crossing {
    /// Cell on the side of the country with the lower number, ...
    pub a: u32,
    /// ... and its edge neighbour on the other side.
    pub b: u32,
    /// The two countries the crossing lies between, lower number first.
    pub countries: (u8, u8),
    /// A checkpoint where a road between two countries meets the
    /// wilderness that lies between them: `a` is the cell in the country,
    /// `b` the one outside.
    pub wild: bool,
    /// A road reaches the crossing from both sides.
    pub road: bool,
}

/// A long-distance road between two towns.
#[derive(Clone, Debug)]
pub struct Link {
    pub from: u16,
    pub to: u16,
    /// Cells from `from` to `to`, both ends included.
    pub path: Vec<u32>,
}

/// Result of the validity checks of one attempt.
#[derive(Clone, Debug, Default)]
pub struct Checks {
    pub continents_with_countries: usize,
    pub land_border: bool,
    pub island_country: bool,
    pub lead_biomes: usize,
    pub every_country_has_port: bool,
    pub every_country_has_cities: bool,
    /// Every town keeps its distance from the borders to other countries.
    pub towns_clear_of_borders: bool,
    pub balance_permille: u32,
}

impl Checks {
    pub fn valid(&self) -> bool {
        (2..=3).contains(&self.continents_with_countries)
            && self.land_border
            && self.island_country
            && self.lead_biomes == HABITABLE.len()
            && self.every_country_has_port
            && self.every_country_has_cities
            && self.towns_clear_of_borders
    }
}

pub struct World {
    pub grid: Grid,
    /// The building grid: bands of latitude with their seams.
    pub build_grid: PlanetGrid,
    pub seed: u64,
    pub attempt: u32,
    pub plate: Vec<u8>,
    pub height_dm: Vec<i32>,
    /// Water surface of lake cells, else the ground height.
    pub surface_dm: Vec<i32>,
    pub temp_10: Vec<i16>,
    pub rain: Vec<u16>,
    /// Rain collected from upstream.
    pub flow: Vec<u32>,
    /// Cell the water runs to; `NONE` for the sea.
    pub downhill: Vec<u32>,
    pub river: Vec<bool>,
    pub biome: Vec<Biome>,
    /// 0 to 1000: how well a cell suits settlement.
    pub suit: Vec<u16>,
    /// Country of a land cell, 255 for wilderness and water.
    pub country: Vec<u8>,
    /// Connected land mass of a land cell, `NONE` for water.
    pub landmass: Vec<u32>,
    pub road: Vec<bool>,
    /// Roads between towns: indices into `cities` and the cells on the way.
    pub links: Vec<Link>,
    /// Road crossings of the land borders; roads cross nowhere else.
    pub crossings: Vec<Crossing>,
    /// Roads from the crossings to the nearest town on either side:
    /// index into `crossings`, town, cells from the crossing to the town.
    pub approaches: Vec<(u16, u16, Vec<u32>)>,
    pub cities: Vec<City>,
    pub lead_biome: Vec<Biome>,
    /// Biome each country was founded for, if any.
    pub wanted_biome: Vec<Option<Biome>>,
    /// Buildable area per country and habitable biome, km2.
    pub biome_km2: Vec<[u64; 5]>,
    /// Countries that share a land border, per country, in rising order.
    pub neighbours: Vec<Vec<u8>>,
    /// Postal district of a country cell: the rank of the town of its
    /// country that is reached fastest, 255 outside the countries.
    pub district: Vec<u8>,
    pub checks: Checks,
}

impl World {
    /// Fingerprint of everything the game builds on.
    pub fn checksum(&self) -> u64 {
        let mut h = crate::rng::splitmix64(self.seed ^ u64::from(self.attempt));
        let mut add = |v: u64| h = crate::rng::splitmix64(h ^ v);
        for c in 0..self.grid.cells() {
            add(self.height_dm[c] as u64
                ^ (self.biome[c] as u64) << 32
                ^ u64::from(self.country[c]) << 40);
            add(u64::from(self.district[c]) << 56
                ^ u64::from(self.flow[c])
                ^ u64::from(self.road[c]) << 40
                ^ u64::from(self.rain[c]) << 44);
        }
        for x in &self.crossings {
            add(u64::from(x.a) ^ u64::from(x.b) << 32 ^ u64::from(x.road) << 63);
        }
        for city in &self.cities {
            add(u64::from(city.cell) ^ u64::from(city.country) << 32 ^ u64::from(city.port) << 40);
        }
        h
    }
}

pub const NO_COUNTRY: u8 = 255;
const RIVER_FLOW: u32 = 20_000;
const ARID_RAIN: u16 = 60;

/// Attempts that run side by side; each holds a whole planet while it runs.
const PARALLEL_ATTEMPTS: u32 = 2;

/// Generates the first valid world for a seed; after `max_attempts` the best
/// attempt so far is returned with its failed checks.
///
/// Attempts run in parallel in groups and the lowest valid attempt number
/// wins, so the result does not depend on the number of cores.
pub fn generate(seed: u64, params: &Params, max_attempts: u32) -> World {
    let max = max_attempts.max(1);
    let accepted =
        |w: &World| w.checks.valid() || (!params.strict && w.checks.every_country_has_cities);
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get() as u32)
        .min(PARALLEL_ATTEMPTS);
    let mut first = 0;
    while first < max {
        let group = threads.min(max - first);
        let found = if group == 1 {
            build_attempt(seed, first, params, true).filter(|w| accepted(w))
        } else {
            std::thread::scope(|scope| {
                let runs: Vec<_> = (first..first + group)
                    .map(|attempt| scope.spawn(move || build_attempt(seed, attempt, params, true)))
                    .collect();
                let worlds: Vec<Option<World>> = runs
                    .into_iter()
                    .map(|r| r.join().expect("planet attempt"))
                    .collect();
                worlds.into_iter().flatten().find(|w| accepted(w))
            })
        };
        if let Some(w) = found {
            return w;
        }
        first += group;
    }
    attempt_world(seed, max - 1, params)
}

/// One attempt in full, valid or not.
pub fn attempt_world(seed: u64, attempt: u32, p: &Params) -> World {
    build_attempt(seed, attempt, p, false).expect("a full attempt always ends")
}

fn fall(d: u32, width: u32) -> i64 {
    if d >= width {
        return 0;
    }
    let t = i64::from(width - d) * 1024 / i64::from(width);
    (t * t) >> 10
}

/// With `give_up_early` an attempt of a strict planet stops as soon as a
/// check that can no longer be met has failed.
fn build_attempt(seed: u64, attempt: u32, p: &Params, give_up_early: bool) -> Option<World> {
    let grid = Grid::new(p.cells, p.radius_m);
    let cells = grid.cells();
    let s = seed ^ (u64::from(attempt) << 48);
    let salt = |k: u64| crate::rng::splitmix64(s ^ k.wrapping_mul(0x9E37_79B9));

    // 1 Plates.
    let mut rng = Rng::stream(s, 1);
    let mut seeds: Vec<u32> = Vec::new();
    let mut min_chord = UNIT * 62 / 100;
    let mut tries = 0;
    while seeds.len() < p.plates {
        let c = rng.below(cells as u64) as u32;
        if seeds
            .iter()
            .all(|&o| length(sub(grid.dirs[c as usize], grid.dirs[o as usize])) > min_chord)
        {
            seeds.push(c);
        }
        tries += 1;
        if tries % 400 == 0 {
            min_chord = min_chord * 9 / 10;
        }
    }
    let mut plate = vec![u8::MAX; cells];
    {
        let mut cost = vec![u32::MAX; cells];
        let mut step = vec![0u32; cells];
        let plate_salt = salt(11);
        let mut heap = BinaryHeap::new();
        for (i, &c) in seeds.iter().enumerate() {
            cost[c as usize] = 0;
            heap.push(Reverse((0u32, c, i as u8)));
        }
        while let Some(Reverse((d, c, pl))) = heap.pop() {
            if plate[c as usize] != u8::MAX {
                continue;
            }
            plate[c as usize] = pl;
            for k in [0, 2, 4, 6] {
                let n = grid.nbr[c as usize][k];
                if plate[n as usize] != u8::MAX {
                    continue;
                }
                // The cost of entering a cell is the same from every side.
                if step[n as usize] == 0 {
                    let dir = grid.dirs[n as usize];
                    step[n as usize] = 40 + (((fbm(plate_salt, dir, 3, 4) + 1024) * 5) >> 3) as u32;
                }
                let nd = d + step[n as usize];
                if nd < cost[n as usize] {
                    cost[n as usize] = nd;
                    heap.push(Reverse((nd, n, pl)));
                }
            }
        }
    }
    let mut plate_area = vec![0u64; p.plates];
    for c in 0..cells {
        plate_area[plate[c] as usize] += u64::from(grid.area[c]);
    }
    let total_area: u64 = plate_area.iter().sum();
    let mut adj = vec![vec![false; p.plates]; p.plates];
    for c in 0..cells {
        for k in [0, 2] {
            let n = grid.nbr[c][k] as usize;
            adj[plate[c] as usize][plate[n] as usize] = true;
            adj[plate[n] as usize][plate[c] as usize] = true;
        }
    }
    let mut order: Vec<usize> = (0..p.plates).collect();
    rng.shuffle(&mut order);
    // Three cores that do not touch: one near the equator, one far from it
    // and a small one for an island country. Neighbours then join the first
    // two until there is enough continent for the land share.
    let lat = |i: usize| ((grid.dirs[seeds[i] as usize][2] * 1000) >> 20).abs();
    let mut core: Vec<Option<u8>> = vec![None; p.plates];
    let free = |core: &[Option<u8>], i: usize, own: u8| {
        core[i].is_none()
            && (0..p.plates).all(|j| !adj[i][j] || i == j || core[j].is_none_or(|g| g == own))
    };
    let wishes: [&dyn Fn(usize) -> bool; 3] =
        [&|i| lat(i) < 350, &|i| (450..800).contains(&lat(i)), &|i| {
            lat(i) < 800
        }];
    for (g, wish) in wishes.iter().enumerate() {
        let found = order
            .iter()
            .copied()
            .find(|&i| wish(i) && free(&core, i, g as u8))
            .or_else(|| order.iter().copied().find(|&i| free(&core, i, g as u8)));
        if let Some(i) = found {
            core[i] = Some(g as u8);
        }
    }
    let want_area = total_area * u64::from(p.land_permille) * 15 / 10_000;
    let cont_area = |core: &[Option<u8>]| {
        (0..p.plates)
            .filter(|&i| core[i].is_some())
            .map(|i| plate_area[i])
            .sum::<u64>()
    };
    'grow: while cont_area(&core) < want_area {
        for &i in &order {
            for g in 0..2u8 {
                if free(&core, i, g) && (0..p.plates).any(|j| adj[i][j] && core[j] == Some(g)) {
                    core[i] = Some(g);
                    continue 'grow;
                }
            }
        }
        break;
    }
    let continental: Vec<bool> = core.iter().map(Option::is_some).collect();
    // Each plate turns around its own axis through the planet's centre.
    let spin: Vec<(V3, i64)> = (0..p.plates)
        .map(|_| {
            let axis = grid.dirs[rng.below(cells as u64) as usize];
            let speed = rng.range(400, 1000) * if rng.below(2) == 0 { 1 } else { -1 };
            (axis, speed)
        })
        .collect();
    let velocity = |pl: u8, at: V3| -> V3 {
        let (axis, speed) = spin[pl as usize];
        let v = cross(axis, at);
        [
            (v[0] >> 20) * speed / 1000,
            (v[1] >> 20) * speed / 1000,
            (v[2] >> 20) * speed / 1000,
        ]
    };

    // 2 Heights: uplift at the plate borders, falling off with distance.
    let mut press = vec![0i32; cells]; // per mille, positive = plates collide
    let mut other_cont = vec![false; cells];
    let mut dist = vec![u32::MAX; cells];
    let mut source = vec![NONE; cells];
    let mut queue = VecDeque::new();
    for c in 0..cells {
        let at = grid.dirs[c];
        let mut best = 0i64;
        let mut found = false;
        for k in [0, 2, 4, 6] {
            let n = grid.nbr[c][k] as usize;
            if plate[n] == plate[c] {
                continue;
            }
            let rel = sub(velocity(plate[c], at), velocity(plate[n], at));
            let d = sub(grid.dirs[n], at);
            let conv = dot(rel, d) / length(d).max(1) * 500 / UNIT;
            if !found || conv.abs() > best.abs() {
                best = conv;
                other_cont[c] = continental[plate[n] as usize];
            }
            found = true;
        }
        if found {
            press[c] = best.clamp(-1000, 1000) as i32;
            dist[c] = 0;
            source[c] = c as u32;
            queue.push_back(c as u32);
        }
    }
    // Even the pressure out along each border, or every border cell would
    // send its own streak inland.
    for _ in 0..8 {
        let old = press.clone();
        for &c in &queue {
            let c = c as usize;
            let (mut sum, mut cnt) = (i64::from(old[c]), 1);
            for k in 0..8 {
                let n = grid.nbr[c][k];
                if n != NONE && dist[n as usize] == 0 && plate[n as usize] == plate[c] {
                    sum += i64::from(old[n as usize]);
                    cnt += 1;
                }
            }
            press[c] = (sum / cnt) as i32;
        }
    }
    while let Some(c) = queue.pop_front() {
        let d = dist[c as usize];
        if d >= 40 {
            continue;
        }
        for k in 0..8 {
            let n = grid.nbr[c as usize][k];
            if n != NONE && dist[n as usize] == u32::MAX && plate[n as usize] == plate[c as usize] {
                dist[n as usize] = d + 1;
                source[n as usize] = source[c as usize];
                queue.push_back(n);
            }
        }
    }
    let coarse: Vec<(i32, i32)> = (0..cells)
        .map(|c| {
            let at = grid.dirs[c];
            let cont = continental[plate[c] as usize];
            let mut h = if cont {
                3500 + fbm(salt(21), at, 3, 5) * 7000 / 1024
            } else {
                -18_000 + fbm(salt(22), at, 4, 4) * 5000 / 1024
            };
            let mut lift = 0;
            if cont && source[c] != NONE && !other_cont[source[c] as usize] {
                // Shelf: the continent sinks towards the ocean plate.
                let m = (i64::from(dist[c]) * 40 + fbm(salt(25), at, 7, 3) * 12 * 64 / 1024)
                    .clamp(0, 16 * 64);
                let t = m * m * (3 * 1024 - 2 * m) / (1024 * 1024);
                h = -9000 + (h + 9000) * t / 1024;
            }
            if source[c] != NONE {
                let src = source[c] as usize;
                let (conv, oc, d) = (i64::from(press[src]), other_cont[src], dist[c]);
                let rough = 600 + value3(salt(23), at, 9) * 400 / 1024;
                if conv > 0 {
                    match (cont, oc) {
                        (true, true) => lift = conv * 30 * fall(d, 34) / 1024 * rough / 1000,
                        (true, false) => lift = conv * 22 * fall(d, 20) / 1024 * rough / 1000,
                        (false, true) => h -= conv * 9 * fall(d, 8) / 1024,
                        (false, false) => lift = conv * 26 * fall(d, 5) / 1024 * rough / 1000,
                    }
                } else if cont && oc {
                    h += conv * 6 * fall(d, 10) / 1024;
                } else if !cont && !oc {
                    h -= conv * 7 * fall(d, 12) / 1024;
                }
            }
            ((h + lift) as i32, lift as i32)
        })
        .collect();
    // Blur the steps of the distance field away, then add the fine relief,
    // rougher where the ground was lifted.
    let mut height: Vec<i32> = coarse.iter().map(|c| c.0).collect();
    let mut lifted: Vec<i32> = coarse.iter().map(|c| c.1).collect();
    for field in [&mut height, &mut lifted] {
        for _ in 0..3 {
            let old = field.clone();
            for c in 0..cells {
                let (mut sum, mut cnt) = (i64::from(old[c]) * 2, 2);
                for k in 0..8 {
                    let n = grid.nbr[c][k];
                    if n != NONE {
                        sum += i64::from(old[n as usize]);
                        cnt += 1;
                    }
                }
                field[c] = (sum / cnt) as i32;
            }
        }
    }
    for c in 0..cells {
        height[c] +=
            (fbm(salt(24), grid.dirs[c], 28, 4) * i64::from(lifted[c] / 3 + 600) / 1024) as i32;
    }
    // Volcano islands.
    for _ in 0..rng.range(2, 5) {
        let c = rng.below(cells as u64) as u32;
        if continental[plate[c as usize] as usize] {
            continue;
        }
        for (n, d) in ring(&grid, c, 7) {
            height[n as usize] += (26_000 * fall(d, 8) / 1024) as i32;
        }
    }
    // Sea level so that the land share is exact; peaks capped.
    let mut sorted = height.clone();
    sorted.sort_unstable();
    let sea = sorted[cells * (1000 - p.land_permille as usize) / 1000];
    let top = (sorted[cells - 1] - sea).max(1);
    for h in &mut height {
        *h -= sea;
        if *h > 0 && top > p.peak_dm {
            *h = (i64::from(*h) * i64::from(p.peak_dm) / i64::from(top)) as i32;
        }
        // Most land lies low: coastal plains, with the heights above them.
        if *h > 0 {
            *h = (i64::from(*h) * i64::from(*h) / (i64::from(*h) + 2500)) as i32;
        }
        if *h == 0 {
            *h = -1;
        }
    }

    // The sea floor keeps no trace of the plate geometry.
    for _ in 0..3 {
        let old = height.clone();
        for c in 0..cells {
            if old[c] >= 0 {
                continue;
            }
            let (mut sum, mut cnt) = (i64::from(old[c]), 1);
            for k in 0..8 {
                let n = grid.nbr[c][k];
                if n != NONE && old[n as usize] < 0 {
                    sum += i64::from(old[n as usize]);
                    cnt += 1;
                }
            }
            height[c] = (sum / cnt) as i32;
        }
    }

    // 3 Climate: wind belts, then moisture carried from the sea over land.
    let sin_lat: Vec<i64> = grid.dirs.iter().map(|d| (d[2] * 1000) >> 20).collect();
    let upwind: Vec<[u32; 2]> = (0..cells)
        .map(|c| {
            let at = grid.dirs[c];
            let east = normalize([-at[1], at[0], 0]);
            let north = normalize(cross(at, east).map(|v| v >> 10));
            let a = sin_lat[c].abs();
            let to_pole = if at[2] >= 0 { 1 } else { -1 };
            // Trade winds blow west and towards the equator, westerlies east
            // and towards the pole, polar winds west and towards the equator.
            let (e, n) = if a < 500 {
                (-1, -to_pole)
            } else if a < 866 {
                (1, to_pole)
            } else {
                (-1, -to_pole)
            };
            let wind: V3 = std::array::from_fn(|k| east[k] * e * 3 + north[k] * n);
            let mut best = [(i64::MIN, NONE); 2];
            for k in 0..8 {
                let m = grid.nbr[c][k];
                if m == NONE {
                    continue;
                }
                let d = sub(grid.dirs[m as usize], at);
                let score = -dot(d, wind) / length(d).max(1);
                if score > best[0].0 {
                    best = [(score, m), best[0]];
                } else if score > best[1].0 {
                    best[1] = (score, m);
                }
            }
            [best[0].1, best[1].1]
        })
        .collect();
    let temp_of = |c: usize, h: i32| -> i16 {
        let sl = sin_lat[c];
        (280 - 400 * sl * sl / 1_000_000 - i64::from(h.max(0)) * 65 / 10_000) as i16
    };
    let mut temp: Vec<i16> = (0..cells).map(|c| temp_of(c, height[c])).collect();
    let rain = rainfall(&grid, &height, &temp, &sin_lat, &upwind);

    // 4 Water and erosion.
    let mut flow = vec![0u32; cells];
    let mut downhill = vec![NONE; cells];
    for round in 0..=p.erosion_rounds {
        let filled = fill_sinks(&grid, &height);
        let mut land: Vec<u32> = (0..cells as u32)
            .filter(|&c| height[c as usize] > 0)
            .collect();
        land.sort_unstable_by_key(|&c| (Reverse(filled[c as usize]), c));
        for &c in &land {
            let mut best = (filled[c as usize], NONE);
            for k in 0..8 {
                let n = grid.nbr[c as usize][k];
                if n != NONE && filled[n as usize] < best.0 {
                    best = (filled[n as usize], n);
                }
            }
            downhill[c as usize] = best.1;
        }
        flow.iter_mut()
            .zip(&rain)
            .for_each(|(f, &r)| *f = u32::from(r));
        for &c in &land {
            let d = downhill[c as usize];
            if d != NONE && height[d as usize] > 0 {
                flow[d as usize] += flow[c as usize];
            }
        }
        if round == p.erosion_rounds {
            break;
        }
        // Downstream cells first, so a cell never drops below its outlet.
        let mut next = filled.clone();
        for &c in land.iter().rev() {
            let d = downhill[c as usize];
            if d == NONE {
                continue;
            }
            let base = if height[d as usize] > 0 {
                next[d as usize]
            } else {
                0
            };
            let slope = i64::from(filled[c as usize] - filled[d as usize]);
            let cut = i64::from(flow[c as usize]).isqrt() * slope / 420;
            next[c as usize] =
                (i64::from(filled[c as usize]) - cut).max(i64::from(base) + 1) as i32;
        }
        // Sinks keep their floor, so lakes survive the erosion.
        for &c in &land {
            height[c as usize] = height[c as usize].min(next[c as usize]);
        }
    }
    // Erosion wears the peaks down; bring the highest one back up.
    let top = i64::from(*height.iter().max().expect("cells")).max(1);
    let peak = i64::from(p.peak_dm) * rng.range(700, 1000) / 1000;
    for h in &mut height {
        if *h > 0 {
            // The higher the ground, the more it grows; plains stay low.
            let x = i64::from(*h);
            *h = (x + x * x / top * (peak - top) / top).max(1) as i32;
        }
    }
    // Lakes: deep sinks in wet places stay as water, the rest is filled.
    let filled = fill_sinks(&grid, &height);
    let mut surface = height.clone();
    let mut lake = vec![false; cells];
    let mut seen = vec![false; cells];
    for c in 0..cells {
        if seen[c] || height[c] <= 0 || filled[c] - height[c] <= 30 {
            continue;
        }
        let mut group = vec![c as u32];
        seen[c] = true;
        let mut i = 0;
        while i < group.len() {
            let g = group[i] as usize;
            i += 1;
            for k in [0, 2, 4, 6] {
                let n = grid.nbr[g][k] as usize;
                if !seen[n] && height[n] > 0 && filled[n] - height[n] > 30 {
                    seen[n] = true;
                    group.push(n as u32);
                }
            }
        }
        let wet = group
            .iter()
            .map(|&g| u64::from(rain[g as usize]))
            .sum::<u64>()
            / group.len() as u64;
        for &g in &group {
            let g = g as usize;
            if group.len() >= 5 && wet >= 110 {
                lake[g] = true;
                surface[g] = filled[g];
            } else {
                height[g] = filled[g];
                surface[g] = filled[g];
            }
        }
    }
    // Water that does not reach the largest sea is an inland sea: a lake.
    {
        let water = label_land(&grid, &|c| height[c] <= 0);
        let mut size = vec![0u32; cells];
        for c in 0..cells {
            if water[c] != NONE {
                size[water[c] as usize] += 1;
            }
        }
        let main = (0..cells)
            .max_by_key(|&i| (size[i], Reverse(i)))
            .expect("cells") as u32;
        for c in 0..cells {
            if water[c] != NONE && water[c] != main {
                lake[c] = true;
            }
        }
    }
    for c in 0..cells {
        temp[c] = temp_of(c, height[c]);
    }
    let river: Vec<bool> = (0..cells)
        .map(|c| height[c] > 0 && !lake[c] && flow[c] >= RIVER_FLOW)
        .collect();

    // Biomes from temperature, rain and height.
    let biome: Vec<Biome> = (0..cells)
        .map(|c| {
            let (t, h) = (i32::from(temp[c]), height[c]);
            if lake[c] {
                return Biome::Lake;
            }
            if h <= 0 {
                return Biome::Ocean;
            }
            let sea_level_t = t + h * 65 / 10_000;
            if t < -80 {
                Biome::Ice
            } else if h > 6500 + 25 * sea_level_t {
                Biome::Alpine
            } else if t < 50 {
                Biome::Boreal
            } else if i64::from(rain[c]) + fbm(salt(31), grid.dirs[c], 14, 3) * 30 / 1024
                < i64::from(ARID_RAIN)
            {
                Biome::Arid
            } else if t > 190 {
                Biome::Tropical
            } else {
                Biome::Temperate
            }
        })
        .collect();

    // 5 Countries and cities.
    let is_land = |c: usize| height[c] > 0 && !lake[c];
    let mut coast = vec![false; cells];
    let mut slope = vec![0i32; cells];
    for c in 0..cells {
        if !is_land(c) {
            continue;
        }
        for k in 0..8 {
            let n = grid.nbr[c][k];
            if n == NONE {
                continue;
            }
            if height[n as usize] <= 0 && !lake[n as usize] {
                coast[c] = true;
            } else {
                slope[c] = slope[c].max((surface[n as usize] - surface[c]).abs());
            }
        }
    }
    let raw_suit: Vec<u16> = (0..cells)
        .map(|c| {
            if !is_land(c) {
                return 0;
            }
            let climate = match biome[c] {
                Biome::Temperate => 1000,
                Biome::Tropical => 820,
                Biome::Boreal => 700,
                Biome::Arid => 600,
                Biome::Alpine => 600,
                _ => 0,
            };
            // Mean slope of a cell of about a kilometre; towns find a
            // valley floor up to roughly 15 per cent.
            let flat = (1000 - i64::from(slope[c]) * 1000 / 1400).max(0);
            let high = (1000 - i64::from((height[c] - 12_000).max(0)) / 8).max(0);
            // Towns avoid lasting frost.
            let mild = ((i64::from(temp[c]) + 60) * 10).clamp(0, 1000);
            (climate * flat / 1000 * high / 1000 * mild / 1000) as u16
        })
        .collect();
    let mut suit = raw_suit.clone();
    for c in 0..cells {
        if raw_suit[c] == 0 {
            continue;
        }
        let (mut sum, mut cnt, mut water) = (u32::from(raw_suit[c]), 1, coast[c] || river[c]);
        for k in 0..8 {
            let n = grid.nbr[c][k];
            if n != NONE {
                sum += u32::from(raw_suit[n as usize]);
                cnt += 1;
                water |= river[n as usize] || coast[n as usize];
            }
        }
        suit[c] = (sum / cnt * if water { 13 } else { 10 } / 13) as u16;
    }
    let buildable = |c: usize| raw_suit[c] >= 250;

    // Towns stand between the seams of the building grid and off the ice:
    // no town centre in a strip along a seam. Latitude is the height over
    // the equator, so the strips are ranges of z.
    let build_grid = PlanetGrid::new(p.grid);
    {
        let row_dm = build_grid.row_dm();
        let clear_dm = (p.seam_clearance_m * 10) as i32;
        let top = build_grid.rows().1 * row_dm - 1;
        let z_at = |y_dm: i32| {
            build_grid.point_mm(
                GridPos {
                    x_dm: 0,
                    y_dm: y_dm.clamp(-top, top),
                },
                0,
            )[2]
        };
        let radius_mm = i64::from(p.grid.radius_m) * 1000;
        let seams = build_grid.seams();
        let strips: Vec<(i64, i64)> = seams
            .iter()
            .enumerate()
            .map(|(k, &row)| {
                let y = row * row_dm;
                // The outermost seams are the edges of the ice caps.
                let lo = if k == 0 { -top } else { y - clear_dm };
                let hi = if k + 1 == seams.len() {
                    top
                } else {
                    y + clear_dm
                };
                (z_at(lo), z_at(hi))
            })
            .collect();
        for c in 0..cells {
            if suit[c] == 0 {
                continue;
            }
            let z = grid.dirs[c][2] * radius_mm / UNIT;
            if strips.iter().any(|&(lo, hi)| (lo..=hi).contains(&z)) {
                suit[c] = 0;
            }
        }
    }
    let origin_of =
        |c: u32| build_grid.snap(build_grid.locate_mm(grid.dirs[c as usize]), Step::Large);

    let landmass = label_land(&grid, &|c| height[c] > 0);
    // Steps over land to the nearest sea shore a harbour can stand on.
    let mut coast_dist = vec![u32::MAX; cells];
    {
        let mut queue: VecDeque<u32> = (0..cells as u32)
            .filter(|&c| coast[c as usize] && suit[c as usize] > 0)
            .collect();
        for &c in &queue {
            coast_dist[c as usize] = 0;
        }
        while let Some(c) = queue.pop_front() {
            for k in [0, 2, 4, 6] {
                let n = grid.nbr[c as usize][k] as usize;
                if is_land(n) && coast_dist[n] == u32::MAX {
                    coast_dist[n] = coast_dist[c as usize] + 1;
                    queue.push_back(n as u32);
                }
            }
        }
    }
    let build_total: u64 = (0..cells)
        .filter(|&c| buildable(c))
        .map(|c| u64::from(grid.area[c]))
        .sum();

    // Capitals: the rarest biome picks first, the last country takes the
    // best place left.
    let reach = (p.capital_region_m * grid.n as i64 / (p.radius_m * 157 / 100)).max(3) as u32;
    let mut biome_area = [0u64; 5];
    for c in 0..cells {
        if buildable(c)
            && let Some(i) = HABITABLE.iter().position(|&b| b == biome[c])
        {
            biome_area[i] += u64::from(grid.area[c]);
        }
    }
    let mut pick: Vec<Option<Biome>> = {
        let mut idx: Vec<usize> = (0..5).collect();
        idx.sort_by_key(|&i| (biome_area[i], i));
        idx.into_iter().map(|i| Some(HABITABLE[i])).collect()
    };
    while pick.len() < p.countries {
        pick.push(None);
    }
    pick.truncate(p.countries);
    let mut cities: Vec<City> = Vec::new();
    // Candidate sites: the best cell of each block of the grid.
    let block = (grid.n / 16).max(2);
    let mut sites: Vec<u32> = Vec::new();
    for f in 0..6 {
        for by in (0..grid.n).step_by(block) {
            for bx in (0..grid.n).step_by(block) {
                // The best cell of each biome in the block.
                let mut best = [(0u16, NONE); 5];
                for y in by..by + block {
                    for x in bx..bx + block {
                        let c = f * grid.n * grid.n + y * grid.n + x;
                        if let Some(i) = HABITABLE.iter().position(|&b| b == biome[c])
                            && suit[c] > best[i].0
                        {
                            best[i] = (suit[c], c as u32);
                        }
                    }
                }
                sites.extend(
                    best.iter()
                        .filter(|b| b.1 != NONE && b.0 >= 250)
                        .map(|b| b.1),
                );
            }
        }
    }
    // How much buildable land of each biome lies around a site.
    let mut seen = vec![u32::MAX; cells];
    let mut near: Vec<(u32, u32)> = Vec::new();
    let around: Vec<[u32; 7]> = sites
        .iter()
        .map(|&site| {
            let mut a = [0u32; 7];
            ring_into(&grid, site, reach, &mut seen, &mut near);
            for &(n, _) in &near {
                let n = n as usize;
                if buildable(n) && landmass[n] == landmass[site as usize] {
                    a[5] += grid.area[n] / 16;
                    if let Some(i) = HABITABLE.iter().position(|&b| b == biome[n]) {
                        a[i] += grid.area[n] / 16;
                    }
                }
            }
            // The sea is at most about 45 km away.
            a[6] = u32::from(
                coast_dist[site as usize]
                    <= (p.coast_reach_m * grid.n as i64 / (p.radius_m * 157 / 100)) as u32,
            );
            a
        })
        .collect();
    let mut mass_build = vec![0u64; cells];
    for c in 0..cells {
        if buildable(c) {
            mass_build[landmass[c] as usize] += u64::from(grid.area[c]);
        }
    }
    // Countries stay smaller than a climate belt is wide; the rest is
    // wilderness.
    let target = (build_total * 13 / 20 / p.countries as u64).min(p.country_area_km2 * 1000);
    let mut used: Vec<u32> = Vec::new(); // land mass of each capital
    let mut want: Vec<Option<Biome>> = Vec::new();
    for (ci, wanted) in pick.iter().enumerate() {
        let last = ci + 1 == p.countries;
        let mut found = NONE;
        for (wish, spacing) in [(*wanted, 100), (None, 100), (None, 75), (None, 50)] {
            let mut best = 0u64;
            for (si, &site) in sites.iter().enumerate() {
                let mass = landmass[site as usize];
                let count = |m: u32| used.iter().filter(|&&u| u == m).count();
                // Two or three land masses carry countries; in the end one
                // has a single country and one has several.
                let a = &around[si];
                if count(mass) == 0 {
                    let mut all = used.clone();
                    all.sort_unstable();
                    all.dedup();
                    if all.len() >= 3 || mass_build[mass as usize] < target / 2 {
                        continue;
                    }
                }
                if last && p.strict {
                    let mut all = used.clone();
                    all.push(mass);
                    let single = all
                        .iter()
                        .any(|&m| all.iter().filter(|&&u| u == m).count() == 1);
                    let several = all
                        .iter()
                        .any(|&m| all.iter().filter(|&&u| u == m).count() > 1);
                    if !single || !several {
                        continue;
                    }
                }
                if a[6] == 0
                    || cities
                        .iter()
                        .any(|o| grid.dist_m(o.cell, site) < p.capital_spacing_m * spacing / 100)
                {
                    continue;
                }
                let score = match wish {
                    Some(b) => {
                        let i = HABITABLE.iter().position(|x| *x == b).expect("habitable");
                        // The wanted biome must lead around the capital.
                        // The biome shapes the surroundings of the capital:
                        // a quarter of the buildable land, 150 km2 or more.
                        if biome[site as usize] != b
                            || a[i] * 4 < a[5]
                            || a[i] < p.lead_biome_km2 * 1000 / 16
                        {
                            0
                        } else {
                            u64::from(a[i]) * u64::from(suit[site as usize])
                        }
                    }
                    None => u64::from(a[5]) * u64::from(suit[site as usize]),
                };
                if score > best {
                    best = score;
                    found = site;
                }
            }
            if found != NONE {
                // A free country leads with the biome it was founded in.
                want.push(wish.or(Some(biome[found as usize])));
                break;
            }
        }
        if found != NONE {
            used.push(landmass[found as usize]);
            cities.push(City {
                cell: found,
                origin: origin_of(found),
                country: ci as u8,
                capital: true,
                port: false,
                share_permille: 0,
            });
        } else {
            want.push(None);
        }
    }

    // The capitals settle the land masses with countries: an attempt that fails these checks is not worth finishing.
    if give_up_early && p.strict {
        let mut masses = used.clone();
        let single = masses
            .iter()
            .any(|&m| masses.iter().filter(|&&u| u == m).count() == 1);
        masses.sort_unstable();
        masses.dedup();
        if cities.len() < p.countries || !(2..=3).contains(&masses.len()) || !single {
            return None;
        }
    }

    // Borders: all countries grow at once; steep ground, big rivers and
    // water cost extra, so borders settle on ridges, rivers and coasts.
    let mut country = vec![NO_COUNTRY; cells];
    let mut owned = vec![0u64; p.countries];
    {
        let mut heap = BinaryHeap::new();
        // A country first takes the biome it was founded in; other ground
        // follows from `OWN_FIRST` on.
        const OWN_FIRST: u32 = 12_000;
        for city in &cities {
            heap.push(Reverse((0u32, city.cell, city.country)));
            // A corridor to the nearest shore, so every country has a coast.
            let mut c = city.cell as usize;
            while coast_dist[c] > 0 && coast_dist[c] != u32::MAX {
                let Some(&n) = grid.nbr[c]
                    .iter()
                    .step_by(2)
                    .find(|&&n| coast_dist[n as usize] < coast_dist[c])
                else {
                    break;
                };
                c = n as usize;
                heap.push(Reverse((1u32, n, city.country)));
            }
        }
        let mut done = vec![false; cells];
        while let Some(Reverse((d, c, st))) = heap.pop() {
            let cu = c as usize;
            if done[cu] || owned[st as usize] >= target {
                continue;
            }
            done[cu] = true;
            if is_land(cu) && biome[cu] != Biome::Ice {
                country[cu] = st;
                if buildable(cu) {
                    owned[st as usize] += u64::from(grid.area[cu]);
                }
            }
            for k in [0, 2, 4, 6] {
                let n = grid.nbr[cu][k] as usize;
                if done[n] {
                    continue;
                }
                let step = if !is_land(n) {
                    900 + OWN_FIRST.saturating_sub(d)
                } else {
                    let base = 100
                        + (surface[n] - surface[cu]).unsigned_abs() / 3
                        + if flow[n] >= RIVER_FLOW * 6 && !river[cu] {
                            500
                        } else {
                            0
                        }
                        + if biome[n] == Biome::Ice { 600 } else { 0 };
                    if want[st as usize] == Some(biome[n]) {
                        base / 2
                    } else {
                        base + OWN_FIRST.saturating_sub(d)
                    }
                };
                let nd = d + step;
                if nd < OWN_FIRST + 40_000 {
                    heap.push(Reverse((nd, n as u32, st)));
                }
            }
        }
    }

    // No exclaves: on each land mass a country keeps its largest piece,
    // the rest goes back to the wilderness.
    {
        let mut piece = vec![NONE; cells];
        let mut sizes: Vec<(u8, u32, u64)> = Vec::new(); // country, land mass, area
        let mut stack = Vec::new();
        for start in 0..cells {
            if country[start] == NO_COUNTRY || piece[start] != NONE {
                continue;
            }
            let id = sizes.len() as u32;
            let mut area = 0u64;
            piece[start] = id;
            stack.push(start);
            while let Some(c) = stack.pop() {
                area += u64::from(grid.area[c]);
                for k in [0, 2, 4, 6] {
                    let n = grid.nbr[c][k] as usize;
                    if country[n] == country[start] && piece[n] == NONE {
                        piece[n] = id;
                        stack.push(n);
                    }
                }
            }
            sizes.push((country[start], landmass[start], area));
        }
        // A piece with the capital always stays.
        let mut keep = vec![false; sizes.len()];
        for city in &cities {
            let id = piece[city.cell as usize];
            if id != NONE {
                keep[id as usize] = true;
            }
        }
        // Elsewhere the largest piece of a country on a land mass stays.
        let mut settled: HashSet<(u8, u32)> = (0..sizes.len())
            .filter(|&i| keep[i])
            .map(|i| (sizes[i].0, sizes[i].1))
            .collect();
        let mut by_size: Vec<usize> = (0..sizes.len()).collect();
        by_size.sort_by_key(|&i| (Reverse(sizes[i].2), i));
        for i in by_size {
            if settled.insert((sizes[i].0, sizes[i].1)) {
                keep[i] = true;
            }
        }
        for c in 0..cells {
            if piece[c] != NONE && !keep[piece[c] as usize] {
                country[c] = NO_COUNTRY;
            }
        }
    }
    // Steps to the nearest cell of another country.
    let mut border_dist = vec![u32::MAX; cells];
    {
        let mut queue: VecDeque<u32> = VecDeque::new();
        for c in 0..cells {
            if country[c] == NO_COUNTRY {
                continue;
            }
            let at_border = [0, 2, 4, 6].iter().any(|&k| {
                let n = grid.nbr[c][k] as usize;
                country[n] != NO_COUNTRY && country[n] != country[c]
            });
            if at_border {
                border_dist[c] = 0;
                queue.push_back(c as u32);
            }
        }
        while let Some(c) = queue.pop_front() {
            for k in [0, 2, 4, 6] {
                let n = grid.nbr[c as usize][k] as usize;
                if border_dist[n] == u32::MAX {
                    border_dist[n] = border_dist[c as usize] + 1;
                    queue.push_back(n as u32);
                }
            }
        }
    }
    // Width of a cell on the equator of a face: a quarter circle per edge.
    let clear_steps = (p.border_clearance_m * grid.n as i64 * 100 / (p.radius_m * 157)) as u32;

    // Further cities: best place 30 to 70 km from the towns already there.
    let near_sea = |c: u32| {
        ring(&grid, c, 3)
            .iter()
            .any(|&(n, _)| biome[n as usize] == Biome::Ocean)
    };
    for st in 0..p.countries as u8 {
        if !cities.iter().any(|c| c.country == st) {
            continue;
        }
        for _ in 1..p.cities_per_country {
            // The harbour town comes first, while the coast is still free.
            let no_port = !cities.iter().any(|c| c.country == st && near_sea(c.cell));
            let mut best = (0u32, NONE);
            for relax in 0..3 {
                let need_port = no_port && relax < 2;
                for c in 0..cells as u32 {
                    let cu = c as usize;
                    let fits = if need_port {
                        coast[cu] && suit[cu] > 0
                    } else {
                        buildable(cu)
                    };
                    if country[cu] != st || !fits || border_dist[cu] < clear_steps {
                        continue;
                    }
                    let home = want[st as usize] == Some(biome[cu]);
                    let score = u32::from(suit[cu])
                        * if coast[cu] { 12 } else { 10 }
                        * if home { 3 } else { 2 };
                    if score <= best.0 {
                        continue;
                    }
                    let mut own_near = false;
                    let mut free = true;
                    for o in &cities {
                        let d = grid.dist_m(o.cell, c);
                        free &= d
                            >= if need_port {
                                p.city_spacing_m.0 / 3
                            } else {
                                p.city_spacing_m.0
                            };
                        own_near |= o.country == st && d <= p.city_spacing_m.1;
                    }
                    if !free || (relax == 0 && !own_near) || (relax == 2 && no_port && !own_near) {
                        continue;
                    }
                    best = (score, c);
                }
                if best.1 != NONE {
                    break;
                }
            }
            if best.1 != NONE {
                cities.push(City {
                    cell: best.1,
                    origin: origin_of(best.1),
                    country: st,
                    capital: false,
                    port: false,
                    share_permille: 0,
                });
            }
        }
    }
    cities.sort_by_key(|c| (c.country, !c.capital));
    // Population by rank; every country has the same total.
    for st in 0..p.countries as u8 {
        let own: Vec<usize> = (0..cities.len())
            .filter(|&i| cities[i].country == st)
            .collect();
        let weights: Vec<u32> = (0..own.len()).map(|r| 1000 / (r as u32 + 1)).collect();
        let sum: u32 = weights.iter().sum::<u32>().max(1);
        for (r, &i) in own.iter().enumerate() {
            cities[i].share_permille = weights[r] * 1000 / sum;
            cities[i].port = near_sea(cities[i].cell);
        }
    }

    // Border crossings: a few fixed places per land border, where the way
    // between the nearest towns of both sides is short and the ground easy.
    let mut crossings: Vec<Crossing> = Vec::new();
    {
        let nearest_town = |c: u32, st: u8| {
            cities
                .iter()
                .filter(|t| t.country == st)
                .map(|t| grid.dist_m(t.cell, c))
                .min()
                .unwrap_or(i64::MAX / 4)
        };
        let mut edges: Vec<(u8, u8, u32, u32)> = Vec::new();
        for c in 0..cells {
            for k in [0, 2] {
                let n = grid.nbr[c][k] as usize;
                let (a, b) = (country[c], country[n]);
                if a == NO_COUNTRY || b == NO_COUNTRY || a == b {
                    continue;
                }
                if a < b {
                    edges.push((a, b, c as u32, n as u32));
                } else {
                    edges.push((b, a, n as u32, c as u32));
                }
            }
        }
        edges.sort_unstable();
        let edge_m = p.radius_m * 157 / 100 / grid.n as i64;
        let mut i = 0;
        while i < edges.len() {
            let mut j = i;
            while j < edges.len() && (edges[j].0, edges[j].1) == (edges[i].0, edges[i].1) {
                j += 1;
            }
            let (a, b) = (edges[i].0, edges[i].1);
            let length = (j - i) as i64 * edge_m;
            let want = ((length + p.crossing_per_border_m - 1) / p.crossing_per_border_m.max(1))
                .clamp(1, p.crossings_max.max(1) as i64) as usize;
            // Height and steps count like distance: 100 m of height as 2 km.
            let mut scored: Vec<(i64, u32, u32)> = edges[i..j]
                .iter()
                .map(|&(_, _, ca, cb)| {
                    let (ua, ub) = (ca as usize, cb as usize);
                    let ground = i64::from(surface[ua].max(surface[ub]).max(0)) * 2
                        + i64::from((surface[ua] - surface[ub]).abs()) * 20;
                    (nearest_town(ca, a) + nearest_town(cb, b) + ground, ca, cb)
                })
                .collect();
            scored.sort_unstable();
            let first = crossings.len();
            for &(_, ca, cb) in &scored {
                if crossings.len() - first >= want {
                    break;
                }
                if crossings[first..]
                    .iter()
                    .all(|x| grid.dist_m(x.a, ca) >= p.crossing_spacing_m)
                {
                    crossings.push(Crossing {
                        a: ca,
                        b: cb,
                        countries: (a, b),
                        wild: false,
                        road: false,
                    });
                }
            }
            i = j;
        }
    }
    let open: HashSet<(u32, u32)> = crossings
        .iter()
        .flat_map(|x| [(x.a, x.b), (x.b, x.a)])
        .collect();

    // 6 Roads: shortest network per land mass, then short cuts.
    let mut road = vec![false; cells];
    let mut pairs: Vec<(i64, usize, usize)> = Vec::new();
    for a in 0..cities.len() {
        for b in a + 1..cities.len() {
            if landmass[cities[a].cell as usize] == landmass[cities[b].cell as usize] {
                pairs.push((grid.dist_m(cities[a].cell, cities[b].cell), a, b));
            }
        }
    }
    pairs.sort_unstable();
    let mut group: Vec<usize> = (0..cities.len()).collect();
    fn find(g: &mut [usize], mut i: usize) -> usize {
        while g[i] != i {
            g[i] = g[g[i]];
            i = g[i];
        }
        i
    }
    let mut net: Vec<Vec<(usize, i64)>> = vec![Vec::new(); cities.len()];
    let mut links: Vec<Link> = Vec::new();
    for &(d, a, b) in &pairs {
        let (ra, rb) = (find(&mut group, a), find(&mut group, b));
        let build = if ra != rb {
            group[ra] = rb;
            true
        } else {
            // Short cut where the way over the network is half as long again.
            d < p.shortcut_m && network_dist(&net, a, b) * 2 > d * 3
        };
        if build {
            net[a].push((b, d));
            net[b].push((a, d));
            let path = trace_road(
                &grid,
                &surface,
                &is_land,
                &river,
                &country,
                &open,
                &mut road,
                cities[a].cell,
                cities[b].cell,
            );
            if !path.is_empty() {
                links.push(Link {
                    from: a as u16,
                    to: b as u16,
                    path,
                });
            }
        }
    }

    // Every crossing gets a road to the nearest town on either side.
    let mut approaches: Vec<(u16, u16, Vec<u32>)> = Vec::new();
    for (xi, x) in crossings.iter_mut().enumerate() {
        let mut both = true;
        for (cell, st) in [(x.a, x.countries.0), (x.b, x.countries.1)] {
            let town = (0..cities.len())
                .filter(|&t| cities[t].country == st)
                .min_by_key(|&t| (grid.dist_m(cities[t].cell, cell), t));
            let path = match town {
                Some(t) => {
                    let path = trace_road(
                        &grid,
                        &surface,
                        &is_land,
                        &river,
                        &country,
                        &open,
                        &mut road,
                        cell,
                        cities[t].cell,
                    );
                    if !path.is_empty() {
                        approaches.push((xi as u16, t as u16, path.clone()));
                    }
                    path
                }
                None => Vec::new(),
            };
            both &= !path.is_empty();
        }
        x.road = both;
    }

    // A road that runs from one country through the wilderness into
    // another gets a checkpoint where it leaves the one and enters the other.
    {
        let mut found: Vec<Crossing> = Vec::new();
        let paths = links
            .iter()
            .map(|l| &l.path)
            .chain(approaches.iter().map(|a| &a.2));
        for path in paths {
            let mut last: Option<(usize, u8)> = None;
            for (i, &c) in path.iter().enumerate() {
                let st = country[c as usize];
                if st == NO_COUNTRY {
                    continue;
                }
                if let Some((j, before)) = last
                    && before != st
                    && i > j + 1
                {
                    for (inside, outside) in [(path[j], path[j + 1]), (c, path[i - 1])] {
                        found.push(Crossing {
                            a: inside,
                            b: outside,
                            countries: (before.min(st), before.max(st)),
                            wild: true,
                            road: true,
                        });
                    }
                }
                last = Some((i, st));
            }
        }
        found.sort_by_key(|x| (x.countries, x.a, x.b));
        found.dedup();
        crossings.extend(found);
    }

    // Postal districts: every country cell belongs to the town of its
    // country that is reached fastest; roads are three times as fast.
    let mut district = vec![u8::MAX; cells];
    {
        let mut heap = BinaryHeap::new();
        let mut rank = vec![0u8; p.countries];
        for city in &cities {
            let r = &mut rank[city.country as usize];
            heap.push(Reverse((0u32, city.cell, *r)));
            *r += 1;
        }
        while let Some(Reverse((d, c, r))) = heap.pop() {
            let cu = c as usize;
            if district[cu] != u8::MAX {
                continue;
            }
            district[cu] = r;
            for k in [0, 2, 4, 6] {
                let n = grid.nbr[cu][k] as usize;
                if country[n] == country[cu] && district[n] == u8::MAX {
                    let step = if road[n] { 10 } else { 30 };
                    heap.push(Reverse((d + step, n as u32, r)));
                }
            }
        }
    }
    let mut neighbours = vec![Vec::new(); p.countries];
    for c in 0..cells {
        if country[c] == NO_COUNTRY {
            continue;
        }
        for k in [0, 2] {
            let n = grid.nbr[c][k] as usize;
            if country[n] != NO_COUNTRY && country[n] != country[c] {
                neighbours[country[c] as usize].push(country[n]);
                neighbours[country[n] as usize].push(country[c]);
            }
        }
    }
    for list in &mut neighbours {
        list.sort_unstable();
        list.dedup();
    }

    // Checks.
    let mut lead_biome = Vec::new();
    let mut biome_km2 = Vec::new();
    let mut build_by_country = vec![0u64; p.countries];
    for st in 0..p.countries as u8 {
        let mut a = [0u64; 5];
        for c in 0..cells {
            if country[c] == st && buildable(c) {
                build_by_country[st as usize] += u64::from(grid.area[c]);
                if let Some(i) = HABITABLE.iter().position(|&b| b == biome[c]) {
                    a[i] += u64::from(grid.area[c]);
                }
            }
        }
        biome_km2.push(a.map(|x| x / 1000));
        let i = (0..5)
            .max_by_key(|&i| (a[i], Reverse(i)))
            .expect("five biomes");
        // The lead biome is the one the capital stands in.
        lead_biome.push(want[st as usize].unwrap_or(HABITABLE[i]));
    }
    // A habitable biome that leads no country takes over one whose lead
    // biome another country has too: the one with the most buildable land
    // of the missing biome (Keith, 2026-12-08). The planet is kept.
    for (i, &missing) in HABITABLE.iter().enumerate() {
        if lead_biome.contains(&missing) {
            continue;
        }
        let shared = |st: usize| lead_biome.iter().filter(|&&b| b == lead_biome[st]).count() > 1;
        // Buildable land counts first, then any land of the biome: high
        // mountains are rarely buildable.
        let mut any_land = vec![0u64; lead_biome.len()];
        for c in 0..cells {
            if country[c] != NO_COUNTRY && biome[c] == missing {
                any_land[country[c] as usize] += u64::from(grid.area[c]);
            }
        }
        let taker = (0..lead_biome.len())
            .filter(|&st| shared(st) && any_land[st] > 0)
            .max_by_key(|&st| (biome_km2[st][i], any_land[st], Reverse(st)));
        // No country reaches the biome: the one whose capital lies closest
        // to it takes it over.
        let taker = taker.or_else(|| {
            let mut best: Option<(i64, usize)> = None;
            for st in (0..lead_biome.len()).filter(|&st| shared(st)) {
                let Some(capital) = cities
                    .iter()
                    .find(|c| c.capital && c.country as usize == st)
                else {
                    continue;
                };
                for c in (0..cells).filter(|&c| biome[c] == missing) {
                    let d = grid.dist_m(capital.cell, c as u32);
                    if best.is_none_or(|b| (d, st) < b) {
                        best = Some((d, st));
                    }
                }
            }
            best.map(|b| b.1)
        });
        if let Some(st) = taker {
            lead_biome[st] = missing;
        }
    }
    let mut masses: Vec<u32> = cities
        .iter()
        .filter(|c| c.capital)
        .map(|c| landmass[c.cell as usize])
        .collect();
    let island_country =
        (0..masses.len()).any(|i| masses.iter().filter(|&&m| m == masses[i]).count() == 1);
    masses.sort_unstable();
    masses.dedup();
    let mut land_border = false;
    for c in 0..cells {
        if country[c] == NO_COUNTRY {
            continue;
        }
        for k in [0, 2] {
            let n = grid.nbr[c][k] as usize;
            land_border |= country[n] != NO_COUNTRY && country[n] != country[c];
        }
    }
    let mut leads = lead_biome.clone();
    leads.sort_unstable();
    leads.dedup();
    let (lo, hi) = (
        build_by_country.iter().copied().min().unwrap_or(0),
        build_by_country.iter().copied().max().unwrap_or(0),
    );
    let checks = Checks {
        continents_with_countries: masses.len(),
        land_border,
        island_country,
        lead_biomes: leads.len(),
        every_country_has_port: (0..p.countries as u8)
            .all(|st| cities.iter().any(|c| c.country == st && c.port)),
        towns_clear_of_borders: cities
            .iter()
            .all(|c| border_dist[c.cell as usize] >= clear_steps),
        every_country_has_cities: (0..p.countries as u8)
            .all(|st| cities.iter().filter(|c| c.country == st).count() == p.cities_per_country),
        balance_permille: ((hi - lo) * 1000)
            .checked_div(hi)
            .map_or(1000, |b| b as u32),
    };

    Some(World {
        grid,
        seed,
        attempt,
        plate,
        height_dm: height,
        surface_dm: surface,
        temp_10: temp,
        rain,
        flow,
        downhill,
        river,
        biome,
        suit,
        country,
        landmass,
        road,
        links,
        crossings,
        approaches,
        cities,
        build_grid,
        lead_biome,
        wanted_biome: want,
        biome_km2,
        neighbours,
        district,
        checks,
    })
}

/// Like `ring`, for many calls in a row: `seen` holds the start cell of the
/// search that reached a cell last, so nothing is cleared between calls.
fn ring_into(grid: &Grid, start: u32, radius: u32, seen: &mut [u32], out: &mut Vec<(u32, u32)>) {
    out.clear();
    out.push((start, 0));
    seen[start as usize] = start;
    let mut i = 0;
    while i < out.len() {
        let (c, d) = out[i];
        i += 1;
        if d >= radius {
            continue;
        }
        for k in 0..8 {
            let n = grid.nbr[c as usize][k];
            if n != NONE && seen[n as usize] != start {
                seen[n as usize] = start;
                out.push((n, d + 1));
            }
        }
    }
}

/// Cells within `radius` steps of a cell, with their step distance.
pub fn ring(grid: &Grid, start: u32, radius: u32) -> Vec<(u32, u32)> {
    let mut seen = HashSet::from([start]);
    let mut out = vec![(start, 0)];
    let mut i = 0;
    while i < out.len() {
        let (c, d) = out[i];
        i += 1;
        if d >= radius {
            continue;
        }
        for k in 0..8 {
            let n = grid.nbr[c as usize][k];
            if n != NONE && seen.insert(n) {
                out.push((n, d + 1));
            }
        }
    }
    out
}

/// Rain per cell: air picks up moisture over the sea, carries it with the
/// wind and rains it out over land, more where the ground rises.
fn rainfall(
    grid: &Grid,
    height: &[i32],
    temp: &[i16],
    sin_lat: &[i64],
    upwind: &[[u32; 2]],
) -> Vec<u16> {
    let cells = grid.cells();
    let source: Vec<i64> = (0..cells)
        .map(|c| {
            let a = sin_lat[c].abs();
            // Wet belt at the equator, dry belt around 30 degrees.
            let belt = 1000 + (200 - a).max(0) * 3 / 4 - (140 - (a - 460).abs()).max(0) * 3;
            (300 + i64::from(temp[c]) * 2).clamp(150, 1000) * belt / 1000
        })
        .collect();
    let mut moist = vec![0i64; cells];
    let mut next = vec![0i64; cells];
    let mut rain = vec![0i64; cells];
    for _ in 0..grid.n * 3 / 4 {
        for c in 0..cells {
            let up = upwind[c][0] as usize;
            // Mostly from straight upwind, a quarter from beside it.
            let m = (moist[up] * 3 + moist[upwind[c][1] as usize]) / 4;
            if height[c] <= 0 {
                next[c] = (m + source[c]) / 2;
                rain[c] = 0;
            } else {
                let rise = i64::from((height[c] - height[up].max(0)).max(0));
                let part = (6 + rise / 25).min(500);
                let fell = m * part / 1000;
                // Part of the rain evaporates again and travels on.
                next[c] = m - fell * 6 / 10 + source[c] / 250;
                rain[c] = fell * 14 + m / 6;
            }
        }
        std::mem::swap(&mut moist, &mut next);
    }
    // Two rounds of smoothing take the stripes out of the wind lines.
    for _ in 0..2 {
        for c in 0..cells {
            let (mut sum, mut cnt) = (rain[c] * 2, 2);
            for k in 0..8 {
                let n = grid.nbr[c][k];
                if n != NONE && height[n as usize] > 0 {
                    sum += rain[n as usize];
                    cnt += 1;
                }
            }
            next[c] = sum / cnt;
        }
        std::mem::swap(&mut rain, &mut next);
    }
    rain.iter().map(|&r| r.clamp(0, 5000) as u16).collect()
}

/// Raises every sink until it spills, so that each land cell has a way down
/// to the sea (Priority-Flood with a slope of 1 dm per cell).
fn fill_sinks(grid: &Grid, height: &[i32]) -> Vec<i32> {
    let cells = grid.cells();
    let mut filled = height.to_vec();
    let mut done = vec![false; cells];
    let mut heap = BinaryHeap::new();
    for c in 0..cells {
        if height[c] <= 0 {
            done[c] = true;
            if grid.nbr[c]
                .iter()
                .any(|&n| n != NONE && height[n as usize] > 0)
            {
                heap.push(Reverse((0i32, c as u32)));
            }
        }
    }
    while let Some(Reverse((h, c))) = heap.pop() {
        for k in 0..8 {
            let n = grid.nbr[c as usize][k];
            if n == NONE || done[n as usize] {
                continue;
            }
            done[n as usize] = true;
            filled[n as usize] = height[n as usize].max(h + 1);
            heap.push(Reverse((filled[n as usize], n)));
        }
    }
    filled
}

/// Numbers the connected land masses; water gets `NONE`.
fn label_land(grid: &Grid, land: &dyn Fn(usize) -> bool) -> Vec<u32> {
    let cells = grid.cells();
    let mut label = vec![NONE; cells];
    let mut next = 0;
    for c in 0..cells {
        if label[c] != NONE || !land(c) {
            continue;
        }
        let mut stack = vec![c as u32];
        label[c] = next;
        while let Some(g) = stack.pop() {
            for k in [0, 2, 4, 6] {
                let n = grid.nbr[g as usize][k] as usize;
                if label[n] == NONE && land(n) {
                    label[n] = next;
                    stack.push(n as u32);
                }
            }
        }
        next += 1;
    }
    label
}

fn network_dist(net: &[Vec<(usize, i64)>], a: usize, b: usize) -> i64 {
    let mut dist = vec![i64::MAX; net.len()];
    let mut heap = BinaryHeap::new();
    dist[a] = 0;
    heap.push(Reverse((0i64, a)));
    while let Some(Reverse((d, i))) = heap.pop() {
        if i == b {
            return d;
        }
        if d > dist[i] {
            continue;
        }
        for &(j, w) in &net[i] {
            if d + w < dist[j] {
                dist[j] = d + w;
                heap.push(Reverse((d + w, j)));
            }
        }
    }
    i64::MAX / 4
}

#[allow(clippy::too_many_arguments)]
/// Cheapest way over land between two cells: length, slope squared and
/// bridges cost, existing roads are cheap, so roads bundle into corridors.
fn trace_road(
    grid: &Grid,
    surface: &[i32],
    is_land: &dyn Fn(usize) -> bool,
    river: &[bool],
    country: &[u8],
    open: &HashSet<(u32, u32)>,
    road: &mut [bool],
    from: u32,
    to: u32,
) -> Vec<u32> {
    let cells = grid.cells();
    let mut cost = vec![u32::MAX; cells];
    let mut prev = vec![NONE; cells];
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
            if n == NONE || !is_land(n as usize) {
                continue;
            }
            let nu = n as usize;
            // Roads change country only at a border crossing.
            let (here, there) = (country[c as usize], country[nu]);
            if here != there && here != NO_COUNTRY && there != NO_COUNTRY && !open.contains(&(c, n))
            {
                continue;
            }
            let len = if k % 2 == 0 { 100 } else { 141 };
            let rise = (surface[nu] - surface[c as usize]).unsigned_abs();
            let mut step = len
                + rise * rise / 900
                + if river[nu] && !river[c as usize] {
                    400
                } else {
                    0
                };
            if road[nu] {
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
    let mut path = Vec::new();
    let mut c = to;
    while c != NONE && cost[to as usize] != u32::MAX {
        road[c as usize] = true;
        path.push(c);
        c = prev[c as usize];
    }
    path.reverse();
    path
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The small test planet: two countries with two towns each.
    pub(crate) fn small() -> Params {
        Params {
            radius_m: 25_000,
            cells: 40,
            plates: 8,
            countries: 2,
            cities_per_country: 2,
            capital_spacing_m: 15_000,
            city_spacing_m: (6_000, 30_000),
            capital_region_m: 6_000,
            coast_reach_m: 12_000,
            shortcut_m: 20_000,
            border_clearance_m: 0,
            crossing_per_border_m: 12_000,
            crossings_max: 3,
            crossing_spacing_m: 6_000,
            country_area_km2: 400,
            lead_biome_km2: 5,
            peak_dm: 4_000,
            strict: false,
            grid: grid::Params {
                radius_m: 25_000,
                rows_per_quarter: 19_635,
                ice_row: 16_464,
                ..Params::default().grid
            },
            seam_clearance_m: 800,
            ..Params::default()
        }
    }

    #[test]
    fn towns_stand_between_the_seams_on_the_large_grid() {
        let p = small();
        for seed in 1..=4 {
            let w = attempt_world(seed, 0, &p);
            let g = &w.build_grid;
            assert!(!w.cities.is_empty());
            for city in &w.cities {
                assert_eq!(g.snap(city.origin, Step::Large), city.origin);
                let row = g.row_of(city.origin);
                assert!(g.buildable_row(row), "seed {seed}: town on the ice");
                let (south, north) = g.rows_to_seams(row);
                // The centre of the cell keeps the clearance; the origin
                // is that point moved to the next line, 16 m at most.
                let least = i64::from(south.min(north)) * i64::from(p.grid.module_m);
                assert!(least >= p.seam_clearance_m - 20, "seed {seed}: {least} m");
                // The origin lies in the town's cell or right beside it.
                let at = normalize(g.point_mm(city.origin, 0));
                let gap = length(sub(at, w.grid.dirs[city.cell as usize])) * p.radius_m / UNIT;
                assert!(
                    gap <= 40,
                    "seed {seed}: origin {gap} m from the cell centre"
                );
            }
        }
    }

    #[test]
    fn same_seed_same_world() {
        let (a, b) = (attempt_world(7, 0, &small()), attempt_world(7, 0, &small()));
        assert_eq!(a.checksum(), b.checksum());
        assert_ne!(a.checksum(), attempt_world(8, 0, &small()).checksum());
        assert_ne!(a.checksum(), attempt_world(7, 1, &small()).checksum());
    }

    #[test]
    fn land_share_and_water_hold() {
        let p = small();
        let w = attempt_world(3, 0, &p);
        let cells = w.grid.cells();
        let land = (0..cells).filter(|&c| w.height_dm[c] > 0).count();
        assert!(
            (land * 1000 / cells).abs_diff(p.land_permille as usize) <= 40,
            "land share {land} of {cells}"
        );
        // Every land cell drains downhill into the sea or a lake.
        for start in 0..cells {
            let (mut c, mut steps) = (start, 0);
            while w.height_dm[c] > 0 && w.biome[c] != Biome::Lake {
                assert_ne!(w.downhill[c], NONE, "cell {start} has no way down");
                c = w.downhill[c] as usize;
                steps += 1;
                assert!(steps <= cells, "cell {start} drains in a circle");
            }
        }
    }

    #[test]
    fn towns_stand_on_dry_land_of_their_country() {
        for seed in 1..=4 {
            let w = attempt_world(seed, 0, &small());
            assert_eq!(w.cities.len(), 4, "seed {seed}");
            for city in &w.cities {
                let c = city.cell as usize;
                assert!(
                    w.height_dm[c] > 0 && w.biome[c] != Biome::Lake && w.biome[c] != Biome::Ice
                );
                assert_eq!(w.country[c], city.country, "seed {seed}");
                assert!(w.suit[c] > 0);
            }
            for (i, a) in w.cities.iter().enumerate() {
                for b in &w.cities[i + 1..] {
                    assert_ne!(a.cell, b.cell);
                }
            }
        }
    }
}
