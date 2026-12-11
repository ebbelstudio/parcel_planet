//! Freight vehicles built by code, front +Z, pivot bottom centre on the
//! rail head or the ground: the electric locomotive and the wagons of
//! `referenzen/logistik/05-gueterbahnhof` and `16-bahnterminal-nah`, and the
//! straddle carrier that moves containers between the rows of
//! `referenzen/logistik/03-containerhafen`. Sizes and colours are data
//! (`rail.*` and `straddle.*` in `procgen.ron`); rail vehicles stand on
//! `track.gauge`.

use crate::kit::Kit;
use crate::mesh::{Mesh, Place, V3};
use std::f32::consts::PI;

/// Wheel disc with its axle along X, centred at `c`.
pub(crate) fn wheel(m: &mut Mesh, c: V3, r: f32, width: f32, color: u8) {
    let mut w = Mesh::new();
    w.cylinder([0.0, -width / 2.0, 0.0], r, r, width, 10, color, true);
    w.cylinder([0.0, width / 2.0, 0.0], r, r, -width, 10, color, true);
    // turn the upright prism onto its side
    w.deform(|p| [p[1] + c[0], p[0] + c[1], p[2] + c[2]]);
    m.extend(&w);
}

/// Two-axle bogie centred at `z`: frame between the wheels and four wheels on the gauge.
fn bogie(m: &mut Mesh, kit: &Kit, z: f32, wheelbase: f32) {
    let (r, g) = (kit.num("rail.wheel_radius"), kit.num("track.gauge") / 2.0);
    let (frame, tyre) = (kit.color("rail.frame"), kit.color("rail.wheel"));
    for dz in [-wheelbase / 2.0, wheelbase / 2.0] {
        for x in [-g, g] {
            wheel(m, [x, r, z + dz], r, 0.14, tyre);
        }
        m.beam([-g, r, z + dz], [g, r, z + dz], 0.12, frame);
    }
    let half = wheelbase / 2.0 + r * 0.9;
    for x in [-g - 0.2, g + 0.2] {
        m.cuboid([x - 0.07, r - 0.14, z - half], [x + 0.07, r + 0.22, z + half], frame, true);
    }
    m.cuboid([-g - 0.2, r + 0.1, z - 0.3], [g + 0.2, kit.num("rail.floor") - 0.2, z + 0.3], frame, true);
}

/// Underframe of `length` with a bogie near each end and buffers at both ends.
fn chassis(m: &mut Mesh, kit: &Kit, length: f32, width: f32) {
    let (floor, frame) = (kit.num("rail.floor"), kit.color("rail.frame"));
    let (l, w) = (length / 2.0, width / 2.0);
    m.cuboid([-w + 0.08, floor - 0.22, -l + 0.25], [w - 0.08, floor, l - 0.25], frame, true);
    for end in [-1.0f32, 1.0] {
        bogie(m, kit, end * (l - 2.6), 1.9);
        for x in [-0.88f32, 0.88] {
            let (a, b) = (end * (l - 0.25), end * l);
            m.cuboid([x - 0.07, floor - 0.19, a.min(b)], [x + 0.07, floor - 0.05, a.max(b)], frame, true);
            let face = end * (l - 0.04);
            m.cuboid([x - 0.17, floor - 0.29, face.min(b)], [x + 0.17, floor + 0.05, face.max(b)], frame, true);
        }
    }
}

/// Electric locomotive with a cab at each end: sloped windscreens, a light
/// band along the sides, grilles, a dark roof with equipment and two
/// pantographs. `paint` replaces the body colour, e.g. a rail operator's.
pub fn locomotive(kit: &Kit, paint: Option<u8>) -> Mesh {
    let mut m = Mesh::new();
    let length = kit.num("rail.loco.length");
    let half = loco_half(kit, paint.unwrap_or(kit.color("rail.loco.body")));
    m.extend(&half);
    m.extend_placed(&half, &Place::at([0.0; 3]).yaw(PI));
    chassis(&mut m, kit, length, kit.num("rail.loco.width"));
    let (roof, top) = (kit.color("rail.loco.roof"), kit.num("rail.loco.height") + 0.1);
    for z in [-length / 2.0 + 4.2, length / 2.0 - 4.2] {
        crate::transit::pantograph_on(&mut m, [0.0, top, z], kit.num("rail.loco.pantograph_height"), kit.color("rail.frame"), kit.color("rail.light"));
    }
    m.bevel_box([-0.7, top, -1.6], [0.7, top + 0.28, 1.6], 0.06, kit.darker(roof, 1), false);
    m
}

