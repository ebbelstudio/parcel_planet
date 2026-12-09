//! Plots as cell rectangles of the planet grid (docs/konzepte/bauraster.md).
//!
//! A block is a rectangle of building land between the edges of its
//! streets, in whole cells. It is cut without a gap: rows of plots along
//! its long sides, back to back, and across its ends a strip of plots that
//! face the side street. Every plot is a rectangle in whole cells with its
//! front on a street; what no street reaches stays green.

use super::geom::CellRect;
use super::{Block, BlockKind, Plot, Site, Yard};
use crate::rng::Rng;
use content::StreetGen;

/// Side of a block or plot, in the order the sides of a block are given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    South,
    East,
    North,
    West,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::South, Side::East, Side::North, Side::West];

    /// The side it becomes when x and y change places.
    fn transposed(self) -> Side {
        match self {
            Side::South => Side::West,
            Side::West => Side::South,
            Side::East => Side::North,
            Side::North => Side::East,
        }
    }
}

/// Measures of the plots, in dm and whole modules.
#[derive(Clone, Copy, Debug)]
pub struct LotStyle<'s> {
    /// Fronts to choose from; a row is cut into fronts between the
    /// narrowest and the widest.
    pub fronts_dm: &'s [i32],
    /// Deepest plot; a block deeper than two of them keeps a green middle.
    pub depth_max_dm: i32,
    /// Shallowest plot; a block too shallow for two rows has one, from
    /// street to street.
    pub depth_min_dm: i32,
    /// Module of the building grid (a cell).
    pub module_dm: i32,
    /// Where two streets meet stands a corner house on a plot of its own,
    /// this long along the side street; 0: the last plot of the row is
    /// the corner.
    pub corner_dm: i32,
}

/// One plot of a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lot {
    pub rect: CellRect,
    /// The street side; None: land no street reaches, green.
    pub front: Option<Side>,
    /// A corner plot faces a second street.
    pub front2: Option<Side>,
}

/// Cut a row of `len` into fronts that add up to it exactly.
fn split(len: i32, style: &LotStyle, rng: &mut Rng) -> Vec<i32> {
    let m = style.module_dm;
    let lo = style.fronts_dm.iter().copied().min().unwrap_or(m).max(m);
    let hi = style.fronts_dm.iter().copied().max().unwrap_or(lo).max(lo);
    if len <= 0 {
        return Vec::new();
    }
    // The count that comes nearest a front drawn from the list.
    let pick = rng.below(style.fronts_dm.len().max(1) as u64) as usize;
    let want = style.fronts_dm.get(pick).copied().unwrap_or(lo).max(m);
    let mut n = ((len + want / 2) / want).max(1);
    while n > 1 && len / n < lo {
        n -= 1;
    }
    while len > n * hi && len / (n + 1) >= lo {
        n += 1;
    }
    let base = len / n / m * m;
    let mut fronts = vec![base; n as usize];
    // Whole modules that are left go to fronts picked by chance.
    let mut extra = (len - base * n) / m;
    while extra > 0 {
        let i = rng.below(n as u64) as usize;
        fronts[i] += m;
        extra -= 1;
    }
    // Neighbours trade a module now and then: no two rows alike.
    for _ in 0..n / 2 {
        let i = rng.below(n as u64) as usize;
        let j = (i + 1) % n as usize;
        if i != j && fronts[i] - m >= lo && fronts[j] + m <= hi {
            fronts[i] -= m;
            fronts[j] += m;
        }
    }
    fronts
}

/// Cut a block that is at least as wide as high, from (0, 0).
fn cut_wide(
    w: i32,
    h: i32,
    st: [bool; 4],
    style: &LotStyle,
    rng: &mut Rng,
    fronts_of: &mut Fronts<'_>,
) -> Vec<Lot> {
    let m = style.module_dm;
    let dmax = style.depth_max_dm / m * m;
    let lo = style.fronts_dm.iter().copied().min().unwrap_or(m);
    let [south, east, north, west] = st;
    let c = style.corner_dm / m * m;
    // Depth of two rows back to back, or of one, with a green rest.
    let pair = |a: bool, b: bool, across: i32| match (a, b) {
        (true, true) if across < 2 * style.depth_min_dm => (across, 0),
        // (A rest too narrow for a garden goes to the plots.)
        (true, true) if across <= 2 * dmax + lo => {
            let near = across / 2 / m * m;
            (near, across - near)
        }
        (true, true) => (dmax, dmax),
        (true, false) => (across.min(dmax), 0),
        (false, true) => (0, across.min(dmax)),
        (false, false) => (0, 0),
    };
    let (ds, dn) = pair(south, north, h);
    let rows = ds + dn > 0;
    // Strips across the ends, where the block is high enough for plots
    // side by side and the rows between keep room.
    let (mut dw, mut de) = if rows {
        let d = if h >= 3 * lo { ds.max(dn).min(dmax) } else { 0 };
        (if west { d } else { 0 }, if east { d } else { 0 })
    } else {
        pair(west, east, w)
    };
    if rows && w - dw - de < 2 * lo {
        (dw, de) = (0, 0);
    }
    let mut lots = Vec::new();
    let mut lot = |x: i32, y: i32, w: i32, h: i32, front: Option<Side>, front2: Option<Side>| {
        if w > 0 && h > 0 {
            lots.push(Lot {
                rect: CellRect {
                    x_dm: x,
                    y_dm: y,
                    w_dm: w,
                    h_dm: h,
                },
                front,
                front2,
            });
        }
    };
    for (d, x, side) in [(dw, 0, Side::West), (de, w - de, Side::East)] {
        if d == 0 {
            continue;
        }
        // A corner house closes the row of the street it stands on and
        // the end of the strip.
        let fits = c > 0 && h - 2 * c >= lo;
        let (c0, c1) = (
            if fits && south { c } else { 0 },
            if fits && north { c } else { 0 },
        );
        lot(x, 0, d, c0, Some(Side::South), Some(side));
        lot(x, h - c1, d, c1, Some(Side::North), Some(side));
        let fronts = fronts_of(h - c0 - c1, d, rng);
        let full = fronts.iter().sum::<i32>() == h - c0 - c1;
        let mut y = c0;
        for (i, &f) in fronts.iter().enumerate() {
            let corner = if i == 0 && south && c0 == 0 {
                Some(Side::South)
            } else if i + 1 == fronts.len() && north && full && c1 == 0 {
                Some(Side::North)
            } else {
                None
            };
            lot(x, y, d, f, Some(side), corner);
            y += f;
        }
        // (Land nobody asked for stays free.)
        lot(x, y, d, h - c1 - y, None, None);
    }
    for (d, y, side) in [(ds, 0, Side::South), (dn, h - dn, Side::North)] {
        if d == 0 {
            continue;
        }
        let len = w - dw - de;
        let fits = c > 0 && len - 2 * c >= lo;
        let (c0, c1) = (
            if fits && dw == 0 && west { c } else { 0 },
            if fits && de == 0 && east { c } else { 0 },
        );
        lot(dw, y, c0, d, Some(side), Some(Side::West));
        lot(w - de - c1, y, c1, d, Some(side), Some(Side::East));
        let fronts = fronts_of(len - c0 - c1, d, rng);
        let full = fronts.iter().sum::<i32>() == len - c0 - c1;
        let mut x = dw + c0;
        for (i, &f) in fronts.iter().enumerate() {
            let corner = if i == 0 && dw == 0 && west && c0 == 0 {
                Some(Side::West)
            } else if i + 1 == fronts.len() && de == 0 && east && full && c1 == 0 {
                Some(Side::East)
            } else {
                None
            };
            lot(x, y, f, d, Some(side), corner);
            x += f;
        }
        lot(x, y, w - de - c1 - x, d, None, None);
    }
    // What no row reaches.
    if rows {
        lot(dw, ds, w - dw - de, h - ds - dn, None, None);
    } else {
        lot(dw, 0, w - dw - de, h, None, None);
    }
    lots
}

