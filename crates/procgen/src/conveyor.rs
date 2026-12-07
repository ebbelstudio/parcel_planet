//! Sorting-centre conveyors on the 1 m grid of the raster editor: straight
//! and sloped belts, curves, diverters, the high belt with destination
//! chutes, the spiral conveyor, the telescopic belt of the loading dock,
//! walkways and stairs.
//!
//! The look follows the Meshy tile `conv_belt_straight_a`: mustard frame,
//! dark belt, coral end rollers, mint guard rails, sage braces, wooden feet.
//! Scanner gate, manual-check desk and dock door come from Meshy; the
//! control cabinet and the roll cage are built here as well.
//!
//! Conventions: flow runs along +Z, pivot is the bottom centre of the
//! footprint, `y = 0` is the hall floor and level `n` has its belt top at
//! `n * conv.level_height + conv.belt_top`. Legs always reach the hall floor.
//!
//! Animation stays with the view and is stateless:
//! - Belt motion: [`cleat`] once, drawn many times at [`BeltRun::cleats`]
//!   (a function of time and belt speed).
//! - Parcels on a belt follow [`BeltRun::point_at`]; the simulation's belt
//!   sections map onto the runs of a part.
//! - [`Moving`] parts: the diverter's pusher turns about its pivot, the
//!   telescope sections slide along +Z by [`telescope_offsets`].

use crate::kit::Kit;
use crate::mesh::{add, cross, dot, len, lerp, norm, scale, sub, Mesh, Place, V3};
use std::f32::consts::{FRAC_PI_2, TAU};

/// Centre line of a belt surface, in flow direction.
#[derive(Clone, Debug, PartialEq)]
pub struct BeltRun {
    pub points: Vec<V3>,
}

impl BeltRun {
    pub fn new(points: Vec<V3>) -> Self {
        Self { points }
    }

    pub fn length(&self) -> f32 {
        self.points.windows(2).map(|w| len(sub(w[1], w[0]))).sum()
    }

    /// Position and unit flow direction at distance `s` from the start
    /// (clamped to the run).
    pub fn point_at(&self, s: f32) -> (V3, V3) {
        let mut rest = s.max(0.0);
        let last = self.points.len().saturating_sub(2);
        for (i, w) in self.points.windows(2).enumerate() {
            let l = len(sub(w[1], w[0]));
            if rest <= l || i == last {
                let t = if l > 1e-6 { (rest / l).min(1.0) } else { 0.0 };
                return (lerp(w[0], w[1], t), norm(sub(w[1], w[0])));
            }
            rest -= l;
        }
        let p = self.points.last().copied().unwrap_or([0.0; 3]);
        (p, [0.0, 0.0, 1.0])
    }

    /// Where the cleats of a belt running at `speed` m/s are at time `t`:
    /// position on the belt top and flow direction. Periodic in
    /// `pitch / speed`, so the view needs no state.
    pub fn cleats(&self, kit: &Kit, t: f32, speed: f32) -> Vec<(V3, V3)> {
        let pitch = kit.num("conv.cleat_pitch");
        let phase = (t * speed).rem_euclid(pitch);
        let total = self.length();
        let mut out = Vec::new();
        let mut s = phase;
        while s < total {
            out.push(self.point_at(s));
            s += pitch;
        }
        out
    }
}

/// A part that the view moves: turned about `pivot` (pusher) or slid along
/// +Z (telescope sections). The mesh is in part coordinates at rest.
#[derive(Clone, Debug)]
pub struct Moving {
    pub name: String,
    pub pivot: V3,
    pub mesh: Mesh,
}

/// One conveyor part: static mesh, moving parts, belt runs and the
/// footprint in grid cells (across, along).
#[derive(Clone, Debug)]
pub struct Part {
    pub mesh: Mesh,
    pub moving: Vec<Moving>,
    pub runs: Vec<BeltRun>,
    pub cells: [u32; 2],
}

impl Part {
    /// Static mesh plus all moving parts at rest (contact sheet, previews).
    pub fn assembled(&self) -> Mesh {
        let mut m = self.mesh.clone();
        for mv in &self.moving {
            m.extend(&mv.mesh);
        }
        m
    }
}

/// Shape values used by every conveyor part.
struct Dims {
    cell: f32,
    level_h: f32,
    bw: f32,
    top: f32,
    bt: f32,
    fw: f32,
    fh: f32,
    leg: f32,
    foot: f32,
    foot_h: f32,
    rail_h: f32,
    rail_w: f32,
}

