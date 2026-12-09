//! Parking stands (Keith, 08.12.2026): parked cars do not stand on the
//! carriageway but in the parking strip beside it, on a car park, in the
//! yard of a house or in its garage. Buses stop in bus bays.
//!
//! The stands are derived from the lane net and the plots, never saved.
//! Which car stands where is part of the state (`Cars::stand`).

use crate::roads::{Access, NONE, P, RoadNet, cumulative, dist, point_at, right, unit};
use crate::town::{Access as PlotAccess, CityStreets, RoadClass, Yard};
use crate::params::TrafficBalance;
use serde::Serialize;

/// Kind of a parking stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StandKind {
    /// In the parking strip beside the carriageway, marked every 6 m.
    StreetBay,
    /// On the parking spaces in the yard of a plot, reached by a drive or
    /// a gateway through a row of houses (backyard).
    Lot,
    /// In a garage: the car is not seen.
    Garage,
    /// Bus bay: for buses only.
    BusBay,
}

impl StandKind {
    pub fn name(self) -> &'static str {
        match self {
            StandKind::StreetBay => "street_bay",
            StandKind::Lot => "lot",
            StandKind::Garage => "garage",
            StandKind::BusBay => "bus_bay",
        }
    }

    /// Only the residents of the plot park here.
    pub fn private(self) -> bool {
        self == StandKind::Garage
    }
}

#[derive(Clone, Debug)]
pub struct Stand {
    pub kind: StandKind,
    /// Plot of a stand on a plot, NONE in the street.
    pub plot: u32,
    /// Way of a stand in the street, NONE on a plot.
    pub way: u32,
    /// Centre of the car and the compass direction its nose points to.
    pub at: P,
    pub heading_deg: i64,
    /// Where a car leaves and joins the lanes.
    pub access: Access,
    /// In the street: where the driver steps onto the sidewalk (`door` is
    /// the car).
    pub walk: Option<crate::walkways::Front>,
    /// On a plot: the corners of the driver's way from the front door
    /// round the house to the car.
    pub via: Vec<P>,
}

#[derive(Clone, Debug, Default)]
pub struct Stands {
    pub list: Vec<Stand>,
    /// Stands on each plot.
    pub on_plot: Vec<Vec<u32>>,
    /// Street stands (no bus bays) by grid cell, row by row.
    pub cells: Vec<Vec<u32>>,
    /// Cell of each stand, NONE off the street grid.
    pub cell_of: Vec<u32>,
    origin: (i64, i64),
    cols: i64,
    rows: i64,
}

/// How far a driver walks from a street stand at most.
const NEAR_DM: i64 = 4000;
/// Grid for the search of near stands.
const CELL_DM: i64 = 500;

fn cell(p: P) -> (i64, i64) {
    (p.0.div_euclid(CELL_DM), p.1.div_euclid(CELL_DM))
}

