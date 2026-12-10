//! The furniture of trade and industrial estates around the halls of
//! [`crate::industry`] (Keith, 08.12.2026: estates must look lived in, not
//! loose halls on bare paving): mesh fences with a gate, barrier,
//! gatehouse and company sign at the drive; semi-trailer trucks at the
//! docks, parked trailers, containers, cage boxes, compactors and skips in
//! the yard; silos beside factories; solar rows and roof fans for the hall
//! roofs.
//!
//! Each piece stands on the ground at y = 0, its front towards +Z, pivot
//! bottom centre unless the function says otherwise. Vehicles have their
//! rear at z = 0 and reach towards +Z, so that a truck placed on a
//! `socket_dock_<i>` of a hall, turned along the socket's normal, stands
//! with its doors at the loading gate.
//!
//! [`yard`] lays out a whole loading yard in a rectangle in front of a hall
//! wall from the dock and gate positions of the hall.

use crate::cargo::{container, ContainerSize};
use crate::industry::pallet;
use crate::kit::Kit;
use crate::linear::lamp;
use crate::mesh::{add, cross, len, lerp, norm, point_at, path_length, scale, sub, Mesh, Place, V3};
use crate::rng::Rng;
use std::f32::consts::{FRAC_PI_2, PI};

// ---------------------------------------------------------------- boundary

/// Welded mesh fence (Stabgitterzaun) along `points`: posts every
/// `estate.fence_post`, double wires at foot and top, vertical bars every
/// `estate.fence_bar`. Seen through from both sides.
pub fn mesh_fence(kit: &Kit, points: &[[f32; 2]]) -> Mesh {
    let mut m = Mesh::new();
    if points.len() < 2 {
        return m;
    }
    let c = kit.color("estate.fence");
    let h = kit.num("estate.fence_h");
    let total = path_length(points);
    if total < 0.2 {
        return m;
    }
    let n = (total / kit.num("estate.fence_post")).ceil().max(1.0) as usize;
    let bar = kit.num("estate.fence_bar");
    let mut prev: Option<V3> = None;
    for i in 0..=n {
        let (p, _) = point_at(points, total * i as f32 / n as f32);
        m.cuboid([p[0] - 0.04, 0.0, p[2] - 0.04], [p[0] + 0.04, h + 0.05, p[2] + 0.04], c, false);
        if let Some(a) = prev {
            let b = p;
            for y in [0.12, h * 0.5, h - 0.08] {
                m.beam_wh(add(a, [0.0, y, 0.0]), add(b, [0.0, y, 0.0]), 0.03, 0.05, c);
            }
            // vertical bars as thin plates that show from both sides
            let span = len(sub(b, a));
            let dir = norm(sub(b, a));
            let side = norm(cross(dir, [0.0, 1.0, 0.0]));
            let bars = (span / bar).floor() as usize;
            for k in 1..bars {
                let f = lerp(a, b, k as f32 / bars as f32);
                let (u0, u1) = (add(f, scale(dir, -0.012)), add(f, scale(dir, 0.012)));
                let off = scale(side, 0.004);
                for (o, flip) in [(off, false), (scale(off, -1.0), true)] {
                    let q = [add(u0, o), add(u1, o), add(add(u1, o), [0.0, h, 0.0]), add(add(u0, o), [0.0, h, 0.0])];
                    if flip {
                        m.quad(q[1], q[0], q[3], q[2], c);
                    } else {
                        m.quad(q[0], q[1], q[2], q[3], c);
                    }
                }
            }
        }
        prev = Some(p);
    }
    m
}

/// Sliding gate of a drive, open: a fence panel `lane` wide parked beside
/// the drive along -X from the origin, on a low rail.
pub fn sliding_gate(kit: &Kit, lane: f32) -> Mesh {
    let mut m = mesh_fence(kit, &[[0.0, 0.0], [-lane, 0.0]]);
    m.cuboid([-lane - 0.2, 0.0, -0.1], [0.2, 0.08, 0.1], kit.color("estate.steel"), false);
    m
}

/// Barrier at the drive: post at the origin, the boom closes `lane`
/// metres towards +X, `open` 0 (down) to 1 (up).
pub fn barrier(kit: &Kit, lane: f32, open: f32) -> Mesh {
    let mut m = Mesh::new();
    let (post, stripe_a, stripe_b) = (kit.color("estate.barrier_post"), kit.color("estate.barrier_a"), kit.color("estate.barrier_b"));
    m.bevel_box([-0.25, 0.0, -0.2], [0.25, 1.05, 0.2], 0.05, post, false);
    let a = open.clamp(0.0, 1.0) * FRAC_PI_2;
    let pivot = [0.0, 0.92, 0.27];
    let at = |s: f32| -> V3 { [pivot[0] + s * a.cos(), pivot[1] + s * a.sin(), pivot[2]] };
    m.beam_wh(at(-0.6), at(0.0), 0.16, 0.16, post);
    let n = ((lane / 0.8).ceil() as usize).max(1);
    for i in 0..n {
        let (s0, s1) = (lane * i as f32 / n as f32, lane * (i + 1) as f32 / n as f32);
        m.beam_wh(at(s0), at(s1), 0.09, 0.09, if i % 2 == 0 { stripe_a } else { stripe_b });
    }
    // the rest on the far side
    m.cuboid([lane - 0.06, 0.0, 0.2], [lane + 0.06, 0.88, 0.34], post, false);
    m
}

