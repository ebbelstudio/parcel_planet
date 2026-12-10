//! Street furniture of a busy shopping street, front +Z, pivot bottom centre:
//! parcel locker, café table and chair, pavement sign, potted shrub, bicycle
//! and the old-town lantern. Sizes and colours are data (`streetkit.*` in
//! `procgen.ron`); benches, bins, bollards, tree grates and bike racks are
//! in [`crate::town`].

use crate::kit::Kit;
use crate::mesh::{Mesh, V3};
use crate::rng::Rng;

/// Parcel locker: `columns` locker columns side by side along X, the middle
/// one the console with the screen, under one roof slab on a plinth.
pub fn parcel_locker(kit: &Kit, columns: usize) -> Mesh {
    let mut m = Mesh::new();
    let n = columns.max(2);
    let (cw, h, d) = (kit.num("streetkit.locker_column"), kit.num("streetkit.locker_height"), kit.num("streetkit.locker_depth"));
    let (frame, plinth) = (kit.color("streetkit.locker_frame"), kit.color("streetkit.locker_plinth"));
    let (w, gap, foot, roof) = (cw * n as f32, 0.03, 0.12, 0.1);
    let (x0, zf) = (-w / 2.0, d / 2.0);
    m.cuboid([x0 - 0.04, 0.0, -zf - 0.04], [x0 + w + 0.04, foot, zf + 0.04], plinth, false);
    m.cuboid([x0, foot, -zf], [x0 + w, h - roof, zf], frame, false);
    m.cuboid([x0 - 0.06, h - roof, -zf - 0.04], [x0 + w + 0.06, h, zf + 0.12], kit.color("streetkit.locker_roof"), false);
    // door rows per column: a few layouts so the grid of doors reads at a glance
    let (bottom, top) = (foot + gap, h - roof - gap);
    for c in 0..n {
        let (a, b) = (x0 + cw * c as f32 + gap / 2.0, x0 + cw * (c + 1) as f32 - gap / 2.0);
        locker_column(&mut m, kit, [a, b], [bottom, top], zf, c == n / 2, c);
    }
    m
}

/// One locker column as a part of its own for the grid editor: `console`
/// makes it the column with screen and pick-up slot, `layout` picks the
/// door sizes. Modules side by side read as one parcel locker.
pub fn locker_module(kit: &Kit, console: bool, layout: usize) -> Mesh {
    let mut m = Mesh::new();
    let (cw, h, d) = (kit.num("streetkit.locker_column"), kit.num("streetkit.locker_height"), kit.num("streetkit.locker_depth"));
    let (gap, foot, roof, zf) = (0.03, 0.12, 0.1, d / 2.0);
    m.cuboid([-cw / 2.0, 0.0, -zf - 0.04], [cw / 2.0, foot, zf + 0.04], kit.color("streetkit.locker_plinth"), false);
    m.cuboid([-cw / 2.0, foot, -zf], [cw / 2.0, h - roof, zf], kit.color("streetkit.locker_frame"), false);
    m.cuboid([-cw / 2.0, h - roof, -zf - 0.04], [cw / 2.0, h, zf + 0.12], kit.color("streetkit.locker_roof"), false);
    locker_column(&mut m, kit, [-cw / 2.0 + gap / 2.0, cw / 2.0 - gap / 2.0], [foot + gap, h - roof - gap], zf, console, layout);
    m
}

