//! Tests of the procedural kit: every generator runs on the real data,
//! shapes keep their sizes, output is deterministic, sea and ships behave.

use procgen::cargo::{container, parcel, ContainerSize, ParcelTier};
use procgen::conveyor;
use procgen::gallery::pieces;
use procgen::mesh::{dot, sub, Mesh};
use procgen::nature::{scatter_cover, Ground};
use procgen::roads::{straight, RoadClass, RoadState};
use procgen::sea::{wind_vector, Hull, Ocean, ShipBody};
use procgen::site::{construction, Footprint, SiteStage};
use procgen::pattern::Pattern;
use procgen::town::{chimney, gap_filler, parking_bays, parking_lot, paving_joints, stop_line, traffic_light, traffic_light_dark, turn_arrow, Arrow, Bays, Chimney};
use procgen::water::BridgeKind;
use procgen::Kit;
use std::sync::OnceLock;

fn kit() -> &'static Kit {
    static KIT: OnceLock<Kit> = OnceLock::new();
    KIT.get_or_init(|| Kit::load(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").as_path()).expect("kit loads"))
}

fn gallery() -> &'static Vec<procgen::gallery::Piece> {
    static G: OnceLock<Vec<procgen::gallery::Piece>> = OnceLock::new();
    G.get_or_init(|| pieces(kit(), 7, ""))
}

fn size(m: &Mesh) -> [f32; 3] {
    m.bounds().expect("not empty").size()
}

#[test]
fn every_gallery_piece_is_valid_mesh_data() {
    assert!(gallery().len() > 80);
    for p in gallery() {
        let m = &p.mesh;
        assert!(!m.is_empty(), "{} is empty", p.id);
        assert_eq!(m.positions.len() % 3, 0, "{}", p.id);
        assert_eq!(m.positions.len(), m.normals.len(), "{}", p.id);
        assert_eq!(m.positions.len(), m.colors.len(), "{}", p.id);
        assert!(m.colors.iter().all(|&c| kit().palette.knows(c)), "{} uses a colour outside the palette", p.id);
        assert!(m.positions.iter().flatten().all(|v| v.is_finite()), "{} has NaN", p.id);
        for n in &m.normals {
            assert!((dot(*n, *n) - 1.0).abs() < 1e-3, "{} has a non-unit normal", p.id);
        }
        // flat shading: the three corners of a face share one colour
        for f in m.colors.chunks(3) {
            assert!(f[0] == f[1] && f[1] == f[2], "{}", p.id);
        }
    }
}

#[test]
fn small_pieces_stay_inside_the_prop_budget() {
    // art style: props 50 to 400 triangles; containers count as a large prop
    for p in gallery() {
        let small = ["pg_lamp", "pg_smoke_puff", "pg_traffic_light", "pg_ac_unit", "pg_vent_box", "pg_vent_pipe", "pg_border_stone", "pg_border_gate_closed", "pg_border_gate_open", "pg_border_sign"];
        let limit = if p.id.starts_with("pg_parcel") || p.id.starts_with("pg_flag") || p.id.starts_with("pg_cover") || p.id.starts_with("pg_chimney") || small.contains(&p.id.as_str()) {
            400
        } else if p.id.starts_with("pg_container") || p.id.starts_with("pg_cloud") {
            1500
        } else {
            continue;
        };
        assert!(p.mesh.triangle_count() <= limit, "{}: {} triangles", p.id, p.mesh.triangle_count());
    }
}

#[test]
fn output_is_deterministic_per_seed() {
    let a = straight(kit(), 42, RoadClass::Street, RoadState::Worn(2), 24.0, 5);
    let b = straight(kit(), 42, RoadClass::Street, RoadState::Worn(2), 24.0, 5);
    let c = straight(kit(), 43, RoadClass::Street, RoadState::Worn(2), 24.0, 5);
    assert_eq!(a.positions, b.positions);
    assert_eq!(a.colors, b.colors);
    assert_ne!(a.positions, c.positions, "another world seed gives other potholes");
}

#[test]
fn road_widths_fill_whole_grid_modules_and_tops_face_up() {
    for class in RoadClass::ALL {
        let w = class.total_width(kit());
        // the building grid's 2 m module (docs/konzepte/bauraster.md)
        assert!((w / 2.0).fract().abs() < 1e-4, "{class:?} is {w} m wide, not a multiple of the 2 m module");
        let m = straight(kit(), 1, class, RoadState::Finished, 16.0, 0);
        let s = size(&m);
        assert!((s[0] - w).abs() < 1e-3 && (s[2] - 16.0).abs() < 1e-3, "{class:?}: {s:?}");
        // every horizontal face is a top face (winding check)
        for (i, n) in m.normals.iter().enumerate().step_by(3) {
            if n[1].abs() > 0.5 {
                assert!(n[1] > 0.0, "{class:?}: face {} points down", i / 3);
            }
        }
    }
}

#[test]
fn boxes_and_beams_face_outwards() {
    let mut m = Mesh::new();
    m.cuboid([-1.0, 0.0, -2.0], [1.0, 1.0, 2.0], 0, true);
    m.beam([3.0, 0.0, 0.0], [3.0, 2.0, 1.0], 0.2, 0);
    m.cylinder([-4.0, 0.0, 0.0], 1.0, 0.5, 2.0, 6, 0, true);
    let centers = [[0.0, 0.5, 0.0], [3.0, 1.0, 0.5], [-4.0, 1.0, 0.0]];
    for f in (0..m.positions.len()).step_by(3) {
        let c = [0, 1, 2].map(|k| (m.positions[f][k] + m.positions[f + 1][k] + m.positions[f + 2][k]) / 3.0);
        let owner = centers.iter().min_by(|a, b| dot(sub(c, **a), sub(c, **a)).total_cmp(&dot(sub(c, **b), sub(c, **b)))).unwrap();
        assert!(dot(m.normals[f], sub(c, *owner)) > 0.0, "face {} points inwards", f / 3);
    }
}

#[test]
fn parcels_have_exact_din_sizes_and_label_sockets() {
    let tiers = ParcelTier::ALL;
    for t in tiers {
        let m = parcel(kit(), 3, t, 0);
        let s = size(&m);
        let want = t.size(kit());
        for k in 0..3 {
            assert!((s[k] - want[k]).abs() < 1e-4, "{t:?} axis {k}: {} vs {}", s[k], want[k]);
            assert!((want[k] / 0.125).fract().abs() < 1e-4, "{t:?} not on the 0.125 m grid");
        }
        for name in ["socket_label_top", "socket_label_front", "socket_label_right"] {
            assert!(m.socket_named(name).is_some(), "{t:?} lacks {name}");
        }
    }
    // two parcels of one tier make the next
    for w in tiers.windows(2) {
        let (a, b) = (w[0].size(kit()), w[1].size(kit()));
        assert!((2.0 * a[0] * a[1] * a[2] - b[0] * b[1] * b[2]).abs() < 1e-6, "{:?} -> {:?}", w[0], w[1]);
    }
}

#[test]
fn containers_have_iso_sizes() {
    for (s, len) in [(ContainerSize::Ft20, 6.058), (ContainerSize::Ft40, 12.192)] {
        let m = container(kit(), 1, s, None, 0);
        let b = size(&m);
        assert!((b[0] - 2.438).abs() < 0.1 && (b[1] - 2.591).abs() < 0.03 && (b[2] - len).abs() < 0.03, "{s:?}: {b:?}");
        assert!(m.socket_named("socket_logo_left").is_some());
    }
}

#[test]
fn ground_cover_has_no_seams_between_tiles() {
    let k = kit();
    let whole = scatter_cover(k, 9, Ground::Meadow, 0.0, 0.0, 20.0, 20.0);
    let mut parts = scatter_cover(k, 9, Ground::Meadow, 0.0, 0.0, 10.0, 20.0);
    parts.extend(scatter_cover(k, 9, Ground::Meadow, 10.0, 0.0, 20.0, 20.0));
    assert!(!whole.is_empty());
    assert_eq!(whole.len(), parts.len());
    for c in &whole {
        assert!(parts.contains(c), "piece at {:?} missing in the tiled cover", c.pos);
    }
}

#[test]
fn building_site_grows_and_cranes_only_on_tall_buildings() {
    let house = Footprint { w: 10.0, d: 8.0, h: 7.0 };
    let low = size(&construction(kit(), 1, house, SiteStage::Shell, 0.2, 0));
    let high = size(&construction(kit(), 1, house, SiteStage::Shell, 1.0, 0));
    assert!(high[1] > low[1] + 2.0, "shell grows: {} -> {}", low[1], high[1]);
    assert!(high[1] < house.h + 4.0, "no crane over a small house");
    let tower = Footprint { w: 16.0, d: 16.0, h: 24.0 };
    let t = size(&construction(kit(), 1, tower, SiteStage::Shell, 0.3, 0));
    assert!(t[1] > tower.h, "a tall building gets a tower crane");
}

#[test]
fn decay_darkens_and_never_brightens() {
    let k = kit();
    let lum = |c: u8| {
        let l = k.palette.linear(c);
        0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2]
    };
    for c in 0..k.palette.ids.len() as u8 {
        let d = k.darker(c, 1);
        assert!(lum(d) <= lum(c) + 1e-6, "{} -> {} is brighter", k.palette.id(c), k.palette.id(d));
    }
    assert!(!k.darker_table().is_empty());
}

#[test]
fn bridge_type_follows_span() {
    assert_eq!(BridgeKind::for_span(kit(), 12.0), BridgeKind::Beam);
    assert_eq!(BridgeKind::for_span(kit(), 30.0), BridgeKind::Arch);
    assert_eq!(BridgeKind::for_span(kit(), 80.0), BridgeKind::Truss);
}

/// A small ocean (32^2 grid) with the wind already settled.
fn ocean(seed: u64, bft: u8, wind_dir: f32, t: f32) -> Ocean {
    let mut o = Ocean::with_size(kit(), seed, 1, 32);
    o.set_wind(bft, wind_dir, 0.0);
    o.finish_change();
    o.update(t);
    o
}

/// Heights on a line of points across several wave lengths.
fn heights(o: &Ocean) -> Vec<f32> {
    (0..400)
        .map(|i| o.height(i as f32 * 7.3, i as f32 * 3.1))
        .collect()
}

#[test]
fn calm_sea_is_flat_and_storm_waves_match_their_height() {
    let calm = ocean(1, 0, 0.0, 5.0);
    assert!(
        heights(&calm).iter().all(|h| h.abs() < 1e-4),
        "Bft 0 is flat"
    );
    for bft in [4u8, 10] {
        let storm = ocean(1, bft, 0.0, 5.0);
        let h = heights(&storm);
        let mean = h.iter().sum::<f32>() / h.len() as f32;
        let sd = (h.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / h.len() as f32).sqrt();
        // significant wave height = 4 standard deviations (one random sea: within 40 %)
        assert!(
            (4.0 * sd / storm.hs - 1.0).abs() < 0.4,
            "Bft {bft}: Hs {} vs {}",
            4.0 * sd,
            storm.hs
        );
        assert!(
            h.iter().all(|v| v.abs() < storm.hs * 1.5),
            "Bft {bft}: no wave far above the spectrum"
        );
    }
    assert!(
        ocean(1, 10, 0.0, 5.0).hs > 10.0,
        "Bft 10 is a real storm sea"
    );
}

