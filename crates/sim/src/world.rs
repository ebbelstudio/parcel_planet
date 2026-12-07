//! Cities, buildings and world generation.

use crate::citizens::Citizens;
use crate::rng::Rng;
use crate::terrain::{Coast, DIRS, nearest_river};
use content::{BuildingKind, ContentSet, Setup, Wealth, WorldGen};
use protocol::ids::{BiomeId, BuildingTypeId, CityId, CountryId, IndustryId, PortId};
use serde::{Deserialize, Serialize};

/// Position on the planet: one of the six cube faces plus metres on that face.
/// The planet thread maps faces to the sphere; the simulation only needs
/// distances within a city, which share one face.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldPos {
    pub face: u8,
    pub x_m: i32,
    pub y_m: i32,
}

impl WorldPos {
    /// Manhattan distance in metres (same face; cross-face trips come with
    /// long-distance traffic later).
    pub fn manhattan_m(self, other: WorldPos) -> u64 {
        u64::from(self.x_m.abs_diff(other.x_m)) + u64::from(self.y_m.abs_diff(other.y_m))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct City {
    pub id: CityId,
    pub country: CountryId,
    pub name: String,
    pub center: WorldPos,
    pub population: u32,
    /// Trips started today per travel mode (walk, bus, car).
    pub trips_today: [u32; 3],
    pub trips_yesterday: [u32; 3],
    pub shop_visits_today: u32,
    pub shop_visits_yesterday: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    /// Index into the sorted building types of the content set.
    pub type_index: u16,
    pub kind: BuildingKind,
    pub city: CityId,
    pub pos: WorldPos,
    pub residents: u32,
    pub workers: u32,
    /// Nearest shop in the same city (for errands).
    pub nearest_shop: u32,
}

/// A country (Staat): neighbouring cities on one cube face with a shared
/// biome, its resources and one industry that works there with a bonus.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Country {
    pub id: CountryId,
    pub name: String,
    pub biome: BiomeId,
    pub favoured_industry: IndustryId,
}

/// A river near a city: a line of points (metres, on the city's face).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct River {
    pub city: CityId,
    pub face: u8,
    pub width_m: u32,
    pub points: Vec<(i32, i32)>,
    /// Bounding box of the points (min x, min y, max x, max y).
    pub bbox: (i32, i32, i32, i32),
}

/// A sea port: a place on the shore of a coastal city where ships load.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub id: PortId,
    pub city: CityId,
    pub country: CountryId,
    /// Last land point before the sea.
    pub pos: WorldPos,
    /// Compass direction from the port out to sea, degrees clockwise from north.
    pub sea_dir_deg: u16,
    /// Distance from the city centre to the shore.
    pub coast_m: u32,
}

/// Generated world before simulation starts.
pub struct GeneratedWorld {
    pub countries: Vec<Country>,
    pub rivers: Vec<River>,
    pub ports: Vec<Port>,
    pub cities: Vec<City>,
    pub buildings: Vec<Building>,
    pub citizens: Citizens,
}

/// Generate a name from language-neutral syllables.
pub fn generate_name(rng: &mut Rng, wg: &WorldGen) -> String {
    let n = rng.range_inclusive(
        u64::from(wg.name_syllables_min),
        u64::from(wg.name_syllables_max),
    );
    let mut name = String::new();
    for _ in 0..n {
        name.push_str(&wg.syllables[rng.below(wg.syllables.len() as u64) as usize]);
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => name,
    }
}

/// A river that crosses the city area in a wandering line.
fn generate_river(rng: &mut Rng, wg: &WorldGen, city: CityId, center: WorldPos) -> River {
    let t = &wg.terrain;
    let base = rng.below(16) as usize;
    let len = i64::from(t.river_length_m);
    let (dx, dy) = DIRS[base];
    let (px, py) = DIRS[(base + 4) % 16];
    // Shift sideways so that not every river runs through the centre.
    let offset = rng.range_inclusive(0, (len / 2) as u64) as i64 - len / 4;
    let mut x = i64::from(center.x_m) - dx * len / 2000 + px * offset / 1000;
    let mut y = i64::from(center.y_m) - dy * len / 2000 + py * offset / 1000;
    let mut dir = base as i64;
    let mut points = vec![(x as i32, y as i32)];
    let seg = i64::from(t.river_segment_m);
    for _ in 0..(len / seg.max(1)) {
        if rng.below(1000) < u64::from(t.river_turn_permille) {
            // Turn by one step, but never more than two steps off course.
            let turn = if rng.below(2) == 0 { -1 } else { 1 };
            if (dir + turn - base as i64).abs() <= 2 {
                dir += turn;
            }
        }
        let (sx, sy) = DIRS[dir.rem_euclid(16) as usize];
        x += sx * seg / 1000;
        y += sy * seg / 1000;
        points.push((x as i32, y as i32));
    }
    let width_m =
        rng.range_inclusive(u64::from(t.river_width_m.0), u64::from(t.river_width_m.1)) as u32;
    let bbox = points.iter().fold(
        (i32::MAX, i32::MAX, i32::MIN, i32::MIN),
        |(a, b, c, d), &(x, y)| (a.min(x), b.min(y), c.max(x), d.max(y)),
    );
    River {
        city,
        face: center.face,
        width_m,
        points,
        bbox,
    }
}

