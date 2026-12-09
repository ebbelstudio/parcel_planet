//! Terrain: height, ground kind and scatter objects at any point.
//!
//! The ground is a pure function of the seed and the content, so it is never
//! stored: the client and headless tools compute the same values on demand.
//! Integer arithmetic only, like the rest of the simulation.
//!
//! Shape and water come from the planet (`crate::land`): every city has a
//! flat chart of the ground around it, and the `face` of a position names
//! that chart. This module dresses the ground: grass, soil, sand, rock and
//! snow by biome, and what grows on it.
//!
//! Sea level is height 0. Dry land is always at least 1 dm above it; rivers
//! and lakes have their own water level.

use crate::land::{GlobeGround, Land};
use crate::rng::roll;
use crate::world::{City, Country, River};
use content::{Biome, ContentSet, Ground, OceanGen, TerrainGen, WeatherGen};
use planet::fine::Spot;
use planet::site::Ground as Shape;
use serde::{Deserialize, Serialize};

/// Fixed-point scale of the noise functions (1.0 = 1024).
const ONE: i64 = 1024;

/// 16 directions as (cos, sin) × 1000, starting east, counter-clockwise.
pub(crate) const DIRS: [(i64, i64); 16] = [
    (1000, 0),
    (924, 383),
    (707, 707),
    (383, 924),
    (0, 1000),
    (-383, 924),
    (-707, 707),
    (-924, 383),
    (-1000, 0),
    (-924, -383),
    (-707, -707),
    (-383, -924),
    (0, -1000),
    (383, -924),
    (707, -707),
    (924, -383),
];

/// Salts that keep the noise layers independent.
const SALT_SOIL: u64 = 3;
const SALT_BANK: u64 = 4;
const SALT_SCATTER: u64 = 5;

/// Height of the sea surface.
pub const SEA_LEVEL_DM: i32 = 0;

/// Terrain at one point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    pub height_dm: i32,
    pub ground: Ground,
    /// Water surface above river beds, lake floors and the sea floor.
    pub water_dm: Option<i32>,
}

/// One scatter object (grass tuft, bush, tree, rock).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScatterItem {
    pub model: String,
    pub x_dm: i64,
    pub y_dm: i64,
    pub rot_deg: u16,
}

/// Read-only view for terrain lookups.
pub struct Terrain<'a> {
    pub seed: u64,
    pub content: &'a ContentSet,
    pub params: &'a TerrainGen,
    pub weather: &'a WeatherGen,
    pub coast: Coast<'a>,
    pub cities: &'a [City],
    pub countries: &'a [Country],
    pub rivers: &'a [River],
    pub land: &'a Land,
}

/// Shores of sea and lakes on the charts of the cities.
#[derive(Clone, Copy)]
pub struct Coast<'a> {
    land: &'a Land,
    pub params: &'a OceanGen,
}

impl<'a> Coast<'a> {
    pub fn new(land: &'a Land, params: &'a OceanGen) -> Self {
        Coast { land, params }
    }

    /// Metres from the shore: positive on land, zero or negative on the
    /// water. Exact near the shore, capped at about half a kilometre.
    pub fn inland_m(&self, face: u8, x: i64, y: i64) -> i64 {
        self.land.inland_m(face, x, y)
    }

    /// Standing water at this point: the sea or a lake.
    pub fn is_sea(&self, face: u8, x: i64, y: i64) -> bool {
        self.land.is_water(face, x, y)
    }

    /// Bounding box (min x, min y, max x, max y) of the ground a face knows.
    pub fn face_bbox(&self, face: u8) -> Option<(i64, i64, i64, i64)> {
        let h = self.land.half_m(face);
        (h > 0).then_some((-h, -h, h, h))
    }
}