/// Gatehouse of a works entrance: a small glazed box under an overhanging
/// flat roof, door to the side (-X), window to the drive (+X) and the
/// street (+Z).
pub fn gatehouse(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "gatehouse", &[key]);
    let (w, d, h) = (kit.num("estate.gatehouse_w"), kit.num("estate.gatehouse_d"), kit.num("estate.gatehouse_h"));
    let (hw, hd) = (w / 2.0, d / 2.0);
    let wall = *rng.pick(kit.colors("hall.wall"));
    let band = *rng.pick(kit.colors("hall.accent"));
    let (glass, dark, plinth) = (kit.color("hall.glass"), kit.color("hall.dark"), kit.color("hall.plinth"));
    let bv = kit.num("bevel.wall");
    m.bevel_box([-hw, 0.0, -hd], [hw, 0.4, hd], bv, plinth, false);
    m.bevel_box([-hw + 0.05, 0.4, -hd + 0.05], [hw - 0.05, h, hd - 0.05], bv, wall, false);
    // window band on the street and the drive side, the door on the other
    m.cuboid([-hw + 0.3, 1.1, hd - 0.04], [hw - 0.3, 2.2, hd + 0.02], glass, false);
    m.cuboid([hw - 0.04, 1.1, -hd + 0.3], [hw + 0.02, 2.2, hd - 0.3], glass, false);
    m.cuboid([-hw - 0.02, 0.4, -0.45], [-hw + 0.04, 2.3, 0.45], dark, false);
    // counter under the drive window
    m.cuboid([hw, 1.0, -0.6], [hw + 0.3, 1.08, 0.6], band, true);
    // roof with a thick coloured rim, overhanging the drive side
    m.bevel_box([-hw - 0.3, h, -hd - 0.3], [hw + 0.9, h + 0.35, hd + 0.4], 0.08, band, true);
    m.cuboid([-hw, h + 0.35, -hd], [hw + 0.6, h + 0.4, hd + 0.1], kit.color("hall.plinth"), false);
    m.socket("socket_door", [-hw, 0.4, 0.0], [-1.0, 0.0, 0.0]);
    m
}

/// Company sign at the entrance: a pylon with the firm's colour, a light
/// panel for the name on both faces (`socket_sign` front, `socket_sign_back`)
/// and a lamp head.
pub fn company_sign(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "company_sign", &[key]);
    let (w, h) = (kit.num("estate.sign_w") * rng.range(0.85, 1.15), kit.num("estate.sign_h") * rng.range(0.85, 1.2));
    let t = 0.35;
    let colour = *rng.pick(kit.colors("hall.accent"));
    let panel = kit.color("hall.sign");
    m.bevel_box([-w / 2.0 - 0.1, 0.0, -t / 2.0 - 0.1], [w / 2.0 + 0.1, 0.35, t / 2.0 + 0.1], 0.06, kit.color("hall.plinth"), false);
    m.bevel_box([-w / 2.0, 0.35, -t / 2.0], [w / 2.0, h, t / 2.0], 0.08, colour, true);
    for s in [-1.0_f32, 1.0] {
        let z = s * (t / 2.0 + 0.01);
        let (z0, z1) = if s > 0.0 { (z - 0.02, z) } else { (z, z + 0.02) };
        m.cuboid([-w / 2.0 + 0.15, h * 0.42, z0], [w / 2.0 - 0.15, h - 0.25, z1], panel, false);
        // logo square under the name
        m.cuboid([-0.25, h * 0.2, z0], [0.25, h * 0.2 + 0.5, z1], panel, false);
    }
    m.socket("socket_sign", [0.0, h * 0.7, t / 2.0 + 0.02], [0.0, 0.0, 1.0]);
    m.socket("socket_sign_back", [0.0, h * 0.7, -t / 2.0 - 0.02], [0.0, 0.0, -1.0]);
    m
}

// ---------------------------------------------------------------- vehicles

/// Wheels of an axle: two tyre blocks at `z`, axle height from the ground.
fn axle(m: &mut Mesh, kit: &Kit, z: f32, half_w: f32, r: f32, wide: bool) {
    let (tyre, hub) = (kit.color("estate.tyre"), kit.color("estate.steel"));
    let tw = if wide { 0.55 } else { 0.3 };
    for s in [-1.0_f32, 1.0] {
        let (x0, x1) = if s > 0.0 { (half_w - tw, half_w) } else { (-half_w, -half_w + tw) };
        // octagon-ish tyre: a box with its corners chamfered
        m.bevel_box([x0, 0.0, z - r], [x1, 2.0 * r, z + r], r * 0.35, tyre, false);
        let xo = if s > 0.0 { x1 } else { x0 - 0.01 };
        m.cuboid([xo, r * 0.55, z - r * 0.45], [xo + 0.01, r * 1.45, z + r * 0.45], hub, false);
    }
}