/// Ports: every city with the sea within `port_max_coast_m` of its centre
/// gets one on the nearest shore; a country without such a city gets one at
/// its city nearest the sea.
fn place_ports(coast: &Coast<'_>, city_country: &[CountryId], centres: &[WorldPos]) -> Vec<Port> {
    let o = coast.params;
    let step = i64::from(o.port_step_m);
    // The shore is never farther from a city than the widest coast.
    let limit = i64::from(o.coast_m + o.coast_noise_m) + step;
    let shores: Vec<Option<(i64, usize, WorldPos)>> = centres
        .iter()
        .map(|c| {
            let (cx, cy) = (i64::from(c.x_m), i64::from(c.y_m));
            (0..DIRS.len())
                .filter_map(|d| {
                    let (dx, dy) = DIRS[d];
                    let at = |k: i64| (cx + dx * k * step / 1000, cy + dy * k * step / 1000);
                    (1..=limit / step)
                        .find(|&k| {
                            let (x, y) = at(k);
                            coast.is_sea(c.face, x, y)
                        })
                        .map(|k| {
                            let (x, y) = at(k - 1);
                            let pos = WorldPos {
                                face: c.face,
                                x_m: x as i32,
                                y_m: y as i32,
                            };
                            ((k - 1) * step, d, pos)
                        })
                })
                .min_by_key(|&(dist, d, _)| (dist, d))
        })
        .collect();
    let mut ports: Vec<Port> = Vec::new();
    let mut push = |ci: usize, (dist, d, pos): (i64, usize, WorldPos)| {
        ports.push(Port {
            id: PortId(ports.len() as u16),
            city: CityId(ci as u16),
            country: city_country[ci],
            pos,
            // DIRS start east and turn counter-clockwise.
            sea_dir_deg: ((90 + 360 - d * 45 / 2) % 360) as u16,
            coast_m: dist as u32,
        });
    };
    let mut served: Vec<CountryId> = Vec::new();
    for (ci, shore) in shores.iter().enumerate() {
        if let Some(s) = shore.filter(|s| s.0 <= i64::from(o.port_max_coast_m)) {
            push(ci, s);
            served.push(city_country[ci]);
        }
    }
    let mut countries: Vec<CountryId> = city_country.to_vec();
    countries.sort();
    countries.dedup();
    for country in countries.into_iter().filter(|c| !served.contains(c)) {
        let best = (0..centres.len())
            .filter(|&ci| city_country[ci] == country)
            .filter_map(|ci| shores[ci].map(|s| (s.0, ci, s)))
            .min_by_key(|&(dist, ci, _)| (dist, ci));
        if let Some((_, ci, s)) = best {
            push(ci, s);
        }
    }
    ports.sort_by_key(|p| (p.city, p.pos.x_m, p.pos.y_m));
    for (i, p) in ports.iter_mut().enumerate() {
        p.id = PortId(i as u16);
    }
    ports
}

/// Spiral grid coordinates: 0 -> (0,0), then rings around the centre.
fn spiral(n: u32) -> (i32, i32) {
    if n == 0 {
        return (0, 0);
    }
    let n = i64::from(n);
    // Ring k holds 8k cells; ring k ends at index (2k+1)^2 - 1.
    let mut k = 1i64;
    while (2 * k + 1) * (2 * k + 1) <= n {
        k += 1;
    }
    let start = (2 * k - 1) * (2 * k - 1);
    let offset = n - start;
    let side = 2 * k;
    let (x, y) = match offset / side {
        0 => (k, -k + 1 + offset),
        1 => (k - 1 - (offset - side), k),
        2 => (-k, k - 1 - (offset - 2 * side)),
        _ => (-k + 1 + (offset - 3 * side), -k),
    };
    (x as i32, y as i32)
}

