//! Paved surfaces of an old street as pieces: cobbles, the strip of small
//! stones in a sidewalk, grooved tram rails lying flush in the paving, and
//! a kerb sweeping round a corner. Every piece lies on y = 0 (its base) and
//! is centred on the origin unless said otherwise; lengths run along Z.

use crate::kit::Kit;
use crate::mesh::Mesh;
use crate::pattern::{self, Pattern};

fn rect(m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, color: u8) {
    m.quad([x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0], color);
}

/// Cobbled surface `w` wide and `d` long: one face that carries the
/// cobble pattern (`pattern::Pattern::CobbleRowsLarge`, or the arcs with `arcs`).
pub fn cobbles(kit: &Kit, w: f32, d: f32, arcs: bool) -> Mesh {
    let mut m = Mesh::new();
    rect(&mut m, -w / 2.0, -d / 2.0, w / 2.0, d / 2.0, 0.0, kit.color("paving.cobble"));
    m.set_pattern(0, if arcs { Pattern::CobbleArcs } else { Pattern::CobbleRowsLarge }, pattern::uv);
    m
}

/// The strip of small stones in a sidewalk, `len` long and
/// `paving.strip_width` wide.
pub fn strip(kit: &Kit, len: f32) -> Mesh {
    let mut m = Mesh::new();
    let w = kit.num("paving.strip_width") / 2.0;
    rect(&mut m, -w, -len / 2.0, w, len / 2.0, 0.0, kit.color("paving.strip"));
    m.set_pattern(0, Pattern::CobbleRowsLarge, pattern::uv);
    m
}

/// Sidewalk paving `w` wide and `d` long: large slabs.
pub fn slabs(kit: &Kit, w: f32, d: f32) -> Mesh {
    let mut m = Mesh::new();
    rect(&mut m, -w / 2.0, -d / 2.0, w / 2.0, d / 2.0, 0.0, kit.color("road.sidewalk"));
    m.set_pattern(0, Pattern::Slabs, pattern::uv);
    m
}

/// One tram track `len` long lying flush in the paving: two grooved rails
/// `track.gauge` apart, each a steel head with its groove on the inside.
pub fn tram_track(kit: &Kit, len: f32) -> Mesh {
    let mut m = Mesh::new();
    let g = kit.num("track.gauge") / 2.0;
    let (head, groove) = (kit.num("paving.rail_head"), kit.num("paving.rail_groove"));
    let lift = kit.num("road.paint_lift");
    let (steel, gap) = (kit.color("track.rail"), kit.color("paving.rail_groove"));
    for s in [-1.0f32, 1.0] {
        // head outside the gauge line, groove and guard inside it
        let x = |o: f32| s * (g + o);
        let mut band = |a: f32, b: f32, c: u8| rect(&mut m, x(a).min(x(b)), -len / 2.0, x(a).max(x(b)), len / 2.0, lift, c);
        band(0.0, head, steel);
        band(-groove, 0.0, gap);
        band(-groove - head / 2.0, -groove, steel);
    }
    m
}

/// A sidewalk corner with the kerb sweeping round it: the corner of the
/// two kerb lines lies at the origin, the sidewalk fills `size` metres
/// towards -X and -Z, the kerb turns with `radius`. The top lies at
/// `road.curb_height`.
pub fn kerb_corner(kit: &Kit, radius: f32, size: f32) -> Mesh {
    let mut m = Mesh::new();
    let (h, cw) = (kit.num("road.curb_height"), kit.num("road.curb_width"));
    let (walk, kerb) = (kit.color("road.sidewalk"), kit.color("road.curb"));
    let r = radius.min(size);
    let n = kit.num("paving.corner_segments").max(2.0) as usize;
    // the kerb line: along -X to the arc, round it, on along -Z
    let arc = |rr: f32, k: usize| {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / n as f32;
        [-r + rr * a.sin(), -r + rr * a.cos()]
    };
    let mut outer = vec![[-size, 0.0]];
    outer.extend((0..=n).map(|k| arc(r, k)));
    outer.push([0.0, -size]);
    let mut inner = vec![[-size, -cw]];
    inner.extend((0..=n).map(|k| arc((r - cw).max(0.0), k)));
    inner.push([-cw, -size]);
    let p = |q: [f32; 2], y: f32| [q[0], y, q[1]];
    for i in 0..outer.len() - 1 {
        // kerb top, its face down to the road, the sidewalk as a fan
        m.quad(p(inner[i], h), p(outer[i], h), p(outer[i + 1], h), p(inner[i + 1], h), kerb);
        m.quad(p(outer[i], h), p(outer[i], 0.0), p(outer[i + 1], 0.0), p(outer[i + 1], h), kerb);
        m.convex_tri(p([-size, -size], h), p(inner[i], h), p(inner[i + 1], h), [-size, h - 1.0, -size], walk);
    }
    m
}
