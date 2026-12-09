//! The local chart of a city: offsets in grid decimetres from the city's
//! origin on the building grid, x to the east and y to the north. The chart
//! lies in the band of its origin; where the ground around a town reaches
//! over a seam, the columns of that band simply run on, so the chart stays
//! one continuous sheet.

use crate::cube::V3;
use crate::site::ChartPos;
use grid::{GridPos, PlanetGrid};

#[derive(Clone, Debug)]
pub struct Chart {
    pub grid: PlanetGrid,
    /// Where the chart's (0, 0) lies on the building grid.
    pub origin: GridPos,
    origin_row: i32,
    /// Highest `y_dm` of the grid: the last decimetre before the north pole.
    top_dm: i32,
}

impl Chart {
    pub fn new(grid: &PlanetGrid, origin: GridPos) -> Chart {
        Chart {
            origin_row: grid.row_of(origin),
            top_dm: grid.rows().1 * grid.row_dm() - 1,
            grid: grid.clone(),
            origin,
        }
    }

    /// Grid position of a chart point. In the band of the origin this is
    /// `PlanetGrid::offset`; in another band it is the point on the same
    /// meridian.
    pub fn grid_pos(&self, p: ChartPos) -> GridPos {
        let y_dm = (self.origin.y_dm + p.y_dm).clamp(-self.top_dm, self.top_dm);
        let at = GridPos { x_dm: 0, y_dm };
        let x_dm = self.grid.transfer_x(
            self.origin.x_dm + p.x_dm,
            self.origin_row,
            self.grid.row_of(at),
        );
        self.grid.wrap(GridPos { x_dm, y_dm })
    }

    /// Point of the chart on the sphere, decimetres from the planet's centre.
    pub fn on_sphere(&self, p: ChartPos) -> V3 {
        self.grid.point_mm(self.grid_pos(p), 0).map(|v| v / 100)
    }

    /// Chart position of a grid position, the short way round the planet.
    pub fn local(&self, g: GridPos) -> ChartPos {
        let (x_dm, y_dm) = self.grid.delta(self.origin, g);
        ChartPos { x_dm, y_dm }
    }

    /// Chart position under a direction or point in space.
    pub fn project(&self, d: V3) -> ChartPos {
        self.local(self.grid.locate_mm(d))
    }
}