impl Dims {
    fn new(kit: &Kit) -> Self {
        Self {
            cell: kit.num("conv.cell"),
            level_h: kit.num("conv.level_height"),
            bw: kit.num("conv.belt_width"),
            top: kit.num("conv.belt_top"),
            bt: kit.num("conv.belt_thickness"),
            fw: kit.num("conv.frame_width"),
            fh: kit.num("conv.frame_height"),
            leg: kit.num("conv.leg"),
            foot: kit.num("conv.foot"),
            foot_h: kit.num("conv.foot_height"),
            rail_h: kit.num("conv.rail_height"),
            rail_w: kit.num("conv.rail_width"),
        }
    }
    fn belt_y(&self, level: u32) -> f32 {
        level as f32 * self.level_h + self.top
    }
    /// Sideways distance of the frame and rail centre lines.
    fn frame_dx(&self) -> f32 {
        self.bw / 2.0 + self.fw / 2.0
    }
}

/// Height of the belt top on `level`.
pub fn belt_height(kit: &Kit, level: u32) -> f32 {
    Dims::new(kit).belt_y(level)
}

/// Fewest cells a slope needs to climb `levels` levels without getting
/// steeper than `conv.max_slope`.
pub fn slope_min_cells(kit: &Kit, levels: u32) -> u32 {
    let d = Dims::new(kit);
    (levels as f32 * d.level_h / kit.num("conv.max_slope") / d.cell).ceil() as u32
}

const UP: V3 = [0.0, 1.0, 0.0];

/// Unit vector to the right of horizontal flow direction `d` (flow +Z has
/// +X on its left).
fn right_of(d: V3) -> V3 {
    norm(cross(norm([d[0], 0.0, d[2]]), UP))
}

/// Mitred right-hand vectors at every point of a centre line, scaled so
/// that offsets keep their width through bends.
fn sides_of(pts: &[V3]) -> Vec<V3> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let prev = (i > 0).then(|| right_of(sub(pts[i], pts[i - 1])));
            let next = (i + 1 < n).then(|| right_of(sub(pts[i + 1], pts[i])));
            match (prev, next) {
                (Some(a), Some(b)) => {
                    let m = norm(add(a, b));
                    scale(m, 1.0 / dot(m, a).max(0.5))
                }
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => [1.0, 0.0, 0.0],
            }
        })
        .collect()
}

/// Rectangular tube along a centre line: rings sit `dx` to the right and
/// `dy` above each point, `w` wide and `h` high (belt, frames, rails, walls).
fn tube(m: &mut Mesh, pts: &[V3], sides: &[V3], dx: f32, dy: f32, w: f32, h: f32, color: u8) {
    let ring = |i: usize| -> [V3; 4] {
        let s = sides[i];
        let c = add(pts[i], add(scale(s, dx), [0.0, dy, 0.0]));
        let (a, b) = (scale(s, w / 2.0), [0.0, h / 2.0, 0.0]);
        [sub(sub(c, a), b), sub(add(c, a), b), add(add(c, a), b), add(sub(c, a), b)]
    };
    let rings: Vec<[V3; 4]> = (0..pts.len()).map(ring).collect();
    let mid = |r: &[V3; 4]| scale(r.iter().fold([0.0; 3], |acc, p| add(acc, *p)), 0.25);
    for i in 0..rings.len().saturating_sub(1) {
        let (r0, r1) = (rings[i], rings[i + 1]);
        let center = lerp(mid(&r0), mid(&r1), 0.5);
        for k in 0..4 {
            let j = (k + 1) % 4;
            m.convex_quad([r0[k], r1[k], r1[j], r0[j]], center, color);
        }
        if i == 0 {
            m.convex_quad(r0, center, color);
        }
        if i + 2 == rings.len() {
            m.convex_quad(r1, center, color);
        }
    }
}

/// Leg from `top` straight down to the hall floor, with a wooden foot.
fn leg(m: &mut Mesh, kit: &Kit, d: &Dims, top: V3) {
    let foot = [top[0], d.foot_h, top[2]];
    if top[1] > d.foot_h + 1e-3 {
        m.beam(top, foot, d.leg, kit.color("conv.frame"));
    }
    let f = d.foot / 2.0;
    m.cuboid([top[0] - f, 0.0, top[2] - f], [top[0] + f, d.foot_h, top[2] + f], kit.color("conv.foot"), false);
}

