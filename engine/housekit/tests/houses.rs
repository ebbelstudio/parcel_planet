//! Tests of the house library on the real data of Parcel Planet
//! (`assets/pipeline/procgen.ron`, `assets/pipeline/palette.json`, the
//! house descriptions in `assets/pipeline/houses/`): budgets, shapes,
//! party walls, doors, determinism.

use housekit::{self as building, Design, Feature, Gable, Lot, Ridge, Use};
use meshkit::Kit;
use std::path::PathBuf;
use std::sync::OnceLock;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn kit() -> &'static Kit {
    static KIT: OnceLock<Kit> = OnceLock::new();
    KIT.get_or_init(|| Kit::load(&root()).expect("kit loads"))
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3)
}

/// A spread of lots: every use and wealth, widths 5 to 14 m, depths 8 to 14 m.
fn lots() -> Vec<Lot> {
    (0..240u64)
        .map(|k| {
            let usage = [Use::Home, Use::HomeShop, Use::Shop][(k % 3) as usize];
            let lot = Lot::new(5.0 + (k % 10) as f32, 8.0 + (k % 4) as f32 * 2.0, usage, (k / 3 % 3) as u8, k);
            Lot { open_left: k % 4 == 0, open_right: k % 8 < 2, passage: k % 11 == 0, ..lot }
        })
        .collect()
}

/// Bauraster: the footprint of a code house snaps to whole grid cells.
#[test]
fn code_house_lots_snap_to_whole_grid_cells() {
    let g = kit().num("kit.grid");
    for lot in lots() {
        let on = lot.on_grid(kit());
        assert!(on.w % g == 0.0 && on.d % g == 0.0 && on.w >= 2.0 * g && on.d >= 2.0 * g, "key {}: {} by {}", lot.key, on.w, on.d);
        assert!((on.w - lot.w).abs() <= g / 2.0 && (on.d - lot.d).abs() <= g / 2.0, "key {}: moved more than half a cell", lot.key);
        assert_eq!(on.on_grid(kit()), on);
        let b = building::house(kit(), 7, &Lot { open_left: false, open_right: false, ..on }).bounds().expect("not empty");
        assert!((b.size()[0] - on.w).abs() < 1e-3, "key {}: {} wide on {}", lot.key, b.size()[0], on.w);
    }
}

/// The far view's house: same body and roof, a fraction of the triangles.
#[test]
fn a_simplified_house_keeps_its_shape_with_far_fewer_triangles() {
    let (mut full, mut simple) = (0, 0);
    for lot in lots() {
        let d = Design::roll(kit(), 7, &lot);
        let (a, b) = (building::build(kit(), 7, &d), building::build(kit(), 7, &d.simplified()));
        let (ba, bb) = (a.bounds().unwrap(), b.bounds().unwrap());
        // same footprint and height, give or take what sticks out of a wall (awning, balcony, chimney)
        for k in 0..3 {
            assert!((ba.size()[k] - bb.size()[k]).abs() < 2.5, "key {}: axis {k} {} against {}", lot.key, ba.size()[k], bb.size()[k]);
        }
        assert_eq!(d.simplified().wall_height(), d.wall_height());
        full += a.triangle_count();
        simple += b.triangle_count();
    }
    println!("full {full} simple {simple}");
    assert!(simple * 3 < full, "{simple} of {full} triangles");
}