/// Compass direction of a step on a chart: degrees clockwise from north
/// (+y), so east (+x) is 90. Accurate to a quarter of a degree.
pub fn compass_deg(dx: i64, dy: i64) -> u16 {
    if dx == 0 && dy == 0 {
        return 0;
    }
    let (ax, ay) = (dx.abs(), dy.abs());
    let (lo, hi) = (ax.min(ay), ax.max(ay));
    let z = lo * 1024 / hi;
    // atan(z) in 1/1024 degrees for z in 0..=1.
    let a = 45 * z + 16_015 * z / 1024 * (1024 - z) / 1024;
    // Angle from the +y axis towards +x within the first quadrant.
    let first = if ax <= ay { a } else { 90 * 1024 - a };
    let deg = match (dx >= 0, dy >= 0) {
        (true, true) => first,
        (true, false) => 180 * 1024 - first,
        (false, false) => 180 * 1024 + first,
        (false, true) => 360 * 1024 - first,
    };
    (((deg + 512) / 1024) % 360) as u16
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Sixteen directions, thousandths.
    pub(crate) const CIRCLE: [(i64, i64); 16] = [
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

    fn grid() -> PlanetGrid {
        PlanetGrid::new(crate::Params::default().grid)
    }

    #[test]
    fn chart_axes_point_east_and_north() {
        let g = grid();
        let origin = g.at_udeg(40_000_000, 10_000_000);
        let c = Chart::new(&g, origin);
        let at = |x, y| c.on_sphere(ChartPos { x_dm: x, y_dm: y });
        let (o, e, n) = (at(0, 0), at(10_000, 0), at(0, 10_000));
        // North raises z, east turns about the z axis and keeps z.
        assert!(n[2] > o[2] + 7_000);
        assert!((e[2] - o[2]).abs() <= 1);
        assert!(o[0] * e[1] - o[1] * e[0] > 0);
        // A kilometre north is a kilometre; east it is within the band's 5 %.
        let dist = |a: V3, b: V3| crate::cube::length(crate::cube::sub(a, b));
        assert!((dist(o, n) - 10_000).abs() <= 2, "{}", dist(o, n));
        assert!((9_500..=10_500).contains(&dist(o, e)), "{}", dist(o, e));
    }

    #[test]
    fn project_undoes_on_sphere() {
        let g = grid();
        // A town in a narrow band: its ground reaches over both seams.
        let (lo, hi) = g.band_rows(grid::BandId(13));
        let origin = g.snap(
            GridPos {
                x_dm: 1_234_560,
                y_dm: (lo + hi) / 2 * g.row_dm(),
            },
            grid::Step::Large,
        );
        let c = Chart::new(&g, origin);
        for (x, y) in [
            (0, 0),
            (12_345, -6_789),
            (-80_000, 79_999),
            (3, 4),
            (80_000, -80_000),
        ] {
            let p = ChartPos { x_dm: x, y_dm: y };
            let back = c.project(c.on_sphere(p));
            assert!(
                (back.x_dm - x).abs() <= 3 && (back.y_dm - y).abs() <= 3,
                "{p:?} -> {back:?}"
            );
            assert_eq!(c.local(c.grid_pos(p)).y_dm, y);
            assert!((c.local(c.grid_pos(p)).x_dm - x).abs() <= 1);
        }
        // In the band of the origin the chart is the grid's offset.
        let p = ChartPos {
            x_dm: -4_320,
            y_dm: 1_280,
        };
        assert_eq!(c.grid_pos(p), g.offset(origin, p.x_dm, p.y_dm));
        // Across the zero meridian the short way.
        let west = Chart::new(&g, GridPos { x_dm: 320, y_dm: 0 });
        let p = ChartPos {
            x_dm: -5_000,
            y_dm: 100,
        };
        assert_eq!(west.local(west.grid_pos(p)), p);
    }

    /// The sheet has no tear: over seams, over the zero meridian and far
    /// from the origin neighbouring points stay neighbours in space.
    #[test]
    fn the_sheet_is_continuous_over_seams_and_the_zero_meridian() {
        let g = PlanetGrid::new(crate::generate::tests::small().grid);
        let span = g.span_dm(g.row_of(g.at_udeg(50_000_000, 0)));
        for x0 in [0, 640, span / 2, span - 640] {
            let origin = g.snap(
                GridPos {
                    x_dm: x0,
                    y_dm: g.at_udeg(50_000_000, 0).y_dm,
                },
                grid::Step::Large,
            );
            let c = Chart::new(&g, origin);
            let dist = |a: V3, b: V3| crate::cube::length(crate::cube::sub(a, b));
            for x in [-80_000, -3_000, 0, 3_000, 80_000] {
                let mut last = c.on_sphere(ChartPos {
                    x_dm: x,
                    y_dm: -80_000,
                });
                for y in (-80_000..=80_000).step_by(40).skip(1) {
                    let at = c.on_sphere(ChartPos { x_dm: x, y_dm: y });
                    assert!(
                        dist(at, last) <= 45,
                        "x0 {x0}, ({x}, {y}): {}",
                        dist(at, last)
                    );
                    last = at;
                    if y % 4_000 == 0 {
                        let east = c.on_sphere(ChartPos {
                            x_dm: x + 40,
                            y_dm: y,
                        });
                        assert!(
                            dist(at, east) <= 60,
                            "x0 {x0}, ({x}, {y}) east: {}",
                            dist(at, east)
                        );
                        let back = c.project(at);
                        assert!(
                            (back.x_dm - x).abs() <= 5 && (back.y_dm - y).abs() <= 5,
                            "x0 {x0}, ({x}, {y}) -> {back:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn compass_runs_clockwise_from_north() {
        assert_eq!(compass_deg(0, 5), 0);
        assert_eq!(compass_deg(5, 5), 45);
        assert_eq!(compass_deg(7, 0), 90);
        assert_eq!(compass_deg(0, -3), 180);
        assert_eq!(compass_deg(-4, 0), 270);
        assert_eq!(compass_deg(-1, 1), 315);
        // 30 degrees: tan = 0.5774.
        assert!(compass_deg(5774, 10_000).abs_diff(30) <= 1);
        assert!(compass_deg(10_000, -5774).abs_diff(120) <= 1);
    }
}