/// Box trailer of a semi, standing alone on its landing legs: rear doors
/// at z = 0, kingpin towards +Z. `paint` is the box colour.
fn trailer_body(kit: &Kit, m: &mut Mesh, paint: u8, stripe: u8, legs: bool) {
    let (w, l, h) = (kit.num("estate.trailer_w"), kit.num("estate.trailer_len"), kit.num("estate.trailer_h"));
    let hw = w / 2.0;
    let floor = kit.num("estate.trailer_floor");
    let chassis = kit.color("estate.chassis");
    m.bevel_box([-hw, floor, 0.0], [hw, h, l], 0.08, paint, true);
    // side stripe and the darker rear frame with door seams
    for s in [-1.0_f32, 1.0] {
        let x = s * (hw + 0.005);
        let (x0, x1) = if s > 0.0 { (x - 0.01, x) } else { (x, x + 0.01) };
        m.cuboid([x0, floor + 0.25, 0.6], [x1, floor + 0.55, l - 0.6], stripe, false);
    }
    m.cuboid([-hw + 0.05, floor + 0.05, -0.03], [hw - 0.05, h - 0.05, 0.0], kit.darker(paint, 1), false);
    m.cuboid([-0.02, floor + 0.1, -0.05], [0.02, h - 0.1, -0.03], chassis, false);
    // under-run guard and chassis
    m.cuboid([-hw + 0.1, 0.45, -0.1], [hw - 0.1, 0.6, 0.1], chassis, false);
    m.cuboid([-0.6, floor - 0.3, 0.2], [0.6, floor, l - 0.3], chassis, false);
    let r = kit.num("estate.wheel_r");
    for z in [1.1, 2.45, 3.8] {
        axle(m, kit, z, hw - 0.05, r, true);
    }
    if legs {
        for s in [-1.0_f32, 1.0] {
            m.cuboid([s * 0.9 - 0.07, 0.0, l - 3.6], [s * 0.9 + 0.07, floor, l - 3.45], chassis, false);
            m.cuboid([s * 0.9 - 0.2, 0.0, l - 3.7], [s * 0.9 + 0.2, 0.05, l - 3.35], chassis, false);
        }
    }
}

/// Tractor unit, its rear wheels under the front of a trailer whose front
/// ends at `front`: cab, sleeper roof, windscreen, spoiler, wheels.
fn tractor(kit: &Kit, m: &mut Mesh, front: f32, cab: u8, rng: &mut Rng) {
    let w = kit.num("estate.trailer_w") - 0.05;
    let hw = w / 2.0;
    let (chassis, glass, light) = (kit.color("estate.chassis"), kit.color("hall.glass"), kit.color("hall.sign"));
    let r = kit.num("estate.wheel_r") * 1.05;
    let z0 = front - 1.6;
    let cab_l = kit.num("estate.cab_len");
    let z_cab = front + 0.7;
    let top = kit.num("estate.cab_h") * rng.range(0.95, 1.05);
    m.cuboid([-0.55, 0.55, z0 - 0.3], [0.55, 1.15, z_cab + cab_l], chassis, false);
    axle(m, kit, z0 + 0.4, hw, r, true);
    axle(m, kit, z_cab + cab_l - 0.75, hw, r, false);
    // fuel tank and steps
    m.bevel_box([hw - 0.6, 0.45, z0 + 1.3], [hw - 0.05, 1.05, z_cab - 0.1], 0.1, kit.color("estate.steel"), false);
    m.bevel_box([-hw, 1.0, z_cab], [hw, top, z_cab + cab_l], 0.14, cab, true);
    // windscreen and side windows
    let zf = z_cab + cab_l;
    m.cuboid([-hw + 0.15, top * 0.62, zf], [hw - 0.15, top * 0.9, zf + 0.02], glass, false);
    for s in [-1.0_f32, 1.0] {
        let x = s * (hw + 0.01);
        let (x0, x1) = if s > 0.0 { (x - 0.02, x) } else { (x, x + 0.02) };
        m.cuboid([x0, top * 0.62, zf - 0.95], [x1, top * 0.88, zf - 0.15], glass, false);
    }
    // grille, bumper and lamps
    m.cuboid([-hw + 0.3, 1.35, zf], [hw - 0.3, top * 0.55, zf + 0.03], kit.darker(cab, 1), false);
    m.bevel_box([-hw, 0.55, zf - 0.1], [hw, 1.15, zf + 0.12], 0.06, chassis, false);
    for s in [-1.0_f32, 1.0] {
        m.cuboid([s * (hw - 0.4) - 0.2, 0.8, zf + 0.12], [s * (hw - 0.4) + 0.2, 0.98, zf + 0.14], light, false);
    }
    // roof spoiler up towards the trailer's height
    let th = kit.num("estate.trailer_h");
    if th > top + 0.3 {
        let c = [0.0, top, z_cab + cab_l * 0.4];
        m.convex_quad([[-hw + 0.1, top, z_cab + 0.1], [hw - 0.1, top, z_cab + 0.1], [hw - 0.1, th - 0.1, z_cab + 0.25], [-hw + 0.1, th - 0.1, z_cab + 0.25]], c, cab);
        m.convex_quad([[-hw + 0.1, top, z_cab + cab_l - 0.4], [hw - 0.1, top, z_cab + cab_l - 0.4], [hw - 0.1, th - 0.1, z_cab + 0.25], [-hw + 0.1, th - 0.1, z_cab + 0.25]], c, cab);
        for s in [-1.0_f32, 1.0] {
            m.convex_tri([s * (hw - 0.1), top, z_cab + 0.1], [s * (hw - 0.1), top, z_cab + cab_l - 0.4], [s * (hw - 0.1), th - 0.1, z_cab + 0.25], c, cab);
        }
    }
}

fn truck_colours(kit: &Kit, rng: &mut Rng) -> (u8, u8, u8) {
    let paint = *rng.pick(kit.colors("estate.trailer"));
    let stripe = crate::building::pick_other(rng, kit.colors("hall.accent"), &[paint]);
    let cab = *rng.pick(kit.colors("estate.cab"));
    (paint, stripe, cab)
}

/// Semi-trailer truck (Sattelzug): trailer doors at z = 0, the tractor
/// towards +Z, `semi_len` long in all.
pub fn semi_truck(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "semi_truck", &[key]);
    let (paint, stripe, cab) = truck_colours(kit, &mut rng);
    trailer_body(kit, &mut m, paint, stripe, false);
    tractor(kit, &mut m, kit.num("estate.trailer_len"), cab, &mut rng);
    m
}

