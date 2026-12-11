//! Things a figure holds or carries, after `referenzen/pops/03-figuren-grundhaltung`
//! and `referenzen/logistik/21-firmenauftritt`: courier bag, hand scanner,
//! paper cup and shopping bag. The pivot is the grip, so the view hangs a
//! piece on the hand bone as it is: +Y up, front +Z. Parcels come from
//! [`crate::cargo::parcel`]. Sizes and colours are data (`handheld.*` in
//! `procgen.ron`).

use crate::kit::Kit;
use crate::mesh::Mesh;

/// Courier's shoulder bag in the firm colour: the body hangs below the
/// grip, the flap closes over the front, the strap rises to the shoulder.
pub fn courier_bag(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (w, h, d) = (kit.num("handheld.bag_width") / 2.0, kit.num("handheld.bag_height"), kit.num("handheld.bag_depth") / 2.0);
    let (cloth, flap, strap) = (kit.color("handheld.bag"), kit.color("handheld.bag_flap"), kit.color("handheld.strap"));
    m.bevel_box([-w, -h, -d], [w, 0.0, d], 0.02, cloth, true);
    m.cuboid([-w - 0.006, -h * 0.55, d], [w + 0.006, 0.006, d + 0.012], flap, true);
    m.cuboid([-w - 0.006, 0.0, -d], [w + 0.006, 0.006, d + 0.012], flap, false);
    m.cuboid([-0.03, -h * 0.5, d + 0.012], [0.03, -h * 0.38, d + 0.02], kit.color("handheld.buckle"), false);
    // strap from both ends of the bag up to the shoulder
    let top = [0.0, kit.num("handheld.strap_rise"), 0.0];
    for x in [-w, w] {
        m.beam_wh([x, -0.02, 0.0], top, 0.035, 0.01, strap);
    }
    m
}

/// Hand scanner: a grip with a head tilted forward, screen on top.
pub fn scanner(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (body, screen) = (kit.color("handheld.scanner"), kit.color("handheld.screen"));
    let l = kit.num("handheld.scanner_length");
    m.bevel_box([-0.022, -0.09, -0.018], [0.022, 0.01, 0.018], 0.006, body, true);
    m.bevel_box([-0.036, 0.0, -0.03], [0.036, 0.03, l], 0.008, body, true);
    m.cuboid([-0.028, 0.03, 0.0], [0.028, 0.033, l - 0.02], screen, false);
    m.cuboid([-0.02, 0.006, l], [0.02, 0.024, l + 0.004], kit.color("handheld.scan_light"), false);
    m
}

/// Paper cup with a lid, held around the middle.
pub fn cup(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (r, h) = (kit.num("handheld.cup_radius"), kit.num("handheld.cup_height"));
    m.cylinder([0.0, -h / 2.0, 0.0], r * 0.78, r, h, 8, kit.color("handheld.cup"), true);
    m.cylinder([0.0, -h * 0.18, 0.0], r * 0.93, r * 0.97, h * 0.32, 8, kit.color("handheld.cup_sleeve"), false);
    m.cylinder([0.0, h / 2.0, 0.0], r * 1.06, r * 0.9, h * 0.1, 8, kit.color("handheld.cup_lid"), true);
    m
}

/// Paper shopping bag hanging from its two handles; `key` picks the colour.
pub fn shopping_bag(kit: &Kit, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let (w, h, d) = (kit.num("handheld.shopper_width") / 2.0, kit.num("handheld.shopper_height"), kit.num("handheld.shopper_depth") / 2.0);
    let colors = kit.colors("handheld.shoppers");
    let paper = colors[(key % colors.len() as u64) as usize];
    let drop = kit.num("handheld.shopper_handle");
    m.cuboid([-w, -drop - h, -d], [w, -drop, d], paper, true);
    let cord = kit.color("handheld.strap");
    for z in [-d, d] {
        for x in [-w * 0.45, w * 0.45] {
            m.beam([x, -drop, z], [x * 0.3, 0.0, z * 0.3], 0.008, cord);
        }
        m.beam([-w * 0.135, 0.0, z * 0.3], [w * 0.135, 0.0, z * 0.3], 0.008, cord);
    }
    m
}
