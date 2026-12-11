//! Public transport built by code, front +Z, pivot bottom centre: the city
//! tram after `referenzen/fahrzeuge/01-fahrzeugblatt` (two body sections
//! with a driver's cab each, single light windows, a bellows joint, roof boxes
//! and a single-arm pantograph). Sizes and colours are data (`tram.*` in
//! `procgen.ron`); the tram runs on [`crate::paving::tram_track`].

use crate::kit::Kit;
use crate::mesh::{Mesh, Place, V3};

/// One cross-section of the car body at `z`: half width at the sides and at
/// the roof edge, and the heights of the shoulder and the roof.
#[derive(Clone, Copy)]
struct Station {
    z: f32,
    w: f32,
    wt: f32,
    y1: f32,
    y2: f32,
}

struct Shell {
    floor: f32,
    skirt: f32,
    stations: [Station; 4],
}

impl Shell {
    /// Half width of the side wall at `z`.
    fn half_width(&self, z: f32) -> f32 {
        let s = &self.stations;
        for i in 0..s.len() - 1 {
            if z <= s[i + 1].z {
                let t = ((z - s[i].z) / (s[i + 1].z - s[i].z)).clamp(0.0, 1.0);
                return s[i].w + (s[i + 1].w - s[i].w) * t;
            }
        }
        s[s.len() - 1].w
    }

    /// Flat panel on both side walls (window, door), a hair in front of the wall.
    fn side_panel(&self, m: &mut Mesh, z: [f32; 2], y: [f32; 2], color: u8) {
        let lift = 0.012;
        for side in [-1.0f32, 1.0] {
            let p = |z: f32, y: f32| [side * (self.half_width(z) + lift), y, z];
            m.convex_quad([p(z[0], y[0]), p(z[1], y[0]), p(z[1], y[1]), p(z[0], y[1])], [0.0, (y[0] + y[1]) / 2.0, (z[0] + z[1]) / 2.0], color);
        }
    }
}

/// City tram of `tram.length` metres: two mirrored sections, each with a
/// cab, joined by a bellows; the pantograph stands on the rear section.
/// `paint` replaces the body colour (`tram.body`), e.g. a city's own colour.
pub fn tram(kit: &Kit, paint: Option<u8>) -> Mesh {
    let mut m = Mesh::new();
    let (length, joint) = (kit.num("tram.length"), kit.num("tram.joint") / 2.0);
    let section = tram_section(kit, paint.unwrap_or(kit.color("tram.body")), joint, length / 2.0);
    m.extend(&section);
    m.extend_placed(&section, &Place::at([0.0; 3]).yaw(std::f32::consts::PI));
    bellows(&mut m, kit, joint);
    pantograph(&mut m, kit, -joint - 1.5);
    m
}

