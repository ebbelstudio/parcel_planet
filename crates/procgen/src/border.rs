//! Things that show a country on the ground: its flag, border stones, the
//! boom gate of a customs post and the sign at a crossing.
//!
//! A flag is two or three fields in the country colour and a neutral, plus
//! an emblem for the lead biome. The design follows from world seed and
//! country number alone. Sizes and colours are data (`border.*`, `flag.*`
//! in `procgen.ron`).

use crate::kit::Kit;
use crate::mesh::{Mesh, V3};
use crate::rng::Rng;

/// How the fields of a flag are cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Two horizontal stripes.
    Halves,
    /// Three horizontal stripes, the outer two alike.
    Bands,
    /// Three vertical stripes, the outer two alike.
    Pales,
    /// One colour with a stripe at the hoist.
    Hoist,
}

impl Layout {
    pub const ALL: [Layout; 4] = [Layout::Halves, Layout::Bands, Layout::Pales, Layout::Hoist];
}

/// Emblem in the middle of a flag, one per habitable biome.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emblem {
    Diamond,
    Cross,
    Disc,
    Ring,
    Triangle,
}

impl Emblem {
    pub const ALL: [Emblem; 5] = [
        Emblem::Diamond,
        Emblem::Cross,
        Emblem::Disc,
        Emblem::Ring,
        Emblem::Triangle,
    ];

    /// The emblem of the lead biome with this index; the caller keeps the
    /// order of its biome list.
    pub fn of_biome(index: usize) -> Emblem {
        Self::ALL[index % Self::ALL.len()]
    }
}

/// The flag of one country.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlagDesign {
    pub layout: Layout,
    /// The country colour (palette index).
    pub main: u8,
    /// The neutral beside it.
    pub second: u8,
    pub emblem: Emblem,
    /// Colour of the emblem: the one of main and second it does not lie on.
    pub emblem_color: u8,
}

/// The country colour of country number `country`: one of the fixed
/// colours of the set `country.main`, each used once for up to that many
/// countries. The world seed turns the order.
pub fn country_color(kit: &Kit, seed: u64, country: u8) -> u8 {
    let set = kit.colors("country.main");
    let turn = Rng::for_object(seed, "country_colors", &[]).below(set.len());
    set[(usize::from(country) + turn) % set.len()]
}

/// Flag of country `country` with lead biome `biome` (index into the
/// caller's biome list).
pub fn flag_design(kit: &Kit, seed: u64, country: u8, biome: usize) -> FlagDesign {
    let mut rng = Rng::for_object(seed, "flag", &[u64::from(country)]);
    let layout = *rng.pick(&Layout::ALL);
    let main = country_color(kit, seed, country);
    let second = *rng.pick(kit.colors("flag.second"));
    // the emblem sits in the middle: on the second colour for bands and
    // pales, on the main colour otherwise
    let emblem_color = match layout {
        Layout::Bands | Layout::Pales => main,
        Layout::Halves | Layout::Hoist => second,
    };
    FlagDesign {
        layout,
        main,
        second,
        emblem: Emblem::of_biome(biome),
        emblem_color,
    }
}

/// Colour of the flag field at `u` (0 hoist to 1 fly) and `v` (0 bottom to 1 top).
fn field(d: &FlagDesign, u: f32, v: f32) -> u8 {
    match d.layout {
        Layout::Halves => {
            if v >= 0.5 {
                d.main
            } else {
                d.second
            }
        }
        Layout::Bands => {
            if (1.0 / 3.0..2.0 / 3.0).contains(&v) {
                d.second
            } else {
                d.main
            }
        }
        Layout::Pales => {
            if (1.0 / 3.0..2.0 / 3.0).contains(&u) {
                d.second
            } else {
                d.main
            }
        }
        Layout::Hoist => {
            if u < 0.25 {
                d.second
            } else {
                d.main
            }
        }
    }
}

