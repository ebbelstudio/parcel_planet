//! Openings for walls: door, window, roll gate, dock gate with ramp and
//! shopfront. Each stands on the floor of its storey (y = 0), centred on
//! x = 0, with the outer wall face at z = 0 and the room behind it at -Z.
//! The piece brings frame, reveal lining, glass, leaf or curtain; the hole in
//! the wall belongs to the shell. Sizes and colours are data (`chain.*`, the
//! dock height and ramp of the halls `hall.dock_h`, `hall.ramp_reach`).

use super::dressing::awning;
use crate::building::DoorLeaf;
use crate::kit::Kit;
use crate::mesh::{Mesh, Place};

/// An opening: the fixed body, door leaves that swing (hinge on their own
/// Y axis, see [`DoorLeaf`]) and, for gates, the roll curtain.
#[derive(Clone, Debug)]
pub struct Opening {
    pub body: Mesh,
    pub leaves: Vec<DoorLeaf>,
    pub curtain: Option<Curtain>,
}

/// A roll curtain: clear width, sill and head height, depth of its front
/// face, slat and bottom bar colours, distance of the grooves.
#[derive(Clone, Copy, Debug)]
pub struct Curtain {
    pub w: f32,
    pub sill: f32,
    pub head: f32,
    pub z: f32,
    pub slat: u8,
    pub groove: u8,
    pub pitch: f32,
}

impl Opening {
    /// Body, leaves and curtain as one mesh, `open` from 0 (shut) to 1.
    pub fn merged(&self, open: f32) -> Mesh {
        let mut m = self.body.clone();
        for leaf in &self.leaves {
            m.extend_placed(&leaf.mesh, &leaf.place(open));
        }
        if let Some(c) = &self.curtain {
            m.extend(&roll_gate_curtain(c, open));
        }
        m
    }
}

/// The curtain of a roll gate rolled up by `open` (0 shut, 1 up): slats
/// from the bottom bar to the head, grooves on the front every `pitch`.
pub fn roll_gate_curtain(c: &Curtain, open: f32) -> Mesh {
    let mut m = Mesh::new();
    let (hw, bar) = (c.w / 2.0, 0.08);
    let span = c.head - c.sill - bar;
    let bottom = c.sill + span * open.clamp(0.0, 1.0);
    m.cuboid([-hw, bottom, c.z - 0.04], [hw, bottom + bar, c.z], c.groove, false);
    if c.head - bottom - bar > 0.01 {
        m.cuboid([-hw, bottom + bar, c.z - 0.03], [hw, c.head, c.z - 0.01], c.slat, false);
        let mut y = c.head - c.pitch;
        while y > bottom + bar + 0.02 {
            m.quad([-hw, y, c.z - 0.005], [hw, y, c.z - 0.005], [hw, y + 0.03, c.z - 0.005], [-hw, y + 0.03, c.z - 0.005], c.groove);
            y -= c.pitch;
        }
    }
    m
}

/// Frame around an opening `w` × `h` from `sill`: jambs and head standing
/// proud of the wall, lining in the reveal behind.
fn frame(m: &mut Mesh, kit: &Kit, w: f32, sill: f32, h: f32, color: u8, with_sill_lining: bool) {
    let (f, fd, rv) = (kit.num("chain.frame"), kit.num("chain.frame_depth"), kit.num("chain.reveal"));
    let (hw, top) = (w / 2.0, sill + h);
    m.cuboid([-hw - f, sill, 0.0], [-hw, top + f, fd], color, false);
    m.cuboid([hw, sill, 0.0], [hw + f, top + f, fd], color, false);
    m.cuboid([-hw, top, 0.0], [hw, top + f, fd], color, true);
    // lining of the reveal: the inside faces of the hole
    let t = 0.02;
    m.cuboid([-hw, sill, -rv], [-hw + t, top, 0.0], color, false);
    m.cuboid([hw - t, sill, -rv], [hw, top, 0.0], color, false);
    m.cuboid([-hw, top - t, -rv], [hw, top, 0.0], color, true);
    if with_sill_lining {
        m.cuboid([-hw, sill, -rv], [hw, sill + t, 0.0], color, false);
    }
}

/// A door leaf `w` × `h` in its own frame (hinge on the Y axis, closed leaf
/// along +X facing +Z), with a glazed panel when `glazed`.
fn leaf(kit: &Kit, w: f32, h: f32, body: u8, glazed: bool) -> Mesh {
    let mut m = Mesh::new();
    let t = 0.05;
    m.cuboid([0.0, 0.0, -t], [w, h, 0.0], body, false);
    let glass = kit.color("chain.glass");
    let inset = 0.1;
    if glazed {
        m.cuboid([inset, h * 0.2, -0.002], [w - inset, h - inset, 0.006], glass, false);
    } else {
        m.cuboid([inset, h * 0.62, -0.002], [w - inset, h - inset - 0.1, 0.006], glass, false);
    }
    let handle = kit.color("chain.handle");
    m.cuboid([w - inset - 0.08, h * 0.45, 0.0], [w - inset, h * 0.47, 0.06], handle, false);
    m
}