#[test]
fn waves_are_deterministic_and_move_with_time() {
    let a = ocean(7, 6, 0.4, 12.5);
    let b = ocean(7, 6, 0.4, 12.5);
    assert_eq!(heights(&a), heights(&b), "same seed and time, same sea");
    assert_ne!(
        heights(&a),
        heights(&ocean(8, 6, 0.4, 12.5)),
        "another seed, another sea"
    );
    assert_ne!(
        heights(&a),
        heights(&ocean(7, 6, 0.4, 14.0)),
        "the waves move"
    );
}

#[test]
fn wind_from_north_drives_waves_south() {
    // view frame: north is -Z, so wind from north moves towards +Z
    let v = wind_vector(6, 0);
    assert!(v[1] > 5.0 && v[0].abs() < 1e-3, "{v:?}");
    let e = wind_vector(6, 90);
    assert!(e[0] < -5.0, "wind from east blows west: {e:?}");
    // crests lie across the wind: the surface slopes mostly along z
    let mut o = Ocean::with_size(kit(), 3, 1, 32);
    o.set_weather(6, 0, 0.0);
    o.finish_change();
    o.update(3.0);
    let (mut sx, mut sz) = (0.0, 0.0);
    for c in &o.cascades {
        for g in &c.grad {
            sx += g[0] * g[0];
            sz += g[1] * g[1];
        }
    }
    assert!(sz > 1.5 * sx, "slopes x {sx} z {sz}");
}

#[test]
fn a_change_of_wind_builds_up_smoothly() {
    let mut o = Ocean::with_size(kit(), 2, 1, 32);
    o.set_wind(8, 0.0, 10.0);
    let sd = |o: &Ocean| {
        let h = heights(o);
        (h.iter().map(|v| v * v).sum::<f32>() / h.len() as f32).sqrt()
    };
    o.update(10.0);
    let start = sd(&o);
    o.update(10.0 + kit().num("sea.change_s") / 2.0);
    let half = sd(&o);
    o.update(10.0 + kit().num("sea.change_s") * 2.0);
    let full = sd(&o);
    assert!(
        start < 1e-3 && half > 0.1 * full && half < full,
        "{start} {half} {full}"
    );
}

const CONTAINER: Hull = Hull {
    length: 31.3,
    beam: 12.0,
    draft: 1.4,
};
const BOAT: Hull = Hull {
    length: 12.0,
    beam: 4.6,
    draft: 0.7,
};

/// Largest heave (m), pitch and roll (degrees) after the ship settled.
fn ship_ranges(hull: Hull, bft: u8) -> (f32, f32, f32) {
    let mut o = ocean(5, bft, 0.5, 0.0);
    let mut ship = ShipBody::new(kit(), hull);
    let (mut h, mut p, mut r) = (0.0f32, 0.0f32, 0.0f32);
    let dt = 1.0 / 30.0;
    for i in 1..=(70 * 30) {
        let t = i as f32 * dt;
        o.update(t);
        ship.step(&o, [0.0, 0.0], 0.3, 1.0, dt);
        let m = ship.motion;
        assert!(
            m.heave.is_finite() && m.roll.abs() < 1.0 && m.pitch.abs() < 1.0,
            "motion stays bounded: {m:?}"
        );
        if t > 20.0 {
            h = h.max(m.heave.abs());
            p = p.max(m.pitch.abs());
            r = r.max(m.roll.abs());
        }
    }
    (h, p.to_degrees(), r.to_degrees())
}

#[test]
fn ships_float_at_their_draft_in_calm_water() {
    for hull in [CONTAINER, BOAT] {
        let (h, p, r) = ship_ranges(hull, 0);
        assert!(
            h < 0.02 && p < 0.1 && r < 0.1,
            "{hull:?}: heave {h} pitch {p} roll {r}"
        );
    }
}

#[test]
fn small_boats_move_more_than_container_ships() {
    let (_, bp, br) = ship_ranges(BOAT, 5);
    let (_, cp, cr) = ship_ranges(CONTAINER, 5);
    assert!(
        bp > cp && br > cr,
        "boat pitch {bp} roll {br}, container ship pitch {cp} roll {cr}"
    );
}

#[test]
fn container_ships_visibly_rock_in_a_storm() {
    // Keith 07.12.2026: container ships must heave and roll visibly at Bft 10
    let (h, p, r) = ship_ranges(CONTAINER, 10);
    assert!(h > 3.0, "heave {h} m");
    assert!(p > 2.0 && r > 2.0, "pitch {p} deg, roll {r} deg");
    assert!(r < 30.0, "but it never capsizes: roll {r} deg");
}

#[test]
fn smoke_and_rain_are_stateless_and_follow_their_inputs() {
    let k = kit();
    let a = procgen::sky::smoke(k, 1, 3, 1.0, [2.0, 0.0], 30.0);
    assert_eq!(a, procgen::sky::smoke(k, 1, 3, 1.0, [2.0, 0.0], 30.0));
    assert!(procgen::sky::smoke(k, 1, 3, 0.0, [2.0, 0.0], 30.0).is_empty());
    assert!(a.iter().all(|p| p.pos[1] >= 0.0 && p.alpha > 0.0 && p.alpha <= 1.0));
    let (dry, _) = procgen::sky::rain(k, 1, [0.0; 3], 20.0, 0, [0.0; 2], 1.0);
    let (light, _) = procgen::sky::rain(k, 1, [0.0; 3], 20.0, 1, [0.0; 2], 1.0);
    let (heavy, _) = procgen::sky::rain(k, 1, [0.0; 3], 20.0, 3, [0.0; 2], 1.0);
    assert!(dry.is_empty() && heavy.len() > 2 * light.len());
}

#[test]
fn glb_files_are_well_formed() {
    let m = parcel(kit(), 1, ParcelTier::M, 0);
    let bytes = procgen::glb::to_glb(&m, &kit().palette, "pg_parcel_m");
    assert_eq!(&bytes[0..4], b"glTF");
    assert_eq!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize, bytes.len());
    let jlen = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&bytes[20..20 + jlen]).expect("json chunk");
    let names: Vec<&str> = doc["nodes"].as_array().unwrap().iter().filter_map(|n| n["name"].as_str()).collect();
    assert!(names.contains(&"socket_label_top"));
    assert!(doc["materials"].as_array().unwrap().iter().all(|m| kit().palette.index(m["name"].as_str().unwrap()).is_some()));
}

#[test]
fn sea_surface_follows_the_waves_and_shows_foam_in_a_storm() {
    let k = kit();
    let o = ocean(2, 10, 0.3, 4.0);
    let mut s = procgen::sea::SeaSurface::new(k, 140.0, 40);
    s.update(&o, [50.0, -20.0]);
    let top = o.max_height() * 1.5;
    assert!(s.mesh.positions.iter().all(|p| p[1].abs() <= top));
    assert!(
        s.mesh.positions.iter().any(|p| p[1].abs() > o.hs * 0.2),
        "waves are visible"
    );
    assert!(
        s.mesh.normals.iter().filter(|n| n[1] <= 0.0).count() * 100 < s.mesh.normals.len(),
        "hardly any face turned over"
    );
    assert!(
        s.mesh.colors.contains(&k.color("sea.foam")),
        "storm shows foam"
    );
}

#[test]
fn town_markings_lie_flat_and_face_up() {
    let y = 0.036;
    let mut pieces = vec![stop_line(kit(), 3.5, y), parking_bays(kit(), Bays::Parallel, 3, y), parking_bays(kit(), Bays::Perpendicular, 3, y), paving_joints(kit(), 4.0, 6.0, y)];
    pieces.extend(Arrow::ALL.iter().map(|&a| turn_arrow(kit(), a, y)));
    for (i, m) in pieces.iter().enumerate() {
        assert!(!m.is_empty(), "piece {i} is empty");
        assert!(m.normals.iter().all(|n| n[1] > 0.999), "piece {i} has a face not facing up");
        assert!(m.positions.iter().all(|p| (p[1] - y).abs() < 1e-6), "piece {i} leaves its paint height");
    }
    // bays: as many as asked, each bay as long as the data says
    let (_, along) = Bays::Parallel.size(kit());
    let b = parking_bays(kit(), Bays::Parallel, 3, y).bounds().unwrap();
    assert!((b.size()[2] - 3.0 * along).abs() < 0.2, "three parallel bays span {} m", b.size()[2]);
}

#[test]
fn parking_lot_paint_stays_on_its_asphalt() {
    for (w, d) in [(16.0, 16.0), (24.0, 32.0), (9.0, 40.0)] {
        let m = parking_lot(kit(), 5, w, d, 0, 1);
        let b = m.bounds().unwrap();
        assert!((b.size()[0] - w).abs() < 1e-4 && (b.size()[2] - d).abs() < 1e-4, "{w}x{d}: lot is {:?}", b.size());
        let lines = m.triangle_count() - 10;
        assert!(lines > 0, "{w}x{d}: no bays");
    }
}

#[test]
fn traffic_light_has_three_lamp_sockets_facing_traffic() {
    let m = traffic_light(kit());
    for name in ["socket_light_red", "socket_light_amber", "socket_light_green"] {
        let s = m.socket_named(name).unwrap_or_else(|| panic!("{name} missing"));
        assert!(s.normal[2] > 0.99, "{name} must face +Z");
    }
    let y = |n: &str| m.socket_named(n).unwrap().pos[1];
    assert!(y("socket_light_red") > y("socket_light_amber") && y("socket_light_amber") > y("socket_light_green"));
}

#[test]
fn dark_traffic_light_has_the_same_sockets_and_no_lit_lens() {
    let (lit, dark) = (traffic_light(kit()), traffic_light_dark(kit()));
    assert_eq!(lit.sockets, dark.sockets);
    assert_eq!(lit.positions.len(), dark.positions.len());
    for role in ["signal.red", "signal.amber", "signal.green"] {
        let c = kit().color(role);
        assert!(lit.colors.contains(&c) && !dark.colors.contains(&c), "{role}");
    }
}

#[test]
fn gap_filler_fills_exactly_its_outline_in_the_facade_colour() {
    let outline = [[0.0, -5.0], [1.6, 5.0], [-0.4, 5.0]];
    let facade = kit().color("road.sidewalk");
    let m = gap_filler(kit(), &outline, 9.0, facade);
    let b = m.bounds().unwrap();
    assert!((b.min[0] + 0.4).abs() < 1e-5 && (b.max[0] - 1.6).abs() < 1e-5 && (b.max[1] - 9.0).abs() < 1e-5);
    assert!(m.colors.contains(&facade));
    // every face points away from the inside
    let c = [0.4, 4.5, 1.7];
    for (i, n) in m.normals.iter().enumerate().step_by(3) {
        let p = m.positions[i];
        assert!(dot(*n, sub(p, c)) > -1e-4, "face {i} points inwards");
    }
}

#[test]
fn chimney_cap_overhangs_the_stack() {
    for kind in [Chimney::Brick, Chimney::Plaster] {
        let m = chimney(kit(), 3, kind, 1.4, 1);
        let top = m.socket_named("socket_smoke").expect("smoke socket");
        assert!(top.pos[1] > 1.4);
        let b = m.bounds().unwrap();
        assert!(b.size()[0] > kit().num("roof.chimney_w") * 0.9 + 2.0 * kit().num("roof.chimney_overhang") - 1e-4);
    }
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3)
}

