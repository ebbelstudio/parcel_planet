//! Tests of the shipment chain pieces (track M, part 1): firm colour slots,
//! decal places, openings, firm dressing, bays, letter box, state post tones.

use procgen::chainkit::{awning, bay, dock_gate, door, firm_flag, partner_sign, roll_gate, shopfront, state_post_tone, window, Bay};
use procgen::gallery::pieces;
use procgen::kit::{Palette, SLOTS};
use procgen::mesh::{cross, dot, sub, Mesh, Socket, V3};
use procgen::post;
use procgen::Kit;
use std::collections::BTreeSet;
use std::sync::OnceLock;

fn kit() -> &'static Kit {
    static KIT: OnceLock<Kit> = OnceLock::new();
    KIT.get_or_init(|| Kit::load(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").as_path()).expect("kit loads"))
}

fn gallery() -> &'static Vec<procgen::gallery::Piece> {
    static G: OnceLock<Vec<procgen::gallery::Piece>> = OnceLock::new();
    G.get_or_init(|| pieces(kit(), 1, ""))
}

fn piece(id: &str) -> &'static Mesh {
    &gallery().iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{id} missing")).mesh
}

fn firm() -> u8 {
    kit().slot("firm_primary")
}

/// Pieces that show a firm's colour, and pieces that never do.
const FIRM: [&str; 8] = ["pg_post_counter", "pg_post_postbox", "pg_letter_tray", "pg_conv_roll_cage", "pg_shell_shopfront", "pg_firm_awning", "pg_firm_partner_sign", "pg_firm_flag"];
const NEUTRAL: [&str; 13] = [
    "pg_house_mailbox", "pg_post_shelf", "pg_letter_line", "pg_estate_fence", "pg_estate_barrier", "pg_shell_door", "pg_shell_window", "pg_shell_roll_gate", "pg_shell_dock_gate", "pg_slot_roll_cage", "pg_slot_container", "pg_slot_vehicle_van", "pg_slot_dock",
];

#[test]
fn gallery_ids_are_unique_and_the_chain_pieces_are_there() {
    let mut seen = BTreeSet::new();
    for p in gallery() {
        assert!(seen.insert(p.id.clone()), "{} twice in the gallery", p.id);
    }
    for id in FIRM.iter().chain(&NEUTRAL).chain(&["pg_shell_door_open", "pg_shell_roll_gate_open", "pg_slot_vehicle_truck", "pg_locker_console", "pg_container_open"]) {
        piece(id);
    }
}

fn glb_json(m: &Mesh, id: &str) -> serde_json::Value {
    let b = procgen::glb::to_glb(m, &kit().palette, id);
    let len = u32::from_le_bytes([b[12], b[13], b[14], b[15]]) as usize;
    serde_json::from_slice(&b[20..20 + len]).expect("json chunk")
}

#[test]
fn firm_faces_use_the_slot_and_the_glb_names_it_firm_primary() {
    for id in FIRM.iter().chain(&NEUTRAL) {
        let doc = glb_json(piece(id), id);
        let names: Vec<String> = doc["materials"].as_array().unwrap().iter().map(|m| m["name"].as_str().unwrap().to_string()).collect();
        for n in &names {
            assert!(kit().palette.index(n).is_some() && !n.is_empty() && n != "default", "{id}: material {n}");
        }
        let has = names.iter().any(|n| n == "firm_primary");
        assert_eq!(has, FIRM.contains(id), "{id}: firm_primary in {names:?}");
        // no texture and no texture coordinates: logos are decals, never in the mesh
        assert!(doc.get("images").is_none() && !doc.to_string().contains("TEXCOORD_0"), "{id}");
    }
}

#[test]
fn a_second_firm_colour_changes_only_the_firm_faces() {
    let coral = kit().palette.index("coral").unwrap();
    for id in FIRM {
        let m = piece(id);
        let a: Vec<[f32; 4]> = m.linear_colors(&kit().palette);
        let k2 = kit().clone().with_slot_preview("firm_primary", coral);
        let b: Vec<[f32; 4]> = m.linear_colors(&k2.palette);
        let mut area = (0.0, 0.0);
        for t in 0..m.triangle_count() {
            let i = t * 3;
            let ar = tri_area(m, i);
            area.0 += ar;
            if m.colors[i] == firm() {
                area.1 += ar;
            } else {
                assert_eq!(a[i], b[i], "{id}: a face outside the slot changed colour");
            }
        }
        assert!(area.1 / area.0 >= 0.05, "{id}: only {:.0} % of the surface shows the firm", area.1 / area.0 * 100.0);
    }
    // until a firm recolours them, the slots show the data colour of postkit.firm's slot
    assert_eq!(kit().palette.resolve(kit().color("postkit.firm")), kit().palette.resolve(firm()));
    assert!(SLOTS.iter().all(|s| Palette::slot(s).is_some_and(Palette::is_slot)));
}