impl Stands {
    pub fn build(net: &RoadNet, st: &CityStreets, t: &TrafficBalance) -> Stands {
        let mut list = Vec::new();
        street_stands(net, st, t, &mut list);
        // in a tight bend bays on the inner side would overlap, also bays of
        // the two ways meeting in a bend: keep the first of two that touch
        // (bays looked up on a grid of two car lengths)
        let span = 2 * i64::from(t.car_length_dm).max(1);
        let key = |p: P| (p.0.div_euclid(span), p.1.div_euclid(span));
        let mut grid: std::collections::HashMap<(i64, i64), Vec<usize>> = Default::default();
        let mut kept: Vec<Stand> = Vec::with_capacity(list.len());
        for s in list {
            if s.kind != StandKind::BusBay {
                let (cx, cy) = key(s.at);
                let near = (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (cx + dx, cy + dy)));
                let touch = near
                    .filter_map(|c| grid.get(&c))
                    .flatten()
                    .any(|&i| cars_overlap(&kept[i], &s, t));
                if touch {
                    continue;
                }
                grid.entry(key(s.at)).or_default().push(kept.len());
            }
            kept.push(s);
        }
        let mut list = kept;
        let mut on_plot = vec![Vec::new(); st.plots.len()];
        for (pi, p) in st.plots.iter().enumerate() {
            let Some(acc) = net.access.get(pi).copied().flatten() else {
                continue;
            };
            let fd = i64::from(p.front_deg);
            let (s, co) = crate::trig::dir(fd);
            let f = (s * crate::roads::S / 1024, co * crate::roads::S / 1024);
            // the plot's frame starts on its front edge: (x_dm, y_dm) is
            // the centre of the house rectangle, half its depth behind
            let half_d = i64::from(p.depth_dm) / 2;
            let c = (
                i64::from(p.x_dm) + f.0 * half_d / crate::roads::S,
                i64::from(p.y_dm) + f.1 * half_d / crate::roads::S,
            );
            let a = right(f);
            let at = |along: i64, back: i64| {
                (
                    c.0 + (a.0 * along - f.0 * back) / crate::roads::S,
                    c.1 + (a.1 * along - f.1 * back) / crate::roads::S,
                )
            };
            let half_w = i64::from(p.width_dm) / 2;
            let side = if p.house_side == 0 { 1 } else { -i64::from(p.house_side) };
            let beside = side * (half_w - 15).max(0);
            let back = i64::from(p.depth_dm) / 2;
            let mut spots: Vec<(StandKind, (i64, i64), i64)> = Vec::new();
            if p.stalls > 0 {
                // a business: its staff and customer stalls in the yard
                // or, without a drive, before the house
                let yard = p.access != PlotAccess::None || p.hall_yard.is_some();
                for (along, back, nose) in stalls(p, (a, f, c), yard) {
                    spots.push((StandKind::Lot, (along, back), (fd + nose).rem_euclid(360)));
                }
            } else if p.access != PlotAccess::None {
                match p.yard {
                    Yard::Garage => spots.push((StandKind::Garage, (beside, back), fd)),
                    Yard::Parking => {
                        spots.push((StandKind::Lot, (-15, back + 40), fd));
                        spots.push((StandKind::Lot, (15, back + 40), fd));
                    }
                    // no way in from the street: the residents park outside
                    Yard::Paved | Yard::Garden => {}
                }
            }
            // the driver walks round the house, never through it: out of the
            // front door to the side of the house, then back to the car
            let house = house_box(p, (a, f, c));
            for (kind, (along, back), heading_deg) in spots {
                let via = match house {
                    Some((a0, a1, b0, _)) if back > b0 => {
                        // the side of the house nearer the car, where there
                        // is room to pass (1 m)
                        let (left, right) = (a0 + half_w >= 15, half_w - a1 >= 15);
                        let near_right = along * 2 >= a0 + a1;
                        let x = match (left, right) {
                            (_, true) if near_right || !left => Some((a1 + 10).min(half_w - 5)),
                            (true, _) => Some((a0 - 10).max(-half_w + 5)),
                            _ => None,
                        };
                        if let Some(x) = x {
                            vec![at(x, b0 - 10), at(x, back)]
                        } else {
                            // the house fills the plot's width: through
                            // the house (back door, gateway)
                            Vec::new()
                        }
                    }
                    _ => Vec::new(),
                };
                on_plot[pi].push(list.len() as u32);
                list.push(Stand {
                    kind,
                    plot: pi as u32,
                    way: NONE,
                    at: at(along, back),
                    heading_deg,
                    access: acc,
                    walk: None,
                    via,
                });
            }
        }
        // street stands by grid cell, for the search of a free one
        let street: Vec<u32> = (0..list.len() as u32)
            .filter(|&i| list[i as usize].way != NONE && list[i as usize].kind != StandKind::BusBay)
            .collect();
        let lo = street.iter().fold((i64::MAX, i64::MAX), |m, &i| {
            let c = cell(list[i as usize].at);
            (m.0.min(c.0), m.1.min(c.1))
        });
        let hi = street.iter().fold((i64::MIN, i64::MIN), |m, &i| {
            let c = cell(list[i as usize].at);
            (m.0.max(c.0), m.1.max(c.1))
        });
        let (cols, rows) = if street.is_empty() { (0, 0) } else { (hi.0 - lo.0 + 1, hi.1 - lo.1 + 1) };
        let mut cells = vec![Vec::new(); (cols * rows) as usize];
        let mut cell_of = vec![NONE; list.len()];
        for &i in &street {
            let c = cell(list[i as usize].at);
            let k = ((c.1 - lo.1) * cols + (c.0 - lo.0)) as u32;
            cells[k as usize].push(i);
            cell_of[i as usize] = k;
        }
        Stands {
            list,
            on_plot,
            cells,
            cell_of,
            origin: lo,
            cols,
            rows,
        }
    }

    /// The nearest street stand to `p` within `NEAR_DM` for which `free`
    /// holds; cells for which `open` fails (all taken) are skipped. Ties go
    /// to the lower index.
    pub fn nearest_street(
        &self,
        p: P,
        open: impl Fn(u32) -> bool,
        free: impl Fn(u32) -> bool,
    ) -> Option<u32> {
        let (gx, gy) = cell(p);
        let (gx, gy) = (gx - self.origin.0, gy - self.origin.1);
        let mut best: Option<(i64, u32)> = None;
        for r in 0..=NEAR_DM / CELL_DM + 1 {
            for y in (gy - r).max(0)..=(gy + r).min(self.rows - 1) {
                // the ring: whole rows at top and bottom, else its two sides
                let xs: &[i64] = if (y - gy).abs() == r { &[] } else { &[gx - r, gx + r] };
                let row = (gx - r..=gx + r).filter(|_| xs.is_empty());
                for x in row.chain(xs.iter().copied()) {
                    if x < 0 || x >= self.cols {
                        continue;
                    }
                    let k = (y * self.cols + x) as u32;
                    if !open(k) {
                        continue;
                    }
                    for &i in &self.cells[k as usize] {
                        let d = dist(self.list[i as usize].at, p);
                        if d <= NEAR_DM && best.is_none_or(|b| (d, i) < b) && free(i) {
                            best = Some((d, i));
                        }
                    }
                }
            }
            // nothing in a farther ring lies nearer than r cells
            if best.is_some_and(|(d, _)| d <= r * CELL_DM) {
                break;
            }
        }
        best.map(|(_, i)| i)
    }

    pub fn memory_bytes(&self) -> usize {
        self.list.capacity() * std::mem::size_of::<Stand>()
            + self.on_plot.iter().map(|v| v.capacity() * 4 + 24).sum::<usize>()
            + self.cells.iter().map(|v| v.capacity() * 4 + 24).sum::<usize>()
            + self.cell_of.capacity() * 4
    }
}

