//! Parcels after the DIN-A principle and shipping containers.
//!
//! Parcel tiers XS to XL: two parcels of one tier make the next (sizes in
//! `procgen.ron`, from the art-style spec). Exact sizes, flat top and bottom,
//! so they stack and fill the 0.5 m interior grid. Sockets
//! `socket_label_top`, `socket_label_front`, `socket_label_right` carry the
//! shipping label and service marks (decals from `assets/decals/`).
//!
//! Containers: 20 and 40 foot, corrugated walls, corner castings, door end
//! with locking bars; `socket_logo_left` / `socket_logo_right` for the
//! owner's logo. The paint comes from the colour set `container.paint` or
//! the owning firm's colour.

use crate::kit::Kit;
use crate::mesh::{Mesh, Place};
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ParcelTier {
    Xs,
    S,
    M,
    L,
    Xl,
}

impl ParcelTier {
    pub const ALL: [ParcelTier; 5] = [ParcelTier::Xs, ParcelTier::S, ParcelTier::M, ParcelTier::L, ParcelTier::Xl];

    pub fn key(self) -> &'static str {
        match self {
            ParcelTier::Xs => "xs",
            ParcelTier::S => "s",
            ParcelTier::M => "m",
            ParcelTier::L => "l",
            ParcelTier::Xl => "xl",
        }
    }

    /// Width, height, depth in metres.
    pub fn size(self, kit: &Kit) -> [f32; 3] {
        let k = self.key();
        [kit.num(&format!("parcel.{k}.w")), kit.num(&format!("parcel.{k}.h")), kit.num(&format!("parcel.{k}.d"))]
    }
}

/// A parcel standing at the origin (bottom centre), front +Z.
///
/// One family like the Meshy parcels: soil-brown card, mustard tape, and
/// every bigger tier adds one detail. XS one tape strip, S a label patch,
/// M a tape cross and two hand holes, L corner protectors, XL two straps.
/// `variant` turns the parcel's tape direction, never the size. The outer box
/// is exact: the card body sits a few millimetres inside and the tape, the
/// protectors and the straps reach the outside, so parcels stack without gaps.
pub fn parcel(kit: &Kit, seed: u64, tier: ParcelTier, variant: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "parcel", &[tier as u64, variant]);
    let [w, h, d] = tier.size(kit);
    let (hw, hd) = (w / 2.0, d / 2.0);
    let card = *rng.pick(kit.colors("parcel.card"));
    let tape = kit.color("parcel.tape");
    let lift = 0.003;
    let has = |t: ParcelTier| tier >= t;
    let cross = has(ParcelTier::M);
    // XS and S: one strip along the depth, or along the width for a square top
    let along_z = cross || tier == ParcelTier::Xs || (w == d && rng.chance(0.5));
    let along_x = cross || !along_z;
    // the body is inset where tape runs down the ends, and always on top
    let (ix, iz) = (if along_x { lift } else { 0.0 }, if along_z { lift } else { 0.0 });
    m.bevel_box([-hw + ix, 0.0, -hd + iz], [hw - ix, h - lift, hd - iz], kit.num("parcel.bevel"), card, true);
    let t = kit.num("parcel.tape_width").min(w.min(d) * 0.4);
    let straps = has(ParcelTier::Xl);
    // straps cross the tape on top, so the tape sits a hair lower there
    let tape_top = if straps { h - lift / 3.0 } else { h };
    let drop = h * kit.num("parcel.tape_drop");
    if along_z {
        m.cuboid([-t / 2.0, h - lift, -hd], [t / 2.0, tape_top, hd], tape, false);
        for z in [hd - lift, -hd] {
            m.cuboid([-t / 2.0, h - drop, z], [t / 2.0, h - lift, z + lift], tape, false);
        }
    }
    if along_x {
        m.cuboid([-hw, h - lift, -t / 2.0], [hw, tape_top, t / 2.0], tape, false);
        for x in [hw - lift, -hw] {
            m.cuboid([x, h - drop, -t / 2.0], [x + lift, h - lift, t / 2.0], tape, false);
        }
    }
    // label patch on top, in the quarter right and in front of the tape
    let label_at = [hw * 0.5, h, hd * 0.5];
    if has(ParcelTier::S) {
        let (lw, ld) = (w.min(d) * kit.num("parcel.label_size"), w.min(d) * kit.num("parcel.label_size") * 0.7);
        let c = label_at;
        m.cuboid([c[0] - lw / 2.0, h - lift, c[2] - ld / 2.0], [c[0] + lw / 2.0, h - lift / 3.0, c[2] + ld / 2.0], kit.color("parcel.label"), false);
    }
    // hand holes in the two end faces across the long side (x)
    if cross {
        let hole = kit.color("parcel.hole");
        let (hl, hh) = (d * kit.num("parcel.hole_width"), kit.num("parcel.hole_height"));
        let y = h * kit.num("parcel.hole_y");
        for x in [hw - ix, -hw + ix - lift / 3.0] {
            m.cuboid([x, y - hh / 2.0, -hl / 2.0], [x + lift / 3.0, y + hh / 2.0, hl / 2.0], hole, false);
        }
    }
    // flat corner protectors down the four vertical edges
    if has(ParcelTier::L) {
        let prot = kit.color("parcel.protector");
        let pw = kit.num("parcel.protector_width");
        for sx in [-1.0f32, 1.0] {
            for sz in [-1.0f32, 1.0] {
                let (x, z) = (sx * hw, sz * hd);
                let (xi, zi) = (x - sx * pw, z - sz * pw);
                let (xl, zl) = (x - sx * lift, z - sz * lift);
                // the plate on the x face and the one on the z face
                m.cuboid([x.min(xl), 0.0, z.min(zi)], [x.max(xl), h - lift, z.max(zi)], prot, false);
                m.cuboid([x.min(xi), 0.0, z.min(zl)], [x.max(xi), h - lift, z.max(zl)], prot, false);
            }
        }
    }
    // two straps over the top and down the end faces, beside the hand holes
    if straps {
        let strap = kit.color("parcel.strap");
        let sw = kit.num("parcel.strap_width");
        for sz in [-1.0f32, 1.0] {
            let z = sz * hd * kit.num("parcel.strap_at");
            m.cuboid([-hw, h - lift, z - sw / 2.0], [hw, h, z + sw / 2.0], strap, false);
            for x in [hw - lift, -hw] {
                m.cuboid([x, 0.0, z - sw / 2.0], [x + lift, h - lift, z + sw / 2.0], strap, false);
            }
        }
    }
    m.socket("socket_label_top", label_at, [0.0, 1.0, 0.0]);
    m.socket("socket_label_front", [0.0, h * 0.45, hd], [0.0, 0.0, 1.0]);
    m.socket("socket_label_right", [hw, h * 0.45, 0.0], [1.0, 0.0, 0.0]);
    m
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ContainerSize {
    Ft20,
    Ft40,
}

