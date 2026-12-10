//! Town details: road markings beyond the lane lines, paving joints, traffic
//! lights, gardens and parks, gap fillers for curved house rows and rooftop
//! details (flat-roof units and parapets, chimneys for pitched roofs).
//!
//! Ground pieces lie at y = 0 (markings at the height the caller gives) with
//! the front at +Z; a driver moving towards +Z has +X on the left and -X on
//! the right (right-hand traffic). Sizes are data (`town.*`, `garden.*`,
//! `roof.*`, `signal.*` in `procgen.ron`).

use crate::kit::Kit;
use crate::mesh::{add, path_length, point_at, rot_y, Mesh, Place, V3};
use crate::rng::Rng;

/// Flat rectangle facing up at height `y`.
fn flat_rect(m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, color: u8) {
    let (x0, x1, z0, z1) = (x0.min(x1), x0.max(x1), z0.min(z1), z0.max(z1));
    m.quad([x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0], color);
}

/// Flat polygon (convex, any winding) facing up at height `y`.
fn flat_poly(m: &mut Mesh, pts: &[[f32; 2]], y: f32, color: u8) {
    let below = [pts[0][0], y - 1.0, pts[0][1]];
    for i in 1..pts.len().saturating_sub(1) {
        let p = |k: usize| [pts[k][0], y, pts[k][1]];
        m.convex_tri(p(0), p(i), p(i + 1), below, color);
    }
}

// ---------------------------------------------------------------- markings

/// Stop line across a lane `width` wide, centred on the origin, the line's
/// front edge on z = 0 (traffic comes from -Z).
pub fn stop_line(kit: &Kit, width: f32, y: f32) -> Mesh {
    let mut m = Mesh::new();
    let d = kit.num("town.stop_line_depth");
    flat_rect(&mut m, -width / 2.0, -d, width / 2.0, 0.0, y, kit.color("road.marking"));
    m
}

/// Zebra crossing over a carriageway `width` wide, centred on the origin:
/// stripes along Z (the walking direction is X), `town.crosswalk_depth` deep.
pub fn crosswalk(kit: &Kit, width: f32, y: f32) -> Mesh {
    let mut m = Mesh::new();
    let d = kit.num("town.crosswalk_depth") / 2.0;
    let (stripe, gap) = (kit.num("town.crosswalk_stripe"), kit.num("town.crosswalk_gap"));
    let n = ((width + gap) / (stripe + gap)).floor().max(1.0) as usize;
    let used = n as f32 * stripe + (n - 1) as f32 * gap;
    for i in 0..n {
        let x0 = -used / 2.0 + i as f32 * (stripe + gap);
        flat_rect(&mut m, x0, -d, x0 + stripe, d, y, kit.color("road.marking"));
    }
    m
}

/// Direction arrows painted on a lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Arrow {
    Straight,
    Left,
    Right,
    StraightLeft,
    StraightRight,
}

impl Arrow {
    pub const ALL: [Arrow; 5] = [Arrow::Straight, Arrow::Left, Arrow::Right, Arrow::StraightLeft, Arrow::StraightRight];

    pub fn key(self) -> &'static str {
        match self {
            Arrow::Straight => "straight",
            Arrow::Left => "left",
            Arrow::Right => "right",
            Arrow::StraightLeft => "straight_left",
            Arrow::StraightRight => "straight_right",
        }
    }
}

/// Lane arrow for traffic moving towards +Z, tail at z = 0, centred on x = 0.
pub fn turn_arrow(kit: &Kit, arrow: Arrow, y: f32) -> Mesh {
    let mut m = Mesh::new();
    let c = kit.color("road.marking");
    let len = kit.num("town.arrow_length");
    let s = kit.num("town.arrow_shaft") / 2.0;
    let head = len * 0.3;
    let hw = kit.num("town.arrow_head") / 2.0;
    let below = [0.0, y - 1.0, 0.0];
    let straight = matches!(arrow, Arrow::Straight | Arrow::StraightLeft | Arrow::StraightRight);
    let turn = match arrow {
        Arrow::Left | Arrow::StraightLeft => Some(1.0f32),
        Arrow::Right | Arrow::StraightRight => Some(-1.0),
        Arrow::Straight => None,
    };
    if straight {
        flat_rect(&mut m, -s, 0.0, s, len - head, y, c);
        m.convex_tri([-hw, y, len - head], [hw, y, len - head], [0.0, y, len], below, c);
    } else {
        flat_rect(&mut m, -s, 0.0, s, len * 0.55, y, c);
    }
    if let Some(side) = turn {
        // shaft out of the stem towards the side, head pointing sideways
        let z = len * 0.55 - s;
        let reach = len * 0.22;
        flat_rect(&mut m, 0.0, z - s, side * reach, z + s, y, c);
        let tip = side * (reach + head * 0.8);
        m.convex_tri([side * reach, y, z - hw], [side * reach, y, z + hw], [tip, y, z], below, c);
    }
    m
}

/// How parking bays sit next to the carriageway.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Bays {
    /// Along the curb (cars parked parallel to the road).
    Parallel,
    /// At right angles to the curb.
    Perpendicular,
}

impl Bays {
    /// Bay size: (across the road, along the road).
    pub fn size(self, kit: &Kit) -> (f32, f32) {
        match self {
            Bays::Parallel => (kit.num("town.bay_parallel_w"), kit.num("town.bay_parallel_l")),
            Bays::Perpendicular => (kit.num("town.bay_w") * 2.0, kit.num("town.bay_w")),
        }
    }
}

/// `count` parking bays beside a curb: the curb runs along +Z on x = 0 from
/// z = 0, the bays reach into +X (towards the road centre); the caller turns
/// the piece for the other side. Cross lines separate the bays, a long line
/// closes them towards the traffic.
pub fn parking_bays(kit: &Kit, kind: Bays, count: usize, y: f32) -> Mesh {
    let mut m = Mesh::new();
    let c = kit.color("road.marking");
    let w = kit.num("road.marking_width");
    let (across, along) = match kind {
        Bays::Parallel => Bays::Parallel.size(kit),
        Bays::Perpendicular => (kit.num("town.bay_depth"), kit.num("town.bay_w")),
    };
    let total = along * count as f32;
    flat_rect(&mut m, across - w, 0.0, across, total, y, c);
    for i in 0..=count {
        let z = along * i as f32;
        flat_rect(&mut m, 0.0, z - w / 2.0, across, z + w / 2.0, y, c);
    }
    m
}

