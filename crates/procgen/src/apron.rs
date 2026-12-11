//! Airport apron built by code after `referenzen/logistik/17-luftfracht-nah`,
//! front +Z, pivot bottom centre on the ground: the tug with its train of
//! dollies, the air cargo container, the scissor loader at the cargo door
//! and the twin turboprop freighter. Sizes and colours are data (`apron.*`
//! and `plane.*` in `procgen.ron`); ground equipment and the aircraft's tail
//! take the firm colour.

use crate::freight::wheel;
use crate::kit::Kit;
use crate::mesh::{Mesh, Place, V3};

/// Solid between the quad `q` and the same quad moved by `d`.
fn prism(m: &mut Mesh, q: [V3; 4], d: V3, color: u8) {
    let top = q.map(|p| [p[0] + d[0], p[1] + d[1], p[2] + d[2]]);
    let mut c = [0.0f32; 3];
    for p in q.iter().chain(&top) {
        for (k, v) in c.iter_mut().enumerate() {
            *v += p[k] / 8.0;
        }
    }
    m.convex_quad(q, c, color);
    m.convex_quad(top, c, color);
    for i in 0..4 {
        let j = (i + 1) % 4;
        m.convex_quad([q[i], q[j], top[j], top[i]], c, color);
    }
}

/// One ring of a lofted body: centre height, half width and half height at `z`.
#[derive(Clone, Copy)]
struct Ring {
    z: f32,
    y: f32,
    rx: f32,
    ry: f32,
}

/// Eight-sided skin along Z over `rings` at `x`; `color(segment, facet)`
/// picks the colour (facet 1 is the top, 5 the belly).
fn loft(m: &mut Mesh, x: f32, rings: &[Ring], color: impl Fn(usize, usize) -> u8) {
    let at = |r: Ring, i: usize| {
        let a = std::f32::consts::TAU * (i as f32 + 0.5) / 8.0;
        [x + r.rx * a.cos(), r.y + r.ry * a.sin(), r.z]
    };
    for (s, pair) in rings.windows(2).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        let center = [x, (a.y + b.y) / 2.0, (a.z + b.z) / 2.0];
        for i in 0..8 {
            m.convex_quad([at(a, i), at(a, i + 1), at(b, i + 1), at(b, i)], center, color(s, i));
        }
    }
    for (r, towards) in [(rings[0], rings[1]), (rings[rings.len() - 1], rings[rings.len() - 2])] {
        for i in 0..8 {
            m.convex_tri(at(r, i), at(r, i + 1), [x, r.y, r.z], [x, towards.y, towards.z], color(0, 5));
        }
    }
}

/// Apron tug: low body in the firm colour, open cab under a roof on four posts.
pub fn tug(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (l, w) = (kit.num("apron.tug.length") / 2.0, kit.num("apron.tug.width") / 2.0);
    let (body, frame, r) = (kit.color("apron.body"), kit.color("apron.frame"), 0.3);
    m.bevel_box([-w, 0.25, -l], [w, 0.75, l], 0.06, body, true);
    m.bevel_box([-w, 0.75, l * 0.25], [w, 1.0, l], 0.06, body, false);
    for z in [-l * 0.6, l * 0.6] {
        for x in [-w, w] {
            wheel(&mut m, [x, r, z], r, 0.22, kit.color("apron.wheel"));
        }
    }
    // seat, steering column and the roof on posts
    m.cuboid([-w * 0.55, 0.75, -l * 0.75], [w * 0.55, 0.9, -l * 0.25], kit.color("apron.seat"), false);
    m.cuboid([-w * 0.55, 0.75, -l * 0.85], [w * 0.55, 1.3, -l * 0.72], kit.color("apron.seat"), false);
    m.beam([0.0, 1.0, l * 0.25], [0.0, 1.25, l * 0.05], 0.05, frame);
    for x in [-w + 0.06, w - 0.06] {
        for z in [-l * 0.9, l * 0.2] {
            m.beam([x, 0.75, z], [x, 1.95, z], 0.06, frame);
        }
    }
    m.cuboid([-w, 1.95, -l * 0.95], [w, 2.03, l * 0.3], body, true);
    m.cuboid([-0.08, 0.4, -l - 0.12], [0.08, 0.5, -l], frame, true);
    m
}