/// The locomotive body from the middle (z = 0) to the cab front.
fn loco_half(kit: &Kit, body: u8) -> Mesh {
    let mut m = Mesh::new();
    let (l, w, h) = (kit.num("rail.loco.length") / 2.0 - 0.25, kit.num("rail.loco.width") / 2.0, kit.num("rail.loco.height"));
    let (nose, belt, floor) = (kit.num("rail.loco.nose"), kit.num("rail.loco.belt"), kit.num("rail.floor"));
    let (glass, stripe, roof, light) = (kit.color("rail.loco.glass"), kit.color("rail.loco.stripe"), kit.color("rail.loco.roof"), kit.color("rail.light"));
    let z1 = l - nose;
    // engine room and the cab block below the windscreen
    m.cuboid([-w, floor, 0.0], [w, h, z1], body, false);
    m.cuboid([-w, floor, z1], [w, belt, l], body, false);
    m.cuboid([-w + 0.12, h, 0.0], [w - 0.12, h + 0.1, z1], roof, false);
    // sloped windscreen with body-coloured sides and corner posts
    let center = [0.0, belt, z1];
    m.convex_quad([[-w, belt, l], [w, belt, l], [w, h, z1], [-w, h, z1]], center, glass);
    for side in [-1.0f32, 1.0] {
        m.convex_tri([side * w, belt, z1], [side * w, belt, l], [side * w, h, z1], center, body);
        m.beam_wh([side * (w - 0.06), belt, l + 0.005], [side * (w - 0.06), h, z1 + 0.005], 0.14, 0.03, body);
    }
    m.beam_wh([0.0, belt, l + 0.006], [0.0, h, z1 + 0.006], 0.1, 0.03, body);
    m.beam_wh([-w, h - 0.03, z1 + 0.03], [w, h - 0.03, z1 + 0.03], 0.03, 0.16, body);
    // front: light band, headlights and a dark apron
    let lift = 0.012;
    m.quad([-w, floor + 0.45, l + lift], [w, floor + 0.45, l + lift], [w, floor + 0.7, l + lift], [-w, floor + 0.7, l + lift], stripe);
    for x in [-w * 0.66, w * 0.66] {
        m.cuboid([x - 0.14, belt - 0.34, l], [x + 0.14, belt - 0.14, l + 0.03], light, false);
    }
    m.cuboid([-0.12, belt - 0.2, l], [0.12, belt - 0.06, l + 0.03], light, false);
    m.cuboid([-w * 0.9, floor - 0.2, l], [w * 0.9, floor + 0.12, l + 0.06], kit.color("rail.frame"), true);
    // sides: band, cab window and door line, two grilles on the engine room
    let grille = kit.color("rail.loco.grille");
    for side in [-1.0f32, 1.0] {
        let x = side * (w + lift);
        let mut panel = |z: [f32; 2], y: [f32; 2], color: u8| {
            m.convex_quad([[x, y[0], z[0]], [x, y[0], z[1]], [x, y[1], z[1]], [x, y[1], z[0]]], [0.0, y[0], z[0]], color);
        };
        panel([0.0, l], [floor + 0.45, floor + 0.7], stripe);
        panel([z1 - 1.05, z1 - 0.15], [belt + 0.1, h - 0.4], glass);
        panel([z1 - 1.75, z1 - 1.69], [floor + 0.8, h - 0.3], kit.darker(body, 1));
        let span = z1 - 2.2;
        for i in 0..2 {
            let a = 0.4 + span / 2.0 * i as f32;
            panel([a, a + span / 2.0 - 0.4], [h - 1.0, h - 0.3], grille);
        }
    }
    m
}

