//! Fittings of the shipment chain, front +Z, pivot bottom centre: post
//! counter, storage shelf, street letter box, house mailbox, letter tray and
//! the letter line with its pigeonholes. Sizes and colours are data
//! (`postkit.*` in `procgen.ron`). The parcel locker is in [`crate::street`],
//! the roll cage in [`crate::conveyor`], containers in [`crate::cargo`].

use crate::cargo::ParcelTier;
use crate::kit::Kit;
use crate::mesh::Mesh;

/// Post counter: the clerk stands behind it (-Z), the customer in front.
/// The band along the front carries the firm colour.
pub fn counter(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (w, d, h) = (kit.num("postkit.counter_width") / 2.0, kit.num("postkit.counter_depth") / 2.0, kit.num("postkit.counter_height"));
    let (body, top, band) = (kit.color("postkit.counter"), kit.color("postkit.counter_top"), kit.color("postkit.firm"));
    m.cuboid([-w, 0.0, -d], [w, h - 0.05, d], body, false);
    m.cuboid([-w - 0.04, h - 0.05, -d - 0.02], [w + 0.04, h, d + 0.08], top, true);
    m.cuboid([-w, h * 0.55, d], [w, h * 0.8, d + 0.015], band, false);
    m.cuboid([-w, 0.0, d], [w, 0.08, d + 0.015], kit.color("postkit.plinth"), false);
    // on the clerk's side: screen on a foot, and the scale for parcels beside it
    let dark = kit.color("postkit.screen");
    m.cuboid([-w * 0.55, h, -d * 0.5], [-w * 0.45, h + 0.12, -d * 0.4], dark, false);
    m.cuboid([-w * 0.8, h + 0.12, -d * 0.5], [-w * 0.2, h + 0.42, -d * 0.42], dark, true);
    m.cuboid([w * 0.25, h, -d * 0.6], [w * 0.8, h + 0.05, d * 0.5], kit.color("postkit.metal"), false);
    m.socket("socket_staff", [0.0, 0.0, -d - 0.45], [0.0, 0.0, 1.0]);
    m.socket("socket_customer", [0.0, 0.0, d + 0.6], [0.0, 0.0, -1.0]);
    m.socket("socket_parcel", [w * 0.52, h + 0.05, 0.0], [0.0, 1.0, 0.0]);
    m
}

/// Storage shelf: `bays` bays along X with `levels` boards each, open to +Z.
pub fn shelf(kit: &Kit, bays: usize, levels: usize) -> Mesh {
    let mut m = Mesh::new();
    let (bays, levels) = (bays.max(1), levels.max(1));
    let (bw, d, lh) = (kit.num("postkit.shelf_bay"), kit.num("postkit.shelf_depth") / 2.0, kit.num("postkit.shelf_level"));
    let (post, board) = (kit.color("postkit.metal"), kit.color("postkit.shelf_board"));
    let (w, t, foot) = (bw * bays as f32, 0.05, 0.1);
    let h = foot + lh * levels as f32;
    for i in 0..=bays {
        let x = (-w / 2.0 + bw * i as f32).clamp(-w / 2.0 + t / 2.0, w / 2.0 - t / 2.0);
        for z in [-d, d - t] {
            m.cuboid([x - t / 2.0, 0.0, z], [x + t / 2.0, h, z + t], post, false);
        }
    }
    for l in 0..levels {
        let y = foot + lh * l as f32;
        m.cuboid([-w / 2.0, y - 0.04, -d], [w / 2.0, y, d], board, true);
    }
    m.cuboid([-w / 2.0, h - 0.04, -d], [w / 2.0, h, d], board, true);
    m
}