impl ContainerSize {
    pub fn key(self) -> &'static str {
        match self {
            ContainerSize::Ft20 => "ft20",
            ContainerSize::Ft40 => "ft40",
        }
    }

    pub fn size(self, kit: &Kit) -> [f32; 3] {
        let k = self.key();
        [kit.num("container.width"), kit.num("container.height"), kit.num(&format!("container.{k}.length"))]
    }
}

/// A container on the ground, doors at +Z (front). `paint` overrides the
/// colour picked from `container.paint` (for firm colours).
pub fn container(kit: &Kit, seed: u64, size: ContainerSize, paint: Option<u8>, key: u64) -> Mesh {
    container_with_doors(kit, seed, size, paint, key, 0.0)
}

/// The container of [`container`] with both doors swung out by `open`
/// (0 shut, 1 fully open) and the dark hold with its wooden floor behind them.
pub fn container_open(kit: &Kit, seed: u64, size: ContainerSize, paint: Option<u8>, key: u64, open: f32) -> Mesh {
    container_with_doors(kit, seed, size, paint, key, open.clamp(0.0, 1.0))
}

fn container_with_doors(kit: &Kit, seed: u64, size: ContainerSize, paint: Option<u8>, key: u64, open: f32) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "container", &[size as u64, key]);
    let [w, h, l] = size.size(kit);
    let (hw, hl) = (w / 2.0, l / 2.0);
    let paint = paint.unwrap_or_else(|| *rng.pick(kit.colors("container.paint")));
    let frame = kit.color("container.frame");
    let c = kit.num("container.casting");
    // body, slightly inset so frame and corrugation stand proud
    // deep enough that ribs, bars and handles stay inside the ISO box
    let inset = kit.num("container.inset");
    m.cuboid([-hw + inset, c * 0.5, -hl + inset], [hw - inset, h - c * 0.5, hl - inset], paint, true);
    // corrugation: trapezoid ribs on both long sides (slanted faces catch
    // the light, as on the Meshy container) and flat ribs on the roof
    let pitch = kit.num("container.rib_pitch");
    let depth = kit.num("container.rib_depth");
    let n = (l / pitch).floor() as usize;
    for i in 1..n {
        let z = -hl + l * i as f32 / n as f32;
        for side in [-1.0f32, 1.0] {
            rib(&mut m, side * (hw - inset), side * depth, z, pitch * 0.3, pitch * 0.17, c, h - c, paint);
        }
        if i % 2 == 0 {
            m.cuboid([-hw + c, h - c * 0.5, z - pitch * 0.2], [hw - c, h - c * 0.5 + 0.02, z + pitch * 0.2], paint, false);
        }
    }
    // frame: corner posts and top/bottom rails
    for &(x, z) in &[(-hw, -hl), (hw, -hl), (hw, hl), (-hw, hl)] {
        let (sx, sz) = (if x > 0.0 { -c } else { c }, if z > 0.0 { -c } else { c });
        m.bevel_box([x.min(x + sx), 0.0, z.min(z + sz)], [x.max(x + sx), h, z.max(z + sz)], kit.num("container.bevel"), frame, false);
    }
    for y in [0.0, h - c] {
        for x in [-hw, hw - c] {
            m.cuboid([x, y, -hl + c], [x + c, y + c, hl - c], frame, true);
        }
        for z in [-hl, hl - c] {
            m.cuboid([-hw + c, y, z], [hw - c, y + c, z + c], frame, true);
        }
    }
    // door end: seam, four locking bars with cam keepers top and bottom and
    // a handle each, turned towards the seam like on a real door
    let bar = kit.color("container.bar");
    let face = hl - inset;
    let handle_y = h * kit.num("container.handle_y");
    let handle_l = kit.num("container.handle_length");
    if open <= 0.0 {
        m.cuboid([-0.01, c, face], [0.01, h - c, face + 0.02], frame, false);
        for x in [-hw * 0.75, -hw * 0.25, hw * 0.25, hw * 0.75] {
            m.cuboid([x - 0.02, c, face], [x + 0.02, h - c, face + 0.04], bar, false);
            for y in [c + 0.05, h - c - 0.05] {
                m.cuboid([x - 0.05, y - 0.04, face], [x + 0.05, y + 0.04, face + 0.05], bar, false);
            }
            let toward = if x.abs() > hw * 0.5 { -x.signum() } else { x.signum() };
            let end = x + toward * handle_l;
            m.cuboid([x.min(end), handle_y - 0.025, face + 0.04], [x.max(end), handle_y + 0.025, face + 0.08], bar, false);
        }
    } else {
        // the hold: a dark panel in the door frame and the floor boards at its foot
        m.cuboid([-hw + c, c, face], [hw - c, h - c, face + 0.01], kit.color("container.inside"), false);
        m.cuboid([-hw + c, c, face + 0.01], [hw - c, c + 0.03, face + 0.03], kit.color("container.floor"), false);
        // each leaf hangs on its corner post and swings out to its own side
        let leaf_w = hw - c;
        let turn = open * kit.num("container.door_open_deg").to_radians();
        for side in [-1.0f32, 1.0] {
            let mut leaf = Mesh::new();
            let (a, b) = (-side * leaf_w, 0.0);
            leaf.cuboid([a.min(b), c, 0.0], [a.max(b), h - c, 0.04], paint, true);
            for share in [0.3f32, 0.75] {
                let x = -side * leaf_w * share;
                leaf.cuboid([x - 0.02, c, 0.04], [x + 0.02, h - c, 0.07], bar, false);
                let end = x + side * handle_l * if share < 0.5 { 1.0 } else { -1.0 };
                leaf.cuboid([x.min(end), handle_y - 0.025, 0.07], [x.max(end), handle_y + 0.025, 0.1], bar, false);
            }
            m.extend_placed(&leaf, &Place::at([side * leaf_w, 0.0, face]).yaw(side * turn));
        }
    }
    m.socket("socket_logo_left", [-hw - 0.03, h * 0.55, 0.0], [-1.0, 0.0, 0.0]);
    m.socket("socket_logo_right", [hw + 0.03, h * 0.55, 0.0], [1.0, 0.0, 0.0]);
    m.socket("socket_stack", [0.0, h, 0.0], [0.0, 1.0, 0.0]);
    m
}