/// Covered goods wagon: ribbed body with a sliding door on each side under
/// a shallow arched roof. `paint` replaces the body colour.
pub fn box_wagon(kit: &Kit, paint: Option<u8>) -> Mesh {
    let mut m = Mesh::new();
    let (length, width, h, floor) = (kit.num("rail.wagon.length"), kit.num("rail.wagon.width"), kit.num("rail.wagon.height"), kit.num("rail.floor"));
    let body = paint.unwrap_or(kit.color("rail.wagon.body"));
    let (l, w) = (length / 2.0 - 0.3, width / 2.0);
    chassis(&mut m, kit, length, width);
    let eave = h - 0.35;
    m.cuboid([-w, floor, -l], [w, eave, l], body, false);
    // arched roof in three facets
    let roof = kit.color("rail.wagon.roof");
    let (ridge, o) = (w * 0.45, 0.06);
    m.cuboid([-ridge, h - 0.02, -l - o], [ridge, h, l + o], roof, false);
    for side in [-1.0f32, 1.0] {
        let center = [0.0, eave, 0.0];
        m.convex_quad([[side * (w + o), eave, -l - o], [side * (w + o), eave, l + o], [side * ridge, h, l + o], [side * ridge, h, -l - o]], center, roof);
        for end in [-1.0f32, 1.0] {
            let z = end * l;
            m.convex_tri([side * w, eave, z], [side * ridge, h - 0.02, z], [0.0, eave, z], [0.0, eave, 0.0], body);
        }
    }
    for end in [-1.0f32, 1.0] {
        m.convex_tri([-ridge, h - 0.02, end * l], [ridge, h - 0.02, end * l], [0.0, eave, end * l], [0.0, eave, 0.0], body);
    }
    // ribs and the sliding door with its rail
    let (rib, door) = (kit.darker(body, 1), 2.4);
    for side in [-1.0f32, 1.0] {
        let x = side * w;
        let (a, b) = (x.min(x + side * 0.05), x.max(x + side * 0.05));
        let mut z = -l + 0.05;
        while z < l {
            if (z.abs() - 0.04) > door / 2.0 {
                m.cuboid([a, floor, z - 0.04], [b, eave, z + 0.04], rib, false);
            }
            z += (2.0 * l - 0.1) / 10.0;
        }
        let (a, b) = (x.min(x + side * 0.07), x.max(x + side * 0.07));
        m.cuboid([a, floor + 0.05, -door / 2.0], [b, eave - 0.12, door / 2.0], rib, false);
        m.cuboid([a, eave - 0.12, -door], [b, eave - 0.04, door / 2.0 + 0.1], kit.color("rail.frame"), false);
    }
    m
}

/// Flat wagon: plank deck on the underframe with low stanchions, for
/// containers and loose loads.
pub fn flat_wagon(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (length, width, floor) = (kit.num("rail.wagon.length"), kit.num("rail.wagon.width"), kit.num("rail.floor"));
    let (l, w) = (length / 2.0 - 0.3, width / 2.0);
    chassis(&mut m, kit, length, width);
    m.cuboid([-w, floor, -l], [w, floor + 0.08, l], kit.color("rail.wagon.deck"), false);
    let frame = kit.color("rail.frame");
    for side in [-1.0f32, 1.0] {
        for i in 0..5 {
            let z = -l + 0.3 + (2.0 * l - 0.6) * i as f32 / 4.0;
            let x = side * (w - 0.05);
            m.cuboid([x - 0.05, floor + 0.08, z - 0.05], [x + 0.05, floor + 0.5, z + 0.05], frame, false);
        }
    }
    m
}