fn hinged(kit: &Kit, w: f32, h: f32, at_x: f32, body: u8, glazed: bool, main: bool) -> DoorLeaf {
    DoorLeaf {
        mesh: leaf(kit, w, h, body, glazed),
        hinge: [at_x, 0.0, -kit.num("chain.reveal") / 2.0 + 0.025],
        yaw: 0.0,
        open_yaw: kit.num("chain.door_open_deg").to_radians(),
        main,
    }
}

/// Door: frame, threshold and one leaf that swings into the room.
/// `socket_door` stands on the ground outside, facing the door.
pub fn door(kit: &Kit) -> Opening {
    let (w, h) = (kit.num("chain.door_w"), kit.num("chain.door_h"));
    let mut body = Mesh::new();
    frame(&mut body, kit, w, 0.0, h, kit.color("chain.frame"), false);
    body.cuboid([-w / 2.0, 0.0, -kit.num("chain.reveal")], [w / 2.0, 0.02, kit.num("chain.frame_depth")], kit.color("chain.sill"), false);
    body.socket("socket_door", [0.0, 0.0, kit.num("chain.socket_ahead")], [0.0, 0.0, -1.0]);
    let leaves = vec![hinged(kit, w, h, -w / 2.0, kit.color("chain.door"), false, true)];
    Opening { body, leaves, curtain: None }
}

/// Window: frame, outer sill, glass set back in the reveal, one mullion
/// and one transom. Stands on the storey floor, the glass from
/// `chain.window_sill` up.
pub fn window(kit: &Kit) -> Opening {
    let (w, h, sill) = (kit.num("chain.window_w"), kit.num("chain.window_h"), kit.num("chain.window_sill"));
    let (fc, glass) = (kit.color("chain.frame"), kit.color("chain.glass"));
    let mut m = Mesh::new();
    frame(&mut m, kit, w, sill, h, fc, true);
    let hw = w / 2.0;
    let gz = -kit.num("chain.reveal") / 2.0;
    m.cuboid([-hw, sill, gz - 0.01], [hw, sill + h, gz], glass, false);
    m.cuboid([-0.025, sill, gz], [0.025, sill + h, gz + 0.04], fc, false);
    let ty = sill + h * 0.7;
    m.cuboid([-hw, ty - 0.025, gz], [hw, ty + 0.025, gz + 0.04], fc, false);
    let f = kit.num("chain.frame");
    m.cuboid([-hw - f, sill - 0.06, 0.0], [hw + f, sill, kit.num("chain.frame_depth") + 0.06], kit.color("chain.sill"), true);
    Opening { body: m, leaves: Vec::new(), curtain: None }
}

/// Roll gate for vehicles at ground level: guide rails, coil box above the
/// head and the curtain (fully up at `open` 1 leaves the whole width and
/// all but the bottom bar of the height free). Sockets `socket_door` on the
/// ground outside and `socket_gate` in the middle of the gate.
pub fn roll_gate(kit: &Kit) -> Opening {
    let (w, h) = (kit.num("chain.roll_gate_w"), kit.num("chain.roll_gate_h"));
    gate(kit, w, h, 0.0, false)
}

/// Dock gate: the gate at truck height (`hall.dock_h`) on a loading
/// platform reaching `hall.ramp_reach` out, framed by the dark dock seal,
/// with bumpers on the platform edge. `socket_dock` on the ground where the
/// truck's tail stops, `socket_gate` in the middle of the gate.
pub fn dock_gate(kit: &Kit) -> Opening {
    let (w, h) = (kit.num("chain.dock_gate_w"), kit.num("chain.dock_gate_h"));
    gate(kit, w, h, kit.num("hall.dock_h"), true)
}

