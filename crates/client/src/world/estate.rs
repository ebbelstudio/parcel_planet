//! Trade and industrial estates in the city view (Keith, 08.12.2026: the
//! estates must look authentic, not loose halls on bare paving).
//!
//! A hall's plot gets, besides the paving and car park of
//! `plots::hall_yard`: a mesh fence round the plot with a drive at the
//! street (barrier and gatehouse on a large works, a sliding gate on a small
//! one), a company sign at the drive, a strip of green with trees along the
//! street front, and a used loading yard (`procgen::estate::yard`: trucks at
//! the docks, trailers, containers, cage boxes, a compactor, skips; silos at
//! a factory). Land left over in an estate (a plot without a building) is a
//! green strip with trees between the yards.
//!
//! Everything here works in the plot frame of `plots` (x across the plot,
//! +Z towards the street, front edge at z = depth / 2).

use super::plots::{hall_car_park, Plot, YardParts};
use super::style::PlotStyle;
use super::poly;
use procgen::estate::{self, YardPlan};
use procgen::industry::{Side, Trade};
use procgen::mesh::{rot_y, Place};
use procgen::{Kit, Mesh};

/// The openings of a hall towards its yard, in the plot frame: where its
/// loading docks and drive-in gates are (`socket_dock_<i>`, `socket_gate_<i>`
/// of the hall mesh), and what the hall is used for.
#[derive(Clone, Debug)]
pub struct Openings {
    pub trade: Trade,
    /// Ground point before each dock where a truck's doors stand.
    pub docks: Vec<[f32; 2]>,
    pub gates: Vec<[f32; 2]>,
}

impl Openings {
    /// From the hall mesh as built for the plot: `centre` is the hall's
    /// centre in the plot frame (the hall is turned like its plot).
    pub fn from_hall(mesh: &Mesh, trade: Trade, centre: [f32; 2]) -> Self {
        let at = |prefix: &str| -> Vec<[f32; 2]> {
            mesh.sockets.iter().filter(|s| s.name.starts_with(prefix)).map(|s| [centre[0] + s.pos[0], centre[1] + s.pos[2]]).collect()
        };
        Openings { trade, docks: at("socket_dock_"), gates: at("socket_gate_") }
    }
}

/// What the estate put on a plot, for `world.stats`.
#[derive(Clone, Copy, Debug, Default)]
pub struct Dressed {
    pub fences: usize,
    pub gates: usize,
    pub trucks: usize,
    pub trailers: usize,
    pub props: usize,
    pub green: usize,
}

impl std::ops::AddAssign for Dressed {
    fn add_assign(&mut self, o: Self) {
        self.fences += o.fences;
        self.gates += o.gates;
        self.trucks += o.trucks;
        self.trailers += o.trailers;
        self.props += o.props;
        self.green += o.green;
    }
}

/// The inner rectangle of a plot's outline (x_lo, z_lo, x_hi, z_hi): the
/// land every side of it reaches.
fn inner(plot: &Plot) -> [f32; 4] {
    let o = plot.outline_local();
    let hd = plot.depth / 2.0;
    [o[0][0].max(o[3][0]).max(-plot.width / 2.0), o[2][1].max(o[3][1]).min(-hd), o[1][0].min(o[2][0]).min(plot.width / 2.0), hd]
}

/// Frame of the yard before the hall's wall on `side`: origin on the wall
/// and the yaw that turns +Z out of the wall (as `Side::place`).
fn wall_frame(side: Side, house: ([f32; 2], [f32; 2])) -> ([f32; 2], f32) {
    use std::f32::consts::{FRAC_PI_2, PI};
    let (h0, h1) = house;
    let (cx, cz) = ((h0[0] + h1[0]) / 2.0, (h0[1] + h1[1]) / 2.0);
    match side {
        Side::Front => ([cx, h1[1]], 0.0),
        Side::Back => ([cx, h0[1]], PI),
        Side::Left => ([h1[0], cz], FRAC_PI_2),
        Side::Right => ([h0[0], cz], -FRAC_PI_2),
    }
}

/// A plot point in the frame of the yard (u along the wall, v out of it).
fn to_plan(p: [f32; 2], origin: [f32; 2], yaw: f32) -> [f32; 2] {
    let q = rot_y([p[0] - origin[0], 0.0, p[1] - origin[1]], -yaw);
    [q[0], q[2]]
}

/// A rectangle of the plot frame as the box around it in the yard frame.
fn rect_to_plan(r: [f32; 4], origin: [f32; 2], yaw: f32) -> [f32; 4] {
    let pts = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]].map(|p| to_plan(p, origin, yaw));
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for p in pts {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    [lo[0], lo[1], hi[0], hi[1]]
}