fn tri_area(m: &Mesh, i: usize) -> f32 {
    let c = cross(sub(m.positions[i + 1], m.positions[i]), sub(m.positions[i + 2], m.positions[i]));
    dot(c, c).sqrt() / 2.0
}

/// Distance along `dir` from `o` to the nearest triangle, and its colour.
fn ray(m: &Mesh, o: V3, dir: V3) -> Option<(f32, u8)> {
    let mut best: Option<(f32, u8)> = None;
    for i in (0..m.positions.len()).step_by(3) {
        let (a, b, c) = (m.positions[i], m.positions[i + 1], m.positions[i + 2]);
        let (e1, e2) = (sub(b, a), sub(c, a));
        let p = cross(dir, e2);
        let det = dot(e1, p);
        if det.abs() < 1e-9 {
            continue;
        }
        let s = sub(o, a);
        let u = dot(s, p) / det;
        let q = cross(s, e1);
        let v = dot(dir, q) / det;
        let t = dot(e2, q) / det;
        if u < -1e-5 || v < -1e-5 || u + v > 1.0 + 1e-5 || t < 0.0 {
            continue;
        }
        if best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, m.colors[i]));
        }
    }
    best
}

/// M-14, M-15: a decal of `w` × `h` centred on the socket lies on one flat
/// face of one colour, nothing in front of it.
fn decal_fits(m: &Mesh, s: &Socket, w: f32, h: f32, id: &str) {
    let n = s.normal;
    let up_hint = if n[1].abs() > 0.9 { [0.0, 0.0, 1.0] } else { [0.0, 1.0, 0.0] };
    let side = procgen::mesh::norm(cross(up_hint, n));
    let up = procgen::mesh::norm(cross(n, side));
    let (off, step) = (0.1, 0.05);
    let mut colour = None;
    let (nx, ny) = ((w / step).round() as i32, (h / step).round() as i32);
    for ix in 0..=nx {
        for iy in 0..=ny {
            let (u, v) = (-w / 2.0 + w * ix as f32 / nx as f32, -h / 2.0 + h * iy as f32 / ny as f32);
            let p = [
                s.pos[0] + side[0] * u + up[0] * v + n[0] * off,
                s.pos[1] + side[1] * u + up[1] * v + n[1] * off,
                s.pos[2] + side[2] * u + up[2] * v + n[2] * off,
            ];
            let (t, c) = ray(m, p, [-n[0], -n[1], -n[2]]).unwrap_or_else(|| panic!("{id} {}: nothing under ({u}, {v})", s.name));
            assert!(t >= off - 0.005 && t <= off + 0.03, "{id} {}: surface {:.3} m off at ({u:.2}, {v:.2})", s.name, t - off);
            assert!(colour.is_none_or(|k| k == c), "{id} {}: decal crosses a colour edge", s.name);
            colour = Some(c);
        }
    }
}

#[test]
fn decal_places_are_flat_single_coloured_and_large_enough() {
    let k = kit();
    let cases: [(&str, &str, f32, f32); 6] = [
        ("pg_firm_flag", "socket_logo_front", 0.8, 0.8),
        ("pg_firm_flag", "socket_logo_back", 0.8, 0.8),
        ("pg_firm_partner_sign", "socket_logo_left", 0.45, 0.45),
        ("pg_firm_partner_sign", "socket_logo_right", 0.45, 0.45),
        ("pg_shell_shopfront", "socket_sign", 2.0, 0.5),
        ("pg_firm_awning", "socket_logo_front", 1.0, 0.6),
    ];
    for (id, socket, w, h) in cases {
        let m = if id == "pg_firm_flag" { firm_flag(k, 0.0, 0.0) } else { piece(id).clone() };
        let s = m.socket_named(socket).unwrap_or_else(|| panic!("{id} has no {socket}"));
        decal_fits(&m, s, w, h, id);
    }
    let _ = awning(k, 3.0);
}