/// Cut the building land of a block into plots. `streets`: is there a
/// street on the south, east, north and west side.
pub fn cut_block(rect: CellRect, streets: [bool; 4], style: &LotStyle, rng: &mut Rng) -> Vec<Lot> {
    cut_block_with(rect, streets, style, rng, &mut |len, _, rng| {
        split(len, style, rng)
    })
}

/// The fronts of a row of plots: its length and depth in, widths that add
/// up to the length at most out. What they leave stays free.
pub type Fronts<'f> = dyn FnMut(i32, i32, &mut Rng) -> Vec<i32> + 'f;

/// As `cut_block`, with the fronts of every row from `fronts_of`.
pub fn cut_block_with(
    rect: CellRect,
    streets: [bool; 4],
    style: &LotStyle,
    rng: &mut Rng,
    fronts_of: &mut Fronts<'_>,
) -> Vec<Lot> {
    let flip = rect.w_dm < rect.h_dm;
    let [s, e, n, w] = streets;
    let mut lots = if flip {
        cut_wide(rect.h_dm, rect.w_dm, [w, n, e, s], style, rng, fronts_of)
    } else {
        cut_wide(rect.w_dm, rect.h_dm, streets, style, rng, fronts_of)
    };
    for lot in &mut lots {
        let r = &mut lot.rect;
        if flip {
            (r.x_dm, r.y_dm, r.w_dm, r.h_dm) = (r.y_dm, r.x_dm, r.h_dm, r.w_dm);
            lot.front = lot.front.map(Side::transposed);
            lot.front2 = lot.front2.map(Side::transposed);
        }
        r.x_dm += rect.x_dm;
        r.y_dm += rect.y_dm;
    }
    lots
}

/// What stands on a plot, as far as its measures go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// Wall to wall with the neighbours, on the pavement line.
    Row,
    /// The house at the corner of two rows.
    Corner,
    /// A house in its garden.
    Detached,
}

impl Side {
    /// Compass direction a front on this side faces.
    pub fn front_deg(self) -> u16 {
        match self {
            Side::North => 0,
            Side::East => 90,
            Side::South => 180,
            Side::West => 270,
        }
    }
}

impl Lot {
    /// Corners in the order of `Plot::outline`: the front from its start
    /// to its end, then the back, counter-clockwise.
    pub fn quad(&self, front: Side) -> [(i32, i32); 4] {
        let r = self.rect;
        let (x0, y0, x1, y1) = (r.x_dm, r.y_dm, r.x_dm + r.w_dm, r.y_dm + r.h_dm);
        let ccw = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        let k = Side::ALL.iter().position(|&s| s == front).unwrap_or(0);
        [ccw[k], ccw[(k + 1) % 4], ccw[(k + 2) % 4], ccw[(k + 3) % 4]]
    }

    /// The plot of a lot with a front. `m` is the middle of the town.
    #[allow(clippy::too_many_arguments)]
    pub fn plot(
        &self,
        kind: Use,
        style: &content::PlotStyle,
        p: &content::StreetGen,
        m: (i32, i32),
        central: bool,
        block: u32,
        segment: u32,
        rng: &mut Rng,
    ) -> Option<Plot> {
        use super::Access;
        let front = self.front?;
        let quad = self.quad(front);
        let (along, deep) = match front {
            Side::South | Side::North => (self.rect.w_dm, self.rect.h_dm),
            _ => (self.rect.h_dm, self.rect.w_dm),
        };
        let back_min = style.back_min_m as i32 * 10;
        // Front garden, largest house (width, depth).
        let (garden, max_w, max_d) = match kind {
            Use::Row => (0, along, deep - back_min),
            Use::Corner => (0, along, (style.corner_m as i32 * 10).min(deep)),
            Use::Detached => {
                let (lo, hi) = style.front_m;
                let garden = (lo + rng.below(u64::from(hi - lo) + 1) as u32) as i32 * 10;
                (
                    garden,
                    along - 2 * style.side_min_m as i32 * 10,
                    deep - garden - back_min,
                )
            }
        };
        // Middle of the rectangle the houses are placed in: the whole lot.
        let c = (
            self.rect.x_dm + self.rect.w_dm / 2,
            self.rect.y_dm + self.rect.h_dm / 2,
        );
        let (yg, yc, yp) = style.yard_permille;
        let roll = rng.below(1000) as u32;
        let yard = if roll < yg {
            Yard::Garden
        } else if roll < yg + yc {
            Yard::Garage
        } else if roll < yg + yc + yp {
            Yard::Parking
        } else {
            Yard::Paved
        };
        let (dx, dy) = (i64::from(c.0 - m.0), i64::from(c.1 - m.1));
        let band = i64::from(p.stage_m.max(1)) * 10;
        Some(Plot {
            outline: quad.map(|q| ((q.0 - c.0) as i16, (q.1 - c.1) as i16)),
            yard,
            access: Access::None,
            on_path: false,
            x_dm: c.0,
            y_dm: c.1,
            front_deg: front.front_deg(),
            width_dm: along as u32,
            depth_dm: deep as u32,
            front_dm: garden as u32,
            house_max_dm: (max_w.max(0) as u32, max_d.max(0) as u32),
            house_side: 0,
            attached: kind != Use::Detached,
            // (Between gardens the plot at a corner is one like the others.)
            corner: self.front2.is_some() && kind == Use::Corner,
            landmark: false,
            left: None,
            right: None,
            open_left: false,
            open_right: false,
            central,
            segment,
            block: Some(block),
            stage: ((dx * dx + dy * dy).isqrt() / band).min(i64::from(u16::MAX)) as u16,
            building: None,
            house: None,
            outbuilding: None,
            storeys: 0,
            ground_use: content::GroundUse::Home,
            ground_building: None,
            hall_yard: None,
            stalls: 0,
        })
    }
}