/// The side of a hall with its docks and gates: the yard, but a market
/// loads at the back of its car park (`HallDesign::dock_side`).
pub fn dock_side(trade: Trade, yard: Side) -> Side {
    if trade == Trade::Market && yard == Side::Front { Side::Back } else { yard }
}

/// How deep the yard before the hall's docks is, in metres: the room a
/// lorry has to turn and back up (`Hall::apron`).
pub fn apron(plot: &Plot, trade: Trade) -> f32 {
    let (Some((h0, h1)), Some(yard)) = (plot.house_local(), plot.hall_yard) else {
        return 0.0;
    };
    let r = inner(plot);
    match dock_side(trade, yard) {
        Side::Front => r[3] - h1[1],
        Side::Back => h0[1] - r[1],
        Side::Left => r[2] - h1[0],
        Side::Right => h0[0] - r[0],
    }
    .max(0.0)
}

/// Where the drive reaches the street: centre x on the front edge and its
/// width, or None where there is no room beside the hall. It keeps off the
/// side of the car park where it can.
fn drive(kit: &Kit, side: Side, house: ([f32; 2], [f32; 2]), r: [f32; 4], park: Option<Side>) -> Option<(f32, f32)> {
    let (h0, h1) = house;
    let want = kit.num("estate.drive_w");
    // (whole cells of the building grid wide; a narrow strip still takes
    // vans and fork lifts)
    let cell = kit.num("hall.cell");
    let strip = |a: f32, b: f32| (b - a >= kit.num("estate.drive_min_w")).then(|| ((a + b) / 2.0, want.min(((b - a) / cell + 1e-3).floor() * cell)));
    match side {
        Side::Front => Some(((r[0] + r[2]) / 2.0, want)),
        Side::Left => strip(h1[0], r[2]).or_else(|| strip(r[0], h0[0])),
        Side::Right => strip(r[0], h0[0]).or_else(|| strip(h1[0], r[2])),
        // a yard behind the hall: along the wider strip beside it
        Side::Back => {
            let (left, right) = (strip(h1[0], r[2]), strip(r[0], h0[0]));
            let wider = r[2] - h1[0] >= h0[0] - r[0];
            match park {
                Some(Side::Left) => right.or(left),
                Some(Side::Right) => left.or(right),
                _ if wider => left.or(right),
                _ => right.or(left),
            }
        }
    }
}

/// The polyline `path` without its parts inside any of the rectangles
/// `holes` ([x0, z0, x1, z1]), as runs of joined points; runs shorter than
/// a fence panel are dropped.
fn fence_runs(path: &[[f32; 2]], holes: &[[f32; 4]]) -> Vec<Vec<[f32; 2]>> {
    let mut pieces: Vec<[[f32; 2]; 2]> = path.windows(2).map(|w| [w[0], w[1]]).collect();
    for h in holes {
        pieces = pieces.into_iter().flat_map(|[a, b]| poly::outside_rect(a, b, [h[0], h[1]], [h[2], h[3]])).collect();
    }
    let mut runs: Vec<Vec<[f32; 2]>> = Vec::new();
    for [a, b] in pieces {
        match runs.last_mut() {
            Some(run) if run.last().is_some_and(|l| (l[0] - a[0]).hypot(l[1] - a[1]) < 1e-3) => run.push(b),
            _ => runs.push(vec![a, b]),
        }
    }
    runs.retain(|r| poly::length(r) >= 0.8);
    runs
}