/// A trailer parked without its tractor, on its landing legs.
pub fn trailer(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "trailer", &[key]);
    let (paint, stripe, _) = truck_colours(kit, &mut rng);
    trailer_body(kit, &mut m, paint, stripe, true);
    m
}

/// Skeletal container chassis without its tractor, on its landing legs:
/// rear at z = 0, kingpin towards +Z. Two long beams with cross members and
/// twist locks carry one forty-foot or two twenty-foot containers, which
/// sit on `socket_container` (centre of the deck, pointing up).
pub fn container_chassis(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (hw, l, deck) = (kit.num("estate.trailer_w") / 2.0, kit.num("estate.chassis_len"), kit.num("estate.trailer_floor"));
    let (frame, lock) = (kit.color("estate.chassis"), kit.color("estate.steel"));
    let (beam, rail) = (0.28, 0.5);
    for s in [-1.0_f32, 1.0] {
        m.cuboid([s * rail - 0.09, deck - beam, 0.15], [s * rail + 0.09, deck, l - 0.15], frame, true);
    }
    // cross members: the end ones reach the corners and carry the twist locks
    let n = 7;
    for i in 0..n {
        let z = 0.1 + (l - 0.2) * i as f32 / (n - 1) as f32;
        let (reach, d) = if i == 0 || i == n - 1 || i == n / 2 { (hw, 0.1) } else { (rail + 0.09, 0.06) };
        m.cuboid([-reach, deck - 0.16, z - d], [reach, deck, z + d], frame, true);
        if reach == hw {
            for s in [-1.0_f32, 1.0] {
                m.cuboid([s * (hw - 0.09) - 0.07, deck, z - 0.07], [s * (hw - 0.09) + 0.07, deck + 0.05, z + 0.07], lock, false);
            }
        }
    }
    m.cuboid([-hw + 0.1, 0.45, -0.05], [hw - 0.1, 0.6, 0.1], frame, false);
    let r = kit.num("estate.wheel_r");
    for z in [1.1, 2.45, 3.8] {
        axle(&mut m, kit, z, hw - 0.05, r, true);
        m.cuboid([-hw + 0.5, r - 0.06, z - 0.06], [hw - 0.5, r + 0.06, z + 0.06], frame, false);
    }
    for s in [-1.0_f32, 1.0] {
        m.cuboid([s * rail - 0.06, 0.0, l - 3.3], [s * rail + 0.06, deck - beam, l - 3.18], frame, false);
        m.cuboid([s * rail - 0.18, 0.0, l - 3.4], [s * rail + 0.18, 0.05, l - 3.08], frame, false);
    }
    m.socket("socket_container", [0.0, deck + 0.05, l / 2.0], [0.0, 1.0, 0.0]);
    m
}

/// Rigid box truck (7.5 t) for small yards: box doors at z = 0, the cab
/// towards +Z, `box_truck_len` long.
pub fn box_truck(kit: &Kit, seed: u64, key: u64, total: f32) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "box_truck", &[key]);
    let (paint, stripe, cab) = truck_colours(kit, &mut rng);
    let w = 2.4;
    let hw = w / 2.0;
    // a short van has a lower box
    let (bl, bh) = (total - 2.2, (2.0 + total * 0.18).min(3.4));
    let chassis = kit.color("estate.chassis");
    m.bevel_box([-hw, 1.0, 0.0], [hw, bh, bl], 0.08, paint, true);
    for s in [-1.0_f32, 1.0] {
        let x = s * (hw + 0.005);
        let (x0, x1) = if s > 0.0 { (x - 0.01, x) } else { (x, x + 0.01) };
        m.cuboid([x0, 1.2, 0.4], [x1, 1.45, bl - 0.4], stripe, false);
    }
    m.cuboid([-hw + 0.05, 1.05, -0.03], [hw - 0.05, bh - 0.05, 0.0], kit.darker(paint, 1), false);
    m.cuboid([-0.5, 0.5, 0.1], [0.5, 1.0, total - 0.3], chassis, false);
    let r = kit.num("estate.wheel_r") * 0.9;
    axle(&mut m, kit, 1.4, hw - 0.05, r, true);
    axle(&mut m, kit, total - 1.0, hw - 0.05, r, false);
    let (z0, z1, top) = (bl + 0.1, total, 2.9_f32.min(bh - 0.1));
    m.bevel_box([-hw + 0.05, 0.9, z0], [hw - 0.05, top, z1], 0.14, cab, true);
    m.cuboid([-hw + 0.2, top * 0.6, z1], [hw - 0.2, top * 0.88, z1 + 0.02], kit.color("hall.glass"), false);
    m.bevel_box([-hw + 0.05, 0.5, z1 - 0.1], [hw - 0.05, 0.95, z1 + 0.1], 0.06, chassis, false);
    m
}

// ---------------------------------------------------------------- yard props