/// How a block is cut: its rectangles with their street sides (the
/// last flag marks the row along a diagonal street), the square at a
/// shallow cut that stays clear, and the square of a deep cut with its
/// corner (south-west, south-east, north-east, north-west).
struct Cut {
    parts: Vec<(CellRect, [bool; 4], bool)>,
    clear: Option<CellRect>,
    stairs: Option<(CellRect, usize)>,
}

/// The rectangles a block is cut in. A block beside a diagonal street
/// loses a corner, and its plots stay rectangles of whole cells. Past a
/// deep cut the block falls into the part beside the cut, from street to
/// street, the part behind it, and a row of plots along the diagonal that
/// step back with it like stairs (`step_back`); a shallow cut only
/// shortens the plots at that corner.
fn parts_beside_cut(cell: &super::geom::CellBlock, style: &LotStyle) -> Cut {
    let b = cell.rect;
    let streets = cell.sides.map(|s| s.is_some());
    let Some(k) = cell.cut.iter().position(|&l| l > 0) else {
        return Cut {
            parts: vec![(b, streets, false)],
            clear: None,
            stairs: None,
        };
    };
    // (South-west, south-east, north-east, north-west: mirrored to the
    // south-west corner and back.)
    let (fx, fy) = (k == 1 || k == 2, k >= 2);
    let mirror = |r: CellRect| CellRect {
        x_dm: if fx {
            2 * b.x_dm + b.w_dm - r.x_dm - r.w_dm
        } else {
            r.x_dm
        },
        y_dm: if fy {
            2 * b.y_dm + b.h_dm - r.y_dm - r.h_dm
        } else {
            r.y_dm
        },
        ..r
    };
    let sides = |mut s: [bool; 4]| {
        if fx {
            s.swap(1, 3);
        }
        if fy {
            s.swap(0, 2);
        }
        s
    };
    let leg = i32::from(cell.cut[k]).min(b.w_dm).min(b.h_dm);
    let square = mirror(CellRect {
        x_dm: b.x_dm,
        y_dm: b.y_dm,
        w_dm: leg,
        h_dm: leg,
    });
    let least = style.depth_min_dm;
    if leg < least {
        return Cut {
            parts: vec![(b, streets, false)],
            clear: Some(square),
            stairs: None,
        };
    }
    let [s, e, n, w] = sides(streets);
    let beside = CellRect {
        x_dm: b.x_dm + leg,
        y_dm: b.y_dm,
        w_dm: b.w_dm - leg,
        h_dm: b.h_dm,
    };
    let behind = CellRect {
        x_dm: b.x_dm,
        y_dm: b.y_dm + leg,
        w_dm: leg,
        h_dm: b.h_dm - leg,
    };
    // The row along the diagonal is cut as a row on a street and then
    // stepped back.
    let row = CellRect {
        x_dm: b.x_dm,
        y_dm: b.y_dm + leg - least,
        w_dm: leg,
        h_dm: least,
    };
    let parts = [
        (beside, [s, e, n, false], false),
        (behind, [false, false, n, w], false),
        (row, [true, false, false, false], true),
    ]
    .into_iter()
    .filter(|(r, _, _)| r.w_dm >= least && r.h_dm >= least)
    .map(|(r, st, stair)| (mirror(r), sides(st), stair))
    .collect();
    Cut {
        parts,
        clear: None,
        stairs: Some((square, k)),
    }
}

/// Step the lots of the row along a diagonal back with it: each begins
/// where the diagonal leaves its side nearer the cut corner, and is as
/// deep as the land behind allows, `deepest` at most. Lots left shallower
/// than `least` are dropped.
fn step_back(lots: &mut Vec<Lot>, square: &CellRect, corner: usize, least: i32, deepest: i32) {
    let (fx, fy) = (corner == 1 || corner == 2, corner >= 2);
    let leg = square.w_dm;
    lots.retain_mut(|lot| {
        let r = &mut lot.rect;
        if lot.front.is_none() {
            return false;
        }
        // How far the diagonal has stepped back at the lot.
        let t = if fx {
            square.x_dm + leg - (r.x_dm + r.w_dm)
        } else {
            r.x_dm - square.x_dm
        };
        let deep = t.min(deepest);
        if deep < least {
            return false;
        }
        r.y_dm = if fy {
            square.y_dm + t - deep
        } else {
            square.y_dm + leg - t
        };
        r.h_dm = deep;
        lot.front2 = None;
        true
    });
}