/// Dresses the plot of a hall: fence, drive with gate and sign, green
/// along the street and the loading yard. Adds to `out` (mesh and trees).
pub fn dress(kit: &Kit, seed: u64, plot: &Plot, style: &PlotStyle, open: &Openings, out: &mut YardParts) -> Dressed {
    let mut done = Dressed::default();
    let (Some(house), Some(side)) = (plot.house_local(), plot.hall_yard) else {
        return done;
    };
    let (h0, h1) = house;
    let r = inner(plot);
    let front = r[3];
    let key = plot.building.unwrap_or(plot.id);
    let market = open.trade == Trade::Market;
    let park = if plot.stalls > 0 { hall_car_park(plot, house, side, style) } else { None };
    // the docks and gates and the yard before them, reached by the drive
    let docks = dock_side(open.trade, side);
    let gate = drive(kit, docks, house, r, park.map(|p| p.1));
    let inset = kit.num("estate.fence_inset");
    let big = plot.width * plot.depth >= kit.num("estate.works_area") && matches!(open.trade, Trade::Factory | Trade::Warehouse);
    // the drive: a corridor from the street to the yard, kept free
    let mut keep: Vec<[f32; 4]> = park.iter().map(|p| p.0).collect();
    if let Some((x, w)) = gate {
        // beside the hall to a yard behind it, else from the hall's front
        let from = if docks == Side::Back { h0[1] } else { h1[1] };
        keep.push([x - w / 2.0, from.min(front - 1.0), x + w / 2.0, front]);
    }
    // ---- loading yard
    if !open.docks.is_empty() || !open.gates.is_empty() {
        let side = docks;
        let (origin, yaw) = wall_frame(side, house);
        let yard_r = match side {
            Side::Front => [r[0], h1[1], r[2], front],
            Side::Back => [r[0], r[1], r[2], h0[1]],
            Side::Left => [h1[0], r[1], r[2], front],
            Side::Right => [r[0], r[1], h0[0], front],
        };
        // a green strip along the street stays out of the yard
        let green_d = if side == Side::Front { 0.0 } else { kit.num("estate.front_green_m") };
        let yard_r = [yard_r[0] + inset + 0.3, yard_r[1] + inset + 0.3, yard_r[2] - inset - 0.3, yard_r[3].min(front - green_d - inset - 0.3)];
        let rp = rect_to_plan(yard_r, origin, yaw);
        let reach_of = |p: [f32; 2]| to_plan(p, origin, yaw);
        let plan = YardPlan {
            x0: rp[0],
            x1: rp[2],
            depth: rp[3].max(0.0),
            docks: open.docks.iter().map(|&p| reach_of(p)).filter(|q| q[1].abs() < 4.0).map(|q| (q[0], q[1].max(0.2))).collect(),
            gates: open.gates.iter().map(|&p| reach_of(p)).filter(|q| q[1].abs() < 2.0).map(|q| (q[0], kit.num("hall.big_gate_w"))).collect(),
            keep_free: keep.iter().map(|&k| rect_to_plan(k, origin, yaw)).collect(),
            entry: gate.map(|(x, w)| (reach_of([x, if side == Side::Back { h0[1] } else { front - 1.0 }])[0], w)),
            factory: open.trade == Trade::Factory,
            busy: [0.5, 0.75, 0.9][usize::from(plot.width * plot.depth >= 2500.0) + usize::from(big)],
            key,
        };
        let layout = estate::yard(kit, seed, &plan);
        out.mesh.extend_placed(&layout.mesh, &Place::at([origin[0], 0.0, origin[1]]).yaw(yaw));
        done.trucks += layout.trucks;
        done.trailers += layout.trailers;
        done.props += layout.props;
    }
    // ---- green along the street, with a row of trees, where the hall
    // stands back from it (not before a market's car park or the drive)
    let lawn_from = if side == Side::Front { front } else { h1[1] + 1.0 };
    let green_d = kit.num("estate.front_green_m").min(front - lawn_from - inset);
    if green_d >= 1.5 {
        let (z0, z1) = (front - inset - green_d, front - inset);
        let mut gaps: Vec<(f32, f32)> = Vec::new();
        if let Some((x, w)) = gate {
            gaps.push((x - w / 2.0 - 0.5, x + w / 2.0 + 0.5));
        }
        if let Some((p, Side::Front)) = park {
            gaps.push((p[0] - 0.5, p[2] + 0.5));
        }
        let spacing = kit.num("estate.tree_spacing_m");
        let mut x = r[0] + inset + 0.3;
        for (a, b) in gaps.iter().copied().chain([(r[2] - inset - 0.3, f32::MAX)]) {
            let b0 = a.min(r[2] - inset - 0.3);
            if b0 - x >= 2.0 {
                let lawn = procgen::town::lawn(kit, b0 - x, green_d);
                out.mesh.extend_placed(&lawn, &Place::at([(x + b0) / 2.0, 0.0, (z0 + z1) / 2.0]));
                out.taken.push([x, z0, b0, z1]);
                let n = ((b0 - x) / spacing).floor() as usize;
                for i in 0..n {
                    let tx = x + (b0 - x) * (i as f32 + 0.5) / n as f32;
                    out.trees.push(([tx, (z0 + z1) / 2.0], (key as usize).wrapping_add(i)));
                }
                done.green += 1;
            }
            x = b.min(r[2]);
        }
    }
    // ---- fence round the plot, open at the drive (a market stays open)
    if !market {
        let o = poly::inset(&plot.outline_local(), inset);
        if o.len() == 4 {
            // front start, front end, back end, back start
            let (f0, f1, b1, b0) = (o[0], o[1], o[2], o[3]);
            // a car park reaching the plot's edge joins the neighbour's:
            // no fence runs through it (Keith's screenshot 09.12.2026)
            let holes: Vec<[f32; 4]> = park.iter().map(|p| p.0).map(|q| [q[0] - inset - 0.5, q[1] - inset - 0.5, q[2] + inset + 0.5, q[3] + inset + 0.5]).collect();
            for run in fence_runs(&[f1, b1, b0, f0], &holes) {
                out.mesh.extend(&estate::mesh_fence(kit, &run));
            }
            done.fences += 1;
            // the front, except the drive and a car park open to the street
            let mut cuts: Vec<(f32, f32)> = Vec::new();
            if let Some((x, w)) = gate {
                cuts.push((x - w / 2.0, x + w / 2.0));
            }
            if let Some((p, Side::Front)) = park {
                cuts.push((p[0], p[2]));
            }
            cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (xa, xb) = (f0[0].min(f1[0]), f0[0].max(f1[0]));
            let z_at = |x: f32| f0[1] + (f1[1] - f0[1]) * (x - f0[0]) / (f1[0] - f0[0]).max(1e-3);
            let mut x = xa;
            for (a, b) in cuts.into_iter().chain([(xb, xb)]) {
                if a - x >= 0.8 {
                    out.mesh.extend(&estate::mesh_fence(kit, &[[x, z_at(x)], [a.min(xb), z_at(a.min(xb))]]));
                }
                x = x.max(b);
            }
        }
    }
    // ---- the drive's gate, gatehouse and the company sign
    if let Some((x, w)) = gate {
        let z = front - inset;
        if !market {
            if big {
                out.mesh.extend_placed(&estate::barrier(kit, w - 0.6, 0.0), &Place::at([x - w / 2.0 + 0.3, 0.0, z - 1.2]));
                let (gw, gd) = (kit.num("estate.gatehouse_w"), kit.num("estate.gatehouse_d"));
                let at = [x + w / 2.0 + 0.6 + gw / 2.0, z - 1.0 - gd / 2.0];
                // only where it stands clear of the hall, the car park and the green
                let foot = [at[0] - gw / 2.0 - 0.3, at[1] - gd / 2.0, at[0] + gw / 2.0 + 0.9, at[1] + gd / 2.0 + 0.4];
                let clear_of = |t: &[f32; 4]| foot[2] <= t[0] || foot[0] >= t[2] || foot[3] <= t[1] || foot[1] >= t[3];
                if foot[2] <= r[2] - inset && clear_of(&[h0[0], h0[1], h1[0], h1[1]]) && park.is_none_or(|p| clear_of(&p.0)) {
                    out.mesh.extend_placed(&estate::gatehouse(kit, seed, key), &Place::at([at[0], 0.0, at[1]]).yaw(std::f32::consts::PI));
                    out.taken.push(foot);
                }
            } else {
                out.mesh.extend_placed(&estate::sliding_gate(kit, w), &Place::at([x - w / 2.0, 0.0, z]));
            }
            done.gates += 1;
        }
        // the sign stands on the green before the fence, beside the drive
        let sx = if x - w / 2.0 - 1.4 > r[0] + 1.0 { x - w / 2.0 - 1.2 } else { x + w / 2.0 + 1.2 };
        out.mesh.extend_placed(&estate::company_sign(kit, seed, key), &Place::at([sx, 0.0, front - inset * 0.5]));
    }
    done
}