fn conveyor_parts() -> Vec<(&'static str, conveyor::Part)> {
    let k = kit();
    vec![
        ("straight", conveyor::straight(k, 3, 0)),
        ("slope", conveyor::slope(k, conveyor::slope_min_cells(k, 1), 0, 1)),
        ("curve_left", conveyor::curve(k, 0, true)),
        ("curve_right", conveyor::curve(k, 1, false)),
        ("diverter", conveyor::diverter(k, 0, true)),
        ("sorter", conveyor::sorter(k, 6, 1, false)),
        ("spiral", conveyor::spiral(k, 2, 0)),
        ("telescope", conveyor::telescope(k)),
        ("walkway", conveyor::walkway(k, 4, 1)),
        ("stairs", conveyor::stairs(k, 1)),
        ("cabinet", conveyor::cabinet(k)),
        ("roll_cage", conveyor::roll_cage(k)),
    ]
}

#[test]
fn conveyor_belts_meet_at_cell_edges_on_the_level_height() {
    let k = kit();
    let (y0, y1) = (conveyor::belt_height(k, 0), conveyor::belt_height(k, 1));
    let ends = |p: &conveyor::Part, i: usize| {
        let r = &p.runs[i];
        (r.point_at(0.0), r.point_at(r.length()))
    };
    let ((a, _), (b, db)) = ends(&conveyor::straight(k, 3, 0), 0);
    assert!(near(a, [0.0, y0, -1.5]) && near(b, [0.0, y0, 1.5]) && near(db, [0.0, 0.0, 1.0]));
    for (left, sx) in [(true, 1.0), (false, -1.0)] {
        let ((a, da), (b, db)) = ends(&conveyor::curve(k, 0, left), 0);
        assert!(near(a, [0.0, y0, -0.5]) && near(b, [sx * 0.5, y0, 0.0]), "curve left={left}: {a:?} {b:?}");
        assert!(da[2] > 0.95 && (db[0] - sx).abs() < 0.15, "curve left={left} leaves sideways: {db:?}");
        let (_, (b, _)) = ends(&conveyor::diverter(k, 0, left), 1);
        assert!(near(b, [sx * 0.5, y0, 0.0]), "diverter branch ends on the side edge: {b:?}");
    }
    let ((a, _), (b, _)) = ends(&conveyor::slope(k, 7, 0, 1), 0);
    assert!((a[1] - y0).abs() < 1e-3 && (b[1] - y1).abs() < 1e-3);
    let ((a, da), (b, db)) = ends(&conveyor::spiral(k, 2, 0), 0);
    assert!((a[1] - conveyor::belt_height(k, 2)).abs() < 1e-3 && (b[1] - y0).abs() < 1e-3);
    assert!(near([a[0], 0.0, a[2]], [b[0], 0.0, b[2]]) && da[2] < -0.9 && db[2] < -0.9, "spiral in and out line up, both heading -Z");
}

#[test]
fn conveyor_slopes_never_get_steeper_than_allowed() {
    let k = kit();
    for levels in 1..=3 {
        let cells = conveyor::slope_min_cells(k, levels);
        let r = &conveyor::slope(k, cells, 0, levels).runs[0];
        let (a, b) = (r.points[0], r.points[1]);
        assert!((b[1] - a[1]) / (b[2] - a[2]) <= k.num("conv.max_slope") + 1e-4, "{levels} levels over {cells} cells");
    }
}

#[test]
fn conveyor_parts_stay_inside_their_cells_and_budget() {
    for (name, p) in conveyor_parts() {
        let m = p.assembled();
        let b = m.bounds().expect("not empty");
        for (axis, cells) in [(0, p.cells[0]), (2, p.cells[1])] {
            let half = cells as f32 / 2.0 + 0.1;
            assert!(b.min[axis] >= -half && b.max[axis] <= half, "{name}: axis {axis} {:?}..{:?} outside {cells} cells", b.min, b.max);
        }
        assert!(b.min[1] >= -1e-4, "{name} reaches below the floor");
        let cells = (p.cells[0] * p.cells[1]) as usize;
        assert!(m.triangle_count() <= 800.max(250 * cells), "{name}: {} triangles on {cells} cells", m.triangle_count());
    }
}

#[test]
fn belt_cleats_move_with_time_and_repeat_after_one_pitch() {
    let k = kit();
    let run = &conveyor::straight(k, 4, 0).runs[0];
    let (pitch, speed) = (k.num("conv.cleat_pitch"), 0.5);
    let a = run.cleats(k, 0.0, speed);
    let b = run.cleats(k, pitch / speed, speed);
    let c = run.cleats(k, 0.1, speed);
    assert_eq!(a.len(), (4.0 / pitch) as usize);
    assert!(a.iter().zip(&b).all(|(p, q)| near(p.0, q.0)), "cleats are periodic in pitch / speed");
    assert!(!near(a[0].0, c[0].0), "cleats move");
    assert!(c.iter().all(|(p, _)| p[2] >= -2.0 && p[2] <= 2.0 && (p[1] - conveyor::belt_height(k, 0)).abs() < 1e-4));
}

#[test]
fn telescope_slides_out_to_its_reach_and_back_inside() {
    let k = kit();
    let p = conveyor::telescope(k);
    let n = k.num("conv.telescope_sections") as usize;
    assert_eq!(p.moving.len(), n);
    assert!(conveyor::telescope_offsets(k, 0.0).iter().all(|&o| o == 0.0));
    let full = conveyor::telescope_offsets(k, 1.0);
    assert!(full.windows(2).all(|w| w[1] > w[0]));
    let reach = n as f32 * (k.num("conv.telescope_section_length") - k.num("conv.telescope_overlap"));
    assert!((full[n - 1] - reach).abs() < 1e-4);
    let grow = conveyor::telescope_run(k, 1.0).length() - conveyor::telescope_run(k, 0.0).length();
    assert!((grow - reach).abs() < 0.05, "run grows with the reach: {grow}");
    let base = k.num("conv.telescope_base_cells") / 2.0;
    for s in &p.moving {
        let b = s.mesh.bounds().expect("section");
        assert!(b.max[2] <= base + 1e-4 && b.min[2] >= -base, "{} sticks out of the base at rest", s.name);
    }
    assert!(p.moving[n - 1].mesh.sockets.iter().any(|s| s.name == "socket_tip"));
}

#[test]
fn sorter_chutes_drop_to_the_floor_beside_the_belt() {
    let k = kit();
    let p = conveyor::sorter(k, 6, 1, true);
    assert_eq!(p.runs.len(), 7, "belt plus one run per chute");
    assert_eq!(p.mesh.sockets.iter().filter(|s| s.name.starts_with("socket_chute_")).count(), 6);
    let (_, end) = conveyor::chute_reach(k, 1);
    for r in &p.runs[1..] {
        let e = *r.points.last().unwrap();
        assert!(e[0] > 0.5 && e[1] < end + 0.1, "chute ends low on the +X side: {e:?}");
    }
    let d = conveyor::diverter(k, 0, false);
    assert!(d.moving.iter().any(|m| m.name == "pusher") && d.mesh.sockets.iter().any(|s| s.name == "socket_out_right"));
}

#[test]
fn every_country_gets_its_own_colour_and_a_flag_that_shows_it() {
    use procgen::border::{country_color, flag_cloth, flag_design};
    for seed in [1u64, 7, 99] {
        let mut seen = Vec::new();
        for c in 0..6u8 {
            // the simulation deals every country its own colour index
            let colour = (c + seed as u8) % 6;
            let main = country_color(kit(), colour);
            assert!(!seen.contains(&main), "two colour indices share a colour");
            seen.push(main);
            let d = flag_design(kit(), seed, c, colour, usize::from(c) % 5);
            assert_eq!(d, flag_design(kit(), seed, c, colour, usize::from(c) % 5), "same seed, same flag");
            assert_eq!(d.main, main);
            assert_ne!(d.main, d.second, "fields must differ");
            let cloth = flag_cloth(kit(), &d, 2.4, 1.5, 0.0, 0.0);
            assert!(cloth.colors.contains(&d.main) && cloth.colors.contains(&d.second), "both fields show");
            assert!(cloth.colors.contains(&d.emblem_color));
        }
    }
}

#[test]
fn flags_wave_with_time_but_stay_on_the_pole() {
    use procgen::border::{flag_cloth, flag_design};
    let d = flag_design(kit(), 7, 0, 0, 0);
    let calm = flag_cloth(kit(), &d, 2.4, 1.5, 0.0, 3.0);
    let lift = kit().num("flag.thickness") / 2.0 + kit().num("flag.emblem_lift") * 2.0;
    assert!(calm.positions.iter().all(|p| p[2].abs() <= lift + 1e-5), "no wind, flat cloth");
    let (a, b) = (flag_cloth(kit(), &d, 2.4, 1.5, 1.0, 0.0), flag_cloth(kit(), &d, 2.4, 1.5, 1.0, 0.4));
    assert_ne!(a.positions, b.positions, "the cloth moves");
    assert_eq!(a.positions, flag_cloth(kit(), &d, 2.4, 1.5, 1.0, 0.0).positions, "stateless in t");
    for m in [&a, &b] {
        assert!(m.positions.iter().filter(|p| p[0] == 0.0).all(|p| p[2].abs() <= lift + 1e-5), "hoist edge stays on the pole");
        let s = size(m);
        assert!((s[0] - 2.4).abs() < 1e-4 && (s[1] - 1.5).abs() < 1e-4, "waving keeps width and height");
    }
}

#[test]
fn boom_gate_closes_the_lane_and_stands_upright_when_open() {
    use procgen::border::{boom_gate, border_stone, crossing_sign};
    let tip = |open: f32| boom_gate(kit(), 4.0, open).socket_named("socket_tip").expect("tip").pos;
    let (down, up) = (tip(0.0), tip(1.0));
    assert!((down[0] - 4.0).abs() < 1e-4, "closed boom spans the lane");
    assert!(up[0].abs() < 1e-3 && (up[1] - down[1] - 4.0).abs() < 1e-3, "open boom points up");
    assert_eq!(tip(2.0), up, "open is clamped");
    // the stone shows each country's colour on its own side
    let stone = border_stone(kit(), 3, 5);
    let side = |color: u8| stone.positions.iter().zip(&stone.colors).filter(|(_, c)| **c == color).map(|(p, _)| p[2]).fold(0.0f32, |a, z| a + z);
    assert!(side(3) < 0.0 && side(5) > 0.0);
    assert!(crossing_sign(kit(), 3).socket_named("socket_text").is_some());
}

// ---------------------------------------------------------------- houses

use procgen::building::{self, Design, Lot, Roof, Use};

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
    let count = |f: &dyn Fn(&Design) -> u64| designs.iter().map(f).collect::<std::collections::BTreeSet<_>>().len();
    assert_eq!(count(&|d| d.roof as u64), 6, "every roof form turns up");
    // fronts only in white, cream, brick and dark brick (style guide, Keith 10.12.2026)
    let allowed: Vec<u8> = ["snow", "light", "plaster_cream", "brick", "brick_dark"].iter().map(|c| kit().palette.index(c).unwrap()).collect();
    assert!(designs.iter().all(|d| allowed.contains(&d.facade)), "a front in a colour off the style guide");
    assert!(count(&|d| u64::from(d.facade)) >= 4, "fronts in every allowed colour family");
    assert!(count(&|d| u64::from(d.storeys)) >= 3);
    assert!(designs.iter().any(|d| d.oriel.is_some()) && designs.iter().any(|d| d.dormers > 0));
    assert!(designs.iter().all(|d| d.roof != Roof::Hip || (d.lot.open_left && d.lot.open_right)), "hipped roofs only on detached houses");
    let lot = lots()[5];
    let (a, b) = (building::house(kit(), 7, &lot), building::house(kit(), 7, &lot));
    assert_eq!(a.positions, b.positions);
    assert_ne!(a.positions, building::house(kit(), 8, &lot).positions);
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
        // homes up to 2600 triangles (both street and yard side are dressed),
        // shops and large houses up to 4000
        let limit = if lot.w <= 10.0 && lot.usage == Use::Home { 2600 } else { 4000 };
        assert!(m.triangle_count() <= limit, "key {}: {} triangles", lot.key, m.triangle_count());
        let front = lot.d / 2.0;
        let relief = m.positions.iter().filter(|p| p[2] > front + 0.05).count();
        assert!(relief >= 60, "key {}: the front is flat", lot.key);
    }
}