#[test]
fn openings_have_their_data_sizes_and_places_for_people_and_trucks() {
    let k = kit();
    let b = |m: &Mesh| m.bounds().unwrap();
    // door: stands on the floor, the leaf swings into the room and leaves the hole free
    let d = door(k);
    let shut = b(&d.merged(0.0));
    assert!(shut.min[1].abs() < 1e-3 && (shut.size()[1] - k.num("chain.door_h") - k.num("chain.frame")).abs() < 1e-3);
    assert!(shut.size()[0] >= k.num("chain.door_w") && (shut.min[0] + shut.max[0]).abs() < 0.02);
    let open = d.merged(1.0);
    assert!(b(&open).min[2] < -k.num("chain.door_w") * 0.8, "the open leaf lies in the room");
    assert!(ray(&open, [0.0, 1.0, 1.0], [0.0, 0.0, -1.0]).is_none_or(|(t, _)| t > 1.0 + k.num("chain.reveal")), "open door hole is free");
    assert!(ray(&d.merged(0.0), [0.0, 1.0, 1.0], [0.0, 0.0, -1.0]).is_some(), "shut door closes the hole");
    assert!(d.body.socket_named("socket_door").unwrap().pos[2] > 0.0);
    // window: glass from the sill, nothing below
    let w = window(k).merged(0.0);
    assert!((b(&w).min[1] - (k.num("chain.window_sill") - 0.06)).abs() < 1e-3);
    // roll gate: open leaves the whole width and at least 90 % of the height free
    let g = roll_gate(k);
    let (gw, gh) = (k.num("chain.roll_gate_w"), k.num("chain.roll_gate_h"));
    for x in [-gw / 2.0 + 0.05, 0.0, gw / 2.0 - 0.05] {
        assert!(ray(&g.merged(1.0), [x, gh * 0.9, 1.0], [0.0, 0.0, -1.0]).is_none_or(|(t, _)| t > 1.0 + k.num("chain.reveal")), "x {x}");
        assert!(ray(&g.merged(0.0), [x, gh * 0.5, 1.0], [0.0, 0.0, -1.0]).is_some());
    }
    // the curtain moves through every position without growing triangles out of nothing
    for i in 0..=10 {
        let m = g.merged(i as f32 / 10.0);
        assert!(b(&m).max[1] <= b(&g.merged(0.0)).max[1] + 1e-3);
    }
    // dock gate: the gate sill at truck height, the ramp reaches out, sockets in front
    let dg = dock_gate(k);
    let dm = dg.merged(0.0);
    assert!(b(&dm).min[1].abs() < 1e-3 && (b(&dm).max[2] - k.num("hall.ramp_reach") - 0.1).abs() < 0.02, "{:?}", b(&dm));
    let gate = dg.body.socket_named("socket_gate").unwrap().pos;
    assert!((gate[1] - k.num("hall.dock_h") - k.num("chain.dock_gate_h") / 2.0).abs() < 1e-3);
    let dock = dg.body.socket_named("socket_dock").unwrap().pos;
    assert!(dock[1].abs() < 1e-3 && dock[2] > k.num("hall.ramp_reach"));
    let seal = k.color("chain.seal");
    assert!(ray(&dm, [-k.num("chain.dock_gate_w") / 2.0 - 0.2, gate[1], 2.0], [0.0, 0.0, -1.0]).is_some_and(|(_, c)| c == seal), "dark seal beside the gate");
    // shopfront: low bulkhead, sign band in the firm colour, awning within 1.8 m, partner places
    let sf = shopfront(k);
    let sm = sf.merged(0.0);
    assert!(k.num("chain.shop_sill") <= 0.5);
    for s in ["socket_sign", "socket_partner_1", "socket_partner_2", "socket_door", "socket_awning"] {
        assert!(sm.socket_named(s).is_some(), "shopfront lacks {s}");
    }
    assert!(b(&sm).max[2] <= 1.8 + k.num("chain.sign_band_depth"), "awning reaches {:.2} m", b(&sm).max[2]);
    let sign = sm.socket_named("socket_sign").unwrap().pos;
    assert!(ray(&sm, [sign[0], sign[1], sign[2] + 0.1], [0.0, 0.0, -1.0]).is_some_and(|(_, c)| c == firm()));
    let low = b(&awning(k, 3.0)).min[1] + sm.socket_named("socket_awning").unwrap().pos[1];
    assert!(low > 2.0, "people walk under the awning: {low:.2} m");
}

