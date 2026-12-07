//! Building sites and decay as overlays over any building.
//!
//! The Meshy thread delivers each building only in its finished state. All
//! other states come from here, sized from the building's bounding box:
//!
//! - Foundation: excavation, slab growing with progress, rebar, site fence,
//!   material piles, site hut.
//! - Shell: raw concrete floors and walls with openings up to the progress
//!   height, scaffolding around it, a tower crane on tall buildings.
//! - Repair: scaffolding around the finished building (decay being fixed).
//! - Decay 1 and 2: boarded openings, ivy, weeds, rubble; the engine also
//!   darkens the building's colours one or two palette steps
//!   ([`Kit::darker`], table in `procgen.ron`).
//!
//! Pivot: bottom centre of the footprint, as for the buildings themselves.

use crate::kit::Kit;
use crate::mesh::{Mesh, V3, add};
use crate::rng::Rng;

/// The building's bounding box: width (x), depth (z), height (y), metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    pub w: f32,
    pub d: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SiteStage {
    Foundation,
    Shell,
}

/// The four facades: centre, outward normal, along-facade direction and length.
fn facades(fp: Footprint) -> [(V3, V3, V3, f32); 4] {
    let (hw, hd) = (fp.w / 2.0, fp.d / 2.0);
    [
        ([0.0, 0.0, hd], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], fp.w),
        ([0.0, 0.0, -hd], [0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], fp.w),
        ([hw, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0], fp.d),
        ([-hw, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0], fp.d),
    ]
}

fn on_facade(c: V3, n: V3, along: V3, x: f32, y: f32, out: f32) -> V3 {
    [
        c[0] + along[0] * x + n[0] * out,
        y,
        c[2] + along[2] * x + n[2] * out,
    ]
}

/// Building site overlay. `progress` 0..1 within the stage.
pub fn construction(
    kit: &Kit,
    seed: u64,
    fp: Footprint,
    stage: SiteStage,
    progress: f32,
    key: u64,
) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "site", &[stage as u64, key]);
    let p = progress.clamp(0.0, 1.0);
    let margin = kit.num("site.margin");
    let (hw, hd) = (fp.w / 2.0, fp.d / 2.0);
    // dug ground
    m.cuboid(
        [-hw - margin, 0.0, -hd - margin],
        [hw + margin, 0.02, hd + margin],
        kit.color("site.ground"),
        false,
    );
    site_fence(kit, &mut m, hw + margin + 0.5, hd + margin + 0.5, &mut rng);
    let slab_h = kit.num("site.slab_height");
    let concrete = kit.color("site.concrete");
    match stage {
        SiteStage::Foundation => {
            // slab poured from -x to +x
            if p > 0.0 {
                m.cuboid(
                    [-hw, 0.0, -hd],
                    [-hw + fp.w * p, slab_h, hd],
                    concrete,
                    false,
                );
            }
            let rebar = kit.color("site.rebar");
            let step = kit.num("site.rebar_spacing");
            for (c, n, along, l) in facades(fp) {
                let k = (l / step).floor() as i32;
                for i in 0..=k {
                    let x = -l / 2.0 + l * i as f32 / k.max(1) as f32;
                    let base = on_facade(c, n, along, x, 0.0, -0.15);
                    m.beam(base, add(base, [0.0, slab_h + 1.2, 0.0]), 0.04, rebar);
                }
            }
            materials(kit, &mut m, hw + margin * 0.5, hd, &mut rng);
            hut(kit, &mut m, [-hw - margin * 0.3, 0.0, hd + margin * 0.4]);
        }
        SiteStage::Shell => {
            m.cuboid([-hw, 0.0, -hd], [hw, slab_h, hd], concrete, false);
            let top = shell(kit, &mut m, fp, p);
            scaffold_to(
                kit,
                &mut m,
                fp,
                (top + kit.num("site.lift")).min(fp.h + 1.0),
                &mut rng,
            );
            if fp.h >= kit.num("site.crane_min_height") {
                crane(kit, &mut m, fp, &mut rng);
            }
            materials(kit, &mut m, hw + margin * 0.5, hd, &mut rng);
        }
    }
    m
}

