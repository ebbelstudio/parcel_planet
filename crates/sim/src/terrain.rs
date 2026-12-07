//! Terrain: height, ground kind and scatter objects at any point.
//!
//! The ground is a pure function of the seed, the content, the cities and the
//! rivers, so it is never stored: the client and headless tools compute the
//! same values on demand. Integer arithmetic only, like the rest of the
//! simulation.
//!
//! Sea level is height 0. Land is always at least 1 dm above it; the sea
//! floor lies below it. Every country is a land strip along the line through
//! its cities; everything farther away is sea.

use crate::rng::roll;
use crate::world::{City, Country, River, WorldPos};
use content::{Biome, ContentSet, Ground, OceanGen, TerrainGen, WeatherGen};
use protocol::ids::CountryId;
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
const SALT_HILL: u64 = 1;
const SALT_BUMP: u64 = 2;
const SALT_SOIL: u64 = 3;
const SALT_BANK: u64 = 4;
const SALT_SCATTER: u64 = 5;
const SALT_COAST: u64 = 6;

/// Height of the sea surface.
pub const SEA_LEVEL_DM: i32 = 0;

/// Terrain at one point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sample {
    pub height_dm: i32,
    pub ground: Ground,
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
}

/// Coast lines: how far a point lies inland (positive) or out at sea
/// (negative). Built from the city centres, so world generation can use it
/// before the cities exist in full.
#[derive(Clone)]
pub struct Coast<'a> {
    seed: u64,
    pub params: &'a OceanGen,
    spines: Vec<Spine>,
}

/// Piece of a country's city line: face and segment end points in metres.
type Spine = (u8, (i32, i32), (i32, i32));

impl<'a> Coast<'a> {
    /// Cities as (country, centre) in id order; each joins the previous city
    /// of its country on the same face.
    pub fn new(
        seed: u64,
        params: &'a OceanGen,
        cities: impl IntoIterator<Item = (CountryId, WorldPos)>,
    ) -> Self {
        let mut last: Vec<(CountryId, WorldPos)> = Vec::new();
        let mut spines = Vec::new();
        for (country, p) in cities {
            let here = (p.x_m, p.y_m);
            match last
                .iter_mut()
                .find(|(c, q)| *c == country && q.face == p.face)
            {
                Some((_, prev)) => {
                    spines.push((p.face, (prev.x_m, prev.y_m), here));
                    *prev = p;
                }
                None => {
                    spines.push((p.face, here, here));
                    last.push((country, p));
                }
            }
        }
        Coast {
            seed,
            params,
            spines,
        }
    }

    /// Metres from the shore: positive on land, zero or negative at sea.
    pub fn inland_m(&self, face: u8, x: i64, y: i64) -> i64 {
        let Some(d2) = self
            .spines
            .iter()
            .filter(|s| s.0 == face)
            .map(|&(_, a, b)| segment_dist2(a, b, x, y))
            .min()
        else {
            return -i64::from(u32::MAX);
        };
        let o = self.params;
        let swing = value_noise(self.seed, SALT_COAST, face, x, y, o.coast_cell_m)
            * i64::from(o.coast_noise_m)
            / ONE;
        i64::from(o.coast_m) + swing - d2.isqrt() as i64
    }

    pub fn is_sea(&self, face: u8, x: i64, y: i64) -> bool {
        self.inland_m(face, x, y) <= 0
    }

    /// Bounding box (min x, min y, max x, max y) of the city lines on a face.
    pub fn face_bbox(&self, face: u8) -> Option<(i64, i64, i64, i64)> {
        self.spines
            .iter()
            .filter(|s| s.0 == face)
            .flat_map(|&(_, a, b)| [a, b])
            .fold(None, |acc, (x, y)| {
                let (x, y) = (i64::from(x), i64::from(y));
                Some(match acc {
                    None => (x, y, x, y),
                    Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                })
            })
    }
}

impl Terrain<'_> {
    /// Biome of the country whose city is nearest on this face.
    pub fn biome_at(&self, face: u8, x: i64, y: i64) -> &Biome {
        let city = self
            .cities
            .iter()
            .filter(|c| c.center.face == face)
            .min_by_key(|c| {
                let dx = i64::from(c.center.x_m) - x;
                let dy = i64::from(c.center.y_m) - y;
                (dx * dx + dy * dy, c.id)
            })
            .or_else(|| self.cities.first())
            .expect("a world has cities");
        let country = &self.countries[city.country.index()];
        &self.content.biomes[&country.biome]
    }

    /// Height and ground kind at a point in metres.
    pub fn sample(&self, face: u8, x: i64, y: i64) -> Sample {
        let g = self.params;
        let o = self.coast.params;
        let bump = value_noise(self.seed, SALT_BUMP, face, x, y, g.bump_cell_m);
        let inland = self.coast.inland_m(face, x, y);
        if inland <= 0 {
            // The sea floor falls over the shelf to its full depth.
            let out = (-inland).min(i64::from(o.shelf_m));
            let depth = 1
                + i64::from(o.depth_dm) * out / i64::from(o.shelf_m)
                + (bump + ONE) * i64::from(g.bump_amplitude_dm) / (2 * ONE);
            return Sample {
                height_dm: clamp_i32(i64::from(SEA_LEVEL_DM) - depth),
                ground: Ground::Water,
            };
        }

        let biome = self.biome_at(face, x, y);
        let hill = value_noise(self.seed, SALT_HILL, face, x, y, g.hill_cell_m);
        // Relief around zero decides rock and snow; the land itself is
        // lifted above the sea and slopes down to the shore.
        let relief = hill * i64::from(biome.hill_amplitude_dm) / ONE
            + bump * i64::from(g.bump_amplitude_dm) / ONE;
        let mut height = relief
            + i64::from(biome.hill_amplitude_dm)
            + i64::from(g.bump_amplitude_dm)
            + i64::from(SEA_LEVEL_DM)
            + 1;
        let ramp = i64::from(o.shore_ramp_m);
        if inland < ramp {
            height = 1 + (height - 1) * inland / ramp;
        }

        if let Some((dist, river)) = nearest_river(self.rivers, face, x, y) {
            let half = u64::from(river.width_m / 2);
            let bank = u64::from(g.bank_width_m);
            let depth = i64::from(g.river_depth_dm);
            if dist <= half {
                return Sample {
                    height_dm: clamp_i32(height - depth),
                    ground: Ground::Water,
                };
            }
            if dist <= half + bank {
                // The bank slopes down to the water.
                let into = (half + bank - dist) as i64;
                height = (height - depth * into / bank.max(1) as i64).max(1);
                let sand = permille(self.seed, SALT_BANK, face, x, y, g.soil_cell_m)
                    < biome.bank_sand_permille;
                return Sample {
                    height_dm: clamp_i32(height),
                    ground: if sand { Ground::Sand } else { Ground::Soil },
                };
            }
        }

        let ground = if inland <= i64::from(o.beach_m) {
            Ground::Sand
        } else if biome.snow_above_dm.is_some_and(|s| relief > i64::from(s)) {
            Ground::Snow
        } else if relief > i64::from(biome.rock_above_dm) {
            Ground::Rock
        } else if permille(self.seed, SALT_SOIL, face, x, y, g.soil_cell_m) < biome.soil_permille {
            Ground::Soil
        } else if biome.grass_is_sand {
            Ground::Sand
        } else {
            Ground::Grass
        };
        Sample {
            height_dm: clamp_i32(height),
            ground,
        }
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

fn clamp_i32(v: i64) -> i32 {
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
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