/// One section from the joint at `z0` to the cab tip at `z1`.
fn tram_section(kit: &Kit, body: u8, z0: f32, z1: f32) -> Mesh {
    let mut m = Mesh::new();
    let (w, h) = (kit.num("tram.width") / 2.0, kit.num("tram.height"));
    let (skirt, roof, glass, light) = (kit.color("tram.skirt"), kit.color("tram.roof"), kit.color("tram.glass"), kit.color("tram.light"));
    let (cab, nose, belt) = (kit.num("tram.cab"), kit.num("tram.nose"), kit.num("tram.belt"));
    let (shoulder, edge) = (h - 0.3, 0.3);
    let full = |z: f32| Station { z, w, wt: w - edge, y1: shoulder, y2: h };
    let tip_w = w * kit.num("tram.taper");
    let shell = Shell {
        floor: 0.2,
        skirt: 0.52,
        stations: [
            full(z0),
            full(z1 - cab),
            Station { z: z1 - nose, w: (w + tip_w) / 2.0, wt: (w + tip_w) / 2.0 - edge, y1: shoulder, y2: h },
            Station { z: z1, w: tip_w, wt: tip_w, y1: belt, y2: belt },
        ],
    };
    let s = &shell.stations;
    for i in 0..s.len() - 1 {
        let (a, b) = (s[i], s[i + 1]);
        let center = [0.0, h / 2.0, (a.z + b.z) / 2.0];
        for side in [-1.0f32, 1.0] {
            let p = |st: Station, x: f32, y: f32| [side * x, y, st.z];
            m.convex_quad([p(a, a.w, shell.floor), p(b, b.w, shell.floor), p(b, b.w, shell.skirt), p(a, a.w, shell.skirt)], center, skirt);
            m.convex_quad([p(a, a.w, shell.skirt), p(b, b.w, shell.skirt), p(b, b.w, b.y1), p(a, a.w, a.y1)], center, body);
            if b.y1 < b.y2 {
                m.convex_quad([p(a, a.w, a.y1), p(b, b.w, b.y1), p(b, b.wt, b.y2), p(a, a.wt, a.y2)], center, body);
            } else {
                m.convex_tri(p(a, a.w, a.y1), p(b, b.w, b.y1), p(a, a.wt, a.y2), center, body);
            }
        }
        // the roof; over the nose it slopes down as the windscreen
        let top = if i == s.len() - 2 { glass } else { roof };
        m.convex_quad([[-a.wt, a.y2, a.z], [a.wt, a.y2, a.z], [b.wt, b.y2, b.z], [-b.wt, b.y2, b.z]], center, top);
    }
    // flat ends: towards the joint and the cab front below the windscreen
    let (back, front) = (s[0], s[3]);
    m.quad([back.w, shell.floor, z0], [-back.w, shell.floor, z0], [-back.wt, h, z0], [back.wt, h, z0], body);
    m.quad([-front.w, shell.skirt, z1], [front.w, shell.skirt, z1], [front.w, belt, z1], [-front.w, belt, z1], body);
    m.quad([-front.w, shell.floor, z1], [front.w, shell.floor, z1], [front.w, shell.skirt, z1], [-front.w, shell.skirt, z1], skirt);
    // bumper and headlights
    m.cuboid([-front.w * 0.92, shell.floor + 0.04, z1], [front.w * 0.92, shell.skirt - 0.06, z1 + 0.07], skirt, true);
    for x in [-front.w * 0.72, front.w * 0.72] {
        m.cuboid([x - 0.11, shell.skirt + 0.1, z1], [x + 0.11, shell.skirt + 0.24, z1 + 0.025], light, false);
    }
    // windscreen frame: body-coloured posts along the edges of the slope
    let (a, b) = (s[2], s[3]);
    for side in [-1.0f32, 1.0] {
        m.beam_wh([side * (a.wt - 0.03), a.y2 + 0.005, a.z], [side * (b.wt - 0.03), b.y2 + 0.005, b.z + 0.005], 0.07, 0.02, body);
    }
    // side windows: one in the cab, then windows and a double door along the saloon
    let (sill, head) = (kit.num("tram.sill"), shoulder - 0.2);
    shell.side_panel(&mut m, [z1 - cab + 0.18, z1 - nose - 0.12], [sill, head], glass);
    // quarter light beside the windscreen, its top edge follows the slope
    let wall_top = |z: f32| shoulder + (belt - shoulder) * ((z - (z1 - nose)) / nose);
    let (qa, qb) = (z1 - nose + 0.06, z1 - nose * 0.45);
    for side in [-1.0f32, 1.0] {
        let p = |z: f32, y: f32| [side * (shell.half_width(z) + 0.012), y, z];
        m.convex_quad([p(qa, sill), p(qb, sill), p(qb, wall_top(qb) - 0.14), p(qa, wall_top(qa) - 0.2)], [0.0, sill, (qa + qb) / 2.0], glass);
    }
    let (from, to) = (z0 + 0.3, z1 - cab - 0.14);
    let (door, gap) = (kit.num("tram.door"), 0.1);
    let mid = (from + to) / 2.0;
    shell.side_panel(&mut m, [mid - door / 2.0, mid - gap / 4.0], [shell.skirt + 0.08, head], glass);
    shell.side_panel(&mut m, [mid + gap / 4.0, mid + door / 2.0], [shell.skirt + 0.08, head], glass);
    for (a, b) in [(from, mid - door / 2.0 - gap), (mid + door / 2.0 + gap, to)] {
        // single windows with body-coloured posts between them
        let count = (((b - a) / kit.num("tram.window")).round() as usize).max(1);
        let (pitch, post) = ((b - a) / count as f32, kit.num("tram.window_post") / 2.0);
        for i in 0..count {
            let z = a + pitch * i as f32;
            shell.side_panel(&mut m, [z + post, z + pitch - post], [sill, head], glass);
        }
    }
    // roof box with a darker lip towards the cab
    let (bx, by) = (w - edge - 0.22, kit.num("tram.roof_box"));
    let lip = kit.darker(roof, 1);
    m.bevel_box([-bx, h, z0 + 0.55], [bx, h + by, z1 - cab - 0.3], 0.05, roof, false);
    m.cuboid([-bx + 0.2, h, z1 - cab - 0.32], [bx - 0.2, h + by * 0.55, z1 - cab - 0.2], lip, false);
    // bogies behind the skirt
    for z in [z0 + 1.2, z1 - cab - 0.4] {
        m.cuboid([-w + 0.12, 0.02, z - 0.75], [w - 0.12, shell.floor, z + 0.75], kit.color("tram.bogie"), true);
    }
    m
}

