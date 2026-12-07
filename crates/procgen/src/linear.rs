//! Everything that follows a line: fences, hedges, walls, power lines, street
//! lamps and railway track.
//!
//! Input is a polyline on the ground (x, z in metres); output a mesh in the
//! same coordinates. Posts, pillars, poles and sleepers sit at fixed spacing
//! along the arc length, so a line cut into pieces looks the same as one
//! drawn whole.

use crate::kit::Kit;
use crate::mesh::{
    Band, Mesh, V3, add, cross, extrude, len, lerp, norm, path_length, point_at, sample_path,
    scale, sub,
};
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Boundary {
    /// Wooden picket fence.
    Picket,
    /// Post-and-rail fence for pastures.
    Rail,
    /// Clipped hedge.
    Hedge,
    /// Brick wall with a concrete cap and pillars.
    BrickWall,
    /// Dry stone wall of irregular blocks.
    StoneWall,
}

impl Boundary {
    pub const ALL: [Boundary; 5] = [
        Boundary::Picket,
        Boundary::Rail,
        Boundary::Hedge,
        Boundary::BrickWall,
        Boundary::StoneWall,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Boundary::Picket => "picket",
            Boundary::Rail => "rail",
            Boundary::Hedge => "hedge",
            Boundary::BrickWall => "brick_wall",
            Boundary::StoneWall => "stone_wall",
        }
    }
}

/// Positions every `spacing` metres along the line (both ends included).
fn stations(points: &[[f32; 2]], spacing: f32) -> Vec<(V3, V3)> {
    let total = path_length(points);
    let n = (total / spacing).round().max(1.0) as usize;
    (0..=n)
        .map(|i| point_at(points, total * i as f32 / n as f32))
        .collect()
}

fn right_of(dir: V3) -> V3 {
    norm(cross(dir, [0.0, 1.0, 0.0]))
}

