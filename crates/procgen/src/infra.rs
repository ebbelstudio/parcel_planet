//! Ground works of freight terminals, stations and airports.
//!
//! Everything sits on the terminal grid (`infra.cell`, 8 m): sizes are given
//! in cells, so the pieces fit the plots and the Meshy buildings that stand
//! on them (terminal halls, cranes, station buildings, tower, hangar).
//!
//! - Loading areas: truck yards with bays, container yards with slots.
//! - Quay wall with fenders, bollards and crane rails.
//! - Track switches (left and right) and station platforms with canopy.
//! - Runway, taxiways along any line, apron with stands.
//!
//! Origin: centre of the piece on the ground. Rows of a yard run along +Z.

use crate::kit::Kit;
use crate::linear::track;
use crate::mesh::{Band, Mesh, V3, add, extrude, sample_path, scale};
use crate::rng::Rng;

fn cell(kit: &Kit) -> f32 {
    kit.num("infra.cell")
}

/// Thin painted rectangle on a surface at height `y`.
fn paint_rect(m: &mut Mesh, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, color: u8) {
    m.quad([x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0], color);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Yard {
    /// Lorry bays with lines and wheel stops along one long side.
    Truck,
    /// Container slots (20 ft) in rows.
    Container,
}

/// A paved loading area of `cx` x `cz` cells.
pub fn loading_area(kit: &Kit, seed: u64, yard: Yard, cx: u32, cz: u32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "loading_area", &[yard as u64, key]);
    let c = cell(kit);
    let (w, d) = (cx.max(1) as f32 * c, cz.max(1) as f32 * c);
    let h = kit.num("infra.slab_height");
    m.cuboid(
        [-w / 2.0, 0.0, -d / 2.0],
        [w / 2.0, h, d / 2.0],
        kit.color("infra.yard"),
        false,
    );
    let y = h + kit.num("road.paint_lift");
    let lw = kit.num("road.marking_width");
    let line = kit.color("infra.line");
    match yard {
        Yard::Truck => {
            let bay = kit.num("infra.truck_bay_width");
            let depth = (d * 0.45).min(kit.num("infra.truck_bay_depth"));
            let n = (w / bay).floor() as i32;
            let x_start = -(n as f32) * bay / 2.0;
            for i in 0..=n {
                let x = x_start + i as f32 * bay;
                paint_rect(
                    &mut m,
                    x - lw / 2.0,
                    -d / 2.0 + 0.5,
                    x + lw / 2.0,
                    -d / 2.0 + 0.5 + depth,
                    y,
                    line,
                );
            }
            for i in 0..n {
                let x = x_start + (i as f32 + 0.5) * bay;
                // wheel stop at the head of the bay
                m.cuboid(
                    [x - 0.9, h, -d / 2.0 + 0.7],
                    [x + 0.9, h + 0.12, -d / 2.0 + 0.95],
                    kit.color("infra.stop"),
                    false,
                );
            }
            // drive lane arrows: a stripe down the middle
            let mut z = -d / 2.0 + depth + 2.0;
            while z < d / 2.0 - 3.0 {
                paint_rect(&mut m, -lw, z, lw, z + 3.0, y, line);
                z += 6.0;
            }
        }
        Yard::Container => {
            let (sw, sl) = (
                kit.num("container.width") + 0.4,
                kit.num("container.ft20.length") + 0.6,
            );
            let aisle = kit.num("infra.container_aisle");
            let block_w = sw * kit.num("infra.container_rows");
            let mut x = -w / 2.0 + 1.0;
            while x + block_w <= w / 2.0 - 1.0 {
                let mut z = -d / 2.0 + 1.0;
                while z + sl <= d / 2.0 - 1.0 {
                    let rows = kit.num("infra.container_rows") as usize;
                    for r in 0..rows {
                        let x0 = x + r as f32 * sw;
                        // slot corners as short L marks
                        for (cx0, cz0) in [(x0, z), (x0 + sw, z), (x0, z + sl), (x0 + sw, z + sl)] {
                            paint_rect(
                                &mut m,
                                cx0 - 0.6,
                                cz0 - lw / 2.0,
                                cx0 + 0.6,
                                cz0 + lw / 2.0,
                                y,
                                line,
                            );
                            paint_rect(
                                &mut m,
                                cx0 - lw / 2.0,
                                cz0 - 0.6,
                                cx0 + lw / 2.0,
                                cz0 + 0.6,
                                y,
                                line,
                            );
                        }
                    }
                    z += sl;
                }
                x += block_w + aisle;
            }
        }
    }
    // a few oil stains
    for _ in 0..(w * d / 120.0) as usize {
        let (sx, sz) = (
            rng.range(-w / 2.0 + 1.0, w / 2.0 - 1.0),
            rng.range(-d / 2.0 + 1.0, d / 2.0 - 1.0),
        );
        let r = rng.range(0.3, 0.8);
        paint_rect(
            &mut m,
            sx - r,
            sz - r * 0.7,
            sx + r,
            sz + r * 0.7,
            y - 0.001,
            kit.color("infra.stain"),
        );
    }
    m
}