/// Folding bellows between the sections: ribs alternately wide and narrow.
fn bellows(m: &mut Mesh, kit: &Kit, half: f32) {
    let (w, h) = (kit.num("tram.width") / 2.0, kit.num("tram.height"));
    let color = kit.color("tram.bellows");
    let ribs = 7;
    let step = 2.0 * half / ribs as f32;
    for i in 0..ribs {
        let (inset, tone) = if i % 2 == 0 { (0.04, color) } else { (0.12, kit.darker(color, 1)) };
        let z = -half + step * i as f32;
        m.cuboid([-w + inset, 0.3, z], [w - inset, h - inset, z + step], tone, false);
    }
}

/// The tram's pantograph on its roof box at `z`.
fn pantograph(m: &mut Mesh, kit: &Kit, z: f32) {
    let base = kit.num("tram.height") + kit.num("tram.roof_box");
    pantograph_on(m, [0.0, base, z], kit.num("tram.pantograph_height"), kit.color("tram.pantograph"), kit.color("tram.light"));
}

/// Single-arm pantograph standing on a roof at `at`, reaching `reach` up:
/// base frame on four insulators, lower and upper arm, contact strip with
/// turned-down horns.
pub(crate) fn pantograph_on(m: &mut Mesh, at: V3, reach: f32, color: u8, insulator: u8) {
    let (base, z, t) = (at[1], at[2], 0.05);
    let (half, foot) = (0.45, 0.75);
    // base frame on four insulators
    for x in [-half, half] {
        m.beam([x, base + 0.1, z - foot], [x, base + 0.1, z + foot], t, color);
        for dz in [-foot, foot] {
            m.cuboid([x - 0.04, base, z + dz - 0.04], [x + 0.04, base + 0.1, z + dz + 0.04], insulator, false);
        }
    }
    m.beam([-half, base + 0.1, z - foot], [half, base + 0.1, z - foot], t, color);
    m.beam([-half, base + 0.1, z + foot], [half, base + 0.1, z + foot], t, color);
    // arms: up and back to the knee, then forward to the head
    let (hinge, knee, head): (V3, V3, V3) = ([0.0, base + 0.12, z + foot], [0.0, base + reach * 0.5, z - foot * 0.9], [0.0, base + reach, z + foot * 0.35]);
    for x in [-0.14f32, 0.14] {
        m.beam([x * 2.0, hinge[1], hinge[2]], [x, knee[1], knee[2]], t, color);
    }
    m.beam([-0.14, knee[1], knee[2]], [0.14, knee[1], knee[2]], t, color);
    m.beam(knee, head, t, color);
    // contact strips
    for dz in [-0.14f32, 0.14] {
        let zc = head[2] + dz;
        m.beam([-0.6, head[1], zc], [0.6, head[1], zc], t * 0.8, color);
        for side in [-1.0f32, 1.0] {
            m.beam([side * 0.6, head[1], zc], [side * 0.82, head[1] - 0.12, zc], t * 0.8, color);
        }
    }
    m.beam([0.0, head[1], head[2] - 0.14], [0.0, head[1], head[2] + 0.14], t, color);
}