/// Land left over in an estate: lawn with a few trees on a grid.
pub fn green_strip(kit: &Kit, plot: &Plot, out: &mut YardParts) -> bool {
    let o = plot.outline_local();
    if poly::area2(&o).abs() / 2.0 < 20.0 {
        return false;
    }
    let y = kit.num("garden.lawn_height");
    poly::fill(&mut out.mesh, &o, y, kit.color("garden.lawn"));
    let spacing = kit.num("estate.tree_spacing_m") * 1.4;
    let r = inner(plot);
    let (nx, nz) = (((r[2] - r[0]) / spacing).floor() as usize, ((r[3] - r[1]) / spacing).floor() as usize);
    for i in 0..nx {
        for j in 0..nz {
            let p = [r[0] + (r[2] - r[0]) * (i as f32 + 0.5) / nx as f32, r[1] + (r[3] - r[1]) * (j as f32 + 0.5) / nz as f32];
            if poly::contains(&o, p) && !(i + j + plot.id as usize).is_multiple_of(3) {
                out.trees.push((p, plot.id as usize + i * 7 + j));
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use procgen::industry::Hall;

    fn kit() -> Kit {
        Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    }

    /// Keith's screenshot 09.12.2026: fences ran through the joined car
    /// parks of neighbouring halls.
    #[test]
    fn fences_leave_out_car_parks_and_keep_corners_joined() {
        let path = [[10.0, 0.0], [10.0, 20.0], [0.0, 20.0], [0.0, 0.0]];
        // a car park over the back edge between x 2 and 6
        let runs = fence_runs(&path, &[[2.0, 15.0, 6.0, 25.0]]);
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(runs[0], vec![[10.0, 0.0], [10.0, 20.0], [6.0, 20.0]]);
        assert_eq!(runs[1], vec![[2.0, 20.0], [0.0, 20.0], [0.0, 0.0]]);
        assert_eq!(fence_runs(&path, &[]), vec![path.to_vec()]);
    }

    /// A rectangular hall plot `w` by `d` at the origin with the hall `hw`
    /// by `hd` standing `front` metres back from the street.
    fn hall_plot(w: f32, d: f32, hw: f32, hd: f32, front: f32, yard: Side, trade: Trade) -> (Plot, Openings) {
        let mut p = Plot { id: 4, building: Some(9), width: w, depth: d, hall_yard: Some(yard), ..Default::default() };
        let (x, z) = (w / 2.0, d / 2.0);
        p.outline = [[-x, z], [x, z], [x, -z], [-x, -z]].map(|c| p.face(c)).to_vec();
        let centre = [0.0, z - front - hd / 2.0];
        p.house = Some((p.face(centre), hw, hd));
        let mesh = procgen::industry::hall(&kit(), 1, &Hall::new(hw, hd, trade, 9).yard(yard));
        let open = Openings::from_hall(&mesh, trade, centre);
        (p, open)
    }

    fn inside(p: &Plot, m: &Mesh) -> bool {
        let r = inner(p);
        m.positions.iter().all(|q| q[0] >= r[0] - 1.2 && q[0] <= r[2] + 1.2 && q[2] >= r[1] - 1.2 && q[2] <= r[3] + 0.5)
    }

    /// Keith, 08.12.2026: an estate plot is fenced, has a drive with a
    /// gate and a sign, green along the street and a yard in use: trucks
    /// at the docks; everything stays on the plot and off the hall.
    #[test]
    fn estate_plots_are_fenced_with_a_gate_and_their_yards_are_in_use() {
        let (kit, style) = (kit(), crate::world::style::WorldStyle::builtin().unwrap().plots);
        for (yard, trade) in [(Side::Back, Trade::Warehouse), (Side::Left, Trade::Factory), (Side::Right, Trade::Warehouse)] {
            let (p, open) = hall_plot(80.0, 90.0, 36.0, 30.0, 12.0, yard, trade);
            assert!(!open.docks.is_empty(), "{yard:?}: the hall has docks");
            let mut parts = YardParts::default();
            let done = dress(&kit, 1, &p, &style, &open, &mut parts);
            assert!(done.fences == 1 && done.gates == 1, "{yard:?}: {done:?}");
            assert!(done.trucks >= 1, "{yard:?}: a truck at the docks: {done:?}");
            assert!(done.props >= 2, "{yard:?}: things in the yard: {done:?}");
            assert!(done.green >= 1 && !parts.trees.is_empty(), "{yard:?}: green along the street");
            assert!(inside(&p, &parts.mesh), "{yard:?}: everything on the plot");
            // nothing of the yard stands in the hall
            let (h0, h1) = p.house_local().unwrap();
            let into = parts.mesh.positions.iter().filter(|q| q[1] > 0.2 && q[0] > h0[0] + 0.5 && q[0] < h1[0] - 0.5 && q[2] > h0[1] + 0.5 && q[2] < h1[1] - 0.5).count();
            assert_eq!(into, 0, "{yard:?}: pieces inside the hall");
        }
        // a supermarket stays open to the street: no fence, no gate
        let (p, open) = hall_plot(50.0, 70.0, 30.0, 25.0, 25.0, Side::Back, Trade::Market);
        let mut parts = YardParts::default();
        let done = dress(&kit, 1, &p, &style, &open, &mut parts);
        assert_eq!((done.fences, done.gates), (0, 0));
    }

    #[test]
    fn leftover_estate_land_is_green_with_trees() {
        let kit = kit();
        let mut p = Plot { id: 2, width: 30.0, depth: 40.0, ..Default::default() };
        p.outline = [[-15.0, 20.0], [15.0, 20.0], [15.0, -20.0], [-15.0, -20.0]].map(|c| p.face(c)).to_vec();
        let mut parts = YardParts::default();
        assert!(green_strip(&kit, &p, &mut parts));
        assert!(!parts.mesh.is_empty() && !parts.trees.is_empty());
    }
}
