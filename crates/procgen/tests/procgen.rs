//! Tests of the procedural kit: every generator runs on the real data,
//! shapes keep their sizes, output is deterministic, sea and ships behave.

use procgen::Kit;
use procgen::cargo::{ContainerSize, ParcelTier, container, parcel};
use procgen::gallery::pieces;
use procgen::mesh::{Mesh, dot, sub};
use procgen::nature::{Ground, scatter_cover};
use procgen::roads::{RoadClass, RoadState, straight};
use procgen::sea::{Hull, HullResponse, SeaState, ShipMotion, wind_vector};
use procgen::site::{Footprint, SiteStage, construction};
use procgen::water::BridgeKind;
use std::sync::OnceLock;

fn kit() -> &'static Kit {
    static KIT: OnceLock<Kit> = OnceLock::new();
    KIT.get_or_init(|| {
        Kit::load(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .as_path(),
        )
        .expect("kit loads")
    })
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
    let palette_len = kit().palette.ids.len();
    assert!(gallery().len() > 80);
    for p in gallery() {
        let m = &p.mesh;
        assert!(!m.is_empty(), "{} is empty", p.id);
        assert_eq!(m.positions.len() % 3, 0, "{}", p.id);
        assert_eq!(m.positions.len(), m.normals.len(), "{}", p.id);
        assert_eq!(m.positions.len(), m.colors.len(), "{}", p.id);
        assert!(
            m.colors.iter().all(|&c| usize::from(c) < palette_len),
            "{} uses a colour outside the palette",
            p.id
        );
        assert!(
            m.positions.iter().flatten().all(|v| v.is_finite()),
            "{} has NaN",
            p.id
        );
        for n in &m.normals {
            assert!(
                (dot(*n, *n) - 1.0).abs() < 1e-3,
                "{} has a non-unit normal",
                p.id
            );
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
        let limit = if p.id.starts_with("pg_parcel")
            || p.id == "pg_lamp"
            || p.id.starts_with("pg_cover")
            || p.id == "pg_smoke_puff"
        {
            400
        } else if p.id.starts_with("pg_container") || p.id.starts_with("pg_cloud") {
            1500
        } else {
            continue;
        };
        assert!(
            p.mesh.triangle_count() <= limit,
            "{}: {} triangles",
            p.id,
            p.mesh.triangle_count()
        );
    }
}

#[test]
fn output_is_deterministic_per_seed() {
    let a = straight(kit(), 42, RoadClass::Street, RoadState::Worn(2), 24.0, 5);
    let b = straight(kit(), 42, RoadClass::Street, RoadState::Worn(2), 24.0, 5);
    let c = straight(kit(), 43, RoadClass::Street, RoadState::Worn(2), 24.0, 5);
    assert_eq!(a.positions, b.positions);
    assert_eq!(a.colors, b.colors);
    assert_ne!(
        a.positions, c.positions,
        "another world seed gives other potholes"
    );
}

#[test]
fn road_widths_fill_whole_plot_cells_and_tops_face_up() {
    for class in RoadClass::ALL {
        let w = class.total_width(kit());
        assert!(
            (w / 4.0).fract().abs() < 1e-4,
            "{class:?} is {w} m wide, not a multiple of the 4 m plot grid"
        );
        let m = straight(kit(), 1, class, RoadState::Finished, 16.0, 0);
        let s = size(&m);
        assert!(
            (s[0] - w).abs() < 1e-3 && (s[2] - 16.0).abs() < 1e-3,
            "{class:?}: {s:?}"
        );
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
        let c = [0, 1, 2]
            .map(|k| (m.positions[f][k] + m.positions[f + 1][k] + m.positions[f + 2][k]) / 3.0);
        let owner = centers
            .iter()
            .min_by(|a, b| dot(sub(c, **a), sub(c, **a)).total_cmp(&dot(sub(c, **b), sub(c, **b))))
            .unwrap();
        assert!(
            dot(m.normals[f], sub(c, *owner)) > 0.0,
            "face {} points inwards",
            f / 3
        );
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
            assert!(
                (s[k] - want[k]).abs() < 1e-4,
                "{t:?} axis {k}: {} vs {}",
                s[k],
                want[k]
            );
            assert!(
                (want[k] / 0.125).fract().abs() < 1e-4,
                "{t:?} not on the 0.125 m grid"
            );
        }
        for name in [
            "socket_label_top",
            "socket_label_front",
            "socket_label_right",
        ] {
            assert!(m.socket_named(name).is_some(), "{t:?} lacks {name}");
        }
    }
    // two parcels of one tier make the next
    for w in tiers.windows(2) {
        let (a, b) = (w[0].size(kit()), w[1].size(kit()));
        assert!(
            (2.0 * a[0] * a[1] * a[2] - b[0] * b[1] * b[2]).abs() < 1e-6,
            "{:?} -> {:?}",
            w[0],
            w[1]
        );
    }
}