#[test]
fn firm_flag_waves_with_time_but_keeps_its_hoist_on_the_mast() {
    let k = kit();
    let still = firm_flag(k, 0.0, 0.0);
    let (a, b) = (firm_flag(k, 1.0, 0.3), firm_flag(k, 1.0, 1.1));
    assert_eq!(a.positions, firm_flag(k, 1.0, 0.3).positions);
    assert_ne!(a.positions, b.positions);
    assert_eq!(a.triangle_count(), still.triangle_count());
    let r = k.num("firmflag.pole_r");
    for m in [&a, &b] {
        for p in m.positions.iter().zip(&m.colors).filter(|(_, c)| **c == firm()).map(|(p, _)| p) {
            if (p[0] - r).abs() < 1e-4 {
                assert!(p[2].abs() < 0.01, "hoist leaves the mast: {p:?}");
            }
        }
    }
    let bb = still.bounds().unwrap();
    assert!((bb.max[1] - k.num("firmflag.pole_h")).abs() < 0.3 && bb.min[1].abs() < 1e-3);
    assert!(k.num("firmflag.base") <= 1.0 && still.triangle_count() <= 400);
    // a plain cloth: the firm colour and nothing else on it
    let cloth: BTreeSet<u8> = still.colors.iter().copied().filter(|c| Palette::is_slot(*c)).collect();
    assert_eq!(cloth, BTreeSet::from([firm()]));
}

#[test]
fn bays_lie_flat_face_up_and_stay_inside_their_rectangle() {
    let k = kit();
    for kind in Bay::ALL {
        let y = 0.3;
        let m = bay(k, kind, y);
        let [w, l] = kind.size(k);
        let bb = m.bounds().unwrap();
        assert!((bb.size()[0] - w).abs() < 0.01 && (bb.size()[2] - l).abs() < 0.01, "{kind:?}: {:?}", bb.size());
        assert!(m.positions.iter().all(|p| (p[1] - y - k.num("road.paint_lift")).abs() < 1e-5));
        assert!(m.normals.iter().all(|n| n[1] > 0.999), "{kind:?} faces up");
        assert!(m.triangle_count() <= 40);
        assert!(!m.colors.contains(&firm()));
    }
    // a 20 ft container fits on its bay with room on every side
    let [w, l] = Bay::Container.size(k);
    assert!(w >= k.num("container.width") + 0.4 && l >= k.num("container.ft20.length") + 0.4);
    // neighbours share their dividing line
    let row = procgen::chainkit::bay_row(k, Bay::Van, 3, 0.0);
    assert_eq!(row.triangle_count(), 2 * (2 + 4));
}

#[test]
fn letter_box_shows_the_firm_and_signs_stay_small() {
    let k = kit();
    let m = post::postbox(k);
    // the firm colour covers most of what one sees
    let (mut all, mut f) = (0.0, 0.0);
    for t in 0..m.triangle_count() {
        let a = tri_area(&m, t * 3);
        all += a;
        if m.colors[t * 3] == firm() {
            f += a;
        }
    }
    assert!(f / all >= 0.6, "{:.2}", f / all);
    assert!(partner_sign(k).triangle_count() <= 120 && awning(k, 3.0).triangle_count() <= 120);
}

#[test]
fn chain_pieces_are_deterministic_and_small() {
    let a = pieces(kit(), 1, "pg_shell_");
    let b = pieces(kit(), 2, "pg_shell_");
    assert!(!a.is_empty());
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(procgen::glb::to_glb(&x.mesh, &kit().palette, &x.id), procgen::glb::to_glb(&y.mesh, &kit().palette, &y.id), "{}", x.id);
        assert!(procgen::glb::to_glb(&x.mesh, &kit().palette, &x.id).len() < 100_000, "{}", x.id);
    }
    for p in gallery().iter().filter(|p| p.id.starts_with("pg_shell_") || p.id.starts_with("pg_firm_") || p.id.starts_with("pg_slot_")) {
        let cap = if p.id.contains("gate") || p.id.contains("shopfront") { 600 } else { 400 };
        assert!(p.mesh.triangle_count() <= cap, "{}: {}", p.id, p.mesh.triangle_count());
    }
}

#[test]
fn every_state_post_gets_its_own_yellow() {
    let k = kit();
    let tones: Vec<[u8; 3]> = (0..k.num("chain.state_tones") as u64).map(|s| state_post_tone(k, 9, s)).collect();
    let distinct: BTreeSet<[u8; 3]> = tones.iter().copied().collect();
    assert_eq!(distinct.len(), tones.len(), "{tones:?}");
    for t in &tones {
        // still a yellow: red and green high, blue low
        assert!(t[0] > 180 && t[1] > 120 && t[2] < 120, "{t:?} is no yellow");
    }
    assert_eq!(state_post_tone(k, 9, 3), state_post_tone(k, 9, 3));
}

#[test]
fn every_parcel_size_fits_on_a_shelf_level() {
    // Keith 10.12.2026 (question 23): one rule for all sizes, XL included
    let k = kit();
    let clear = k.num("postkit.shelf_level") - 0.04;
    let xl = procgen::cargo::ParcelTier::XL.size(k);
    assert!(clear >= xl[1], "clear height {clear:.2} m, XL is {:.2} m", xl[1]);
}