/// Width and length of a stall on a plot, and the aisle between rows.
const STALL_W: i64 = 25;
const STALL_L: i64 = 50;
const AISLE: i64 = 60;

/// Stalls of a business plot in its frame (along to the right of the
/// front, back from the front line) with the turn of the car's nose from
/// the front direction: in the yard in rows facing an aisle, from the back
/// of the plot towards the house; without a drive in one row before the
/// house (crosswise where the front garden is deep enough, else lengthwise).
/// Never on the house, never outside the plot's rectangle.
fn stalls(p: &crate::town::Plot, (a, f, c): (P, P, P), yard: bool) -> Vec<(i64, i64, i64)> {
    let (w, d) = (i64::from(p.width_dm), i64::from(p.depth_dm));
    let house = house_box(p, (a, f, c));
    let clear = |along: i64, back: i64, half_a: i64, half_b: i64| {
        along - half_a >= -w / 2
            && along + half_a <= w / 2
            && back - half_b >= 0
            && back + half_b <= d
            && house.is_none_or(|(a0, a1, b0, b1)| {
                along + half_a <= a0 || along - half_a >= a1 || back + half_b <= b0 || back - half_b >= b1
            })
    };
    let want = usize::from(p.stalls);
    let mut out = Vec::new();
    // stalls from the middle of the row outwards: on a wide plot they lie
    // by the drive, where cars turn in from the lane
    let row = |back: i64, half_a: i64, half_b: i64, nose: i64, out: &mut Vec<(i64, i64, i64)>| {
        let step = 2 * half_a;
        let mut free = Vec::new();
        let mut along = -w / 2 + half_a;
        while along + half_a <= w / 2 {
            if clear(along, back, half_a, half_b) {
                free.push(along);
            }
            along += step;
        }
        free.sort_by_key(|&x| (x.abs(), x));
        for along in free.into_iter().take(want.saturating_sub(out.len())) {
            out.push((along, back, nose));
        }
    };
    if yard {
        // pairs of rows nose to the aisle, from the back
        let mut back = d - STALL_L / 2;
        let mut nose = 0;
        while back - STALL_L / 2 >= 0 && out.len() < want {
            row(back, STALL_W / 2, STALL_L / 2, nose, &mut out);
            back -= if nose == 0 { STALL_L + AISLE } else { STALL_L };
            nose = 180 - nose;
        }
    } else {
        let front = i64::from(p.front_dm);
        if front >= STALL_L {
            row(STALL_L / 2, STALL_W / 2, STALL_L / 2, 180, &mut out);
        } else if front >= STALL_W {
            row(STALL_W / 2, 30, STALL_W / 2, 90, &mut out);
        }
    }
    out
}

