//! Cities, buildings and world generation.

use crate::citizens::Citizens;
use crate::rng::Rng;
use crate::terrain::{Coast, DIRS, Terrain};
use crate::town::{self, CityStreets, RoadClass};
use crate::trig::angle_of;
use content::{BuildingForm, BuildingKind, ContentSet, Setup, Wealth, WorldGen};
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
    /// Centre of the house.
    pub pos: WorldPos,
    /// Plot of the house in its city's street layout.
    pub plot: u32,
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
    pub streets: Vec<CityStreets>,
    pub cities: Vec<City>,
    pub buildings: Vec<Building>,
    pub citizens: Citizens,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum WorldError {
    #[error("city {city} needs {buildings} buildings and found no room for them")]
    CityTooLarge { city: CityId, buildings: usize },
}

/// Compass headings from a city to its country's neighbouring cities and
/// out to sea from its port: the main roads go there first.
fn main_road_targets(
    ci: usize,
    centres: &[WorldPos],
    country: &[CountryId],
    ports: &[Port],
) -> Vec<i64> {
    let c = centres[ci];
    let mut out: Vec<(i64, i64)> = centres
        .iter()
        .enumerate()
        .filter(|&(j, o)| j != ci && country[j] == country[ci] && o.face == c.face)
        .map(|(_, o)| {
            let (dx, dy) = (i64::from(o.x_m - c.x_m), i64::from(o.y_m - c.y_m));
            (dx * dx + dy * dy, angle_of(dx, dy))
        })
        .collect();
    out.sort();
    out.truncate(2);
    let mut headings: Vec<i64> = out.into_iter().map(|(_, h)| h).collect();
    if let Some(p) = ports.iter().find(|p| p.city.index() == ci) {
        headings.push(i64::from(p.sea_dir_deg));
    }
    headings
}

/// A planned building: type index, kind, residents cap, jobs cap.
type Planned = (u16, BuildingKind, u32, u32);

