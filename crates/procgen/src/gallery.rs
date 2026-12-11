//! Every generator once with typical parameters: for the contact sheet,
//! the tests (every data value a generator asks for must exist) and the
//! timing report of `pp-procgen bench`.

use crate::cargo::{container, parcel, ContainerSize, ParcelTier};
use crate::conveyor;
use crate::infra::{apron, loading_area, platform, quay, runway, switch, taxiway, Yard};
use crate::kit::Kit;
use crate::linear::{boundary, lamp, power_line, track, Boundary};
use crate::mesh::Mesh;
use crate::nature::{cover_mesh, field, CoverPiece, Crop};
use crate::roads::{curve, junction, straight, transition, RoadClass, RoadState};
use crate::sea::SeaSurface;
use crate::site::{construction, decay, scaffold, Footprint, SiteStage};
use crate::sky::{cloud, puff, raindrop};
use crate::town::{
    ac_unit, chimney, flat_roof, gap_filler, garden_path, junction_lights, lawn, parapet, parking_bays, parking_lot, paving_joints, pond, pool, stop_line, terrace, traffic_light, park_bench, swing, slide, seesaw, sandpit, climbing_frame, playground, traffic_light_dark, turn_arrow, utility_box, veg_bed, vent, washing_line, Arrow, Bays, Chimney,
};
use crate::mesh::Place;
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
    let states = [RoadState::Construction, RoadState::Finished, RoadState::Worn(1), RoadState::Worn(2)];
    for class in RoadClass::ALL {
        for st in states {
            let k = class.key();
            add(format!("pg_road_{k}_straight_{}", state_key(st)), &|| straight(kit, seed, class, st, 16.0, 1));
        }
        add(format!("pg_road_{}_curve_finished", class.key()), &|| curve(kit, seed, class, RoadState::Finished, class.total_width(kit) * 1.5, 1));
        add(format!("pg_road_{}_cross_finished", class.key()), &|| junction(kit, seed, class, RoadState::Finished, [true; 4], 1));
        add(format!("pg_road_{}_t_worn2", class.key()), &|| junction(kit, seed, class, RoadState::Worn(2), [true, true, false, true], 2));
        add(format!("pg_road_{}_end_construction", class.key()), &|| junction(kit, seed, class, RoadState::Construction, [true, false, false, false], 3));
    }
    add("pg_road_transition_street_main".into(), &|| transition(kit, seed, RoadClass::Street, RoadClass::Main, RoadState::Finished, 12.0, 1));
    let line: [[f32; 2]; 4] = [[-6.0, -6.0], [-2.0, 0.0], [3.0, 2.0], [7.0, 6.0]];
    for kind in Boundary::ALL {
        for d in 0..=2u8 {
            add(format!("pg_boundary_{}_decay{d}", kind.key()), &|| boundary(kit, seed, kind, &line, d, 1));
        }
    }
    add("pg_power_line".into(), &|| power_line(kit, seed, &[[0.0, -40.0], [0.0, 0.0], [10.0, 40.0]], 1));
    add("pg_lamp".into(), &|| lamp(kit, seed, 1));
    // town details
    let paint_y = kit.num("road.surface_height") + kit.num("road.paint_lift");
    for a in Arrow::ALL {
        add(format!("pg_arrow_{}", a.key()), &|| turn_arrow(kit, a, paint_y));
    }
    add("pg_road_street_markings".into(), &|| {
        let class = RoadClass::Street;
        let cw = class.carriageway(kit) / 2.0;
        let mut m = straight(kit, seed, class, RoadState::Finished, 16.0, 7);
        m.extend_placed(&stop_line(kit, cw, paint_y), &Place::at([-cw / 2.0, 0.0, 7.5]));
        m.extend_placed(&turn_arrow(kit, Arrow::StraightRight, paint_y), &Place::at([-cw / 2.0, 0.0, -1.0]));
        m.extend_placed(&turn_arrow(kit, Arrow::Left, paint_y), &Place::at([cw / 2.0, 0.0, 1.0]).yaw(std::f32::consts::PI));
        m
    });
    add("pg_bays_parallel".into(), &|| {
        let mut m = straight(kit, seed, RoadClass::Main, RoadState::Finished, 16.0, 8);
        let cw = RoadClass::Main.carriageway(kit) / 2.0;
        m.extend_placed(&parking_bays(kit, Bays::Parallel, 2, paint_y), &Place::at([-cw, 0.0, -6.0]));
        m
    });
    add("pg_bays_perpendicular".into(), &|| parking_bays(kit, Bays::Perpendicular, 4, paint_y));
    add("pg_parking_lot".into(), &|| parking_lot(kit, seed, 24.0, 32.0, 0, 1));
    add("pg_parking_lot_worn".into(), &|| parking_lot(kit, seed, 24.0, 24.0, 1, 2));
    add("pg_paving".into(), &|| {
        let mut m = Mesh::new();
        m.cuboid([-4.0, 0.0, -4.0], [4.0, 0.15, 4.0], kit.color("road.sidewalk"), false);
        m.extend(&paving_joints(kit, 8.0, 8.0, 0.15 + kit.num("road.paint_lift")));
        m
    });
    add("pg_cobbles".into(), &|| crate::paving::cobbles(kit, 6.0, 8.0, false));
    add("pg_cobbles_arcs".into(), &|| crate::paving::cobbles(kit, 6.0, 8.0, true));
    add("pg_paving_slabs".into(), &|| crate::paving::slabs(kit, 6.0, 8.0));
    add("pg_paving_strip".into(), &|| crate::paving::strip(kit, 16.0));
    add("pg_tram_track".into(), &|| crate::paving::tram_track(kit, 16.0));
    add("pg_kerb_corner".into(), &|| crate::paving::kerb_corner(kit, 3.0, 6.0));
    add("pg_traffic_light".into(), &|| traffic_light(kit));
    add("pg_traffic_light_dark".into(), &|| traffic_light_dark(kit));
    add("pg_utility_box_grey".into(), &|| utility_box(kit, false));
    add("pg_utility_box_green".into(), &|| utility_box(kit, true));
    add("pg_road_street_cross_lights".into(), &|| {
        let class = RoadClass::Street;
        let mut m = junction(kit, seed, class, RoadState::Finished, [true; 4], 1);
        m.extend(&junction_lights(kit, class.carriageway(kit) / 2.0, [true; 4]));
        m
    });
    add("pg_lawn".into(), &|| lawn(kit, 8.0, 6.0));
    add("pg_garden_path".into(), &|| garden_path(kit, seed, &[[0.0, -4.0], [1.0, 0.0], [-0.5, 4.0]], 1));
    add("pg_veg_bed".into(), &|| veg_bed(kit, seed, 3.0, 1.6, 1));
    add("pg_washing_line".into(), &|| washing_line(kit, seed, 4.0, 1));
    add("pg_terrace".into(), &|| terrace(kit, 4.0, 3.0));
    add("pg_pond".into(), &|| pond(kit, seed, 2.0, 1));
    add("pg_pool".into(), &|| pool(kit, 6.0, 3.5));
    add("pg_park_bench".into(), &|| park_bench(kit));
    for (name, kind) in [("small", crate::nature::Tree::Ball(0)), ("medium", crate::nature::Tree::Ball(1)), ("large", crate::nature::Tree::Ball(2)), ("conifer", crate::nature::Tree::Conifer), ("bush", crate::nature::Tree::Bush)] {
        add(format!("pg_tree_{name}"), &|| crate::nature::tree(kit, seed, kind, 0));
    }
    add("pg_tree_grate".into(), &|| crate::town::tree_grate(kit));
    add("pg_bollard".into(), &|| crate::town::bollard(kit));
    add("pg_litter_bin".into(), &|| crate::town::litter_bin(kit));
    add("pg_postbox".into(), &|| crate::town::postbox(kit));
    add("pg_planter".into(), &|| crate::town::planter(kit, seed, 1));
    add("pg_market_stall".into(), &|| crate::town::market_stall(kit, seed, 1));
    add("pg_market_umbrella".into(), &|| crate::town::market_umbrella(kit, seed, 1));
    add("pg_fountain".into(), &|| crate::town::fountain(kit));
    add("pg_parcel_locker".into(), &|| crate::street::parcel_locker(kit, 5));
    add("pg_cafe_table".into(), &|| crate::street::cafe_table(kit));
    add("pg_cafe_table_laid".into(), &|| crate::street::cafe_table_laid(kit, seed, 1));
    add("pg_cafe_chair".into(), &|| crate::street::cafe_chair(kit));
    add("pg_a_board".into(), &|| crate::street::a_board(kit));
    add("pg_pot_plant".into(), &|| crate::street::pot_plant(kit, seed, 1));
    add("pg_bicycle".into(), &|| crate::street::bicycle(kit, seed, 1));
    add("pg_post_lantern".into(), &|| crate::street::post_lantern(kit));
    add("pg_arc_lamp".into(), &|| crate::street::arc_lamp(kit));
    add("pg_bike_rack".into(), &|| crate::street::bike_rack(kit, 4));
    add("pg_locker_module".into(), &|| crate::street::locker_module(kit, false, 0));
    add("pg_locker_console".into(), &|| crate::street::locker_module(kit, true, 0));
    add("pg_kerb_corner_inner".into(), &|| crate::street::kerb_corner_inner(kit, 1.5));
    add("pg_tram".into(), &|| crate::transit::tram(kit, None));
    add("pg_locomotive".into(), &|| crate::freight::locomotive(kit, None));
    add("pg_box_wagon".into(), &|| crate::freight::box_wagon(kit, None));
    add("pg_flat_wagon".into(), &|| crate::freight::flat_wagon(kit));
    add("pg_straddle_carrier".into(), &|| crate::freight::straddle_carrier(kit, 0.6));
    add("pg_courier_bag".into(), &|| crate::handheld::courier_bag(kit));
    add("pg_scanner".into(), &|| crate::handheld::scanner(kit));
    add("pg_cup".into(), &|| crate::handheld::cup(kit));
    add("pg_shopping_bag".into(), &|| crate::handheld::shopping_bag(kit, 0));
    add("pg_post_counter".into(), &|| crate::post::counter(kit));
    add("pg_post_shelf".into(), &|| crate::post::shelf(kit, 3, 4));
    add("pg_post_postbox".into(), &|| crate::post::postbox(kit));
    add("pg_house_mailbox".into(), &|| crate::post::house_mailbox(kit));
    add("pg_letter_tray".into(), &|| crate::post::letter_tray(kit, 0.7));
    add("pg_letter_line".into(), &|| crate::post::letter_line(kit, 2));
    add("pg_container_open".into(), &|| crate::cargo::container_open(kit, seed, ContainerSize::Ft20, None, 1, 1.0));
    add("pg_play_swing".into(), &|| swing(kit));
    add("pg_play_slide".into(), &|| slide(kit));
    add("pg_play_seesaw".into(), &|| seesaw(kit));
    add("pg_play_sandpit".into(), &|| sandpit(kit, 4.0, 3.0));
    add("pg_play_climbing_frame".into(), &|| climbing_frame(kit, 2));
    add("pg_playground".into(), &|| playground(kit, seed, 16.0, 12.0, 1));
    let facade = kit.colors("roof.chimney_plaster")[1];
    add("pg_gap_filler".into(), &|| gap_filler(kit, &[[0.0, -5.0], [1.6, 5.0], [-0.4, 5.0]], 9.0, facade));
    add("pg_ac_unit".into(), &|| ac_unit(kit));
    add("pg_vent_box".into(), &|| vent(kit, false));
    add("pg_vent_pipe".into(), &|| vent(kit, true));
    add("pg_parapet".into(), &|| parapet(kit, 10.0, 8.0, facade));
    add("pg_flat_roof".into(), &|| flat_roof(kit, seed, 16.0, 12.0, facade, 1));
    add("pg_chimney_brick".into(), &|| chimney(kit, seed, Chimney::Brick, 1.4, 1));
    add("pg_chimney_plaster".into(), &|| chimney(kit, seed, Chimney::Plaster, 1.2, 2));
    add("pg_track".into(), &|| track(kit, seed, &[[0.0, -12.0], [0.0, 0.0], [3.0, 12.0]], 0, 1));
    add("pg_track_decay2".into(), &|| track(kit, seed, &[[0.0, -12.0], [0.0, 12.0]], 2, 2));
    for crop in Crop::ALL {
        for g in [0u8, 3] {
            add(format!("pg_field_{}_g{g}", crop.key()), &|| field(kit, seed, crop, 16.0, 12.0, g, 1));
        }
    }
    for piece in CoverPiece::ALL {
        if let Some(m) = cover_mesh(kit, seed, piece, 0) {
            add(format!("pg_cover_{}", piece.key()), &|| m.clone());
        }
    }
    add("pg_river".into(), &|| river(kit, &[[0.0, -30.0], [6.0, 0.0], [0.0, 30.0]], 14.0));
    for (span, kind) in [(16.0, "beam"), (30.0, "arch"), (60.0, "truss")] {
        add(format!("pg_bridge_{kind}"), &|| bridge(kit, seed, RoadClass::Street, span, 1));
    }
    add("pg_bridge_rail".into(), &|| rail_bridge(kit, seed, 24.0, 1));
    let house = Footprint { w: 10.0, d: 8.0, h: 7.0 };
    let tower = Footprint { w: 16.0, d: 16.0, h: 24.0 };
    add("pg_site_foundation".into(), &|| construction(kit, seed, house, SiteStage::Foundation, 0.6, 1));
    add("pg_site_shell_house".into(), &|| construction(kit, seed, house, SiteStage::Shell, 0.6, 1));
    add("pg_site_shell_tower".into(), &|| construction(kit, seed, tower, SiteStage::Shell, 0.5, 1));
    add("pg_site_repair_scaffold".into(), &|| scaffold(kit, seed, house, 1));
    for l in 1..=2u8 {
        add(format!("pg_decay{l}"), &|| decay(kit, seed, house, l, 1));
    }
    for tier in ParcelTier::ALL {
        add(format!("pg_parcel_{}", tier.key()), &|| parcel(kit, seed, tier, 0));
    }
    for size in [ContainerSize::Ft20, ContainerSize::Ft40] {
        add(format!("pg_container_{}", size.key()), &|| container(kit, seed, size, None, 1));
    }
    add("pg_yard_truck".into(), &|| loading_area(kit, seed, Yard::Truck, 4, 3, 1));
    add("pg_yard_container".into(), &|| loading_area(kit, seed, Yard::Container, 4, 4, 1));
    add("pg_quay".into(), &|| quay(kit, seed, 4, 1));
    add("pg_switch_right".into(), &|| switch(kit, seed, true, 1));
    add("pg_platform".into(), &|| platform(kit, seed, 6, true, 1));
    add("pg_runway".into(), &|| runway(kit, seed, 60, 6, 1));
    add("pg_taxiway".into(), &|| taxiway(kit, &[[0.0, -40.0], [0.0, 0.0], [30.0, 30.0]]));
    add("pg_apron".into(), &|| apron(kit, seed, 8, 6, 1));
    // sorting-centre conveyors (moving parts at rest; telescope half out)
    add("pg_conv_straight_3".into(), &|| conveyor::straight(kit, 3, 0).assembled());
    add("pg_conv_slope_up1".into(), &|| conveyor::slope(kit, conveyor::slope_min_cells(kit, 1), 0, 1).assembled());
    add("pg_conv_curve_left".into(), &|| conveyor::curve(kit, 0, true).assembled());
    add("pg_conv_curve_right".into(), &|| conveyor::curve(kit, 0, false).assembled());
    add("pg_conv_diverter_left".into(), &|| conveyor::diverter(kit, 0, true).assembled());
    add("pg_conv_sorter_l1".into(), &|| conveyor::sorter(kit, 6, 1, false).assembled());
    add("pg_conv_spiral_down1".into(), &|| conveyor::spiral(kit, 1, 0).assembled());
    add("pg_conv_telescope_in".into(), &|| conveyor::telescope(kit).assembled());
    add("pg_conv_telescope_out".into(), &|| conveyor::telescope_at(kit, 0.6));
    add("pg_conv_walkway_l1".into(), &|| conveyor::walkway(kit, 4, 1).assembled());
    add("pg_conv_stairs_l1".into(), &|| conveyor::stairs(kit, 1).assembled());
    add("pg_conv_cleat".into(), &|| conveyor::cleat(kit));
    add("pg_conv_cabinet".into(), &|| conveyor::cabinet(kit).assembled());
    add("pg_conv_roll_cage".into(), &|| conveyor::roll_cage(kit).assembled());
    add("pg_conv_scene".into(), &|| {
        // dock -> belt -> diverter -> slope -> high belt with chutes, walkway and stairs
        use std::f32::consts::{FRAC_PI_2, PI};
        let mut m = Mesh::new();
        let put = |m: &mut Mesh, part: &Mesh, at: [f32; 3], yaw: f32| m.extend_placed(part, &Place::at(at).yaw(yaw));
        put(&mut m, &conveyor::telescope_at(kit, 0.5), [0.0, 0.0, -2.0], PI);
        put(&mut m, &conveyor::straight(kit, 3, 0).assembled(), [0.0, 0.0, 1.5], 0.0);
        put(&mut m, &conveyor::diverter(kit, 0, true).assembled(), [0.0, 0.0, 3.5], 0.0);
        put(&mut m, &conveyor::straight(kit, 2, 0).assembled(), [1.5, 0.0, 3.5], FRAC_PI_2);
        put(&mut m, &conveyor::slope(kit, 7, 0, 1).assembled(), [0.0, 0.0, 7.5], 0.0);
        put(&mut m, &conveyor::sorter(kit, 6, 1, false).assembled(), [0.0, 0.0, 14.0], 0.0);
        put(&mut m, &conveyor::walkway(kit, 6, 1).assembled(), [1.5, 0.0, 14.0], 0.0);
        let stairs = conveyor::stairs(kit, 1);
        let run = stairs.mesh.sockets.iter().find(|s| s.name == "socket_top").map_or(0.0, |s| s.pos[2]);
        put(&mut m, &stairs.assembled(), [1.5, 0.0, 11.0 - run], 0.0);
        m
    });
    // countries: one flag per country (lead biome = country number here), border pieces
    for c in 0..6u8 {
        let d = crate::border::flag_design(kit, seed, c, c, usize::from(c));
        add(format!("pg_flag_country{c}"), &|| crate::border::flag_pole(kit, &d, 0.6, 1.0));
    }
    let (ca, cb) = (crate::border::country_color(kit, 0), crate::border::country_color(kit, 1));
    add("pg_border_stone".into(), &|| crate::border::border_stone(kit, ca, cb));
    add("pg_border_gate_closed".into(), &|| crate::border::boom_gate(kit, 4.0, 0.0));
    add("pg_border_gate_open".into(), &|| crate::border::boom_gate(kit, 4.0, 1.0));
    add("pg_border_sign".into(), &|| crate::border::crossing_sign(kit, ca));
    add("pg_cloud".into(), &|| cloud(kit, seed, false, 1));
    add("pg_cloud_storm".into(), &|| cloud(kit, seed, true, 2));
    add("pg_smoke_puff".into(), &|| puff(kit, seed, false));
    add("pg_raindrop".into(), &|| raindrop(kit));
    for bft in [2u8, 6, 10] {
        add(format!("pg_sea_bft{bft}"), &|| {
            let mut ocean = crate::sea::Ocean::with_size(kit, seed, 1, 64);
            ocean.set_wind(bft, 0.4, 0.0);
            ocean.finish_change();
            ocean.update(3.0);
            let mut s = SeaSurface::new(kit, 120.0, 40);
            s.update(&ocean, [0.0, 0.0]);
            s.mesh
        });
    }
    // houses: one per use and wealth, detached and inside a row, and whole rows
    {
        use crate::building::{house, row, Lot, Use};
        let uses = [(Use::Home, "home"), (Use::HomeShop, "homeshop"), (Use::Shop, "shop")];
        let mut key = 100;
        for (usage, name) in uses {
            for wealth in 0..3u8 {
                let wk = ["poor", "mid", "rich"][usize::from(wealth)];
                let w = [6.0, 8.0, 10.0][usize::from(wealth)];
                key += 1;
                add(format!("pg_house_{name}_{wk}_row"), &|| house(kit, seed, &Lot::new(w, 12.0, usage, wealth, key).attached()));
                key += 1;
                add(format!("pg_house_{name}_{wk}_free"), &|| house(kit, seed, &Lot::new(w + 2.0, 10.0, usage, wealth, key)));
            }
        }
        for (usage, name) in uses {
            key += 1;
            add(format!("pg_house_{name}_corner"), &|| house(kit, seed, &Lot::new(12.0, 12.0, usage, 1, key).corner(true)));
        }
        for (i, (w, d)) in [(2.5, 2.0), (3.5, 2.5), (4.0, 3.0)].into_iter().enumerate() {
            add(format!("pg_shed_{i}"), &|| crate::building::shed(kit, seed, w, d, 40 + i as u64));
        }
        for (r, wealth) in [(0u64, 0u8), (1, 1), (2, 2)] {
            add(format!("pg_houserow_{}", ["poor", "mid", "rich"][usize::from(wealth)]), &|| {
                let lots: Vec<Lot> = (0..8u64)
                    .map(|i| {
                        let k = 1000 + r * 100 + i;
                        let usage = if crate::rng::mix(seed ^ k).is_multiple_of(3) { Use::HomeShop } else { Use::Home };
                        Lot::new(6.0 + (crate::rng::mix(k) % 4) as f32 * 2.0, 12.0, usage, wealth, k)
                    })
                    .collect();
                row(kit, seed, &lots)
            });
        }
    }
    // modular house kit: every module as its placeholder, houses and rows
    {
        use crate::modkit::{assemble, placeholder, plan, row, GroundUse, KitLot, Module};
        let uses = [(GroundUse::Home, "home"), (GroundUse::Shop, "shop"), (GroundUse::Kiosk, "kiosk"), (GroundUse::Workshop, "workshop")];
        let tint = plan(kit, seed, &KitLot::new(4, 5, 2, GroundUse::Home, 1)).tint;
        for module in Module::ALL {
            add(format!("pg_kit_{}", format!("{module:?}").to_lowercase()), &|| placeholder(kit, module, &tint));
        }
        for (i, (ground, name)) in uses.into_iter().enumerate() {
            let lot = KitLot::new(3 + i as u16, 5, 2 + (i % 3) as u8, ground, 700 + i as u64).open(true, true);
            add(format!("pg_kithouse_{name}"), &|| assemble(kit, &plan(kit, seed, &lot)));
        }
        for r in 0..6u64 {
            add(format!("pg_kitrow_{r}"), &|| {
                let lots: Vec<KitLot> = (0..3u64)
                    .map(|i| {
                        let k = 800 + r * 50 + i;
                        let x = crate::rng::mix(seed ^ k);
                        let ground = [GroundUse::Home, GroundUse::Home, GroundUse::Shop, GroundUse::Kiosk, GroundUse::Workshop][(x % 5) as usize];
                        KitLot::new(3 + ((x >> 8) % 4) as u16, 6, 2 + ((x >> 16) % 3) as u8, ground, k)
                    })
                    .collect();
                row(kit, seed, &lots)
            });
        }
    }
    // halls for trade and industry: every trade small, medium and large
    {
        use crate::industry::{hall, pallet, trolley_shelter, Hall, Side, Trade};
        let trades = [(Trade::Workshop, "workshop"), (Trade::Warehouse, "warehouse"), (Trade::Factory, "factory"), (Trade::Market, "market")];
        let sizes = [("small", 12.0, 16.0), ("mid", 30.0, 24.0), ("large", 70.0, 50.0)];
        let mut key = 300;
        for (trade, name) in trades {
            for (size, w, d) in sizes {
                key += 1;
                let yard = if key % 3 == 0 { Side::Left } else { Side::Right };
                add(format!("pg_hall_{name}_{size}"), &|| hall(kit, seed, &Hall::new(w, d, trade, key).yard(yard)));
            }
        }
        for i in 0..3u64 {
            add(format!("pg_pallet_{i}"), &|| pallet(kit, seed, i + 1));
        }
        add("pg_trolley_shelter".into(), &|| trolley_shelter(kit));
    }
    // the furniture of trade and industrial estates
    {
        use crate::estate::*;
        add("pg_estate_fence".into(), &|| mesh_fence(kit, &[[-6.0, 0.0], [0.0, 0.0], [4.0, 3.0]]));
        add("pg_estate_sliding_gate".into(), &|| sliding_gate(kit, 6.0));
        add("pg_estate_barrier".into(), &|| barrier(kit, 5.0, 0.0));
        add("pg_estate_gatehouse".into(), &|| gatehouse(kit, seed, 1));
        add("pg_estate_sign".into(), &|| company_sign(kit, seed, 1));
        for i in 0..3u64 {
            add(format!("pg_estate_semi_{i}"), &|| semi_truck(kit, seed, i));
        }
        add("pg_estate_trailer".into(), &|| trailer(kit, seed, 1));
        add("pg_container_chassis".into(), &|| container_chassis(kit));
        add("pg_estate_box_truck".into(), &|| box_truck(kit, seed, 1, kit.num("estate.box_truck_len")));
        add("pg_estate_van".into(), &|| box_truck(kit, seed, 2, kit.num("estate.van_len")));
        add("pg_estate_cage_box".into(), &|| cage_box(kit, seed, 1, 2));
        add("pg_estate_compactor".into(), &|| compactor(kit, seed, 1));
        add("pg_estate_skip".into(), &|| skip(kit, seed, 1));
        add("pg_estate_silo".into(), &|| silo(kit, seed, 1));
        add("pg_estate_solar".into(), &|| solar_rows(kit, 12.0, 8.0));
        add("pg_estate_roof_fan".into(), &|| roof_fan(kit));
        add("pg_estate_yard".into(), &|| {
            let plan = YardPlan { x0: -20.0, x1: 20.0, depth: 34.0, docks: vec![(-12.0, 2.4), (-7.5, 2.4), (-3.0, 2.4)], gates: vec![(5.0, 4.0)], factory: true, busy: 0.8, key: 7, ..Default::default() };
            yard(kit, seed, &plan).mesh
        });
    }
    crate::chainkit::gallery(kit, |id, f| add(id, f));
    out
}