fn gate(kit: &Kit, w: f32, h: f32, sill: f32, dock: bool) -> Opening {
    let mut m = Mesh::new();
    let hw = w / 2.0;
    let top = sill + h;
    let (f, fd) = (kit.num("chain.frame"), kit.num("chain.frame_depth"));
    let rail = kit.color("chain.frame");
    m.cuboid([-hw - f, sill, 0.0], [-hw, top, fd], rail, false);
    m.cuboid([hw, sill, 0.0], [hw + f, top, fd], rail, false);
    let rb = kit.num("chain.roll_box");
    m.bevel_box([-hw - f, top, 0.0], [hw + f, top + rb, rb], 0.03, kit.color("chain.gate_box"), true);
    let rv = kit.num("chain.reveal");
    let t = 0.02;
    m.cuboid([-hw, sill, -rv], [-hw + t, top, 0.0], rail, false);
    m.cuboid([hw - t, sill, -rv], [hw, top, 0.0], rail, false);
    let ahead = kit.num("chain.socket_ahead");
    if dock {
        let (s, sd, reach) = (kit.num("chain.dock_seal"), kit.num("chain.dock_seal_depth"), kit.num("hall.ramp_reach"));
        let seal = kit.color("chain.seal");
        m.cuboid([-hw - f - s, sill, 0.0], [-hw - f, top + rb + s, sd], seal, false);
        m.cuboid([hw + f, sill, 0.0], [hw + f + s, top + rb + s, sd], seal, false);
        m.cuboid([-hw - f, top + rb, 0.0], [hw + f, top + rb + s, sd], seal, true);
        let pw = hw + f + s;
        m.bevel_box([-pw, 0.0, 0.0], [pw, sill, reach], 0.04, kit.color("chain.ramp"), false);
        m.cuboid([-hw, sill, sd], [hw, sill + 0.02, reach - 0.05], kit.color("chain.leveller"), false);
        let bumper = kit.color("chain.bumper");
        for x in [-hw + 0.15, hw - 0.45] {
            m.cuboid([x, sill - 0.45, reach], [x + 0.3, sill - 0.1, reach + 0.1], bumper, false);
        }
        m.socket("socket_dock", [0.0, 0.0, reach + ahead], [0.0, 0.0, -1.0]);
    } else {
        m.socket("socket_door", [0.0, 0.0, ahead], [0.0, 0.0, -1.0]);
    }
    m.socket("socket_gate", [0.0, sill + h / 2.0, 0.0], [0.0, 0.0, 1.0]);
    let curtain = Curtain {
        w,
        sill,
        head: top,
        z: -0.02,
        slat: kit.color("chain.gate"),
        groove: kit.color("chain.gate_groove"),
        pitch: kit.num("chain.gate_pitch"),
    };
    Opening { body: m, leaves: Vec::new(), curtain: Some(curtain) }
}

/// Shopfront: low bulkhead, glass from `chain.shop_sill`, a glazed door on
/// the right (seen from the street), the sign band in the firm colour with
/// `socket_sign` above it and the awning in the firm colour; partner signs
/// hang at `socket_partner_1` and `socket_partner_2` beside the band, the
/// awning at `socket_awning`.
pub fn shopfront(kit: &Kit) -> Opening {
    let (w, h, sill) = (kit.num("chain.shop_w"), kit.num("chain.shop_h"), kit.num("chain.shop_sill"));
    let (dw, band) = (kit.num("chain.door_w"), kit.num("chain.sign_band_h"));
    let (fc, glass) = (kit.color("chain.frame"), kit.color("chain.glass"));
    let mut m = Mesh::new();
    let hw = w / 2.0;
    frame(&mut m, kit, w, 0.0, h, fc, false);
    let gz = -kit.num("chain.reveal") / 2.0;
    // display window left of the door: bulkhead, glass, a mullion between
    let split = hw - dw;
    m.cuboid([-hw, 0.0, gz - 0.05], [split, sill, gz + 0.05], kit.color("chain.bulkhead"), false);
    m.cuboid([-hw, sill, gz - 0.01], [split, h, gz], glass, false);
    m.cuboid([split - 0.03, 0.0, gz], [split + 0.03, h, gz + 0.05], fc, false);
    let fan = h - kit.num("chain.door_h");
    if fan > 0.05 {
        m.cuboid([split, h - fan, gz - 0.01], [hw, h, gz], glass, false);
        m.cuboid([split, h - fan - 0.03, gz], [hw, h - fan + 0.03, gz + 0.05], fc, false);
    }
    m.cuboid([split, 0.0, -kit.num("chain.reveal")], [hw, 0.02, kit.num("chain.frame_depth")], kit.color("chain.sill"), false);
    // sign band: one flat face in the firm colour, the sign decal on it
    let (f, bd) = (kit.num("chain.frame"), kit.num("chain.sign_band_depth"));
    let y0 = h + f;
    m.bevel_box([-hw - f, y0, 0.0], [hw + f, y0 + band, bd], 0.02, kit.color("chain.sign_band"), true);
    m.socket("socket_sign", [0.0, y0 + band / 2.0, bd], [0.0, 0.0, 1.0]);
    let up = y0 + band + kit.num("chain.partner_lift");
    m.socket("socket_partner_1", [-hw - f, up, 0.0], [0.0, 0.0, 1.0]);
    m.socket("socket_partner_2", [hw + f, up, 0.0], [0.0, 0.0, 1.0]);
    m.socket("socket_door", [split + dw / 2.0, 0.0, kit.num("chain.socket_ahead")], [0.0, 0.0, -1.0]);
    // the awning hangs under the band, over the whole front
    let aw = awning(kit, w + 2.0 * f);
    m.socket("socket_awning", [0.0, y0, bd], [0.0, 0.0, 1.0]);
    m.extend_placed(&aw, &Place::at([0.0, y0, bd]));
    let leaves = vec![hinged(kit, dw, kit.num("chain.door_h"), hw, kit.color("chain.frame"), true, true)];
    // the shop door opens with its hinge on the right: mirror the leaf
    let leaves = leaves
        .into_iter()
        .map(|mut l| {
            l.yaw = std::f32::consts::PI;
            l.open_yaw = -l.open_yaw;
            l
        })
        .collect();
    Opening { body: m, leaves, curtain: None }
}