#[test]
fn detached_homes_have_gabled_roofs_as_a_rule() {
    let roofs: Vec<Roof> = (0..400u64).map(|k| Design::roll(kit(), 7, &Lot::new(8.0 + (k % 6) as f32, 9.0, Use::Home, (k % 3) as u8, k)).roof).collect();
    let share = |f: &dyn Fn(Roof) -> bool| roofs.iter().filter(|&&r| f(r)).count() as f32 / roofs.len() as f32;
    assert!(share(&|r| matches!(r, Roof::Eaves | Roof::Gable | Roof::Stepped)) > 0.75, "gabled: {}", share(&|r| matches!(r, Roof::Eaves | Roof::Gable | Roof::Stepped)));
    assert!(share(&|r| r == Roof::Flat) < 0.05, "flat: {}", share(&|r| r == Roof::Flat));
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
        assert!((leaf.hinge[2] - lot.d / 2.0).abs() < 1e-4 && (leaf.hinge[0] + b.size()[0] / 2.0 - socket.pos[0]).abs() < 1.0, "key {}: the leaf stands in the door", lot.key);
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
        let relief = |l: &Lot| building::house(kit(), 7, l).positions.iter().filter(|p| p[0] > l.w / 2.0 + 0.05 && p[1] < 8.0).count();
        let (plain, corner) = (Lot { open_left: true, ..lot }, lot.corner(true));
        assert!(relief(&corner) >= 60 && relief(&corner) > relief(&plain), "key {}: {} against {}", lot.key, relief(&corner), relief(&plain));
        let m = building::house(kit(), 7, &corner);
        assert_eq!(m.sockets.iter().filter(|s| s.name == "socket_door").count(), 1, "one door, on the main front");
        assert!(m.triangle_count() <= 4800, "key {}: {} triangles", lot.key, m.triangle_count());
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

#[test]
fn lamps_stand_beside_a_line_with_repeated_points() {
    // a repeated point has no direction; the lamps must still stand at the
    // side of the line, spread along it, not piled up on its first point
    let line = [[0.0, 0.0], [0.0, 0.0], [40.0, 0.0], [40.0, 0.0]];
    let spots = procgen::linear::lamp_spots(kit(), &line, 4.0);
    assert!(spots.len() >= 2);
    for (at, _) in &spots {
        assert!(at[1].abs() < 1e-6, "on the ground: {at:?}");
        assert!((at[2].abs() - 4.0).abs() < 1e-4, "set back from the line: {at:?}");
    }
    assert!(spots.windows(2).all(|w| w[1].0[0] > w[0].0[0]), "spread along the line");
}

#[test]
fn roads_lie_flat_over_repeated_points() {
    // a repeated point once turned the cross-section upright: a wall of
    // asphalt stood up out of the street
    let line = [[0.0, 0.0], [10.0, 0.0], [10.0, 0.0], [20.0, 5.0]];
    let m = procgen::roads::along(kit(), 1, RoadClass::Street, RoadState::Finished, &line, 1.0, 7);
    assert!(!m.positions.is_empty());
    let top = m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!(top < 0.5, "highest point {top} m");
}

#[test]
fn narrow_streets_keep_room_for_a_car_each_way_and_narrow_their_sidewalks() {
    use procgen::roads::Section;
    let k = kit();
    let min_cw = k.num("road.min_carriageway");
    let min_sw = k.num("road.min_sidewalk");
    assert!(min_cw >= 2.0 * 3.0, "two lanes of the narrowest fixed width (3 m)");
    for class in RoadClass::ALL {
        for tenth in 30..=300 {
            let width = tenth as f32 / 10.0;
            let sec = Section::fit(k, class, width);
            assert!(sec.carriageway >= min_cw, "{class:?} {width} m: carriageway {}", sec.carriageway);
            assert!(sec.sidewalk >= min_sw, "{class:?} {width} m: sidewalk {}", sec.sidewalk);
            if width >= min_cw + 2.0 * min_sw {
                assert!((sec.total() - width).abs() < 1e-3, "{class:?} {width} m: drawn {} m", sec.total());
            }
        }
        // lanes keep their fixed width wherever a narrow walk still fits
        let fixed = Section::of(k, class).carriageway;
        assert_eq!(Section::fit(k, class, fixed + 2.0 * min_sw).carriageway, fixed, "{class:?}");
        // a street as wide as its class keeps the kit's section
        assert_eq!(Section::fit(k, class, class.total_width(k)), Section::of(k, class));
        // a street much narrower than its class has no parking strips
        assert_eq!(Section::fit(k, class, class.total_width(k) * 0.6).parking, 0.0);
    }
    // the drawn road is as wide as its section
    let line = [[0.0, 0.0], [0.0, 20.0]];
    let sec = Section::fit(k, RoadClass::Lane, 7.5);
    let m = procgen::roads::along_section(k, 1, RoadClass::Lane, sec, RoadState::Finished, &line, 7);
    let (lo, hi) = m.positions.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
    assert!((hi - lo - 7.5).abs() < 0.05, "drawn {} m", hi - lo);
}

#[test]
fn streets_have_gully_grates_in_both_gutters_and_manholes_in_the_lane() {
    // the gutter is at the curb, behind the parking strip
    use procgen::roads::Section;
    let k = kit();
    let line = [[0.0, 0.0], [0.0, 100.0]];
    let sec = Section::of(k, RoadClass::Street);
    let m = procgen::roads::along_section(k, 1, RoadClass::Street, sec, RoadState::Finished, &line, 7);
    let cw = sec.carriageway / 2.0;
    let grate = k.color("road.grate");
    let manhole = k.color("road.manhole");
    let near = |c: u8, x: f32, tol: f32| m.positions.iter().zip(&m.colors).filter(|(p, col)| **col == c && (p[0] - x).abs() < tol).count();
    let gw = k.num("road.grate_width");
    let edge = sec.curb() - gw / 2.0 - 0.05;
    assert!(near(grate, edge, gw) > 0 && near(grate, -edge, gw) > 0, "grates on both sides");
    assert!(near(manhole, cw / 2.0, 0.5) + near(manhole, -cw / 2.0, 0.5) > 0, "manhole in a lane");
    assert_eq!(near(manhole, 0.0, 0.5), 0, "not on the centre line");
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
            assert!(m.triangle_count() <= if w > 14.0 { 5200 } else { 4000 }, "{w} x {d} m, key {}: {} triangles", lot.key, m.triangle_count());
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

// ---------------------------------------------------------------- halls

use procgen::industry::{self, Hall, HallDesign, HallRoof, Side, Trade};

/// Halls of every trade, 8 by 13 m to 110 by 200 m, with the yard on every side.
fn halls() -> Vec<Hall> {
    // measured in real towns (docs/berichte/stadtmuster-gewerbe.md): shed, small, medium, large and very
    // large hall, supermarket, DIY store; and a wide shallow one
    let sizes = [(8.0, 13.0), (16.0, 30.0), (32.0, 60.0), (60.0, 108.0), (110.0, 200.0), (31.0, 56.0), (75.0, 150.0), (30.0, 14.0)];
    (0..192u64)
        .map(|k| {
            let trade = [Trade::Workshop, Trade::Warehouse, Trade::Factory, Trade::Market][(k % 4) as usize];
            let (w, d) = sizes[(k / 4 % 8) as usize];
            Hall::new(w, d, trade, k).yard(Side::ALL[(k / 32 % 4) as usize])
        })
        .collect()
}

#[test]
fn halls_differ_by_key_and_repeat_by_seed() {
    let designs: Vec<HallDesign> = halls().iter().map(|h| HallDesign::roll(kit(), 7, h)).collect();
    for roof in [HallRoof::Flat, HallRoof::Sawtooth, HallRoof::Gable, HallRoof::Barrel] {
        assert!(designs.iter().any(|d| d.roof == roof), "{roof:?} turns up");
    }
    assert!(designs.iter().map(|d| d.wall).collect::<std::collections::BTreeSet<_>>().len() >= 6, "walls in many colours");
    assert!((0..3).all(|s| designs.iter().any(|d| d.size == s)), "small, medium and large");
    assert!(designs.iter().any(|d| d.ramp && d.docks > 0) && designs.iter().any(|d| !d.ramp && d.docks > 0), "ramps and dock shelters");
    let h = halls()[9];
    let (a, b) = (industry::hall(kit(), 7, &h), industry::hall(kit(), 7, &h));
    assert_eq!(a.positions, b.positions);
    assert_ne!(a.positions, industry::hall(kit(), 8, &h).positions);
}

#[test]
fn halls_fill_their_footprint_and_stay_inside_the_budget() {
    let reach = kit().num("hall.ramp_reach") + 0.5;
    for h in halls() {
        let d = HallDesign::roll(kit(), 7, &h);
        let m = industry::build(kit(), 7, &d);
        let b = m.bounds().expect("not empty");
        let (hw, hd) = (h.w / 2.0, h.d / 2.0);
        // outwards per side: front, left, back, right
        let out = [b.max[2] - hd, b.max[0] - hw, -hd - b.min[2], -hw - b.min[0]];
        for (side, o) in Side::ALL.into_iter().zip(out) {
            let limit = if side == d.dock_side() {
                reach.max(1.8)
            } else if side == Side::Front {
                1.8
            } else {
                0.9
            };
            assert!((-1e-4..=limit).contains(&o), "key {} {:?}: reaches {o} m out on {side:?}", h.key, h.trade);
        }
        assert!(b.min[1] >= -1e-4, "key {} reaches below the ground", h.key);
        let limit = [1500, 3000, 4500][usize::from(d.size)];
        assert!(m.triangle_count() <= limit, "key {} {:?} {} x {} m: {} triangles", h.key, h.trade, h.w, h.d, m.triangle_count());
        assert!(m.triangle_count() >= 150, "key {}: a bare box", h.key);
    }
}

#[test]
fn halls_have_door_sign_and_places_for_trucks() {
    for h in halls() {
        let d = HallDesign::roll(kit(), 7, &h);
        let m = industry::build(kit(), 7, &d);
        assert!(m.socket_named("socket_door").is_some() && m.socket_named("socket_sign").is_some(), "key {}", h.key);
        if h.trade != Trade::Market {
            assert!(m.socket_named("socket_dock_0").is_some() || m.socket_named("socket_gate_0").is_some(), "key {} {:?}: no gate", h.key, h.trade);
        }
        if h.trade == Trade::Warehouse && d.dock_side().len(h.w, h.d) >= 14.0 {
            assert!(m.socket_named("socket_dock_0").is_some(), "key {}: warehouse without a dock", h.key);
        }
        assert_eq!(m.socket_named("socket_smoke").is_some(), h.trade == Trade::Factory, "key {}", h.key);
        // trucks stand outside the wall on the side of the yard
        if let Some(s) = m.socket_named("socket_dock_0") {
            let place = d.dock_side().place(h.w, h.d);
            let out = (s.pos[0] - place.at[0]) * s.normal[0] + (s.pos[2] - place.at[2]) * s.normal[2];
            assert!(out > 0.3 && s.pos[1].abs() < 1e-4, "key {}: dock socket {out} m out", h.key);
        }
    }
    for i in 0..20 {
        let p = industry::pallet(kit(), 7, i);
        assert!(p.triangle_count() <= 100);
        let b = p.bounds().expect("not empty");
        assert!(b.size()[0] <= 1.2 + 1e-4 && b.size()[2] <= 0.8 + 1e-4, "pallets are 1.2 by 0.8 m");
    }
    assert!(industry::trolley_shelter(kit()).triangle_count() <= 400);
}

// ---------------------------------------------------------------- modular house kit

use procgen::modkit::{self, GroundUse, KitLot, Module};

fn kit_lots() -> Vec<KitLot> {
    let uses = [GroundUse::Home, GroundUse::Shop, GroundUse::Kiosk, GroundUse::Workshop];
    let mut lots = Vec::new();
    let mut key = 0;
    // the widths the town generator hands out: 3 to 7 cells, corners up to 10
    for cols in [3, 4, 5, 6, 7, 10] {
        for storeys in 1..=6u8 {
            for ground in uses {
                key += 1;
                lots.push(KitLot::new(cols, 4 + (key % 4) as u16, storeys, ground, key));
            }
        }
    }
    lots
}

#[test]
fn kit_modules_fill_their_grid_cell_and_stay_inside_the_budget() {
    let tint = modkit::plan(kit(), 7, &KitLot::new(4, 5, 2, GroundUse::Home, 1)).tint;
    for module in Module::ALL {
        let m = modkit::placeholder(kit(), module, &tint);
        let b = m.bounds().expect("not empty");
        let hw = kit().num("kit.grid") * module.cells() as f32 / 2.0;
        let h = module.height(kit());
        assert!(b.min[0] >= -hw - 1e-4 && b.max[0] <= hw + 1e-4, "{module:?} leaves its cell sideways");
        // placeholders double as the distant level of detail: a fraction of the module budget
        assert!(m.triangle_count() <= 100, "{module:?}: {} triangles", m.triangle_count());
        if module.is_wall() {
            // the wall fills the cell exactly and nothing lies behind it
            assert!((b.min[0] + hw).abs() < 1e-4 && (b.max[0] - hw).abs() < 1e-4, "{module:?} does not span its cell");
            assert!(b.min[1].abs() < 1e-4 && (b.max[1] - h).abs() < 1e-4, "{module:?} is not {h} m high");
            assert!(b.min[2] >= -1e-4, "{module:?} reaches behind the wall");
        } else {
            assert!(b.max[1] <= h + 0.06, "{module:?} is higher than {h} m");
        }
    }
}

#[test]
fn kit_houses_cover_every_cell_of_the_front_exactly_once() {
    let g = kit().num("kit.grid");
    for lot in kit_lots() {
        let h = modkit::plan(kit(), 7, &lot);
        assert_eq!(h.cells, usize::from(lot.cols), "key {}", lot.key);
        let (w, d) = (lot.w(kit()), lot.d(kit()));
        // wall height covered per cell column, front and back
        for (z, name) in [(d / 2.0, "front"), (-d / 2.0, "back")] {
            let mut covered = vec![0.0_f32; h.cells];
            for p in h.placements.iter().filter(|p| p.module.is_wall() && (p.at[2] - z).abs() < 1e-4) {
                let first = ((p.at[0] + w / 2.0) / g - p.module.cells() as f32 / 2.0).round() as usize;
                for c in covered.iter_mut().skip(first).take(p.module.cells()) {
                    // modules stack without a gap: each starts where the column ends
                    assert!((*c - p.at[1]).abs() < 1e-4, "key {} {name}: {:?} at {} on a column {} high", lot.key, p.module, p.at[1], *c);
                    *c += p.module.height(kit());
                }
            }
            assert!(covered.iter().all(|c| (c - h.wall_h).abs() < 1e-4), "key {} {name}: columns {covered:?}, walls {}", lot.key, h.wall_h);
        }
    }
}

#[test]
fn kit_ground_floors_hold_a_door_and_their_trade() {
    for lot in kit_lots() {
        let h = modkit::plan(kit(), 7, &lot);
        let has = |m: Module| h.placements.iter().any(|p| p.module == m && p.at[1] == 0.0 && p.at[2] > 0.0);
        assert!(has(Module::DoorA) || has(Module::DoorB) || has(Module::ShopDoor), "key {}: no door", lot.key);
        match lot.ground {
            GroundUse::Home => assert!(!has(Module::ShopWindow) && !has(Module::KioskWindow) && !has(Module::WorkshopGate), "key {}", lot.key),
            GroundUse::Shop => assert!(has(Module::ShopDoor) && has(Module::ShopWindow), "key {}", lot.key),
            GroundUse::Kiosk => assert!(has(Module::KioskWindow) && (has(Module::DoorA) || has(Module::DoorB)), "key {}", lot.key),
            GroundUse::Workshop => assert!(has(Module::WorkshopGate) && (has(Module::DoorA) || has(Module::DoorB)), "key {}", lot.key),
        }
        let m = modkit::assemble(kit(), &h);
        assert!(m.socket_named("socket_door").is_some() && m.socket_named("socket_mailbox").is_some(), "key {}", lot.key);
        // the house door is a part of its own, hinged beside socket_door
        let parts = modkit::assemble_parts(kit(), &h);
        let main: Vec<_> = parts.doors.iter().filter(|d| d.main).collect();
        assert_eq!(main.len(), 1, "key {}: {} main doors", lot.key, main.len());
        let door = m.socket_named("socket_door").expect("checked").pos;
        assert!((main[0].hinge[0] - door[0]).abs() <= 0.6 && (main[0].hinge[2] - door[2]).abs() <= 0.1, "key {}: hinge {:?}, door {door:?}", lot.key, main[0].hinge);
        assert_eq!(parts.merged().triangle_count(), m.triangle_count(), "key {}", lot.key);
        assert_eq!(m.socket_named("socket_sign").is_some(), lot.ground != GroundUse::Home, "key {}", lot.key);
    }
}

#[test]
fn kit_houses_differ_by_key_repeat_by_seed_and_stay_inside_the_budget() {
    let mut plans = std::collections::HashSet::new();
    for lot in kit_lots() {
        let h = modkit::plan(kit(), 7, &lot);
        assert_eq!(h, modkit::plan(kit(), 7, &lot), "key {}", lot.key);
        let m = modkit::assemble(kit(), &h);
        let b = m.bounds().expect("not empty");
        let hw = lot.w(kit()) / 2.0;
        assert!(b.min[1] >= -1e-4 && b.max[0] <= hw + 1e-3 && b.min[0] >= -hw - 1e-3, "key {} leaves its plot", lot.key);
        // the largest houses of the centre (six storeys, or corners to 10 cells) get more
        let limit = if lot.cols <= 7 && lot.storeys <= 5 { 4000 } else { 5600 };
        assert!(m.triangle_count() <= limit, "key {} {} cells, {} storeys: {} triangles", lot.key, lot.cols, lot.storeys, m.triangle_count());
        // same plot, other houses: the look changes
        for key in 1000..1006 {
            let other = modkit::plan(kit(), 7, &KitLot { key, ..lot });
            plans.insert(format!("{:?}{:?}", other.tint, other.placements.iter().map(|p| p.module).collect::<Vec<_>>()));
        }
    }
    assert!(plans.len() > kit_lots().len() * 4, "only {} different houses", plans.len());
}

/// Bauraster: a footprint is a rectangle of whole cells of the planet grid,
/// and the house is stretched east-west with the cells of its grid row.
#[test]
fn kit_houses_stand_on_whole_cells_and_stretch_with_the_grid_row() {
    use procgen::modkit::Stretch;
    let k = kit();
    // one cell of the kit is one cell of every planet
    let loaded = content::ContentSet::load_repo_default().expect("content loads");
    let mut factors = Vec::new();
    for w in loaded.content.worldgen.values() {
        for planet in w.planets.values() {
            let g = grid::PlanetGrid::new(planet.grid_params());
            assert_eq!(k.num("kit.grid"), g.params().module_m as f32, "kit.grid is the cell of the planet grid");
            assert_eq!(k.num("kit.storey_h") * 2.0 % 1.0, 0.0, "storeys on the fine grid");
            for b in g.north_bands().iter().filter(|b| !b.ice) {
                factors.extend([g.row_factor_ppm(b.start_row), g.row_factor_ppm(b.end_row - 1)]);
            }
        }
    }
    assert!(factors.iter().all(|f| (940_000..=1_060_000).contains(f)), "{factors:?}");
    // plots in metres land on the cells they cover
    assert_eq!((k.cells(12.0), k.cells(13.2), k.cells(0.4), k.span(7)), (6, 7, 1, 14.0));
    let snapped = KitLot::from_metres(k, 11.3, 9.1, 3, GroundUse::Shop, 5);
    assert_eq!((snapped.cols, snapped.rows), (6, 5));
    let (lo, hi) = (*factors.iter().min().expect("bands"), *factors.iter().max().expect("bands"));
    for lot in kit_lots().into_iter().step_by(5) {
        let plain = modkit::assemble(k, &modkit::plan(k, 7, &lot));
        for (ppm, east_west) in [(lo, true), (hi, true), (lo, false), (hi, false)] {
            let st = Stretch::of_row(ppm, east_west);
            let lot = lot.stretched(st);
            let h = modkit::plan(k, 7, &lot);
            let parts = modkit::assemble_parts(k, &h);
            let b = parts.body.bounds().expect("not empty");
            let [w, d] = lot.size(k);
            let f = ppm as f32 / 1e6;
            assert!((w / lot.w(k) - if east_west { f } else { 1.0 }).abs() < 1e-6 && (d / lot.d(k) - if east_west { 1.0 } else { f }).abs() < 1e-6);
            // the walls stand on the edges of the stretched cells
            assert!((b.max[0] - w / 2.0).abs() < 1e-3 && (b.min[0] + w / 2.0).abs() < 1e-3, "key {}: {} wide on {w}", lot.key, b.size()[0]);
            // same house, only stretched: nothing is planned differently
            assert_eq!(parts.body.triangle_count() + parts.doors.iter().map(|l| l.mesh.triangle_count()).sum::<usize>(), plain.triangle_count(), "key {}", lot.key);
            assert_eq!(h.placements, modkit::plan(k, 7, &lot.stretched(Stretch::default())).placements, "key {}", lot.key);
            // the door stays in its doorway
            let door = parts.body.socket_named("socket_door").expect("door");
            let main = parts.doors.iter().find(|l| l.main).expect("main door");
            assert!((door.pos[2] - d / 2.0).abs() < 1e-3 && (main.hinge[2] - d / 2.0).abs() < 0.3 && (main.hinge[0] - door.pos[0]).abs() < 1.1, "key {}", lot.key);
            // delivered modules get the same stretch
            let j = modkit::plan_json(k, &h);
            for p in j["placements"].as_array().expect("placements") {
                let s: Vec<f64> = p["scale"].as_array().expect("scale").iter().filter_map(serde_json::Value::as_f64).collect();
                assert!((s[0] as f32 - st.along).abs() < 1e-6 && s[1] == 1.0 && (s[2] as f32 - st.across).abs() < 1e-6, "key {}: {s:?}", lot.key);
                assert!(p["at"][0].as_f64().expect("x").abs() as f32 <= w / 2.0 && p["at"][2].as_f64().expect("z").abs() as f32 <= d / 2.0 + 1e-3, "key {}", lot.key);
            }
        }
    }
    // a row of stretched houses stays wall to wall
    let st = Stretch::of_row(hi, true);
    let lots: Vec<KitLot> = kit_lots().into_iter().take(3).map(|l| l.stretched(st)).collect();
    let total: f32 = lots.iter().map(|l| l.size(k)[0]).sum();
    let b = modkit::row(k, 7, &lots).bounds().expect("not empty");
    assert!((b.size()[0] - total).abs() < 2e-3, "row {} on {total}", b.size()[0]);
}

#[test]
fn kit_templates_match_the_grid() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/pipeline");
    let read = |p: std::path::PathBuf| -> serde_json::Value { serde_json::from_str(&std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))).expect("json") };
    let data = read(root.join("kit.json"));
    for (name, key) in [("grid_m", "kit.grid"), ("storey_h_m", "kit.storey_h"), ("shop_h_m", "kit.shop_h")] {
        assert_eq!(data[name].as_f64().expect("number") as f32, kit().num(key), "{name}");
    }
    for role in data["roles"].as_object().expect("roles").values() {
        assert!(kit().palette.index(role.as_str().expect("id")).is_some(), "role colour {role}");
    }
    for module in Module::ALL {
        let Some(id) = module.template() else { continue };
        let t = read(root.join("models").join(format!("{id}.json")));
        assert_eq!(t["kit"]["cells"].as_u64().expect("cells") as usize, module.cells(), "{id}");
        assert_eq!(t["kit"]["height_m"].as_f64().expect("height") as f32, module.height(kit()), "{id}");
        assert_eq!(t["kit"]["kind"] == "wall", module.is_wall(), "{id}");
        assert!(t["triangles"][1].as_u64().expect("budget") as usize == module.budget() && t["target_polycount"].as_u64().expect("count") as usize <= module.budget(), "{id}");
    }
}