/// Raw floors and walls with openings up to `p` of the building height.
/// Returns the height reached.
fn shell(kit: &Kit, m: &mut Mesh, fp: Footprint, p: f32) -> f32 {
    let floor_h = kit.num("site.floor_height");
    let wall = kit.color("site.raw_wall");
    let slab = kit.color("site.concrete");
    let t = kit.num("site.wall_thickness");
    let bay = kit.num("site.bay");
    let target = fp.h * p;
    let floors = (target / floor_h).ceil() as usize;
    let (hw, hd) = (fp.w / 2.0, fp.d / 2.0);
    let mut reached = 0.0;
    for f in 0..floors {
        let y0 = kit.num("site.slab_height") + f as f32 * floor_h;
        let y1 = (y0 + floor_h).min(fp.h.max(y0 + 0.5));
        let full = (target - f as f32 * floor_h).min(floor_h) / floor_h;
        let wall_top = y0 + (y1 - y0 - 0.25) * full.clamp(0.0, 1.0);
        for (c, n, along, l) in facades(fp) {
            let bays = (l / bay).floor().max(1.0) as usize;
            for b in 0..bays {
                let (x0, x1) = (
                    -l / 2.0 + l * b as f32 / bays as f32,
                    -l / 2.0 + l * (b + 1) as f32 / bays as f32,
                );
                let pier = (x1 - x0) * 0.25;
                let box_at = |m: &mut Mesh, xa: f32, xb: f32, ya: f32, yb: f32| {
                    if yb <= ya {
                        return;
                    }
                    let a = on_facade(c, n, along, xa, ya, -t);
                    let b2 = on_facade(c, n, along, xb, yb, 0.0);
                    m.cuboid(
                        [a[0].min(b2[0]), ya, a[2].min(b2[2])],
                        [a[0].max(b2[0]), yb, a[2].max(b2[2])],
                        wall,
                        false,
                    );
                };
                // pier, sill below the opening and lintel above it
                box_at(m, x0, x0 + pier, y0, wall_top);
                let sill = (y0 + 0.9).min(wall_top);
                box_at(m, x0 + pier, x1, y0, sill);
                let lintel = y0 + (y1 - y0) * 0.8;
                if wall_top > lintel {
                    box_at(m, x0 + pier, x1, lintel, wall_top);
                }
            }
        }
        if full >= 1.0 {
            m.cuboid([-hw, y1 - 0.25, -hd], [hw, y1, hd], slab, false);
        }
        reached = wall_top;
    }
    reached
}

/// Scaffolding around the building up to height `top` (repair state).
pub fn scaffold(kit: &Kit, seed: u64, fp: Footprint, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "scaffold", &[key]);
    scaffold_to(
        kit,
        &mut m,
        fp,
        fp.h * kit.num("site.repair_scaffold_height"),
        &mut rng,
    );
    m
}