/// Shorten the lots that reach into `square` along their street, and drop
/// those left narrower than `least`.
fn keep_clear(lots: &mut Vec<Lot>, square: &CellRect, least: i32) {
    let (sx0, sx1) = (square.x_dm, square.x_dm + square.w_dm);
    let (sy0, sy1) = (square.y_dm, square.y_dm + square.h_dm);
    lots.retain_mut(|lot| {
        let r = &mut lot.rect;
        let (x0, x1, y0, y1) = (r.x_dm, r.x_dm + r.w_dm, r.y_dm, r.y_dm + r.h_dm);
        if x0 >= sx1 || x1 <= sx0 || y0 >= sy1 || y1 <= sy0 {
            return true;
        }
        // (The square lies in a corner of the block: one end of the lot.)
        let rest = |a0: i32, a1: i32, b0: i32, b1: i32| {
            if a0 >= b0 {
                (b1.max(a0), a1)
            } else {
                (a0, b0.min(a1))
            }
        };
        if matches!(lot.front, Some(Side::East | Side::West)) {
            let (a, b) = rest(y0, y1, sy0, sy1);
            (r.y_dm, r.h_dm) = (a, b - a);
            r.h_dm >= least
        } else {
            let (a, b) = rest(x0, x1, sx0, sx1);
            (r.x_dm, r.w_dm) = (a, b - a);
            r.w_dm >= least
        }
    });
}

