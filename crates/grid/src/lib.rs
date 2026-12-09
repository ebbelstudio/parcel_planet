//! Global building grid of a planet, after Dyson Sphere Program
//! (docs/konzepte/bauraster.md).
//!
//! Rows run along latitude and are exactly one module high everywhere: row
//! `r` starts at latitude `r / rows_per_quarter · 90°`. Columns run along
//! longitude. So that cells do not shrink towards the poles, the column count
//! changes in steps: the sphere is cut into latitude bands, and within a band
//! every row has the same number of columns. A band starts where a cell
//! would be `1 + tolerance` modules wide and ends where it has shrunk to
//! `1 − tolerance`. The line between two bands is a seam. Column counts are
//! multiples of `col_multiple`, so the meridians (time zone borders) and the
//! coarse grid lines run on cell edges across every seam.
//!
//! Band 0 straddles the equator; bands `1..` lie north, `-1..` south (mirrored).
//! The outermost band of each hemisphere is the ice cap: it reaches to the
//! pole and nothing is built on it.
//!
//! Everything is whole numbers, so the simulation can use it. Positions are
//! [`GridPos`] in grid decimetres: a tenth of a cell's *nominal* size along
//! both axes. The real east–west length of a decimetre depends on the row
//! ([`PlanetGrid::row_factor_permille`]); north–south it is exact.
//!
//! The crate knows no game: it takes its numbers in [`Params`].

#![deny(clippy::float_arithmetic)]

mod fixed;

use fixed::{HALF_PI_Q61, ONE, atan2_q61, isqrt, sin_cos_quarter};

/// Numbers that define a planet grid. Parcel Planet reads them from
/// `content/worldgen/` (`planets.<name>.grid`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Params {
    /// Planet radius in metres.
    pub radius_m: u32,
    /// Rows from the equator to a pole.
    pub rows_per_quarter: u32,
    /// Cell size (row height, nominal cell width) in metres.
    pub module_m: u32,
    /// Greatest stretch or squeeze of a cell's width in a band, per mille.
    pub tolerance_permille: u32,
    /// Every column count is a multiple of this.
    pub col_multiple: u32,
    /// Meridians that run on cell edges through every band; also the time zones.
    pub meridians: u32,
    /// Seams lie on multiples of this many rows.
    pub seam_rows: u32,
    /// First row of the northern ice cap (mirrored south); a multiple of `seam_rows`.
    pub ice_row: u32,
}

impl Params {
    /// Everything wrong with these numbers; empty when the grid can be built.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        let p = self;
        if p.module_m == 0 || p.rows_per_quarter == 0 || p.seam_rows == 0 {
            out.push("module_m, rows_per_quarter and seam_rows must be above 0".into());
            return out;
        }
        // A quarter meridian (π/2 · R) must be the rows within half a module.
        let quarter_mm = 1_570_796_326_794_897_i128 * i128::from(p.radius_m) / 1_000_000_000_000;
        let rows_mm = i128::from(p.rows_per_quarter) * i128::from(p.module_m) * 1000;
        if (quarter_mm - rows_mm).abs() * 2 > i128::from(p.module_m) * 1000 {
            out.push(format!(
                "rows_per_quarter × module_m = {} m, but a quarter meridian is {} m",
                rows_mm / 1000,
                quarter_mm / 1000
            ));
        }
        if !(1..500).contains(&p.tolerance_permille) {
            out.push("tolerance_permille must be 1 to 499".into());
        }
        if p.meridians == 0 || !p.col_multiple.is_multiple_of(p.meridians) {
            out.push("col_multiple must be a multiple of meridians".into());
        }
        if !p.ice_row.is_multiple_of(p.seam_rows)
            || p.ice_row >= p.rows_per_quarter
            || p.ice_row == 0
        {
            out.push("ice_row must be a multiple of seam_rows below rows_per_quarter".into());
        }
        out
    }
}

/// One latitude band, north of the equator (or the equator band); the
/// southern mirror has the same columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Band {
    /// First row (seam at its southern edge, the equator band starts at row 0).
    pub start_row: i32,
    /// Row after the last (the next seam, or the pole for the ice cap).
    pub end_row: i32,
    pub cols: u32,
    pub ice: bool,
}

/// A band: 0 at the equator, positive north, negative south.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BandId(pub i8);

