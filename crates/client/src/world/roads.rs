//! Streets of the city view.
//!
//! The simulation has no road network yet. Its world generator puts buildings
//! on a square plot grid (`plot_spacing_m`) around the city centre, so until
//! roads come from the simulation the view draws a street along every plot
//! edge that borders at least one built plot, and travellers follow those
//! streets (Manhattan paths, as the design prescribes for trips in a city).
//! This is display only: nothing here feeds back into the game.

use super::terrain::HeightGrid;
use std::collections::HashSet;

/// Built plots on the plot grid of one city.
#[derive(Clone, Debug)]
pub struct PlotGrid {
    pub spacing: i64,
    pub cx: i64,
    pub cy: i64,
    built: HashSet<(i64, i64)>,
}

impl PlotGrid {
    pub fn new(spacing: i64, cx: i64, cy: i64) -> Self {
        Self {
            spacing: spacing.max(1),
            cx,
            cy,
            built: HashSet::new(),
        }
    }

    pub fn plot_of(&self, x: i64, y: i64) -> (i64, i64) {
        let s = self.spacing;
        (
            (x - self.cx + s / 2).div_euclid(s),
            (y - self.cy + s / 2).div_euclid(s),
        )
    }

    pub fn add_building(&mut self, x: i64, y: i64) {
        let p = self.plot_of(x, y);
        self.built.insert(p);
    }

    /// Street segments as (x0, y0, x1, y1) in face metres, each one plot long.
    pub fn segments(&self) -> Vec<(i64, i64, i64, i64)> {
        let s = self.spacing;
        let half = s / 2;
        let mut out = Vec::new();
        let mut plots: Vec<(i64, i64)> = self.built.iter().copied().collect();
        plots.sort_unstable();
        let mut seen = HashSet::new();
        for (k, j) in plots {
            let (px, py) = (self.cx + k * s, self.cy + j * s);
            // The four edges of this plot; a shared edge is listed once.
            for (key, seg) in [
                ((2 * k + 1, 2 * j), (px + half, py - half, px + half, py + half)),
                ((2 * k - 1, 2 * j), (px - half, py - half, px - half, py + half)),
                ((2 * k, 2 * j + 1), (px - half, py + half, px + half, py + half)),
                ((2 * k, 2 * j - 1), (px - half, py - half, px + half, py - half)),
            ] {
                if seen.insert(key) {
                    out.push(seg);
                }
            }
        }
        out
    }

    /// Path along the streets from one building to another: out to the street
    /// east of the start plot, along it to the street north of the target plot,
    /// along that to the target, then in.
    pub fn path(&self, from: (i64, i64), to: (i64, i64)) -> Vec<(f64, f64)> {
        let half = self.spacing / 2;
        let (fp, tp) = (self.plot_of(from.0, from.1), self.plot_of(to.0, to.1));
        let street_x = self.cx + fp.0 * self.spacing + half;
        let street_y = self.cy + tp.1 * self.spacing + half;
        let pts = [
            from,
            (street_x, from.1),
            (street_x, street_y),
            (to.0, street_y),
            to,
        ];
        let mut out: Vec<(f64, f64)> = Vec::with_capacity(pts.len());
        for (x, y) in pts {
            let p = (x as f64, y as f64);
            if out.last() != Some(&p) {
                out.push(p);
            }
        }
        out
    }
}

/// One piece of the street kit, placed in face metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StreetPiece {
    /// Straight between two junctions, centred at (x, y); `along_x` when it
    /// runs east-west.
    Straight { x: f64, y: f64, along_x: bool },
    /// Junction at a grid corner. Arms south, west, north, east (the order of
    /// `procgen::roads::Arms`: +Z, -X, -Z, +X in the scene).
    Junction { x: i64, y: i64, arms: [bool; 4] },
}

impl PlotGrid {
    /// Street kit pieces: a junction at every corner where streets meet and a
    /// straight on every street segment between them.
    pub fn pieces(&self) -> Vec<StreetPiece> {
        let mut arms: std::collections::BTreeMap<(i64, i64), [bool; 4]> = Default::default();
        let mut out = Vec::new();
        for (x0, y0, x1, y1) in self.segments() {
            let along_x = y0 == y1;
            let (a, b) = ((x0.min(x1), y0.min(y1)), (x0.max(x1), y0.max(y1)));
            // From a: the arm towards b is east (x) or north (y); from b the opposite.
            let (from_a, from_b) = if along_x { (3, 1) } else { (2, 0) };
            arms.entry(a).or_default()[from_a] = true;
            arms.entry(b).or_default()[from_b] = true;
            out.push(StreetPiece::Straight {
                x: (x0 + x1) as f64 / 2.0,
                y: (y0 + y1) as f64 / 2.0,
                along_x,
            });
        }
        out.extend(
            arms.into_iter()
                .map(|((x, y), arms)| StreetPiece::Junction { x, y, arms }),
        );
        out
    }
}