/// Parking lot `w` by `d` metres (bottom centre at the origin): asphalt
/// pad with double rows of perpendicular bays along X, aisles between them,
/// a lamp socket per row end. `decay` fades the paint.
pub fn parking_lot(kit: &Kit, seed: u64, w: f32, d: f32, decay: u8, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "parking_lot", &[key]);
    let h = kit.num("road.surface_height");
    let y = h + kit.num("road.paint_lift");
    m.cuboid([-w / 2.0, 0.0, -d / 2.0], [w / 2.0, h, d / 2.0], kit.color("road.asphalt"), false);
    let c = kit.color("road.marking");
    let lw = kit.num("road.marking_width");
    let (bw, bd, aisle) = (kit.num("town.bay_w"), kit.num("town.bay_depth"), kit.num("town.lot_aisle"));
    let fade = kit.num("road.wear_fade") * f32::from(decay.min(2));
    let margin = kit.num("town.lot_margin");
    let cols = ((w - 2.0 * margin) / bw).floor().max(0.0) as usize;
    let x0 = -(cols as f32) * bw / 2.0;
    // rows from the back: bays, aisle, bays (back to back), aisle, ...
    let mut z = -d / 2.0 + margin;
    let mut facing_up = true;
    while z + bd <= d / 2.0 - margin + 1e-3 {
        for i in 0..=cols {
            if rng.chance(fade) {
                continue;
            }
            let x = x0 + bw * i as f32;
            flat_rect(&mut m, x - lw / 2.0, z, x + lw / 2.0, z + bd, y, c);
        }
        // closing line on the aisle side
        let edge = if facing_up { z + bd - lw } else { z };
        flat_rect(&mut m, x0, edge, -x0, edge + lw, y, c);
        z += bd + if facing_up { aisle } else { 0.0 };
        facing_up = !facing_up;
    }
    m.socket("socket_entry", [0.0, h, d / 2.0], [0.0, 0.0, 1.0]);
    m
}

/// Joint lines on a paved area `w` by `d` (centred on the origin) at height
/// `y`: slabs of `town.slab` metres, joints darker than the paving.
pub fn paving_joints(kit: &Kit, w: f32, d: f32, y: f32) -> Mesh {
    let mut m = Mesh::new();
    let slab = kit.num("town.slab");
    let j = kit.num("town.joint") / 2.0;
    let c = kit.color("town.joint");
    let nx = (w / slab).round().max(1.0) as usize;
    let nz = (d / slab).round().max(1.0) as usize;
    for i in 1..nx {
        let x = -w / 2.0 + w * i as f32 / nx as f32;
        flat_rect(&mut m, x - j, -d / 2.0, x + j, d / 2.0, y, c);
    }
    for i in 1..nz {
        let z = -d / 2.0 + d * i as f32 / nz as f32;
        flat_rect(&mut m, -w / 2.0, z - j, w / 2.0, z + j, y, c);
    }
    m
}

// ---------------------------------------------------------------- signals

/// Traffic light on a post, signal head facing +Z (towards the traffic it
/// controls), sockets `socket_light_red`, `_amber`, `_green` for the lit lamp.
pub fn traffic_light(kit: &Kit) -> Mesh {
    signal_post(kit, true)
}

/// The same light with dark lenses (`signal.off`), for a view that lights
/// the lamp of the current phase at the sockets itself.
pub fn traffic_light_dark(kit: &Kit) -> Mesh {
    signal_post(kit, false)
}

fn signal_post(kit: &Kit, coloured: bool) -> Mesh {
    let mut m = Mesh::new();
    let post = kit.color("signal.post");
    let h = kit.num("signal.height");
    let r = kit.num("signal.post_radius");
    m.cylinder([0.0; 3], r * 1.8, r * 1.5, 0.25, 6, post, true);
    m.cylinder([0.0, 0.25, 0.0], r, r, h - 0.25, 6, post, true);
    let (hw, hh, hd) = (0.18, 0.75, 0.16);
    let top = h + 0.1;
    m.bevel_box([-hw, top - hh, -hd], [hw, top, hd], 0.03, kit.color("signal.head"), true);
    let lamp_r = 0.1;
    for (i, (role, name)) in [("signal.red", "socket_light_red"), ("signal.amber", "socket_light_amber"), ("signal.green", "socket_light_green")].iter().enumerate() {
        let y = top - hh / 6.0 - hh / 3.0 * i as f32;
        // hexagonal lens on the front face
        let z = hd + 0.01;
        let ring: Vec<V3> = (0..6).map(|k| {
            let a = std::f32::consts::TAU * k as f32 / 6.0;
            [lamp_r * a.cos(), y + lamp_r * a.sin(), z]
        }).collect();
        for k in 1..5 {
            m.convex_tri(ring[0], ring[k], ring[k + 1], [0.0, y, z - 1.0], kit.color(if coloured { role } else { "signal.off" }));
        }
        m.socket(name, [0.0, y, hd + 0.02], [0.0, 0.0, 1.0]);
    }
    m
}

/// Traffic lights for a junction piece of `half` width and carriageway half
/// width `cw` (as `roads::junction` builds it): one per arm on the right-hand
/// corner, facing the traffic that comes in on that arm. Arms as in roads:
/// +Z, -X, -Z, +X.
pub fn junction_lights(kit: &Kit, cw: f32, arms: [bool; 4]) -> Mesh {
    let mut m = Mesh::new();
    let light = traffic_light(kit);
    let off = cw + kit.num("signal.setback");
    for (i, yaw) in [0.0f32, -std::f32::consts::FRAC_PI_2, std::f32::consts::PI, std::f32::consts::FRAC_PI_2].iter().enumerate() {
        if !arms[i] {
            continue;
        }
        // traffic on the +Z arm drives towards -Z; its right is +X
        let at = rot_y([off, kit.num("road.curb_height"), off], *yaw);
        m.extend_placed(&light, &Place::at(at).yaw(*yaw));
    }
    m
}

// ---------------------------------------------------------------- street furniture

/// Advertising column (round poster pillar) standing on the origin. The
/// poster band takes `poster` (a palette colour); socket `socket_poster`
/// marks the band for a firm's advert later.
pub fn ad_column(kit: &Kit, poster: u8) -> Mesh {
    let mut m = Mesh::new();
    let r = kit.num("street.column_radius");
    let h = kit.num("street.column_height");
    let frame = kit.color("street.frame");
    m.cylinder([0.0; 3], r * 1.08, r * 1.08, 0.3, 12, frame, true);
    m.cylinder([0.0, 0.3, 0.0], r, r, h - 0.7, 12, poster, false);
    // cornice and the small dome on top
    m.cylinder([0.0, h - 0.4, 0.0], r * 1.12, r * 1.12, 0.15, 12, frame, true);
    m.cylinder([0.0, h - 0.25, 0.0], r * 0.95, r * 0.2, 0.35, 12, kit.color("street.dome"), true);
    m.socket("socket_poster", [0.0, 0.3 + (h - 0.7) / 2.0, r], [0.0, 0.0, 1.0]);
    m
}