/// A point on the grid in grid decimetres (ten per module): `x_dm` east from
/// the zero meridian (`0 ≤ x_dm < cols × 10 × module_m` of its band),
/// `y_dm` north from the equator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct GridPos {
    pub x_dm: i32,
    pub y_dm: i32,
}

/// A rectangle of the grid: `w_dm` east of `at`, `h_dm` north of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GridRect {
    pub at: GridPos,
    pub w_dm: i32,
    pub h_dm: i32,
}

/// Steps to snap to: 1 m fine, 2 m cell, 8 m block, 32 m large block
/// (for a 2-m module; in general ½, 1, 4 and 16 modules).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    Fine,
    Cell,
    Block,
    Large,
}

impl Step {
    pub const ALL: [Step; 4] = [Step::Fine, Step::Cell, Step::Block, Step::Large];

    /// Halves of a module.
    fn halves(self) -> i32 {
        match self {
            Step::Fine => 1,
            Step::Cell => 2,
            Step::Block => 8,
            Step::Large => 32,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Step::Fine => "fine",
            Step::Cell => "cell",
            Step::Block => "block",
            Step::Large => "large",
        }
    }

    pub fn parse(s: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|t| t.as_str() == s)
    }
}

/// Why a rectangle cannot be built on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RectProblem {
    /// Empty or larger than a band is wide.
    Size,
    /// Crosses the seam at the southern edge of this row.
    Seam(i32),
    /// Reaches onto an ice cap.
    Ice,
    /// Beyond a pole.
    OffPlanet,
}

/// The grid of one planet: the band table and conversions.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanetGrid {
    params: Params,
    /// Equator band first, then northwards; the last one is the ice cap.
    bands: Vec<Band>,
}

impl PlanetGrid {
    /// Builds the band table. Panics on numbers [`Params::problems`] rejects.
    pub fn new(params: Params) -> PlanetGrid {
        let problems = params.problems();
        assert!(problems.is_empty(), "bad grid parameters: {problems:?}");
        let q = i128::from(params.rows_per_quarter);
        // Cells around the equator.
        let n = 4 * q;
        let tol = i128::from(params.tolerance_permille);
        let mult = i128::from(params.col_multiple);
        let seam = i128::from(params.seam_rows);
        let ice = i128::from(params.ice_row);
        let cos_row = |r: i128| sin_cos_quarter(r, q).1;
        let cols_at = |r: i128| {
            // n · cos / (1 + tol), rounded to a multiple of col_multiple.
            let v = n * cos_row(r) / (1000 + tol) * 1000;
            let steps = (v + mult * ONE / 2) / (mult * ONE);
            (steps.max(1) * mult) as u32
        };
        let mut bands = Vec::new();
        let mut start = 0_i128;
        while start < ice {
            let cols = cols_at(start);
            // The band ends at the last seam row where a cell is still at
            // least 1 − tolerance modules wide: n · cos ≥ (1 − tol) · cols.
            let wide = |r: i128| n * cos_row(r) * 1000 >= (1000 - tol) * i128::from(cols) * ONE;
            let (mut lo, mut hi) = (start / seam, ice / seam);
            if wide(hi * seam) {
                lo = hi;
            }
            while lo + 1 < hi {
                let mid = (lo + hi) / 2;
                if wide(mid * seam) { lo = mid } else { hi = mid }
            }
            let end = (lo * seam).max(start + seam).min(ice);
            bands.push(Band {
                start_row: start as i32,
                end_row: end as i32,
                cols,
                ice: false,
            });
            start = end;
        }
        bands.push(Band {
            start_row: ice as i32,
            end_row: q as i32,
            cols: cols_at(ice),
            ice: true,
        });
        PlanetGrid { params, bands }
    }

    pub fn params(&self) -> &Params {
        &self.params
    }

    /// Grid decimetres per row (ten per metre of module).
    pub fn row_dm(&self) -> i32 {
        self.params.module_m as i32 * 10
    }

    /// Bands of the northern hemisphere from the equator band to the ice cap.
    pub fn north_bands(&self) -> &[Band] {
        &self.bands
    }