/// Belt surface, side frames, guard rails (`rails`: right, left) and coral
/// end rollers along a centre line on the belt top.
fn belt_body(m: &mut Mesh, kit: &Kit, d: &Dims, pts: &[V3], rails: [bool; 2]) {
    let sides = sides_of(pts);
    tube(m, pts, &sides, 0.0, -d.bt / 2.0, d.bw, d.bt, kit.color("conv.belt"));
    let frame = kit.color("conv.frame");
    for sign in [1.0, -1.0] {
        tube(m, pts, &sides, sign * d.frame_dx(), 0.02 - d.fh / 2.0, d.fw, d.fh, frame);
    }
    for (k, sign) in [(0, 1.0), (1, -1.0)] {
        if rails[k] {
            tube(m, pts, &sides, sign * d.frame_dx(), d.rail_h, d.rail_w, d.rail_w, kit.color("conv.rail"));
        }
    }
    let r = kit.num("conv.roller");
    let last = pts.len() - 1;
    // rollers sit just inside the ends so parts end flush on the cell edge
    let inward = [norm(sub(pts[1], pts[0])), norm(sub(pts[last - 1], pts[last]))];
    for (k, i) in [0, last].into_iter().enumerate() {
        let s = sides[i];
        let c = add(add(pts[i], scale(inward[k], r)), [0.0, -d.bt - r * 0.6, 0.0]);
        let half = scale(s, d.bw / 2.0);
        m.beam(sub(c, half), add(c, half), 2.0 * r, kit.color("conv.roller"));
    }
}

/// Leg pairs, braces and rail posts at distances `stations` along `run`.
fn supports(m: &mut Mesh, kit: &Kit, d: &Dims, run: &BeltRun, stations: &[f32], rails: [bool; 2]) {
    let brace_h = kit.num("conv.brace_height");
    for &s in stations {
        let (p, dir) = run.point_at(s);
        let right = right_of(dir);
        let frame_bottom = p[1] + 0.02 - d.fh;
        let mut feet = Vec::new();
        for (k, sign) in [(0, 1.0), (1, -1.0)] {
            let at = add(p, scale(right, sign * d.frame_dx()));
            leg(m, kit, d, [at[0], frame_bottom, at[2]]);
            feet.push(at);
            if rails[k] {
                m.beam([at[0], p[1] + 0.02, at[2]], [at[0], p[1] + d.rail_h, at[2]], d.rail_w * 0.7, kit.color("conv.rail"));
            }
        }
        if frame_bottom > brace_h + 0.1 {
            let (a, b) = (feet[0], feet[1]);
            m.beam([a[0], brace_h, a[2]], [b[0], brace_h, b[2]], kit.num("conv.brace"), kit.color("conv.brace"));
        }
    }
}

/// Stations every `conv.leg_spacing` metres, the first and last just inside
/// the ends (two per 1 m tile, like the Meshy tile).
fn stations(kit: &Kit, length: f32) -> Vec<f32> {
    let n = (length / kit.num("conv.leg_spacing")).ceil().max(1.0) as usize;
    let (a, b) = (0.1_f32.min(length / 4.0), (length - 0.1).max(length * 0.75));
    (0..=n).map(|i| a + (b - a) * i as f32 / n as f32).collect()
}

fn in_out_sockets(m: &mut Mesh, run: &BeltRun) {
    let (a, da) = run.point_at(0.0);
    let (b, db) = run.point_at(run.length());
    m.socket("socket_in", a, scale(da, -1.0));
    m.socket("socket_out", b, db);
}

/// Belt along a centre line with legs and rails: the common body of all
/// belt parts.
fn belt_part(kit: &Kit, pts: Vec<V3>, rails: [bool; 2], cells: [u32; 2]) -> Part {
    let d = Dims::new(kit);
    let run = BeltRun::new(pts);
    let mut m = Mesh::new();
    belt_body(&mut m, kit, &d, &run.points, rails);
    supports(&mut m, kit, &d, &run, &stations(kit, run.length()), rails);
    in_out_sockets(&mut m, &run);
    Part { mesh: m, moving: Vec::new(), runs: vec![run], cells }
}

/// Straight belt `cells` long on `level`.
pub fn straight(kit: &Kit, cells: u32, level: u32) -> Part {
    let d = Dims::new(kit);
    let (l, y) = (cells as f32 * d.cell, d.belt_y(level));
    belt_part(kit, vec![[0.0, y, -l / 2.0], [0.0, y, l / 2.0]], [true, true], [1, cells])
}

