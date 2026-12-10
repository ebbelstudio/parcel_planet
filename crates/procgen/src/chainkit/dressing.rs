//! What shows a firm on the street: the awning over a shopfront, the
//! partner sign that sticks out from a wall and the flag at the gate. The
//! faces in the firm colour use the slot of the role (`chain.awning`,
//! `chain.partner_sign`, `chain.flag` point to `firm_primary`); logos go on
//! as decals at the `socket_logo_*` points.

use crate::kit::Kit;
use crate::mesh::{add, cross, norm, scale, sub, Mesh, V3};

/// Awning `w` wide. Origin on the wall at its top back edge (where it hangs
/// from `socket_awning`); it falls `chain.awning_fall` over
/// `chain.awning_reach` towards +Z and ends in a valance. Two arms hold it.
/// `socket_logo_front` sits in the middle of the sloped cloth.
pub fn awning(kit: &Kit, w: f32) -> Mesh {
    let mut m = Mesh::new();
    let (reach, fall, val) = (kit.num("chain.awning_reach"), kit.num("chain.awning_fall"), kit.num("chain.awning_valance"));
    let (cloth, arm) = (kit.color("chain.awning"), kit.color("chain.awning_arm"));
    let hw = w / 2.0;
    let t = 0.03;
    // the sloped cloth as a thin slab
    let top = [[-hw, 0.0, 0.0], [hw, 0.0, 0.0], [hw, -fall, reach], [-hw, -fall, reach]];
    let low: Vec<V3> = top.iter().map(|p| [p[0], p[1] - t, p[2]]).collect();
    let centre = [0.0, -fall / 2.0 - t / 2.0, reach / 2.0];
    m.convex_quad(top, centre, cloth);
    m.convex_quad([low[0], low[1], low[2], low[3]], centre, cloth);
    m.convex_quad([top[0], top[1], low[1], low[0]], centre, cloth);
    m.convex_quad([top[1], top[2], low[2], low[1]], centre, cloth);
    m.convex_quad([top[3], top[0], low[0], low[3]], centre, cloth);
    // valance hanging from the front edge
    m.cuboid([-hw, -fall - val, reach - t], [hw, -fall, reach], cloth, true);
    for x in [-hw + 0.1, hw - 0.1] {
        m.beam([x, -fall - 0.15, 0.0], [x, -fall - 0.01, reach - 0.05], 0.035, arm);
    }
    let mid = scale(add(top[0], top[2]), 0.5);
    let n = norm(cross(sub(top[3], top[0]), sub(top[1], top[0])));
    m.socket("socket_logo_front", add(mid, scale(n, 0.001)), n);
    m
}

/// Partner sign: a board on a bracket sticking out from the wall, seen from
/// both directions along the street. Origin on the wall at the top of the
/// board (mounts at `socket_partner_*`); the board stands `chain.partner_arm`
/// off the wall on two pins, its faces to -X and +X carry `socket_logo_left` and
/// `socket_logo_right`.
pub fn partner_sign(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (bw, bh, arm) = (kit.num("chain.partner_w"), kit.num("chain.partner_h"), kit.num("chain.partner_arm"));
    let (board, bracket) = (kit.color("chain.partner_sign"), kit.color("chain.bracket"));
    let t = 0.06;
    // held off the wall by two pins (reference stadtbild/07-postschalter-kiosk)
    let (z0, z1) = (arm, arm + bw);
    for y in [-bh * 0.25, -bh * 0.75] {
        m.cuboid([-0.05, y - 0.05, 0.0], [0.05, y + 0.05, 0.02], bracket, true);
        m.beam([0.0, y, 0.02], [0.0, y, z0 + 0.02], 0.03, bracket);
    }
    m.bevel_box([-t / 2.0, -bh, z0], [t / 2.0, 0.0, z1], 0.05, board, true);
    let c = [0.0, -bh / 2.0, (z0 + z1) / 2.0];
    m.socket("socket_logo_left", [-t / 2.0 - 0.001, c[1], c[2]], [-1.0, 0.0, 0.0]);
    m.socket("socket_logo_right", [t / 2.0 + 0.001, c[1], c[2]], [1.0, 0.0, 0.0]);
    m
}

/// Flag in the firm colour at a site's gate: footing, mast and a plain
/// cloth without pattern (unlike a country's flag), flying towards +X. It
/// waves as a function of `wind` (0 to 1) and time `t` in seconds like the
/// country flags (`flag.wave_*`); the hoist edge stays on the mast.
/// `socket_logo_front` and `socket_logo_back` lie in the middle of the
/// cloth at rest.
pub fn firm_flag(kit: &Kit, wind: f32, t: f32) -> Mesh {
    let mut m = Mesh::new();
    let (h, r, base) = (kit.num("firmflag.pole_h"), kit.num("firmflag.pole_r"), kit.num("firmflag.base"));
    let (cw, ch) = (kit.num("firmflag.cloth_w"), kit.num("firmflag.cloth_h"));
    m.bevel_box([-base / 2.0, 0.0, -base / 2.0], [base / 2.0, 0.15, base / 2.0], 0.03, kit.color("chain.flag_base"), false);
    let pole = kit.color("chain.flag_pole");
    m.cylinder([0.0, 0.15, 0.0], r, r * 0.75, h - 0.15, 8, pole, true);
    m.cylinder([0.0, h, 0.0], r * 1.5, r * 0.4, r * 2.5, 6, kit.color("chain.flag_finial"), true);
    // cloth: columns along x, two faces a hair apart
    let mut cloth = Mesh::new();
    let nx = kit.num("firmflag.cells_x").max(1.0) as usize;
    let half = kit.num("flag.thickness") / 2.0;
    let col = kit.color("chain.flag");
    let (y0, x0) = (h - ch - 0.1, r);
    for i in 0..nx {
        let (u0, u1) = (x0 + cw * i as f32 / nx as f32, x0 + cw * (i + 1) as f32 / nx as f32);
        cloth.quad([u0, y0, half], [u1, y0, half], [u1, y0 + ch, half], [u0, y0 + ch, half], col);
        cloth.quad([u1, y0, -half], [u0, y0, -half], [u0, y0 + ch, -half], [u1, y0 + ch, -half], col);
    }
    let mid = [x0 + cw / 2.0, y0 + ch / 2.0];
    cloth.socket("socket_logo_front", [mid[0], mid[1], half + 0.001], [0.0, 0.0, 1.0]);
    cloth.socket("socket_logo_back", [mid[0], mid[1], -half - 0.001], [0.0, 0.0, -1.0]);
    let (amp, waves, speed) = (kit.num("flag.wave_amp") * wind.clamp(0.0, 1.0), kit.num("flag.waves"), kit.num("flag.wave_speed"));
    let wave = |u: f32| amp * ch * u * (std::f32::consts::TAU * (waves * u - speed * t)).sin();
    cloth.deform(|p| {
        let u = ((p[0] - x0) / cw).clamp(0.0, 1.0);
        [p[0], p[1], p[2] + wave(u)]
    });
    m.extend(&cloth);
    m
}