/// Steel cage box (Gitterbox, 1.24 by 0.835 by 0.97 m) with a few cartons
/// inside; `stack` boxes on top of each other.
pub fn cage_box(kit: &Kit, seed: u64, key: u64, stack: u8) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "cage_box", &[key]);
    let (w, d, h) = (1.24, 0.835, 0.97);
    let (hw, hd) = (w / 2.0, d / 2.0);
    let (steel, mesh, boxes) = (kit.color("estate.steel"), kit.darker(kit.color("estate.steel"), 1), kit.colors("hall.boxes"));
    for s in 0..stack.max(1) {
        let y = s as f32 * h;
        // feet and frame
        for (x, z) in [(-hw, -hd), (hw - 0.08, -hd), (hw - 0.08, hd - 0.08), (-hw, hd - 0.08)] {
            m.cuboid([x, y, z], [x + 0.08, y + h, z + 0.08], steel, false);
        }
        m.cuboid([-hw, y + 0.1, -hd], [hw, y + 0.16, hd], steel, false);
        m.cuboid([-hw, y + h - 0.05, -hd], [hw, y + h, hd], steel, false);
        // the mesh as darker panels just inside the frame
        m.cuboid([-hw + 0.03, y + 0.16, -hd + 0.03], [hw - 0.03, y + h - 0.05, hd - 0.03], mesh, false);
        // cartons showing above the rim on the top box
        if s + 1 == stack.max(1) && rng.chance(0.7) {
            let c = *rng.pick(boxes);
            m.cuboid([-hw + 0.1, y + h - 0.05, -hd + 0.1], [rng.range(-0.1, 0.3), y + h + 0.12, hd - 0.12], c, false);
        }
    }
    m
}

/// Waste compactor (Presscontainer): a long closed body on rails with the
/// press unit and its slanted hopper at +Z.
pub fn compactor(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "compactor", &[key]);
    let colour = *rng.pick(kit.colors("estate.skip"));
    let (steel, chassis) = (kit.color("estate.steel"), kit.color("estate.chassis"));
    let (w, l, h) = (2.4, kit.num("estate.compactor_len"), 2.3);
    let hw = w / 2.0;
    for s in [-0.8_f32, 0.8] {
        m.cuboid([s - 0.1, 0.0, 0.0], [s + 0.1, 0.22, l], chassis, false);
    }
    let body = l - 1.6;
    m.bevel_box([-hw, 0.22, 0.0], [hw, h, body], 0.12, colour, true);
    // ribs along the body
    for i in 1..5 {
        let z = body * i as f32 / 5.0;
        m.cuboid([-hw - 0.05, 0.3, z - 0.08], [hw + 0.05, h - 0.1, z + 0.08], kit.darker(colour, 1), false);
    }
    // press unit and hopper
    m.bevel_box([-hw + 0.1, 0.22, body], [hw - 0.1, 1.5, l], 0.08, steel, false);
    let c = [0.0, 1.2, body + 0.8];
    m.convex_quad([[-hw, 1.5, body], [hw, 1.5, body], [hw, 2.1, l + 0.2], [-hw, 2.1, l + 0.2]], c, colour);
    m.convex_quad([[-hw, 1.5, l], [hw, 1.5, l], [hw, 2.1, l + 0.2], [-hw, 2.1, l + 0.2]], c, colour);
    for s in [-1.0_f32, 1.0] {
        m.convex_tri([s * hw, 1.5, body], [s * hw, 1.5, l], [s * hw, 2.1, l + 0.2], c, colour);
    }
    m
}

/// Skip (Absetzmulde): tapered open box with rubble in it.
pub fn skip(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "skip", &[key]);
    let colour = *rng.pick(kit.colors("estate.skip"));
    let (bw, bl, tw, tl, h) = (1.6, 2.6, 1.8, 3.8, 1.4);
    let c = [0.0, h * 0.5, 0.0];
    let b = |x: f32, z: f32| -> V3 { [x * bw / 2.0, 0.0, z * bl / 2.0] };
    let t = |x: f32, z: f32| -> V3 { [x * tw / 2.0, h, z * tl / 2.0] };
    // sides, outside and in; the open top shows the floor and the rubble
    let inner = kit.darker(colour, 2);
    for q in [
        [b(-1.0, 1.0), b(1.0, 1.0), t(1.0, 1.0), t(-1.0, 1.0)],
        [b(1.0, -1.0), b(-1.0, -1.0), t(-1.0, -1.0), t(1.0, -1.0)],
        [b(1.0, 1.0), b(1.0, -1.0), t(1.0, -1.0), t(1.0, 1.0)],
        [b(-1.0, -1.0), b(-1.0, 1.0), t(-1.0, 1.0), t(-1.0, -1.0)],
    ] {
        m.convex_quad(q, c, colour);
        let mid = scale(add(add(q[0], q[1]), add(q[2], q[3])), 0.25);
        m.convex_quad(q, add(mid, scale(sub(mid, c), 5.0)), inner);
    }
    m.quad(b(-1.0, 1.0), b(1.0, 1.0), b(1.0, -1.0), b(-1.0, -1.0), inner);
    // lifting lugs and a rim
    let rim = kit.darker(colour, 1);
    let (rx, rz) = (tw / 2.0 + 0.05, tl / 2.0 + 0.05);
    for s in [-1.0_f32, 1.0] {
        m.cuboid([-rx, h - 0.12, s * rz - 0.08], [rx, h, s * rz + 0.08], rim, false);
        m.cuboid([s * rx - 0.08, h - 0.12, -rz], [s * rx + 0.08, h, rz], rim, false);
    }
    for s in [-1.0_f32, 1.0] {
        m.cuboid([s * (bw / 2.0 + 0.1) - 0.08, 0.6, -0.1], [s * (bw / 2.0 + 0.1) + 0.08, 0.9, 0.1], kit.color("estate.chassis"), false);
    }
    // rubble: a few lumps under the rim
    let lumps = kit.colors("estate.rubble");
    for _ in 0..3 {
        let p = [rng.range(-0.5, 0.5), h - 0.25, rng.range(-1.2, 1.2)];
        m.blob(p, [rng.range(0.3, 0.6), 0.25, rng.range(0.4, 0.8)], &mut rng.clone(), 0.08, *rng.pick(lumps));
    }
    m
}