/// Poster board on two legs, the poster facing +Z, centred on x = 0.
pub fn billboard(kit: &Kit, poster: u8) -> Mesh {
    let mut m = Mesh::new();
    let (w, h, lift) = (kit.num("street.billboard_w"), kit.num("street.billboard_h"), kit.num("street.billboard_lift"));
    let frame = kit.color("street.frame");
    for x in [-w * 0.3, w * 0.3] {
        m.cuboid([x - 0.06, 0.0, -0.1], [x + 0.06, lift + 0.1, 0.02], frame, false);
    }
    m.bevel_box([-w / 2.0 - 0.08, lift, -0.12], [w / 2.0 + 0.08, lift + h + 0.16, 0.0], 0.02, frame, true);
    m.quad([-w / 2.0, lift + 0.08, 0.01], [w / 2.0, lift + 0.08, 0.01], [w / 2.0, lift + h + 0.08, 0.01], [-w / 2.0, lift + h + 0.08, 0.01], poster);
    m.socket("socket_poster", [0.0, lift + 0.08 + h / 2.0, 0.02], [0.0, 0.0, 1.0]);
    m
}

/// Street utility cabinet (power, telecom), front +Z, standing on y = 0:
/// a box on a plinth with two doors and a sloped cap, grey or green.
pub fn utility_box(kit: &Kit, green: bool) -> Mesh {
    let mut m = Mesh::new();
    let (w, h, d) = (kit.num("street.cabinet_width") / 2.0, kit.num("street.cabinet_height"), kit.num("street.cabinet_depth") / 2.0);
    let body = kit.color(if green { "street.cabinet_green" } else { "street.cabinet_grey" });
    let dark = kit.color("street.frame");
    m.bevel_box([-w + 0.03, 0.0, -d + 0.03], [w - 0.03, 0.08, d - 0.03], 0.01, dark, false);
    m.bevel_box([-w, 0.08, -d], [w, h, d], 0.025, body, false);
    m.bevel_box([-w - 0.02, h, -d - 0.03], [w + 0.02, h + 0.04, d + 0.03], 0.012, body, false);
    // door seam and handles on the front
    m.cuboid([-0.01, 0.14, d], [0.01, h - 0.06, d + 0.006], dark, false);
    for x in [-0.07f32, 0.05] {
        m.cuboid([x, h * 0.55, d], [x + 0.02, h * 0.55 + 0.1, d + 0.02], dark, false);
    }
    m
}

/// Bike rack: a row of `slots` bent steel hoops along X, centred.
pub fn bike_rack(kit: &Kit, slots: usize) -> Mesh {
    let mut m = Mesh::new();
    let steel = kit.color("street.steel");
    let (gap, h, t) = (kit.num("street.rack_gap"), kit.num("street.rack_height"), 0.05);
    let n = slots.max(1);
    for i in 0..n {
        let x = (i as f32 - (n - 1) as f32 / 2.0) * gap;
        let (a, b) = ([x, 0.0, -0.35], [x, 0.0, 0.35]);
        let (ta, tb) = ([x, h, -0.35], [x, h, 0.35]);
        m.beam(a, ta, t, steel);
        m.beam(ta, tb, t, steel);
        m.beam(tb, b, t, steel);
    }
    m
}

// ---------------------------------------------------------------- gardens

/// Lawn `w` by `d` with mowing stripes and an edging strip around it.
pub fn lawn(kit: &Kit, w: f32, d: f32) -> Mesh {
    let mut m = Mesh::new();
    let h = kit.num("garden.lawn_height");
    let e = kit.num("garden.edge_width");
    let stripe = kit.num("garden.stripe");
    let colors = [kit.color("garden.lawn"), kit.color("garden.lawn_stripe")];
    let n = ((d - 2.0 * e) / stripe).round().max(1.0) as usize;
    for i in 0..n {
        let z0 = -d / 2.0 + e + (d - 2.0 * e) * i as f32 / n as f32;
        let z1 = -d / 2.0 + e + (d - 2.0 * e) * (i + 1) as f32 / n as f32;
        flat_rect(&mut m, -w / 2.0 + e, z0, w / 2.0 - e, z1, h, colors[i % 2]);
    }
    let edge = kit.color("garden.edge");
    let eh = h + kit.num("garden.edge_rise");
    m.bevel_box([-w / 2.0, 0.0, -d / 2.0], [w / 2.0, eh, -d / 2.0 + e], 0.015, edge, false);
    m.bevel_box([-w / 2.0, 0.0, d / 2.0 - e], [w / 2.0, eh, d / 2.0], 0.015, edge, false);
    m.bevel_box([-w / 2.0, 0.0, -d / 2.0 + e], [-w / 2.0 + e, eh, d / 2.0 - e], 0.015, edge, false);
    m.bevel_box([w / 2.0 - e, 0.0, -d / 2.0 + e], [w / 2.0, eh, d / 2.0 - e], 0.015, edge, false);
    m
}

/// Vegetable bed `w` by `d` (centred, long side along X): a low timber
/// frame on dark soil with rows of plants along X.
pub fn veg_bed(kit: &Kit, seed: u64, w: f32, d: f32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "veg_bed", &[key]);
    let (rim, h, t) = (kit.num("garden.bed_rim"), kit.num("garden.bed_height"), kit.num("garden.board"));
    let (hw, hd) = (w / 2.0, d / 2.0);
    m.cuboid([-hw + t, 0.0, -hd + t], [hw - t, h - 0.02, hd - t], kit.color("garden.soil"), false);
    let wood = kit.color("garden.deck");
    m.cuboid([-hw, 0.0, -hd], [hw, h, -hd + t], wood, false);
    m.cuboid([-hw, 0.0, hd - t], [hw, h, hd], wood, false);
    m.cuboid([-hw, 0.0, -hd + t], [-hw + t, h, hd - t], wood, false);
    m.cuboid([hw - t, 0.0, -hd + t], [hw, h, hd - t], wood, false);
    let plants = kit.colors("garden.crops");
    let rows = ((d - 2.0 * rim) / kit.num("garden.bed_row")).floor().max(1.0) as usize;
    for r in 0..rows {
        let z = -hd + rim + (r as f32 + 0.5) * (d - 2.0 * rim) / rows as f32;
        let c = plants[rng.below(plants.len().max(1)) % plants.len().max(1)];
        let n = ((w - 2.0 * rim) / kit.num("garden.bed_plant")).floor().max(1.0) as usize;
        for k in 0..n {
            let x = -hw + rim + (k as f32 + 0.5) * (w - 2.0 * rim) / n as f32;
            let s = kit.num("garden.bed_plant") * rng.range(0.3, 0.45);
            let top = h + s * rng.range(0.8, 1.4);
            m.cuboid([x - s, h - 0.02, z - s], [x + s, top, z + s], c, false);
        }
    }
    m
}