impl Terrain<'_> {
    /// Biome of the country whose city owns this face.
    pub fn biome_at(&self, face: u8, _x: i64, _y: i64) -> &Biome {
        let city = self
            .cities
            .get(usize::from(face))
            .or_else(|| self.cities.first())
            .expect("a world has cities");
        let country = &self.countries[city.country.index()];
        &self.content.biomes[&country.biome]
    }

    /// Height and ground kind at a point in metres.
    pub fn sample(&self, face: u8, x: i64, y: i64) -> Sample {
        let g = self.params;
        let spot = self.land.spot(face, x, y);
        let biome = self.biome_at(face, x, y);
        self.dress(&spot, biome, false, |salt| {
            permille(self.seed, salt, face, x, y, g.soil_cell_m)
        })
    }

    /// Ground kind of a spot in a biome. `patch` rolls the thousandths that
    /// scatter soil and sand in patches.
    fn dress(&self, spot: &Spot, biome: &Biome, ice: bool, patch: impl Fn(u64) -> u32) -> Sample {
        let ground = match spot.ground {
            Shape::Water | Shape::River => Ground::Water,
            Shape::Shore => {
                // Beaches by the sea, sand or soil on the banks inland.
                let beach = i64::from(spot.height_dm) <= i64::from(self.params.fine.shore_kind_dm);
                if beach || patch(SALT_BANK) < biome.bank_sand_permille {
                    Ground::Sand
                } else {
                    Ground::Soil
                }
            }
            Shape::Dry => {
                let relief = i64::from(spot.relief_dm);
                if ice || biome.snow_above_dm.is_some_and(|s| relief > i64::from(s)) {
                    Ground::Snow
                } else if relief > i64::from(biome.rock_above_dm) {
                    Ground::Rock
                } else if patch(SALT_SOIL) < biome.soil_permille {
                    Ground::Soil
                } else if biome.grass_is_sand {
                    Ground::Sand
                } else {
                    Ground::Grass
                }
            }
        };
        Sample {
            height_dm: spot.height_dm,
            ground,
            water_dm: spot.water_dm,
        }
    }

    /// Height and ground kind at a direction from the planet's centre, with
    /// what the land knows about the point. On a city's chart this is the
    /// ground of `sample`; elsewhere the biome of the planet's cell dresses
    /// the ground, without patches of soil. `near` is scratch space.
    pub fn globe_sample(&self, dir: planet::V3, near: &mut Vec<u32>) -> (Sample, GlobeGround) {
        self.dress_globe(self.land.ground(dir, near))
    }

    /// Ground kind of a point of the globe.
    pub fn dress_globe(&self, at: GlobeGround) -> (Sample, GlobeGround) {
        if let Some((city, p, 1000)) = at.chart {
            // Ground kinds are dealt per metre of the chart.
            let m = |v: i32| i64::from(v + 5).div_euclid(10);
            let (x, y) = (m(p.x_dm), m(p.y_dm));
            let biome = self.biome_at(city as u8, x, y);
            let sample = self.dress(&at.spot, biome, false, |salt| {
                permille(self.seed, salt, city as u8, x, y, self.params.soil_cell_m)
            });
            return (sample, at);
        }
        let kind = self.land.world.biome[at.cell as usize];
        let biome = &self.content.biomes[&crate::land::biome_id(kind)];
        let sample = self.dress(&at.spot, biome, kind == planet::Biome::Ice, |_| 1000);
        (sample, at)
    }

    /// Scatter objects in a rectangle (metres, `x0..x1`, `y0..y1`), on a
    /// fixed grid so that every query of the same spot gives the same items.
    pub fn scatter(&self, face: u8, x0: i64, y0: i64, x1: i64, y1: i64) -> Vec<ScatterItem> {
        let cell = i64::from(self.params.scatter_cell_m);
        let mut out = Vec::new();
        let (cx0, cy0) = (x0.div_euclid(cell), y0.div_euclid(cell));
        let (cx1, cy1) = ((x1 - 1).div_euclid(cell), (y1 - 1).div_euclid(cell));
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                let (mx, my) = (cx * cell + cell / 2, cy * cell + cell / 2);
                let sample = self.sample(face, mx, my);
                let biome = self.biome_at(face, mx, my);
                let Some((_, list)) = biome.scatter.iter().find(|(g, _)| *g == sample.ground)
                else {
                    continue;
                };
                for (k, sc) in list.iter().enumerate() {
                    // Expected count per cell in thousandths.
                    let milli = u64::from(sc.per_hectare) * (cell * cell) as u64 / 10;
                    let r = cell_roll(self.seed, SALT_SCATTER, face, cx, cy, k as u64);
                    let count = milli / 1000 + u64::from(r % 1000 < milli % 1000);
                    for n in 0..count {
                        let r = cell_roll(
                            self.seed,
                            SALT_SCATTER,
                            face,
                            cx,
                            cy,
                            (k as u64) << 16 | (n + 1),
                        );
                        let cell_dm = cell * 10;
                        let x_dm = cx * cell_dm + (r % cell_dm as u64) as i64;
                        let y_dm = cy * cell_dm + ((r >> 20) % cell_dm as u64) as i64;
                        if x_dm < x0 * 10 || x_dm >= x1 * 10 || y_dm < y0 * 10 || y_dm >= y1 * 10 {
                            continue;
                        }
                        out.push(ScatterItem {
                            model: sc.model.clone(),
                            x_dm,
                            y_dm,
                            rot_deg: ((r >> 40) % 360) as u16,
                        });
                    }
                }
            }
        }
        out
    }
}