pub fn generate(
    seed: u64,
    content: &ContentSet,
    setup: &Setup,
    cities: u16,
    population: u32,
) -> GeneratedWorld {
    let wg = &content.worldgen[&setup.worldgen];
    let balance = &content.balance.citizens;
    let type_ids: Vec<&BuildingTypeId> = content.buildings.keys().collect();
    let type_index = |id: &BuildingTypeId| {
        type_ids
            .iter()
            .position(|t| *t == id)
            .expect("validated reference") as u16
    };

    let mut rng = Rng::stream(seed, 1);
    let cities = cities.max(1);

    // Distribute population: every city gets a weight 1..=4.
    let weights: Vec<u64> = (0..cities).map(|_| rng.range_inclusive(1, 4)).collect();
    let total_w: u64 = weights.iter().sum();
    let mut pops: Vec<u32> = weights
        .iter()
        .map(|w| (u64::from(population) * w / total_w) as u32)
        .collect();
    let assigned: u32 = pops.iter().sum();
    pops[0] += population - assigned;

    // Countries: neighbouring city slots on the same face form a country.
    let cpc = wg.cities_per_country.max(1) as usize;
    let mut country_keys: Vec<(u8, usize)> = Vec::new();
    let city_country: Vec<CountryId> = (0..cities as usize)
        .map(|ci| {
            let key = ((ci % 6) as u8, (ci / 6) / cpc);
            let idx = country_keys
                .iter()
                .position(|k| *k == key)
                .unwrap_or_else(|| {
                    country_keys.push(key);
                    country_keys.len() - 1
                });
            CountryId(idx as u16)
        })
        .collect();
    let countries: Vec<Country> = (0..country_keys.len())
        .map(|i| {
            let (biome, _) = &wg.biomes[rng.weighted(&wg.biomes)];
            let resources = &content.biomes[biome].resources;
            let workable: Vec<&IndustryId> = content
                .industries
                .values()
                .filter(|ind| ind.inputs.iter().all(|r| resources.contains(r)))
                .map(|ind| &ind.id)
                .collect();
            let favoured = workable[rng.below(workable.len() as u64) as usize].clone();
            Country {
                id: CountryId(i as u16),
                name: generate_name(&mut rng, wg),
                biome: biome.clone(),
                favoured_industry: favoured,
            }
        })
        .collect();
    // City centres: a country's cities in a row, countries in rows apart.
    let centres: Vec<WorldPos> = (0..cities as usize)
        .map(|ci| {
            let slot = (ci / 6) as i32;
            let cpc = cpc as i32;
            WorldPos {
                face: (ci % 6) as u8,
                x_m: (slot % cpc) * wg.city_spacing_m as i32,
                y_m: (slot / cpc) * wg.country_spacing_m as i32,
            }
        })
        .collect();
    let coast = Coast::new(
        seed,
        &wg.ocean,
        city_country.iter().copied().zip(centres.iter().copied()),
    );
    let ports = place_ports(&coast, &city_country, &centres);
    let mut rivers: Vec<River> = Vec::new();

    let mut out_cities = Vec::with_capacity(cities as usize);
    let mut buildings: Vec<Building> = Vec::new();
    let mut citizens = Citizens::with_capacity(population as usize);

    for (ci, &pop) in pops.iter().enumerate() {
        let id = CityId(ci as u16);
        let center = centres[ci];
        let name = generate_name(&mut rng, wg);
        let country = city_country[ci];
        let biome = &content.biomes[&countries[country.index()].biome];
        let first_river = rivers.len();
        let (rmin, rmax) = biome.rivers_per_city;
        for _ in 0..rng.range_inclusive(u64::from(rmin), u64::from(rmax)) {
            rivers.push(generate_river(&mut rng, wg, id, center));
        }
        let city_rivers = &rivers[first_river..];
        let t = &wg.terrain;
        let clearance = i64::from(t.plot_clearance_m);
        let near_water = |pos: WorldPos| {
            coast.inland_m(pos.face, i64::from(pos.x_m), i64::from(pos.y_m)) <= clearance
                || nearest_river(
                    city_rivers,
                    pos.face,
                    i64::from(pos.x_m),
                    i64::from(pos.y_m),
                )
                .is_some_and(|(d, r)| {
                    d <= u64::from(r.width_m / 2 + t.bank_width_m + t.plot_clearance_m)
                })
        };

        // Decide the buildings of this city.
        let employed = (u64::from(pop) * u64::from(balance.employed_permille) / 1000) as u32;
        let mut planned: Vec<(u16, BuildingKind, u32, u32)> = Vec::new(); // type, kind, residents cap, jobs cap
        // Citizens per wealth level; the rounding rest goes to the poor.
        let mut per_class: [u32; 3] = std::array::from_fn(|c| {
            (u64::from(pop) * u64::from(balance.class_share_permille[c]) / 1000) as u32
        });
        per_class[0] += pop - per_class.iter().sum::<u32>();
        for wealth in Wealth::ALL {
            let homes: Vec<(BuildingTypeId, u32)> = wg
                .homes
                .iter()
                .filter(|(bt, _)| content.buildings[bt].wealth == Some(wealth))
                .cloned()
                .collect();
            let mut flats = 0u32;
            while flats < per_class[wealth.index()] {
                let (bt, _) = &homes[rng.weighted(&homes)];
                let b = &content.buildings[bt];
                flats += b.residents;
                planned.push((type_index(bt), b.kind, b.residents, 0));
            }
        }
        let shops = (pop / wg.citizens_per_shop).max(1);
        let mut jobs = 0u32;
        for _ in 0..shops {
            let (bt, _) = &wg.shops[rng.weighted(&wg.shops)];
            let b = &content.buildings[bt];
            jobs += b.jobs;
            planned.push((type_index(bt), b.kind, 0, b.jobs));
        }
        while jobs < employed {
            let (bt, _) = &wg.workplaces[rng.weighted(&wg.workplaces)];
            let b = &content.buildings[bt];
            jobs += b.jobs;
            planned.push((type_index(bt), b.kind, 0, b.jobs));
        }
        rng.shuffle(&mut planned);

        let first = buildings.len() as u32;
        let mut cell = 0u32;
        for (ti, kind, _, _) in &planned {
            // Next free plot of the spiral that is not in or beside a river.
            let pos = loop {
                let (gx, gy) = spiral(cell);
                cell += 1;
                let pos = WorldPos {
                    face: center.face,
                    x_m: center.x_m + gx * wg.plot_spacing_m as i32,
                    y_m: center.y_m + gy * wg.plot_spacing_m as i32,
                };
                if !near_water(pos) {
                    break pos;
                }
            };
            buildings.push(Building {
                type_index: *ti,
                kind: *kind,
                city: id,
                pos,
                residents: 0,
                workers: 0,
                nearest_shop: 0,
            });
        }
        let last = buildings.len() as u32;

        // Nearest shop per building.
        let shop_ids: Vec<u32> = (first..last)
            .filter(|&b| buildings[b as usize].kind == BuildingKind::Shop)
            .collect();
        for b in first..last {
            let pos = buildings[b as usize].pos;
            let nearest = shop_ids
                .iter()
                .copied()
                .min_by_key(|&s| (pos.manhattan_m(buildings[s as usize].pos), s))
                .expect("every city has a shop");
            buildings[b as usize].nearest_shop = nearest;
        }

        // Citizens: homes of their wealth level in order, jobs from shuffled slots.
        let mut home_slots: [Vec<u32>; 3] = Default::default();
        let mut job_slots: Vec<u32> = Vec::with_capacity(jobs as usize);
        for (offset, (ti, _, res, jb)) in planned.iter().enumerate() {
            let b = first + offset as u32;
            if let Some(w) = content.buildings[type_ids[*ti as usize]].wealth {
                home_slots[w.index()].extend(std::iter::repeat_n(b, *res as usize));
            }
            job_slots.extend(std::iter::repeat_n(b, *jb as usize));
        }
        rng.shuffle(&mut job_slots);
        let first_citizen = citizens.len() as u32;
        for wealth in Wealth::ALL {
            let class = wealth.index();
            for &home in &home_slots[class][..per_class[class] as usize] {
                buildings[home as usize].residents += 1;
                citizens.push(
                    home,
                    None,
                    class as u8,
                    balance.start_wealth_cents[class],
                    id,
                );
            }
        }
        // The first `employed` citizens of a shuffled order get a job.
        let mut order: Vec<u32> = (first_citizen..first_citizen + pop).collect();
        rng.shuffle(&mut order);
        for (n, &c) in order.iter().take(employed as usize).enumerate() {
            let w = job_slots[n];
            buildings[w as usize].workers += 1;
            citizens.set_work(c, Some(w));
        }

        out_cities.push(City {
            id,
            country,
            name,
            center,
            population: pop,
            trips_today: [0; 3],
            trips_yesterday: [0; 3],
            shop_visits_today: 0,
            shop_visits_yesterday: 0,
        });
    }

    GeneratedWorld {
        countries,
        rivers,
        ports,
        cities: out_cities,
        buildings,
        citizens,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn spiral_visits_unique_cells_in_rings() {
        let cells: BTreeSet<(i32, i32)> = (0..81).map(spiral).collect();
        assert_eq!(cells.len(), 81);
        assert!(cells.iter().all(|(x, y)| x.abs() <= 4 && y.abs() <= 4));
    }
}