/// The front of one locker column between x `a..b` and y `bottom..top` on the plane z = `zf`.
fn locker_column(m: &mut Mesh, kit: &Kit, [a, b]: [f32; 2], [bottom, top]: [f32; 2], zf: f32, console: bool, layout: usize) {
    let gap = 0.03;
    if console {
        // plain panel with screen, keypad and the pick-up slot
        let (panel, screen) = (kit.color("streetkit.locker_console"), kit.color("streetkit.screen"));
        m.cuboid([a, bottom, zf], [b, top, zf + 0.02], panel, false);
        let (sx, sy) = ((b - a) * 0.16, bottom + (top - bottom) * 0.58);
        m.cuboid([a + sx, sy, zf + 0.02], [b - sx, sy + (b - a) * 0.5, zf + 0.035], screen, false);
        m.cuboid([a + sx * 1.6, sy - 0.22, zf + 0.02], [b - sx * 1.6, sy - 0.08, zf + 0.035], kit.color("streetkit.locker_frame"), false);
        return;
    }
    // door rows: a few layouts so the grid of doors reads at a glance
    let layouts: [&[f32]; 3] = [&[2.0, 1.0, 1.0, 1.0, 2.0], &[1.0, 1.0, 2.0, 1.0, 1.0, 1.0], &[3.0, 2.0, 2.0]];
    let rows = layouts[layout % layouts.len()];
    let unit = (top - bottom) / rows.iter().sum::<f32>();
    let mut y = bottom;
    for r in rows {
        m.cuboid([a, y + gap / 2.0, zf], [b, y + r * unit - gap / 2.0, zf + 0.02], kit.color("streetkit.locker"), false);
        y += r * unit;
    }
}

/// Bicycle stand: a row of steel hoops across the pavement, the bikes lean along Z.
pub fn bike_rack(kit: &Kit, hoops: usize) -> Mesh {
    let mut m = Mesh::new();
    let (w, h, step) = (kit.num("streetkit.rack_width"), kit.num("streetkit.rack_height"), kit.num("streetkit.rack_spacing"));
    let (metal, t) = (kit.color("streetkit.bike_metal"), 0.05);
    let n = hoops.max(1);
    for i in 0..n {
        let x = (i as f32 - (n - 1) as f32 / 2.0) * step;
        let (a, b) = (-w / 2.0, w / 2.0);
        m.cuboid([x - t / 2.0, 0.0, a], [x + t / 2.0, h - t, a + t], metal, false);
        m.cuboid([x - t / 2.0, 0.0, b - t], [x + t / 2.0, h - t, b], metal, false);
        m.cuboid([x - t / 2.0, h - t, a], [x + t / 2.0, h, b], metal, false);
    }
    m
}

/// Round café table: a thin top on a slim leg with a flat foot.
pub fn cafe_table(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (r, h) = (kit.num("streetkit.table_radius"), kit.num("streetkit.table_height"));
    let (wood, leg) = (kit.color("streetkit.cafe_wood"), kit.color("streetkit.cafe_leg"));
    let (top, post) = (0.05, 0.05);
    // cross foot, sturdy pedestal and a collar under the top
    for yaw in [0.0f32, std::f32::consts::FRAC_PI_2] {
        let e = meshkit::mesh::rot_y([r * 0.75, 0.03, 0.0], yaw);
        m.beam_wh([-e[0], 0.03, -e[2]], e, 0.09, 0.06, leg);
    }
    m.cylinder([0.0, 0.06, 0.0], post * 1.3, post, 0.08, 6, leg, false);
    m.cylinder([0.0, 0.14, 0.0], post, post, h - top - 0.2, 6, leg, false);
    m.cylinder([0.0, h - top - 0.06, 0.0], post, r * 0.4, 0.06, 6, leg, false);
    m.cylinder([0.0, h - top, 0.0], r, r, top, 10, wood, true);
    // underside of the top, seen from the street below a terrace
    m.cylinder([0.0, h - top, 0.0], r * 0.3, r, 0.0, 10, wood, false);
    m
}

/// The café table laid for guests: plates and cups on the top; `key` picks the places.
pub fn cafe_table_laid(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = cafe_table(kit);
    let mut rng = Rng::for_object(seed, "cafe_table", &[key]);
    let (r, h) = (kit.num("streetkit.table_radius"), kit.num("streetkit.table_height"));
    let (china, drink) = (kit.color("streetkit.china"), kit.color("streetkit.cafe_wood"));
    let turn = rng.range(0.0, std::f32::consts::TAU);
    let places = 2 + (key % 2) as usize;
    for i in 0..places {
        let a = turn + std::f32::consts::TAU * i as f32 / places as f32;
        let (x, z) = (a.cos() * r * 0.55, a.sin() * r * 0.55);
        m.cylinder([x, h, z], 0.085, 0.1, 0.012, 7, china, true);
        // cup beside the plate, the coffee dark inside
        let (cx, cz) = ((a + 0.9).cos() * r * 0.5, (a + 0.9).sin() * r * 0.5);
        m.cylinder([cx, h, cz], 0.03, 0.04, 0.06, 6, china, false);
        m.cylinder([cx, h + 0.045, cz], 0.036, 0.036, 0.005, 6, drink, true);
    }
    m
}

