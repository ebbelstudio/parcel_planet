//! Every generator once with typical parameters: for the contact sheet,
//! the tests (every data value a generator asks for must exist) and the
//! timing report of `pp-procgen bench`.

use crate::cargo::{ContainerSize, ParcelTier, container, parcel};
use crate::infra::{Yard, apron, loading_area, platform, quay, runway, switch, taxiway};
use crate::kit::Kit;
use crate::linear::{Boundary, boundary, lamp, power_line, track};
use crate::mesh::Mesh;
use crate::nature::{CoverPiece, Crop, cover_mesh, field};
use crate::roads::{RoadClass, RoadState, curve, junction, straight, transition};
use crate::sea::SeaSurface;
use crate::site::{Footprint, SiteStage, construction, decay, scaffold};
use crate::sky::{cloud, puff, raindrop};
use crate::water::{bridge, rail_bridge, river};

/// One gallery piece: id (used as file name) and mesh.
pub struct Piece {
    pub id: String,
    pub mesh: Mesh,
}

fn state_key(s: RoadState) -> String {
    match s {
        RoadState::Construction => "construction".into(),
        RoadState::Finished => "finished".into(),
        RoadState::Worn(l) => format!("worn{l}"),
    }
}

/// All gallery pieces for world seed `seed`. `filter` keeps ids that
/// contain it (empty keeps all).
pub fn pieces(kit: &Kit, seed: u64, filter: &str) -> Vec<Piece> {
    let mut out: Vec<Piece> = Vec::new();
    let mut add = |id: String, f: &dyn Fn() -> Mesh| {
        if filter.is_empty() || id.contains(filter) {
            out.push(Piece { mesh: f(), id });
        }
    };
    let states = [
        RoadState::Construction,
        RoadState::Finished,
        RoadState::Worn(1),
        RoadState::Worn(2),
    ];
    for class in RoadClass::ALL {
        for st in states {
            let k = class.key();
            add(format!("pg_road_{k}_straight_{}", state_key(st)), &|| {
                straight(kit, seed, class, st, 16.0, 1)
            });
        }
        add(format!("pg_road_{}_curve_finished", class.key()), &|| {
            curve(
                kit,
                seed,
                class,
                RoadState::Finished,
                class.total_width(kit) * 1.5,
                1,
            )
        });
        add(format!("pg_road_{}_cross_finished", class.key()), &|| {
            junction(kit, seed, class, RoadState::Finished, [true; 4], 1)
        });
        add(format!("pg_road_{}_t_worn2", class.key()), &|| {
            junction(
                kit,
                seed,
                class,
                RoadState::Worn(2),
                [true, true, false, true],
                2,
            )
        });
        add(format!("pg_road_{}_end_construction", class.key()), &|| {
            junction(
                kit,
                seed,
                class,
                RoadState::Construction,
                [true, false, false, false],
                3,
            )
        });
    }
    add("pg_road_transition_street_main".into(), &|| {
        transition(
            kit,
            seed,
            RoadClass::Street,
            RoadClass::Main,
            RoadState::Finished,
            12.0,
            1,
        )
    });
    let line: [[f32; 2]; 4] = [[-6.0, -6.0], [-2.0, 0.0], [3.0, 2.0], [7.0, 6.0]];
    for kind in Boundary::ALL {
        for d in 0..=2u8 {
            add(format!("pg_boundary_{}_decay{d}", kind.key()), &|| {
                boundary(kit, seed, kind, &line, d, 1)
            });
        }
    }
    add("pg_power_line".into(), &|| {
        power_line(kit, seed, &[[0.0, -40.0], [0.0, 0.0], [10.0, 40.0]], 1)
    });
    add("pg_lamp".into(), &|| lamp(kit, seed, 1));
    add("pg_track".into(), &|| {
        track(kit, seed, &[[0.0, -12.0], [0.0, 0.0], [3.0, 12.0]], 0, 1)
    });
    add("pg_track_decay2".into(), &|| {
        track(kit, seed, &[[0.0, -12.0], [0.0, 12.0]], 2, 2)
    });
    for crop in Crop::ALL {
        for g in [0u8, 3] {
            add(format!("pg_field_{}_g{g}", crop.key()), &|| {
                field(kit, seed, crop, 16.0, 12.0, g, 1)
            });
        }
    }
    for piece in CoverPiece::ALL {
        if let Some(m) = cover_mesh(kit, seed, piece, 0) {
            add(format!("pg_cover_{}", piece.key()), &|| m.clone());
        }
    }
    add("pg_river".into(), &|| {
        river(kit, &[[0.0, -30.0], [6.0, 0.0], [0.0, 30.0]], 14.0)
    });
    for (span, kind) in [(16.0, "beam"), (30.0, "arch"), (60.0, "truss")] {
        add(format!("pg_bridge_{kind}"), &|| {
            bridge(kit, seed, RoadClass::Street, span, 1)
        });
    }
    add("pg_bridge_rail".into(), &|| rail_bridge(kit, seed, 24.0, 1));
    let house = Footprint {
        w: 10.0,
        d: 8.0,
        h: 7.0,
    };
    let tower = Footprint {
        w: 16.0,
        d: 16.0,
        h: 24.0,
    };
    add("pg_site_foundation".into(), &|| {
        construction(kit, seed, house, SiteStage::Foundation, 0.6, 1)
    });
    add("pg_site_shell_house".into(), &|| {
        construction(kit, seed, house, SiteStage::Shell, 0.6, 1)
    });
    add("pg_site_shell_tower".into(), &|| {
        construction(kit, seed, tower, SiteStage::Shell, 0.5, 1)
    });
    add("pg_site_repair_scaffold".into(), &|| {
        scaffold(kit, seed, house, 1)
    });
    for l in 1..=2u8 {
        add(format!("pg_decay{l}"), &|| decay(kit, seed, house, l, 1));
    }
    for tier in ParcelTier::ALL {
        add(format!("pg_parcel_{}", tier.key()), &|| {
            parcel(kit, seed, tier, 0)
        });
    }
    for size in [ContainerSize::Ft20, ContainerSize::Ft40] {
        add(format!("pg_container_{}", size.key()), &|| {
            container(kit, seed, size, None, 1)
        });
    }
    add("pg_yard_truck".into(), &|| {
        loading_area(kit, seed, Yard::Truck, 4, 3, 1)
    });
    add("pg_yard_container".into(), &|| {
        loading_area(kit, seed, Yard::Container, 4, 4, 1)
    });
    add("pg_quay".into(), &|| quay(kit, seed, 4, 1));
    add("pg_switch_right".into(), &|| switch(kit, seed, true, 1));
    add("pg_platform".into(), &|| platform(kit, seed, 6, true, 1));
    add("pg_runway".into(), &|| runway(kit, seed, 60, 6, 1));
    add("pg_taxiway".into(), &|| {
        taxiway(kit, &[[0.0, -40.0], [0.0, 0.0], [30.0, 30.0]])
    });
    add("pg_apron".into(), &|| apron(kit, seed, 8, 6, 1));
    add("pg_cloud".into(), &|| cloud(kit, seed, false, 1));
    add("pg_cloud_storm".into(), &|| cloud(kit, seed, true, 2));
    add("pg_smoke_puff".into(), &|| puff(kit, seed, false));
    add("pg_raindrop".into(), &|| raindrop(kit));
    for bft in [2u8, 6, 10] {
        add(format!("pg_sea_bft{bft}"), &|| {
            let sea = crate::sea::SeaState::from_beaufort(kit, seed, bft, 0.4, 1);
            let mut s = SeaSurface::new(kit, 120.0, 40);
            s.update(&sea, [0.0, 0.0], 3.0);
            s.mesh
        });
    }
    out
}