/// Washing line `len` long along X between two posts, with a few pieces of
/// laundry in colours from `garden.laundry`.
pub fn washing_line(kit: &Kit, seed: u64, len: f32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "washing_line", &[key]);
    let h = kit.num("garden.line_height");
    let post = kit.color("garden.line_post");
    let half = len / 2.0;
    for x in [-half, half] {
        m.beam([x, 0.0, 0.0], [x, h + 0.1, 0.0], 0.06, post);
        m.beam([x, h, -0.3], [x, h, 0.3], 0.04, post);
    }
    m.beam([-half, h, 0.0], [half, h, 0.0], 0.015, kit.color("garden.line"));
    let colors = kit.colors("garden.laundry");
    let mut x = -half + 0.3;
    while x < half - 0.6 {
        let wide = rng.range(0.35, 0.9);
        let drop = rng.range(0.4, 0.8);
        if x + wide > half - 0.2 {
            break;
        }
        let c = colors[rng.below(colors.len().max(1)) % colors.len().max(1)];
        m.cuboid([x, h - drop, -0.01], [x + wide, h - 0.02, 0.01], c, false);
        x += wide + rng.range(0.15, 0.45);
    }
    m
}


/// Garden path of stepping slabs along `points` (x, z).
pub fn garden_path(kit: &Kit, seed: u64, points: &[[f32; 2]], key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "garden_path", &[key]);
    let total = path_length(points);
    let step = kit.num("garden.step");
    let w = kit.num("garden.path_width");
    let slab = kit.color("garden.slab");
    let n = (total / step).floor().max(1.0) as usize;
    for i in 0..n {
        let (p, dir) = point_at(points, (i as f32 + 0.5) * step);
        let yaw = dir[0].atan2(dir[2]) + rng.range(-0.12, 0.12);
        let sw = w * rng.range(0.85, 1.0);
        let sl = step * rng.range(0.6, 0.75);
        let mut s = Mesh::new();
        s.bevel_box([-sw / 2.0, 0.0, -sl / 2.0], [sw / 2.0, 0.05, sl / 2.0], 0.015, slab, false);
        m.extend_placed(&s, &Place::at(p).yaw(yaw));
    }
    m
}

/// Wooden terrace `w` by `d` on a low frame, boards along X.
pub fn terrace(kit: &Kit, w: f32, d: f32) -> Mesh {
    let mut m = Mesh::new();
    let h = kit.num("garden.terrace_height");
    let board = kit.num("garden.board");
    let gap = 0.012;
    let wood = kit.color("garden.deck");
    let frame = kit.darker(wood, 1);
    m.cuboid([-w / 2.0, 0.0, -d / 2.0], [w / 2.0, h - 0.03, d / 2.0], frame, false);
    let n = (d / board).floor().max(1.0) as usize;
    let pitch = d / n as f32;
    for i in 0..n {
        let z0 = -d / 2.0 + pitch * i as f32;
        m.cuboid([-w / 2.0, h - 0.03, z0], [w / 2.0, h, z0 + pitch - gap], wood, false);
    }
    m.socket("socket_furniture", [0.0, h, 0.0], [0.0, 1.0, 0.0]);
    m
}

/// Irregular pond of mean radius `r`: water a little below the lawn, a ring
/// of rim stones and a few reed tufts.
pub fn pond(kit: &Kit, seed: u64, r: f32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "pond", &[key]);
    let n = 12;
    let outline: Vec<[f32; 2]> = (0..n)
        .map(|i| {
            let a = std::f32::consts::TAU * i as f32 / n as f32;
            let rr = r * rng.range(0.8, 1.1);
            [rr * a.cos(), rr * 0.8 * a.sin()]
        })
        .collect();
    let water = kit.color("garden.pond");
    let y = kit.num("garden.water_level");
    // fan from the centre keeps every triangle facing up even for a
    // slightly concave outline
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        m.convex_tri([0.0, y, 0.0], [a[0], y, a[1]], [b[0], y, b[1]], [0.0, y - 1.0, 0.0], water);
    }
    let stones = kit.colors("garden.rim_stones");
    for i in 0..n * 2 {
        let t = i as f32 / 2.0;
        let (a, b) = (outline[t.floor() as usize % n], outline[(t.floor() as usize + 1) % n]);
        let f = t.fract();
        let p = [a[0] + (b[0] - a[0]) * f, 0.0, a[1] + (b[1] - a[1]) * f];
        let s = r * rng.range(0.1, 0.16);
        let color = *rng.pick(stones);
        m.blob(add(p, [0.0, s * 0.35, 0.0]), [s, s * 0.6, s * 0.9], &mut rng, 0.15, color);
    }
    let reed = kit.color("garden.reed");
    for _ in 0..3 {
        let p = outline[rng.below(n)];
        crate::nature::tuft(&mut m, [p[0] * 0.9, y, p[1] * 0.9], kit.num("garden.reed_height"), &mut rng, reed);
    }
    m
}

/// Pool `w` by `d` (inner water area), raised: a rim with coping around the
/// water, a tiled band above the water line and a ladder.
pub fn pool(kit: &Kit, w: f32, d: f32) -> Mesh {
    let mut m = Mesh::new();
    let c = kit.num("garden.coping");
    // a raised pool: the rim stands on the ground, the water below its top
    let ch = kit.num("garden.pool_rim");
    let coping = kit.color("garden.coping");
    let (hw, hd) = (w / 2.0, d / 2.0);
    for (a, b) in [
        ([-hw - c, 0.0, -hd - c], [hw + c, ch, -hd]),
        ([-hw - c, 0.0, hd], [hw + c, ch, hd + c]),
        ([-hw - c, 0.0, -hd], [-hw, ch, hd]),
        ([hw, 0.0, -hd], [hw + c, ch, hd]),
    ] {
        m.bevel_box(a, b, 0.02, coping, false);
    }
    let y = ch - kit.num("garden.pool_freeboard");
    // tiled inner wall band just below the coping, water inside
    flat_rect(&mut m, -hw, -hd, hw, hd, y, kit.color("garden.pool"));
    // tiled band of the inner wall above the water, facing into the pool
    let tile = kit.color("garden.pool_edge");
    for (a, b) in [([-hw, hd], [hw, hd]), ([hw, -hd], [-hw, -hd]), ([hw, hd], [hw, -hd]), ([-hw, -hd], [-hw, hd])] {
        let mid = [(a[0] + b[0]) / 2.0, 0.0, (a[1] + b[1]) / 2.0];
        let outside = [mid[0] * 2.0, (y + ch) / 2.0, mid[2] * 2.0];
        m.convex_quad([[a[0], y, a[1]], [b[0], y, b[1]], [b[0], ch, b[1]], [a[0], ch, a[1]]], outside, tile);
    }
    let metal = kit.color("garden.ladder");
    for x in [hw * 0.5 - 0.25, hw * 0.5 + 0.25] {
        m.beam([x, y - 0.3, hd - 0.15], [x, ch + 0.5, hd - 0.15], 0.04, metal);
        m.beam([x, ch + 0.5, hd - 0.15], [x, ch + 0.5, hd + 0.25], 0.04, metal);
    }
    m
}