/// Quay wall `cells` long along Z. The deck lies on -X of the edge, the
/// water on +X; the wall drops `infra.quay_depth` below the deck.
pub fn quay(kit: &Kit, seed: u64, cells: u32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "quay", &[key]);
    let c = cell(kit);
    let l = cells.max(1) as f32 * c;
    let deck_h = kit.num("infra.quay_height");
    let depth = kit.num("infra.quay_depth");
    let deck_w = c;
    let concrete = kit.color("infra.quay");
    // deck and wall in one block whose water face reaches below the surface
    m.cuboid(
        [-deck_w, -depth, -l / 2.0],
        [0.0, deck_h, l / 2.0],
        concrete,
        false,
    );
    // coping stripe along the edge
    m.cuboid(
        [-0.4, deck_h, -l / 2.0],
        [0.0, deck_h + 0.02, l / 2.0],
        kit.color("infra.edge"),
        false,
    );
    let fender_c = kit.color("infra.fender");
    let bollard_c = kit.color("infra.bollard");
    let spacing = kit.num("infra.fender_spacing");
    let n = (l / spacing).floor() as i32;
    for i in 0..n {
        let z = -l / 2.0 + spacing * (i as f32 + 0.5);
        m.cuboid(
            [0.0, deck_h - 2.2, z - 0.6],
            [0.45, deck_h - 0.2, z + 0.6],
            fender_c,
            true,
        );
        if i % 2 == 0 {
            let p = [-0.8, deck_h, z + spacing / 2.0];
            m.cylinder(p, 0.22, 0.2, 0.45, 6, bollard_c, false);
            m.cylinder(add(p, [0.0, 0.45, 0.0]), 0.3, 0.3, 0.1, 6, bollard_c, true);
        }
        if rng.chance(0.3) {
            // weathering streak below the fender
            let y0 = -depth * 0.5;
            m.quad(
                [0.002, y0, z - 0.3],
                [0.002, y0, z + 0.3],
                [0.002, deck_h - 2.3, z + 0.3],
                [0.002, deck_h - 2.3, z - 0.3],
                kit.color("infra.stain"),
            );
        }
    }
    // crane rails on the deck
    let rail = kit.color("track.rail");
    for x in [-1.5, -1.5 - kit.num("infra.crane_gauge")] {
        if x > -deck_w {
            m.beam_wh(
                [x, deck_h + 0.05, -l / 2.0],
                [x, deck_h + 0.05, l / 2.0],
                0.12,
                0.1,
                rail,
            );
        }
    }
    m
}

/// A railway switch `infra.switch_cells` long along +Z; the diverging track
/// leaves to the right (+X) or left and ends one track spacing aside.
pub fn switch(kit: &Kit, seed: u64, to_right: bool, key: u64) -> Mesh {
    let c = cell(kit);
    let l = kit.num("infra.switch_cells") * c;
    let off = kit.num("infra.track_spacing") * if to_right { 1.0 } else { -1.0 };
    let straight_pts = [[0.0, -l / 2.0], [0.0, l / 2.0]];
    let mut m = track(kit, seed, &straight_pts, 0, key);
    let n = 12;
    let pts: Vec<[f32; 2]> = (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            [off * t * t * (3.0 - 2.0 * t), -l / 2.0 + l * t]
        })
        .collect();
    let mut branch = track(kit, seed, &pts, 0, key ^ 0xB4A_4C4);
    // the branch's ballast sits a hair lower so the beds never flicker
    branch.deform(|p| {
        [
            p[0],
            if p[1] > 0.0 && p[1] < kit.num("track.ballast_height") + 0.01 {
                p[1] - 0.004
            } else {
                p[1]
            },
            p[2],
        ]
    });
    m.extend(&branch);
    // point machine beside the switch blades
    let side = if to_right { -1.0 } else { 1.0 };
    let p = [side * 1.6, 0.0, -l / 2.0 + 2.0];
    m.cuboid(
        add(p, [-0.3, 0.0, -0.4]),
        add(p, [0.3, 0.5, 0.4]),
        kit.color("infra.machine"),
        false,
    );
    m
}