/// Café chair with thin legs and a slatted back, the sitter looks towards +Z.
pub fn cafe_chair(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (s, seat) = (kit.num("streetkit.chair_size") / 2.0, kit.num("streetkit.chair_seat"));
    let (wood, dark) = (kit.color("streetkit.cafe_wood"), kit.color("streetkit.cafe_leg"));
    let (back, leg, board) = (seat + s * 1.9, 0.05, 0.045);
    for x in [-s * 0.86, s * 0.86] {
        m.beam([x, 0.0, s * 0.83], [x, seat - board, s * 0.83], leg, dark);
        // the rear leg runs on as the post of the back, leaning out a little
        m.beam([x, 0.0, -s * 0.85], [x, seat, -s * 0.85], leg, dark);
        m.beam([x, seat, -s * 0.85], [x, back, -s * 1.08], leg, dark);
    }
    m.cuboid([-s, seat - board, -s * 0.9], [s, seat, s], wood, true);
    // rungs of the back and a wide top rail
    for (k, half) in [(0.4f32, 0.03f32), (0.66, 0.03), (0.95, 0.05)] {
        let (y, z) = (seat + (back - seat) * k, -s * (0.85 + 0.23 * k));
        m.cuboid([-s * 0.86, y - half, z - 0.015], [s * 0.86, y + half, z + 0.015], wood, true);
    }
    m
}

/// Pavement sign: two framed boards on short legs leaning against each other, the faces to ±Z.
pub fn a_board(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (w, h) = (kit.num("streetkit.board_width") / 2.0, kit.num("streetkit.board_height"));
    let (frame, face) = (kit.color("streetkit.board_frame"), kit.color("streetkit.board_face"));
    let (spread, lift) = (h * 0.28, 0.14);
    for side in [-1.0f32, 1.0] {
        let (foot, t) = (side * spread, 0.025);
        let p = |x: f32, k: f32, out: f32| -> V3 { [x, h * k, foot * (1.0 - k) + side * out] };
        // legs carry the board clear of the ground, the dark face sits in a narrow frame
        for x in [-w + 0.02, w - 0.02] {
            m.beam(p(x, 0.02, 0.0), p(x, lift, 0.0), 0.03, frame);
            m.cuboid([x - 0.02, 0.0, foot - 0.02], [x + 0.02, 0.03, foot + 0.02], frame, false);
        }
        m.convex_quad([p(-w, lift, 0.0), p(w, lift, 0.0), p(w, 1.0, 0.0), p(-w, 1.0, 0.0)], [0.0, h / 2.0, 0.0], frame);
        m.convex_quad([p(-w, lift, -t), p(w, lift, -t), p(w, 1.0, -t), p(-w, 1.0, -t)], [0.0, h / 2.0, side * 9.0], frame);
        let i = w - 0.04;
        m.convex_quad([p(-i, lift + 0.05, 0.008), p(i, lift + 0.05, 0.008), p(i, 0.95, 0.008), p(-i, 0.95, 0.008)], [0.0, h / 2.0, 0.0], face);
    }
    m.beam([-w, h - 0.0175, 0.0], [w, h - 0.0175, 0.0], 0.035, frame);
    m
}

/// Potted shrub beside a shop door: a clipped ball of green in a clay pot with a rim.
pub fn pot_plant(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "pot_plant", &[key]);
    let (r, h) = (kit.num("streetkit.pot_radius"), kit.num("streetkit.pot_height"));
    let pot = kit.color("streetkit.pot");
    m.cylinder([0.0; 3], r * 0.72, r * 0.95, h - 0.06, 8, pot, false);
    m.cylinder([0.0, h - 0.06, 0.0], r * 1.06, r * 1.06, 0.06, 8, pot, false);
    m.cylinder([0.0, h - 0.06, 0.0], r * 0.95, r * 1.06, 0.0, 8, pot, false);
    m.cylinder([0.0, h - 0.03, 0.0], r * 0.95, r * 0.95, 0.01, 8, kit.color("streetkit.pot_soil"), true);
    let ball = r * rng.range(1.2, 1.4);
    let green = *rng.pick(kit.colors("streetkit.pot_greens"));
    m.cylinder([0.0, h - 0.02, 0.0], 0.03, 0.03, ball * 0.45, 5, kit.color("streetkit.cafe_wood"), false);
    m.blob([0.0, h + ball * 1.05, 0.0], [ball, ball * rng.range(0.95, 1.1), ball], &mut rng, 0.06, green);
    m
}