/// A boundary along `points`. `decay` 0..2 tilts posts, drops pickets and
/// lets hedges grow ragged.
pub fn boundary(
    kit: &Kit,
    seed: u64,
    kind: Boundary,
    points: &[[f32; 2]],
    decay: u8,
    key: u64,
) -> Mesh {
    let mut m = Mesh::new();
    if points.len() < 2 {
        return m;
    }
    let mut rng = Rng::for_object(seed, "boundary", &[kind as u64, key]);
    let k = kind.key();
    let h = kit.num(&format!("boundary.{k}.height"));
    let decay = decay.min(2);
    let loss = kit.num("boundary.decay_loss") * f32::from(decay);
    let tilt = kit.num("boundary.decay_tilt") * f32::from(decay);
    match kind {
        Boundary::Picket | Boundary::Rail => {
            let wood = kit.darker(kit.color(&format!("boundary.{k}")), decay);
            let post = kit.num(&format!("boundary.{k}.post_spacing"));
            let st = stations(points, post);
            let mut tops = Vec::new();
            for &(p, dir) in &st {
                let lean = add(
                    scale(right_of(dir), rng.range(-tilt, tilt)),
                    scale(dir, rng.range(-tilt, tilt)),
                );
                let top = add(add(p, [0.0, h * 1.05, 0.0]), scale(lean, h));
                m.beam(p, top, 0.1, wood);
                tops.push((p, top));
            }
            let rails: &[f32] = if kind == Boundary::Rail {
                &[0.45, 0.85]
            } else {
                &[0.3, 0.75]
            };
            for w in tops.windows(2) {
                let ((pa, ta), (pb, tb)) = (w[0], w[1]);
                for &r in rails {
                    if rng.chance(loss * 0.5) {
                        continue;
                    }
                    m.beam_wh(lerp(pa, ta, r), lerp(pb, tb, r), 0.04, 0.09, wood);
                }
                if kind == Boundary::Picket {
                    let span = len(sub(pb, pa));
                    let gap = kit.num("boundary.picket.spacing");
                    let n = (span / gap).floor() as usize;
                    let side = scale(right_of(norm(sub(pb, pa))), 0.06);
                    for i in 1..n {
                        if rng.chance(loss) {
                            continue;
                        }
                        let t = i as f32 / n as f32;
                        let foot = add(lerp(pa, pb, t), side);
                        let ph = h * 0.92;
                        let dir = norm(sub(pb, pa));
                        let half = scale(dir, 0.045);
                        let s = scale(right_of(dir), 0.012);
                        // flat board with a pointed top
                        let (a, b) = (sub(foot, half), add(foot, half));
                        let (c, d) = (add(b, [0.0, ph, 0.0]), add(a, [0.0, ph, 0.0]));
                        let tip = add(foot, [0.0, ph + 0.08, 0.0]);
                        for (o, flip) in [(s, true), (scale(s, -1.0), false)] {
                            let (a, b, c, d, tip) =
                                (add(a, o), add(b, o), add(c, o), add(d, o), add(tip, o));
                            if flip {
                                m.quad(a, b, c, d, wood);
                                m.tri(d, c, tip, wood);
                            } else {
                                m.quad(b, a, d, c, wood);
                                m.tri(c, d, tip, wood);
                            }
                        }
                    }
                }
            }
        }
        Boundary::Hedge => {
            let w = kit.num("boundary.hedge.width");
            let leaf_c = kit.color("boundary.hedge");
            let top_c = kit.color("boundary.hedge_top");
            let seg = kit.num("boundary.hedge.segment");
            let st = stations(points, seg);
            let rag = kit.num("boundary.hedge.ragged") * (1.0 + 2.0 * f32::from(decay));
            for win in st.windows(2) {
                let ((a, _), (b, _)) = (win[0], win[1]);
                let dir = norm(sub(b, a));
                let r = scale(right_of(dir), w / 2.0 + rng.range(-rag, rag));
                let hh = h + rng.range(-rag, rag) * 2.0;
                let bevel = w * 0.2;
                let (a2, b2) = (sub(a, scale(dir, 0.02)), add(b, scale(dir, 0.02)));
                // body with a bevelled top edge: two sides, two bevels, top
                let lo = |p: V3, s: f32| add(p, scale(r, s));
                let up = |p: V3, s: f32, y: f32| add(add(p, scale(r, s)), [0.0, y, 0.0]);
                m.quad(
                    lo(a2, 1.0),
                    lo(b2, 1.0),
                    up(b2, 1.0, hh - bevel),
                    up(a2, 1.0, hh - bevel),
                    leaf_c,
                );
                m.quad(
                    lo(b2, -1.0),
                    lo(a2, -1.0),
                    up(a2, -1.0, hh - bevel),
                    up(b2, -1.0, hh - bevel),
                    leaf_c,
                );
                m.quad(
                    up(a2, 1.0, hh - bevel),
                    up(b2, 1.0, hh - bevel),
                    up(b2, 0.6, hh),
                    up(a2, 0.6, hh),
                    top_c,
                );
                m.quad(
                    up(b2, -1.0, hh - bevel),
                    up(a2, -1.0, hh - bevel),
                    up(a2, -0.6, hh),
                    up(b2, -0.6, hh),
                    top_c,
                );
                m.quad(
                    up(a2, 0.6, hh),
                    up(b2, 0.6, hh),
                    up(b2, -0.6, hh),
                    up(a2, -0.6, hh),
                    top_c,
                );
                // close both ends: neighbouring segments differ in width and height
                for (p, s) in [(a2, -1.0f32), (b2, 1.0)] {
                    let ring = [
                        lo(p, 1.0),
                        up(p, 1.0, hh - bevel),
                        up(p, 0.6, hh),
                        up(p, -0.6, hh),
                        up(p, -1.0, hh - bevel),
                        lo(p, -1.0),
                    ];
                    for i in 1..ring.len() - 1 {
                        if s > 0.0 {
                            m.tri(ring[0], ring[i + 1], ring[i], leaf_c);
                        } else {
                            m.tri(ring[0], ring[i], ring[i + 1], leaf_c);
                        }
                    }
                }
                if decay >= 1 && rng.chance(0.4) {
                    // shoots sticking out of an untended hedge
                    let p = add(lerp(a, b, rng.unit()), [0.0, hh * 0.8, 0.0]);
                    m.blob(p, [0.25, 0.3, 0.25], &mut rng, 0.3, leaf_c);
                }
            }
            // end caps
            for (p, d) in [(st[0].0, -1.0), (st[st.len() - 1].0, 1.0)] {
                let dir = scale(st[if d < 0.0 { 0 } else { st.len() - 1 }].1, d);
                let r = scale(right_of(dir), w / 2.0);
                let p = add(p, scale(dir, 0.02));
                m.quad(
                    add(p, r),
                    sub(p, r),
                    add(sub(p, r), [0.0, h, 0.0]),
                    add(add(p, r), [0.0, h, 0.0]),
                    leaf_c,
                );
            }
        }
        Boundary::BrickWall => {
            let w = kit.num("boundary.brick_wall.width");
            let wall_c = kit.darker(kit.color("boundary.brick_wall"), decay);
            let cap_c = kit.darker(kit.color("boundary.wall_cap"), decay.min(1));
            let path = sample_path(points);
            let cap = 0.08;
            extrude(
                &mut m,
                &path,
                &[Band {
                    x0: -w / 2.0,
                    x1: w / 2.0,
                    y: h - cap,
                    color: wall_c,
                }],
                &|_| 1.0,
            );
            for seg in path.windows(2) {
                let y = [0.0, h - cap / 2.0, 0.0];
                m.beam_wh(add(seg[0].pos, y), add(seg[1].pos, y), w + 0.08, cap, cap_c);
            }
            let pillar = kit.num("boundary.brick_wall.pillar_spacing");
            for (p, dir) in stations(points, pillar) {
                let s = w * 0.8;
                let r = right_of(dir);
                let corner = |x: f32, z: f32| add(add(p, scale(r, x)), scale(dir, z));
                let (lo, hi) = (corner(-s, -s), corner(s, s));
                let min = [lo[0].min(hi[0]), 0.0, lo[2].min(hi[2])];
                let max = [lo[0].max(hi[0]), h + 0.15, lo[2].max(hi[2])];
                m.cuboid(min, max, wall_c, false);
                m.cuboid(
                    [min[0] - 0.04, max[1], min[2] - 0.04],
                    [max[0] + 0.04, max[1] + 0.06, max[2] + 0.04],
                    cap_c,
                    false,
                );
            }
            if decay >= 1 {
                rubble(kit, &mut m, points, &mut rng, f32::from(decay), wall_c);
            }
        }
        Boundary::StoneWall => {
            let w = kit.num("boundary.stone_wall.width");
            let stone = kit.colors("boundary.stones");
            let total = path_length(points);
            let mut d = 0.0;
            let courses = 3;
            while d < total {
                let l = rng.range(0.5, 0.9);
                for c in 0..courses {
                    if c == courses - 1 && rng.chance(loss) {
                        continue;
                    }
                    let (p, dir) =
                        point_at(points, d + l / 2.0 + if c % 2 == 1 { l * 0.4 } else { 0.0 });
                    let y0 = h * c as f32 / courses as f32;
                    let ww = w * (1.0 - 0.15 * c as f32);
                    let hh = h / courses as f32 * rng.range(0.95, 1.2);
                    let mut block = Mesh::new();
                    let color = *rng.pick(stone);
                    block.blob(
                        [0.0, hh / 2.0, 0.0],
                        [l * 0.62, hh * 0.6, ww / 2.0],
                        &mut rng,
                        0.08,
                        color,
                    );
                    let yaw = dir[0].atan2(dir[2]) - std::f32::consts::FRAC_PI_2;
                    m.extend_placed(
                        &block,
                        &crate::mesh::Place::at(add(p, [0.0, y0, 0.0])).yaw(yaw),
                    );
                }
                d += l;
            }
        }
    }
    m
}