/// Whether the cars on two stands would touch (separating axes, the
/// car's rectangle from `car_length_dm` and `car_width_dm`).
pub fn cars_overlap(a: &Stand, b: &Stand, t: &TrafficBalance) -> bool {
    // full length and width against twice the distance: no rounding
    let (hl, hw) = (i64::from(t.car_length_dm), i64::from(t.car_width_dm));
    let d = (b.at.0 - a.at.0, b.at.1 - a.at.1);
    if d.0.abs() > 2 * hl || d.1.abs() > 2 * hl {
        return false;
    }
    // forward and side of a heading, in 1024ths
    let axes = |deg: i64| {
        let (s, c) = crate::trig::dir(deg);
        [(s, c), (c, -s)]
    };
    let (ea, eb) = (axes(a.heading_deg), axes(b.heading_deg));
    let reach = |e: [(i64, i64); 2], n: (i64, i64)| {
        hl * (e[0].0 * n.0 + e[0].1 * n.1).abs() + hw * (e[1].0 * n.0 + e[1].1 * n.1).abs()
    };
    ea.iter().chain(eb.iter()).all(|&n| {
        // both sides in 1024ths squared of a dm
        2 * (d.0 * n.0 + d.1 * n.1).abs() * 1024 < reach(ea, n) + reach(eb, n)
    })
}

/// The house of a plot in the plot's frame: (left, right, front, back).
fn house_box(p: &crate::town::Plot, (a, f, c): (P, P, P)) -> Option<(i64, i64, i64, i64)> {
    p.house.map(|h| {
        let rel = (i64::from(h.x_dm) - c.0, i64::from(h.y_dm) - c.1);
        let along = (rel.0 * a.0 + rel.1 * a.1) / crate::roads::S;
        let back = -(rel.0 * f.0 + rel.1 * f.1) / crate::roads::S;
        let (hw, hd) = (i64::from(h.width_dm) / 2, i64::from(h.depth_dm) / 2);
        (along - hw, along + hw, back - hd, back + hd)
    })
}

