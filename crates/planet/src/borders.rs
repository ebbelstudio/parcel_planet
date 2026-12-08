//! Border lines of the countries: the edges between coarse cells of
//! different owners, chained to lines, split into sections by kind and
//! smoothed so that no cell raster shows.

use crate::cube::{Grid, NONE, V3, normalize};
use crate::generate::{Biome, NO_COUNTRY, World};
use std::collections::BTreeMap;

/// Other side of a border that is no country.
pub const WILDERNESS: u8 = 255;
pub const SEA: u8 = 254;

/// What a section of a border runs along.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BorderKind {
    /// A big river between the two sides.
    River,
    /// High ground that falls to both sides.
    Ridge,
    /// Open land between two countries.
    Open,
    /// Sea or lake shore of a country.
    Coast,
    /// Edge of a country towards land that belongs to nobody.
    Wilderness,
}

impl BorderKind {
    pub fn name(self) -> &'static str {
        match self {
            BorderKind::River => "river",
            BorderKind::Ridge => "ridge",
            BorderKind::Open => "open",
            BorderKind::Coast => "coast",
            BorderKind::Wilderness => "wilderness",
        }
    }
}

/// A stretch of one kind; neighbouring sections share their end point.
#[derive(Clone, Debug)]
pub struct Section {
    pub kind: BorderKind,
    /// Directions from the centre of the planet, length `UNIT`.
    pub points: Vec<V3>,
}

/// A border between a country and its other side, as one chain of sections.
#[derive(Clone, Debug)]
pub struct BorderLine {
    /// The country with the lower number.
    pub country: u8,
    /// The other country, `WILDERNESS` or `SEA`.
    pub other: u8,
    /// A closed line ends where it began.
    pub closed: bool,
    pub sections: Vec<Section>,
    /// Length along the cell edges.
    pub length_m: i64,
}

const RIVER_BORDER_FLOW: u32 = 120_000;
/// A ridge stands this high and this far above the ground two cells away.
const RIDGE_MIN_DM: i32 = 3_000;
const RIDGE_RISE_DM: i32 = 400;

/// Owner of a cell as a border sees it.
fn owner(w: &World, c: usize) -> u8 {
    if w.country[c] != NO_COUNTRY {
        w.country[c]
    } else if w.height_dm[c] <= 0 || w.biome[c] == Biome::Lake {
        SEA
    } else {
        WILDERNESS
    }
}

/// A corner of the grid, named by the cells that meet in it.
type Corner = [u32; 4];

fn corner(grid: &Grid, c: u32, k: usize) -> Corner {
    // `k` is odd: the corner between the edge neighbours k-1 and k+1.
    let n = &grid.nbr[c as usize];
    let mut cells = [c, n[(k + 7) % 8], n[k], n[(k + 1) % 8]];
    cells.sort_unstable();
    cells
}

fn corner_dir(grid: &Grid, corner: &Corner) -> V3 {
    let mut sum = [0i64; 3];
    for &c in corner.iter().filter(|&&c| c != NONE) {
        for (s, d) in sum.iter_mut().zip(grid.dirs[c as usize]) {
            *s += d;
        }
    }
    normalize(sum)
}

fn kind_of(w: &World, a: usize, k: usize, b: usize, other: u8) -> BorderKind {
    if other == SEA {
        return BorderKind::Coast;
    }
    if other == WILDERNESS {
        return BorderKind::Wilderness;
    }
    if w.flow[a].max(w.flow[b]) >= RIVER_BORDER_FLOW {
        return BorderKind::River;
    }
    let grid = &w.grid;
    let behind_a = grid.nbr[a][(k + 4) % 8] as usize;
    let behind_b = grid.nbr[b][k] as usize;
    let top = w.surface_dm[a].max(w.surface_dm[b]);
    if top >= RIDGE_MIN_DM
        && w.surface_dm[behind_a] + RIDGE_RISE_DM <= top
        && w.surface_dm[behind_b] + RIDGE_RISE_DM <= top
    {
        return BorderKind::Ridge;
    }
    BorderKind::Open
}