fn rubble(kit: &Kit, m: &mut Mesh, points: &[[f32; 2]], rng: &mut Rng, amount: f32, color: u8) {
    let total = path_length(points);
    let n = (total / kit.num("boundary.rubble_spacing") * amount) as usize;
    for _ in 0..n {
        let (p, dir) = point_at(points, rng.range(0.0, total));
        let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let c = add(p, scale(right_of(dir), side * rng.range(0.3, 0.7)));
        m.blob(add(c, [0.0, 0.06, 0.0]), [0.15, 0.1, 0.12], rng, 0.2, color);
    }
}

/// Power line along `points`: poles with a cross arm and three sagging wires.
pub fn power_line(kit: &Kit, seed: u64, points: &[[f32; 2]], key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "power_line", &[key]);
    let h = kit.num("pole.height");
    let arm = kit.num("pole.arm");
    let pole_c = kit.color("pole.wood");
    let wire_c = kit.color("pole.wire");
    let ins_c = kit.color("pole.insulator");
    let st = stations(points, kit.num("pole.spacing"));
    let mut tips: Vec<[V3; 3]> = Vec::new();
    for &(p, dir) in &st {
        let lean = scale(right_of(dir), rng.range(-0.03, 0.03) * h);
        let top = add(add(p, [0.0, h, 0.0]), lean);
        m.beam(p, top, kit.num("pole.thickness"), pole_c);
        let r = right_of(dir);
        let arm_y = add(top, [0.0, -0.4, 0.0]);
        m.beam_wh(
            add(arm_y, scale(r, -arm)),
            add(arm_y, scale(r, arm)),
            0.12,
            0.12,
            pole_c,
        );
        let mut t = [[0.0; 3]; 3];
        for (i, x) in [-arm * 0.85, 0.0, arm * 0.85].into_iter().enumerate() {
            let base = add(add(arm_y, scale(r, x)), [0.0, 0.06, 0.0]);
            m.cylinder(base, 0.05, 0.04, 0.18, 4, ins_c, true);
            t[i] = add(base, [0.0, 0.18, 0.0]);
        }
        // the middle wire hangs from the pole top instead of the arm
        tips.push(t);
    }
    let sag = kit.num("pole.sag");
    let segs = kit.num("pole.wire_segments") as usize;
    let thick = kit.num("pole.wire_thickness");
    for w in tips.windows(2) {
        for i in 0..3 {
            let (a, b) = (w[0][i], w[1][i]);
            let mut prev = a;
            for s in 1..=segs {
                let t = s as f32 / segs as f32;
                // parabola close to a catenary for small sag
                let p = add(lerp(a, b, t), [0.0, -4.0 * sag * t * (1.0 - t), 0.0]);
                m.beam(prev, p, thick, wire_c);
                prev = p;
            }
        }
    }
    m
}