/// Station platform `cells` long, `infra.platform_width` wide, with a canopy
/// over its middle half when `canopy` is set. Track side is +X.
pub fn platform(kit: &Kit, seed: u64, cells: u32, canopy: bool, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let _ = Rng::for_object(seed, "platform", &[key]);
    let l = cells.max(1) as f32 * cell(kit);
    let w = kit.num("infra.platform_width");
    let h = kit.num("infra.platform_height");
    m.cuboid(
        [-w / 2.0, 0.0, -l / 2.0],
        [w / 2.0, h, l / 2.0],
        kit.color("infra.platform"),
        false,
    );
    // safety line and the edge
    let y = h + kit.num("road.paint_lift");
    paint_rect(
        &mut m,
        w / 2.0 - 0.9,
        -l / 2.0,
        w / 2.0 - 0.75,
        l / 2.0,
        y,
        kit.color("infra.safety"),
    );
    m.cuboid(
        [w / 2.0 - 0.3, h, -l / 2.0],
        [w / 2.0, h + 0.02, l / 2.0],
        kit.color("infra.edge"),
        false,
    );
    if canopy {
        let roof = kit.color("infra.canopy");
        let post = kit.color("infra.canopy_post");
        let ch = kit.num("infra.canopy_height");
        let len = l * 0.5;
        let n = (len / 8.0).ceil() as usize;
        for i in 0..=n {
            let z = -len / 2.0 + len * i as f32 / n as f32;
            m.beam([0.0, h, z], [0.0, h + ch, z], 0.2, post);
        }
        // butterfly roof: two panels rising to the edges
        let (y0, y1) = (h + ch, h + ch + 0.5);
        let rw = w / 2.0 + 0.3;
        for s in [-1.0f32, 1.0] {
            let (a, b) = ([0.0, y0, -len / 2.0 - 1.0], [s * rw, y1, -len / 2.0 - 1.0]);
            let (c2, d) = ([s * rw, y1, len / 2.0 + 1.0], [0.0, y0, len / 2.0 + 1.0]);
            if s > 0.0 {
                m.quad(a, d, c2, b, roof);
                m.quad(a, b, c2, d, roof);
            } else {
                m.quad(a, b, c2, d, roof);
                m.quad(a, d, c2, b, roof);
            }
        }
    }
    m
}

/// Runway `cells_long` x `cells_wide` cells along +Z: shoulders, centre
/// line, threshold bars at both ends and touchdown marks.
pub fn runway(kit: &Kit, seed: u64, cells_long: u32, cells_wide: u32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let _ = Rng::for_object(seed, "runway", &[key]);
    let c = cell(kit);
    let (l, w) = (cells_long.max(4) as f32 * c, cells_wide.max(3) as f32 * c);
    let h = kit.num("infra.slab_height");
    let shoulder = kit.num("infra.runway_shoulder");
    m.cuboid(
        [-w / 2.0, 0.0, -l / 2.0],
        [w / 2.0, h * 0.6, l / 2.0],
        kit.color("infra.shoulder"),
        false,
    );
    m.cuboid(
        [-w / 2.0 + shoulder, 0.0, -l / 2.0],
        [w / 2.0 - shoulder, h, l / 2.0],
        kit.color("infra.runway"),
        false,
    );
    let y = h + kit.num("road.paint_lift");
    let white = kit.color("infra.runway_line");
    let hw = w / 2.0 - shoulder;
    // edge lines
    for x in [-hw + 0.5, hw - 1.0] {
        paint_rect(&mut m, x, -l / 2.0, x + 0.5, l / 2.0, y, white);
    }
    // centre line dashes, kept clear of the thresholds
    let thr = kit.num("infra.threshold_length");
    let mut z = -l / 2.0 + thr + 12.0;
    while z + 30.0 < l / 2.0 - thr - 12.0 {
        paint_rect(&mut m, -0.45, z, 0.45, z + 30.0, y, white);
        z += 50.0;
    }
    // threshold bars ("piano keys") and touchdown zone pairs at both ends
    let bars = 8;
    let bw = (2.0 * hw - 6.0) / (2 * bars) as f32;
    for end in [-1.0f32, 1.0] {
        let z0 = end * (l / 2.0 - 4.0);
        let z1 = end * (l / 2.0 - 4.0 - thr);
        for i in 0..bars {
            let x = -hw + 3.0 + (2 * i) as f32 * bw + bw * 0.5;
            paint_rect(&mut m, x, z0.min(z1), x + bw, z0.max(z1), y, white);
        }
        for k in 0..3 {
            let zt = end * (l / 2.0 - 4.0 - thr - 60.0 - k as f32 * 150.0);
            if zt.abs() < 20.0 {
                break;
            }
            for s in [-1.0f32, 1.0] {
                let x0 = s * hw * 0.35;
                paint_rect(
                    &mut m,
                    x0.min(x0 + s * 6.0),
                    zt - 11.0,
                    x0.max(x0 + s * 6.0),
                    zt + 11.0,
                    y,
                    white,
                );
            }
        }
    }
    m
}