/// Outline of an emblem around the origin with radius 1 (convex, x right, y up).
fn emblem_outline(e: Emblem) -> Vec<[f32; 2]> {
    let circle = |n: usize, r: f32| -> Vec<[f32; 2]> {
        (0..n)
            .map(|k| {
                let a = std::f32::consts::TAU * k as f32 / n as f32;
                [r * a.cos(), r * a.sin()]
            })
            .collect()
    };
    match e {
        Emblem::Diamond => vec![[0.0, -1.0], [0.7, 0.0], [0.0, 1.0], [-0.7, 0.0]],
        Emblem::Triangle => vec![[-0.9, -0.7], [0.9, -0.7], [0.0, 0.9]],
        Emblem::Disc | Emblem::Ring => circle(8, 0.85),
        // the upright of the cross; the bar is added by the caller
        Emblem::Cross => vec![[-0.25, -0.9], [0.25, -0.9], [0.25, 0.9], [-0.25, 0.9]],
    }
}

/// A flat convex polygon as two faces, `lift` in front of and behind z = 0.
fn both_sides(m: &mut Mesh, pts: &[V3], lift: f32, color: u8) {
    for i in 1..pts.len().saturating_sub(1) {
        let p = |k: usize, z: f32| [pts[k][0], pts[k][1], z];
        m.tri(p(0, lift), p(i, lift), p(i + 1, lift), color);
        m.tri(p(0, -lift), p(i + 1, -lift), p(i, -lift), color);
    }
}

/// The part of a convex polygon between `x0` and `x1`.
fn clip_x(pts: &[V3], x0: f32, x1: f32) -> Vec<V3> {
    let cut = |pts: &[V3], keep: &dyn Fn(f32) -> bool, x: f32| -> Vec<V3> {
        let mut out = Vec::new();
        for i in 0..pts.len() {
            let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
            if keep(a[0]) {
                out.push(a);
            }
            if keep(a[0]) != keep(b[0]) {
                let t = (x - a[0]) / (b[0] - a[0]);
                out.push([x, a[1] + (b[1] - a[1]) * t, a[2]]);
            }
        }
        out
    };
    let left = cut(pts, &|x| x >= x0, x0);
    cut(&left, &|x| x <= x1, x1)
}