/// Belt climbing (or falling) from `from_level` to `to_level` over `cells`.
/// Use at least [`slope_min_cells`].
pub fn slope(kit: &Kit, cells: u32, from_level: u32, to_level: u32) -> Part {
    let d = Dims::new(kit);
    let l = cells as f32 * d.cell;
    belt_part(kit, vec![[0.0, d.belt_y(from_level), -l / 2.0], [0.0, d.belt_y(to_level), l / 2.0]], [true, true], [1, cells])
}

/// Quarter turn inside one cell: in at -Z, out at +X (`left`) or -X.
pub fn curve(kit: &Kit, level: u32, left: bool) -> Part {
    let d = Dims::new(kit);
    let (y, h) = (d.belt_y(level), d.cell / 2.0);
    let sx = if left { 1.0 } else { -1.0 };
    let n = kit.num("conv.curve_segments").max(2.0) as usize;
    let pts = (0..=n)
        .map(|i| {
            let a = FRAC_PI_2 * i as f32 / n as f32;
            [sx * h - sx * h * a.cos(), y, -h + h * a.sin()]
        })
        .collect();
    // no rail on the tight inner edge (left side of a left turn)
    let rails = if left { [true, false] } else { [false, true] };
    belt_part(kit, pts, rails, [1, 1])
}

/// Straight cell with a swivelling pusher that turns parcels out to +X
/// (`left`) or -X. Runs: straight through, then the branch.
pub fn diverter(kit: &Kit, level: u32, left: bool) -> Part {
    let d = Dims::new(kit);
    let (y, h) = (d.belt_y(level), d.cell / 2.0);
    let sx = if left { 1.0 } else { -1.0 };
    // rails: right, left; the exit side stays open
    let rails = if left { [true, false] } else { [false, true] };
    let mut part = belt_part(kit, vec![[0.0, y, -h], [0.0, y, h]], rails, [1, 1]);
    let branch = BeltRun::new(vec![[0.0, y, 0.0], [sx * h, y, 0.0]]);
    part.mesh.socket(if left { "socket_out_left" } else { "socket_out_right" }, branch.points[1], [sx, 0.0, 0.0]);
    let pivot = [-sx * d.bw / 2.0, y, -h + 0.12];
    let (pl, ph) = (kit.num("conv.pusher_length"), kit.num("conv.pusher_height"));
    let mut pusher = Mesh::new();
    let lift = [0.0, ph / 2.0 + 0.01, 0.0];
    pusher.beam_wh(add(pivot, lift), add(pivot, add(lift, [0.0, 0.0, pl])), 0.04, ph, kit.color("conv.pusher"));
    pusher.cylinder(pivot, 0.05, 0.05, ph + 0.04, 6, kit.color("conv.frame"), true);
    part.mesh.socket("socket_pusher", pivot, UP);
    part.moving.push(Moving { name: "pusher".into(), pivot, mesh: pusher });
    part.runs.push(branch);
    part
}

/// How far a chute from `level` reaches sideways from the belt frame and at
/// which height it ends.
pub fn chute_reach(kit: &Kit, level: u32) -> (f32, f32) {
    let d = Dims::new(kit);
    let y0 = d.belt_y(level) - 0.06;
    let end = kit.num("conv.chute_end_height").min(y0 - 0.15);
    let tan = kit.num("conv.chute_angle_deg").to_radians().tan();
    (((y0 - end) / tan).max(kit.num("conv.chute_min_reach")), end)
}