/// One street lamp standing at the origin, its arm reaching towards +Z.
pub fn lamp(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "lamp", &[key]);
    let h = kit.num("lamp.height") * rng.range(0.95, 1.05);
    let post = kit.color("lamp.post");
    m.cylinder([0.0; 3], 0.16, 0.13, 0.4, 6, post, true);
    m.cylinder([0.0, 0.4, 0.0], 0.07, 0.05, h - 0.4, 6, post, true);
    let reach = kit.num("lamp.reach");
    let top = [0.0, h, 0.0];
    let bend = [0.0, h + 0.15, reach * 0.4];
    let head = [0.0, h + 0.1, reach];
    m.beam(top, bend, 0.07, post);
    m.beam(bend, head, 0.07, post);
    m.cylinder(add(head, [0.0, -0.22, 0.0]), 0.2, 0.08, 0.2, 6, post, true);
    m.cylinder(
        add(head, [0.0, -0.28, 0.0]),
        0.12,
        0.18,
        0.06,
        6,
        kit.color("lamp.light"),
        true,
    );
    m.socket(
        "socket_light",
        add(head, [0.0, -0.3, 0.0]),
        [0.0, -1.0, 0.0],
    );
    m
}

/// Lamps along a line at `lamp.spacing`, set back `offset` metres to the right
/// and facing the line (for a road: offset = half the road width).
pub fn lamps_along(kit: &Kit, seed: u64, points: &[[f32; 2]], offset: f32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let total = path_length(points);
    let spacing = kit.num("lamp.spacing");
    let n = (total / spacing).floor() as usize;
    for i in 0..=n {
        let (p, dir) = point_at(points, (i as f32 * spacing).min(total));
        let r = right_of(dir);
        let at = add(p, scale(r, offset));
        // the arm points back over the line (-right)
        let yaw = (-r[0]).atan2(-r[2]);
        let l = lamp(kit, seed, key.wrapping_mul(1000).wrapping_add(i as u64));
        m.extend_placed(&l, &crate::mesh::Place::at(at).yaw(yaw));
    }
    m
}