/// One trapezoid rib standing on a wall at `x` (outward by `out`, signed),
/// centred on `z`, `a` wide at the wall and `b` wide outside, from `y0` to `y1`.
fn rib(m: &mut Mesh, x: f32, out: f32, z: f32, a: f32, b: f32, y0: f32, y1: f32, color: u8) {
    let ring = [[x, z - a / 2.0], [x + out, z - b / 2.0], [x + out, z + b / 2.0], [x, z + a / 2.0]];
    let at = |i: usize, y: f32| [ring[i][0], y, ring[i][1]];
    let center = [x + out / 2.0, (y0 + y1) / 2.0, z];
    for i in 0..3 {
        m.convex_quad([at(i, y0), at(i + 1, y0), at(i + 1, y1), at(i, y1)], center, color);
    }
    m.convex_quad([at(0, y1), at(1, y1), at(2, y1), at(3, y1)], center, color);
    m.convex_quad([at(0, y0), at(1, y0), at(2, y0), at(3, y0)], center, color);
}

/// Fittings and load of a delivery van's cargo space `space` (width, height,
/// length), pivot on the floor in the middle, the van's front at +Z: a
/// floor mat, a shelf rack along each side wall with parcels on every board
/// and large parcels against the bulkhead. The aisle between the racks
/// stays free, so a courier can walk in from the rear doors. For a van
/// whose model already has shelves use [`hold_parcels`].
pub fn van_load(kit: &Kit, seed: u64, space: [f32; 3]) -> Mesh {
    let mut m = Mesh::new();
    let [w, h, l] = space;
    let (hw, hl) = (w / 2.0, l / 2.0);
    let (frame, board) = (kit.color("van_load.frame"), kit.color("van_load.board"));
    let depth = kit.num("van_load.shelf_depth").min(w / 2.0 - kit.num("van_load.aisle") / 2.0);
    m.quad([-hw, 0.01, hl], [hw, 0.01, hl], [hw, 0.01, -hl], [-hw, 0.01, -hl], kit.color("van_load.floor"));
    let levels = ((h - 0.3) / kit.num("van_load.shelf_pitch")).floor().max(1.0) as usize;
    let pitch = (h - 0.3) / levels as f32;
    let boards: Vec<f32> = (0..levels).map(|level| 0.12 + pitch * level as f32).collect();
    for side in [-1.0f32, 1.0] {
        let (wall, edge) = (side * hw, side * (hw - depth));
        for z in [-hl + 0.05, 0.0, hl - 0.05] {
            m.beam([edge, 0.0, z], [edge, h - 0.1, z], 0.04, frame);
        }
        for y in &boards {
            m.cuboid([wall.min(edge), y - 0.03, -hl + 0.03], [wall.max(edge), *y, hl - 0.03], board, true);
            m.beam([edge, y + 0.07, -hl + 0.05], [edge, y + 0.07, hl - 0.05], 0.025, frame);
        }
    }
    m.extend(&hold_parcels(kit, seed, space, depth, &boards));
    m
}