/// High belt `cells` long on `level` with one destination chute per cell
/// to +X (`left`) or -X. Runs: the belt, then one run per chute.
pub fn sorter(kit: &Kit, cells: u32, level: u32, left: bool) -> Part {
    let d = Dims::new(kit);
    let (l, y) = (cells as f32 * d.cell, d.belt_y(level));
    let sx = if left { 1.0 } else { -1.0 };
    let rails = if left { [true, false] } else { [false, true] };
    let (reach, y1) = chute_reach(kit, level);
    let across = 1 + ((d.fw + reach) / d.cell).ceil() as u32 * 2;
    let mut part = belt_part(kit, vec![[0.0, y, -l / 2.0], [0.0, y, l / 2.0]], rails, [across, cells]);
    let m = &mut part.mesh;
    let (x0, y0) = (sx * (d.bw / 2.0 + d.fw), y - 0.06);
    let x1 = x0 + sx * reach;
    let div = kit.num("conv.chute_divider");
    let wall = kit.num("conv.chute_wall");
    for i in 0..cells {
        let za = -l / 2.0 + i as f32 * d.cell + div / 2.0;
        let zb = za + d.cell - div;
        let zc = (za + zb) / 2.0;
        let t = 0.03;
        m.beam_wh([x0, y0 - t / 2.0, zc], [x1, y1 - t / 2.0, zc], zb - za, t, kit.color("conv.chute"));
        let end = [x1 - sx * 0.15, y1 + 0.05, zc];
        part.runs.push(BeltRun::new(vec![[0.0, y, zc], [x0, y0 + 0.05, zc], end]));
        m.socket(&format!("socket_chute_{i}"), [x1, y1, zc], [sx, 0.0, 0.0]);
    }
    for j in 0..=cells {
        let z = -l / 2.0 + j as f32 * d.cell;
        let lift = [0.0, wall / 2.0, 0.0];
        m.beam_wh(add([x0, y0, z], lift), add([x1, y1, z], lift), div, wall, kit.color("conv.divider"));
        leg(m, kit, &d, [x1, y1 - 0.03, z]);
    }
    m.beam([x1, y1 + 0.05, -l / 2.0], [x1, y1 + 0.05, l / 2.0], 0.06, kit.color("conv.lip"));
    part
}

/// Spiral conveyor (3 x 3 cells), one turn per level, from `from_level`
/// to `to_level` (up or down). In and out at +X, both heading -Z.
pub fn spiral(kit: &Kit, from_level: u32, to_level: u32) -> Part {
    let d = Dims::new(kit);
    let turns = from_level.abs_diff(to_level).max(1);
    let seg = kit.num("conv.spiral_segments").max(4.0) as usize;
    let k_max = seg * turns as usize;
    let r = kit.num("conv.spiral_radius");
    let (ya, yb) = (d.belt_y(from_level), d.belt_y(to_level));
    let pts: Vec<V3> = (0..=k_max)
        .map(|k| {
            let a = -TAU * k as f32 / seg as f32;
            [r * a.cos(), ya + (yb - ya) * k as f32 / k_max as f32, r * a.sin()]
        })
        .collect();
    let run = BeltRun::new(pts);
    let mut m = Mesh::new();
    // outer side is the right-hand side of the flow
    belt_body(&mut m, kit, &d, &run.points, [false, true]);
    let sides = sides_of(&run.points);
    let wall = kit.num("conv.spiral_wall");
    tube(&mut m, &run.points, &sides, d.bw / 2.0 + d.fw + 0.02, wall / 2.0 - d.bt, 0.04, wall + d.bt, kit.color("conv.wall"));
    let col = kit.num("conv.spiral_column");
    let top = ya.max(yb) + 0.4;
    m.cylinder([0.0, 0.0, 0.0], col * 2.0, col * 2.0, d.foot_h, 8, kit.color("conv.foot"), true);
    m.cylinder([0.0, d.foot_h, 0.0], col, col, top - d.foot_h, 8, kit.color("conv.column"), true);
    for k in (0..=k_max).step_by((seg / 4).max(1)) {
        let p = run.points[k];
        let out = norm([p[0], 0.0, p[2]]);
        let y = p[1] - d.bt - 0.05;
        m.beam([out[0] * col, y, out[2] * col], [out[0] * (r + d.frame_dx()), y, out[2] * (r + d.frame_dx())], 0.06, kit.color("conv.column"));
    }
    in_out_sockets(&mut m, &run);
    Part { mesh: m, moving: Vec::new(), runs: vec![run], cells: [3, 3] }
}