/// Straddle carrier: two wheeled side frames joined across the top, the
/// driver's cab at the top front and a spreader hanging between the legs.
/// `lift` (0..1) is the height of the spreader between ground level on one
/// container and the top frame.
pub fn straddle_carrier(kit: &Kit, lift: f32) -> Mesh {
    let mut m = Mesh::new();
    let (l, w, h) = (kit.num("straddle.length") / 2.0, kit.num("straddle.width") / 2.0, kit.num("straddle.height"));
    let (leg, r) = (kit.num("straddle.leg"), kit.num("straddle.wheel_radius"));
    let (body, tyre) = (kit.color("straddle.body"), kit.color("straddle.wheel"));
    let top = h - leg;
    for side in [-1.0f32, 1.0] {
        let x = side * (w - leg / 2.0);
        // wheel beam with four wheels, two columns with braces, top beam
        m.cuboid([x - leg / 2.0, r * 1.2, -l], [x + leg / 2.0, r * 1.2 + leg, l], body, true);
        for i in 0..4 {
            let z = -l + r + (2.0 * l - 2.0 * r) * i as f32 / 3.0;
            wheel(&mut m, [x, r, z], r, leg * 0.8, tyre);
        }
        for z in [-l * 0.55, l * 0.55] {
            m.cuboid([x - leg / 2.0, r * 1.2 + leg, z - leg / 2.0], [x + leg / 2.0, top, z + leg / 2.0], body, false);
            m.beam([x, r * 1.2 + leg, z + z.signum() * l * 0.4], [x, r * 1.2 + leg + l * 0.5, z], leg * 0.45, body);
        }
        m.cuboid([x - leg / 2.0, top, -l * 0.8], [x + leg / 2.0, h, l * 0.8], body, false);
    }
    for z in [-l * 0.55, l * 0.55] {
        m.cuboid([-w + leg, top + leg * 0.15, z - leg / 2.0], [w - leg, h - leg * 0.15, z + leg / 2.0], body, true);
    }
    // cab under the top beam at the front left, glazed to the front and the inside
    let (glass, cab) = (kit.color("straddle.glass"), kit.color("straddle.cab"));
    let (cx, cz, cs) = (-(w - leg) + 0.75, l * 0.8 + 0.1, 0.75);
    m.bevel_box([cx - cs, top - 1.9, cz - cs], [cx + cs, top, cz + cs], 0.08, cab, true);
    m.cuboid([cx - cs + 0.12, top - 1.3, cz + cs], [cx + cs - 0.12, top - 0.25, cz + cs + 0.02], glass, false);
    m.cuboid([cx + cs, top - 1.3, cz - cs + 0.12], [cx + cs + 0.02, top - 0.25, cz + cs - 0.12], glass, false);
    // spreader on four ropes
    let spreader = kit.color("straddle.spreader");
    let (ft20, cw) = (kit.num("container.ft20.length") / 2.0, kit.num("container.width") / 2.0);
    let low = kit.num("container.height") + 0.1;
    let y = low + (top - 0.6 - low) * lift.clamp(0.0, 1.0);
    m.cuboid([-cw, y, -ft20], [cw, y + 0.25, ft20], spreader, true);
    m.cuboid([-cw * 0.4, y + 0.25, -ft20 * 0.5], [cw * 0.4, y + 0.5, ft20 * 0.5], kit.darker(spreader, 1), false);
    for x in [-cw * 0.4, cw * 0.4] {
        for z in [-ft20 * 0.5, ft20 * 0.5] {
            m.beam([x, y + 0.5, z], [x, top + leg * 0.15, z.signum() * l * 0.55], 0.05, kit.color("rail.frame"));
        }
    }
    m
}