/// Put every planned building on a plot: plots nearest the centre first.
/// Detached plots take the densest building type that still has buildings
/// left and fits. Attached plots of the centre turn a planned home into a
/// row or corner house of the same wealth that fills the plot width; flats
/// lost that way come back as extra small homes on free detached plots. Landmarks go on the plots at the square; those that
/// find none are left out. Returns the final plan with the plot of each
/// building, or None if some planned building found no plot.
fn assign_plots(
    content: &ContentSet,
    type_ids: &[&BuildingTypeId],
    by_density: &[u16],
    planned: &[Planned],
    landmarks: &[u16],
    layout: &mut CityStreets,
    first_building: u32,
) -> Option<(Vec<Planned>, Vec<u32>)> {
    let ty = |ti: u16| &content.buildings[type_ids[ti as usize]];
    let mut planned = planned.to_vec();
    let mut queues: Vec<Vec<usize>> = vec![Vec::new(); type_ids.len()];
    for (i, p) in planned.iter().enumerate().rev() {
        queues[p.0 as usize].push(i);
    }
    // Row and corner types, and detached homes from the fewest flats up.
    let of_form = |form: BuildingForm| -> Vec<u16> {
        (0..type_ids.len() as u16)
            .filter(|&ti| ty(ti).form == form)
            .collect()
    };
    let (rows, corners) = (of_form(BuildingForm::Row), of_form(BuildingForm::Corner));
    let mut small_homes: Vec<u16> = (0..type_ids.len() as u16)
        .filter(|&ti| ty(ti).kind == BuildingKind::Home && ty(ti).form == BuildingForm::Detached)
        .collect();
    small_homes.sort_by_key(|&ti| (ty(ti).residents, ti));

    let (cx, cy) = layout
        .square
        .map(|s| (i64::from(s.x_dm), i64::from(s.y_dm)))
        .unwrap_or_else(|| {
            layout
                .nodes
                .first()
                .map_or((0, 0), |n| (i64::from(n.x_dm), i64::from(n.y_dm)))
        });
    let mut order: Vec<(i64, u32)> = layout
        .plots
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let (dx, dy) = (i64::from(p.x_dm) - cx, i64::from(p.y_dm) - cy);
            (dx * dx + dy * dy, i as u32)
        })
        .collect();
    order.sort_unstable();
    let mut placed = vec![u32::MAX; planned.len()];
    let mut left = planned.len();
    let mut lost = [0u32; 3];
    for &(_, pi) in &order {
        if left == 0 {
            break;
        }
        let busy = {
            let p = &layout.plots[pi as usize];
            layout.segments[p.segment as usize].class == RoadClass::Main || p.stage == 0
        };
        let plot = &mut layout.plots[pi as usize];
        if plot.landmark {
            continue;
        }
        let (mw, md) = plot.house_max_dm;
        let fits = |ti: u16, exact: bool| {
            let (fw, fd) = ty(ti).footprint_m;
            (if exact { fw * 10 == mw } else { fw * 10 <= mw }) && fd * 10 <= md
        };
        let (i, ti) = if plot.attached {
            let kinds = if plot.corner { &corners } else { &rows };
            let n = kinds.len().max(1);
            // Vary the type along the street; the first that takes a
            // planned home of its wealth without losing flats wins.
            let found = (0..kinds.len()).find_map(|k| {
                let ti = kinds[(pi as usize + k) % n];
                let t = ty(ti);
                if !fits(ti, !plot.corner) {
                    return None;
                }
                small_homes
                    .iter()
                    .find(|&&h| ty(h).wealth == t.wealth && !queues[h as usize].is_empty())
                    .map(|&h| (h, ti))
            });
            // A corner plot too small or too skewed for a corner house
            // takes a row house instead.
            let found = found.or_else(|| {
                rows.iter().filter(|_| plot.corner).find_map(|&ti| {
                    let t = ty(ti);
                    if !fits(ti, false) {
                        return None;
                    }
                    small_homes
                        .iter()
                        .find(|&&h| ty(h).wealth == t.wealth && !queues[h as usize].is_empty())
                        .map(|&h| (h, ti))
                })
            });
            // Shops and workshops stand in the row as well: first choice
            // on main roads and around the market, elsewhere where no
            // home is left for the plot.
            let trade = by_density
                .iter()
                .copied()
                .filter(|&ti| {
                    let t = ty(ti);
                    !plot.corner
                        && t.kind != BuildingKind::Home
                        && t.form == BuildingForm::Detached
                        && !queues[ti as usize].is_empty()
                        && fits(ti, false)
                })
                .min_by_key(|&ti| std::cmp::Reverse(ty(ti).footprint_m.0));
            match (found, trade) {
                (_, Some(ti)) if busy || found.is_none() => {
                    (queues[ti as usize].pop().expect("checked non-empty"), ti)
                }
                (Some((h, ti)), _) => {
                    let i = queues[h as usize].pop().expect("checked non-empty");
                    let (had, has) = (ty(h).residents, ty(ti).residents);
                    if had > has {
                        lost[ty(ti).wealth.map_or(0, Wealth::index)] += had - has;
                    }
                    planned[i] = (ti, BuildingKind::Home, has, 0);
                    (i, ti)
                }
                (None, _) => continue,
            }
        } else {
            // The widest building that fits takes the plot, so that small
            // plots stay free for small houses and none stays empty; among
            // equals the denser type stands nearer the centre.
            let Some(ti) = by_density
                .iter()
                .copied()
                .filter(|&ti| !queues[ti as usize].is_empty() && fits(ti, false))
                .min_by_key(|&ti| std::cmp::Reverse(ty(ti).footprint_m.0))
            else {
                continue;
            };
            (queues[ti as usize].pop().expect("checked non-empty"), ti)
        };
        let (fw, fd) = ty(ti).footprint_m;
        // Attached houses fill the plot width so that rows close up.
        let w = if plot.attached { mw } else { fw * 10 };
        town::place_house(plot, (w, fd * 10));
        plot.building = Some(first_building + i as u32);
        placed[i] = pi;
        left -= 1;
    }
    if left > 0 {
        return None;
    }
    // Make up for lost flats with the smallest homes of each wealth level,
    // on the free detached plots nearest the centre.
    let free: Vec<u32> = order
        .iter()
        .map(|&(_, pi)| pi)
        .filter(|&pi| {
            let p = &layout.plots[pi as usize];
            !p.attached && !p.landmark && p.building.is_none()
        })
        .collect();
    let mut free = free.into_iter();
    for wealth in Wealth::ALL {
        let Some(&h) = small_homes.iter().find(|&&h| ty(h).wealth == Some(wealth)) else {
            continue;
        };
        let (fw, fd) = ty(h).footprint_m;
        while lost[wealth.index()] > 0 {
            let pi = free.find(|&pi| {
                let (mw, md) = layout.plots[pi as usize].house_max_dm;
                fw * 10 <= mw && fd * 10 <= md
            })?;
            let plot = &mut layout.plots[pi as usize];
            town::place_house(plot, (fw * 10, fd * 10));
            plot.building = Some(first_building + planned.len() as u32);
            planned.push((h, BuildingKind::Home, ty(h).residents, 0));
            placed.push(pi);
            lost[wealth.index()] = lost[wealth.index()].saturating_sub(ty(h).residents);
        }
    }
    for &ti in landmarks {
        let t = ty(ti);
        let (fw, fd) = t.footprint_m;
        let Some(&(_, pi)) = order.iter().find(|&&(_, pi)| {
            let p = &layout.plots[pi as usize];
            p.landmark
                && p.building.is_none()
                && fw * 10 <= p.house_max_dm.0
                && fd * 10 <= p.house_max_dm.1
        }) else {
            continue;
        };
        let plot = &mut layout.plots[pi as usize];
        town::place_house(plot, (fw * 10, fd * 10));
        plot.building = Some(first_building + planned.len() as u32);
        planned.push((ti, t.kind, t.residents, t.jobs));
        placed.push(pi);
    }
    town::mark_row_ends(layout);
    Some((planned, placed))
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

