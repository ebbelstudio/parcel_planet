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
use crate::mesh::Mesh;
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
    pub const ALL: [ParcelTier; 5] = [
        ParcelTier::Xs,
        ParcelTier::S,
        ParcelTier::M,
        ParcelTier::L,
        ParcelTier::Xl,
    ];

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
        [
            kit.num(&format!("parcel.{k}.w")),
            kit.num(&format!("parcel.{k}.h")),
            kit.num(&format!("parcel.{k}.d")),
        ]
    }
}

/// A parcel standing at the origin (bottom centre), front +Z.
/// `variant` changes tape and flap details, never the size.
pub fn parcel(kit: &Kit, seed: u64, tier: ParcelTier, variant: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "parcel", &[tier as u64, variant]);
    let [w, h, d] = tier.size(kit);
    let (hw, hd) = (w / 2.0, d / 2.0);
    let card = *rng.pick(kit.colors("parcel.card"));
    // the body stays 2 mm inside the exact size; tape fills it to the outside,
    // so the outer box is exact and stacks without gaps
    let lift = 0.002;
    let along_z = rng.chance(0.5) || tier == ParcelTier::Xs;
    // inset only where the tape runs over the ends
    let (ix, iz) = if along_z { (0.0, lift) } else { (lift, 0.0) };
    m.cuboid(
        [-hw + ix, 0.0, -hd + iz],
        [hw - ix, h - lift, hd - iz],
        card,
        true,
    );
    let tape = kit.color("parcel.tape");
    let t = kit.num("parcel.tape_width").min(w * 0.4);
    if along_z {
        m.cuboid([-t / 2.0, h - lift, -hd], [t / 2.0, h, hd], tape, false);
        for z in [hd - lift, -hd] {
            m.cuboid(
                [-t / 2.0, h * 0.7, z],
                [t / 2.0, h - lift, z + lift],
                tape,
                false,
            );
        }
    } else {
        m.cuboid([-hw, h - lift, -t / 2.0], [hw, h, t / 2.0], tape, false);
        for x in [hw - lift, -hw] {
            m.cuboid(
                [x, h * 0.7, -t / 2.0],
                [x + lift, h - lift, t / 2.0],
                tape,
                false,
            );
        }
    }
    m.socket(
        "socket_label_top",
        [
            if along_z { hw * 0.5 } else { 0.0 },
            h,
            if along_z { 0.0 } else { hd * 0.5 },
        ],
        [0.0, 1.0, 0.0],
    );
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
        [
            kit.num("container.width"),
            kit.num("container.height"),
            kit.num(&format!("container.{k}.length")),
        ]
    }
}

/// A container on the ground, doors at +Z (front). `paint` overrides the
/// colour picked from `container.paint` (for firm colours).
pub fn container(kit: &Kit, seed: u64, size: ContainerSize, paint: Option<u8>, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "container", &[size as u64, key]);
    let [w, h, l] = size.size(kit);
    let (hw, hl) = (w / 2.0, l / 2.0);
    let paint = paint.unwrap_or_else(|| *rng.pick(kit.colors("container.paint")));
    let frame = kit.color("container.frame");
    let c = kit.num("container.casting");
    // body, slightly inset so frame and corrugation stand proud
    let inset = 0.03;
    m.cuboid(
        [-hw + inset, c * 0.5, -hl + inset],
        [hw - inset, h - c * 0.5, hl - inset],
        paint,
        true,
    );
    // corrugation: vertical ribs on both long sides and the roof
    let pitch = kit.num("container.rib_pitch");
    let n = (l / pitch).floor() as usize;
    for i in 1..n {
        let z = -hl + l * i as f32 / n as f32;
        for side in [-1.0f32, 1.0] {
            let x = side * (hw - inset);
            let (x0, x1) = if side > 0.0 {
                (x, x + 0.025)
            } else {
                (x - 0.025, x)
            };
            m.cuboid(
                [x0, c, z - pitch * 0.18],
                [x1, h - c, z + pitch * 0.18],
                paint,
                false,
            );
        }
        if i % 2 == 0 {
            m.cuboid(
                [-hw + c, h - c * 0.5, z - pitch * 0.2],
                [hw - c, h - c * 0.5 + 0.02, z + pitch * 0.2],
                paint,
                false,
            );
        }
    }
    // frame: corner posts and top/bottom rails
    for &(x, z) in &[(-hw, -hl), (hw, -hl), (hw, hl), (-hw, hl)] {
        let (sx, sz) = (if x > 0.0 { -c } else { c }, if z > 0.0 { -c } else { c });
        m.cuboid(
            [x.min(x + sx), 0.0, z.min(z + sz)],
            [x.max(x + sx), h, z.max(z + sz)],
            frame,
            true,
        );
    }
    for y in [0.0, h - c] {
        for x in [-hw, hw - c] {
            m.cuboid([x, y, -hl + c], [x + c, y + c, hl - c], frame, true);
        }
        for z in [-hl, hl - c] {
            m.cuboid([-hw + c, y, z], [hw - c, y + c, z + c], frame, true);
        }
    }
    // door end: seam and four locking bars
    let bar = kit.color("container.bar");
    m.cuboid(
        [-0.01, c, hl - inset],
        [0.01, h - c, hl - inset + 0.02],
        frame,
        false,
    );
    for x in [-hw * 0.75, -hw * 0.25, hw * 0.25, hw * 0.75] {
        m.cuboid(
            [x - 0.02, c, hl - inset],
            [x + 0.02, h - c, hl - inset + 0.04],
            bar,
            false,
        );
    }
    m.socket(
        "socket_logo_left",
        [-hw - 0.03, h * 0.55, 0.0],
        [-1.0, 0.0, 0.0],
    );
    m.socket(
        "socket_logo_right",
        [hw + 0.03, h * 0.55, 0.0],
        [1.0, 0.0, 0.0],
    );
    m.socket("socket_stack", [0.0, h, 0.0], [0.0, 1.0, 0.0]);
    m
}
