//! Weather: wind (Beaufort and direction), precipitation and storm cells.
//!
//! A pure function of seed, place and game time, like the terrain: nothing
//! is stored, so every client and tool computes the same weather. Weather
//! regions are cells of `region_cell_m`; values change every
//! `change_minutes` and are blended in between; over the sea the wind is a
//! little stronger. Storm cells are born over the sea, move in straight lines
//! across a cube face and raise wind and rain inside their radius.

use crate::rng::roll;
use crate::terrain::{Terrain, value_noise};
use serde::{Deserialize, Serialize};

const SALT_WIND: u64 = 11;
const SALT_DIR: u64 = 12;
const SALT_RAIN: u64 = 13;
const SALT_STORM: u64 = 14;

/// Weather at one place and time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Weather {
    /// Wind force on the Beaufort scale, 0 to 12.
    pub wind_bft: u8,
    /// Direction the wind comes from, degrees clockwise from north (0..360).
    pub wind_dir_deg: u16,
    /// 0 dry, 1 light, 2 moderate, 3 heavy.
    pub precipitation: u8,
}

impl Weather {
    /// Same force, same precipitation and the wind from the same of eight
    /// compass sectors: small turns of the wind are not news.
    pub fn same_as(&self, other: &Weather) -> bool {
        let sector = |d: u16| (d + 22) % 360 / 45;
        self.wind_bft == other.wind_bft
            && self.precipitation == other.precipitation
            && sector(self.wind_dir_deg) == sector(other.wind_dir_deg)
    }
}

/// A storm cell at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Storm {
    pub face: u8,
    pub x_m: i64,
    pub y_m: i64,
    pub radius_m: u32,
    /// Direction of travel, degrees clockwise from north.
    pub heading_deg: u16,
    pub speed_kmh: u32,
}

impl Terrain<'_> {
    /// Weather at a point (metres) at a game second.
    pub fn weather_at(&self, face: u8, x: i64, y: i64, second: u64) -> Weather {
        let w = self.weather;
        let biome = self.biome_at(face, x, y);
        let step = u64::from(w.change_minutes.max(1)) * 60;
        let (slot, into) = (second / step, (second % step) as i64);
        let blend = |salt: u64| {
            let a = value_noise(self.seed ^ slot, salt, face, x, y, w.region_cell_m);
            let b = value_noise(self.seed ^ (slot + 1), salt, face, x, y, w.region_cell_m);
            let n = a + (b - a) * into / step as i64; // -1024..=1024
            ((n + 1024) * 1000 / 2048) as u32 // 0..=1000
        };
        let (lo, hi) = biome.wind_bft;
        let mut wind = lo + (blend(SALT_WIND) * u32::from(hi - lo + 1) / 1001) as u8;
        if self.coast.is_sea(face, x, y) {
            wind += w.sea_wind_bonus_bft;
        }
        let mut dir = (blend(SALT_DIR) * 360 / 1001) as u16;
        let rain = blend(SALT_RAIN);
        let mut precipitation = if rain >= biome.rain_permille {
            0
        } else if rain * 3 < biome.rain_permille {
            3
        } else if rain * 3 < biome.rain_permille * 2 {
            2
        } else {
            1
        };

        for s in self.storms_at(face, second) {
            let (dx, dy) = (x - s.x_m, y - s.y_m);
            let d = ((dx * dx + dy * dy) as u64).isqrt();
            let r = u64::from(s.radius_m);
            if d < r {
                // Full force in the centre, three Beaufort less at the edge.
                let force = w.storm_bft.saturating_sub((d * 3 / r) as u8);
                if force > wind {
                    wind = force;
                    dir = (s.heading_deg + 180) % 360;
                }
                precipitation = 3;
            }
        }
        Weather {
            wind_bft: wind.min(12),
            wind_dir_deg: dir,
            precipitation,
        }
    }

    /// Storm cells active on a face at a game second.
    pub fn storms_at(&self, face: u8, second: u64) -> Vec<Storm> {
        let w = self.weather;
        let day = second / 86_400;
        let mut out = Vec::new();
        // Storms of yesterday may still be moving today.
        for d in day.saturating_sub(1)..=day {
            for k in 0..u64::from(w.storms_per_face_per_day) {
                let r = |n: u64| {
                    roll(
                        self.seed ^ (SALT_STORM << 56),
                        u64::from(face),
                        d,
                        k << 8 | n,
                    )
                };
                let pick =
                    |n: u64, (lo, hi): (u32, u32)| u64::from(lo) + r(n) % (u64::from(hi - lo) + 1);
                let start = d * 86_400 + r(0) % 86_400;
                let hours = pick(1, w.storm_hours);
                if second < start || second >= start + hours * 3600 {
                    continue;
                }
                // Storms are born over the sea around the countries of the face.
                let area = i64::from(w.storm_area_m);
                let (bx0, by0, bx1, by1) = self.coast.face_bbox(face).unwrap_or((0, 0, 0, 0));
                let span = |lo: i64, hi: i64, v: u64| {
                    lo - area + (v % (hi - lo + 2 * area + 1) as u64) as i64
                };
                let start_at =
                    |t: u64| (span(bx0, bx1, r(16 + 2 * t)), span(by0, by1, r(17 + 2 * t)));
                let (x0, y0) = (0..8)
                    .map(start_at)
                    .find(|&(x, y)| self.coast.is_sea(face, x, y))
                    .unwrap_or_else(|| start_at(0));
                let dir = (r(4) % 16) as usize;
                let speed = pick(5, w.storm_speed_kmh);
                let radius = pick(6, w.storm_radius_m) as u32;
                // Metres travelled: km/h × seconds / 3.6.
                let travelled = (speed * (second - start) * 10 / 36) as i64;
                let (cx, cy) = crate::terrain::DIRS[dir];
                out.push(Storm {
                    face,
                    x_m: x0 + cx * travelled / 1000,
                    y_m: y0 + cy * travelled / 1000,
                    radius_m: radius,
                    // DIRS start east and turn counter-clockwise.
                    heading_deg: ((90 + 360 - dir as u64 * 360 / 16) % 360) as u16,
                    speed_kmh: speed as u32,
                });
            }
        }
        out
    }
}