/// Dolly: flat roller bed on four small wheels with a tow bar to the front.
pub fn dolly(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (l, w, deck) = (kit.num("apron.dolly.length") / 2.0, kit.num("apron.dolly.width") / 2.0, kit.num("apron.dolly.deck"));
    let (body, frame, r) = (kit.color("apron.body"), kit.color("apron.frame"), 0.2);
    m.cuboid([-w, deck - 0.12, -l], [w, deck, l], body, true);
    m.cuboid([-w + 0.08, deck, -l + 0.08], [w - 0.08, deck + 0.02, l - 0.08], kit.color("apron.deck"), false);
    for z in [-l * 0.7, l * 0.7] {
        for x in [-w + 0.12, w - 0.12] {
            wheel(&mut m, [x, r, z], r, 0.14, kit.color("apron.wheel"));
        }
        m.beam([-w + 0.12, r, z], [w - 0.12, r, z], 0.07, frame);
        m.cuboid([-0.1, r, z - 0.1], [0.1, deck - 0.12, z + 0.1], frame, false);
    }
    m.beam([0.0, deck - 0.1, l], [0.0, 0.42, l + kit.num("apron.dolly.gap")], 0.06, frame);
    m
}

/// Air cargo container: metal box with chamfered top edges and a band in
/// the firm colour, pivot bottom centre.
pub fn air_container(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (l, w, h) = (kit.num("apron.container.length") / 2.0, kit.num("apron.container.width") / 2.0, kit.num("apron.container.height"));
    let (skin, band) = (kit.color("apron.container"), kit.color("apron.container_band"));
    let shoulder = h * 0.68;
    m.cuboid([-w, 0.0, -l], [w, shoulder, l], skin, true);
    prism(&mut m, [[-w, shoulder, -l], [w, shoulder, -l], [w * 0.55, h, -l], [-w * 0.55, h, -l]], [0.0, 0.0, 2.0 * l], skin);
    for side in [-1.0f32, 1.0] {
        let x = side * w;
        m.cuboid([x.min(x + side * 0.015), h * 0.3, -l * 0.8], [x.max(x + side * 0.015), h * 0.48, l * 0.8], band, false);
    }
    m.cuboid([-w * 0.8, 0.0, -l - 0.01], [w * 0.8, 0.06, l + 0.01], kit.darker(skin, 1), true);
    m
}

/// Tug pulling `dollies` dollies, each loaded with an air cargo container.
pub fn baggage_train(kit: &Kit, dollies: usize) -> Mesh {
    let mut m = tug(kit);
    let (cart, load) = (dolly(kit), air_container(kit));
    let pitch = kit.num("apron.dolly.length") + kit.num("apron.dolly.gap");
    let first = kit.num("apron.tug.length") / 2.0 + kit.num("apron.dolly.gap") + kit.num("apron.dolly.length") / 2.0;
    for i in 0..dollies {
        let z = -first - pitch * i as f32;
        m.extend_placed(&cart, &Place::at([0.0, 0.0, z]));
        m.extend_placed(&load, &Place::at([0.0, kit.num("apron.dolly.deck") + 0.02, z]));
    }
    m
}

/// Scissor loader for the cargo door: chassis in the firm colour, a roller
/// platform on crossed arms and the operator's stand at the front.
/// `lift` (0..1) raises the platform up to `apron.loader.lift`.
pub fn cargo_loader(kit: &Kit, lift: f32) -> Mesh {
    let mut m = Mesh::new();
    let (l, w) = (kit.num("apron.loader.length") / 2.0, kit.num("apron.loader.width") / 2.0);
    let (body, frame, deck) = (kit.color("apron.body"), kit.color("apron.frame"), kit.color("apron.deck"));
    let (base, r) = (0.85, 0.32);
    let top = base + 0.25 + (kit.num("apron.loader.lift") - base - 0.25) * lift.clamp(0.0, 1.0);
    m.bevel_box([-w, 0.3, -l], [w, base, l], 0.06, body, true);
    for z in [-l * 0.7, -l * 0.2, l * 0.7] {
        for x in [-w, w] {
            wheel(&mut m, [x, r, z], r, 0.24, kit.color("apron.wheel"));
        }
    }
    // platform with rollers and side rails
    let (z0, z1) = (-l, l * 0.55);
    m.cuboid([-w, top - 0.18, z0], [w, top, z1], body, true);
    m.cuboid([-w + 0.15, top, z0 + 0.1], [w - 0.15, top + 0.02, z1 - 0.1], deck, false);
    for x in [-w + 0.05, w - 0.05] {
        m.cuboid([x - 0.05, top, z0], [x + 0.05, top + 0.25, z1], body, false);
    }
    // crossed arms on both sides
    for x in [-w + 0.2, w - 0.2] {
        m.beam([x, base, z0 + 0.3], [x, top - 0.18, z1 - 0.3], 0.12, frame);
        m.beam([x, base, z1 - 0.3], [x, top - 0.18, z0 + 0.3], 0.12, frame);
    }
    // operator's stand with a railing
    let (sx, sz) = (w - 0.5, l * 0.78);
    m.cuboid([sx - 0.45, base, sz - 0.5], [sx + 0.45, base + 0.9, sz + 0.5], body, false);
    for (dx, dz) in [(-0.4f32, -0.45f32), (0.4, -0.45), (-0.4, 0.45), (0.4, 0.45)] {
        m.beam([sx + dx, base + 0.9, sz + dz], [sx + dx, base + 1.9, sz + dz], 0.04, frame);
    }
    m.beam([sx - 0.4, base + 1.9, sz + 0.45], [sx + 0.4, base + 1.9, sz + 0.45], 0.04, frame);
    m.beam([sx + 0.4, base + 1.9, sz - 0.45], [sx + 0.4, base + 1.9, sz + 0.45], 0.04, frame);
    m
}

