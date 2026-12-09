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
    /// Module of the building grid (a cell).
    pub module_dm: i32,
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
fn cut_wide(w: i32, h: i32, st: [bool; 4], style: &LotStyle, rng: &mut Rng) -> Vec<Lot> {
    let m = style.module_dm;
    let dmax = style.depth_max_dm / m * m;
    let lo = style.fronts_dm.iter().copied().min().unwrap_or(m);
    let [south, east, north, west] = st;
    // Depth of two rows back to back, or of one, with a green rest.
    let pair = |a: bool, b: bool, across: i32| match (a, b) {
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
        let fronts = split(h, style, rng);
        let mut y = 0;
        for (i, &f) in fronts.iter().enumerate() {
            let corner = if i == 0 && south {
                Some(Side::South)
            } else if i + 1 == fronts.len() && north {
                Some(Side::North)
            } else {
                None
            };
            lot(x, y, d, f, Some(side), corner);
            y += f;
        }
    }
    for (d, y, side) in [(ds, 0, Side::South), (dn, h - dn, Side::North)] {
        if d == 0 {
            continue;
        }
        let fronts = split(w - dw - de, style, rng);
        let mut x = dw;
        for (i, &f) in fronts.iter().enumerate() {
            let corner = if i == 0 && dw == 0 && west {
                Some(Side::West)
            } else if i + 1 == fronts.len() && de == 0 && east {
                Some(Side::East)
            } else {
                None
            };
            lot(x, y, f, d, Some(side), corner);
            x += f;
        }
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
    let flip = rect.w_dm < rect.h_dm;
    let [s, e, n, w] = streets;
    let mut lots = if flip {
        cut_wide(rect.h_dm, rect.w_dm, [w, n, e, s], style, rng)
    } else {
        cut_wide(rect.w_dm, rect.h_dm, streets, style, rng)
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
            x_dm: c.0,
            y_dm: c.1,
            front_deg: front.front_deg(),
            width_dm: along as u32,
            depth_dm: deep as u32,
            front_dm: garden as u32,
            house_max_dm: (max_w.max(0) as u32, max_d.max(0) as u32),
            house_side: 0,
            attached: kind != Use::Detached,
            corner: self.front2.is_some(),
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
    let rows = if site.row_fronts_m.is_empty() {
        fronts_dm(&p.centre.plots.widths_m, module)
    } else {
        fronts_dm(site.row_fronts_m, module)
    };
    let homes = if site.fronts_m.is_empty() {
        fronts_dm(&p.plots.widths_m, module)
    } else {
        fronts_dm(site.fronts_m, module)
    };
    // An estate has plots for its halls among those of the workshops.
    let halls: Vec<u32> = site.hall_plots.iter().map(|h| h.width_m).collect();
    let mut estates = fronts_dm(site.estate_fronts_m, module);
    estates.extend(fronts_dm(&halls, module));
    estates.sort_unstable();
    estates.dedup();
    if estates.is_empty() {
        estates = homes.clone();
    }
    let market = blocks
        .iter()
        .find(|b| b.kind == BlockKind::Market)
        .and_then(|b| b.cell)
        .map(|c| c.rect);
    let widest = CityStreetsWidth::of(p);
    let (land_w, _) = p.centre.landmark_plot_m;
    let mut landmarks_left = site.landmarks;
    let mut plots: Vec<Plot> = Vec::new();
    for (bi, block) in blocks.iter().enumerate() {
        let Some(cell) = block.cell.filter(|c| c.cut == [0; 4]) else {
            continue;
        };
        if block.kind != BlockKind::Housing {
            continue;
        }
        let estate = block.zone >= content::Zone::Trade;
        let (fronts, plot_style, kind) = if estate {
            (&estates, &p.plots, Use::Detached)
        } else if block.central {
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
        };
        let mut lots = cut_block(cell.rect, cell.sides.map(|s| s.is_some()), &style, rng);
        // A town hall or church faces the market square: lots side by
        // side on that front become one plot.
        let facing = market
            .and_then(|mk| (0..4).find(|&k| faces(&cell.rect, k, &mk, widest, land_w as i32 * 10)));
        let mut landmark = None;
        if let Some(k) = facing.filter(|_| landmarks_left > 0 && !estate) {
            let side = Side::ALL[k];
            let run: Vec<usize> = (0..lots.len())
                .filter(|&i| lots[i].front == Some(side) && lots[i].front2.is_none())
                .collect();
            let along = |r: &CellRect| if k % 2 == 0 { r.w_dm } else { r.h_dm };
            let mut take = 0;
            let mut width = 0;
            while take < run.len() && width < land_w as i32 * 10 {
                width += along(&lots[run[take]].rect);
                take += 1;
            }
            if width >= land_w as i32 * 10 {
                let (first, last) = (lots[run[0]].rect, lots[run[take - 1]].rect);
                let (x0, y0) = (first.x_dm.min(last.x_dm), first.y_dm.min(last.y_dm));
                let x1 = (first.x_dm + first.w_dm).max(last.x_dm + last.w_dm);
                let y1 = (first.y_dm + first.h_dm).max(last.y_dm + last.h_dm);
                lots[run[0]].rect = CellRect {
                    x_dm: x0,
                    y_dm: y0,
                    w_dm: x1 - x0,
                    h_dm: y1 - y0,
                };
                landmark = Some(lots[run[0]]);
                for &i in run[1..take].iter().rev() {
                    lots.remove(i);
                }
                landmarks_left -= 1;
            }
        }
        let mut prev: Option<(u32, Side)> = None;
        for lot in &lots {
            let Some(front) = lot.front else {
                prev = None;
                continue;
            };
            let k = Side::ALL.iter().position(|&s| s == front).unwrap_or(0);
            let segment = cell.sides[k]
                .and_then(|s| first_seg.get(s.segment as usize).copied())
                .unwrap_or(0);
            let is_landmark = landmark.as_ref() == Some(lot);
            let use_ = match kind {
                _ if is_landmark => Use::Detached,
                Use::Row if lot.front2.is_some() => Use::Corner,
                k => k,
            };
            let Some(mut plot) = lot.plot(
                use_,
                plot_style,
                p,
                m,
                block.central,
                bi as u32,
                segment,
                rng,
            ) else {
                continue;
            };
            let id = plots.len() as u32;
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
                prev = None;
            } else if plot.attached {
                // Neighbours in the row, seen from the road: rows are cut
                // towards the east and the north, which is to the right on
                // a south and an east front.
                if let Some((l, _)) = prev.filter(|&(_, s)| s == front) {
                    if matches!(front, Side::South | Side::East) {
                        plots[l as usize].right = Some(id);
                        plot.left = Some(l);
                    } else {
                        plots[l as usize].left = Some(id);
                        plot.right = Some(l);
                    }
                }
                prev = Some((id, front));
            } else {
                prev = None;
            }
            plots.push(plot);
        }
    }
    plots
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