/// Stands in the parking strips of streets and main roads, one every
/// `bay_dm`, clear of drives and junctions; a bus bay in the middle of
/// long main roads and streets, `bus_stop_gap_dm` apart.
fn street_stands(net: &RoadNet, st: &CityStreets, t: &TrafficBalance, out: &mut Vec<Stand>) {
    let bay = i64::from(t.bay_dm);
    let pick = |v: (u32, u32, u32), c: RoadClass| i64::from([v.0, v.1, v.2][c.index()]);
    // drives of plots per way, as arc lengths along the centre line
    let mut drives: Vec<Vec<i64>> = vec![Vec::new(); net.ways.len()];
    for (pi, p) in st.plots.iter().enumerate() {
        if p.access == PlotAccess::None {
            continue;
        }
        let Some(acc) = net.access.get(pi).copied().flatten() else {
            continue;
        };
        let w = net.dirs[acc.at[0].0 as usize].way;
        let way = &net.ways[w as usize];
        let cum = cumulative(&way.centre);
        drives[w as usize].push(crate::roads::project(&way.centre, &cum, acc.front).0);
    }
    // bus stops: main roads first, then streets, longest first; a stop
    // keeps `bus_stop_gap_dm` from every other
    let mut cand: Vec<usize> = (0..net.ways.len())
        .filter(|&wi| {
            let w = &net.ways[wi];
            matches!(w.class, RoadClass::Main | RoadClass::Street)
                && pick(t.parking_dm, w.class) > 0
                && cumulative(&w.centre).last().copied().unwrap_or(0) >= i64::from(t.bus_bay_min_way_dm)
        })
        .collect();
    let way_len = |wi: usize| cumulative(&net.ways[wi].centre).last().copied().unwrap_or(0);
    cand.sort_by_key(|&wi| (net.ways[wi].class != RoadClass::Main, std::cmp::Reverse(way_len(wi)), wi));
    let mut bus_way = vec![false; net.ways.len()];
    let mut stops: Vec<P> = Vec::new();
    for wi in cand {
        let c = &net.ways[wi].centre;
        let cum = cumulative(c);
        let m = point_at(c, &cum, way_len(wi) / 2);
        if stops.iter().all(|&q| dist(q, m) >= i64::from(t.bus_stop_gap_dm)) {
            stops.push(m);
            bus_way[wi] = true;
        }
    }
    for (wi, way) in net.ways.iter().enumerate() {
        let parking = pick(t.parking_dm, way.class);
        if parking == 0 {
            continue;
        }
        let cum = cumulative(&way.centre);
        let len = cum.last().copied().unwrap_or(0);
        let end_clear = |j: u32| {
            if net.junctions[j as usize].arms.len() >= 3 {
                i64::from(t.stop_line_dm) + i64::from(t.bay_junction_clear_dm)
            } else {
                i64::from(t.bay_junction_clear_dm)
            }
        };
        let d0 = &net.dirs[way.dirs[0] as usize];
        let (from, to) = (end_clear(d0.from_j), len - end_clear(d0.to_j));
        let bus = bus_way[wi];
        let mid = len / 2;
        let bus_half = i64::from(t.bus_bay_dm) / 2;
        if bus {
            for side in 0..2 {
                out.extend(stand_at(net, wi, &cum, mid, side, parking, StandKind::BusBay, t));
            }
        }
        let clear = i64::from(t.bay_drive_clear_dm) + bay / 2;
        let mut s = from + bay / 2;
        while s + bay / 2 <= to {
            let free = drives[wi].iter().all(|&d| (d - s).abs() >= clear)
                && !(bus && (s - mid).abs() < bus_half + bay / 2);
            if free {
                for side in 0..2 {
                    out.extend(stand_at(net, wi, &cum, s, side, parking, StandKind::StreetBay, t));
                }
            }
            s += bay;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn stand_at(
    net: &RoadNet,
    wi: usize,
    cum: &[i64],
    s: i64,
    side: usize,
    parking: i64,
    kind: StandKind,
    t: &TrafficBalance,
) -> Option<Stand> {
    let way = &net.ways[wi];
    let c = &way.centre;
    let len = cum.last().copied().unwrap_or(0);
    let (a, b) = (point_at(c, cum, (s - 10).max(0)), point_at(c, cum, (s + 10).min(len)));
    let mut u = unit(a, b);
    if side == 1 {
        u = (-u.0, -u.1);
    }
    let depth = if kind == StandKind::BusBay {
        i64::from(t.bus_bay_depth_dm)
    } else {
        parking
    };
    let p = point_at(c, cum, s);
    let at = crate::roads::along(p, right(u), way.half_road_dm + depth / 2);
    // inside a bend the car would reach into the carriageway of the other
    // part of the way: no stand there
    let (d, _) = crate::roads::lateral(c, at);
    if d - i64::from(t.car_width_dm) / 2 < way.half_road_dm - 1 {
        return None;
    }
    let heading_deg = crate::trig::angle_of(u.0, u.1);
    // a car pulls in from behind and leaves ahead, a turn radius away, on
    // the lane of its own side only: no turning across the road
    let lane = way.dirs[side];
    let d = &net.dirs[lane as usize];
    let sd = crate::roads::project(&d.lane, &d.cum, at).0;
    let reach = i64::from(t.bay_dm);
    let last = d.bounds.len().saturating_sub(1) as u32;
    // a car pulls in from a cell boundary behind the stand, never the
    // lane's start (boundary 0 is never a destination): no stand in the
    // first cell after a junction, which no route could reach
    let arrive = d.bounds.iter().rposition(|&b| b <= sd - reach).map_or(0, |k| k as u32);
    if arrive == 0 {
        return None;
    }
    let leave = d.bounds.iter().position(|&b| b >= sd + reach).map_or(last, |k| k as u32);
    // the other lane: never a destination (boundary 0), never a start
    // (the last boundary)
    let other = way.dirs[1 - side];
    let other_last = net.dirs[other as usize].bounds.len().saturating_sub(1) as u32;
    let mut at_pair = [(lane, arrive), (other, 0)];
    let mut leave = [(lane, leave), (other, other_last)];
    if side == 1 {
        at_pair.swap(0, 1);
        leave.swap(0, 1);
    }
    Some(Stand {
        kind,
        plot: NONE,
        way: wi as u32,
        at,
        heading_deg,
        access: Access {
            at: at_pair,
            leave,
            front: at,
        },
        walk: net.walk.side_edge.get(wi).map(|sides| {
            let edge = sides[side];
            let e = &net.walk.edges[edge as usize];
            let s = crate::roads::project(&e.pts, &e.cum, at).0;
            crate::walkways::Front {
                edge,
                s,
                at: e.point(s),
                door: at,
            }
        }),
        via: Vec::new(),
    })
}