/// Railway track along `points`: ballast bed, sleepers and two rails.
/// `decay` darkens the ballast and lets weeds grow between the sleepers.
pub fn track(kit: &Kit, seed: u64, points: &[[f32; 2]], decay: u8, key: u64) -> Mesh {
    let mut m = Mesh::new();
    if points.len() < 2 {
        return m;
    }
    let mut rng = Rng::for_object(seed, "track", &[key]);
    let decay = decay.min(2);
    let path = sample_path(points);
    let bw = kit.num("track.ballast_width") / 2.0;
    let bh = kit.num("track.ballast_height");
    let ballast = kit.darker(kit.color("track.ballast"), decay.min(1));
    extrude(
        &mut m,
        &path,
        &[
            Band {
                x0: -bw,
                x1: -bw * 0.7,
                y: bh * 0.5,
                color: ballast,
            },
            Band {
                x0: -bw * 0.7,
                x1: bw * 0.7,
                y: bh,
                color: ballast,
            },
            Band {
                x0: bw * 0.7,
                x1: bw,
                y: bh * 0.5,
                color: ballast,
            },
        ],
        &|_| 1.0,
    );
    let gauge = kit.num("track.gauge") / 2.0;
    let sleeper_l = kit.num("track.sleeper_length") / 2.0;
    let sleeper_c = kit.darker(kit.color("track.sleeper"), decay);
    let total = path_length(points);
    let spacing = kit.num("track.sleeper_spacing");
    let mut d = spacing / 2.0;
    while d < total {
        let (p, dir) = point_at(points, d);
        let r = right_of(dir);
        let c = add(p, [0.0, bh, 0.0]);
        m.beam_wh(
            sub(c, scale(r, sleeper_l)),
            add(c, scale(r, sleeper_l)),
            0.24,
            0.12,
            sleeper_c,
        );
        if decay >= 1 && rng.chance(0.15 * f32::from(decay)) {
            crate::nature::tuft(
                &mut m,
                add(
                    add(c, scale(dir, spacing / 2.0)),
                    scale(r, rng.range(-0.5, 0.5)),
                ),
                0.3,
                &mut rng,
                kit.color("nature.weed"),
            );
        }
        d += spacing;
    }
    let rail_c = kit.color("track.rail");
    for side in [-gauge, gauge] {
        for w in path.windows(2) {
            let (a, b) = (w[0], w[1]);
            let y = [0.0, bh + 0.12 + 0.07, 0.0];
            m.beam_wh(
                add(add(a.pos, scale(a.right, side)), y),
                add(add(b.pos, scale(b.right, side)), y),
                0.07,
                0.14,
                rail_c,
            );
        }
    }
    m
}