// ---------------------------------------------------------------- parks

/// Park bench, seat along X, facing +Z: two concrete feet, a slatted seat
/// and backrest of wood.
pub fn park_bench(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (len, seat) = (kit.num("park.bench_length"), kit.num("park.bench_seat"));
    let (wood, foot) = (kit.color("park.bench_wood"), kit.color("park.bench_foot"));
    let half = len / 2.0 - 0.15;
    // slim dark frames: two legs, a rail under the seat, the back's stay
    let t = kit.num("park.bench_frame");
    for x in [-half, half] {
        for z in [-0.2, 0.17] {
            m.beam([x, 0.0, z], [x, seat, z], t, foot);
        }
        m.beam([x, seat - t / 2.0, -0.2], [x, seat - t / 2.0, 0.17], t, foot);
        m.beam([x, seat, -0.2], [x, seat + 0.46, -0.27], t, foot);
    }
    for z in [-0.13, -0.02, 0.09, 0.2] {
        m.cuboid([-len / 2.0, seat, z - 0.045], [len / 2.0, seat + 0.035, z + 0.045], wood, false);
    }
    for y in [0.14, 0.26, 0.38] {
        m.cuboid([-len / 2.0, seat + y, -0.275 - y * 0.03], [len / 2.0, seat + y + 0.08, -0.24 - y * 0.03], wood, false);
    }
    m
}

/// Swing: two A-frames with a top bar along X and two seats on chains.
pub fn swing(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (w, h) = (kit.num("play.swing_width"), kit.num("play.swing_height"));
    let (post, bar, chain, seat) = (kit.color("play.post"), kit.color("play.bar"), kit.color("play.chain"), kit.color("play.seat"));
    let spread = h * 0.35;
    for x in [-w / 2.0, w / 2.0] {
        m.beam([x, 0.0, -spread], [x, h, 0.0], 0.08, post);
        m.beam([x, 0.0, spread], [x, h, 0.0], 0.08, post);
    }
    m.beam([-w / 2.0 - 0.1, h, 0.0], [w / 2.0 + 0.1, h, 0.0], 0.1, bar);
    let low = kit.num("play.swing_seat");
    for x in [-w / 4.0, w / 4.0] {
        for dx in [-0.2, 0.2] {
            m.beam([x + dx, h, 0.0], [x + dx, low, 0.0], 0.02, chain);
        }
        m.cuboid([x - 0.24, low - 0.04, -0.1], [x + 0.24, low, 0.1], seat, false);
    }
    m
}

/// Slide: a ladder at -Z up to a small deck with a roof-less rail, the
/// chute running down towards +Z.
pub fn slide(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (deck, len) = (kit.num("play.slide_deck"), kit.num("play.slide_length"));
    let (post, wood, chute) = (kit.color("play.post"), kit.color("play.deck"), kit.color("play.slide"));
    let d = 0.45;
    for x in [-d, d] {
        for z in [-d, d] {
            m.beam([x, 0.0, z], [x, deck + 0.9, z], 0.07, post);
        }
    }
    m.cuboid([-d, deck - 0.06, -d], [d, deck, d], wood, false);
    for z in [-d, d] {
        m.beam([-d, deck + 0.85, z], [d, deck + 0.85, z], 0.04, post);
    }
    // ladder behind the deck
    let foot = -d - deck * 0.45;
    for x in [-0.25, 0.25] {
        m.beam([x, 0.0, foot], [x, deck, -d], 0.05, post);
    }
    for i in 1..5 {
        let t = i as f32 / 5.0;
        let (y, z) = (deck * t, foot + (-d - foot) * t);
        m.beam([-0.25, y, z], [0.25, y, z], 0.03, post);
    }
    // chute: bed and two side walls down to a short run-out
    let end = d + len;
    let w = 0.3;
    m.quad([-w, deck, d], [-w, 0.3, end], [w, 0.3, end], [w, deck, d], chute);
    m.quad([-w, 0.3, end], [-w, 0.25, end + 0.4], [w, 0.25, end + 0.4], [w, 0.3, end], chute);
    for x in [-w, w] {
        m.quad([x, deck, d], [x, deck + 0.15, d], [x, 0.45, end], [x, 0.3, end], chute);
    }
    m.beam([0.0, 0.0, end], [0.0, 0.3, end], 0.07, post);
    m
}

/// Seesaw along X: a pivot block and a plank with handles.
pub fn seesaw(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let len = kit.num("play.seesaw_length");
    let (post, plank, seat) = (kit.color("play.post"), kit.color("play.bar"), kit.color("play.seat"));
    m.bevel_box([-0.12, 0.0, -0.2], [0.12, 0.45, 0.2], 0.02, post, false);
    let tilt = 0.25;
    let (a, b) = ([-len / 2.0, 0.45 - tilt, 0.0], [len / 2.0, 0.45 + tilt, 0.0]);
    m.beam_wh(a, b, 0.25, 0.06, plank);
    for (end, s) in [(a, 1.0f32), (b, -1.0)] {
        let x = end[0] + s * 0.35;
        let y = end[1] + (b[1] - a[1]) * s * 0.35 / len * 2.0 * 0.5;
        m.beam([x, y, -0.12], [x, y + 0.35, -0.12], 0.03, seat);
        m.beam([x, y, 0.12], [x, y + 0.35, 0.12], 0.03, seat);
        m.beam([x, y + 0.35, -0.12], [x, y + 0.35, 0.12], 0.03, seat);
    }
    m
}

/// Sandpit `w` by `d`: a timber rim around a sand fill.
pub fn sandpit(kit: &Kit, w: f32, d: f32) -> Mesh {
    let mut m = Mesh::new();
    let rim = kit.num("play.sandpit_rim");
    let h = 0.25;
    let wood = kit.color("play.deck");
    let (x, z) = (w / 2.0, d / 2.0);
    m.bevel_box([-x, 0.0, -z], [x, h, -z + rim], 0.02, wood, false);
    m.bevel_box([-x, 0.0, z - rim], [x, h, z], 0.02, wood, false);
    m.bevel_box([-x, 0.0, -z + rim], [-x + rim, h, z - rim], 0.02, wood, false);
    m.bevel_box([x - rim, 0.0, -z + rim], [x, h, z - rim], 0.02, wood, false);
    flat_rect(&mut m, -x + rim, -z + rim, x - rim, z - rim, h * 0.6, kit.color("play.sand"));
    m
}

/// Climbing frame: a cube of bars, `n` by `n` fields of `play.frame_cell`.
pub fn climbing_frame(kit: &Kit, n: usize) -> Mesh {
    let mut m = Mesh::new();
    let c = kit.num("play.frame_cell");
    let (post, bar) = (kit.color("play.post"), kit.color("play.climb"));
    let n = n.max(1);
    let half = c * n as f32 / 2.0;
    let at = |i: usize| -half + c * i as f32;
    for i in 0..=n {
        for j in 0..=n {
            m.beam([at(i), 0.0, at(j)], [at(i), c * n as f32, at(j)], 0.05, post);
        }
    }
    for k in 1..=n {
        let y = c * k as f32;
        for i in 0..=n {
            m.beam([-half, y, at(i)], [half, y, at(i)], 0.035, bar);
            m.beam([at(i), y, -half], [at(i), y, half], 0.035, bar);
        }
    }
    m
}

