//! Cobbles laid in rings round a wide kerb arc, as at the corners of old
//! streets (the street comparison against referenzen/stadtbild/05).

use crate::kit::Kit;
use crate::mesh::Mesh;

/// Cobbles in rings round a kerb arc: a quarter annulus from radius `r0` to
/// `r1` round the centre of the arc of [`crate::paving::kerb_corner`] with
/// radius `r0`, in the same frame, so both are placed alike. The rows run round
/// the arc: u is the length along the arc at the kerb, v the distance out
/// from it, so the pattern's rows follow the bend as on old streets.
/// `scale` stretches the pattern (2.0: stones and joints twice as large).
pub fn cobble_ring(kit: &Kit, r0: f32, r1: f32, scale: f32) -> Mesh {
    use crate::pattern::Pattern;
    let mut m = Mesh::new();
    let color = kit.color("paving.cobble");
    let n = kit.num("paving.corner_segments").max(2.0) as usize * 2;
    let at = |r: f32, k: usize| {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / n as f32;
        [-r0 + r * a.sin(), 0.0, -r0 + r * a.cos()]
    };
    let u = |k: usize| r0 * std::f32::consts::FRAC_PI_2 * k as f32 / n as f32;
    let v = r1 - r0;
    for k in 0..n {
        let (a0, a1, b0, b1) = (at(r0, k), at(r0, k + 1), at(r1, k), at(r1, k + 1));
        let (ua, ub) = (u(k), u(k + 1));
        // faces up: wound so the normal points to +Y
        let (ua, ub, v) = (ua / scale, ub / scale, v / scale);
        m.tri_patterned([a0, b0, b1], color, Pattern::CobbleRows, [[ua, 0.0], [ua, v], [ub, v]]);
        m.tri_patterned([a0, b1, a1], color, Pattern::CobbleRows, [[ua, 0.0], [ub, v], [ub, 0.0]]);
    }
    m
}

/// The dark gutter line at the foot of a kerb arc of radius `r` (in the
/// frame of [`cobble_ring`]), `road.gutter_width` wide, in `road.gutter`.
pub fn gutter_ring(kit: &Kit, r: f32) -> Mesh {
    let mut m = Mesh::new();
    let (w, color) = (kit.num("road.gutter_width"), kit.color("road.gutter"));
    let n = kit.num("paving.corner_segments").max(2.0) as usize * 2;
    let at = |rr: f32, k: usize| {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / n as f32;
        [-r + rr * a.sin(), 0.0, -r + rr * a.cos()]
    };
    for k in 0..n {
        m.quad(at(r, k), at(r + w, k), at(r + w, k + 1), at(r, k + 1), color);
    }
    m
}

/// Cobbles in rows over `w` by `d` as [`crate::paving::cobbles`], the
/// pattern stretched by `scale` (2.0: stones and joints twice as large), to
/// try larger stones against the reference before the pattern module has
/// its own.
pub fn cobbles_scaled(kit: &Kit, w: f32, d: f32, scale: f32) -> Mesh {
    let mut m = crate::paving::cobbles(kit, w, d, false);
    for uv in &mut m.uvs {
        *uv = [uv[0] / scale, uv[1] / scale];
    }
    m
}
