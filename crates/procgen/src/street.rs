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

/// Round café table on one leg.
pub fn cafe_table(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (r, h) = (kit.num("streetkit.table_radius"), kit.num("streetkit.table_height"));
    let (wood, leg) = (kit.color("streetkit.cafe_wood"), kit.color("streetkit.cafe_leg"));
    m.cylinder([0.0; 3], r * 0.55, r * 0.5, 0.03, 8, leg, true);
    m.cylinder([0.0, 0.03, 0.0], 0.035, 0.035, h - 0.07, 6, leg, false);
    m.cylinder([0.0, h - 0.04, 0.0], r, r, 0.04, 8, wood, true);
    // underside of the top, seen from the street below a terrace
    m.cylinder([0.0, h - 0.04, 0.0], r * 0.5, r, 0.0, 8, wood, false);
    m
}

/// Café chair, the sitter looks towards +Z.
pub fn cafe_chair(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (s, seat) = (kit.num("streetkit.chair_size") / 2.0, kit.num("streetkit.chair_seat"));
    let wood = kit.color("streetkit.cafe_wood");
    let back = seat + s * 2.0;
    for (x, z) in [(-s, s), (s, s)] {
        m.beam([x * 0.9, 0.0, z * 0.9], [x * 0.9, seat, z * 0.9], 0.04, wood);
    }
    for x in [-s, s] {
        m.beam([x * 0.9, 0.0, -s * 0.9], [x * 0.9, back, -s * 1.05], 0.04, wood);
    }
    m.cuboid([-s, seat - 0.04, -s], [s, seat, s], wood, true);
    for y in [seat + s * 0.9, seat + s * 1.6] {
        m.cuboid([-s, y, -s * 1.08], [s, y + s * 0.4, -s * 0.98], wood, true);
    }
    m
}

/// Pavement sign: two boards leaning against each other, the faces to ±Z.
pub fn a_board(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (w, h) = (kit.num("streetkit.board_width") / 2.0, kit.num("streetkit.board_height"));
    let (frame, face) = (kit.color("streetkit.board_frame"), kit.color("streetkit.board_face"));
    let spread = h * 0.28;
    for side in [-1.0f32, 1.0] {
        let (foot, t) = (side * spread, 0.03);
        let p = |x: f32, k: f32, out: f32| -> V3 { [x, h * k, foot * (1.0 - k) + side * out] };
        // frame board from the ground to the ridge, the dark face lifted slightly off it
        m.convex_quad([p(-w, 0.0, 0.0), p(w, 0.0, 0.0), p(w, 1.0, 0.0), p(-w, 1.0, 0.0)], [0.0, h / 2.0, 0.0], frame);
        m.convex_quad([p(-w, 0.0, -t), p(w, 0.0, -t), p(w, 1.0, -t), p(-w, 1.0, -t)], [0.0, h / 2.0, side * 9.0], frame);
        let i = w * 0.8;
        m.convex_quad([p(-i, 0.2, 0.012), p(i, 0.2, 0.012), p(i, 0.9, 0.012), p(-i, 0.9, 0.012)], [0.0, h / 2.0, 0.0], face);
    }
    m
}

/// Potted shrub beside a shop door: a clipped ball of green in a clay pot.
pub fn pot_plant(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "pot_plant", &[key]);
    let (r, h) = (kit.num("streetkit.pot_radius"), kit.num("streetkit.pot_height"));
    m.cylinder([0.0; 3], r * 0.75, r, h, 7, kit.color("streetkit.pot"), true);
    let ball = r * rng.range(1.25, 1.5);
    let green = *rng.pick(kit.colors("streetkit.pot_greens"));
    m.blob([0.0, h + ball * 0.8, 0.0], [ball, ball * rng.range(0.95, 1.15), ball], &mut rng, 0.08, green);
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

/// Parked bicycle, front wheel towards +Z; `key` picks the frame colour.
pub fn bicycle(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "bicycle", &[key]);
    let (r, base) = (kit.num("streetkit.bike_wheel"), kit.num("streetkit.bike_wheelbase") / 2.0);
    let (tyre, metal) = (kit.color("streetkit.bike_tyre"), kit.color("streetkit.bike_metal"));
    let frame = *rng.pick(kit.colors("streetkit.bike_frames"));
    for z in [-base, base] {
        wheel(&mut m, 0.0, r, z, r - 0.02, 0.045, 8, tyre);
    }
    let t = 0.04;
    let (rear, front, crank) = ([0.0, r, -base], [0.0, r, base], [0.0, r * 0.95, -base * 0.1]);
    let (seat, head) = ([0.0, r * 2.55, -base * 0.38], [0.0, r * 2.75, base * 0.55]);
    m.beam(rear, crank, t, frame);
    m.beam(crank, seat, t, frame);
    m.beam(rear, [0.0, r * 2.2, -base * 0.33], t, frame);
    m.beam([0.0, r * 2.2, -base * 0.33], [0.0, r * 2.45, base * 0.6], t, frame);
    m.beam(crank, [0.0, r * 2.45, base * 0.6], t, frame);
    m.beam(front, head, t, metal);
    m.beam([-0.24, r * 2.75, base * 0.55], [0.24, r * 2.75, base * 0.55], t, metal);
    m.cuboid([-0.06, r * 2.55, -base * 0.38 - 0.13], [0.06, r * 2.55 + 0.05, -base * 0.38 + 0.11], tyre, true);
    m
}

/// Old-town lantern: a slim post carrying a four-sided lamp housing.
pub fn post_lantern(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (h, r) = (kit.num("streetkit.lantern_height"), kit.num("streetkit.lantern_post_radius"));
    let (post, light) = (kit.color("streetkit.lantern_post"), kit.color("streetkit.lantern_light"));
    m.cylinder([0.0; 3], r * 2.4, r * 1.6, 0.5, 6, post, true);
    m.cylinder([0.0, 0.5, 0.0], r, r * 0.8, h - 0.5, 6, post, false);
    m.cylinder([0.0, h, 0.0], r * 1.4, r * 2.6, 0.08, 4, post, true);
    m.cylinder([0.0, h + 0.08, 0.0], r * 2.2, r * 3.2, 0.42, 4, light, true);
    m.cylinder([0.0, h + 0.5, 0.0], r * 3.8, r * 0.8, 0.22, 4, post, true);
    m.socket("socket_light", [0.0, h + 0.3, 0.0], [0.0, -1.0, 0.0]);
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
        assert!(size(&cafe_chair(&kit))[1] > kit.num("streetkit.chair_seat") * 1.5);
        assert!((size(&a_board(&kit))[1] - kit.num("streetkit.board_height")).abs() < 1e-3);
        assert!(size(&post_lantern(&kit))[1] > kit.num("streetkit.lantern_height"));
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
            assert!(m.triangle_count() <= 120, "{name}: {}", m.triangle_count());
        }
        assert!(bike.triangle_count() <= 320 && parcel_locker(&kit, 5).triangle_count() <= 400);
        // variants differ, the same key gives the same piece
        assert_eq!(pot_plant(&kit, 7, 2).positions, pot_plant(&kit, 7, 2).positions);
        assert!((0..6).any(|k| bicycle(&kit, 7, k).colors != bike.colors));
    }
}