#[test]
fn houses_differ_by_key_and_repeat_by_seed() {
    let designs: Vec<Design> = lots().iter().map(|l| Design::roll(kit(), 7, l)).collect();
    let count = |f: &dyn Fn(&Design) -> String| designs.iter().map(f).collect::<std::collections::BTreeSet<_>>().len();
    assert_eq!(count(&|d| format!("{:?}", d.spec.roof.ridge)), 3, "ridge along, gable to the street and flat roofs turn up");
    assert!(designs.iter().any(|d| matches!(d.spec.roof.gable, Gable::Stepped { .. })), "stepped gables turn up");
    // fronts only in white, cream, brick and dark brick (style guide, Keith 10.12.2026)
    let allowed = ["snow", "light", "plaster_cream", "brick", "brick_dark"];
    assert!(designs.iter().all(|d| allowed.contains(&d.spec.colors.wall.as_str())), "a front in a colour off the style guide");
    assert!(count(&|d| d.spec.colors.wall.clone()) >= 4, "fronts in every allowed colour family");
    assert!(count(&|d| d.spec.storeys.to_string()) >= 3);
    let has = |f: &dyn Fn(&Feature) -> bool| designs.iter().any(|d| d.spec.front.features.iter().any(f));
    assert!(has(&|f| matches!(f, Feature::Oriel { .. })) && has(&|f| matches!(f, Feature::Balcony { .. })) && has(&|f| matches!(f, Feature::Awning { .. })));
    assert!(designs.iter().any(|d| !d.spec.roof.dormers.is_empty()) && designs.iter().any(|d| !d.spec.roof.wall_dormers.is_empty()));
    let lot = lots()[5];
    let (a, b) = (building::house(kit(), 7, &lot), building::house(kit(), 7, &lot));
    assert_eq!(a.positions, b.positions);
    assert_ne!(a.positions, building::house(kit(), 8, &lot).positions);
}

/// The reference houses (referenzen/haeuser, the street picture
/// referenzen/stadtbild/05-strasse-nah) are written as data and
/// build into whole houses inside the budget, with door, mailbox and a shop.
#[test]
fn the_reference_houses_build_from_their_descriptions() {
    let templates = building::templates(&root().join("assets/pipeline/houses"));
    let ids: Vec<&str> = templates.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["haus_01", "haus_02", "haus_03", "haus_04", "haus_05"]);
    for (id, spec) in templates {
        let (w, d) = (spec.w, spec.d);
        let design = Design::of_spec(spec, Use::HomeShop, 1);
        let parts = building::build_parts(kit(), 7, &design);
        let m = parts.merged();
        let b = m.bounds().expect("not empty");
        assert!((b.size()[0] - w).abs() < 1e-3, "{id}: {} wide, party walls flush", b.size()[0]);
        // in front: up to an awning of 3 m (referenzen/stadtbild/05, cafe)
        assert!(b.min[2] >= -d / 2.0 - 1.5 && b.max[2] <= d / 2.0 + 3.2, "{id}: depth {:?}", b.size());
        assert!(m.triangle_count() <= 4000, "{id}: {} triangles", m.triangle_count());
        assert_eq!(parts.doors.iter().filter(|l| l.main).count(), 1, "{id}: one main door leaf");
        for socket in ["socket_door", "socket_mailbox", "socket_sign"] {
            assert!(m.socket_named(socket).is_some(), "{id}: no {socket}");
        }
        let far = building::build(kit(), 7, &design.simplified());
        assert!(far.triangle_count() * 5 < m.triangle_count(), "{id}: far {} of {}", far.triangle_count(), m.triangle_count());
        // soft shading in the near version only: reveals and the wall under
        // sills darker, nothing lighter than its colour
        assert!(m.has_shades() && !far.has_shades(), "{id}: near shaded, far not");
        assert!((0..m.positions.len()).all(|i| (0.3..=1.0).contains(&m.shade(i))), "{id}: shade out of range");
    }
}

#[test]
fn party_walls_are_flush_and_rows_stand_wall_to_wall() {
    for lot in lots() {
        let m = building::house(kit(), 7, &lot);
        let b = m.bounds().expect("not empty");
        let hw = lot.w / 2.0;
        if !lot.open_left {
            assert!((b.max[0] - hw).abs() < 1e-4, "key {}: +X side at {}", lot.key, b.max[0]);
        }
        if !lot.open_right {
            assert!((b.min[0] + hw).abs() < 1e-4, "key {}: -X side at {}", lot.key, b.min[0]);
        }
        assert!(b.min[1] >= -1e-4, "key {} reaches below the ground", lot.key);
    }
    let row: Vec<Lot> = lots().into_iter().take(6).collect();
    let total: f32 = row.iter().map(|l| l.w).sum();
    let b = building::row(kit(), 7, &row).bounds().expect("not empty");
    assert!(b.size()[0] >= total - 1e-3 && b.size()[0] <= total + 1.0, "row of {total} m is {} m wide", b.size()[0]);
}