/// A pallet stack group: `n` pallets side by side, some loaded.
fn pallet_group(kit: &Kit, seed: u64, key: u64, n: usize) -> Mesh {
    let mut m = Mesh::new();
    for i in 0..n {
        let p = pallet(kit, seed, key.wrapping_mul(16).wrapping_add(i as u64));
        m.extend_placed(&p, &Place::at([i as f32 * 1.3 - (n as f32 - 1.0) * 0.65, 0.0, 0.0]));
    }
    m
}

/// Storage silo on four legs: cylinder with a cone below and a cap, a
/// ladder up the side (+Z) and a pipe over the top.
pub fn silo(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "silo", &[key]);
    let r = kit.num("estate.silo_r") * rng.range(0.85, 1.15);
    let h = kit.num("estate.silo_h") * rng.range(0.8, 1.25);
    let body = *rng.pick(kit.colors("estate.silo"));
    let (steel, band) = (kit.color("estate.steel"), kit.darker(body, 1));
    let leg = 2.4;
    for (x, z) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
        let p = [x * r * 0.75, 0.0, z * r * 0.75];
        m.cuboid([p[0] - 0.1, 0.0, p[2] - 0.1], [p[0] + 0.1, leg + 0.6, p[2] + 0.1], steel, false);
    }
    m.cylinder([0.0, leg - 0.8, 0.0], 0.25, r, 1.4, 10, body, false);
    m.cylinder([0.0, leg + 0.6, 0.0], r, r, h, 10, body, false);
    for k in 1..3 {
        m.cylinder([0.0, leg + 0.6 + h * k as f32 / 3.0, 0.0], r + 0.04, r + 0.04, 0.18, 10, band, false);
    }
    m.cylinder([0.0, leg + 0.6 + h, 0.0], r, 0.35, r * 0.45, 10, body, true);
    // ladder and the filling pipe
    for s in [-0.25_f32, 0.25] {
        m.cuboid([s - 0.03, leg, r + 0.1], [s + 0.03, leg + 0.6 + h + 0.4, r + 0.16], steel, false);
    }
    m.beam([0.0, leg + 0.6 + h + r * 0.45, 0.0], [0.0, leg + 0.6 + h + r * 0.45 + 0.6, 0.0], 0.15, steel);
    m.socket("socket_top", [0.0, leg + 0.6 + h + r * 0.45, 0.0], [0.0, 1.0, 0.0]);
    m
}

// ---------------------------------------------------------------- roof

/// Rows of solar panels on a flat roof area `w` by `d` (centred, y = 0 the
/// roof surface): modules tilted to +Z on low racks, rows `estate.solar_row`
/// apart.
pub fn solar_rows(kit: &Kit, w: f32, d: f32) -> Mesh {
    let mut m = Mesh::new();
    let (panel, frame) = (kit.color("estate.solar"), kit.color("estate.steel"));
    let pitch = kit.num("estate.solar_row");
    let depth = pitch * 0.6;
    let rows = ((d / pitch).floor() as usize).min(10);
    let rise = depth * 0.3;
    let cols = ((w / 2.0).floor() as usize).clamp(1, 12);
    let module = w / cols as f32;
    let x0 = -(cols as f32) * module / 2.0;
    for r in 0..rows {
        let z0 = -d / 2.0 + pitch * r as f32 + (pitch - depth) / 2.0;
        for c in 0..cols {
            let (a, b) = (x0 + module * c as f32 + 0.05, x0 + module * (c as f32 + 1.0) - 0.05);
            let center = [(a + b) / 2.0, -1.0, z0 + depth / 2.0];
            m.convex_quad([[a, 0.25 + rise, z0], [b, 0.25 + rise, z0], [b, 0.25, z0 + depth], [a, 0.25, z0 + depth]], center, panel);
        }
        m.cuboid([x0, 0.0, z0 + 0.1], [-x0, 0.25 + rise, z0 + 0.2], frame, false);
        m.cuboid([x0, 0.0, z0 + depth - 0.2], [-x0, 0.25, z0 + depth - 0.1], frame, false);
    }
    m
}

/// Round extraction fan for a hall roof, on a square curb.
pub fn roof_fan(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let steel = kit.color("estate.steel");
    m.cuboid([-0.7, 0.0, -0.7], [0.7, 0.3, 0.7], kit.darker(steel, 1), false);
    m.cylinder([0.0, 0.3, 0.0], 0.55, 0.55, 0.55, 8, steel, false);
    m.cylinder([0.0, 0.85, 0.0], 0.75, 0.3, 0.25, 8, steel, true);
    m
}

// ---------------------------------------------------------------- yard layout

/// What lies before the yard wall of a hall, in the frame of that wall:
/// x along the wall (as the hall's `socket_dock_<i>` give it), the wall at
/// z = 0 and the yard towards +Z, `depth` deep, from `x0` to `x1`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct YardPlan {
    pub x0: f32,
    pub x1: f32,
    pub depth: f32,
    /// Loading docks: x of the gate and how far before the wall a truck's
    /// doors stand (the ramp's reach or the dock shelter).
    pub docks: Vec<(f32, f32)>,
    /// Drive-in gates at ground level: x and width.
    pub gates: Vec<(f32, f32)>,
    /// Stretches (x0, z0, x1, z1) kept free: the drive, a car park.
    pub keep_free: Vec<[f32; 4]>,
    /// Where the drive from the street comes into the yard: x and width.
    /// The way from it to every dock and gate stays clear to turn in.
    pub entry: Option<(f32, f32)>,
    /// A factory: silos at one end of the wall.
    pub factory: bool,
    /// How busy the yard is, 0 to 1 (more trucks and stock).
    pub busy: f32,
    pub key: u64,
}