/// The play equipment of a playground of `w` by `d` (centred, rubber
/// ground and a low fence drawn by the caller): sandpit, swing, slide,
/// seesaw and climbing frame as far as they fit, each in its own cell.
pub fn playground(kit: &Kit, seed: u64, w: f32, d: f32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "playground", &[key]);
    let mut pieces: Vec<(Mesh, [f32; 2])> = vec![
        (sandpit(kit, 4.0, 3.0), [4.0, 3.0]),
        (swing(kit), [kit.num("play.swing_width") + 0.6, 3.6]),
        (slide(kit), [1.6, 1.6 + kit.num("play.slide_deck") * 0.45 + kit.num("play.slide_length")]),
        (seesaw(kit), [kit.num("play.seesaw_length") + 0.4, 1.2]),
        (climbing_frame(kit, 2), [kit.num("play.frame_cell") * 2.0 + 0.4, kit.num("play.frame_cell") * 2.0 + 0.4]),
    ];
    // a different order per playground, sandpit and swing always first
    for i in (3..pieces.len()).rev() {
        let j = 2 + rng.below(i - 1);
        pieces.swap(i, j);
    }
    // shelf packing in rows along X with a gap of play.gap around each piece
    let gap = kit.num("play.gap");
    let (mut x, mut z, mut row) = (-w / 2.0 + gap, -d / 2.0 + gap, 0.0f32);
    for (piece, [pw, pd]) in pieces {
        if x + pw > w / 2.0 - gap {
            x = -w / 2.0 + gap;
            z += row + gap;
            row = 0.0;
        }
        if x + pw > w / 2.0 - gap || z + pd > d / 2.0 - gap {
            continue;
        }
        m.extend_placed(&piece, &Place::at([x + pw / 2.0, 0.0, z + pd / 2.0]));
        x += pw + gap;
        row = row.max(pd);
    }
    m
}

// ---------------------------------------------------------------- house rows

/// Wall that fills the wedge gap between two houses of a curved row:
/// `outline` is the gap's floor plan (3 or 4 points, convex), `h` its height,
/// `facade` the palette colour of the neighbour's facade. A cap in the
/// darker shade closes the top.
pub fn gap_filler(kit: &Kit, outline: &[[f32; 2]], h: f32, facade: u8) -> Mesh {
    let mut m = Mesh::new();
    if outline.len() < 3 {
        return m;
    }
    let n = outline.len();
    let cx = outline.iter().map(|p| p[0]).sum::<f32>() / n as f32;
    let cz = outline.iter().map(|p| p[1]).sum::<f32>() / n as f32;
    let cap_h = kit.num("roof.gap_cap");
    let center = [cx, h / 2.0, cz];
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        m.convex_quad([[a[0], 0.0, a[1]], [b[0], 0.0, b[1]], [b[0], h - cap_h, b[1]], [a[0], h - cap_h, a[1]]], center, facade);
        let cap = kit.darker(facade, 1);
        m.convex_quad([[a[0], h - cap_h, a[1]], [b[0], h - cap_h, b[1]], [b[0], h, b[1]], [a[0], h, a[1]]], center, cap);
    }
    flat_poly(&mut m, outline, h, kit.darker(facade, 1));
    m
}

// ---------------------------------------------------------------- roofs

/// Air-conditioning unit for a flat roof: bevelled box, fan on top.
pub fn ac_unit(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let [w, h, d] = [kit.num("roof.ac_w"), kit.num("roof.ac_h"), kit.num("roof.ac_d")];
    let body = kit.color("roof.unit");
    m.bevel_box([-w / 2.0, 0.0, -d / 2.0], [w / 2.0, h, d / 2.0], 0.03, body, false);
    m.cylinder([0.0, h, 0.0], d * 0.38, d * 0.38, 0.02, 8, kit.color("roof.fan"), true);
    m.cylinder([0.0, h + 0.02, 0.0], d * 0.08, d * 0.08, 0.02, 6, body, true);
    // feet
    for x in [-w / 2.0 + 0.08, w / 2.0 - 0.18] {
        m.cuboid([x, -0.06, -d / 2.0], [x + 0.1, 0.0, d / 2.0], kit.color("roof.fan"), false);
    }
    m
}

/// Ventilation box with a sloped hood, or a vent pipe with a cap (`pipe`).
pub fn vent(kit: &Kit, pipe: bool) -> Mesh {
    let mut m = Mesh::new();
    let c = kit.color("roof.unit");
    if pipe {
        let r = kit.num("roof.pipe_r");
        m.cylinder([0.0; 3], r, r, 0.7, 6, c, false);
        m.cylinder([0.0, 0.75, 0.0], r * 2.0, r * 0.5, 0.12, 6, c, true);
        m.cylinder([0.0, 0.7, 0.0], r * 0.6, r * 0.6, 0.05, 6, kit.color("roof.fan"), false);
    } else {
        let s = kit.num("roof.vent_size");
        m.bevel_box([-s / 2.0, 0.0, -s / 2.0], [s / 2.0, s * 0.8, s / 2.0], 0.025, c, false);
        m.bevel_box([-s * 0.6, s * 0.8, -s * 0.6], [s * 0.6, s * 0.9, s * 0.6], 0.02, kit.darker(c, 1), true);
        m.cuboid([-s * 0.35, s * 0.25, s / 2.0], [s * 0.35, s * 0.6, s / 2.0 + 0.01], kit.color("roof.fan"), false);
    }
    m
}

/// Parapet around a flat roof `w` by `d` (outer size, centred, base at
/// y = 0 on the roof slab) in the facade colour, with a coping on top.
pub fn parapet(kit: &Kit, w: f32, d: f32, facade: u8) -> Mesh {
    let mut m = Mesh::new();
    let t = kit.num("roof.parapet_thickness");
    let h = kit.num("roof.parapet_height");
    let cap = kit.color("roof.coping");
    let (hw, hd) = (w / 2.0, d / 2.0);
    for (a, b) in [
        ([-hw, 0.0, -hd], [hw, h, -hd + t]),
        ([-hw, 0.0, hd - t], [hw, h, hd]),
        ([-hw, 0.0, -hd + t], [-hw + t, h, hd - t]),
        ([hw - t, 0.0, -hd + t], [hw, h, hd - t]),
    ] {
        m.cuboid(a, b, facade, false);
        m.bevel_box([a[0] - 0.03, h, a[2] - 0.03], [b[0] + 0.03, h + 0.06, b[2] + 0.03], 0.015, cap, true);
    }
    m
}