#[test]
fn parking_bays_lie_between_the_painted_lines_also_in_bends() {
    use procgen::roads::{parking_bays, Section};
    let k = kit();
    let sec = Section::of(k, RoadClass::Street);
    assert!(sec.parking > 0.0);
    let (bay, w) = (k.num("road.bay_length"), k.num("road.marking_width"));
    let off = sec.carriageway / 2.0 + sec.parking / 2.0;
    // straight along +Z: whole bays on both sides, cars facing their traffic
    let bays = parking_bays(k, sec, &[[0.0, 0.0], [0.0, 31.0]]);
    assert_eq!(bays.len(), 2 * (31.0 / bay).floor() as usize);
    for b in &bays {
        assert!((b.at[0].abs() - off).abs() < 1e-4, "in the middle of the strip: {b:?}");
        let into = (b.at[1] - w - (bay - w) / 2.0) / bay;
        assert!((into - into.round()).abs() < 1e-4, "between two lines: {b:?}");
        assert!((b.length - (bay - w)).abs() < 1e-4);
        assert!(b.dir[0].abs() < 1e-6 && b.dir[1].abs() > 0.999);
    }
    let right = bays.iter().filter(|b| b.dir[1] > 0.0).count();
    assert_eq!(right * 2, bays.len(), "half the bays face each way");
    // a bend of radius 30 m: a 4.5 m car on the middle of a bay stays in its strip
    let r = 30.0;
    let arc: Vec<[f32; 2]> = (0..=24).map(|i| {
        let a = std::f32::consts::FRAC_PI_2 * i as f32 / 24.0;
        [r - r * a.cos(), r * a.sin()]
    }).collect();
    let bays = parking_bays(k, sec, &arc);
    assert!(bays.len() >= 8);
    for b in &bays {
        for end in [-2.25f32, 2.25] {
            let p = [b.at[0] + b.dir[0] * end, b.at[1] + b.dir[1] * end];
            let d = ((p[0] - r).powi(2) + p[1].powi(2)).sqrt();
            let strip = (d - r).abs();
            assert!(strip > sec.carriageway / 2.0 && strip < sec.carriageway / 2.0 + sec.parking, "car end off the strip: {b:?}, {strip}");
        }
    }
    // no strip, no bays
    assert!(parking_bays(k, Section::of(k, RoadClass::Lane), &[[0.0, 0.0], [0.0, 30.0]]).is_empty());
}