/// Parcels only, for a cargo space that already has its shelves (the hold
/// cut into the van models, placed at their `socket_hold`): a row of small
/// parcels on every board of both side walls and large parcels against the
/// bulkhead. `boards` are the heights of the board tops above the floor,
/// `depth` is how far the shelves reach in from the walls; pivot and frame
/// as for [`van_load`].
pub fn hold_parcels(kit: &Kit, seed: u64, space: [f32; 3], depth: f32, boards: &[f32]) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "van_load", &[]);
    let [w, h, l] = space;
    let (hw, hl) = (w / 2.0, l / 2.0);
    let small = [ParcelTier::Xs, ParcelTier::S, ParcelTier::S, ParcelTier::M];
    for side in [-1.0f32, 1.0] {
        for (level, y) in boards.iter().enumerate() {
            let clear = boards.get(level + 1).copied().unwrap_or(h) - y - 0.06;
            // parcels in a row, a gap now and then where one was delivered
            let mut z = -hl + 0.12;
            loop {
                let tier = *rng.pick(&small);
                let [pw, ph, pd] = tier.size(kit);
                if z + pd > hl - 0.1 {
                    break;
                }
                if ph < clear && pw <= depth && *rng.pick(&[true, true, true, false]) {
                    let x = side * (hw - depth / 2.0);
                    m.extend_placed(&parcel(kit, seed, tier, (z * 100.0) as u64), &Place::at([x, *y, z + pd / 2.0]));
                }
                z += pd + 0.03;
            }
        }
    }
    let [lw, lh, ld] = ParcelTier::L.size(kit);
    if lw <= w - 2.0 * depth {
        for i in 0..2 {
            m.extend_placed(&parcel(kit, seed, ParcelTier::L, i), &Place::at([0.0, 0.01 + lh * i as f32, hl - ld / 2.0 - 0.03]));
        }
    }
    m
}
