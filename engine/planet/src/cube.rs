//! Cube sphere grid: six faces of `n × n` cells with an equi-angular mapping
//! (the face coordinate is an angle, placed on the cube by its tangent).
//! Neighbours across the 12 edges and at the 8 corners come from one table.

/// Fixed-point one: unit vectors have this length.
pub const UNIT: i64 = 1 << 20;
pub type V3 = [i64; 3];
/// No cell (missing diagonal neighbour at a cube corner).
pub const NONE: u32 = u32::MAX;

/// Normal and the two in-face axes of each face. Faces 4 and 5 hold the poles.
const FACES: [(V3, V3, V3); 6] = [
    ([1, 0, 0], [0, 1, 0], [0, 0, 1]),
    ([-1, 0, 0], [0, -1, 0], [0, 0, 1]),
    ([0, 1, 0], [-1, 0, 0], [0, 0, 1]),
    ([0, -1, 0], [1, 0, 0], [0, 0, 1]),
    ([0, 0, 1], [0, 1, 0], [-1, 0, 0]),
    ([0, 0, -1], [0, 1, 0], [1, 0, 0]),
];

/// Steps to the eight neighbours, counter-clockwise from +x. Even indices
/// are the four edge neighbours.
pub const STEPS: [(i32, i32); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

pub fn dot(a: V3, b: V3) -> i64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn length(a: V3) -> i64 {
    (dot(a, a) as u64).isqrt() as i64
}

/// Scales a vector to length `UNIT`.
pub fn normalize(a: V3) -> V3 {
    let l = length(a).max(1);
    [a[0] * UNIT / l, a[1] * UNIT / l, a[2] * UNIT / l]
}

const FIX: i128 = 1 << 40;
const PI_4: i128 = (std::f64::consts::FRAC_PI_4 * (1u64 << 40) as f64) as i128;

/// tan(num / den · π/4) × UNIT for |num| ≤ den, by integer Taylor series.
fn tan_fixed(num: i64, den: i64) -> i64 {
    let x = PI_4 * i128::from(num) / i128::from(den);
    let x2 = x * x / FIX;
    let (mut sin, mut cos) = (x, FIX);
    let (mut ts, mut tc) = (x, FIX);
    for k in 1..14i128 {
        tc = -tc * x2 / FIX / ((2 * k - 1) * (2 * k));
        ts = -ts * x2 / FIX / ((2 * k) * (2 * k + 1));
        cos += tc;
        sin += ts;
    }
    (sin * i128::from(UNIT) / cos) as i64
}

/// Direction (length `UNIT`) of a point of a cube face. The face runs from
/// `-den` to `den` along both of its axes, in equal steps of the angle; cell
/// corner `k` of a face with `n` cells per edge lies at `2k - n` of `n`.
pub fn face_dir(face: usize, a: i64, b: i64, den: i64) -> V3 {
    let (nrm, u, v) = FACES[face];
    let (ta, tb) = (tan_fixed(a, den), tan_fixed(b, den));
    normalize(std::array::from_fn(|k| {
        nrm[k] * UNIT + u[k] * ta + v[k] * tb
    }))
}

/// Normal and the two in-face axes of a cube face.
pub fn face_axes(face: usize) -> (V3, V3, V3) {
    FACES[face]
}

pub struct Grid {
    /// Cells per face edge.
    pub n: usize,
    pub radius_m: i64,
    /// tan of the cell borders, `n + 1` values from -UNIT to UNIT.
    tan_edge: Vec<i64>,
    /// Unit vector of each cell centre.
    pub dirs: Vec<V3>,
    /// Eight neighbours of each cell in the order of `STEPS`.
    pub nbr: Vec<[u32; 8]>,
    /// Cell area in thousandths of a square kilometre.
    pub area: Vec<u32>,
}

impl Grid {
    pub fn new(n: usize, radius_m: i64) -> Grid {
        assert!(
            n >= 4 && n.is_multiple_of(2),
            "cells per face edge must be even"
        );
        let ni = n as i64;
        let tan_edge: Vec<i64> = (0..=ni).map(|k| tan_fixed(2 * k - ni, ni)).collect();
        let tan_mid: Vec<i64> = (0..ni).map(|k| tan_fixed(2 * k + 1 - ni, ni)).collect();
        let cells = 6 * n * n;
        let mut dirs = Vec::with_capacity(cells);
        for (nrm, u, v) in FACES {
            for y in 0..n {
                for x in 0..n {
                    let (a, b) = (tan_mid[x], tan_mid[y]);
                    dirs.push(normalize([
                        nrm[0] * UNIT + u[0] * a + v[0] * b,
                        nrm[1] * UNIT + u[1] * a + v[1] * b,
                        nrm[2] * UNIT + u[2] * a + v[2] * b,
                    ]));
                }
            }
        }
        let mut nbr = vec![[NONE; 8]; cells];
        for f in 0..6 {
            for y in 0..n {
                for x in 0..n {
                    let c = f * n * n + y * n + x;
                    for (k, &(dx, dy)) in STEPS.iter().enumerate() {
                        nbr[c][k] =
                            neighbour(n, f, x as i64 + i64::from(dx), y as i64 + i64::from(dy));
                    }
                }
            }
        }
        let r_km = radius_m / 1000;
        let area = (0..cells)
            .map(|c| {
                let dx = length(sub(dirs[nbr[c][0] as usize], dirs[c]));
                let dy = length(sub(dirs[nbr[c][2] as usize], dirs[c]));
                ((((dx * r_km) >> 10) * ((dy * r_km) >> 10) * 1000) >> 20) as u32
            })
            .collect();
        Grid {
            n,
            radius_m,
            tan_edge,
            dirs,
            nbr,
            area,
        }
    }

    pub fn cells(&self) -> usize {
        6 * self.n * self.n
    }

    /// Cell that contains a direction (any length).
    pub fn cell_of(&self, d: V3) -> u32 {
        let (mut best, mut face) = (i64::MIN, 0);
        for (f, (nrm, _, _)) in FACES.iter().enumerate() {
            let s = dot(d, *nrm);
            if s > best {
                (best, face) = (s, f);
            }
        }
        let (nrm, u, v) = FACES[face];
        let h = dot(d, nrm).max(1);
        let idx = |axis: V3| {
            let t = dot(d, axis) * UNIT / h;
            self.tan_edge[1..self.n].partition_point(|&e| e <= t)
        };
        (face * self.n * self.n + idx(v) * self.n + idx(u)) as u32
    }

    /// Distance between two cell centres in metres (chord, close to the arc
    /// for the distances the generator compares).
    pub fn dist_m(&self, a: u32, b: u32) -> i64 {
        (length(sub(self.dirs[a as usize], self.dirs[b as usize])) * self.radius_m) >> 20
    }
}

/// Neighbour of a face cell, also across an edge. On the doubled cube
/// lattice a cell centre is `n·N + u·(2x+1−N) + v·(2y+1−N)`; a step over an
/// edge lands on the first cell row of the adjoining face.
fn neighbour(n: usize, f: usize, x: i64, y: i64) -> u32 {
    let ni = n as i64;
    let (in_x, in_y) = ((0..ni).contains(&x), (0..ni).contains(&y));
    if in_x && in_y {
        return (f as i64 * ni * ni + y * ni + x) as u32;
    }
    if !in_x && !in_y {
        return NONE;
    }
    let (nrm, u, v) = FACES[f];
    let cu = if in_x {
        2 * x + 1 - ni
    } else if x < 0 {
        -ni
    } else {
        ni
    };
    let cv = if in_y {
        2 * y + 1 - ni
    } else if y < 0 {
        -ni
    } else {
        ni
    };
    let q: V3 = std::array::from_fn(|k| nrm[k] * (ni - 1) + u[k] * cu + v[k] * cv);
    for (g, (n2, u2, v2)) in FACES.iter().enumerate() {
        if dot(q, *n2) == ni {
            let x2 = (dot(q, *u2) + ni - 1) / 2;
            let y2 = (dot(q, *v2) + ni - 1) / 2;
            return (g as i64 * ni * ni + y2 * ni + x2) as u32;
        }
    }
    unreachable!("a step over one edge always lands on a face")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_are_symmetric_across_all_edges_and_corners() {
        let g = Grid::new(8, 25_000);
        for c in 0..g.cells() {
            let mut edge = 0;
            for k in 0..8 {
                let m = g.nbr[c][k];
                if m == NONE {
                    continue;
                }
                assert!(g.nbr[m as usize].contains(&(c as u32)), "cell {c} step {k}");
                edge += usize::from(k % 2 == 0);
            }
            assert_eq!(edge, 4, "every cell has four edge neighbours");
        }
        let missing = (0..g.cells()).filter(|&c| g.nbr[c].contains(&NONE)).count();
        assert_eq!(
            missing, 24,
            "three cells at each of the eight corners lack one diagonal"
        );
    }

    #[test]
    fn neighbours_are_close_on_the_sphere() {
        let g = Grid::new(16, 150_000);
        let inner = g.dist_m(0, 1).max(g.dist_m(8 * 16 + 8, 8 * 16 + 9));
        for c in 0..g.cells() {
            for k in [0, 2, 4, 6] {
                let d = g.dist_m(c as u32, g.nbr[c][k]);
                assert!(d > 0 && d <= inner * 3 / 2, "cell {c} step {k}: {d} m");
            }
        }
    }

    #[test]
    fn every_cell_centre_maps_back_to_its_cell() {
        let g = Grid::new(16, 150_000);
        for c in 0..g.cells() {
            assert_eq!(g.cell_of(g.dirs[c]), c as u32);
        }
    }

    #[test]
    fn tangent_table_spans_the_face() {
        assert_eq!(tan_fixed(0, 4), 0);
        assert!((tan_fixed(4, 4) - UNIT).abs() <= 2);
        assert!((tan_fixed(-4, 4) + UNIT).abs() <= 2);
    }
}