#[test]
fn kit_plans_name_every_delivered_module_and_every_colour_role() {
    for lot in kit_lots().into_iter().step_by(7) {
        let h = modkit::plan(kit(), 7, &lot);
        let j = modkit::plan_json(kit(), &h);
        let placed = j["placements"].as_array().expect("placements");
        assert_eq!(placed.len(), h.placements.iter().filter(|p| p.module.template().is_some()).count(), "key {}", lot.key);
        assert!(placed.iter().all(|p| p["module"].as_str().is_some_and(|id| id.starts_with("bld_kit_"))), "key {}", lot.key);
        assert_eq!(j["tint"].as_object().expect("tint").len(), 8, "key {}", lot.key);
        // modules and code parts together are the whole house
        let code = modkit::code_parts(kit(), &h).triangle_count();
        assert!(code > 0 && code < modkit::assemble(kit(), &h).triangle_count(), "key {}", lot.key);
    }
}

#[test]
fn centre_lines_are_dashed_and_solid_only_before_junctions_and_in_bends() {
    use procgen::mesh::sample_path;
    use procgen::roads::centre_line_pieces;
    let k = kit();
    let approach = k.num("road.solid_approach");
    let solid_len = |p: &[(f32, f32, bool)]| p.iter().filter(|x| x.2).map(|x| x.1 - x.0).sum::<f32>();
    // straight 120 m between two junctions: solid at both ends, dashed between
    let p = centre_line_pieces(k, &sample_path(&[[0.0, 0.0], [0.0, 120.0]]));
    assert_eq!(p.iter().map(|x| x.2).collect::<Vec<_>>(), [true, false, true], "{p:?}");
    let period = k.num("road.dash_length") + k.num("road.dash_gap");
    for (a, b, solid) in [p[0], p[2]] {
        assert!(solid && b - a >= approach - 1e-3 && b - a < approach + period, "solid approach, up to the dash rhythm: {p:?}");
    }
    assert!(solid_len(&p) < 2.0 * (approach + period));
    assert!(p.windows(2).all(|w| (w[0].1 - w[1].0).abs() < 1e-4), "no gaps: {p:?}");
    // a gentle bend stays dashed, a sharp one gets a solid piece in the middle
    let bend = |deg: f32| {
        let a = deg.to_radians();
        sample_path(&[[0.0, 0.0], [0.0, 80.0], [80.0 * a.sin(), 80.0 + 80.0 * a.cos()]])
    };
    assert_eq!(centre_line_pieces(k, &bend(10.0)).iter().filter(|x| x.2).count(), 2);
    let sharp = centre_line_pieces(k, &bend(60.0));
    assert!(sharp.iter().any(|x| x.2 && x.0 < 80.0 && x.1 > 80.0), "solid through the bend: {sharp:?}");
    // dashed stretches hold whole dashes only, all on one rhythm
    let (on, off) = (k.num("road.dash_length"), k.num("road.dash_gap"));
    for path in [sample_path(&[[0.0, 0.0], [0.0, 117.3]]), bend(60.0), bend(10.0)] {
        for (a, b, solid) in centre_line_pieces(k, &path) {
            if solid {
                continue;
            }
            let start = a / (on + off);
            assert!((start - start.round()).abs() < 1e-3, "a dashed stretch starts with a whole dash: {a}");
            let dashes = (b - a + off) / (on + off);
            assert!((dashes - dashes.round()).abs() < 1e-3 && dashes >= 1.0, "and ends with one: {a}..{b}");
        }
    }
    // a short street is solid all along
    let short = centre_line_pieces(k, &sample_path(&[[0.0, 0.0], [0.0, 20.0]]));
    assert!(short.iter().all(|x| x.2), "{short:?}");
}

#[test]
fn main_roads_have_a_single_centre_line_not_a_double_one() {
    let k = kit();
    let m = straight(k, 1, RoadClass::Main, RoadState::Finished, 100.0, 1);
    let paint = k.color("road.marking");
    let y = k.num("road.surface_height") + k.num("road.paint_lift");
    let w = k.num("road.marking_width");
    // marking vertices near the middle of the road (x across, z along)
    let xs: Vec<f32> = m.positions.iter().zip(&m.colors).filter(|(p, c)| **c == paint && (p[1] - y).abs() < 1e-4 && p[0].abs() < 1.0).map(|(p, _)| p[0]).collect();
    assert!(!xs.is_empty());
    assert!(xs.iter().all(|x| (x.abs() - w / 2.0).abs() < 1e-3), "one line on the middle: {xs:?}");
}

/// Keith, 08.12.2026: estates look lived in. The yard of a hall holds a
/// truck at the docks and stock along the fence, every piece inside the
/// yard and off the drive, the same for the same seed. From the drive to
/// every dock and gate the yard stays clear for a lorry to turn and back
/// up, and no vehicle stands in a yard too shallow to turn in.
#[test]
fn estate_yards_hold_trucks_and_stock_inside_and_off_the_drive() {
    use procgen::estate::{yard, YardPlan};
    let k = kit();
    let plan = YardPlan { x0: -24.0, x1: 20.0, depth: 34.0, docks: vec![(-12.0, 2.4), (-7.5, 2.4), (-3.0, 2.4)], gates: vec![(5.0, 4.0)], keep_free: vec![[12.0, 0.0, 20.0, 34.0]], entry: Some((16.0, 8.0)), factory: true, busy: 0.8, key: 7 };
    let a = yard(k, 3, &plan);
    assert!(a.trucks >= 1 && a.props >= 2, "{} trucks, {} props", a.trucks, a.props);
    assert_eq!(a.mesh.positions, yard(k, 3, &plan).mesh.positions, "same seed, same yard");
    // the turning area: from the first dock to the drive, as deep as a semi needs
    let tw = k.num("estate.trailer_w") / 2.0 + 0.1;
    let turn = [-12.0 - tw - 2.0, 0.0, 20.0, k.num("estate.apron_semi")];
    let at_door = |r: &[f32; 4]| plan.docks.iter().map(|d| d.0).chain([5.0]).any(|x| ((r[0] + r[2]) / 2.0 - x).abs() < 0.01);
    for r in &a.taken {
        assert!(r[0] >= plan.x0 - 1e-3 && r[2] <= plan.x1 + 1e-3 && r[1] >= -1e-3 && r[3] <= plan.depth + 0.6, "outside: {r:?}");
        assert!(r[0] >= 12.0 - 1e-3 || r[2] <= 12.0 + 1e-3 || at_door(r), "on the drive: {r:?}");
        let clear = r[2] <= turn[0] || r[0] >= turn[2] || r[1] >= turn[3] - 1e-3;
        assert!(at_door(r) || clear, "in the way of turning lorries: {r:?}");
    }
    // a shallow yard takes vans, never a lorry sticking out
    let shallow = YardPlan { depth: 11.0, ..plan.clone() };
    let b = yard(k, 3, &shallow);
    assert!(b.trucks >= 1 && b.taken.iter().all(|r| r[3] <= 11.6), "{:?}", b.taken);
    // too shallow to turn: no vehicle at all
    let tight = YardPlan { depth: k.num("estate.apron_van") - 1.0, ..plan };
    assert_eq!(yard(k, 3, &tight).trucks, 0);
}