/// Flat roof details for a roof `w` by `d`: parapet plus a few AC units and
/// vents on free spots, deterministic per building.
pub fn flat_roof(kit: &Kit, seed: u64, w: f32, d: f32, facade: u8, key: u64) -> Mesh {
    let mut m = parapet(kit, w, d, facade);
    let mut rng = Rng::for_object(seed, "flat_roof", &[key]);
    let inner = (w - 2.0, d - 2.0);
    if inner.0 <= 0.5 || inner.1 <= 0.5 {
        return m;
    }
    let n = ((w * d) / kit.num("roof.area_per_unit")).ceil().clamp(1.0, 8.0) as usize;
    let mut taken: Vec<[f32; 2]> = Vec::new();
    let (ac, pipe, boxv) = (ac_unit(kit), vent(kit, true), vent(kit, false));
    for _ in 0..n * 3 {
        if taken.len() >= n {
            break;
        }
        let p = [rng.range(-inner.0 / 2.0, inner.0 / 2.0), rng.range(-inner.1 / 2.0, inner.1 / 2.0)];
        if taken.iter().any(|q| (q[0] - p[0]).hypot(q[1] - p[1]) < 1.6) {
            continue;
        }
        taken.push(p);
        let piece = match rng.below(3) {
            0 => &ac,
            1 => &pipe,
            _ => &boxv,
        };
        let yaw = rng.below(4) as f32 * std::f32::consts::FRAC_PI_2;
        let lift = if std::ptr::eq(piece, &ac) { 0.06 } else { 0.0 };
        m.extend_placed(piece, &Place::at([p[0], lift, p[1]]).yaw(yaw));
    }
    m
}

/// Chimney material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Chimney {
    Brick,
    Plaster,
}

/// Chimney for a pitched roof: a stack `h` metres tall above its base (the
/// caller sinks the base into the roof), a cap plate and one or two pots.
pub fn chimney(kit: &Kit, seed: u64, kind: Chimney, h: f32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "chimney", &[kind as u64, key]);
    let (w, d) = (kit.num("roof.chimney_w") * rng.range(0.9, 1.2), kit.num("roof.chimney_d"));
    let body = match kind {
        Chimney::Brick => kit.color("roof.chimney_brick"),
        Chimney::Plaster => *rng.pick(kit.colors("roof.chimney_plaster")),
    };
    m.bevel_box([-w / 2.0, 0.0, -d / 2.0], [w / 2.0, h, d / 2.0], 0.02, body, false);
    if kind == Chimney::Brick {
        // a darker band below the cap, like a corbelled course
        m.cuboid([-w / 2.0 - 0.03, h - 0.22, -d / 2.0 - 0.03], [w / 2.0 + 0.03, h - 0.14, d / 2.0 + 0.03], kit.darker(body, 1), true);
    }
    let o = kit.num("roof.chimney_overhang");
    m.bevel_box([-w / 2.0 - o, h, -d / 2.0 - o], [w / 2.0 + o, h + 0.07, d / 2.0 + o], 0.02, kit.color("roof.coping"), true);
    let pots = if w > 0.6 { 2 } else { 1 };
    let pot = kit.color("roof.chimney_pot");
    for i in 0..pots {
        let x = if pots == 1 { 0.0 } else { (i as f32 - 0.5) * w * 0.5 };
        m.cylinder([x, h + 0.07, 0.0], 0.09, 0.07, 0.25, 6, pot, false);
    }
    m.socket("socket_smoke", [0.0, h + 0.35, 0.0], [0.0, 1.0, 0.0]);
    m
}

// ---------------------------------------------------------------- squares and avenues

/// Tree grate of an avenue tree: a dark iron grid over the soil in a stone
/// frame, lying on the sidewalk around the trunk.
pub fn tree_grate(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let s = kit.num("street.grate_size") / 2.0;
    let (frame, soil, iron) = (kit.color("street.grate_frame"), kit.color("street.grate_soil"), kit.color("street.grate_iron"));
    m.cuboid([-s, 0.0, -s], [s, 0.03, s], frame, false);
    let i = s - 0.1;
    m.cuboid([-i, 0.0, -i], [i, 0.035, i], soil, false);
    // bars both ways, a ring left open around the trunk
    let n = kit.num("street.grate_bars").max(2.0) as usize;
    let (w, hole) = (kit.num("street.grate_bar"), kit.num("street.grate_hole"));
    for k in 0..=n {
        let c = -i + 2.0 * i * k as f32 / n as f32;
        for (a, b) in [(-i, -hole), (hole, i)] {
            if c.abs() < hole {
                m.cuboid([c - w / 2.0, 0.035, a], [c + w / 2.0, 0.05, b], iron, false);
                m.cuboid([a, 0.035, c - w / 2.0], [b, 0.05, c + w / 2.0], iron, false);
            }
        }
        if c.abs() >= hole {
            m.cuboid([c - w / 2.0, 0.035, -i], [c + w / 2.0, 0.05, i], iron, false);
            m.cuboid([-i, 0.035, c - w / 2.0], [i, 0.05, c + w / 2.0], iron, false);
        }
    }
    m
}

/// Bollard: a short post with a cap.
pub fn bollard(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (h, r) = (kit.num("street.bollard_height"), kit.num("street.bollard_radius"));
    let dark = kit.color("street.frame");
    // a foot ring, a slim shaft, a neck ring and a rounded head
    m.cylinder([0.0, 0.0, 0.0], r * 1.35, r * 1.2, h * 0.06, 8, dark, true);
    m.cylinder([0.0, h * 0.06, 0.0], r * 0.8, r * 0.7, h * 0.72, 8, dark, false);
    m.cylinder([0.0, h * 0.78, 0.0], r * 1.05, r * 1.05, h * 0.04, 8, kit.color("street.steel"), true);
    m.cylinder([0.0, h * 0.82, 0.0], r * 0.7, r * 1.0, h * 0.08, 8, dark, false);
    m.cylinder([0.0, h * 0.9, 0.0], r * 1.0, r * 0.45, h * 0.1, 8, dark, true);
    m
}

/// Litter bin on a post.
pub fn litter_bin(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let h = kit.num("street.bin_height");
    let (dark, body) = (kit.color("street.frame"), kit.color("street.bin"));
    // a foot plate, a slim post, the tub, a lid ring over a dark opening
    m.cylinder([0.0, 0.0, 0.0], 0.12, 0.1, 0.03, 8, dark, true);
    m.cylinder([0.0, 0.03, 0.0], 0.03, 0.03, h * 0.35, 6, dark, false);
    m.cylinder([0.0, h * 0.33, 0.0], 0.17, 0.2, h * 0.6, 10, body, true);
    m.cylinder([0.0, h * 0.4, 0.0], 0.205, 0.21, 0.03, 10, dark, true);
    m.cylinder([0.0, h * 0.93, 0.0], 0.21, 0.21, 0.04, 10, dark, true);
    m.cylinder([0.0, h * 0.93 + 0.04, 0.0], 0.16, 0.16, 0.006, 10, kit.color("street.grate_iron"), true);
    m
}