#[test]
fn containers_have_iso_sizes() {
    for (s, len) in [(ContainerSize::Ft20, 6.058), (ContainerSize::Ft40, 12.192)] {
        let m = container(kit(), 1, s, None, 0);
        let b = size(&m);
        assert!(
            (b[0] - 2.438).abs() < 0.1 && (b[1] - 2.591).abs() < 0.03 && (b[2] - len).abs() < 0.03,
            "{s:?}: {b:?}"
        );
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
        assert!(
            parts.contains(c),
            "piece at {:?} missing in the tiled cover",
            c.pos
        );
    }
}

#[test]
fn building_site_grows_and_cranes_only_on_tall_buildings() {
    let house = Footprint {
        w: 10.0,
        d: 8.0,
        h: 7.0,
    };
    let low = size(&construction(kit(), 1, house, SiteStage::Shell, 0.2, 0));
    let high = size(&construction(kit(), 1, house, SiteStage::Shell, 1.0, 0));
    assert!(
        high[1] > low[1] + 2.0,
        "shell grows: {} -> {}",
        low[1],
        high[1]
    );
    assert!(high[1] < house.h + 4.0, "no crane over a small house");
    let tower = Footprint {
        w: 16.0,
        d: 16.0,
        h: 24.0,
    };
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
        assert!(
            lum(d) <= lum(c) + 1e-6,
            "{} -> {} is brighter",
            k.palette.id(c),
            k.palette.id(d)
        );
    }
    assert!(!k.darker_table().is_empty());
}

#[test]
fn bridge_type_follows_span() {
    assert_eq!(BridgeKind::for_span(kit(), 12.0), BridgeKind::Beam);
    assert_eq!(BridgeKind::for_span(kit(), 30.0), BridgeKind::Arch);
    assert_eq!(BridgeKind::for_span(kit(), 80.0), BridgeKind::Truss);
}

#[test]
fn calm_sea_is_flat_and_storm_waves_stay_bounded() {
    let calm = SeaState::from_beaufort(kit(), 1, 0, 0.0, 0);
    assert!(calm.height(10.0, 20.0, 5.0).abs() < 1e-6);
    let storm = SeaState::from_beaufort(kit(), 1, 10, 0.0, 0);
    let top = storm.max_height();
    assert!(top > 2.0, "Bft 10 has real waves");
    let mut highest = 0.0f32;
    for i in 0..200 {
        let h = storm.height(i as f32 * 7.3, i as f32 * 3.1, i as f32 * 0.37);
        assert!(h.abs() <= top + 1e-3);
        highest = highest.max(h);
    }
    assert!(highest > top * 0.3);
}

#[test]
fn weather_wind_from_north_blows_south() {
    // view frame: north is -Z, so wind from north moves towards +Z
    let v = wind_vector(6, 0);
    assert!(v[1] > 5.0 && v[0].abs() < 1e-3, "{v:?}");
    let e = wind_vector(6, 90);
    assert!(e[0] < -5.0, "wind from east blows west: {e:?}");
    let sea = SeaState::from_weather(kit(), 1, 6, 0, 0);
    assert!(
        sea.waves[0].dir[1] > 0.8,
        "main wave runs south: {:?}",
        sea.waves[0].dir
    );
}