/// Ring of `sides` beams in the plane x = `x` (a wheel seen from the side).
fn wheel(m: &mut Mesh, x: f32, y: f32, z: f32, r: f32, t: f32, sides: usize, color: u8) {
    let at = |i: usize| {
        let a = std::f32::consts::TAU * i as f32 / sides as f32;
        [x, y + r * a.sin(), z + r * a.cos()]
    };
    for i in 0..sides {
        m.beam(at(i), at((i + 1) % sides), t, color);
    }
}

/// Parked bicycle with thin tubes, front wheel towards +Z; `key` picks the frame colour.
pub fn bicycle(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "bicycle", &[key]);
    let (r, base) = (kit.num("streetkit.bike_wheel"), kit.num("streetkit.bike_wheelbase") / 2.0);
    let (tyre, metal) = (kit.color("streetkit.bike_tyre"), kit.color("streetkit.bike_metal"));
    let frame = *rng.pick(kit.colors("streetkit.bike_frames"));
    for z in [-base, base] {
        wheel(&mut m, 0.0, r, z, r - 0.015, 0.03, 12, tyre);
        m.beam([-0.04, r, z], [0.04, r, z], 0.035, metal);
    }
    let t = 0.026;
    let (rear, front, crank) = ([0.0, r, -base], [0.0, r, base], [0.0, r * 0.85, -base * 0.08]);
    let (seat, head, neck) = ([0.0, r * 2.3, -base * 0.36], [0.0, r * 2.45, base * 0.58], [0.0, r * 2.0, base * 0.66]);
    // rear triangle, main triangle, fork
    m.beam(rear, crank, t, frame);
    m.beam(rear, seat, t, frame);
    m.beam(crank, seat, t, frame);
    m.beam(seat, head, t, frame);
    m.beam(crank, neck, t, frame);
    m.beam(neck, [0.0, r * 2.85, base * 0.52], t, frame);
    m.beam(neck, front, t, metal);
    // seat post and saddle, handlebar with grips, chain ring with pedals, carrier
    m.beam(seat, [0.0, r * 2.75, -base * 0.42], t * 0.8, metal);
    m.cuboid([-0.05, r * 2.75, -base * 0.42 - 0.13], [0.05, r * 2.75 + 0.04, -base * 0.42 + 0.1], tyre, true);
    let bar = [0.0, r * 2.85, base * 0.52];
    m.beam([-0.22, bar[1], bar[2]], [0.22, bar[1], bar[2]], t * 0.8, metal);
    for x in [-0.22f32, 0.22] {
        m.beam([x, bar[1], bar[2]], [x, bar[1], bar[2] - 0.09], t, tyre);
    }
    wheel(&mut m, 0.03, crank[1], crank[2], 0.085, 0.018, 6, metal);
    m.beam([-0.09, crank[1] - 0.12, crank[2] + 0.06], [0.09, crank[1] + 0.12, crank[2] - 0.06], t * 0.7, tyre);
    m.cuboid([-0.06, r * 2.08, -base - 0.1], [0.06, r * 2.08 + 0.015, -base * 0.4], metal, true);
    m.beam([0.0, r * 2.08, -base - 0.05], rear, t * 0.6, metal);
    m
}

