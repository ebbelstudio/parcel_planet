//! Buildings of the goods yard built by code after
//! `referenzen/logistik/05-gueterbahnhof`: the signal box, the engine shed
//! and the signal gantry across the tracks. Front +Z, pivot bottom centre;
//! tracks run along Z. Sizes and colours are data (`railyard.*` in
//! `procgen.ron`).

use crate::kit::Kit;
use crate::mesh::Mesh;

/// Signal box: a brick base with a door, a glazed cabin that overhangs it
/// on all sides and a pyramid roof.
pub fn signal_box(kit: &Kit) -> Mesh {
    let mut m = Mesh::new();
    let (b, h, c) = (kit.num("railyard.box.base") / 2.0, kit.num("railyard.box.height"), kit.num("railyard.box.cabin") / 2.0);
    let (wall, trim, glass, roof) = (kit.color("railyard.wall"), kit.color("railyard.trim"), kit.color("railyard.glass"), kit.color("railyard.roof"));
    m.cuboid([-b, 0.0, -b], [b, h, b], wall, false);
    m.cuboid([-b - 0.05, 0.0, -b - 0.05], [b + 0.05, 0.4, b + 0.05], kit.darker(wall, 1), false);
    m.cuboid([-0.5, 0.0, b], [0.5, 2.1, b + 0.03], kit.color("railyard.door"), false);
    m.cuboid([-0.4, 2.8, b], [0.4, 3.8, b + 0.03], glass, false);
    // cabin: floor slab, window band between sill and head, corner posts
    let (sill, head, top) = (h + 0.9, h + 2.2, h + 2.6);
    m.cuboid([-c, h, -c], [c, sill, c], trim, true);
    m.cuboid([-c + 0.04, sill, -c + 0.04], [c - 0.04, head, c - 0.04], glass, false);
    m.cuboid([-c, head, -c], [c, top, c], trim, false);
    for x in [-c, c - 0.18] {
        for z in [-c, c - 0.18] {
            m.cuboid([x, sill, z], [x + 0.18, head, z + 0.18], trim, false);
        }
    }
    for i in 1..4 {
        let t = -c + 2.0 * c * i as f32 / 4.0;
        for z in [-c, c - 0.06] {
            m.cuboid([t - 0.04, sill, z], [t + 0.04, head, z + 0.06], trim, false);
        }
        for x in [-c, c - 0.06] {
            m.cuboid([x, sill, t - 0.04], [x + 0.06, head, t + 0.04], trim, false);
        }
    }
    let (e, apex) = (c + 0.35, [0.0, top + 1.5, 0.0]);
    let corners = [[-e, top, -e], [e, top, -e], [e, top, e], [-e, top, e]];
    for i in 0..4 {
        m.convex_tri(corners[i], corners[(i + 1) % 4], apex, [0.0, top, 0.0], roof);
    }
    m.quad(corners[0], corners[1], corners[2], corners[3], kit.darker(roof, 1));
    m
}

/// Engine shed with `stalls` tracks side by side: brick walls, a gable roof
/// over each stall, a tall dark door per track on the front and windows
/// along the sides. `socket_track_<i>` lies on the ground in each doorway.
pub fn engine_shed(kit: &Kit, stalls: usize) -> Mesh {
    let mut m = Mesh::new();
    let stalls = stalls.max(1);
    let (stall, d, eave) = (kit.num("railyard.shed.stall"), kit.num("railyard.shed.depth") / 2.0, kit.num("railyard.shed.eave"));
    let (dw, dh) = (kit.num("railyard.shed.door_width") / 2.0, kit.num("railyard.shed.door_height"));
    let (wall, trim, glass, roof, door) = (kit.color("railyard.wall"), kit.color("railyard.trim"), kit.color("railyard.glass"), kit.color("railyard.roof"), kit.color("railyard.door"));
    let w = stall * stalls as f32 / 2.0;
    m.cuboid([-w, 0.0, -d], [w, eave, d], wall, false);
    m.cuboid([-w - 0.05, 0.0, -d - 0.05], [w + 0.05, 0.5, d + 0.05], kit.darker(wall, 1), false);
    let ridge = eave + stall * 0.28;
    for i in 0..stalls {
        let x = -w + stall * (i as f32 + 0.5);
        let (a, b) = (x - stall / 2.0, x + stall / 2.0);
        let center = [x, eave, 0.0];
        let o = 0.3;
        m.convex_quad([[a, eave, -d - o], [a, eave, d + o], [x, ridge, d + o], [x, ridge, -d - o]], center, roof);
        m.convex_quad([[b, eave, -d - o], [b, eave, d + o], [x, ridge, d + o], [x, ridge, -d - o]], center, roof);
        for z in [-d, d] {
            m.convex_tri([a, eave, z], [b, eave, z], [x, ridge - 0.05, z], center, wall);
        }
        // door with a light lintel and a round light in the gable
        m.cuboid([x - dw, 0.0, d], [x + dw, dh, d + 0.04], door, false);
        m.cuboid([x - dw - 0.2, dh, d], [x + dw + 0.2, dh + 0.3, d + 0.06], trim, false);
        m.cylinder([x, eave + 0.15, d + 0.02], 0.45, 0.45, 0.0, 8, glass, true);
        m.cuboid([x - 0.45, eave + 0.1, d], [x + 0.45, eave + 0.9, d + 0.03], glass, false);
        m.socket(&format!("socket_track_{i}"), [x, 0.0, d], [0.0, 0.0, 1.0]);
        // smoke vent on the ridge
        m.cuboid([x - 0.35, ridge - 0.1, -1.5], [x + 0.35, ridge + 0.5, 1.5], kit.darker(roof, 1), false);
    }
    let bays = 6;
    for side in [-1.0f32, 1.0] {
        let x = side * w;
        for i in 0..bays {
            let z = -d + 2.0 * d * (i as f32 + 0.5) / bays as f32;
            m.cuboid([x.min(x + side * 0.03), 2.2, z - 0.8], [x.max(x + side * 0.03), 4.6, z + 0.8], glass, false);
            m.cuboid([x.min(x + side * 0.05), 2.0, z - 0.9], [x.max(x + side * 0.05), 2.2, z + 0.9], trim, false);
        }
    }
    m
}