/// Letter box on the pavement in the firm colour: slot to the front, the
/// plate with the collection times below it.
pub fn postbox(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (w, d, h) = (kit.num("postkit.postbox_width") / 2.0, kit.num("postkit.postbox_depth") / 2.0, kit.num("postkit.postbox_height"));
    let (firm, dark) = (kit.color("postkit.firm"), kit.color("postkit.screen"));
    let (foot, leg) = (h * 0.3, 0.025);
    for (sx, sz) in [(-1.0f32, -1.0f32), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        let (x, z) = (sx * (w - 0.06), sz * (d - 0.06));
        m.cuboid([x - leg, 0.0, z - leg], [x + leg, foot, z + leg], kit.color("postkit.plinth"), false);
    }
    // the box and its vaulted roof, both inside the footprint of the data
    let rise = w * 0.55;
    let eave = h - rise;
    m.bevel_box([-w, foot, -d], [w, eave, d], 0.03, firm, true);
    const ARC: usize = 6;
    let arc = |i: usize| {
        let a = std::f32::consts::PI * i as f32 / ARC as f32;
        (-w * a.cos(), eave + rise * a.sin())
    };
    for i in 0..ARC {
        let ((x0, y0), (x1, y1)) = (arc(i), arc(i + 1));
        m.quad([x0, y0, d], [x1, y1, d], [x1, y1, -d], [x0, y0, -d], firm);
        m.tri([x0, y0, d], [0.0, eave, d], [x1, y1, d], firm);
        m.tri([x1, y1, -d], [0.0, eave, -d], [x0, y0, -d], firm);
    }
    // slot under its flap, the sign below it
    let slot = eave - 0.12;
    m.cuboid([-w * 0.7, slot, d], [w * 0.7, slot + 0.05, d + 0.012], dark, false);
    m.cuboid([-w * 0.78, slot + 0.05, d], [w * 0.78, slot + 0.09, d + 0.04], firm, true);
    let sign = [foot + (slot - foot) * 0.2, foot + (slot - foot) * 0.75];
    m.cuboid([-w * 0.55, sign[0], d], [w * 0.55, sign[1], d + 0.012], kit.color("postkit.plate"), false);
    m.socket("socket_logo_front", [0.0, (sign[0] + sign[1]) / 2.0, d + 0.013], [0.0, 0.0, 1.0]);
    m
}

/// Mailbox of a house on its post by the garden gate: only letters fit.
pub fn house_mailbox(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (h, bw, bh, bd) = (kit.num("postkit.mailbox_height"), 0.17, 0.24, 0.06);
    let (post, body) = (kit.color("postkit.metal"), kit.color("postkit.mailbox"));
    m.cuboid([-0.025, 0.0, -0.025], [0.025, h - bh, 0.025], post, false);
    m.cuboid([-bw, h - bh, -bd], [bw, h, bd], body, true);
    m.cuboid([-bw - 0.01, h - 0.07, -bd - 0.01], [bw + 0.01, h - 0.04, bd + 0.03], body, true);
    m.cuboid([-bw * 0.8, h - 0.11, bd], [bw * 0.8, h - 0.085, bd + 0.01], kit.color("postkit.screen"), false);
    m.socket("socket_letter", [0.0, h - 0.1, bd + 0.02], [0.0, 0.0, 1.0]);
    m
}

/// Letter tray: an open crate with the footprint of an M parcel, `fill`
/// (0 to 1) of it full of letters standing on edge.
pub fn letter_tray(kit: &Kit, fill: f32) -> Mesh {
    let mut m = Mesh::new();
    let [w, h, d] = ParcelTier::M.size(kit);
    let (hw, hd, t) = (w / 2.0, d / 2.0, 0.012);
    let tray = kit.color("postkit.tray");
    m.cuboid([-hw, 0.0, -hd], [hw, t, hd], tray, true);
    for sx in [-1.0f32, 1.0] {
        let x = sx * (hw - t / 2.0);
        m.cuboid([x - t / 2.0, t, -hd], [x + t / 2.0, h, hd], tray, false);
    }
    for sz in [-1.0f32, 1.0] {
        let z = sz * (hd - t / 2.0);
        m.cuboid([-hw + t, t, z - t / 2.0], [hw - t, h, z + t / 2.0], tray, false);
    }
    let fill = fill.clamp(0.0, 1.0);
    if fill > 0.0 {
        // letters stand across the tray and fill it from the left
        let end = -hw + t + (w - 2.0 * t) * fill;
        m.cuboid([-hw + t, t, -hd + t], [end, h * 0.82, hd - t], kit.color("postkit.letters"), false);
    }
    m
}