/// Classic street lantern: a slim dark post on a plinth with a base ring,
/// a glass body widening upwards and a small roof with a finial.
pub fn post_lantern(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (h, r) = (kit.num("streetkit.lantern_height"), kit.num("streetkit.lantern_post_radius"));
    let (post, light) = (kit.color("streetkit.lantern_post"), kit.color("streetkit.lantern_light"));
    let foot = post_foot(&mut m, r, post);
    m.cylinder([0.0, foot, 0.0], r * 1.1, r * 0.85, h - 0.12 - foot, 6, post, false);
    // collar and cradle under the lamp
    m.cylinder([0.0, h - 0.12, 0.0], r * 1.7, r * 1.7, 0.03, 6, post, true);
    m.cylinder([0.0, h - 0.09, 0.0], r * 0.9, r * 2.4, 0.09, 6, post, true);
    // glass body, narrow below and wide under the hat
    let (g0, g1, gh) = (r * 2.2, r * 3.6, 0.46);
    m.cylinder([0.0, h, 0.0], g0, g1, gh, 6, light, false);
    // the wide six-sided hat with its finial
    let brim = g1 * 1.3;
    m.cylinder([0.0, h + gh, 0.0], brim, brim, 0.03, 6, post, true);
    m.cylinder([0.0, h + gh, 0.0], g1 * 0.6, brim, 0.0, 6, post, false);
    m.cylinder([0.0, h + gh + 0.03, 0.0], brim, r * 1.1, 0.24, 6, post, true);
    m.cylinder([0.0, h + gh + 0.27, 0.0], r * 0.5, r * 0.2, 0.1, 4, post, true);
    m.socket("socket_light", [0.0, h + gh * 0.5, 0.0], [0.0, -1.0, 0.0]);
    m
}

/// The flared base in two steps that the lantern and the arc lamp stand on;
/// returns the height where the shaft starts.
fn post_foot(m: &mut Mesh, r: f32, post: u8) -> f32 {
    m.cylinder([0.0; 3], r * 3.2, r * 2.8, 0.1, 8, post, true);
    m.cylinder([0.0, 0.1, 0.0], r * 2.4, r * 2.0, 0.42, 6, post, false);
    m.cylinder([0.0, 0.52, 0.0], r * 2.4, r * 2.4, 0.05, 8, post, true);
    m.cylinder([0.0, 0.57, 0.0], r * 1.8, r * 1.4, 0.26, 6, post, false);
    m.cylinder([0.0, 0.83, 0.0], r * 1.7, r * 1.7, 0.04, 8, post, true);
    0.87
}

/// Tall arc lamp beside the tram track: a sturdy mast on the flared base,
/// a level arm over the street towards +X and a flat lamp head at its end.
pub fn arc_lamp(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (h, reach, r) = (kit.num("streetkit.arc_height"), kit.num("streetkit.arc_reach"), kit.num("streetkit.lantern_post_radius"));
    let (post, light) = (kit.color("streetkit.lantern_post"), kit.color("streetkit.lantern_light"));
    let foot = post_foot(&mut m, r * 1.5, post);
    let arm = h - 0.08;
    m.cylinder([0.0, foot, 0.0], r * 1.7, r * 1.3, arm - foot, 6, post, true);
    // level arm with a short brace in the corner
    m.beam_wh([-r, arm, 0.0], [reach - 0.6, arm, 0.0], 0.11, 0.11, post);
    m.beam([0.0, arm - 0.55, 0.0], [0.55, arm, 0.0], 0.07, post);
    // flat head, bright below
    m.bevel_box([reach - 0.8, arm - 0.08, -0.2], [reach, arm + 0.08, 0.2], 0.03, post, false);
    m.cuboid([reach - 0.74, arm - 0.11, -0.16], [reach - 0.06, arm - 0.08, 0.16], light, true);
    m.socket("socket_light", [reach - 0.4, arm - 0.11, 0.0], [0.0, -1.0, 0.0]);
    m
}