/// Distance in metres to the nearest river on this face, with the river.
pub fn nearest_river(rivers: &[River], face: u8, x: i64, y: i64) -> Option<(u64, &River)> {
    let mut best: Option<(u64, &River)> = None;
    for r in rivers.iter().filter(|r| r.face == face) {
        let reach = best.map_or(i64::MAX, |(d, _)| d as i64);
        let (bx0, by0, bx1, by1) = r.bbox;
        let out_x = (i64::from(bx0) - x).max(x - i64::from(bx1)).max(0);
        let out_y = (i64::from(by0) - y).max(y - i64::from(by1)).max(0);
        if out_x.max(out_y) > reach {
            continue;
        }
        let d2 = r
            .points
            .windows(2)
            .map(|w| segment_dist2(w[0], w[1], x, y))
            .min()
            .unwrap_or(u64::MAX);
        let d = d2.isqrt();
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, r));
        }
    }
    best
}

/// Squared distance from point `p` to segment `a`–`b`.
pub(crate) fn segment_dist2(a: (i32, i32), b: (i32, i32), px: i64, py: i64) -> u64 {
    let (ax, ay) = (i64::from(a.0), i64::from(a.1));
    let (dx, dy) = (i64::from(b.0) - ax, i64::from(b.1) - ay);
    let len2 = dx * dx + dy * dy;
    let (qx, qy) = if len2 == 0 {
        (ax, ay)
    } else {
        let t = ((px - ax) * dx + (py - ay) * dy).clamp(0, len2);
        (ax + dx * t / len2, ay + dy * t / len2)
    };
    ((px - qx) * (px - qx) + (py - qy) * (py - qy)) as u64
}

fn cell_roll(seed: u64, salt: u64, face: u8, cx: i64, cy: i64, k: u64) -> u64 {
    roll(
        seed ^ (salt << 56) ^ (u64::from(face) << 48),
        cx as u64,
        cy as u64,
        k,
    )
}

fn lattice(seed: u64, salt: u64, face: u8, ix: i64, iy: i64) -> i64 {
    (cell_roll(seed, salt, face, ix, iy, 0) % (2 * ONE as u64 + 1)) as i64 - ONE
}

fn smooth(f: i64) -> i64 {
    f * f * (3 * ONE - 2 * f) / (ONE * ONE)
}

