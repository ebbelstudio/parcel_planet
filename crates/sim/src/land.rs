//! The planet under the game: the coarse world from the seed and the fine
//! ground around every city. Computed, never stored: a save game holds the
//! seed and a checksum of the planet it was made on.

use crate::world::WorldError;
use content::{ContentSet, FineGen, PlanetGen, TerrainGen};
use planet::chart::compass_deg;
use planet::fine::{Fine, FineParams, Spot};
use planet::globe::Globe;
use planet::network::{NetParams, Network};
use planet::site::ChartPos;
use planet::{Biome, Params, V3, World};
use protocol::ids::BiomeId;
use std::sync::{Arc, Mutex, OnceLock};

pub struct Land {
    pub world: Arc<World>,
    /// Index into the planet's towns per city of the game.
    pub towns: Vec<u16>,
    /// Fine ground per city; the city's `face` is its index here.
    pub charts: Vec<Fine>,
    /// Direction of each city's origin from the planet's centre.
    anchors: Vec<V3>,
    /// Ground outside the charts: shore and hills as on them, with the
    /// hill amplitude of each biome in the order of `Biome`.
    globe_params: FineParams,
    globe_amp_dm: [i64; 8],
    /// A chart's ground runs out into the globe's over this distance.
    pub blend_dm: i64,
    /// Global building grid of the planet (docs/konzepte/bauraster.md).
    pub grid: grid::PlanetGrid,
    net_params: NetParams,
    /// The long-distance network, built when it is first asked for.
    net: OnceLock<Network>,
}

/// The planet built last in this process: a reload and the tests ask for
/// the same one again. Only one is kept, so the planet of an earlier game
/// does not stay in memory.
static BUILT: Mutex<Option<(u64, PlanetGen, Arc<World>)>> = Mutex::new(None);

/// Values of the long-distance network from `content/worldgen`.
pub fn net_params(n: &content::NetworkGen) -> NetParams {
    NetParams {
        rail_max_rise_permille: n.rail_max_rise_permille,
        rail_detour_percent: n.rail_detour_percent,
        rail_stations: n.rail_stations as usize,
        airport_ring_m: (i64::from(n.airport_ring_m.0), i64::from(n.airport_ring_m.1)),
        second_airport_road_m: i64::from(n.second_airport_road_m),
        second_airport_min_towns: n.second_airport_min_towns as usize,
        lane_reuse_permille: n.lane_reuse_permille,
        shallow_cost_permille: n.shallow_cost_permille,
        speed_kmh: [n.road_kmh, n.rail_kmh, n.sea_kmh, n.air_kmh],
    }
}

/// Generator parameters of a planet from `content/worldgen`.
pub fn planet_params(g: &PlanetGen) -> Params {
    Params {
        radius_m: i64::from(g.radius_m),
        cells: g.cells as usize,
        land_permille: g.land_permille,
        plates: g.plates as usize,
        countries: g.countries as usize,
        cities_per_country: g.cities_per_country as usize,
        capital_spacing_m: i64::from(g.capital_spacing_m),
        city_spacing_m: (i64::from(g.city_spacing_m.0), i64::from(g.city_spacing_m.1)),
        capital_region_m: i64::from(g.capital_region_m),
        coast_reach_m: i64::from(g.coast_reach_m),
        shortcut_m: i64::from(g.shortcut_m),
        border_clearance_m: i64::from(g.border_clearance_m),
        crossing_per_border_m: i64::from(g.crossing_per_border_m),
        crossings_max: g.crossings_max as usize,
        crossing_spacing_m: i64::from(g.crossing_spacing_m),
        country_area_km2: u64::from(g.country_area_km2),
        lead_biome_km2: g.lead_biome_km2,
        peak_dm: g.peak_dm as i32,
        erosion_rounds: g.erosion_rounds,
        strict: g.strict,
        grid: g.grid_params(),
        seam_clearance_m: i64::from(g.seam_clearance_m),
    }
}