/// Letter line: `cells` metres of sorting desk along X with a rack of
/// pigeonholes above the back edge, one compartment per destination.
pub fn letter_line(kit: &Kit, cells: usize) -> Mesh {
    let mut m = Mesh::new();
    let w = cells.max(1) as f32;
    let (d, h, rack) = (kit.num("postkit.line_depth") / 2.0, kit.num("postkit.line_height"), kit.num("postkit.line_rack"));
    let (hole, rows) = (kit.num("postkit.line_hole"), kit.num("postkit.line_rows") as usize);
    let (metal, board, wood) = (kit.color("postkit.metal"), kit.color("postkit.counter_top"), kit.color("postkit.shelf_board"));
    for x in [-w / 2.0 + 0.03, w / 2.0 - 0.08] {
        for z in [-d + 0.03, d - 0.08] {
            m.cuboid([x, 0.0, z], [x + 0.05, h - 0.04, z + 0.05], metal, false);
        }
    }
    m.cuboid([-w / 2.0, h - 0.04, -d], [w / 2.0, h, d], board, true);
    // the rack: back panel, shelves and dividers
    let (back, front, t) = (-d, -d + kit.num("postkit.line_rack_depth"), 0.02);
    m.cuboid([-w / 2.0, h, back], [w / 2.0, h + rack, back + t], wood, false);
    for r in 1..=rows {
        let y = h + rack * r as f32 / rows as f32;
        m.cuboid([-w / 2.0, y - t, back + t], [w / 2.0, y, front], wood, true);
    }
    let cols = (w / hole).round().max(1.0) as usize;
    for c in 0..=cols {
        let x = (-w / 2.0 + w * c as f32 / cols as f32).clamp(-w / 2.0 + t / 2.0, w / 2.0 - t / 2.0);
        m.cuboid([x - t / 2.0, h, back + t], [x + t / 2.0, h + rack - t, front], wood, false);
    }
    m.socket("socket_staff", [0.0, 0.0, d + 0.45], [0.0, 0.0, -1.0]);
    m.socket("socket_tray", [0.0, h, d * 0.3], [0.0, 1.0, 0.0]);
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_fittings_have_their_data_sizes_and_stand_on_the_ground() {
        let kit = Kit::load_default().expect("kit");
        let size = |m: &Mesh| {
            let b = m.bounds().expect("not empty");
            assert!(b.min[1].abs() < 1e-3, "stands on the ground: {:?}", b.min);
            b.size()
        };
        let c = counter(&kit);
        assert!(size(&c)[0] >= kit.num("postkit.counter_width") && size(&c)[1] > kit.num("postkit.counter_height"));
        assert!(c.socket_named("socket_staff").unwrap().pos[2] < 0.0 && c.socket_named("socket_customer").unwrap().pos[2] > 0.0);
        let s = size(&shelf(&kit, 3, 4));
        assert!((s[0] - 3.0 * kit.num("postkit.shelf_bay")).abs() < 1e-3);
        assert!((s[1] - (0.1 + 4.0 * kit.num("postkit.shelf_level"))).abs() < 1e-3);
        assert!((size(&postbox(&kit))[1] - kit.num("postkit.postbox_height")).abs() < 1e-3);
        assert!((size(&house_mailbox(&kit))[1] - kit.num("postkit.mailbox_height")).abs() < 1e-3);
        // a letter tray takes exactly the place of an M parcel
        let tray = size(&letter_tray(&kit, 0.6));
        let m = ParcelTier::M.size(&kit);
        for k in 0..3 {
            assert!((tray[k] - m[k]).abs() < 1e-3, "{tray:?} against {m:?}");
        }
        assert!(letter_tray(&kit, 0.0).triangle_count() < letter_tray(&kit, 0.5).triangle_count());
        let line = size(&letter_line(&kit, 2));
        assert!((line[0] - 2.0).abs() < 1e-3 && line[1] > kit.num("postkit.line_height") + kit.num("postkit.line_rack") - 1e-3);
        // an open container shows its hold: the doors stand out in front and to both sides
        use crate::cargo::{container, container_open, ContainerSize};
        let (shut, open) = (container(&kit, 7, ContainerSize::Ft20, None, 1), container_open(&kit, 7, ContainerSize::Ft20, None, 1, 1.0));
        let (bs, bo) = (shut.bounds().unwrap(), open.bounds().unwrap());
        assert!(bo.max[2] > bs.max[2] + 0.3 && bo.size()[0] > bs.size()[0] + 0.5, "{:?} against {:?}", bo.size(), bs.size());
        assert_eq!(container_open(&kit, 7, ContainerSize::Ft20, None, 1, 0.0).positions, shut.positions);
        // the container chassis is long enough for a forty-foot box and offers it a seat
        let chassis = crate::estate::container_chassis(&kit);
        let cb = chassis.bounds().unwrap();
        assert!(cb.min[1].abs() < 1e-3 && cb.size()[2] >= kit.num("container.ft40.length") && cb.size()[2] < 13.0);
        let seat = chassis.socket_named("socket_container").expect("seat");
        assert!((seat.pos[1] - cb.max[1]).abs() < 1e-3 && chassis.triangle_count() <= 600, "{}", chassis.triangle_count());
        for (name, mesh, cap) in [
            ("counter", counter(&kit), 120),
            ("shelf", shelf(&kit, 3, 4), 260),
            ("postbox", postbox(&kit), 200),
            ("mailbox", house_mailbox(&kit), 60),
            ("tray", letter_tray(&kit, 1.0), 80),
            ("line", letter_line(&kit, 2), 320),
        ] {
            assert!(mesh.triangle_count() <= cap, "{name}: {}", mesh.triangle_count());
        }
    }
}