/// Post box on a foot, slot to +Z.
pub fn postbox(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (body, dark) = (kit.color("street.postbox"), kit.color("street.frame"));
    m.bevel_box([-0.2, 0.0, -0.16], [0.2, 0.12, 0.16], 0.02, dark, false);
    m.bevel_box([-0.24, 0.12, -0.2], [0.24, 1.25, 0.2], 0.04, body, false);
    m.cuboid([-0.14, 0.95, 0.2], [0.14, 0.99, 0.215], dark, false);
    m
}

/// Planter: a stone tub with a ball of green and flowers.
pub fn planter(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "planter", &[key]);
    let s = kit.num("street.planter_size") / 2.0;
    let tub = kit.color("street.planter");
    // a tub on a recessed plinth, widening to a rim, soil inside
    m.cuboid([-s * 0.8, 0.0, -s * 0.8], [s * 0.8, 0.06, s * 0.8], kit.darker(tub, 1), false);
    m.bevel_box([-s * 0.9, 0.06, -s * 0.9], [s * 0.9, 0.44, s * 0.9], 0.04, tub, false);
    m.bevel_box([-s, 0.44, -s], [s, 0.52, s], 0.02, tub, false);
    m.cuboid([-s + 0.07, 0.52, -s + 0.07], [s - 0.07, 0.53, s - 0.07], kit.color("street.grate_soil"), false);
    // a low mound of green, smaller balls around it, flowers on top
    let green = kit.color("street.planter_green");
    m.ico_blob([0.0, 0.7, 0.0], [s * 0.6, 0.26, s * 0.6], &mut rng, 0.08, green);
    for k in 0..4 {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 + rng.range(0.2, 1.2);
        m.blob([a.cos() * s * 0.5, 0.62, a.sin() * s * 0.5], [s * 0.32, 0.16, s * 0.32], &mut rng, 0.12, kit.darker(green, k as u8 % 2));
    }
    let petals = kit.colors("house.flowers");
    for _ in 0..6 {
        let (x, z) = (rng.range(-s * 0.6, s * 0.6), rng.range(-s * 0.6, s * 0.6));
        let petal = petals[rng.below(petals.len().max(1))];
        m.blob([x, 0.9, z], [0.06, 0.05, 0.06], &mut rng, 0.1, petal);
    }
    m
}

/// Market stall, front +Z: a table of goods under a striped awning on four posts.
pub fn market_stall(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "stall", &[key]);
    let (w, d, h) = (kit.num("market.stall_width") / 2.0, kit.num("market.stall_depth") / 2.0, kit.num("market.stall_height"));
    let (wood, post) = (kit.color("park.bench_wood"), kit.color("street.frame"));
    let awnings = kit.colors("market.awnings");
    let cloth = awnings[rng.below(awnings.len().max(1))];
    let white = kit.color("market.awning_stripe");
    for (x, z) in [(-w, -d), (w, -d), (-w, d), (w, d)] {
        m.beam([x, 0.0, z], [x, if z > 0.0 { h - 0.35 } else { h }, z], 0.07, post);
    }
    // table and crates of goods
    m.cuboid([-w + 0.1, 0.75, -d + 0.2], [w - 0.1, 0.82, d - 0.1], wood, true);
    let goods = kit.colors("market.goods");
    let n = 4;
    for i in 0..n {
        let x0 = -w + 0.2 + i as f32 * (2.0 * w - 0.4) / n as f32;
        let x1 = x0 + (2.0 * w - 0.4) / n as f32 - 0.08;
        m.cuboid([x0, 0.82, -d + 0.3], [x1, 0.98, d - 0.2], wood, false);
        m.cuboid([x0 + 0.04, 0.98, -d + 0.34], [x1 - 0.04, 1.04, d - 0.24], goods[rng.below(goods.len().max(1))], false);
    }
    // awning in stripes, sloping to the front
    let stripes = 6;
    for i in 0..stripes {
        let x0 = -w - 0.2 + i as f32 * (2.0 * w + 0.4) / stripes as f32;
        let x1 = x0 + (2.0 * w + 0.4) / stripes as f32;
        let c = if i % 2 == 0 { cloth } else { white };
        let (back, front) = (-d - 0.15, d + 0.35);
        m.quad([x0, h, back], [x0, h - 0.35, front], [x1, h - 0.35, front], [x1, h, back], c);
        m.quad([x1, h - 0.03, back], [x1, h - 0.38, front], [x0, h - 0.38, front], [x0, h - 0.03, back], c);
        m.quad([x0, h - 0.35, front], [x0, h - 0.6, front], [x1, h - 0.6, front], [x1, h - 0.35, front], c);
        m.quad([x1, h - 0.35, front - 0.01], [x1, h - 0.6, front - 0.01], [x0, h - 0.6, front - 0.01], [x0, h - 0.35, front - 0.01], c);
    }
    m
}

/// Market umbrella over a small round table.
pub fn market_umbrella(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "umbrella", &[key]);
    let (r, h) = (kit.num("market.umbrella_radius"), kit.num("market.umbrella_height"));
    let awnings = kit.colors("market.awnings");
    let cloth = awnings[rng.below(awnings.len().max(1))];
    m.cylinder([0.0, 0.0, 0.0], 0.04, 0.04, h, 5, kit.color("street.frame"), false);
    m.cylinder([0.0, h - 0.1, 0.0], r, 0.0, 0.55, 8, cloth, false);
    m.cylinder([0.0, h - 0.1, 0.0], r, 0.0, 0.5, 8, cloth, false);
    m.cylinder([0.0, 0.0, 0.0], 0.25, 0.25, 0.04, 6, kit.color("street.frame"), true);
    m.cylinder([0.0, 0.7, 0.0], 0.45, 0.45, 0.04, 8, kit.color("market.awning_stripe"), true);
    m
}

/// Fountain: a round stone basin with water and a centre column.
pub fn fountain(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let r = kit.num("market.fountain_radius");
    let (stone, water) = (kit.color("market.fountain_stone"), kit.color("market.fountain_water"));
    m.cylinder([0.0, 0.0, 0.0], r, r, 0.55, 10, stone, true);
    m.cylinder([0.0, 0.55, 0.0], r - 0.3, r - 0.3, 0.02, 10, water, true);
    m.cylinder([0.0, 0.0, 0.0], 0.3, 0.22, 1.5, 6, stone, true);
    m.cylinder([0.0, 1.5, 0.0], 0.75, 0.6, 0.16, 8, stone, true);
    m.cylinder([0.0, 1.66, 0.0], 0.55, 0.55, 0.02, 8, water, true);
    m
}