/// Fronts in dm and whole modules, from widths in metres.
fn fronts_dm(widths_m: &[u32], module_dm: i32) -> Vec<i32> {
    let mut v: Vec<i32> = widths_m
        .iter()
        .map(|&w| (w as i32 * 10 + module_dm - 1) / module_dm * module_dm)
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// Do the sides `k` of `a` and the opposite side of `b` face each other
/// across a street, over at least `over` dm?
fn faces(a: &CellRect, k: usize, b: &CellRect, street: i32, over: i32) -> bool {
    let (ax1, ay1, bx1, by1) = (
        a.x_dm + a.w_dm,
        a.y_dm + a.h_dm,
        b.x_dm + b.w_dm,
        b.y_dm + b.h_dm,
    );
    let (gap, shared) = match k {
        0 => (a.y_dm - by1, ax1.min(bx1) - a.x_dm.max(b.x_dm)),
        1 => (b.x_dm - ax1, ay1.min(by1) - a.y_dm.max(b.y_dm)),
        2 => (b.y_dm - ay1, ax1.min(bx1) - a.x_dm.max(b.x_dm)),
        _ => (a.x_dm - bx1, ay1.min(by1) - a.y_dm.max(b.y_dm)),
    };
    (0..=street).contains(&gap) && shared >= over
}

/// The plots of a town on the grid: every block of building land is cut
/// into cell rectangles. `first_seg` maps an edge of the street graph to
/// its first road segment, `m` is the middle of the town.
pub fn layout(
    p: &StreetGen,
    site: &Site,
    m: (i32, i32),
    blocks: &[Block],
    first_seg: &[u32],
    rng: &mut Rng,
) -> Vec<Plot> {
    let module = site.module_m.max(1) as i32 * 10;
    let rows = fronts_dm(&p.centre.plots.widths_m, module);
    // (Reserve plots are as wide as the houses of the town.)
    let gardens: Vec<u32> = site
        .asks
        .iter()
        .map(|a| a.garden_m)
        .filter(|&g| g > 0)
        .collect();
    let homes = if gardens.is_empty() {
        fronts_dm(&p.plots.widths_m, module)
    } else {
        fronts_dm(&gardens, module)
    };
    // In an estate every planned business gets the plot it asks for:
    // halls the largest first, then the workshops. Land that is left
    // stays free for later.
    let whole = |w: u32| (w as i32 * 10 + module - 1) / module * module;
    let mut halls: std::collections::VecDeque<super::HallPlot> =
        site.hall_plots.iter().copied().collect();
    let mut works: Vec<i32> = site
        .estate_fronts_m
        .iter()
        .rev()
        .map(|&w| whole(w))
        .collect();
    let estate_lo = works
        .iter()
        .copied()
        .chain(halls.iter().map(|h| whole(h.width_m)))
        .min()
        .unwrap_or(module);
    let estate_fronts = vec![estate_lo];
    // Rows are cut the same way: a plot for every building that will
    // stand in a row, in an order drawn by chance. (Front in the row, and
    // in a garden should the rows end before its turn.)
    let mut row_queue: Vec<(i32, i32)> = site
        .asks
        .iter()
        .filter(|a| a.row_m > 0)
        .map(|a| (whole(a.row_m), whole(a.garden_m)))
        .collect();
    for i in (1..row_queue.len()).rev() {
        row_queue.swap(i, rng.below(i as u64 + 1) as usize);
    }
    // Houses in gardens: what stands in no row and what the rows had no
    // room for, the widest plots first, next to the core, where the
    // blocks of flats stand. Plots beyond what is planned are reserve.
    let mut home_queue: Vec<(i32, i32)> = site
        .asks
        .iter()
        .filter(|a| a.row_m == 0 && a.garden_m > 0)
        .map(|a| (whole(a.garden_m), 0))
        .collect();
    let mut rows_done = false;
    let home_lo = homes.first().copied().unwrap_or(module);
    let (row_lo, row_hi) = (
        rows.first().copied().unwrap_or(module),
        rows.last().copied().unwrap_or(module),
    );
    let mut asked = |len: i32, depth: i32, _: &mut Rng| -> Vec<i32> {
        let mut out = Vec::new();
        let mut rest = len;
        loop {
            let hall = halls
                .iter()
                .position(|h| whole(h.width_m) <= rest && h.depth_min_m as i32 * 10 <= depth);
            if let Some(h) = hall.and_then(|k| halls.remove(k)) {
                out.push(whole(h.width_m));
            } else if works.last().is_some_and(|&w| w <= rest) {
                out.extend(works.pop());
            } else {
                break;
            }
            rest = len - out.iter().sum::<i32>();
        }
        // A rest too narrow for a plot widens the plots of the row.
        let n = out.len() as i32;
        if n > 0 && (rest < estate_lo || !(halls.is_empty() && works.is_empty())) {
            let each = rest / n / module * module;
            out.iter_mut().for_each(|f| *f += each);
            out[0] += rest - each * n;
        }
        out
    };
    let market = blocks
        .iter()
        .find(|b| b.kind == BlockKind::Market)
        .and_then(|b| b.cells.first())
        .map(|c| c.rect);
    let widest = CityStreetsWidth::of(p);
    let (land_w, _) = p.centre.landmark_plot_m;
    let mut landmarks_left = site.landmarks;
    let mut plots: Vec<Plot> = Vec::new();
    // From the middle outwards; of an estate industry first, then trade:
    // what stays free lies at its far end.
    let mut order: Vec<usize> = (0..blocks.len()).collect();
    order.sort_by_key(|&b| {
        let o = &blocks[b];
        let estate = o.zone >= content::Zone::Trade;
        let far = o.cells.first().map_or(0, |c| {
            let (dx, dy) = (
                i64::from(c.rect.x_dm + c.rect.w_dm / 2 - m.0),
                i64::from(c.rect.y_dm + c.rect.h_dm / 2 - m.1),
            );
            dx * dx + dy * dy
        });
        // (All rows first: what they had no room for needs a garden.)
        (estate, !o.central, std::cmp::Reverse(o.zone), far, b)
    });
    // Rows as far out as the town has houses for them: beyond, the
    // blocks of the core take houses in gardens.
    for bi in order {
        let block = &blocks[bi];
        // (A part has one corner cut off at most: beside a diagonal
        // street or a square.)
        let Some(&cell) = block.cells.first() else {
            continue;
        };
        if block
            .cells
            .iter()
            .any(|c| c.cut.iter().filter(|&&l| l > 0).count() > 1)
        {
            continue;
        }
        if block.kind != BlockKind::Housing {
            continue;
        }
        let estate = block.zone >= content::Zone::Trade;
        let (fronts, plot_style, kind) = if estate {
            (&estate_fronts, &p.plots, Use::Detached)
        } else if block.central && !row_queue.is_empty() {
            (&rows, &p.centre.plots, Use::Row)
        } else {
            (&homes, &p.plots, Use::Detached)
        };
        let style = LotStyle {
            fronts_dm: fronts,
            // (The yards of the trade fill the middle of an estate.)
            depth_max_dm: if estate {
                i32::MAX / 4
            } else {
                plot_style.depth_max_m as i32 * 10
            },
            module_dm: module,
            depth_min_dm: plot_style.depth_min_m as i32 * 10,
            corner_dm: if kind == Use::Row {
                plot_style.corner_m as i32 * 10
            } else {
                0
            },
        };
        // A block of several rectangles is cut part by part; every lot
        // remembers the street of its part it fronts.
        let mut lots = Vec::new();
        let mut street_of: Vec<(Lot, Option<super::geom::BlockSide>)> = Vec::new();
        let mut on_path: Vec<Lot> = Vec::new();
        for part in &block.cells {
            let cut = parts_beside_cut(part, &style);
            let mut part_lots = Vec::new();
            let mut stairs: Vec<Lot> = Vec::new();
            for &(rect, streets, stair) in &cut.parts {
                let cut_lots = if estate {
                    cut_block_with(rect, streets, &style, rng, &mut asked)
                } else {
                    let row = kind == Use::Row;
                    if !row && !rows_done {
                        rows_done = true;
                        let left = row_queue.drain(..).filter(|a| a.1 > 0).map(|a| (a.1, 0));
                        home_queue.extend(left);
                        home_queue.sort_unstable();
                    }
                    let (queue, lo, hi) = if row {
                        (&mut row_queue, row_lo, row_hi)
                    } else {
                        (&mut home_queue, home_lo, i32::MAX)
                    };
                    cut_block_with(rect, streets, &style, rng, &mut |len, _, rng| {
                        if queue.is_empty() && !row {
                            return split(len, &style, rng);
                        }
                        let mut out = Vec::new();
                        let mut rest = len;
                        // The widest of the next few that fits: the larger houses
                        // stand nearer the middle, and the order stays one of
                        // chance.
                        let next = |queue: &[(i32, i32)], rest: i32| {
                            let near = queue.iter().rev().take(4).enumerate();
                            near.filter(|&(_, &(w, _))| w <= rest)
                                .max_by_key(|&(k, &(w, _))| (w, std::cmp::Reverse(k)))
                                .map(|(k, _)| k)
                        };
                        while let Some(k) = next(queue, rest) {
                            let (w, _) = queue.remove(queue.len() - 1 - k);
                            out.push(w);
                            rest -= w;
                        }
                        // Where the list ends, the row goes on with plots in
                        // reserve: a block that is begun is cut to its end.
                        if rest >= lo {
                            out.extend(split(rest, &style, rng));
                            rest = 0;
                        }
                        // What is left widens the narrowest plots.
                        while rest >= module && rest < lo {
                            let Some(f) = out.iter_mut().filter(|f| **f < hi).min() else {
                                break;
                            };
                            *f += module;
                            rest -= module;
                        }
                        out
                    })
                };
                if stair {
                    stairs.extend(cut_lots);
                } else {
                    part_lots.extend(cut_lots);
                }
            }
            if let Some(wedge) = cut.clear {
                keep_clear(
                    &mut part_lots,
                    &wedge,
                    fronts.first().copied().unwrap_or(module),
                );
            }
            // A house may face a footpath; the town then gives its plot
            // the nearest street cars drive on.
            for lot in &part_lots {
                let side = lot
                    .front
                    .and_then(|f| part.sides[Side::ALL.iter().position(|&s| s == f).unwrap_or(0)]);
                if side.is_some_and(|s| s.usage == super::RoadUse::Footpath) {
                    on_path.push(*lot);
                }
                street_of.push((*lot, side));
            }
            // Along a diagonal street the plots step back with it.
            if let Some((square, corner)) = cut.stairs {
                let deepest = plot_style.depth_max_m as i32 * 10;
                step_back(&mut stairs, &square, corner, style.depth_min_dm, deepest);
                street_of.extend(stairs.iter().map(|l| (*l, part.diagonals[corner])));
                part_lots.extend(stairs);
            }
            lots.extend(part_lots);
        }
        // A town hall or church faces the market square: lots side by
        // side on that front become one plot.
        let facing =
            market.and_then(|mk| (0..4).find(|&k| faces(&cell.rect, k, &mk, widest, module)));
        let mut landmark = None;
        let whole = block.cells.len() == 1;
        if let (Some(k), Some(mk)) = (
            facing.filter(|_| landmarks_left > 0 && !estate && whole),
            market,
        ) {
            let side = Side::ALL[k];
            let run: Vec<usize> = (0..lots.len())
                .filter(|&i| lots[i].front == Some(side) && lots[i].front2.is_none())
                .collect();
            let span = |r: &CellRect| {
                if k % 2 == 0 {
                    (r.x_dm, r.x_dm + r.w_dm)
                } else {
                    (r.y_dm, r.y_dm + r.h_dm)
                }
            };
            let mid = {
                let (a, b) = span(&mk);
                a + b
            };
            // The lots side by side that hold it, nearest the middle of
            // the square.
            let window = (0..run.len())
                .filter_map(|from| {
                    let mut to = from;
                    let a = span(&lots[run[from]].rect).0;
                    while to < run.len() && span(&lots[run[to]].rect).1 - a < land_w as i32 * 10 {
                        to += 1;
                    }
                    let b = span(&lots[*run.get(to)?].rect).1;
                    Some(((a + b - mid).abs(), from, to))
                })
                .min();
            if let Some((_, from, to)) = window {
                let (first, last) = (lots[run[from]].rect, lots[run[to]].rect);
                let (x0, y0) = (first.x_dm.min(last.x_dm), first.y_dm.min(last.y_dm));
                let x1 = (first.x_dm + first.w_dm).max(last.x_dm + last.w_dm);
                let y1 = (first.y_dm + first.h_dm).max(last.y_dm + last.h_dm);
                lots[run[from]].rect = CellRect {
                    x_dm: x0,
                    y_dm: y0,
                    w_dm: x1 - x0,
                    h_dm: y1 - y0,
                };
                landmark = Some(lots[run[from]]);
                for &i in run[from + 1..=to].iter().rev() {
                    lots.remove(i);
                }
                landmarks_left -= 1;
            }
        }
        let first_plot = plots.len();
        let central = block.central && kind == Use::Row;
        for lot in &lots {
            let Some(front) = lot.front else {
                continue;
            };
            let k = Side::ALL.iter().position(|&s| s == front).unwrap_or(0);
            // (A landmark's lot was joined from several of one side.)
            let side = street_of
                .iter()
                .find(|(l, _)| l == lot)
                .map_or(cell.sides[k], |s| s.1);
            let segment = side
                .and_then(|s| first_seg.get(s.segment as usize).copied())
                .unwrap_or(0);
            let is_landmark = landmark.as_ref() == Some(lot);
            let use_ = match kind {
                _ if is_landmark => Use::Detached,
                Use::Row if lot.front2.is_some() => Use::Corner,
                k => k,
            };
            let Some(mut plot) = lot.plot(use_, plot_style, p, m, central, bi as u32, segment, rng)
            else {
                continue;
            };
            plot.on_path = on_path.contains(lot);
            // The largest hall the plot holds decides its forecourt and
            // the land that stays free around the hall.
            let hall =
                site.hall_plots.iter().filter(|_| estate).find(|h| {
                    h.width_m * 10 <= plot.width_dm && h.depth_min_m * 10 <= plot.depth_dm
                });
            if let Some(h) = hall {
                plot.front_dm = h.front_m * 10;
                plot.house_max_dm = (
                    plot.width_dm.saturating_sub(2 * h.side_m * 10),
                    plot.depth_dm.saturating_sub((h.front_m + h.back_m) * 10),
                );
                plot.yard = Yard::Paved;
            }
            if is_landmark {
                let gap = plot_style.back_min_m * 10;
                plot.landmark = true;
                plot.corner = false;
                plot.yard = Yard::Garden;
                plot.front_dm = gap;
                plot.house_max_dm = (
                    plot.width_dm.saturating_sub(2 * gap),
                    plot.depth_dm.saturating_sub(2 * gap),
                );
            }
            plots.push(plot);
        }
        // Neighbours in a row, seen from the road: plots with the same
        // front line that touch.
        let mut rows: Vec<(u16, i32, i32, usize)> = (first_plot..plots.len())
            .filter(|&i| plots[i].attached && !plots[i].landmark)
            .map(|i| {
                let q = &plots[i];
                let half = q.depth_dm as i32 / 2;
                let (along, line) = match q.front_deg {
                    0 => (q.x_dm, q.y_dm + half),
                    180 => (q.x_dm, q.y_dm - half),
                    90 => (q.y_dm, q.x_dm + half),
                    _ => (q.y_dm, q.x_dm - half),
                };
                (q.front_deg, line, along, i)
            })
            .collect();
        rows.sort_unstable();
        for w in rows.windows(2) {
            let ((deg, line, a, i), (deg2, line2, b, j)) = (w[0], w[1]);
            let touch = (plots[i].width_dm + plots[j].width_dm) as i32 / 2 == b - a;
            if deg != deg2 || line != line2 || !touch {
                continue;
            }
            // (East is to the right of a south front, north of an east one.)
            let (l, r) = if deg == 180 || deg == 90 {
                (i, j)
            } else {
                (j, i)
            };
            plots[l].right = Some(r as u32);
            plots[r].left = Some(l as u32);
        }
    }
    plots
}

/// Every plot belongs to the stretch of street its front lies on: the
/// nearest stretch that runs along the front. (A side of a block may run
/// past several junctions.)
pub fn assign_segments(plots: &mut [Plot], nodes: &[(i64, i64)], segments: &[super::RoadSegment]) {
    // (Half the widest street and its verges.)
    let reach = 300;
    for plot in plots {
        let q = plot.corners();
        let mid = (
            i64::from(q[0].0 + q[1].0) / 2,
            i64::from(q[0].1 + q[1].1) / 2,
        );
        let level = q[0].1 == q[1].1;
        let nearest = segments
            .iter()
            .enumerate()
            .filter_map(|(i, s)| {
                let (a, b) = (nodes[s.a as usize], nodes[s.b as usize]);
                if (a.1 == b.1) != level || a == b || s.usage == super::RoadUse::Footpath {
                    return None;
                }
                // Along the stretch and away from it.
                let (lo, hi, at, off) = if level {
                    (a.0.min(b.0), a.0.max(b.0), mid.0, mid.1 - a.1)
                } else {
                    (a.1.min(b.1), a.1.max(b.1), mid.1, mid.0 - a.0)
                };
                // (Before the front, not behind the plot: a plot on a
                // diagonal street keeps the stretch it was given.)
                let before = match plot.front_deg {
                    180 | 270 => off >= 0,
                    _ => off <= 0,
                };
                let beyond = (lo - at).max(at - hi).max(0);
                (before && off.abs() <= reach).then_some((off.abs() + beyond, i))
            })
            .min();
        if let Some((_, i)) = nearest {
            plot.segment = i as u32;
        }
    }
}

/// The widest street of the town, in dm.
struct CityStreetsWidth;

impl CityStreetsWidth {
    fn of(p: &StreetGen) -> i32 {
        let (l, s, m) = p.width_m;
        l.max(s).max(m) as i32 * 10
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRONTS: [i32; 3] = [120, 140, 160];
    const STYLE: LotStyle = LotStyle {
        fronts_dm: &FRONTS,
        depth_max_dm: 320,
        module_dm: 20,
        corner_dm: 0,
        depth_min_dm: 160,
    };

    fn touches(l: &CellRect, b: &CellRect, side: Side) -> bool {
        match side {
            Side::South => l.y_dm == b.y_dm,
            Side::North => l.y_dm + l.h_dm == b.y_dm + b.h_dm,
            Side::West => l.x_dm == b.x_dm,
            Side::East => l.x_dm + l.w_dm == b.x_dm + b.w_dm,
        }
    }

    /// Every block of every size and street pattern is tiled exactly, in
    /// whole cells, and every plot has its front on a street.
    #[test]
    fn blocks_are_tiled_with_cell_rectangles() {
        let mut rng = Rng::stream(7, 1);
        let mut built = 0;
        for w in (240..=2400).step_by(140).map(|w| w / 20 * 20) {
            for h in (240..=1600).step_by(180).map(|h| h / 20 * 20) {
                for mask in 0..16u8 {
                    let streets = [mask & 1 != 0, mask & 2 != 0, mask & 4 != 0, mask & 8 != 0];
                    let block = CellRect {
                        x_dm: 640,
                        y_dm: -320,
                        w_dm: w,
                        h_dm: h,
                    };
                    let lots = cut_block(block, streets, &STYLE, &mut rng);
                    let area: i64 = lots
                        .iter()
                        .map(|l| i64::from(l.rect.w_dm) * i64::from(l.rect.h_dm))
                        .sum();
                    assert_eq!(area, i64::from(w) * i64::from(h), "{w}x{h} {streets:?}");
                    for (i, a) in lots.iter().enumerate() {
                        let r = a.rect;
                        for v in [r.x_dm, r.y_dm, r.w_dm, r.h_dm] {
                            assert_eq!(v % 20, 0, "{r:?} off the cells");
                        }
                        assert!(
                            r.x_dm >= block.x_dm
                                && r.y_dm >= block.y_dm
                                && r.x_dm + r.w_dm <= block.x_dm + w
                                && r.y_dm + r.h_dm <= block.y_dm + h,
                            "{r:?} outside {block:?}"
                        );
                        for b in &lots[i + 1..] {
                            let q = b.rect;
                            let apart = r.x_dm + r.w_dm <= q.x_dm
                                || q.x_dm + q.w_dm <= r.x_dm
                                || r.y_dm + r.h_dm <= q.y_dm
                                || q.y_dm + q.h_dm <= r.y_dm;
                            assert!(apart, "{r:?} overlaps {q:?}");
                        }
                        for side in [a.front, a.front2].into_iter().flatten() {
                            let k = Side::ALL.iter().position(|&s| s == side).unwrap();
                            assert!(streets[k], "{a:?} faces no street");
                            assert!(touches(&r, &block, side), "{a:?} off its street");
                        }
                        if let Some(front) = a.front {
                            built += 1;
                            let (along, deep) = match front {
                                Side::South | Side::North => (r.w_dm, r.h_dm),
                                _ => (r.h_dm, r.w_dm),
                            };
                            assert!(deep <= 320 + 60, "{a:?} too deep");
                            assert!(along >= 120 || along == w.min(h), "{a:?} too narrow");
                        }
                    }
                    // Streets all round and not too deep: no green rest.
                    if mask == 15 && w.min(h) <= 640 {
                        assert!(
                            lots.iter().all(|l| l.front.is_some()),
                            "{w}x{h} keeps a rest"
                        );
                    }
                }
            }
        }
        assert!(built > 10_000);
    }

    /// The plot of a lot keeps the order of corners and the compass
    /// direction the client reads (S/E/N/W front: 180/90/0/270).
    /// Beside a diagonal street a block loses a corner: no lot reaches
    /// into the square at that corner, and all stay whole cells inside
    /// the block with a front on one of its streets.
    #[test]
    fn lots_keep_clear_of_a_cut_corner() {
        let fronts = [60, 80, 100];
        let st = LotStyle {
            fronts_dm: &fronts,
            depth_max_dm: 300,
            module_dm: 20,
            corner_dm: 120,
            depth_min_dm: 160,
        };
        let rect = CellRect {
            x_dm: 400,
            y_dm: -200,
            w_dm: 1200,
            h_dm: 600,
        };
        let side = Some(super::super::geom::BlockSide {
            class: super::super::RoadClass::Street,
            usage: super::super::RoadUse::Street,
            segment: 0,
        });
        for k in 0..4 {
            for leg in [40u16, 80, 300, 600] {
                let mut cut = [0u16; 4];
                cut[k] = leg;
                let mut sides = [side; 4];
                if leg == 600 {
                    // (A trapezium: the side at the cut is gone.)
                    sides[[3, 1, 1, 3][k]] = None;
                }
                let cell = super::super::geom::CellBlock {
                    rect,
                    cut,
                    sides,
                    diagonals: [None; 4],
                };
                let cut = parts_beside_cut(&cell, &st);
                let sq = cut
                    .clear
                    .or(cut.stairs.map(|s| s.0))
                    .expect("a square at the cut corner");
                let l = i32::from(leg);
                assert_eq!((sq.w_dm, sq.h_dm), (l, l));
                assert_eq!(sq.x_dm, if k == 1 || k == 2 { 1600 - l } else { 400 });
                assert_eq!(sq.y_dm, if k >= 2 { 400 - l } else { -200 });
                let mut rng = Rng::stream(7 + k as u64, 1);
                let mut lots = Vec::new();
                let mut stairs = Vec::new();
                for &(r, streets, stair) in &cut.parts {
                    let cut_lots = cut_block(r, streets, &st, &mut rng);
                    if stair {
                        stairs.extend(cut_lots);
                    } else {
                        lots.extend(cut_lots);
                    }
                }
                if let Some(clear) = cut.clear {
                    keep_clear(&mut lots, &clear, 60);
                }
                if let Some((square, corner)) = cut.stairs {
                    step_back(&mut stairs, &square, corner, 160, 300);
                    assert!(stairs.len() >= 2 || leg < 400, "{k} {leg}: {stairs:?}");
                    lots.extend(stairs.iter().copied());
                }
                // The cut corner of the block, and whether the lot keeps
                // behind the diagonal through the ends of the legs.
                let cx = if k == 1 || k == 2 { 1600 } else { 400 };
                let cy = if k >= 2 { 400 } else { -200 };
                let behind = |r: &CellRect| {
                    let dx = (r.x_dm - cx).abs().min((r.x_dm + r.w_dm - cx).abs());
                    let dy = (r.y_dm - cy).abs().min((r.y_dm + r.h_dm - cy).abs());
                    dx + dy - l
                };
                assert!(
                    lots.iter().filter(|l| l.front.is_some()).count() >= 8,
                    "{k} {leg}"
                );
                let mut area = 0;
                for lot in &lots {
                    let r = lot.rect;
                    assert!(r.w_dm > 0 && r.h_dm > 0 && r.w_dm % 20 == 0 && r.h_dm % 20 == 0);
                    assert!(r.x_dm >= 400 && r.x_dm + r.w_dm <= 1600, "{k} {leg} {r:?}");
                    assert!(r.y_dm >= -200 && r.y_dm + r.h_dm <= 400, "{k} {leg} {r:?}");
                    assert!(behind(&r) >= 0, "{k} {leg}: {r:?} beyond the diagonal");
                    if stairs.contains(lot) {
                        assert_eq!(behind(&r), 0, "{k} {leg}: {r:?} off the diagonal");
                    } else if let Some(f) = lot.front {
                        assert!(touches(&r, &rect, f), "{k} {leg}: {lot:?} off its street");
                    }
                    area += r.w_dm * r.h_dm;
                }
                for (i, a) in lots.iter().enumerate() {
                    for b in &lots[i + 1..] {
                        let (a, b) = (a.rect, b.rect);
                        let apart = a.x_dm >= b.x_dm + b.w_dm
                            || b.x_dm >= a.x_dm + a.w_dm
                            || a.y_dm >= b.y_dm + b.h_dm
                            || b.y_dm >= a.y_dm + a.h_dm;
                        assert!(apart, "{k} {leg}: {a:?} and {b:?} share land");
                    }
                }
                assert!(area <= 1200 * 600 - l * l / 2);
            }
        }
    }

    #[test]
    fn lots_become_plots_with_their_front_on_the_street() {
        let lot = |front| Lot {
            rect: CellRect {
                x_dm: 100,
                y_dm: 200,
                w_dm: 120,
                h_dm: 240,
            },
            front: Some(front),
            front2: None,
        };
        assert_eq!(
            lot(Side::South).quad(Side::South),
            [(100, 200), (220, 200), (220, 440), (100, 440)]
        );
        assert_eq!(
            lot(Side::East).quad(Side::East),
            [(220, 200), (220, 440), (100, 440), (100, 200)]
        );
        assert_eq!(lot(Side::North).quad(Side::North)[0], (220, 440));
        assert_eq!(lot(Side::West).quad(Side::West)[0], (100, 440));
        for side in Side::ALL {
            // The front edge lies on the side the plot faces.
            let q = lot(side).quad(side);
            let (dx, dy) = crate::trig::dir(i64::from(side.front_deg()));
            let mid = ((q[0].0 + q[1].0) / 2 - 160, (q[0].1 + q[1].1) / 2 - 320);
            assert!(
                i64::from(mid.0) * dx + i64::from(mid.1) * dy > 0,
                "{side:?}"
            );
        }
    }

    /// A simple grid plan to look at: PP_SVG_DIR=<dir> cargo test -p sim
    /// --lib grid_plan -- --ignored
    #[test]
    #[ignore = "writes an SVG of a grid plan to PP_SVG_DIR for a look by eye"]
    fn grid_plan() {
        let dir = std::env::var("PP_SVG_DIR").expect("set PP_SVG_DIR");
        let mut rng = Rng::stream(11, 2);
        let mut out = String::from(
            "<svg xmlns='http://www.w3.org/2000/svg' viewBox='-200 -200 9000 7000' width='1800'>\n<rect x='-200' y='-200' width='9000' height='7000' fill='#fbfaf5'/>\n",
        );
        let (mut y, rows) = (0, [480, 560, 640, 440, 800, 520]);
        for (j, h) in rows.into_iter().enumerate() {
            let mut x = 0;
            while x < 8000 {
                let w = [900, 1200, 1500, 700, 1100][(rng.below(5)) as usize] / 20 * 20;
                let block = CellRect {
                    x_dm: x,
                    y_dm: y,
                    w_dm: w,
                    h_dm: h,
                };
                let edge = [true, x + w < 8000, j + 1 < rows.len(), true];
                for l in cut_block(block, edge, &STYLE, &mut rng) {
                    let r = l.rect;
                    let fill = match (l.front, l.front2) {
                        (None, _) => "#a6c98a",
                        (_, Some(_)) => "#c9b79a",
                        _ => "#dcd7c9",
                    };
                    out += &format!(
                        "<rect x='{}' y='{}' width='{}' height='{}' fill='{fill}' stroke='#8a8474' stroke-width='6'/>\n",
                        r.x_dm, r.y_dm, r.w_dm, r.h_dm
                    );
                    // The house: on the front, 10 m deep, 1 m off the sides.
                    if let Some(f) = l.front {
                        let (hx, hy, hw, hh) = match f {
                            Side::South => (r.x_dm + 10, r.y_dm + 20, r.w_dm - 20, 100),
                            Side::North => (r.x_dm + 10, r.y_dm + r.h_dm - 120, r.w_dm - 20, 100),
                            Side::West => (r.x_dm + 20, r.y_dm + 10, 100, r.h_dm - 20),
                            Side::East => (r.x_dm + r.w_dm - 120, r.y_dm + 10, 100, r.h_dm - 20),
                        };
                        out += &format!(
                            "<rect x='{hx}' y='{hy}' width='{hw}' height='{hh}' fill='#a5523a'/>\n"
                        );
                    }
                }
                x += w + 160;
            }
            y += h + 160;
        }
        out += "</svg>\n";
        std::fs::write(format!("{dir}/grid-plan.svg"), out).unwrap();
    }
}