/// Twin turboprop freighter with a high wing: light fuselage, windscreen
/// band, fin and tailplane in the firm colour, four-blade propellers.
pub fn turboprop(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (l, span, r) = (kit.num("plane.turboprop.length") / 2.0, kit.num("plane.turboprop.span") / 2.0, kit.num("plane.turboprop.radius"));
    let (body, tail, glass, dark) = (kit.color("plane.body"), kit.color("plane.tail"), kit.color("plane.glass"), kit.color("plane.prop"));
    let axis = r + 0.9;
    let ring = |z: f32, y: f32, rx: f32, ry: f32| Ring { z, y, rx, ry };
    let hull = [
        ring(l, axis - 0.4, 0.15, 0.15),
        ring(l - 0.8, axis - 0.3, r * 0.57, r * 0.54),
        ring(l - 2.2, axis - 0.1, r * 0.93, r * 0.93),
        ring(l - 3.5, axis, r, r),
        ring(-l * 0.27, axis, r, r),
        ring(-l * 0.73, axis + 0.6, r * 0.57, r * 0.6),
        ring(-l, axis + 1.1, 0.15, 0.22),
    ];
    // the windscreen wraps the upper three facets behind the nose cone
    loft(&mut m, 0.0, &hull, |s, i| if s == 1 && i <= 2 { glass } else { body });
    // wing on top of the fuselage, tapered and slightly swept
    let (wy, root, tip) = (axis + r - 0.2, 3.2, 1.6);
    for side in [-1.0f32, 1.0] {
        prism(&mut m, [[0.0, wy, root], [side * span, wy + 0.1, root - 0.8], [side * span, wy + 0.1, root - 0.8 - tip], [0.0, wy, 0.0]], [0.0, 0.25, 0.0], body);
        // nacelle under the wing with spinner, propeller and main gear
        let (ex, ey) = (side * (r + 2.6), wy - 0.35);
        let nacelle = [ring(root + 1.6, ey, 0.2, 0.2), ring(root + 1.3, ey, 0.5, 0.5), ring(1.2, ey, 0.55, 0.6), ring(-0.6, ey + 0.1, 0.25, 0.3)];
        loft(&mut m, ex, &nacelle, |s, _| if s == 0 { dark } else { body });
        let pz = root + 1.45;
        for k in 0..4 {
            let a = std::f32::consts::FRAC_PI_4 + std::f32::consts::FRAC_PI_2 * k as f32;
            m.beam_wh([ex, ey, pz], [ex + 1.6 * a.cos(), ey + 1.6 * a.sin(), pz], 0.2, 0.04, dark);
        }
        let gx = side * (r + 0.25);
        m.beam([gx, axis - r * 0.6, 0.6], [gx, 0.45, 0.6], 0.14, kit.color("apron.frame"));
        wheel(&mut m, [gx, 0.45, 0.6], 0.45, 0.3, kit.color("plane.gear"));
        m.bevel_box([gx - 0.35, axis - r * 0.95, -0.9], [gx + 0.35, axis - r * 0.3, 2.1], 0.1, body, true);
        // tailplane
        prism(&mut m, [[side * 0.2, axis + 1.0, -l + 2.9], [side * 4.4, axis + 1.1, -l + 1.5], [side * 4.4, axis + 1.1, -l + 0.4], [side * 0.2, axis + 1.0, -l + 0.5]], [0.0, 0.15, 0.0], tail);
    }
    // nose gear and the fin
    m.beam([0.0, axis - r * 0.8, l - 3.0], [0.0, 0.35, l - 3.0], 0.12, kit.color("apron.frame"));
    wheel(&mut m, [0.0, 0.35, l - 3.0], 0.35, 0.3, kit.color("plane.gear"));
    let fin = kit.num("plane.turboprop.fin");
    let base = axis + 0.9;
    prism(&mut m, [[-0.1, base, -l + 4.6], [-0.1, base, -l + 0.3], [-0.1, base + fin, -l - 0.6], [-0.1, base + fin, -l + 1.1]], [0.2, 0.0, 0.0], tail);
    m
}