/// Smooth value noise in `-1024..=1024` with lattice spacing `cell` metres.
pub fn value_noise(seed: u64, salt: u64, face: u8, x: i64, y: i64, cell: u32) -> i64 {
    let cell = i64::from(cell.max(1));
    let (ix, iy) = (x.div_euclid(cell), y.div_euclid(cell));
    let sx = smooth(x.rem_euclid(cell) * ONE / cell);
    let sy = smooth(y.rem_euclid(cell) * ONE / cell);
    let l = |dx: i64, dy: i64| lattice(seed, salt, face, ix + dx, iy + dy);
    let (a, b, c, d) = (l(0, 0), l(1, 0), l(0, 1), l(1, 1));
    let top = a * ONE + (b - a) * sx;
    let bottom = c * ONE + (d - c) * sx;
    (top * ONE + (bottom - top) * sy) / (ONE * ONE)
}

/// Noise mapped to `0..=1000`.
fn permille(seed: u64, salt: u64, face: u8, x: i64, y: i64, cell: u32) -> u32 {
    ((value_noise(seed, salt, face, x, y, cell) + ONE) * 1000 / (2 * ONE)) as u32
}

/// Rivers farther away than this never matter for a town.
const NEAR_RIVER_MARGIN_M: i64 = 2000;

/// The rivers that can matter for a town laid out around `centre_m` within
/// `radius_m`: every terrain sample searches the nearest river, and the
/// rest of the face can never be the nearest one within reach of a bank.
pub fn rivers_near(rivers: &[River], face: u8, centre_m: (i32, i32), radius_m: u32) -> Vec<River> {
    let reach_m = i64::from(radius_m) * 10 * 3 / 20 + 100 + NEAR_RIVER_MARGIN_M;
    let (mx, my) = (i64::from(centre_m.0), i64::from(centre_m.1));
    rivers
        .iter()
        .filter(|r| {
            let (x0, y0, x1, y1) = r.bbox;
            r.face == face
                && i64::from(x0) <= mx + reach_m
                && i64::from(x1) >= mx - reach_m
                && i64::from(y0) <= my + reach_m
                && i64::from(y1) >= my - reach_m
        })
        .cloned()
        .collect()
}

/// The ground of a town for the engine's town layout (`townkit`): sea,
/// rivers and banks from coast and rivers, heights from the terrain.
pub struct TownGround<'t, 'a> {
    pub t: &'t Terrain<'a>,
    pub streets: &'t content::StreetGen,
}

impl townkit::town::SiteGround for TownGround<'_, '_> {
    fn kind(&self, face: u8, mx: i64, my: i64) -> u8 {
        use townkit::town::{BANK, DRY, RIVER, SEA};
        let g = self.t.params;
        let clear = i64::from(g.plot_clearance_m);
        let inland = self.t.coast.inland_m(face, mx, my);
        if inland <= 0 {
            return SEA;
        }
        if let Some((d, r)) = nearest_river(self.t.rivers, face, mx, my) {
            let half = u64::from(r.width_m / 2);
            if d <= half {
                return if r.width_m > self.streets.bridge_max_m { SEA } else { RIVER };
            }
            if d <= half + u64::from(g.bank_width_m + g.plot_clearance_m) {
                return BANK;
            }
        }
        if inland <= clear {
            return BANK;
        }
        if self.t.sample(face, mx, my).ground == Ground::Water {
            return RIVER;
        }
        DRY
    }

    fn height_dm(&self, face: u8, mx: i64, my: i64) -> i32 {
        self.t.sample(face, mx, my).height_dm
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_is_smooth_bounded_and_continuous_across_cells() {
        let mut prev = value_noise(7, 1, 0, -500, 3, 100);
        for x in -499..500 {
            let v = value_noise(7, 1, 0, x, 3, 100);
            assert!((-ONE..=ONE).contains(&v));
            assert!((v - prev).abs() <= 64, "jump at x={x}: {prev} -> {v}");
            prev = v;
        }
    }

    #[test]
    fn segment_distance() {
        assert_eq!(segment_dist2((0, 0), (10, 0), 5, 3), 9);
        assert_eq!(segment_dist2((0, 0), (10, 0), -4, 3), 25);
        assert_eq!(segment_dist2((0, 0), (0, 0), 3, 4), 25);
    }
}