/// Telescopic belt at the loading dock: a base on the floor
/// (`conv.telescope_base_cells` long) and nested sections that slide out
/// along +Z into the truck or container. Moving parts `section_0..`, moved
/// by [`telescope_offsets`]. The run goes from the base back to the tip;
/// unloading runs it backwards.
pub fn telescope(kit: &Kit) -> Part {
    let d = Dims::new(kit);
    let cells = kit.num("conv.telescope_base_cells") as u32;
    let b = cells as f32 * d.cell;
    let (len_s, taper, depth) = (kit.num("conv.telescope_section_length"), kit.num("conv.telescope_taper"), kit.num("conv.telescope_depth"));
    let n = kit.num("conv.telescope_sections") as usize;
    let mut m = Mesh::new();
    let housing_top = d.top - d.bt;
    m.cuboid([-d.cell / 2.0, d.foot_h, -b / 2.0], [d.cell / 2.0, housing_top, b / 2.0], kit.color("conv.housing"), false);
    for sx in [-1.0, 1.0] {
        let x = sx * (d.cell / 2.0 + 0.005);
        m.cuboid([x - 0.01, housing_top - 0.12, -b / 2.0 + 0.1], [x + 0.01, housing_top - 0.06, b / 2.0 - 0.1], kit.color("conv.stripe"), true);
        for z in [-b / 2.0 + 0.2, b / 2.0 - 0.2] {
            let f = d.foot / 2.0;
            m.cuboid([sx * (d.cell / 2.0 - f) - f, 0.0, z - f], [sx * (d.cell / 2.0 - f) + f, d.foot_h, z + f], kit.color("conv.foot"), false);
        }
    }
    let base_run = vec![[0.0, d.top, -b / 2.0], [0.0, d.top, b / 2.0]];
    tube(&mut m, &base_run, &sides_of(&base_run), 0.0, -d.bt / 2.0, d.bw, d.bt, kit.color("conv.belt"));
    m.socket("socket_in", base_run[0], [0.0, 0.0, -1.0]);
    let mut moving = Vec::new();
    for i in 0..n {
        let w = d.cell - 0.1 - taper * i as f32;
        let y = d.top - 0.03 * (i + 1) as f32;
        let zf = b / 2.0 - 0.02 * (i + 1) as f32;
        let mut s = Mesh::new();
        s.cuboid([-w / 2.0, y - d.bt - depth, zf - len_s], [w / 2.0, y - d.bt, zf], kit.color("conv.housing"), true);
        s.cuboid([-w / 2.0 - 0.01, y - d.bt - 0.1, zf - len_s + 0.1], [w / 2.0 + 0.01, y - d.bt - 0.05, zf - 0.1], kit.color("conv.stripe"), true);
        let run = vec![[0.0, y, zf - len_s], [0.0, y, zf]];
        tube(&mut s, &run, &sides_of(&run), 0.0, -d.bt / 2.0, d.bw - taper * i as f32, d.bt, kit.color("conv.belt"));
        if i + 1 == n {
            let r = kit.num("conv.roller");
            s.beam([-w / 2.0, y - d.bt - r, zf - r], [w / 2.0, y - d.bt - r, zf - r], 2.0 * r, kit.color("conv.roller"));
            let c = [w / 2.0 - 0.12, y, zf - 0.25];
            s.bevel_box(sub(c, [0.1, 0.0, 0.1]), add(c, [0.1, 0.22, 0.1]), kit.num("bevel.wall"), kit.color("conv.control"), true);
            s.cylinder(add(c, [0.0, 0.22, 0.0]), 0.04, 0.04, 0.03, 6, kit.color("conv.button"), true);
            s.socket("socket_tip", [0.0, y, zf], [0.0, 0.0, 1.0]);
        }
        moving.push(Moving { name: format!("section_{i}"), pivot: [0.0, 0.0, 0.0], mesh: s });
    }
    Part { mesh: m, moving, runs: vec![telescope_run(kit, 0.0)], cells: [1, cells] }
}

/// Slide of each telescope section along +Z for `extension` 0 (in) to 1
/// (fully out, `sections * (section_length - overlap)` beyond the base).
pub fn telescope_offsets(kit: &Kit, extension: f32) -> Vec<f32> {
    let step = kit.num("conv.telescope_section_length") - kit.num("conv.telescope_overlap");
    let e = extension.clamp(0.0, 1.0);
    (0..kit.num("conv.telescope_sections") as usize).map(|i| e * (i + 1) as f32 * step).collect()
}

/// Belt run of the telescope at `extension`: base back to the tip.
pub fn telescope_run(kit: &Kit, extension: f32) -> BeltRun {
    let d = Dims::new(kit);
    let b = kit.num("conv.telescope_base_cells") * d.cell;
    let n = kit.num("conv.telescope_sections") as usize;
    let tip = b / 2.0 - 0.02 * n as f32 + telescope_offsets(kit, extension).last().copied().unwrap_or(0.0);
    BeltRun::new(vec![[0.0, d.top, -b / 2.0], [0.0, d.top - 0.03 * n as f32, tip]])
}

/// The telescope with its sections slid out by `extension` (0..1).
pub fn telescope_at(kit: &Kit, extension: f32) -> Mesh {
    let part = telescope(kit);
    let mut m = part.mesh.clone();
    for (mv, dz) in part.moving.iter().zip(telescope_offsets(kit, extension)) {
        m.extend_placed(&mv.mesh, &Place::at([0.0, 0.0, dz]));
    }
    m
}