/// What [`yard`] put down, for the self-checks of the town view.
#[derive(Default)]
pub struct YardLayout {
    pub mesh: Mesh,
    pub trucks: usize,
    pub trailers: usize,
    pub props: usize,
    /// Ground every piece takes (x0, z0, x1, z1), in the frame of the plan.
    pub taken: Vec<[f32; 4]>,
}

impl YardLayout {
    fn free(&self, r: [f32; 4], keep: &[[f32; 4]]) -> bool {
        let clear = |t: &[f32; 4]| r[2] <= t[0] || r[0] >= t[2] || r[3] <= t[1] || r[1] >= t[3];
        self.taken.iter().all(clear) && keep.iter().all(clear)
    }
}

/// Lays out a loading yard: trucks backed up to some docks (a semi where
/// the yard is deep enough, else a box truck), a lane in front of the
/// docks kept clear, and along the far edge parked trailers, containers,
/// a compactor, skips, cage boxes and pallets; silos at a factory's wall.
pub fn yard(kit: &Kit, seed: u64, plan: &YardPlan) -> YardLayout {
    let mut out = YardLayout::default();
    let mut rng = Rng::for_object(seed, "estate_yard", &[plan.key]);
    let (x0, x1, depth) = (plan.x0, plan.x1, plan.depth);
    if x1 - x0 < 3.0 || depth < 3.0 {
        return out;
    }
    let inside = |r: [f32; 4]| r[0] >= x0 - 1e-3 && r[2] <= x1 + 1e-3 && r[1] >= -1e-3 && r[3] <= depth + 1e-3;
    let semi = kit.num("estate.trailer_len") + kit.num("estate.cab_len") + 1.0;
    let rigid = kit.num("estate.box_truck_len");
    let van = kit.num("estate.van_len");
    // a vehicle only where the yard is deep enough to turn and back up
    // (Keith, 08.12.2026)
    let apron = |len: f32| {
        if len >= semi {
            kit.num("estate.apron_semi")
        } else if len >= rigid {
            kit.num("estate.apron_lorry")
        } else {
            kit.num("estate.apron_van")
        }
    };
    let tw = kit.num("estate.trailer_w") / 2.0 + 0.1;
    let busy = plan.busy.clamp(0.0, 1.0);
    let mut key = plan.key.wrapping_mul(97);
    let mut next = || {
        key = key.wrapping_add(1);
        key
    };
    // trucks at the docks, doors to the gate
    let mut lane_from = 0.0_f32;
    // one truck at least in a yard with docks, the others by chance
    let first = if plan.docks.is_empty() || busy < 0.2 { usize::MAX } else { rng.below(plan.docks.len()) };
    for (i, &(x, reach)) in plan.docks.iter().enumerate() {
        lane_from = lane_from.max(reach);
        let room = depth - reach - 0.3;
        let (mesh, l) = if room >= semi && depth >= apron(semi) {
            (semi_truck(kit, seed, next()), semi)
        } else if room >= rigid && depth >= apron(rigid) {
            (box_truck(kit, seed, next(), rigid), rigid)
        } else if room >= van && depth >= apron(van) {
            (box_truck(kit, seed, next(), van), van)
        } else {
            continue;
        };
        if !rng.chance(0.25 + 0.5 * busy) && i != first {
            continue;
        }
        let r = [x - tw, reach, x + tw, reach + l];
        if !inside(r) || !out.free(r, &plan.keep_free) {
            continue;
        }
        out.mesh.extend_placed(&mesh, &Place::at([x, 0.0, reach]));
        out.taken.push(r);
        out.trucks += 1;
    }
    // a yard without docks: a van or lorry loading at a gate
    if plan.docks.is_empty() && !plan.gates.is_empty() && rng.chance(0.4 + 0.5 * busy) {
        let (x, _) = plan.gates[rng.below(plan.gates.len())];
        let room = depth - 0.6;
        let l = if depth >= apron(rigid) { rigid } else { van };
        let r = [x - tw, 0.3, x + tw, 0.3 + l];
        if room >= l && depth >= apron(l) && inside(r) && out.free(r, &plan.keep_free) {
            out.mesh.extend_placed(&box_truck(kit, seed, next(), l), &Place::at([x, 0.0, 0.3]));
            out.taken.push(r);
            out.trucks += 1;
        }
    }
    // before every dock and gate the yard stays clear for trucks to turn
    let lane = if plan.docks.is_empty() { 8.0 } else { semi.min(depth * 0.7) };
    let mut keep = plan.keep_free.clone();
    for &(x, w) in &plan.gates {
        keep.push([x - w / 2.0 - 0.5, 0.0, x + w / 2.0 + 0.5, lane.min(depth)]);
    }
    for &(x, reach) in &plan.docks {
        keep.push([x - tw - 0.5, 0.0, x + tw + 0.5, (reach + semi).min(depth)]);
    }
    // and from the drive to every dock and gate the yard stays clear to
    // turn in, as deep as the largest vehicle needs
    let reach: Vec<f32> = plan.docks.iter().map(|d| d.0).chain(plan.gates.iter().map(|g| g.0)).collect();
    if !reach.is_empty() {
        let need = [semi, rigid, van].into_iter().map(apron).find(|&a| a <= depth).unwrap_or(depth);
        let need = if plan.docks.is_empty() { need.min(apron(van)) } else { need };
        let m = tw + 2.0;
        let (mut lo, mut hi) = reach.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &x| (lo.min(x - m), hi.max(x + m)));
        if let Some((x, w)) = plan.entry {
            (lo, hi) = (lo.min(x - w / 2.0), hi.max(x + w / 2.0));
        }
        keep.push([lo, 0.0, hi, need.min(depth)]);
    }
    let keep = keep;
    // silos at the end of a factory's wall
    if plan.factory {
        let n = 1 + rng.below(3);
        let r = kit.num("estate.silo_r") * 1.2 + 0.3;
        let end = if rng.chance(0.5) { x1 - r - 0.3 } else { x0 + r + 0.3 };
        let step = if end > (x0 + x1) / 2.0 { -2.0 * r } else { 2.0 * r };
        for i in 0..n {
            let x = end + step * i as f32;
            let rect = [x - r, 0.3, x + r, 0.3 + 2.0 * r];
            if inside(rect) && out.free(rect, &keep) {
                out.mesh.extend_placed(&silo(kit, seed, next()), &Place::at([x, 0.0, 0.3 + r]));
                out.taken.push(rect);
                out.props += 1;
            }
        }
    }
    // along the far edge: what an estate keeps outside
    #[derive(Clone, Copy)]
    enum Thing {
        Trailer,
        Container,
        Compactor,
        Skip,
        Cages,
        Pallets,
    }
    let far = depth - 0.6;
    let mut x = x0 + 0.6;
    let mut tries = 0;
    while x < x1 - 1.0 && tries < 40 {
        tries += 1;
        let pick = [
            (Thing::Trailer, 2.0 * busy + if plan.docks.is_empty() { 0.0 } else { 1.0 }),
            (Thing::Container, 1.5),
            (Thing::Compactor, 0.8),
            (Thing::Skip, 1.0),
            (Thing::Cages, 1.5),
            (Thing::Pallets, 2.0),
        ];
        let total: f32 = pick.iter().map(|p| p.1).sum();
        let mut roll = rng.range(0.0, total);
        let mut thing = Thing::Pallets;
        for (t, w) in pick {
            if roll < w {
                thing = t;
                break;
            }
            roll -= w;
        }
        // (width along the edge, depth from the edge, mesh, turn)
        let (w, d, mesh, turn) = match thing {
            // trailers stand nose to the fence, doors to the yard
            Thing::Trailer => (kit.num("estate.trailer_w") + 0.6, kit.num("estate.trailer_len"), trailer(kit, seed, next()), PI),
            Thing::Container => {
                let [cw, _, cl] = ContainerSize::Ft20.size(kit);
                let mut m = container(kit, seed, ContainerSize::Ft20, None, next());
                if rng.chance(0.3 * busy + 0.1) {
                    let top = container(kit, seed, ContainerSize::Ft20, None, next());
                    m.extend_placed(&top, &Place::at([0.0, kit.num("container.height"), 0.0]));
                }
                (cl + 0.4, cw + 0.4, m, FRAC_PI_2)
            }
            Thing::Compactor => (2.8, kit.num("estate.compactor_len") + 0.6, compactor(kit, seed, next()), 0.0),
            Thing::Skip => (2.3, 4.2, skip(kit, seed, next()), 0.0),
            Thing::Cages => {
                let n = 2 + rng.below(3);
                let mut m = Mesh::new();
                for i in 0..n {
                    let stack = 1 + rng.below(3) as u8;
                    m.extend_placed(&cage_box(kit, seed, next(), stack), &Place::at([i as f32 * 1.3 - (n as f32 - 1.0) * 0.65, 0.0, 0.0]));
                }
                (n as f32 * 1.3 + 0.3, 1.2, m, PI)
            }
            Thing::Pallets => {
                let n = 2 + rng.below(3);
                (n as f32 * 1.3 + 0.3, 1.2, pallet_group(kit, seed, next(), n), PI)
            }
        };
        // `w` runs along the edge (x), `d` into the yard (-z from the edge)
        let rect = [x, far - d, x + w, far];
        if rect[1] < lane_from.max(0.3) || !inside(rect) {
            x += 1.0;
            continue;
        }
        if !out.free(rect, &keep) {
            x += 1.0;
            continue;
        }
        let centre = [(rect[0] + rect[2]) / 2.0, 0.0, (rect[1] + rect[3]) / 2.0];
        // pieces are built along z (trailer, compactor, skip) or x (groups)
        let at = match thing {
            Thing::Trailer => Place::at([centre[0], 0.0, far]).yaw(turn),
            Thing::Compactor | Thing::Skip => Place::at([centre[0], 0.0, rect[1] + if matches!(thing, Thing::Skip) { d / 2.0 } else { 0.3 }]).yaw(turn),
            _ => Place::at(centre).yaw(turn),
        };
        out.mesh.extend_placed(&mesh, &at);
        out.taken.push(rect);
        if matches!(thing, Thing::Trailer) {
            out.trailers += 1;
        } else {
            out.props += 1;
        }
        x = rect[2] + rng.range(0.4, 1.6) + (1.0 - busy) * rng.range(0.0, 4.0);
    }
    // a lamp mast at the yard's corners
    let mast = lamp(kit, seed, plan.key);
    for cx in [x0 + 0.5, x1 - 0.5] {
        let r = [cx - 0.3, far - 0.3, cx + 0.3, far + 0.3];
        if inside([r[0].max(x0), r[1], r[2].min(x1), r[3].min(depth)]) && out.free(r, &keep) {
            out.mesh.extend_placed(&mast, &Place::at([cx, 0.0, far + 0.2]));
            out.taken.push(r);
        }
    }
    out
}