fn fine_params(t: &TerrainGen, hill_amp_dm: u32) -> FineParams {
    let f: &FineGen = &t.fine;
    let pair = |p: (u32, u32)| (i64::from(p.0), i64::from(p.1));
    FineParams {
        half_m: i64::from(f.half_m),
        node_m: i64::from(f.node_m),
        hill_cell_m: i64::from(t.hill_cell_m),
        hill_amp_dm: i64::from(hill_amp_dm),
        bump_cell_m: i64::from(t.bump_cell_m),
        bump_amp_dm: i64::from(t.bump_amplitude_dm),
        coast_cell_m: i64::from(f.coast_cell_m),
        coast_swing_permille: i64::from(f.coast_swing_permille),
        shore_band_permille: i64::from(f.shore_band_permille),
        land_min_dm: i64::from(f.land_min_dm),
        beach_below_dm: i64::from(f.beach_below_dm),
        cliff_above_dm: i64::from(f.cliff_above_dm),
        sea_depth_max_dm: i64::from(f.sea_depth_max_dm),
        lake_depth_dm: i64::from(f.lake_depth_dm),
        freeboard_dm: i64::from(f.freeboard_dm),
        shore_kind_dm: i64::from(f.shore_kind_dm),
        centre_pad_m: i64::from(f.centre_pad_m),
        river_width_permille: i64::from(f.river_width_permille),
        river_width_dm: pair(f.river_width_dm),
        river_depth_permille: i64::from(f.river_depth_permille),
        river_depth_dm: pair(f.river_depth_dm),
        river_incision_dm: i64::from(f.river_incision_dm),
        bank_m: i64::from(t.bank_width_m),
        bank_slope_m: i64::from(f.bank_slope_m),
        valley_m: i64::from(f.valley_m),
        river_jitter_permille: i64::from(f.river_jitter_permille),
    }
}

/// The planet's biomes in the order of their numbers.
const GLOBE_BIOMES: [Biome; 8] = [
    Biome::Ocean,
    Biome::Lake,
    Biome::Ice,
    Biome::Alpine,
    Biome::Boreal,
    Biome::Temperate,
    Biome::Arid,
    Biome::Tropical,
];

/// Ground at a point of the globe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlobeGround {
    pub spot: Spot,
    /// Coarse cell of the planet at the point.
    pub cell: u32,
    /// The city whose chart reaches the point, with the point on it, and
    /// the share of the chart's ground in thousandths: 1000 on the chart,
    /// falling to 0 across the band around it.
    pub chart: Option<(usize, ChartPos, u16)>,
}

/// Content id of a biome countries can have.
pub fn biome_id(b: Biome) -> BiomeId {
    BiomeId(
        match b {
            Biome::Boreal => "boreal",
            Biome::Arid => "arid",
            Biome::Tropical => "tropical",
            Biome::Alpine => "alpine",
            _ => "temperate",
        }
        .to_string(),
    )
}

/// Name of a planet biome in queries.
pub fn biome_name(b: Biome) -> &'static str {
    match b {
        Biome::Ocean => "ocean",
        Biome::Lake => "lake",
        Biome::Ice => "ice",
        Biome::Alpine => "alpine",
        Biome::Boreal => "boreal",
        Biome::Temperate => "temperate",
        Biome::Arid => "arid",
        Biome::Tropical => "tropical",
    }
}

impl Land {
    /// The planet of a seed and the ground of its first `cities` towns:
    /// the capitals of all countries first, then the other towns in turn.
    /// With `countries` only the towns of the first that many countries
    /// count (test worlds with several towns in one country).
    /// A save game names the `attempt` that gave its planet, so loading
    /// builds that one attempt instead of searching again.
    pub fn build(
        seed: u64,
        content: &ContentSet,
        worldgen: &str,
        planet: &str,
        cities: u16,
        countries: Option<u16>,
        attempt: Option<u32>,
    ) -> Result<Land, WorldError> {
        let wg = &content.worldgen[worldgen];
        let gen_params = &wg.planets[planet];
        let world = {
            let mut built = BUILT.lock().expect("planet cache");
            match built.as_ref().filter(|(s, g, w)| {
                *s == seed && g == gen_params && attempt.is_none_or(|a| a == w.attempt)
            }) {
                Some((_, _, w)) => w.clone(),
                None => {
                    // Free the old planet before the new one is built.
                    *built = None;
                    let params = planet_params(gen_params);
                    let w = Arc::new(match attempt {
                        Some(a) => planet::generate::attempt_world(seed, a, &params),
                        None => planet::generate(seed, &params, gen_params.attempts),
                    });
                    *built = Some((seed, gen_params.clone(), w.clone()));
                    w
                }
            }
        };
        // Towns are sorted by country, capital first: take them rank by rank.
        let per = (gen_params.cities_per_country as usize).max(1);
        let mut order: Vec<usize> = (0..world.cities.len())
            .filter(|&i| countries.is_none_or(|n| u16::from(world.cities[i].country) < n))
            .collect();
        order.sort_by_key(|&i| {
            let rank = world.cities[..i]
                .iter()
                .filter(|c| c.country == world.cities[i].country)
                .count();
            (rank.min(per), world.cities[i].country, i)
        });
        if usize::from(cities) > order.len() {
            return Err(WorldError::TooFewTowns {
                wanted: cities,
                found: order.len() as u16,
            });
        }
        let towns: Vec<u16> = order[..usize::from(cities)]
            .iter()
            .map(|&i| i as u16)
            .collect();
        let charts = towns
            .iter()
            .map(|&t| {
                let town = &world.cities[t as usize];
                let biome = biome_id(world.lead_biome[town.country as usize]);
                let amp = content.biomes[&biome].hill_amplitude_dm;
                Fine::new(&world, town.origin, &fine_params(&wg.terrain, amp))
            })
            .collect();
        let n = &gen_params.network;
        let charts: Vec<Fine> = charts;
        let anchors = charts
            .iter()
            .map(|f| planet::cube::normalize(f.chart.on_sphere(ChartPos { x_dm: 0, y_dm: 0 })))
            .collect();
        Ok(Land {
            grid: world.build_grid.clone(),
            anchors,
            world,
            towns,
            charts,
            globe_params: fine_params(&wg.terrain, 0),
            globe_amp_dm: GLOBE_BIOMES.map(|b| match b {
                Biome::Ocean | Biome::Lake => 0,
                _ => i64::from(content.biomes[&biome_id(b)].hill_amplitude_dm),
            }),
            blend_dm: i64::from(wg.terrain.fine.globe_blend_m) * 10,
            net_params: net_params(n),
            net: OnceLock::new(),
        })
    }