/// Terrain cells covered by street surface.
#[derive(Clone, Debug, Default)]
pub struct RoadCells {
    nx: usize,
    cells: Vec<bool>,
}

impl RoadCells {
    pub fn build(grid: &HeightGrid, plots: &PlotGrid, half_width: i64) -> Self {
        let (nx, ny) = (grid.cells_x(), grid.cells_y());
        let mut cells = vec![false; nx * ny];
        let step = grid.step;
        let to_cell = |v: i64, origin: i64, n: usize| -> usize {
            ((v - origin).div_euclid(step)).clamp(0, n as i64) as usize
        };
        for (x0, y0, x1, y1) in plots.segments() {
            let (ax, bx) = (x0.min(x1) - half_width, x0.max(x1) + half_width);
            let (ay, by) = (y0.min(y1) - half_width, y0.max(y1) + half_width);
            for j in to_cell(ay, grid.y0, ny)..to_cell(by, grid.y0, ny) {
                for i in to_cell(ax, grid.x0, nx)..to_cell(bx, grid.x0, nx) {
                    cells[j * nx + i] = true;
                }
            }
        }
        Self { nx, cells }
    }

    pub fn contains(&self, i: usize, j: usize) -> bool {
        self.cells.get(j * self.nx + i).copied().unwrap_or(false)
    }

    pub fn contains_point(&self, grid: &HeightGrid, x: f64, y: f64) -> bool {
        grid.cell_of(x, y).is_some_and(|(i, j)| self.contains(i, j))
    }
}

/// Point at `fraction` (0..=1) of a polyline's length, with the direction of
/// the segment it lies on.
pub fn along(path: &[(f64, f64)], fraction: f64) -> ((f64, f64), (f64, f64)) {
    let len: f64 = path
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum();
    let Some(&first) = path.first() else {
        return ((0.0, 0.0), (0.0, 1.0));
    };
    if path.len() < 2 || len <= 0.0 {
        return (first, (0.0, 1.0));
    }
    let mut rest = fraction.clamp(0.0, 1.0) * len;
    for w in path.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let seg = dx.hypot(dy);
        if seg <= 0.0 {
            continue;
        }
        if rest <= seg {
            let t = rest / seg;
            return ((w[0].0 + dx * t, w[0].1 + dy * t), (dx / seg, dy / seg));
        }
        rest -= seg;
    }
    let n = path.len();
    let (a, b) = (path[n - 2], path[n - 1]);
    let seg = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
    (b, ((b.0 - a.0) / seg, (b.1 - a.1) / seg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plots_share_edges_once() {
        let mut g = PlotGrid::new(40, 1000, 0);
        g.add_building(1000, 0);
        g.add_building(1040, 0);
        assert_eq!(g.plot_of(1040, 0), (1, 0));
        // Two plots side by side: 4 + 4 edges, one shared.
        assert_eq!(g.segments().len(), 7);
    }

    #[test]
    fn pieces_join_at_junctions_with_matching_arms() {
        let mut g = PlotGrid::new(40, 0, 0);
        g.add_building(0, 0);
        g.add_building(40, 0);
        let pieces = g.pieces();
        let straights = pieces.iter().filter(|p| matches!(p, StreetPiece::Straight { .. })).count();
        assert_eq!(straights, 7);
        let junction = |x, y| {
            pieces.iter().find_map(|p| match *p {
                StreetPiece::Junction { x: jx, y: jy, arms } if (jx, jy) == (x, y) => Some(arms),
                _ => None,
            })
        };
        // Corner south-west of the first plot: streets go north and east.
        assert_eq!(junction(-20, -20), Some([false, false, true, true]));
        // Between the two plots on the south side: a T (west, north, east).
        assert_eq!(junction(20, -20), Some([false, true, true, true]));
        // Centre line between both plots on the north side: west, east, south.
        assert_eq!(junction(20, 20), Some([true, true, false, true]));
    }

    #[test]
    fn paths_run_on_streets_and_end_at_the_target() {
        let mut g = PlotGrid::new(40, 0, 0);
        g.add_building(0, 0);
        g.add_building(80, 120);
        let p = g.path((0, 0), (80, 120));
        assert_eq!(p.first(), Some(&(0.0, 0.0)));
        assert_eq!(p.last(), Some(&(80.0, 120.0)));
        assert!(p.contains(&(20.0, 140.0)));
        // Only axis-parallel legs.
        assert!(p.windows(2).all(|w| w[0].0 == w[1].0 || w[0].1 == w[1].1));
    }

    #[test]
    fn along_walks_the_polyline() {
        let path = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let (p, d) = along(&path, 0.25);
        assert_eq!(p, (5.0, 0.0));
        assert_eq!(d, (1.0, 0.0));
        let (p, d) = along(&path, 0.75);
        assert_eq!(p, (10.0, 5.0));
        assert_eq!(d, (0.0, 1.0));
        assert_eq!(along(&path, 2.0).0, (10.0, 10.0));
    }
}