fn scaffold_to(kit: &Kit, m: &mut Mesh, fp: Footprint, top: f32, rng: &mut Rng) {
    let gap = kit.num("site.scaffold_gap");
    let depth = kit.num("site.scaffold_depth");
    let lift = kit.num("site.lift");
    let bay = kit.num("site.scaffold_bay");
    let pole = kit.color("site.scaffold");
    let plank = kit.color("site.plank");
    let lifts = (top / lift).ceil().max(1.0) as usize;
    for (c, n, along, l) in facades(fp) {
        let l = l + 2.0 * (gap + depth);
        let bays = (l / bay).ceil().max(1.0) as usize;
        let xs: Vec<f32> = (0..=bays)
            .map(|i| -l / 2.0 + l * i as f32 / bays as f32)
            .collect();
        for &x in &xs {
            for out in [gap, gap + depth] {
                let base = on_facade(c, n, along, x, 0.0, out);
                m.beam(
                    base,
                    add(base, [0.0, lifts as f32 * lift + 1.0, 0.0]),
                    0.06,
                    pole,
                );
            }
        }
        for k in 1..=lifts {
            let y = k as f32 * lift;
            for out in [gap, gap + depth] {
                m.beam(
                    on_facade(c, n, along, xs[0], y, out),
                    on_facade(c, n, along, xs[bays], y, out),
                    0.05,
                    pole,
                );
            }
            // guard rail on the outside
            m.beam(
                on_facade(c, n, along, xs[0], y + 1.0, gap + depth),
                on_facade(c, n, along, xs[bays], y + 1.0, gap + depth),
                0.04,
                pole,
            );
            // plank deck, a few boards missing at random
            for w in xs.windows(2) {
                if rng.chance(0.08) {
                    continue;
                }
                let a = on_facade(c, n, along, w[0] + 0.05, y + 0.03, gap + depth / 2.0);
                let b = on_facade(c, n, along, w[1] - 0.05, y + 0.03, gap + depth / 2.0);
                m.beam_wh(a, b, depth - 0.05, 0.05, plank);
            }
        }
        // one diagonal brace per facade
        m.beam(
            on_facade(c, n, along, xs[0], 0.0, gap + depth),
            on_facade(
                c,
                n,
                along,
                xs[bays.min(lifts)],
                (lifts.min(bays)) as f32 * lift,
                gap + depth,
            ),
            0.05,
            pole,
        );
    }
}

fn site_fence(kit: &Kit, m: &mut Mesh, hx: f32, hz: f32, rng: &mut Rng) {
    let panel = kit.num("site.fence_panel");
    let h = kit.num("site.fence_height");
    let frame = kit.color("site.frame");
    let mesh_c = kit.color("site.fence_mesh");
    let foot = kit.color("site.foot");
    let corners = [[-hx, -hz], [hx, -hz], [hx, hz], [-hx, hz], [-hx, -hz]];
    for (side, w) in corners.windows(2).enumerate() {
        let (a, b) = ([w[0][0], 0.0, w[0][1]], [w[1][0], 0.0, w[1][1]]);
        let l = crate::mesh::len(crate::mesh::sub(b, a));
        let n = (l / panel).ceil() as usize;
        for i in 0..n {
            // a gate gap on the front side
            if side == 2 && i == n / 2 {
                continue;
            }
            let (p, q) = (
                crate::mesh::lerp(a, b, i as f32 / n as f32),
                crate::mesh::lerp(a, b, (i + 1) as f32 / n as f32),
            );
            m.cuboid(
                add(p, [-0.15, 0.0, -0.15]),
                add(p, [0.15, 0.12, 0.15]),
                foot,
                false,
            );
            m.beam(p, add(p, [0.0, h, 0.0]), 0.04, frame);
            m.beam(add(p, [0.0, h, 0.0]), add(q, [0.0, h, 0.0]), 0.04, frame);
            m.beam(
                add(p, [0.0, 0.1, 0.0]),
                add(q, [0.0, 0.1, 0.0]),
                0.04,
                frame,
            );
            // mesh as a thin slab
            m.beam_wh(
                add(p, [0.0, h / 2.0 + 0.05, 0.0]),
                add(q, [0.0, h / 2.0 + 0.05, 0.0]),
                0.01,
                h - 0.2,
                mesh_c,
            );
            let _ = rng.unit();
        }
    }
}

fn materials(kit: &Kit, m: &mut Mesh, x: f32, hd: f32, rng: &mut Rng) {
    let wood = kit.color("site.plank");
    let brick = kit.color("site.bricks");
    let z = rng.range(-hd * 0.5, hd * 0.5);
    // stack of planks
    for layer in 0..4 {
        let y = layer as f32 * 0.08;
        m.cuboid([x, y, z - 1.5], [x + 0.9, y + 0.07, z + 1.5], wood, false);
    }
    // pallet of bricks
    let z2 = z + 2.2;
    m.cuboid([x, 0.0, z2], [x + 1.0, 0.12, z2 + 1.0], wood, false);
    m.cuboid(
        [x + 0.05, 0.12, z2 + 0.05],
        [x + 0.95, 0.75, z2 + 0.95],
        brick,
        false,
    );
    // sand heap
    let r = 0.9;
    m.blob(
        [x + 0.5, 0.0, z - 2.6],
        [r, r * 0.55, r],
        rng,
        0.15,
        kit.color("site.sand"),
    );
}