/// The cloth of a flag: hoist on x = 0, bottom on y = 0, `w` wide and `h`
/// high, seen from both sides. It waves as a function of `t` (seconds) and
/// `wind` (0 calm to 1 strong); the hoist edge stays put.
pub fn flag_cloth(kit: &Kit, d: &FlagDesign, w: f32, h: f32, wind: f32, t: f32) -> Mesh {
    let mut m = Mesh::new();
    let (nx, ny) = (
        kit.num("flag.cells_x") as usize,
        kit.num("flag.cells_y") as usize,
    );
    // the two faces lie a hair apart so they never fight for the same depth
    let half = kit.num("flag.thickness") / 2.0;
    for ix in 0..nx {
        for iy in 0..ny {
            let (u0, u1) = (ix as f32 / nx as f32, (ix + 1) as f32 / nx as f32);
            let (v0, v1) = (iy as f32 / ny as f32, (iy + 1) as f32 / ny as f32);
            let color = field(d, (u0 + u1) / 2.0, (v0 + v1) / 2.0);
            let quad = [
                [u0 * w, v0 * h, 0.0],
                [u1 * w, v0 * h, 0.0],
                [u1 * w, v1 * h, 0.0],
                [u0 * w, v1 * h, 0.0],
            ];
            both_sides(&mut m, &quad, half, color);
        }
    }
    // the emblem sits in the middle of one field: on two halves that is the
    // upper one at the hoist, and it is smaller there
    let (centre, r) = match d.layout {
        Layout::Halves => (
            [w * 0.25, h * 0.75],
            h * kit.num("flag.emblem_size") / 4.0 * 1.4,
        ),
        Layout::Hoist => ([w * 0.625, h / 2.0], h * kit.num("flag.emblem_size") / 2.0),
        Layout::Bands | Layout::Pales => {
            ([w / 2.0, h / 2.0], h * kit.num("flag.emblem_size") / 2.0)
        }
    };
    let lift = half + kit.num("flag.emblem_lift");
    let place = |pts: Vec<[f32; 2]>| -> Vec<V3> {
        pts.iter()
            .map(|p| [centre[0] + p[0] * r, centre[1] + p[1] * r, 0.0])
            .collect()
    };
    // the cloth bends at the column edges only, so an emblem is cut into
    // the columns it covers and every piece lies flat on its column
    let mut lay = |pts: Vec<V3>, lift: f32, color: u8| {
        for ix in 0..nx {
            let piece = clip_x(
                &pts,
                ix as f32 / nx as f32 * w,
                (ix + 1) as f32 / nx as f32 * w,
            );
            both_sides(&mut m, &piece, lift, color);
        }
    };
    lay(place(emblem_outline(d.emblem)), lift, d.emblem_color);
    match d.emblem {
        Emblem::Cross => lay(
            place(vec![[-0.9, -0.25], [0.9, -0.25], [0.9, 0.25], [-0.9, 0.25]]),
            lift,
            d.emblem_color,
        ),
        Emblem::Ring => {
            let hole: Vec<[f32; 2]> = emblem_outline(Emblem::Disc)
                .iter()
                .map(|p| [p[0] * 0.5, p[1] * 0.5])
                .collect();
            lay(
                place(hole),
                lift + kit.num("flag.emblem_lift"),
                field(d, centre[0] / w, centre[1] / h),
            );
        }
        _ => {}
    }
    let (amp, waves, speed) = (
        kit.num("flag.wave_amp") * wind.clamp(0.0, 1.0),
        kit.num("flag.waves"),
        kit.num("flag.wave_speed"),
    );
    let wave = |u: f32| amp * h * u * (std::f32::consts::TAU * (waves * u - speed * t)).sin();
    m.deform(|p| {
        // straight between the column edges
        let x = (p[0] / w * nx as f32).clamp(0.0, nx as f32);
        let (i, f) = (
            x.floor().min(nx as f32 - 1.0),
            x - x.floor().min(nx as f32 - 1.0),
        );
        [
            p[0],
            p[1],
            p[2] + wave(i / nx as f32) * (1.0 - f) + wave((i + 1.0) / nx as f32) * f,
        ]
    });
    m
}

/// Flag on its pole, the pole on the origin, the cloth flying towards +X.
/// Socket `socket_flag` marks the lower hoist corner.
pub fn flag_pole(kit: &Kit, d: &FlagDesign, wind: f32, t: f32) -> Mesh {
    let mut m = Mesh::new();
    let (h, r) = (kit.num("flag.pole_height"), kit.num("flag.pole_radius"));
    let (fw, fh) = (kit.num("flag.width"), kit.num("flag.height"));
    let pole = kit.color("flag.pole");
    m.cylinder([0.0; 3], r * 2.2, r * 1.8, 0.2, 6, pole, true);
    m.cylinder([0.0, 0.2, 0.0], r, r * 0.8, h - 0.2, 6, pole, true);
    m.cylinder(
        [0.0, h, 0.0],
        r * 1.6,
        r * 0.4,
        r * 2.5,
        6,
        kit.color("flag.finial"),
        true,
    );
    let hoist = [r, h - fh - 0.1, 0.0];
    let mut cloth = flag_cloth(kit, d, fw, fh, wind, t);
    cloth.deform(|p| [p[0] + hoist[0], p[1] + hoist[1], p[2]]);
    m.extend(&cloth);
    m.socket("socket_flag", hoist, [0.0, 0.0, 1.0]);
    m
}