pub fn generate(
    seed: u64,
    content: &ContentSet,
    setup: &Setup,
    cities: u16,
    population: u32,
) -> Result<GeneratedWorld, WorldError> {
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

    // Names and rivers first: the streets need the terrain of all cities.
    let mut out_cities: Vec<City> = Vec::with_capacity(cities as usize);
    for (ci, &pop) in pops.iter().enumerate() {
        let id = CityId(ci as u16);
        let center = centres[ci];
        let name = generate_name(&mut rng, wg);
        let country = city_country[ci];
        let biome = &content.biomes[&countries[country.index()].biome];
        let (rmin, rmax) = biome.rivers_per_city;
        for _ in 0..rng.range_inclusive(u64::from(rmin), u64::from(rmax)) {
            rivers.push(generate_river(&mut rng, wg, id, center));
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
    let terrain = Terrain {
        seed,
        content,
        params: &wg.terrain,
        weather: &wg.weather,
        coast: Coast::new(
            seed,
            &wg.ocean,
            city_country.iter().copied().zip(centres.iter().copied()),
        ),
        cities: &out_cities,
        countries: &countries,
        rivers: &rivers,
    };

    let mut buildings: Vec<Building> = Vec::new();
    let mut citizens = Citizens::with_capacity(population as usize);
    let mut all_streets: Vec<CityStreets> = Vec::with_capacity(cities as usize);
    // Building types, densest first: they take the plots nearest the centre.
    let mut by_density: Vec<u16> = (0..type_ids.len() as u16).collect();
    by_density.sort_by_key(|&ti| {
        let b = &content.buildings[type_ids[ti as usize]];
        let area = u64::from(b.footprint_m.0) * u64::from(b.footprint_m.1);
        (
            std::cmp::Reverse(u64::from(b.residents + b.jobs) * 1_000_000 / area.max(1)),
            ti,
        )
    });

    for (ci, &pop) in pops.iter().enumerate() {
        let id = CityId(ci as u16);
        let center = centres[ci];

        // Decide the buildings of this city.
        let employed = (u64::from(pop) * u64::from(balance.employed_permille) / 1000) as u32;
        let mut planned: Vec<Planned> = Vec::new();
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

        // Streets and plots, laid out again larger until every building fits.
        let towards = main_road_targets(ci, &centres, &city_country, &ports);
        let st = &wg.streets;
        let need = planned.len() as u64 * u64::from(st.area_per_building_m2);
        let mut radius =
            ((need * 1000 / 3142).isqrt() * u64::from(st.reserve_permille) / 1000).max(100);
        let core_radius = if pop >= st.centre.min_population {
            radius * u64::from(st.centre.radius_permille) / 1000
        } else {
            0
        };
        let first = buildings.len() as u32;
        let landmarks: Vec<u16> = if pop >= st.centre.min_population {
            wg.landmarks
                .iter()
                .filter(|(_, min)| pop >= *min)
                .map(|(bt, _)| type_index(bt))
                .collect()
        } else {
            Vec::new()
        };
        // Plots as wide as the buildings that will stand on them.
        let fronts: Vec<u32> = planned
            .iter()
            .map(|p| &content.buildings[type_ids[p.0 as usize]])
            .filter(|b| b.form == BuildingForm::Detached)
            // (Two metres more: sides that run askew take from the house.)
            .map(|b| b.footprint_m.0.max(8) + 2 * st.plots.side_min_m + 2)
            .collect();
        let (mut streets, planned, placed) = 'attempts: {
            for attempt in 0..st.max_attempts {
                let mut srng = Rng::stream(seed, 0x5EED_0000 + ci as u64 * 64 + u64::from(attempt));
                let site = town::Site {
                    city: id,
                    face: center.face,
                    centre_m: (center.x_m, center.y_m),
                    population: pop,
                    radius_m: radius as u32,
                    core_radius_m: core_radius as u32,
                    towards: &towards,
                    landmarks: landmarks.len() as u8,
                    fronts_m: &fronts,
                };
                let mut layout = town::generate(&terrain, st, &mut srng, &site);
                if let Some((plan, placed)) = assign_plots(
                    content,
                    &type_ids,
                    &by_density,
                    &planned,
                    &landmarks,
                    &mut layout,
                    first,
                ) {
                    break 'attempts (layout, plan, placed);
                }
                radius = radius * u64::from(st.grow_permille) / 1000;
            }
            return Err(WorldError::CityTooLarge {
                city: id,
                buildings: planned.len(),
            });
        };
        town::mark_built(&mut streets);

        for (offset, (ti, kind, _, _)) in planned.iter().enumerate() {
            let plot = placed[offset];
            let house = streets.plots[plot as usize]
                .house
                .expect("assigned plots have a house");
            buildings.push(Building {
                type_index: *ti,
                kind: *kind,
                city: id,
                pos: WorldPos {
                    face: center.face,
                    x_m: house.x_dm.div_euclid(10),
                    y_m: house.y_dm.div_euclid(10),
                },
                plot,
                residents: 0,
                workers: 0,
                nearest_shop: 0,
            });
        }
        all_streets.push(streets);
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
    }

    drop(terrain);
    Ok(GeneratedWorld {
        countries,
        rivers,
        ports,
        streets: all_streets,
        cities: out_cities,
        buildings,
        citizens,
    })
}