fn hut(kit: &Kit, m: &mut Mesh, at: V3) {
    let c = kit.color("site.hut");
    m.cuboid(
        add(at, [-1.2, 0.0, -3.0]),
        add(at, [1.2, 2.5, 3.0]),
        c,
        false,
    );
    m.cuboid(
        add(at, [1.2, 0.8, -1.0]),
        add(at, [1.23, 1.7, 1.0]),
        kit.color("site.window"),
        false,
    );
    m.cuboid(
        add(at, [-1.25, 2.5, -3.05]),
        add(at, [1.25, 2.6, 3.05]),
        kit.color("site.frame"),
        false,
    );
}

/// Tower crane at a back corner of the site.
fn crane(kit: &Kit, m: &mut Mesh, fp: Footprint, rng: &mut Rng) {
    let c = kit.color("site.crane");
    let h = fp.h + kit.num("site.crane_overtop");
    let base = [fp.w / 2.0 + 3.0, 0.0, -fp.d / 2.0 - 3.0];
    let s = 0.8;
    m.cuboid(
        add(base, [-1.5, 0.0, -1.5]),
        add(base, [1.5, 0.6, 1.5]),
        kit.color("site.concrete"),
        false,
    );
    let corners = [[-s, -s], [s, -s], [s, s], [-s, s]];
    for k in corners {
        m.beam(
            add(base, [k[0], 0.6, k[1]]),
            add(base, [k[0], h, k[1]]),
            0.15,
            c,
        );
    }
    let steps = (h / 2.0) as usize;
    for i in 0..steps {
        let (y0, y1) = (0.6 + i as f32 * 2.0, 0.6 + (i + 1) as f32 * 2.0);
        let (a, b) = (corners[i % 4], corners[(i + 1) % 4]);
        m.beam(
            add(base, [a[0], y0, a[1]]),
            add(base, [b[0], y1, b[1]]),
            0.08,
            c,
        );
    }
    // slewing jib towards the building, counter-jib with weight
    let yaw = std::f32::consts::FRAC_PI_4 * 3.0 + rng.range(-0.3, 0.3);
    let dir = [yaw.cos(), 0.0, yaw.sin()];
    let top = add(base, [0.0, h, 0.0]);
    let jib = kit.num("site.crane_jib").max(fp.w.max(fp.d) * 1.2);
    m.beam_wh(top, add(top, crate::mesh::scale(dir, jib)), 0.9, 0.9, c);
    m.beam_wh(
        top,
        add(top, crate::mesh::scale(dir, -jib * 0.3)),
        0.9,
        0.6,
        c,
    );
    let cw = add(top, crate::mesh::scale(dir, -jib * 0.28));
    m.cuboid(
        add(cw, [-0.8, -1.4, -0.8]),
        add(cw, [0.8, -0.2, 0.8]),
        kit.color("site.concrete"),
        true,
    );
    m.cuboid(
        add(top, [-0.9, -2.0, -0.9]),
        add(top, [0.9, -0.6, 0.9]),
        kit.color("site.window"),
        true,
    );
    m.cylinder(add(top, [0.0, 0.45, 0.0]), 0.5, 0.0, 3.0, 4, c, false);
    // hook on its rope
    let hook = add(top, crate::mesh::scale(dir, jib * rng.range(0.4, 0.8)));
    let hook_y = rng.range(fp.h * 0.5, h - 2.0);
    m.beam(
        hook,
        [hook[0], hook_y, hook[2]],
        0.03,
        kit.color("site.rebar"),
    );
    m.cuboid(
        [hook[0] - 0.2, hook_y - 0.4, hook[2] - 0.2],
        [hook[0] + 0.2, hook_y, hook[2] + 0.2],
        kit.color("site.cone"),
        true,
    );
}