#[test]
fn estate_pieces_stay_small() {
    for p in gallery().iter().filter(|p| p.id.starts_with("pg_estate_") && p.id != "pg_estate_yard") {
        let limit = if p.id.contains("semi") || p.id.contains("trailer") || p.id.contains("truck") || p.id.contains("fence") || p.id.contains("gate") { 1200 } else { 600 };
        assert!(p.mesh.triangle_count() <= limit, "{}: {} triangles", p.id, p.mesh.triangle_count());
        assert!(p.mesh.bounds().unwrap().min[1] >= -1e-3, "{} below the ground", p.id);
    }
}

#[test]
fn bay_lines_are_painted_only_at_the_ends_of_the_given_bays() {
    use procgen::roads::{along_section_bays, BayMark, Section};
    let k = kit();
    let sec = Section::of(k, RoadClass::Street);
    let (bay, w) = (k.num("road.bay_length"), k.num("road.marking_width"));
    let paint = k.color("road.marking");
    let y = k.num("road.surface_height") + k.num("road.paint_lift");
    let x = sec.carriageway / 2.0 + sec.parking / 2.0;
    // along +Z the right side is -X; two bays side by side there, one alone on the left
    let length = bay - w;
    let marks = [BayMark { dist: 20.0, side: 1.0, length }, BayMark { dist: 20.0 + bay, side: 1.0, length }, BayMark { dist: 50.0, side: -1.0, length }];
    let m = along_section_bays(k, 1, RoadClass::Street, sec, procgen::roads::RoadState::Finished, &[[0.0, 0.0], [0.0, 80.0]], 1, &marks);
    // the cross lines are the paint quads in the middle of the strip
    let mut lines: Vec<(f32, f32)> = m
        .positions
        .chunks(4)
        .zip(m.colors.chunks(4))
        .filter(|(q, c)| c[0] == paint && q.iter().all(|p| (p[1] - y).abs() < 1e-4))
        .filter(|(q, _)| {
            let zs = q.iter().map(|p| p[2]);
            let extent = zs.clone().fold(f32::MIN, f32::max) - zs.fold(f32::MAX, f32::min);
            let cx = q.iter().map(|p| p[0]).sum::<f32>() / 4.0;
            extent < w + 1e-3 && (cx.abs() - x).abs() < 0.1
        })
        .map(|(q, _)| (q[0][0].signum(), q.iter().map(|p| p[2]).sum::<f32>() / 4.0))
        .collect();
    lines.sort_by(|a, b| a.1.total_cmp(&b.1));
    lines.dedup_by(|a, b| a.0 == b.0 && (a.1 - b.1).abs() < 1e-3);
    let right: Vec<f32> = lines.iter().filter(|l| l.0 < 0.0).map(|l| l.1).collect();
    let left: Vec<f32> = lines.iter().filter(|l| l.0 > 0.0).map(|l| l.1).collect();
    let near = |v: &[f32], z: f32| v.iter().any(|a| (a - z).abs() < w);
    assert_eq!(right.len(), 3, "a shared line between the two bays: {right:?}");
    assert!(near(&right, 20.0 - bay / 2.0) && near(&right, 20.0 + bay / 2.0) && near(&right, 20.0 + 1.5 * bay), "{right:?}");
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(near(&left, 50.0 - bay / 2.0) && near(&left, 50.0 + bay / 2.0), "{left:?}");
}

#[test]
fn parking_strip_lines_run_only_from_the_first_to_the_last_bay_of_their_side() {
    use procgen::roads::{along_section_bays, BayMark, Section};
    let k = kit();
    let sec = Section::of(k, RoadClass::Street);
    let length = k.num("road.bay_length") - k.num("road.marking_width");
    let paint = k.color("road.marking");
    let y = k.num("road.surface_height") + k.num("road.paint_lift");
    // right side (-X along +Z): bays at 20 and 26 m; left side: none
    let marks = [BayMark { dist: 20.0, side: 1.0, length }, BayMark { dist: 26.0, side: 1.0, length }];
    let m = along_section_bays(k, 1, RoadClass::Street, sec, RoadState::Finished, &[[0.0, 0.0], [0.0, 80.0]], 1, &marks);
    // paint in the parking strips: the edge line and the bay lines
    let strip: Vec<[f32; 3]> = m
        .positions
        .iter()
        .zip(&m.colors)
        .filter(|(p, c)| **c == paint && (p[1] - y).abs() < 1e-4 && p[0].abs() > sec.carriageway / 2.0 - 0.01)
        .map(|(p, _)| *p)
        .collect();
    assert!(!strip.is_empty(), "lines where the bays are");
    let (lo, hi) = (20.0 - length / 2.0 - 0.3, 26.0 + length / 2.0 + 0.3);
    assert!(strip.iter().all(|p| p[2] >= lo && p[2] <= hi), "no parking lines towards the junctions, over the crossings: {lo}..{hi}");
    assert!(strip.iter().all(|p| p[0] < 0.0), "none on the side without bays");
}


/// Keith, 09.12.2026: halls stand on the building grid, so their loading
/// docks sit on its lines too (`hall.cell` from the wall's corner), and the
/// turning yard and drive in front of them are whole cells.
#[test]
fn hall_docks_sit_on_the_lines_of_the_building_grid() {
    let cell = kit().num("hall.cell");
    let (mut docks, mut off) = (0, Vec::new());
    for h in halls().iter().filter(|h| h.w % cell == 0.0 && h.d % cell == 0.0) {
        let d = HallDesign::roll(kit(), 7, h);
        let m = industry::build(kit(), 7, &d);
        let side = d.dock_side();
        let place = side.place(h.w, h.d);
        let half = side.len(h.w, h.d) / 2.0;
        for s in m.sockets.iter().filter(|s| s.name.starts_with("socket_dock_")) {
            docks += 1;
            let along = if matches!(side, Side::Front | Side::Back) { s.pos[0] - place.at[0] } else { s.pos[2] - place.at[2] };
            let r = (along + half) / cell;
            if (r - r.round()).abs() > 0.01 {
                off.push((h.key, s.name.clone(), along));
            }
        }
    }
    assert!(docks >= 50, "{docks} docks");
    assert!(off.len() * 10 <= docks, "{} of {docks} docks off the grid: {off:?}", off.len());
}

#[test]
fn paving_pieces_lie_flat_and_keep_their_size() {
    let kit = kit();
    let lift = kit.num("road.paint_lift");
    let c = procgen::paving::cobbles(kit, 6.0, 8.0, false);
    let b = c.bounds().unwrap(); let (lo, hi) = (b.min, b.max);
    assert!((hi[0] - lo[0] - 6.0).abs() < 1e-3 && (hi[2] - lo[2] - 8.0).abs() < 1e-3 && hi[1] <= lift + 1e-4);
    // stones are a pattern, not geometry
    assert!(c.triangle_count() == 2 && c.patterns.iter().all(|&p| p == Pattern::CobbleRowsLarge.id()), "{}", c.triangle_count());
    assert!(procgen::paving::cobbles(kit, 6.0, 8.0, true).patterns.iter().all(|&p| p == Pattern::CobbleArcs.id()));
    let s = procgen::paving::strip(kit, 10.0);
    let b = s.bounds().unwrap(); let (lo, hi) = (b.min, b.max);
    assert!((hi[0] - lo[0] - kit.num("paving.strip_width")).abs() < 1e-3 && (hi[2] - lo[2] - 10.0).abs() < 1e-3);
    // rails: the inner edges of the heads a gauge apart, flush with the paving
    let t = procgen::paving::tram_track(kit, 12.0);
    let b = t.bounds().unwrap(); let (lo, hi) = (b.min, b.max);
    let wide = kit.num("track.gauge") + 2.0 * kit.num("paving.rail_head");
    assert!((hi[0] - lo[0] - wide).abs() < 1e-3 && hi[1] <= lift + 1e-4, "{lo:?} {hi:?}");
    // the corner stays inside its square and the kerb is round
    let k = procgen::paving::kerb_corner(kit, 3.0, 5.0);
    let b = k.bounds().unwrap(); let (lo, hi) = (b.min, b.max);
    assert!(lo[0] >= -5.0 - 1e-3 && hi[0] <= 1e-3 && lo[2] >= -5.0 - 1e-3 && hi[2] <= 1e-3);
    assert!((hi[1] - kit.num("road.curb_height")).abs() < 1e-4);
    assert!(k.positions.iter().all(|p| !(p[0] > -0.3 && p[2] > -0.3)), "the corner is cut round");
}

#[test]
fn wide_sidewalks_carry_a_strip_of_small_stones_and_lanes_are_cobbled() {
    use procgen::roads::{straight, RoadClass, RoadState};
    let count = |m: &Mesh, p: Pattern| m.patterns.iter().filter(|&&q| q == p.id()).count();
    let main = straight(kit(), 5, RoadClass::Main, RoadState::Finished, 100.0, 1);
    let lane = straight(kit(), 5, RoadClass::Lane, RoadState::Finished, 100.0, 1);
    assert!(count(&main, Pattern::CobbleRowsLarge) > 0 && count(&lane, Pattern::CobbleRowsLarge) == 0);
    assert!(count(&lane, Pattern::CobbleArcs) > 0 && count(&main, Pattern::CobbleArcs) == 0);
    assert!(count(&main, Pattern::Slabs) > 0 && count(&lane, Pattern::Slabs) > 0);
    // the rows of stones run along the street: along by distance, across from the kerb
    let (w, len) = main.uvs.iter().zip(&main.patterns).filter(|(_, p)| **p == Pattern::CobbleRowsLarge.id()).fold((0.0f32, 0.0f32), |(w, l), (uv, _)| (w.max(uv[1]), l.max(uv[0])));
    // (the widest band of them is the cobbled parking strip)
    let widest = kit().num("paving.strip_width").max(kit().num("road.main.parking"));
    assert!((w - widest).abs() < 1e-3 && (len - 100.0).abs() < 1e-2, "{w} {len}");
    // paving stays cheap: triangles per 100 m of street
    assert!(main.triangle_count() < 1300 && lane.triangle_count() < 1200, "main {} lane {}", main.triangle_count(), lane.triangle_count());
}