/// Border stone on the origin. The face towards -Z carries the colour of
/// the country on that side (`near`), the face towards +Z the other one
/// (`far`); the border line runs along X through the stone.
pub fn border_stone(kit: &Kit, near: u8, far: u8) -> Mesh {
    let mut m = Mesh::new();
    let (w, h) = (
        kit.num("border.stone_width"),
        kit.num("border.stone_height"),
    );
    let stone = kit.color("border.stone");
    let b = kit.num("bevel.wall");
    m.bevel_box(
        [-w / 2.0, 0.0, -w / 2.0],
        [w / 2.0, h, w / 2.0],
        b,
        stone,
        false,
    );
    m.cylinder(
        [0.0, h, 0.0],
        w * 0.45,
        w * 0.2,
        w * 0.3,
        4,
        kit.color("border.stone_cap"),
        true,
    );
    // a plate in each country's colour on its side
    let (pw, p0, p1, z) = (w * 0.3, h * 0.55, h * 0.85, w / 2.0 + 0.005);
    m.quad([-pw, p0, z], [pw, p0, z], [pw, p1, z], [-pw, p1, z], far);
    m.quad(
        [pw, p0, -z],
        [-pw, p0, -z],
        [-pw, p1, -z],
        [pw, p1, -z],
        near,
    );
    m
}

/// Boom gate of a customs post: the post stands on the origin, the boom
/// closes the lane towards +X. `open` runs from 0 (down) to 1 (upright).
/// Socket `socket_tip` follows the end of the boom.
pub fn boom_gate(kit: &Kit, lane: f32, open: f32) -> Mesh {
    let mut m = Mesh::new();
    let (ph, pw) = (
        kit.num("border.gate_post_height"),
        kit.num("border.gate_post_width"),
    );
    let t = kit.num("border.boom_thickness");
    m.bevel_box(
        [-pw / 2.0, 0.0, -pw / 2.0],
        [pw / 2.0, ph, pw / 2.0],
        kit.num("bevel.wall"),
        kit.color("border.gate_post"),
        false,
    );
    let a = open.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    let pivot = [0.0, ph - t, pw / 2.0 + t / 2.0];
    let at = |s: f32| -> V3 { [pivot[0] + s * a.cos(), pivot[1] + s * a.sin(), pivot[2]] };
    // short counterweight behind the pivot, then striped sections
    let back = kit.num("border.boom_back");
    m.beam_wh(
        at(-back),
        at(0.0),
        t * 1.6,
        t * 1.6,
        kit.color("border.gate_post"),
    );
    let stripe = kit.num("border.boom_stripe");
    let n = ((lane / stripe).ceil() as usize).max(1);
    let stripes = [kit.color("border.boom_a"), kit.color("border.boom_b")];
    for i in 0..n {
        let (s0, s1) = (lane * i as f32 / n as f32, lane * (i + 1) as f32 / n as f32);
        m.beam_wh(at(s0), at(s1), t, t, stripes[i % 2]);
    }
    m.socket("socket_tip", at(lane), [a.cos(), a.sin(), 0.0]);
    m
}

/// Sign at a crossing: a board on two legs facing +Z, with a band in the
/// colour of the country the traveller enters. Socket `socket_text` marks
/// the board for the welcome text.
pub fn crossing_sign(kit: &Kit, country: u8) -> Mesh {
    let mut m = Mesh::new();
    let (w, h, lift) = (
        kit.num("border.sign_width"),
        kit.num("border.sign_height"),
        kit.num("border.sign_lift"),
    );
    let frame = kit.color("border.sign_frame");
    for x in [-w * 0.35, w * 0.35] {
        m.cuboid(
            [x - 0.06, 0.0, -0.1],
            [x + 0.06, lift + 0.1, 0.0],
            frame,
            false,
        );
    }
    m.bevel_box(
        [-w / 2.0, lift, -0.1],
        [w / 2.0, lift + h, 0.0],
        0.02,
        kit.color("border.sign_board"),
        true,
    );
    let band = h * kit.num("border.sign_band");
    m.quad(
        [-w / 2.0 + 0.05, lift + h - band, 0.01],
        [w / 2.0 - 0.05, lift + h - band, 0.01],
        [w / 2.0 - 0.05, lift + h - 0.05, 0.01],
        [-w / 2.0 + 0.05, lift + h - 0.05, 0.01],
        country,
    );
    m.socket(
        "socket_text",
        [0.0, lift + (h - band) / 2.0, 0.02],
        [0.0, 0.0, 1.0],
    );
    m
}