    /// Every band from the south pole to the north pole.
    pub fn band_ids(&self) -> impl Iterator<Item = BandId> + '_ {
        let k = self.bands.len() as i8;
        (1 - k..k).map(BandId)
    }

    pub fn band(&self, id: BandId) -> Band {
        self.bands[id.0.unsigned_abs() as usize]
    }

    /// First row and row after the last of a band (southern bands mirrored).
    pub fn band_rows(&self, id: BandId) -> (i32, i32) {
        let b = self.band(id);
        match id.0 {
            0 => (-b.end_row, b.end_row),
            k if k > 0 => (b.start_row, b.end_row),
            _ => (-b.end_row, -b.start_row),
        }
    }

    /// Rows on the planet: `-rows_per_quarter ..< rows_per_quarter`.
    pub fn rows(&self) -> (i32, i32) {
        let q = self.params.rows_per_quarter as i32;
        (-q, q)
    }

    /// The band of a row (rows beyond a pole count to its ice cap).
    pub fn band_of_row(&self, row: i32) -> BandId {
        // Mirror southern rows: row -1 is the twin of row 0.
        let m = if row < 0 { -row - 1 } else { row };
        let k = self
            .bands
            .partition_point(|b| b.end_row <= m)
            .min(self.bands.len() - 1);
        BandId(if row < 0 && k > 0 {
            -(k as i8)
        } else {
            k as i8
        })
    }

    pub fn row_of(&self, p: GridPos) -> i32 {
        p.y_dm.div_euclid(self.row_dm())
    }

    pub fn col_of(&self, p: GridPos) -> i32 {
        p.x_dm.div_euclid(self.row_dm())
    }

    pub fn cols_of_row(&self, row: i32) -> u32 {
        self.band(self.band_of_row(row)).cols
    }

    /// Width of a row once round the planet in grid decimetres.
    pub fn span_dm(&self, row: i32) -> i32 {
        self.cols_of_row(row) as i32 * self.row_dm()
    }

    /// Whether the row may be built on (not an ice cap, not beyond a pole).
    pub fn buildable_row(&self, row: i32) -> bool {
        let (lo, hi) = self.rows();
        (lo..hi).contains(&row) && !self.band(self.band_of_row(row)).ice
    }

    /// Seam rows: a seam lies at the southern edge of each of them, between
    /// two bands with different column counts. South to north, the edges of
    /// the ice caps included.
    pub fn seams(&self) -> Vec<i32> {
        let north: Vec<i32> = self.bands[1..].iter().map(|b| b.start_row).collect();
        let mut out: Vec<i32> = north.iter().rev().map(|r| -r).collect();
        out.extend(north);
        out
    }

    /// Whether a seam lies between rows `a` and `b` (in either order).
    pub fn seam_between(&self, a: i32, b: i32) -> Option<i32> {
        let (lo, hi) = (a.min(b), a.max(b));
        self.seams().into_iter().find(|&s| lo < s && s <= hi)
    }

    /// Rows from this row to the nearest seam south of it and north of it
    /// (the row right above a seam is 0 from it; at a pole the distance to
    /// the pole).
    pub fn rows_to_seams(&self, row: i32) -> (i32, i32) {
        let (lo, hi) = self.band_rows(self.band_of_row(row));
        (row - lo, hi - 1 - row)
    }

    /// Width of a cell of this row at its middle, per mille of the module.
    pub fn row_factor_permille(&self, row: i32) -> u32 {
        (self.row_factor_ppm(row) + 500) / 1000
    }

    /// Width of a cell of this row at its middle, per million of the module.
    pub fn row_factor_ppm(&self, row: i32) -> u32 {
        let q = i128::from(self.params.rows_per_quarter);
        let cos = sin_cos_quarter(2 * i128::from(row) + 1, 2 * q).1;
        let n = 4 * q;
        let c = i128::from(self.cols_of_row(row));
        ((n * cos * 1_000_000 / c + ONE / 2) / ONE) as u32
    }

    /// Real east–west length in millimetres of `dx_dm` grid decimetres along `row`.
    pub fn east_mm(&self, row: i32, dx_dm: i64) -> i64 {
        dx_dm * 100 * i64::from(self.row_factor_ppm(row)) / 1_000_000
    }

    /// Wraps `x_dm` into its row's span.
    pub fn wrap(&self, p: GridPos) -> GridPos {
        let span = self.span_dm(self.row_of(p));
        GridPos {
            x_dm: p.x_dm.rem_euclid(span),
            y_dm: p.y_dm,
        }
    }

    /// The same longitude in the band of another row, in grid decimetres
    /// (rounded to the nearest).
    pub fn transfer_x(&self, x_dm: i32, from_row: i32, to_row: i32) -> i32 {
        let (a, b) = (self.cols_of_row(from_row), self.cols_of_row(to_row));
        if a == b {
            return x_dm;
        }
        let v = i64::from(x_dm) * i64::from(b);
        ((2 * v + i64::from(a)).div_euclid(2 * i64::from(a))) as i32
    }

    /// Length of a snapping step in grid decimetres.
    pub fn step_dm(&self, step: Step) -> i32 {
        step.halves() * self.row_dm() / 2
    }

    /// Rounds a position to the nearest point of a snapping step (halves
    /// round east and north), wrapped round the planet.
    pub fn snap(&self, p: GridPos, step: Step) -> GridPos {
        let s = self.step_dm(step);
        let round = |v: i32| (v + s / 2).div_euclid(s) * s;
        let y_dm = round(p.y_dm);
        let p = GridPos {
            x_dm: self.transfer_x(
                p.x_dm,
                self.row_of(p),
                self.row_of(GridPos { x_dm: 0, y_dm }),
            ),
            y_dm,
        };
        self.wrap(GridPos {
            x_dm: round(p.x_dm),
            y_dm,
        })
    }

    /// The meridian (time zone border) a position lies on, if any.
    pub fn meridian_at(&self, p: GridPos) -> Option<u32> {
        let span = i64::from(self.span_dm(self.row_of(p)));
        let x = i64::from(self.wrap(p).x_dm) * i64::from(self.params.meridians);
        (x % span == 0).then(|| (x / span) as u32)
    }

    /// `x_dm` of meridian `m` in a row.
    pub fn meridian_x(&self, m: u32, row: i32) -> i32 {
        (i64::from(m % self.params.meridians) * i64::from(self.span_dm(row))
            / i64::from(self.params.meridians)) as i32
    }

    /// Time zone of a position: 0 east of the zero meridian, counting east.
    pub fn time_zone(&self, p: GridPos) -> u32 {
        let span = i64::from(self.span_dm(self.row_of(p)));
        (i64::from(self.wrap(p).x_dm) * i64::from(self.params.meridians) / span) as u32
    }

    /// Latitude in millionths of a degree.
    pub fn lat_udeg(&self, p: GridPos) -> i64 {
        i64::from(p.y_dm) * 90_000_000
            / (i64::from(self.params.rows_per_quarter) * i64::from(self.row_dm()))
    }

    /// Longitude in millionths of a degree east, 0 to 360°.
    pub fn lon_udeg(&self, p: GridPos) -> i64 {
        let p = self.wrap(p);
        i64::from(p.x_dm) * 360_000_000 / i64::from(self.span_dm(self.row_of(p)))
    }

    /// The position at a latitude and longitude (millionths of a degree).
    pub fn at_udeg(&self, lat: i64, lon: i64) -> GridPos {
        let q = i64::from(self.params.rows_per_quarter) * i64::from(self.row_dm());
        let y_dm = (lat.clamp(-90_000_000, 90_000_000) * q).div_euclid(90_000_000) as i32;
        let y_dm = y_dm.min(q as i32 - 1);
        let span = i64::from(self.span_dm(y_dm.div_euclid(self.row_dm())));
        let x_dm = (lon.rem_euclid(360_000_000) * span).div_euclid(360_000_000) as i32;
        GridPos { x_dm, y_dm }
    }

    /// Point on the sphere `height_mm` above the surface, in millimetres from
    /// the centre: +z north pole, +x zero meridian on the equator, +y 90° east.
    pub fn point_mm(&self, p: GridPos, height_mm: i64) -> [i64; 3] {
        let (sl, cl) = self.lat_sin_cos(p.y_dm);
        let p = self.wrap(p);
        let span = i128::from(self.span_dm(self.row_of(p)));
        let (so, co) = sin_cos_quarter(4 * i128::from(p.x_dm), span);
        let r = i128::from(self.params.radius_m) * 1000 + i128::from(height_mm);
        [
            ((r * ((cl * co) >> 62)) >> 62) as i64,
            ((r * ((cl * so) >> 62)) >> 62) as i64,
            ((r * sl) >> 62) as i64,
        ]
    }

    /// The grid position under a point in space (millimetres from the
    /// centre, any distance), rounded down to the decimetre.
    pub fn locate_mm(&self, v: [i64; 3]) -> GridPos {
        let [x, y, z] = v.map(i128::from);
        let h = isqrt(x * x + y * y);
        let q = i32::try_from(self.params.rows_per_quarter).unwrap_or(i32::MAX) * self.row_dm();
        if h == 0 && z == 0 {
            return GridPos::default();
        }
        // Latitude: the last decimetre whose direction in the meridian plane
        // is not past the point (exact near the poles too). CORDIC gives the
        // decimetre to within one, the exact test settles it.
        let lat = i128::from(atan2_q61(z, h));
        let guess = (lat * i128::from(q)).div_euclid(HALF_PI_Q61) as i32;
        let y_dm = settle(guess, -q, q - 1, |d| {
            let (s, c) = self.lat_sin_cos(d);
            z * c - h * s >= 0
        });
        let span = self.span_dm(y_dm.div_euclid(self.row_dm()));
        if x == 0 && y == 0 {
            return GridPos { x_dm: 0, y_dm };
        }
        // Longitude: quadrant from the signs, the angle within it by CORDIC,
        // then the last decimetre whose direction is not past the point.
        let (quad, rx, ry) = match (x > 0, y > 0, x < 0, y < 0) {
            (true, _, _, false) => (0, x, y),
            (false, true, _, _) => (1, y, -x),
            (_, false, true, _) => (2, -x, -y),
            _ => (3, -y, x),
        };
        let quarter = span / 4;
        let within = i128::from(atan2_q61(ry, rx).max(0));
        let guess = quad * quarter + (within * i128::from(quarter)).div_euclid(HALF_PI_Q61) as i32;
        let x_dm = settle(guess, quad * quarter, (quad + 1) * quarter - 1, |d| {
            let (s, c) = sin_cos_quarter(4 * i128::from(d), i128::from(span));
            y * c - x * s >= 0
        });
        GridPos { x_dm, y_dm }
    }

    /// The position `dx_dm` east and `dy_dm` north of `p`, wrapped. East
    /// steps count in the band of `p`; a town lies in one band, so its local
    /// coordinates are such offsets from its origin.
    pub fn offset(&self, p: GridPos, dx_dm: i32, dy_dm: i32) -> GridPos {
        self.wrap(GridPos {
            x_dm: p.x_dm + dx_dm,
            y_dm: p.y_dm + dy_dm,
        })
    }

    /// Offset from `a` to `b` the short way round, east in the band of `a`
    /// (`b` is moved into that band first).
    pub fn delta(&self, a: GridPos, b: GridPos) -> (i32, i32) {
        let span = self.span_dm(self.row_of(a));
        let bx = self.transfer_x(b.x_dm, self.row_of(b), self.row_of(a));
        let dx = (bx - a.x_dm).rem_euclid(span);
        (if dx * 2 > span { dx - span } else { dx }, b.y_dm - a.y_dm)
    }

    /// Whether a rectangle can be built on: inside one band, off the ice,
    /// narrower than the band is wide.
    pub fn check_rect(&self, r: GridRect) -> Result<(), RectProblem> {
        if r.w_dm <= 0 || r.h_dm <= 0 {
            return Err(RectProblem::Size);
        }
        let row0 = self.row_of(r.at);
        let row1 = self.row_of(GridPos {
            x_dm: 0,
            y_dm: r.at.y_dm + r.h_dm - 1,
        });
        let (lo, hi) = self.rows();
        if row0 < lo || row1 >= hi {
            return Err(RectProblem::OffPlanet);
        }
        if let Some(s) = self.seam_between(row0, row1) {
            return Err(if self.buildable_row(row0) && self.buildable_row(row1) {
                RectProblem::Seam(s)
            } else {
                RectProblem::Ice
            });
        }
        if !self.buildable_row(row0) {
            return Err(RectProblem::Ice);
        }
        if r.w_dm > self.span_dm(row0) {
            return Err(RectProblem::Size);
        }
        Ok(())
    }

    /// (sin, cos) of the latitude of a `y_dm`, Q62.
    fn lat_sin_cos(&self, y_dm: i32) -> (i128, i128) {
        let q = i128::from(self.params.rows_per_quarter) * i128::from(self.row_dm());
        sin_cos_quarter(i128::from(y_dm), q)
    }
}

/// The last value in `lo..=hi` for which `ok` holds, where `ok` holds up to
/// some point and not beyond, starting from a guess that is off by little.
/// Gives `lo` when `ok` holds nowhere (like a binary search over the range).
fn settle(guess: i32, lo: i32, hi: i32, ok: impl Fn(i32) -> bool) -> i32 {
    let mut d = guess.clamp(lo, hi);
    while d > lo && !ok(d) {
        d -= 1;
    }
    while d < hi && ok(d + 1) {
        d += 1;
    }
    d
}

#[cfg(test)]
mod tests;
