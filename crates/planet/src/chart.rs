//! The flat local chart of a city: a tangent plane at the anchor with x to
//! the east and y to the north, in decimetres.

use crate::cube::{UNIT, V3, cross, dot, length, normalize};
use crate::site::ChartPos;

#[derive(Clone, Debug)]
pub struct Chart {
    /// Unit vectors (scale `UNIT`) of the anchor, east and north.
    pub anchor: V3,
    pub east: V3,
    pub north: V3,
    /// Radius of the planet in decimetres.
    pub radius_dm: i64,
}

impl Chart {
    pub fn new(anchor: V3, planet_radius_m: i64) -> Chart {
        let anchor = normalize(anchor);
        let flat = [-anchor[1], anchor[0], 0];
        // At a pole every direction is south; pick one.
        let east = if length(flat) < UNIT / 1024 {
            [0, UNIT, 0]
        } else {
            normalize(flat)
        };
        let north = normalize(cross(anchor, east).map(|v| v >> 20));
        Chart {
            anchor,
            east,
            north,
            radius_dm: planet_radius_m * 10,
        }
    }

    /// Point of the chart in space, decimetres from the planet's centre.
    pub fn space(&self, p: ChartPos) -> V3 {
        let (x, y) = (i64::from(p.x_dm), i64::from(p.y_dm));
        std::array::from_fn(|k| {
            (self.anchor[k] * self.radius_dm + self.east[k] * x + self.north[k] * y) >> 20
        })
    }

    /// The same point pushed out onto the sphere.
    pub fn on_sphere(&self, p: ChartPos) -> V3 {
        let q = self.space(p);
        let len = length(q).max(1);
        q.map(|v| v * self.radius_dm / len)
    }

    /// Chart position of a direction or point in space; `None` on the far
    /// side of the planet. The axes are rounded to 20 bits, so this undoes
    /// `space` only to within a metre.
    pub fn project(&self, d: V3) -> Option<ChartPos> {
        let h = dot(d, self.anchor) >> 10;
        if h <= 0 {
            return None;
        }
        let x = (dot(d, self.east) >> 10) * self.radius_dm / h;
        let y = (dot(d, self.north) >> 10) * self.radius_dm / h;
        let fits = |v: i64| i32::try_from(v).ok();
        Some(ChartPos {
            x_dm: fits(x)?,
            y_dm: fits(y)?,
        })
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

    #[test]
    fn chart_axes_point_east_and_north() {
        let c = Chart::new([UNIT, 0, 0], 350_000);
        assert_eq!(c.east, [0, UNIT, 0]);
        assert_eq!(c.north, [0, 0, UNIT]);
    }

    #[test]
    fn project_undoes_space() {
        let c = Chart::new([UNIT, UNIT / 2, UNIT / 3], 350_000);
        for (x, y) in [(0, 0), (12_345, -6_789), (-80_000, 79_999), (3, 4)] {
            let p = ChartPos { x_dm: x, y_dm: y };
            let back = c.project(c.space(p)).expect("near side");
            assert!(
                (back.x_dm - x).abs() <= 8 && (back.y_dm - y).abs() <= 8,
                "{p:?} -> {back:?}"
            );
            let back = c.project(c.on_sphere(p)).expect("near side");
            assert!(
                (back.x_dm - x).abs() <= 8 && (back.y_dm - y).abs() <= 8,
                "{p:?} -> {back:?}"
            );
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