/// One round of corner cutting; the ends of an open line stay.
fn smooth(points: &[V3], closed: bool) -> Vec<V3> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mix = |a: V3, b: V3| normalize([a[0] * 3 + b[0], a[1] * 3 + b[1], a[2] * 3 + b[2]]);
    let mut out = Vec::with_capacity(points.len() * 2);
    let n = points.len();
    if closed {
        // The first point repeats at the end.
        for i in 0..n - 1 {
            let (a, b) = (points[i], points[i + 1]);
            out.push(mix(a, b));
            out.push(mix(b, a));
        }
        out.push(out[0]);
    } else {
        out.push(points[0]);
        for i in 0..n - 1 {
            let (a, b) = (points[i], points[i + 1]);
            if i > 0 {
                out.push(mix(a, b));
            }
            if i + 2 < n {
                out.push(mix(b, a));
            }
        }
        out.push(points[n - 1]);
    }
    out
}

/// All border lines of a world, in a fixed order.
///
/// `level` thins the lines for far views: 0 keeps every point of the
/// smoothed line, each further level keeps every second point of the one
/// before. `coast` adds the shores of the countries.
pub fn border_lines(w: &World, level: u32, coast: bool) -> Vec<BorderLine> {
    let grid = &w.grid;
    // Edges per pair of owners: two corners and the kind.
    type Edge = (Corner, Corner, BorderKind);
    let mut by_pair: BTreeMap<(u8, u8), Vec<Edge>> = BTreeMap::new();
    for c in 0..grid.cells() {
        let a = owner(w, c);
        for k in [0usize, 2] {
            let n = grid.nbr[c][k] as usize;
            let b = owner(w, n);
            if a == b || a.min(b) >= SEA {
                continue;
            }
            let (lo, hi) = (a.min(b), a.max(b));
            if hi == SEA && !coast {
                continue;
            }
            let from = corner(grid, c as u32, (k + 7) % 8);
            let to = corner(grid, c as u32, k + 1);
            by_pair
                .entry((lo, hi))
                .or_default()
                .push((from, to, kind_of(w, c, k, n, hi)));
        }
    }
    let edge_m = grid.radius_m * 157 / 100 / grid.n as i64;
    let mut lines = Vec::new();
    for ((country, other), edges) in by_pair {
        let mut at: BTreeMap<Corner, Vec<usize>> = BTreeMap::new();
        for (i, e) in edges.iter().enumerate() {
            at.entry(e.0).or_default().push(i);
            at.entry(e.1).or_default().push(i);
        }
        let mut used = vec![false; edges.len()];
        // Open lines first, from their ends; what is left are rings.
        let ends: Vec<Corner> = at
            .iter()
            .filter(|(_, e)| e.len() != 2)
            .map(|(c, _)| *c)
            .collect();
        let starts = ends
            .into_iter()
            .chain(at.keys().copied().collect::<Vec<_>>());
        for start in starts {
            while let Some(&first) = at[&start].iter().find(|&&e| !used[e]) {
                let mut corners = vec![start];
                let mut kinds = Vec::new();
                let (mut here, mut edge) = (start, first);
                loop {
                    used[edge] = true;
                    let e = &edges[edge];
                    here = if e.0 == here { e.1 } else { e.0 };
                    corners.push(here);
                    kinds.push(e.2);
                    // A line ends at a fork or a loose end.
                    if here == start || at[&here].len() != 2 {
                        break;
                    }
                    match at[&here].iter().find(|&&n| !used[n]) {
                        Some(&n) => edge = n,
                        None => break,
                    }
                }
                let closed = here == start;
                let mut sections: Vec<Section> = Vec::new();
                let mut i = 0;
                while i < kinds.len() {
                    let mut j = i;
                    while j < kinds.len() && kinds[j] == kinds[i] {
                        j += 1;
                    }
                    let raw: Vec<V3> = corners[i..=j].iter().map(|c| corner_dir(grid, c)).collect();
                    let whole = closed && i == 0 && j == kinds.len();
                    let mut points = smooth(&smooth(&raw, whole), whole);
                    for _ in 0..level {
                        let last = points.len() - 1;
                        points = points
                            .iter()
                            .enumerate()
                            .filter(|(n, _)| n % 2 == 0 || *n == last)
                            .map(|(_, p)| *p)
                            .collect();
                    }
                    sections.push(Section {
                        kind: kinds[i],
                        points,
                    });
                    i = j;
                }
                lines.push(BorderLine {
                    country,
                    other,
                    closed,
                    sections,
                    length_m: kinds.len() as i64 * edge_m,
                });
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::{attempt_world, tests::small};

    #[test]
    fn borders_are_whole_and_end_at_a_fork_or_close() {
        for seed in [1, 2, 3] {
            let w = attempt_world(seed, 0, &small());
            let lines = border_lines(&w, 0, true);
            assert!(!lines.is_empty());
            // Every edge between two owners is in exactly one line.
            let mut edges = 0i64;
            for c in 0..w.grid.cells() {
                for k in [0usize, 2] {
                    let (a, b) = (owner(&w, c), owner(&w, w.grid.nbr[c][k] as usize));
                    edges += i64::from(a != b && a.min(b) < SEA);
                }
            }
            let edge_m = w.grid.radius_m * 157 / 100 / w.grid.n as i64;
            assert_eq!(
                lines.iter().map(|l| l.length_m).sum::<i64>(),
                edges * edge_m
            );
            for l in &lines {
                assert!(l.country < l.other);
                // Sections hang together.
                for pair in l.sections.windows(2) {
                    assert_eq!(pair[0].points.last(), pair[1].points.first());
                    assert_ne!(pair[0].kind, pair[1].kind);
                }
                let first = l.sections[0].points[0];
                let last = *l.sections.last().unwrap().points.last().unwrap();
                assert_eq!(l.closed, first == last, "{l:?}");
            }
            // Thinned lines keep their ends.
            let far = border_lines(&w, 2, true);
            assert_eq!(far.len(), lines.len());
            for (a, b) in lines.iter().zip(&far) {
                assert_eq!(a.sections[0].points[0], b.sections[0].points[0]);
                assert!(b.sections[0].points.len() <= a.sections[0].points.len());
            }
            assert_eq!(
                format!("{lines:?}"),
                format!("{:?}", border_lines(&w, 0, true))
            );
        }
    }

    #[test]
    fn countries_have_no_exclaves_and_every_cell_a_district() {
        for seed in [1, 2, 3] {
            let w = attempt_world(seed, 0, &small());
            let cells = w.grid.cells();
            // Pieces of a country per land mass.
            let mut seen = vec![false; cells];
            let mut pieces = std::collections::BTreeSet::new();
            for start in 0..cells {
                if w.country[start] == NO_COUNTRY || seen[start] {
                    continue;
                }
                assert!(
                    pieces.insert((w.country[start], w.landmass[start])),
                    "country {} has two pieces on one land mass",
                    w.country[start]
                );
                let mut stack = vec![start];
                seen[start] = true;
                while let Some(c) = stack.pop() {
                    for k in [0, 2, 4, 6] {
                        let n = w.grid.nbr[c][k] as usize;
                        if w.country[n] == w.country[start] && !seen[n] {
                            seen[n] = true;
                            stack.push(n);
                        }
                    }
                }
            }
            // Districts: every town owns its own cell.
            let mut rank = [0u8; 8];
            for city in &w.cities {
                assert_eq!(w.district[city.cell as usize], rank[city.country as usize]);
                rank[city.country as usize] += 1;
            }
            for c in 0..cells {
                if w.country[c] == NO_COUNTRY {
                    assert_eq!(w.district[c], u8::MAX);
                }
            }
        }
    }
}