/// Inner sidewalk corner, the counterpart of [`crate::paving::kerb_corner`]
/// for the back corners of a parking bay: the two kerb lines meet at the
/// origin and the road lies towards -X and -Z. The piece fills the corner
/// between the origin and the kerb, which sweeps round with `radius` from
/// (-radius, 0) to (0, -radius). The top lies at `road.curb_height`.
pub fn kerb_corner_inner(kit: &Kit, radius: f32) -> Mesh {
    let mut m = Mesh::new();
    let (h, cw) = (kit.num("road.curb_height"), kit.num("road.curb_width"));
    let (walk, kerb) = (kit.color("road.sidewalk"), kit.color("road.curb"));
    let n = kit.num("paving.corner_segments").max(2.0) as usize;
    let arc = |rr: f32, k: usize| {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / n as f32;
        [(-radius + rr * a.sin()).min(0.0), (-radius + rr * a.cos()).min(0.0)]
    };
    let p = |q: [f32; 2], y: f32| [q[0], y, q[1]];
    let below = [0.0, h - 1.0, 0.0];
    for k in 0..n {
        let (a0, a1, b0, b1) = (arc(radius, k), arc(radius, k + 1), arc(radius + cw, k), arc(radius + cw, k + 1));
        m.convex_quad([p(a0, h), p(a1, h), p(b1, h), p(b0, h)], below, kerb);
        m.quad(p(a1, h), p(a0, h), p(a0, 0.0), p(a1, 0.0), kerb);
        m.convex_tri(p([0.0, 0.0], h), p(b0, h), p(b1, h), below, walk);
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn street_pieces_have_their_data_sizes_and_stand_on_the_ground() {
        let kit = Kit::load_default().expect("kit");
        let size = |m: &Mesh| {
            let b = m.bounds().expect("not empty");
            assert!(b.min[1].abs() < 1e-3, "stands on the ground: {:?}", b.min);
            b.size()
        };
        let locker = size(&parcel_locker(&kit, 5));
        assert!((locker[1] - kit.num("streetkit.locker_height")).abs() < 1e-3);
        assert!(locker[0] >= kit.num("streetkit.locker_column") * 5.0);
        assert!(size(&parcel_locker(&kit, 3))[0] < locker[0]);
        assert!((size(&cafe_table(&kit))[1] - kit.num("streetkit.table_height")).abs() < 1e-3);
        let laid = cafe_table_laid(&kit, 7, 1);
        assert!(size(&laid)[1] > kit.num("streetkit.table_height") && laid.triangle_count() <= 300, "{}", laid.triangle_count());
        assert!(cafe_table_laid(&kit, 7, 0).triangle_count() < laid.triangle_count());
        assert!(size(&cafe_chair(&kit))[1] > kit.num("streetkit.chair_seat") * 1.5);
        assert!((size(&a_board(&kit))[1] - kit.num("streetkit.board_height")).abs() < 1e-3);
        let lantern = size(&post_lantern(&kit));
        assert!(lantern[1] > kit.num("streetkit.lantern_height") && lantern[0] < 0.65, "slim: {lantern:?}");
        let arc = arc_lamp(&kit);
        let arc_size = size(&arc);
        assert!((arc_size[1] - kit.num("streetkit.arc_height")).abs() < 0.1 && arc_size[0] > kit.num("streetkit.arc_reach"));
        assert!(arc.socket_named("socket_light").is_some() && post_lantern(&kit).triangle_count() <= 220 && arc.triangle_count() <= 220);
        let module = size(&locker_module(&kit, false, 0));
        assert!((module[0] - kit.num("streetkit.locker_column")).abs() < 1e-3 && (module[1] - locker[1]).abs() < 1e-3);
        assert!(locker_module(&kit, true, 0).positions != locker_module(&kit, false, 0).positions);
        let rack = size(&bike_rack(&kit, 4));
        assert!((rack[1] - kit.num("streetkit.rack_height")).abs() < 1e-3 && rack[0] > kit.num("streetkit.rack_spacing") * 3.0);
        assert!(bike_rack(&kit, 4).triangle_count() <= 160);
        let bike = bicycle(&kit, 7, 1);
        assert!(size(&bike)[2] > kit.num("streetkit.bike_wheelbase"));
        // small pieces stay cheap: they stand by the dozen along a street
        for (name, m) in [("table", cafe_table(&kit)), ("chair", cafe_chair(&kit)), ("board", a_board(&kit)), ("pot", pot_plant(&kit, 7, 0))] {
            assert!(m.triangle_count() <= 200, "{name}: {}", m.triangle_count());
        }
        assert!(bike.triangle_count() <= 640 && parcel_locker(&kit, 5).triangle_count() <= 400);
        // variants differ, the same key gives the same piece
        assert_eq!(pot_plant(&kit, 7, 2).positions, pot_plant(&kit, 7, 2).positions);
        assert!((0..6).any(|k| bicycle(&kit, 7, k).colors != bike.colors));
    }
}