/// Inland barge, pivot at the waterline amidships: a long low hull with a
/// tapered bow, hatch covers over the hold and the wheelhouse at the stern.
/// `paint` replaces the hull colour.
pub fn barge(kit: &Kit, paint: Option<u8>) -> Mesh {
    let mut m = Mesh::new();
    let (l, w) = (kit.num("barge.length") / 2.0, kit.num("barge.beam") / 2.0);
    let (deck, keel) = (kit.num("barge.freeboard"), -kit.num("barge.draught"));
    let (hull, bottom, plank) = (paint.unwrap_or(kit.color("barge.hull")), kit.color("barge.bottom"), kit.color("barge.deck"));
    // (z, half width, sheer): square stern, parallel body, pointed bow that rises a little
    let stations = [(-l, w * 0.8, 0.0), (-l + 1.5, w, 0.0), (l - 7.0, w, 0.0), (l - 2.5, w * 0.6, 0.3), (l, w * 0.08, 0.6)];
    let band = 0.25;
    for pair in stations.windows(2) {
        let ((za, wa, sa), (zb, wb, sb)) = (pair[0], pair[1]);
        let center = [0.0, 0.0, (za + zb) / 2.0];
        for side in [-1.0f32, 1.0] {
            let p = |z: f32, x: f32, y: f32| [side * x, y, z];
            m.convex_quad([p(za, wa * 0.85, keel), p(zb, wb * 0.85, keel), p(zb, wb, band), p(za, wa, band)], center, bottom);
            m.convex_quad([p(za, wa, band), p(zb, wb, band), p(zb, wb, deck + sb), p(za, wa, deck + sa)], center, hull);
        }
        m.convex_quad([[-wa, deck + sa, za], [wa, deck + sa, za], [wb, deck + sb, zb], [-wb, deck + sb, zb]], [0.0, -1.0, (za + zb) / 2.0], plank);
        m.convex_quad([[-wa * 0.85, keel, za], [wa * 0.85, keel, za], [wb * 0.85, keel, zb], [-wb * 0.85, keel, zb]], [0.0, 1.0, (za + zb) / 2.0], bottom);
    }
    let (ws, wt) = (stations[0].1, stations[4].1);
    m.convex_quad([[-ws * 0.85, keel, -l], [ws * 0.85, keel, -l], [ws, deck, -l], [-ws, deck, -l]], [0.0; 3], hull);
    m.convex_quad([[-wt * 0.85, keel, l], [wt * 0.85, keel, l], [wt, deck + 0.6, l], [-wt, deck + 0.6, l]], [0.0; 3], hull);
    // hold: coaming with hatch covers in alternating tones
    let (h0, h1, cw) = (-l + 9.0, l - 8.0, w - 0.9);
    m.cuboid([-cw, deck, h0], [cw, deck + 0.7, h1], kit.darker(plank, 1), false);
    let hatch = kit.color("barge.hatch");
    let covers = 8;
    let step = (h1 - h0) / covers as f32;
    for i in 0..covers {
        let tone = if i % 2 == 0 { hatch } else { kit.darker(hatch, 1) };
        let z = h0 + step * i as f32;
        m.convex_quad([[-cw, deck + 0.7, z], [cw, deck + 0.7, z], [cw * 0.5, deck + 1.0, z], [-cw * 0.5, deck + 1.0, z]], [0.0, 0.0, z + 1.0], tone);
        for side in [-1.0f32, 1.0] {
            m.convex_quad([[side * cw, deck + 0.7, z], [side * cw, deck + 0.7, z + step], [side * cw * 0.5, deck + 1.0, z + step], [side * cw * 0.5, deck + 1.0, z]], [0.0, 0.0, z + step / 2.0], tone);
        }
        m.quad([-cw * 0.5, deck + 1.0, z + step], [cw * 0.5, deck + 1.0, z + step], [cw * 0.5, deck + 1.0, z], [-cw * 0.5, deck + 1.0, z], tone);
    }
    m.convex_quad([[-cw, deck + 0.7, h1], [cw, deck + 0.7, h1], [cw * 0.5, deck + 1.0, h1], [-cw * 0.5, deck + 1.0, h1]], [0.0, 0.0, h1 - 1.0], hatch);
    // wheelhouse on the stern with a glazed band, a funnel and the mast
    let (house, glass) = (kit.color("barge.house"), kit.color("barge.glass"));
    let (a, b, hw) = (-l + 2.0, -l + 7.0, w - 1.2);
    m.bevel_box([-hw, deck, a], [hw, deck + 2.3, b], 0.08, house, false);
    m.cuboid([-hw * 0.7, deck + 2.3, a + 1.6], [hw * 0.7, deck + 4.3, b - 0.2], house, false);
    m.cuboid([-hw * 0.7 - 0.01, deck + 3.2, a + 1.7], [hw * 0.7 + 0.01, deck + 4.0, b - 0.19], glass, false);
    m.cuboid([-hw * 0.78, deck + 4.3, a + 1.4], [hw * 0.78, deck + 4.42, b], kit.darker(house, 1), false);
    m.cuboid([-0.4, deck + 2.3, a + 0.3], [0.4, deck + 3.6, a + 1.2], hull, false);
    m.beam([0.0, deck + 0.6, l - 1.5], [0.0, deck + 3.4, l - 1.5], 0.1, kit.color("rail.frame"));
    m
}