#[test]
fn houses_stay_inside_the_building_budget_and_fronts_have_relief() {
    for lot in lots() {
        let m = building::house(kit(), 7, &lot);
        // homes up to 3000 triangles (both street and yard side are dressed),
        // shops and large houses up to 4400 (windows in deep reveals)
        let limit = if lot.w <= 10.0 && lot.usage == Use::Home { 3000 } else { 4400 };
        assert!(m.triangle_count() <= limit, "key {}: {} triangles", lot.key, m.triangle_count());
        let front = lot.d / 2.0;
        let relief = m.positions.iter().filter(|p| p[2] > front + 0.05).count();
        assert!(relief >= 60, "key {}: the front is flat", lot.key);
    }
}

#[test]
fn detached_homes_have_gabled_roofs_as_a_rule() {
    let ridges: Vec<Ridge> = (0..400u64).map(|k| Design::roll(kit(), 7, &Lot::new(8.0 + (k % 6) as f32, 9.0, Use::Home, (k % 3) as u8, k)).spec.roof.ridge).collect();
    let flat = ridges.iter().filter(|&&r| r == Ridge::Flat).count() as f32 / ridges.len() as f32;
    assert!(flat < 0.05, "flat: {flat}");
}

#[test]
fn door_leaves_are_parts_of_their_own_hinged_at_the_side() {
    for lot in lots() {
        let parts = building::house_parts(kit(), 7, &lot);
        let main: Vec<_> = parts.doors.iter().filter(|l| l.main).collect();
        assert_eq!(main.len(), 1, "key {}: one leaf at socket_door", lot.key);
        let (leaf, socket) = (main[0], parts.body.socket_named("socket_door").expect("door socket"));
        let b = leaf.mesh.bounds().expect("leaf");
        assert!(b.min[0].abs() < 1e-4 && b.min[1].abs() < 1e-4 && b.size()[0] > 0.5 && b.size()[1] > 1.9, "key {}: the hinge is the leaf's own Y axis", lot.key);
        // the leaf stands at the back of its reveal (house.door_reveal) or flush
        let back = lot.d / 2.0 - kit().num("house.door_reveal");
        assert!(leaf.hinge[2] <= lot.d / 2.0 + 1e-4 && leaf.hinge[2] >= back - 1e-3 && (leaf.hinge[0] + b.size()[0] / 2.0 - socket.pos[0]).abs() < 1.0, "key {}: the leaf stands in the door", lot.key);
        // open, the free edge has swung into the house
        let free = leaf.place(1.0).apply([b.max[0], 0.0, 0.0]);
        assert!(free[2] < lot.d / 2.0 - 0.5, "key {}: free edge at z {}", lot.key, free[2]);
        assert_eq!(parts.merged().triangle_count(), building::house(kit(), 7, &lot).triangle_count());
        assert!(parts.body.triangle_count() < parts.merged().triangle_count());
    }
}

#[test]
fn the_side_to_the_yard_is_dressed_too() {
    let mut with_balcony = 0;
    for lot in lots() {
        let m = building::house(kit(), 7, &lot);
        let back = -lot.d / 2.0;
        assert!(m.positions.iter().filter(|p| p[2] < back - 0.05).count() >= 60, "key {}: the back is flat", lot.key);
        with_balcony += usize::from(m.positions.iter().any(|p| p[2] < back - 0.7 && p[1] > 3.0));
    }
    assert!(with_balcony >= 60, "{with_balcony} of 240 houses have a balcony to the yard");
}

#[test]
fn sheds_fill_their_footprint_and_stay_small() {
    for key in 0..40u64 {
        let (w, d) = (2.0 + (key % 5) as f32 * 0.5, 2.0 + (key % 3) as f32 * 0.5);
        let m = building::shed(kit(), 7, w, d, key);
        let b = m.bounds().expect("not empty");
        assert!(b.size()[0] >= w && b.size()[0] <= w + 0.4 && b.size()[2] >= d && b.size()[2] <= d + 0.4, "key {key}: {:?}", b.size());
        assert!(b.min[1].abs() < 1e-4 && b.max[1] < 4.5 && m.triangle_count() <= 120, "key {key}: {} triangles, {} m high", m.triangle_count(), b.max[1]);
    }
}