/// Taxiway along a ground line: paved strip with shoulders, centre line and
/// edge lines in the taxiway colour.
pub fn taxiway(kit: &Kit, points: &[[f32; 2]]) -> Mesh {
    let mut m = Mesh::new();
    if points.len() < 2 {
        return m;
    }
    let path = sample_path(points);
    let hw = kit.num("infra.taxiway_width") / 2.0;
    let shoulder = kit.num("infra.runway_shoulder") * 0.5;
    let h = kit.num("infra.slab_height");
    let (pave, sh) = (kit.color("infra.runway"), kit.color("infra.shoulder"));
    extrude(
        &mut m,
        &path,
        &[
            Band {
                x0: -hw - shoulder,
                x1: -hw,
                y: h * 0.6,
                color: sh,
            },
            Band {
                x0: -hw,
                x1: hw,
                y: h,
                color: pave,
            },
            Band {
                x0: hw,
                x1: hw + shoulder,
                y: h * 0.6,
                color: sh,
            },
        ],
        &|_| 1.0,
    );
    let y = h + kit.num("road.paint_lift");
    let line = kit.color("infra.taxi_line");
    extrude_line(&mut m, &path, 0.0, 0.3, y, line);
    for x in [-hw + 0.4, hw - 0.4] {
        extrude_line(&mut m, &path, x, 0.15, y, line);
    }
    m
}

fn extrude_line(m: &mut Mesh, path: &[crate::mesh::PathPoint], x: f32, w: f32, y: f32, color: u8) {
    for seg in path.windows(2) {
        let (a, b) = (seg[0], seg[1]);
        let at = |p: &crate::mesh::PathPoint, o: f32| -> V3 {
            add(add(p.pos, scale(p.right, x + o)), [0.0, y, 0.0])
        };
        m.quad(
            at(&a, -w / 2.0),
            at(&a, w / 2.0),
            at(&b, w / 2.0),
            at(&b, -w / 2.0),
            color,
        );
    }
}

/// Apron of `cx` x `cz` cells with aircraft stands along -Z: lead-in line,
/// stop bar and a stand box for each stand.
pub fn apron(kit: &Kit, seed: u64, cx: u32, cz: u32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let _ = Rng::for_object(seed, "apron", &[key]);
    let c = cell(kit);
    let (w, d) = (cx.max(2) as f32 * c, cz.max(2) as f32 * c);
    let h = kit.num("infra.slab_height");
    m.cuboid(
        [-w / 2.0, 0.0, -d / 2.0],
        [w / 2.0, h, d / 2.0],
        kit.color("infra.apron"),
        false,
    );
    let y = h + kit.num("road.paint_lift");
    let line = kit.color("infra.taxi_line");
    let stand = kit.num("infra.stand_width");
    let n = (w / stand).floor() as i32;
    let depth = (d * 0.7).min(kit.num("infra.stand_depth"));
    for i in 0..n {
        let x = -w / 2.0 + stand * (i as f32 + 0.5);
        paint_rect(
            &mut m,
            x - 0.15,
            -d / 2.0 + 3.0,
            x + 0.15,
            -d / 2.0 + depth,
            y,
            line,
        );
        paint_rect(
            &mut m,
            x - 2.5,
            -d / 2.0 + 6.0,
            x + 2.5,
            -d / 2.0 + 6.4,
            y,
            kit.color("infra.stop_bar"),
        );
        // stand box: a thin red outline
        let (x0, x1) = (x - stand / 2.0 + 1.0, x + stand / 2.0 - 1.0);
        let (z0, z1) = (-d / 2.0 + 1.0, -d / 2.0 + depth + 2.0);
        for (a, b, cc, dd) in [
            (x0, z0, x1, z0 + 0.2),
            (x0, z1 - 0.2, x1, z1),
            (x0, z0, x0 + 0.2, z1),
            (x1 - 0.2, z0, x1, z1),
        ] {
            paint_rect(&mut m, a, b, cc, dd, y, kit.color("infra.stand_box"));
        }
    }
    m
}