    /// Roads, rails, sea lanes and air routes of the planet. They follow
    /// from the world alone, so they are built on demand and never stored.
    pub fn network(&self) -> &Network {
        self.net
            .get_or_init(|| Network::build(&self.world, &self.net_params))
    }

    /// Ground of the planet outside the charts of the cities.
    pub fn globe(&self) -> Globe<'_> {
        Globe::new(&self.world, &self.globe_params, self.globe_amp_dm)
    }

    /// Origin of a city on the building grid, on a line of the large step.
    /// A local point of the city lies at `grid.offset(origin, x_dm, y_dm)`.
    pub fn origin(&self, face: u8) -> grid::GridPos {
        self.charts[usize::from(face)].chart.origin
    }

    /// Rows from a city's origin to the seam south of it and north of it.
    pub fn seam_rows(&self, face: u8) -> (i32, i32) {
        self.grid.rows_to_seams(self.grid.row_of(self.origin(face)))
    }

    /// The city whose chart, widened by `margin_dm`, holds a direction from
    /// the planet's centre, with the point on that chart. Where charts
    /// overlap (towns stand that close on small planets only), the city
    /// whose origin is nearest has the point.
    pub fn chart_at(&self, dir: V3, margin_dm: i64) -> Option<(usize, ChartPos)> {
        let radius_dm = self.world.grid.radius_m * 10;
        self.charts
            .iter()
            .zip(&self.anchors)
            .enumerate()
            .filter_map(|(i, (f, anchor))| {
                let reach = f.params.half_m * 10 + margin_dm;
                // Cheap first: the corner of the widened chart is no farther
                // than this from the origin, a row being 5 % wide at most.
                let gap = planet::cube::length(planet::cube::sub(dir, *anchor)) * radius_dm
                    / planet::UNIT;
                if gap > reach * 3 / 2 {
                    return None;
                }
                let p = f.chart.project(dir);
                let off = i64::from(p.x_dm).abs().max(i64::from(p.y_dm).abs());
                (off <= reach).then_some((off, i, p))
            })
            .min()
            .map(|(_, i, p)| (i, p))
    }

    /// Ground at a direction from the planet's centre (length `UNIT`): the
    /// chart's ground on a city's chart, the globe's ground elsewhere, and
    /// a smooth change from one to the other in a band around every chart,
    /// so that no step shows where a chart ends. `near` is scratch space.
    pub fn ground(&self, dir: V3, near: &mut Vec<u32>) -> GlobeGround {
        self.ground_on(dir, self.chart_at(dir, self.blend_dm), near)
    }

    /// Like `ground`, with the chart the point is read on given: a point
    /// asked for on the chart of one city stays on it where charts overlap.
    pub fn ground_on(
        &self,
        dir: V3,
        chart: Option<(usize, ChartPos)>,
        near: &mut Vec<u32>,
    ) -> GlobeGround {
        let (open, cell) = self.globe().spot(dir, near);
        let Some((i, p)) = chart else {
            return GlobeGround {
                spot: open,
                cell,
                chart: None,
            };
        };
        let fine = &self.charts[i];
        // Beyond its edge the chart repeats the ground of the edge.
        let town = fine.spot(p);
        let over = i64::from(p.x_dm).abs().max(i64::from(p.y_dm).abs()) - fine.params.half_m * 10;
        if over <= 0 {
            return GlobeGround {
                spot: town,
                cell,
                chart: Some((i, p, 1000)),
            };
        }
        let t = (over * 1000 / self.blend_dm.max(1)).clamp(0, 1000);
        let t = t * t * (3000 - 2 * t) / 1_000_000;
        let mix = |a: i32, b: i32| (i64::from(a) + (i64::from(b) - i64::from(a)) * t / 1000) as i32;
        let lead = if t < 500 { town } else { open };
        let height_dm = mix(town.height_dm, open.height_dm);
        // Water stays where the ground lies below its surface.
        let water_dm = lead
            .water_dm
            .or((height_dm <= 0).then_some(0))
            .filter(|&w| height_dm < w);
        let ground = match (water_dm, lead.ground) {
            (Some(_), planet::site::Ground::River) => planet::site::Ground::River,
            (Some(_), _) => planet::site::Ground::Water,
            (None, planet::site::Ground::Water | planet::site::Ground::River) => {
                planet::site::Ground::Shore
            }
            (None, g) => g,
        };
        GlobeGround {
            spot: Spot {
                height_dm,
                ground,
                water_dm,
                relief_dm: mix(town.relief_dm, open.relief_dm),
            },
            cell,
            chart: Some((i, p, (1000 - t) as u16)),
        }
    }

    fn at(x_m: i64, y_m: i64) -> ChartPos {
        let dm = |v: i64| (v * 10).clamp(-(1 << 30), 1 << 30) as i32;
        ChartPos {
            x_dm: dm(x_m),
            y_dm: dm(y_m),
        }
    }

    /// Ground at a point (metres) of a city's chart; open sea on a face
    /// without a city.
    pub fn spot(&self, face: u8, x_m: i64, y_m: i64) -> Spot {
        match self.charts.get(usize::from(face)) {
            Some(f) => f.spot(Self::at(x_m, y_m)),
            None => Spot {
                height_dm: -1,
                ground: planet::site::Ground::Water,
                water_dm: Some(0),
                relief_dm: 0,
            },
        }
    }

    /// Metres from the shore of sea or lake: positive on land.
    pub fn inland_m(&self, face: u8, x_m: i64, y_m: i64) -> i64 {
        match self.charts.get(usize::from(face)) {
            Some(f) => {
                let d = i64::from(f.inland_dm(Self::at(x_m, y_m)));
                if d > 0 { (d / 10).max(1) } else { d / 10 }
            }
            None => -i64::from(u32::MAX),
        }
    }

    /// Sea or lake at this point.
    pub fn is_water(&self, face: u8, x_m: i64, y_m: i64) -> bool {
        self.charts
            .get(usize::from(face))
            .is_none_or(|f| f.is_water(Self::at(x_m, y_m)))
    }

    /// Open sea at this point, not a lake.
    pub fn is_sea(&self, face: u8, x_m: i64, y_m: i64) -> bool {
        self.charts
            .get(usize::from(face))
            .is_none_or(|f| f.is_sea(Self::at(x_m, y_m)))
    }

    /// Half the side of the square of ground a city can see, in metres.
    pub fn half_m(&self, face: u8) -> i64 {
        self.charts
            .get(usize::from(face))
            .map_or(0, |f| f.params.half_m)
    }

    /// Compass headings of the long-distance roads that leave a city.
    pub fn road_headings(&self, city: usize) -> Vec<i64> {
        let town = self.towns[city];
        let chart = &self.charts[city].chart;
        let mut out: Vec<(u16, i64)> = Vec::new();
        for link in &self.world.links {
            let (other, next) = if link.from == town {
                (link.to, link.path.get(1))
            } else if link.to == town {
                (link.from, link.path.iter().rev().nth(1))
            } else {
                continue;
            };
            let Some(at) = next.map(|&c| chart.project(self.world.grid.dirs[c as usize])) else {
                continue;
            };
            out.push((
                other,
                i64::from(compass_deg(at.x_dm.into(), at.y_dm.into())),
            ));
        }
        out.sort_unstable();
        out.into_iter().map(|(_, h)| h).collect()
    }
}