#[test]
fn corner_houses_dress_the_side_on_the_second_street() {
    for lot in lots().into_iter().take(60) {
        // windows sit in openings, so their reveals reach behind the wall plane
        let relief = |l: &Lot| building::house(kit(), 7, l).positions.iter().filter(|p| p[0] > l.w / 2.0 - 0.3 && p[1] < 8.0).count();
        let (plain, corner) = (Lot { open_left: true, ..lot }, lot.corner(true));
        assert!(relief(&corner) >= 60 && relief(&corner) > relief(&plain), "key {}: {} against {}", lot.key, relief(&corner), relief(&plain));
        let m = building::house(kit(), 7, &corner);
        assert_eq!(m.sockets.iter().filter(|s| s.name == "socket_door").count(), 1, "one door, on the main front");
        assert!(m.triangle_count() <= 5400, "key {}: {} triangles", lot.key, m.triangle_count());
        assert!((m.bounds().expect("not empty").min[0] + lot.w / 2.0).abs() < 1e-4, "the other side stays a party wall");
    }
}

#[test]
fn houses_have_door_and_mailbox_and_shops_a_sign() {
    for lot in lots() {
        let m = building::house(kit(), 7, &lot);
        let door = m.socket_named("socket_door").unwrap_or_else(|| panic!("key {}: no door", lot.key));
        assert!(near(door.normal, [0.0, 0.0, 1.0]) && (door.pos[2] - lot.d / 2.0).abs() < 1e-4 && door.pos[0].abs() < lot.w / 2.0);
        assert!(m.socket_named("socket_mailbox").is_some());
        let shop = lot.usage != Use::Home;
        assert_eq!(m.socket_named("socket_sign").is_some(), shop, "key {}", lot.key);
        assert_eq!(m.socket_named("socket_partner_2").is_some(), shop, "key {}", lot.key);
    }
}

/// Sizes measured in real towns (docs/berichte/stadtmuster-ganze-staedte.md): row houses 11 to 14 m
/// wide and 12 m deep, big-city blocks 20 by 23 m, detached houses 12 by 12 m, semi-detached 9 to 11 m.
#[test]
fn houses_work_at_the_sizes_measured_in_real_towns() {
    let sizes: [(f32, f32, bool, bool); 8] = [
        (11.0, 12.0, false, false),
        (14.0, 12.0, false, false),
        (20.0, 23.0, false, false),
        (12.0, 12.0, true, true),
        (9.0, 12.0, true, false),
        (11.0, 12.0, false, true),
        (14.0, 14.0, true, false),
        (20.0, 23.0, true, false),
    ];
    for (i, (w, d, open_left, open_right)) in sizes.into_iter().enumerate() {
        for k in 0..40u64 {
            let usage = [Use::Home, Use::HomeShop, Use::Shop][(k % 3) as usize];
            let lot = Lot { open_left, open_right, ..Lot::new(w, d, usage, (k / 3 % 3) as u8, 1000 * i as u64 + k) };
            let design = Design::roll(kit(), 7, &lot);
            let m = building::build(kit(), 7, &design);
            let b = m.bounds().expect("not empty");
            assert!(m.triangle_count() <= if w > 14.0 { 7000 } else { 4800 }, "{w} x {d} m, key {}: {} triangles", lot.key, m.triangle_count());
            assert!(b.max[2] <= d / 2.0 + 1.6 && b.min[2] >= -d / 2.0 - 1.6, "{w} x {d} m: depth {} to {}", b.min[2], b.max[2]);
            if !open_left {
                assert!((b.max[0] - w / 2.0).abs() < 1e-4);
            }
            if !open_right {
                assert!((b.min[0] + w / 2.0).abs() < 1e-4);
            }
        }
    }
}

/// The crate documentation lists every `house.*` value the code reads, so
/// another game knows what to provide.
#[test]
fn every_value_the_library_reads_is_listed_in_its_documentation() {
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    let lib = std::fs::read_to_string(src.join("lib.rs")).expect("lib.rs");
    let doc: String = lib.lines().filter(|l| l.starts_with("//!")).collect::<Vec<_>>().join("\n");
    for file in std::fs::read_dir(&src).expect("src") {
        let text = std::fs::read_to_string(file.expect("entry").path()).expect("source");
        for part in text.split("\"house.").skip(1) {
            let name: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
            if part[name.len()..].starts_with('"') {
                assert!(doc.contains(&format!("`house.{name}`")), "house.{name} is read but not listed in the crate documentation");
            }
        }
    }
}