/// Signal gantry across `tracks` tracks: two lattice posts, a truss with a
/// walkway and one signal head above each track, facing +Z.
pub fn signal_gantry(kit: &Kit, tracks: usize) -> Mesh {
    let mut m = Mesh::new();
    let tracks = tracks.max(1);
    let (pitch, clear) = (kit.num("railyard.track_pitch"), kit.num("railyard.gantry.clearance"));
    let (steel, head) = (kit.color("railyard.steel"), kit.color("railyard.signal"));
    let w = pitch * tracks as f32 / 2.0;
    let (t, depth, truss) = (0.12, 0.5, 0.9);
    for side in [-1.0f32, 1.0] {
        let x = side * w;
        for z in [-depth, depth] {
            m.beam([x, 0.0, z], [x, clear + truss, z], t, steel);
        }
        let steps = 5;
        for i in 0..steps {
            let y = |i: usize| 0.3 + (clear - 0.3) * i as f32 / steps as f32;
            let (y0, y1) = (y(i), y(i + 1));
            let (za, zb) = if i % 2 == 0 { (-depth, depth) } else { (depth, -depth) };
            m.beam([x, y0, za], [x, y1, zb], t * 0.6, steel);
        }
        m.cuboid([x - 0.4, 0.0, -depth - 0.3], [x + 0.4, 0.3, depth + 0.3], kit.darker(steel, 1), false);
    }
    // truss: two chords at the bottom and the top, diagonals between them, walkway on top
    for z in [-depth, depth] {
        m.beam([-w, clear, z], [w, clear, z], t, steel);
        m.beam([-w, clear + truss, z], [w, clear + truss, z], t, steel);
        let panels = tracks * 2;
        for i in 0..panels {
            let (a, b) = (-w + 2.0 * w * i as f32 / panels as f32, -w + 2.0 * w * (i + 1) as f32 / panels as f32);
            let (ya, yb) = if i % 2 == 0 { (clear, clear + truss) } else { (clear + truss, clear) };
            m.beam([a, ya, z], [b, yb, z], t * 0.6, steel);
        }
    }
    m.cuboid([-w, clear + truss, -depth], [w, clear + truss + 0.05, depth], kit.darker(steel, 1), true);
    // signal heads hang in front of the truss
    for i in 0..tracks {
        let x = -w + pitch * (i as f32 + 0.5);
        let z = depth + 0.1;
        m.cuboid([x - 0.3, clear - 0.9, z], [x + 0.3, clear + 0.7, z + 0.25], head, true);
        m.beam([x, clear + 0.7, z + 0.12], [x, clear + truss, depth], 0.08, steel);
        for (y, lamp) in [(clear + 0.25, kit.color("railyard.lamp_stop")), (clear - 0.45, kit.color("railyard.lamp_go"))] {
            m.cuboid([x - 0.14, y - 0.14, z + 0.25], [x + 0.14, y + 0.14, z + 0.28], lamp, false);
        }
    }
    m
}