fn handrails(m: &mut Mesh, kit: &Kit, x: f32, a: V3, b: V3, post_every: f32) {
    let hh = kit.num("conv.handrail_height");
    let c = kit.color("conv.handrail");
    let (pa, pb) = ([x, a[1], a[2]], [x, b[1], b[2]]);
    m.beam(add(pa, [0.0, hh, 0.0]), add(pb, [0.0, hh, 0.0]), 0.05, c);
    m.beam(add(pa, [0.0, hh / 2.0, 0.0]), add(pb, [0.0, hh / 2.0, 0.0]), 0.035, c);
    let n = (len(sub(pb, pa)) / post_every).ceil().max(1.0) as usize;
    for i in 0..=n {
        let p = lerp(pa, pb, i as f32 / n as f32);
        m.beam(p, add(p, [0.0, hh, 0.0]), 0.05, c);
    }
}

/// Grating walkway `cells` long on `level` (deck at the level floor) with
/// handrails both sides and posts to the hall floor.
pub fn walkway(kit: &Kit, cells: u32, level: u32) -> Part {
    let d = Dims::new(kit);
    let (l, y) = (cells as f32 * d.cell, level as f32 * d.level_h);
    let dt = kit.num("conv.deck_thickness");
    let h = d.cell / 2.0;
    let mut m = Mesh::new();
    let y_deck = y.max(dt);
    m.cuboid([-h, y_deck - dt, -l / 2.0], [h, y_deck, l / 2.0], kit.color("conv.deck"), level > 0);
    for sx in [-1.0, 1.0] {
        let x = sx * (h - 0.03);
        m.cuboid([x - 0.02, y_deck, -l / 2.0], [x + 0.02, y_deck + 0.1, l / 2.0], kit.color("conv.toe"), true);
        handrails(&mut m, kit, x, [0.0, y_deck, -l / 2.0], [0.0, y_deck, l / 2.0], kit.num("conv.post_spacing"));
        if level > 0 {
            for s in stations(kit, l) {
                leg(&mut m, kit, &d, [x, y_deck - dt, -l / 2.0 + s]);
            }
        }
    }
    m.socket("socket_deck", [0.0, y_deck, 0.0], UP);
    Part { mesh: m, moving: Vec::new(), runs: Vec::new(), cells: [1, cells] }
}

/// Straight stair from the hall floor up `levels` levels, rising along +Z.
pub fn stairs(kit: &Kit, levels: u32) -> Part {
    let d = Dims::new(kit);
    let rise = levels.max(1) as f32 * d.level_h;
    let steps = (rise / kit.num("conv.step_rise")).ceil() as usize;
    let run = steps as f32 * kit.num("conv.step_tread");
    let h = d.cell / 2.0;
    let mut m = Mesh::new();
    for j in 0..steps {
        let (z0, top) = (-run / 2.0 + j as f32 * run / steps as f32, (j + 1) as f32 * rise / steps as f32);
        m.cuboid([-h + 0.06, top - 0.05, z0], [h - 0.06, top, z0 + run / steps as f32], kit.color("conv.tread"), true);
    }
    for sx in [-1.0, 1.0] {
        let x = sx * (h - 0.03);
        m.beam_wh([x, 0.1, -run / 2.0], [x, rise, run / 2.0], 0.06, 0.25, kit.color("conv.handrail"));
        handrails(&mut m, kit, x, [0.0, 0.0, -run / 2.0], [0.0, rise, run / 2.0], run);
    }
    m.socket("socket_bottom", [0.0, 0.0, -run / 2.0], [0.0, 0.0, -1.0]);
    m.socket("socket_top", [0.0, rise, run / 2.0], [0.0, 0.0, 1.0]);
    Part { mesh: m, moving: Vec::new(), runs: Vec::new(), cells: [1, (run / d.cell).ceil() as u32] }
}

/// One belt cleat, centred on the origin, across the belt (X): drawn at
/// every [`BeltRun::cleats`] position, turned to the flow direction.
pub fn cleat(kit: &Kit) -> Mesh {
    let (w, c) = (kit.num("conv.belt_width") / 2.0 - 0.02, kit.num("conv.cleat_width") / 2.0);
    let mut m = Mesh::new();
    m.cuboid([-w, 0.0, -c], [w, 0.006, c], kit.color("conv.cleat"), false);
    m
}