fn ship_ranges(hull: Hull, bft: u8) -> (f32, f32, f32) {
    let k = kit();
    let sea = SeaState::from_beaufort(k, 5, bft, 0.5, 1);
    let resp = HullResponse::new(k, hull);
    let mut m = ShipMotion::default();
    let (mut h, mut p, mut r) = (0.0f32, 0.0f32, 0.0f32);
    let dt = 0.1;
    for i in 1..=900 {
        let t = i as f32 * dt;
        m.step(k, &sea, hull, &resp, [0.0, 0.0], 0.0, t, dt);
        assert!(
            m.heave.is_finite() && m.roll.abs() < 1.0,
            "motion stays bounded"
        );
        if t > 30.0 {
            h = h.max(m.heave.abs());
            p = p.max(m.pitch.abs());
            r = r.max(m.roll.abs());
        }
    }
    (h, p, r)
}

#[test]
fn ships_ride_the_waves_big_ships_move_less() {
    let boat = Hull {
        length: 12.0,
        beam: 4.0,
        draft: 1.2,
    };
    let big = Hull {
        length: 300.0,
        beam: 45.0,
        draft: 14.0,
    };
    let (bh, bp, _) = ship_ranges(boat, 0);
    assert!(bh < 1e-3 && bp < 1e-3, "calm water, calm ship");
    let (sh, sp, sr) = ship_ranges(boat, 8);
    let (gh, gp, gr) = ship_ranges(big, 8);
    assert!(
        sh > 0.5 && sp > 0.05,
        "a boat in Bft 8 heaves and pitches: {sh} {sp}"
    );
    assert!(gh > 0.05, "a big ship still heaves: {gh}");
    assert!(
        gp < sp && gr < sr,
        "the big ship pitches and rolls less: {gp} vs {sp}, {gr} vs {sr}"
    );
    let (h6, _, _) = ship_ranges(big, 6);
    let (h10, _, _) = ship_ranges(big, 10);
    assert!(h10 > h6, "stronger wind, more motion");
}

#[test]
fn smoke_and_rain_are_stateless_and_follow_their_inputs() {
    let k = kit();
    let a = procgen::sky::smoke(k, 1, 3, 1.0, [2.0, 0.0], 30.0);
    assert_eq!(a, procgen::sky::smoke(k, 1, 3, 1.0, [2.0, 0.0], 30.0));
    assert!(procgen::sky::smoke(k, 1, 3, 0.0, [2.0, 0.0], 30.0).is_empty());
    assert!(
        a.iter()
            .all(|p| p.pos[1] >= 0.0 && p.alpha > 0.0 && p.alpha <= 1.0)
    );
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
    assert_eq!(
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize,
        bytes.len()
    );
    let jlen = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let doc: serde_json::Value = serde_json::from_slice(&bytes[20..20 + jlen]).expect("json chunk");
    let names: Vec<&str> = doc["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|n| n["name"].as_str())
        .collect();
    assert!(names.contains(&"socket_label_top"));
    assert!(
        doc["materials"]
            .as_array()
            .unwrap()
            .iter()
            .all(|m| kit().palette.index(m["name"].as_str().unwrap()).is_some())
    );
}

#[test]
fn sea_surface_follows_the_waves_and_closes_without_gaps() {
    let k = kit();
    let sea = SeaState::from_beaufort(k, 2, 8, 0.3, 0);
    let mut s = procgen::sea::SeaSurface::new(k, 100.0, 20);
    s.update(&sea, [50.0, -20.0], 4.0);
    let top = sea.max_height();
    assert!(s.mesh.positions.iter().all(|p| p[1].abs() <= top + 1e-3));
    assert!(
        s.mesh.positions.iter().any(|p| p[1] > top * 0.3),
        "waves are visible"
    );
    assert!(
        s.mesh.normals.iter().all(|n| n[1] > 0.0),
        "no face turned upside down by steep crests"
    );
    assert!(
        s.mesh.colors.contains(&k.color("sea.foam")),
        "storm shows foam"
    );
}

#[test]
fn container_ships_visibly_rock_in_a_storm() {
    // Keith 07.12.2026: a 300 m container ship must heave and roll visibly at Bft 10
    let big = Hull {
        length: 300.0,
        beam: 45.0,
        draft: 14.0,
    };
    let (h, p, r) = ship_ranges(big, 10);
    assert!(h > 3.0, "heave {h} m");
    assert!(
        p.to_degrees() > 2.0 && r.to_degrees() > 1.5,
        "pitch {} deg, roll {} deg",
        p.to_degrees(),
        r.to_degrees()
    );
    assert!(
        r.to_degrees() < 20.0,
        "but it never capsizes: roll {} deg",
        r.to_degrees()
    );
}