#[test]
fn pattern_tiles_repeat_without_a_seam_and_keep_their_tone() {
    use procgen::pattern::{normal_png, png, tile};
    for p in Pattern::ALL {
        let t = tile(kit(), p);
        assert_eq!(t.light.len(), t.px * t.px);
        assert_eq!(Pattern::from_id(p.id()), Some(p));
        // a pattern keeps the tone of its face: mostly light, and no
        // pixel above the gain its pictures are scaled by
        assert!(t.mean() > 0.5 && t.mean() <= 1.03 && t.gain >= 1.0 && t.light.iter().all(|v| (0.0..=t.gain).contains(v)), "{p:?}: {}", t.mean());
        assert_eq!(t, tile(kit(), p), "{p:?} is the same every time");
        // mips halve down to one pixel that holds the mean
        let mips = t.mips();
        assert_eq!(mips.last().unwrap().px, 1);
        assert!((mips.last().unwrap().light[0] - t.mean()).abs() < 1e-3);
        let file = png(&t);
        assert_eq!(&file[1..4], b"PNG");
        assert!(file.len() > t.px * t.px);
        // a relief gives a normal map; its mean points straight out, as
        // a tile that repeats has no slope overall
        assert_eq!(t.height.is_empty(), normal_png(&t).is_none(), "{p:?}");
        if let Some(n) = t.normal_bytes() {
            assert_eq!(n.len(), t.px * t.px * 3);
            let mean = |k: usize| n.iter().skip(k).step_by(3).map(|&v| f32::from(v)).sum::<f32>() / (t.px * t.px) as f32;
            assert!((mean(0) - 127.5).abs() < 1.5 && (mean(1) - 127.5).abs() < 1.5 && mean(2) > 200.0, "{p:?}: {} {} {}", mean(0), mean(1), mean(2));
        }
    }
    // stones in rows: every row of the tile holds its number of stones,
    // counted by the joints within the row, also across the tile's edge
    for p in [Pattern::CobbleRows, Pattern::Slabs, Pattern::Brick] {
        let t = tile(kit(), p);
        let num = |name: &str| kit().try_num(&format!("pattern.{}.{name}", p.key()));
        let cross = num("cross_joint").or(num("joint")).unwrap();
        let (across, rows) = (num("across").unwrap() as usize, num("rows").unwrap() as usize);
        for r in 0..rows {
            let y = (r * 2 + 1) * t.px / (2 * rows);
            let row = &t.light[y * t.px..(y + 1) * t.px];
            let runs = (0..t.px).filter(|&x| row[x] == cross && row[(x + 1) % t.px] != cross).count();
            assert_eq!(runs, across, "{p:?} row {r}");
        }
    }
    // cobbles differ in length, and the joint along a row is dark only in parts
    let t = tile(kit(), Pattern::CobbleRows);
    let (dark, pale) = (kit().num("pattern.cobble_rows.joint"), kit().num("pattern.cobble_rows.joint_pale"));
    let joint_row = &t.light[..t.px];
    let share = joint_row.iter().filter(|&&v| v == dark).count() as f32 / t.px as f32;
    assert!(joint_row.iter().all(|&v| v == dark || v == pale) && share > 0.35 && share < 0.75, "{share}");
}

#[test]
fn glb_embeds_the_tile_of_a_patterned_face() {
    let m = procgen::paving::slabs(kit(), 4.0, 4.0);
    let bytes = procgen::glb::to_glb_patterned(&m, kit(), "pg_paving_slabs");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&bytes[20..20 + json_len]).unwrap();
    assert_eq!(doc["images"][0]["mimeType"], "image/png");
    assert_eq!(doc["materials"][0]["name"], "pavement_warm+slabs");
    assert!(doc["meshes"][0]["primitives"][0]["attributes"]["TEXCOORD_0"].is_number());
    assert!(doc["materials"][0].get("normalTexture").is_none(), "slabs are flat");
    // cobbles have a relief: a second picture as the normal map
    let bytes = procgen::glb::to_glb_patterned(&procgen::paving::cobbles(kit(), 4.0, 4.0, false), kit(), "pg_cobbles");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&bytes[20..20 + json_len]).unwrap();
    assert_eq!(doc["images"].as_array().unwrap().len(), 2);
    assert_eq!(doc["materials"][0]["normalTexture"]["index"], 1);
    // plain meshes stay as they were
    let plain = procgen::glb::to_glb_patterned(&procgen::town::bollard(kit()), kit(), "x");
    let json_len = u32::from_le_bytes(plain[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&plain[20..20 + json_len]).unwrap();
    assert!(doc.get("images").is_none());
}

#[test]
fn shaded_corners_darken_the_colour_and_reach_the_glb() {
    let mut m = Mesh::new();
    m.quad([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], 3);
    assert!(!m.has_shades() && m.shade(0) == 1.0);
    let plain = m.linear_colors(&kit().palette);
    // darker towards the foot of the wall
    m.set_shade(0, |p, _| 0.6 + 0.4 * p[1]);
    let start = m.positions.len();
    m.quad([0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, 1.0], [0.0, 1.0, 1.0], 3);
    assert_eq!(m.shades.len(), m.positions.len());
    assert!(m.shades[start..].iter().all(|&s| s == 1.0), "faces added later stay unshaded");
    let shaded = m.linear_colors(&kit().palette);
    for i in 0..start {
        let s = 0.6 + 0.4 * m.positions[i][1];
        assert!((shaded[i][0] - plain[i][0] * s).abs() < 1e-6 && shaded[i][3] == plain[i][3]);
    }
    // shades survive being placed into another mesh, also an unshaded one
    let mut scene = Mesh::new();
    scene.quad([5.0, 0.0, 0.0], [6.0, 0.0, 0.0], [6.0, 1.0, 0.0], [5.0, 1.0, 0.0], 3);
    scene.extend_placed(&m, &procgen::mesh::Place::at([0.0, 0.0, 3.0]));
    assert_eq!(scene.shades.len(), scene.positions.len());
    assert_eq!(scene.shade(0), 1.0);
    assert_eq!(&scene.shades[6..], &m.shades[..]);
    let bytes = procgen::glb::to_glb(&m, &kit().palette, "shaded");
    let json_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&bytes[20..20 + json_len]).unwrap();
    assert!(doc["meshes"][0]["primitives"][0]["attributes"]["COLOR_0"].is_number());
    let plain_file = procgen::glb::to_glb(&scene_plain(), &kit().palette, "plain");
    let json_len = u32::from_le_bytes(plain_file[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&plain_file[20..20 + json_len]).unwrap();
    assert!(doc["meshes"][0]["primitives"][0]["attributes"].get("COLOR_0").is_none());
}

fn scene_plain() -> Mesh {
    let mut m = Mesh::new();
    m.quad([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0], 3);
    m
}

#[test]
fn the_tram_has_two_mirrored_sections_and_a_pantograph_above_the_roof() {
    let m = procgen::transit::tram(kit(), None);
    let [w, h, l] = size(&m);
    assert!((l - kit().num("tram.length")).abs() < 0.2, "length {l}");
    assert!(w <= kit().num("tram.width") + 0.05, "width {w}");
    let roof = kit().num("tram.height") + kit().num("tram.roof_box");
    assert!(h > roof + 1.0, "the pantograph stands above the roof boxes: {h}");
    // body colour on both halves in equal amounts, glass on both sides
    let body = kit().color("tram.body");
    let count = |front: bool| m.positions.iter().zip(&m.colors).filter(|(p, c)| **c == body && (p[2] > 0.0) == front).count();
    assert_eq!(count(true), count(false));
    let glass = kit().color("tram.glass");
    assert!(m.positions.iter().zip(&m.colors).any(|(p, c)| *c == glass && p[0] > 1.0));
    assert!(m.positions.iter().zip(&m.colors).any(|(p, c)| *c == glass && p[0] < -1.0));
    // a city's own colour replaces the body colour everywhere
    let painted = procgen::transit::tram(kit(), Some(kit().color("tram.glass")));
    assert!(!painted.colors.contains(&body));
    assert!(m.triangle_count() <= 1200, "{} triangles", m.triangle_count());
}

#[test]
fn handheld_pieces_hang_from_their_grip_and_the_courier_bag_takes_the_firm_colour() {
    use procgen::handheld::{courier_bag, cup, scanner, shopping_bag};
    let bag = courier_bag(kit());
    assert!(bag.colors.contains(&kit().slot("firm_primary")));
    for (name, m, most) in [("bag", bag, 0.9), ("scanner", scanner(kit()), 0.25), ("cup", cup(kit()), 0.2), ("shopper", shopping_bag(kit(), 1), 0.6)] {
        let b = m.bounds().expect("not empty");
        // the grip is the origin: the piece reaches it and stays hand-sized
        assert!(b.min[1] <= 0.0 && b.max[1] >= 0.0, "{name}");
        assert!(b.size().iter().all(|s| *s <= most), "{name}: {:?}", b.size());
        assert!(m.triangle_count() <= 200, "{name}: {}", m.triangle_count());
    }
    assert_ne!(shopping_bag(kit(), 0).colors, shopping_bag(kit(), 1).colors);
}

#[test]
fn the_inner_kerb_corner_fills_the_corner_up_to_the_kerb_arc() {
    let r = 1.5;
    let m = procgen::street::kerb_corner_inner(kit(), r);
    let b = m.bounds().expect("not empty");
    assert!((b.min[0] + r).abs() < 1e-4 && (b.min[2] + r).abs() < 1e-4 && b.max[0].abs() < 1e-4 && b.max[2].abs() < 1e-4);
    assert!((b.max[1] - kit().num("road.curb_height")).abs() < 1e-4);
    // nothing inside the road: every point lies on or outside the arc
    for p in &m.positions {
        let d = ((p[0] + r).powi(2) + (p[2] + r).powi(2)).sqrt();
        assert!(d >= r - 1e-3, "{p:?}");
    }
}

#[test]
fn parcel_locker_doors_carry_the_firm_colour() {
    let slot = kit().slot("firm_primary");
    for (name, m) in [("locker", procgen::street::parcel_locker(kit(), 5)), ("module", procgen::street::locker_module(kit(), false, 0))] {
        let doors = m.colors.iter().filter(|c| **c == slot).count();
        assert!(doors >= 36, "{name}: {doors} door vertices in the firm colour");
        // frame, roof and plinth stay as they are
        assert!(m.colors.iter().any(|c| *c == kit().color("streetkit.locker_frame")), "{name}");
    }
}

#[test]
fn rail_vehicles_stand_on_the_gauge_and_the_straddle_carrier_clears_a_container() {
    use procgen::freight::{box_wagon, flat_wagon, locomotive, straddle_carrier};
    let k = kit();
    let loco = locomotive(k, None);
    let [w, h, l] = size(&loco);
    assert!((l - k.num("rail.loco.length")).abs() < 0.3 && w < k.num("rail.loco.width") + 0.2, "{w} x {l}");
    assert!(h > k.num("rail.loco.height") + 1.0, "pantographs stand above the roof: {h}");
    // both ends are alike and a rail operator's colour replaces the body colour
    let body = k.color("rail.loco.body");
    let count = |end: f32| loco.positions.iter().zip(&loco.colors).filter(|(p, c)| **c == body && p[2] * end > 0.1).count();
    assert_eq!(count(1.0), count(-1.0));
    assert!(!locomotive(k, Some(k.color("rail.loco.glass"))).colors.contains(&body));
    // wheels touch the rail head and sit on the gauge
    let tyre = k.color("rail.wheel");
    for (name, m) in [("locomotive", &loco), ("box wagon", &box_wagon(k, None)), ("flat wagon", &flat_wagon(k))] {
        let b = m.bounds().expect(name);
        assert!(b.min[1].abs() < 0.01, "{name} stands at {}", b.min[1]);
        let reach = m.positions.iter().zip(&m.colors).filter(|(_, c)| **c == tyre).map(|(p, _)| p[0].abs()).fold(0.0f32, f32::max);
        assert!((reach - k.num("track.gauge") / 2.0).abs() < 0.1, "{name}: wheels reach {reach}");
        assert!(m.triangle_count() <= 1500, "{name}: {} triangles", m.triangle_count());
    }
    assert!(size(&flat_wagon(k))[1] < 1.8);
    // the carrier straddles a container row and lifts one container over another
    let (low, high) = (straddle_carrier(k, 0.0), straddle_carrier(k, 1.0));
    let spreader = k.color("straddle.spreader");
    let under = |m: &procgen::mesh::Mesh| m.positions.iter().zip(&m.colors).filter(|(_, c)| **c == spreader).map(|(p, _)| p[1]).fold(f32::MAX, f32::min);
    assert!(under(&low) >= k.num("container.height") && under(&high) >= 2.0 * k.num("container.height") + k.num("container.height"), "{} {}", under(&low), under(&high));
    let clear = k.num("straddle.width") - 2.0 * k.num("straddle.leg");
    assert!(clear > k.num("container.width") + 1.0, "clear width {clear}");
    assert!(low.bounds().unwrap().min[1].abs() < 0.01 && low.triangle_count() <= 1500);
}