/// Control cabinet with emergency stop, front +Z, on one cell.
pub fn cabinet(kit: &Kit) -> Part {
    let (w, h, dp) = (kit.num("conv.cabinet_width") / 2.0, kit.num("conv.cabinet_height"), kit.num("conv.cabinet_depth") / 2.0);
    let bevel = kit.num("bevel.wall");
    let mut m = Mesh::new();
    m.bevel_box([-w - 0.03, 0.0, -dp - 0.03], [w + 0.03, 0.1, dp + 0.03], bevel, kit.color("conv.stripe"), false);
    m.bevel_box([-w, 0.1, -dp], [w, h, dp], bevel, kit.color("conv.cabinet"), false);
    let front = dp + 0.015;
    m.cuboid([-w + 0.06, 0.18, dp - 0.01], [w - 0.06, h - 0.08, front], kit.color("conv.cabinet_door"), true);
    m.cuboid([-0.14, h - 0.42, front], [0.14, h - 0.2, front + 0.01], kit.color("conv.screen"), true);
    for i in 0..4 {
        let x = -0.12 + 0.08 * i as f32;
        m.cylinder([x, h - 0.55, front], 0.025, 0.025, 0.02, 6, kit.color("conv.control"), true);
    }
    // emergency stop: coral mushroom on a mustard collar, facing +Z
    let stop = [0.0, h - 0.8, front];
    m.cuboid([-0.08, stop[1] - 0.08, front], [0.08, stop[1] + 0.08, front + 0.02], kit.color("conv.control"), true);
    m.bevel_box([-0.05, stop[1] - 0.05, front + 0.02], [0.05, stop[1] + 0.05, front + 0.07], 0.015, kit.color("conv.stop"), true);
    m.socket("socket_stop", add(stop, [0.0, 0.0, 0.07]), [0.0, 0.0, 1.0]);
    Part { mesh: m, moving: Vec::new(), runs: Vec::new(), cells: [1, 1] }
}

/// Roll cage (wire trolley) that collects parcels at the end of a chute:
/// open front (+Z) with one bar, wire mesh on the other three sides.
pub fn roll_cage(kit: &Kit) -> Part {
    let (w, dp, h) = (kit.num("conv.cage_width") / 2.0, kit.num("conv.cage_depth") / 2.0, kit.num("conv.cage_height"));
    let (across, up) = (kit.num("conv.cage_bars_across") as usize, kit.num("conv.cage_bars_up") as usize);
    let (frame, wire) = (kit.color("conv.cage_frame"), kit.color("conv.cage_mesh"));
    let base = 0.16;
    let mut m = Mesh::new();
    for (x, z) in [(-w, -dp), (w, -dp), (-w, dp), (w, dp)] {
        let c = [x * 0.8, 0.0, z * 0.8];
        m.cylinder(c, 0.05, 0.05, 0.08, 6, kit.color("conv.caster"), true);
        m.beam([x, base, z], [x, h, z], 0.035, frame);
    }
    m.bevel_box([-w, 0.08, -dp], [w, base, dp], 0.02, kit.color("conv.cage_base"), true);
    for y in [h, base + 0.02] {
        m.beam([-w, y, -dp], [w, y, -dp], 0.03, frame);
        m.beam([-w, y, -dp], [-w, y, dp], 0.03, frame);
        m.beam([w, y, -dp], [w, y, dp], 0.03, frame);
    }
    m.beam([-w, h * 0.6, dp], [w, h * 0.6, dp], 0.035, kit.color("conv.cage_base"));
    // wire mesh: back (z = -dp) and both sides
    let sides: [(V3, V3); 3] = [([-w, 0.0, -dp], [w, 0.0, -dp]), ([-w, 0.0, -dp], [-w, 0.0, dp]), ([w, 0.0, -dp], [w, 0.0, dp])];
    for (a, b) in sides {
        for i in 1..=across {
            let p = lerp(a, b, i as f32 / (across + 1) as f32);
            m.beam([p[0], base, p[2]], [p[0], h, p[2]], 0.015, wire);
        }
        for j in 1..=up {
            let y = base + (h - base) * j as f32 / (up + 1) as f32;
            m.beam([a[0], y, a[2]], [b[0], y, b[2]], 0.015, wire);
        }
    }
    m.socket("socket_load", [0.0, base, 0.0], UP);
    Part { mesh: m, moving: Vec::new(), runs: Vec::new(), cells: [1, 1] }
}