/// Decay overlay for level 1 (light) or 2 (heavy). Use together with the
/// building's colours darkened by the same number of steps.
pub fn decay(kit: &Kit, seed: u64, fp: Footprint, level: u8, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let level = level.min(2);
    if level == 0 {
        return m;
    }
    let mut rng = Rng::for_object(seed, "decay", &[u64::from(level), key]);
    let lf = f32::from(level);
    let floor_h = kit.num("site.floor_height");
    let floors = (fp.h / floor_h).floor().max(1.0) as usize;
    let board = kit.darker(kit.color("decay.board"), level);
    let hole = kit.color("decay.hole");
    let ivy = kit.color("decay.ivy");
    let bay = kit.num("site.bay");
    for (c, n, along, l) in facades(fp) {
        let bays = (l / bay).floor().max(1.0) as usize;
        for f in 0..floors {
            for b in 0..bays {
                if !rng.chance(kit.num("decay.board_chance") * lf) {
                    continue;
                }
                let x = -l / 2.0 + l * (b as f32 + 0.5) / bays as f32;
                let y = f as f32 * floor_h + floor_h * 0.55;
                let (w, h) = (bay * 0.4, floor_h * 0.3);
                // dark opening behind crossed boards
                let o = 0.03;
                let (a, b2) = (
                    on_facade(c, n, along, x - w, y - h, o),
                    on_facade(c, n, along, x + w, y + h, o),
                );
                let (a2, b3) = (
                    on_facade(c, n, along, x + w, y - h, o),
                    on_facade(c, n, along, x - w, y + h, o),
                );
                m.quad(a, a2, b2, b3, hole);
                let o2 = 0.07;
                m.beam_wh(
                    on_facade(c, n, along, x - w, y - h, o2),
                    on_facade(c, n, along, x + w, y + h, o2),
                    0.18,
                    0.03,
                    board,
                );
                m.beam_wh(
                    on_facade(c, n, along, x + w, y - h, o2),
                    on_facade(c, n, along, x - w, y + h, o2),
                    0.18,
                    0.03,
                    board,
                );
            }
        }
        // ivy climbing from the ground
        let patches = (l / kit.num("decay.ivy_spacing") * lf) as usize;
        for _ in 0..patches {
            let x = rng.range(-l / 2.0, l / 2.0);
            let hgt = rng.range(0.8, fp.h * 0.35 * lf);
            let mut y = 0.0;
            while y < hgt {
                let p = on_facade(c, n, along, x + rng.range(-0.3, 0.3), y + 0.3, 0.08);
                m.blob(p, [0.45, 0.4, 0.45], &mut rng, 0.3, ivy);
                y += 0.55;
            }
        }
        // weeds along the base
        let weeds = (l / kit.num("decay.weed_spacing") * lf) as usize;
        for _ in 0..weeds {
            let p = on_facade(
                c,
                n,
                along,
                rng.range(-l / 2.0, l / 2.0),
                0.0,
                rng.range(0.15, 0.8),
            );
            crate::nature::tuft(
                &mut m,
                p,
                rng.range(0.3, 0.6) * lf,
                &mut rng,
                kit.color("nature.weed"),
            );
        }
        if level == 2 {
            let piles = (l / kit.num("decay.rubble_spacing")) as usize;
            for _ in 0..piles {
                let p = on_facade(
                    c,
                    n,
                    along,
                    rng.range(-l / 2.0, l / 2.0),
                    0.0,
                    rng.range(0.4, 1.2),
                );
                let col = *rng.pick(kit.colors("decay.rubble"));
                m.blob(
                    add(p, [0.0, 0.1, 0.0]),
                    [0.5, 0.25, 0.4],
                    &mut rng,
                    0.3,
                    col,
                );
            }
        }
    }
    m
}
