//! Ground of the whole globe at any point.
//!
//! The same coarse values, bays and hills the city charts are made of, read
//! straight at a point of the sphere: sea floor, land with hills and lakes.
//! River beds and the dry pad under a town centre exist on the charts only.
//! A pure function of the world, in integers.

use crate::cube::{UNIT, V3, face_dir};
use crate::fine::{Base, FineParams, Spot, base, coarse_at, hill_noise, noise_seed, swing};
use crate::generate::{Biome, World};
use crate::site::Ground;

/// Fixed-point one of the weights.
const ONE: i64 = 1024;

pub struct Globe<'a> {
    pub world: &'a World,
    /// Shore, hills and depths as on the charts; `hill_amp_dm` is not read.
    pub params: &'a FineParams,
    /// Hill amplitude per biome, in the order of `Biome`.
    pub hill_amp_dm: [i64; 8],
    seed: u64,
}

impl<'a> Globe<'a> {
    pub fn new(world: &'a World, params: &'a FineParams, hill_amp_dm: [i64; 8]) -> Self {
        Globe {
            world,
            params,
            hill_amp_dm,
            seed: noise_seed(world),
        }
    }

    /// Ground at a direction from the planet's centre (length `UNIT`) and
    /// the coarse cell it lies in. `near` is scratch space.
    pub fn spot(&self, dir: V3, near: &mut Vec<u32>) -> (Spot, u32) {
        let p = self.params;
        let (mut amp, mut weight) = (0i64, 0i64);
        let coarse = coarse_at(self.world, dir, p.sea_depth_max_dm, near, |c, w| {
            amp += w * self.hill_amp_dm[self.world.biome[c] as usize];
            weight += w;
        });
        let amp = if weight > 0 { amp / weight } else { 0 };
        let radius_dm = self.world.grid.radius_m * 10;
        let q = dir.map(|v| v * radius_dm / UNIT);
        let spot = match base(p, amp, &coarse, swing(p, self.seed, q), ONE, || {
            hill_noise(p, self.seed, q)
        }) {
            Base::Water(spot) => spot,
            Base::Land { h, shore, relief } => Spot {
                height_dm: h as i32,
                ground: if shore { Ground::Shore } else { Ground::Dry },
                water_dm: None,
                relief_dm: relief as i32,
            },
        };
        (spot, coarse.cell)
    }
}

/// One letter per biome, as the globe view and its tiles write them.
pub fn biome_letter(b: Biome) -> char {
    match b {
        Biome::Ocean => 'o',
        Biome::Lake => 'l',
        Biome::Ice => 'i',
        Biome::Alpine => 'a',
        Biome::Boreal => 'b',
        Biome::Temperate => 't',
        Biome::Arid => 'd',
        Biome::Tropical => 'r',
    }
}

/// Highest detail level of a tile: the face edge is cut in two this often.
pub const MAX_LEVEL: u32 = 14;

/// Directions of the `(n + 1)²` corners of a terrain tile, row by row along
/// the first face axis. Level `l` cuts a face into `2^l × 2^l` tiles; the
/// corners of neighbouring tiles and of the levels above are the same
/// points, also across the cube edges.
pub fn tile_dirs(face: usize, level: u32, tx: u32, ty: u32, n: u32) -> Vec<V3> {
    let den = i64::from(n) << level;
    let at = |t: u32, k: u32| 2 * (i64::from(t) * i64::from(n) + i64::from(k)) - den;
    let mut out = Vec::with_capacity(((n + 1) * (n + 1)) as usize);
    for j in 0..=n {
        for i in 0..=n {
            out.push(face_dir(face, at(tx, i), at(ty, j), den));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart::Chart;
    use crate::cube::{length, sub};
    use crate::fine::Fine;
    use crate::generate::attempt_world;
    use crate::generate::tests::small;
    use crate::site::ChartPos;

    const AMP: [i64; 8] = [0, 0, 100, 1600, 700, 400, 300, 350];

    #[test]
    fn tiles_share_their_corners() {
        // Same level: the right edge of a tile is the left edge of the next.
        let (a, b) = (tile_dirs(2, 3, 4, 5, 8), tile_dirs(2, 3, 5, 5, 8));
        for j in 0..=8 {
            assert_eq!(a[j * 9 + 8], b[j * 9]);
        }
        // The level above has every second corner.
        let (coarse, fine) = (tile_dirs(0, 2, 1, 3, 8), tile_dirs(0, 3, 2, 6, 8));
        for j in 0..=4 {
            for i in 0..=4 {
                assert_eq!(coarse[j * 9 + i], fine[2 * j * 9 + 2 * i]);
            }
        }
        // Across a cube edge: face 0 ends in +y where face 2 begins.
        let (e, f) = (tile_dirs(0, 1, 1, 0, 8), tile_dirs(2, 1, 0, 0, 8));
        for j in 0..=8 {
            let d = length(sub(e[j * 9 + 8], f[(8 - j) * 9 + 8]))
                .min(length(sub(e[j * 9 + 8], f[j * 9])));
            assert!(d <= 2, "corner {j} is {d} apart");
        }
    }

    #[test]
    fn tile_corners_are_cell_corners() {
        let w = attempt_world(3, 0, &small());
        let n = w.grid.n as u32;
        // A tile of the whole face with one sample per cell: the middle of
        // four corners lies in the cell they enclose.
        let dirs = tile_dirs(1, 0, 0, 0, n);
        let k = |i: u32, j: u32| dirs[(j * (n + 1) + i) as usize];
        for (i, j) in [(0, 0), (5, 9), (n - 1, n - 1)] {
            let mid: V3 = std::array::from_fn(|a| (k(i, j)[a] + k(i + 1, j + 1)[a]) / 2);
            let cell = w.grid.cell_of(mid);
            assert_eq!(cell, n * n + j * n + i);
        }
    }

    #[test]
    fn globe_ground_follows_the_coarse_world() {
        let w = attempt_world(3, 0, &small());
        let params = FineParams::default();
        let globe = Globe::new(&w, &params, AMP);
        let mut near = Vec::new();
        let (mut land, mut sea) = (0, 0);
        for c in (0..w.grid.cells()).step_by(7) {
            // Deep inside land or sea the centre of a cell is what the cell is.
            let same = w.grid.nbr[c].iter().all(|&n| {
                n != crate::NONE && (w.height_dm[n as usize] > 0) == (w.height_dm[c] > 0)
            });
            if !same {
                continue;
            }
            let (s, cell) = globe.spot(w.grid.dirs[c], &mut near);
            assert_eq!(cell as usize, c);
            if w.height_dm[c] > 0 {
                land += 1;
                assert!(s.height_dm > 0, "cell {c} is land, got {s:?}");
            } else {
                sea += 1;
                assert!(s.height_dm < 0 && s.water_dm == Some(0), "cell {c}: {s:?}");
            }
        }
        assert!(land > 50 && sea > 50, "{land} land, {sea} sea");
    }

    #[test]
    fn globe_ground_has_no_steps() {
        let w = attempt_world(4, 0, &small());
        let params = FineParams::default();
        let globe = Globe::new(&w, &params, AMP);
        let mut near = Vec::new();
        // Walk 40 km over land in steps of 20 m.
        let chart = Chart::new(&w.build_grid, w.cities[0].origin);
        let mut last: Option<i32> = None;
        for k in 0..2000 {
            let p = ChartPos {
                x_dm: k * 200,
                y_dm: k * 70,
            };
            let dir = crate::cube::normalize(chart.on_sphere(p));
            let (s, _) = globe.spot(dir, &mut near);
            if let Some(l) = last {
                assert!(
                    (s.height_dm - l).abs() <= 150,
                    "step at {k}: {l} -> {}",
                    s.height_dm
                );
            }
            last = Some(s.height_dm);
        }
    }

    #[test]
    fn globe_and_chart_agree_away_from_rivers() {
        // Same hill amplitude, far from the pad and from rivers and lakes:
        // the chart reads its coarse values from nodes, the globe at the
        // point, so they differ by little.
        let w = attempt_world(3, 0, &small());
        let params = FineParams {
            half_m: 3_000,
            ..FineParams::default()
        };
        let globe = Globe::new(&w, &params, [params.hill_amp_dm; 8]);
        let mut near = Vec::new();
        let (mut seen, mut close) = (0, 0);
        for city in &w.cities {
            let fine = Fine::new(&w, city.origin, &params);
            for (x, y) in [
                (29_000, 0),
                (-29_000, 12_000),
                (0, -29_000),
                (21_000, 21_000),
            ] {
                let p = ChartPos { x_dm: x, y_dm: y };
                let a = fine.spot(p);
                let dir = crate::cube::normalize(fine.chart.on_sphere(p));
                let (b, _) = globe.spot(dir, &mut near);
                if a.ground != Ground::Dry || b.ground != Ground::Dry {
                    continue;
                }
                seen += 1;
                if (a.height_dm - b.height_dm).abs() <= 60 {
                    close += 1;
                }
            }
        }
        assert!(seen >= 8, "only {seen} dry points");
        assert!(
            close * 10 >= seen * 7,
            "{close} of {seen} points within 6 m"
        );
    }
}
