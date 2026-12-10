//! `pp-procgen`: procedural world elements without a window.
//!
//! - `gallery <dir> [--seed=N] [--filter=text]` writes every gallery piece as
//!   `<id>.glb` plus `report.json` (triangles, size, generation time).
//! - `houses <dir> [--seed=N]` writes the reference houses of
//!   `assets/pipeline/houses/` as `<id>.glb` and `<id>_far.glb` (far view).
//! - `bench [--seed=N]` prints generation times of all pieces, slowest first.
//! - `ships [--seed=N]` prints heave, pitch and roll ranges of three hulls in
//!   calm, rough and storm seas (one simulated minute each).

use procgen::gallery::pieces;
use procgen::sea::{Hull, Ocean, ShipBody};
use procgen::Kit;
use serde_json::json;
use std::time::Instant;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().find_map(|a| a.strip_prefix(&format!("--{name}=")).map(str::to_string))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    procgen::kit::set_default_root(content::repo_root());
    let kit = match Kit::load_default() {
        Ok(k) => k,
        Err(e) => {
            eprintln!("pp-procgen: {e}");
            std::process::exit(2);
        }
    };
    let seed = arg(&args, "seed").and_then(|s| s.parse().ok()).unwrap_or(1);
    let filter = arg(&args, "filter").unwrap_or_default();
    match args.first().map(String::as_str) {
        Some("gallery") => {
            let Some(dir) = args.get(1).filter(|a| !a.starts_with("--")) else {
                eprintln!("usage: pp-procgen gallery <dir> [--seed=N] [--filter=text]");
                std::process::exit(2);
            };
            std::fs::create_dir_all(dir).expect("create output folder");
            let t0 = Instant::now();
            let list = pieces(&kit, seed, &filter);
            let gen_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let mut report = Vec::new();
            for p in &list {
                let bytes = procgen::glb::to_glb_patterned(&p.mesh, &kit, &p.id);
                std::fs::write(format!("{dir}/{}.glb", p.id), bytes).expect("write glb");
                let b = p.mesh.bounds().map(|b| b.size()).unwrap_or([0.0; 3]);
                report.push(json!({"id": p.id, "triangles": p.mesh.triangle_count(), "size_m": b, "sockets": p.mesh.sockets.iter().map(|s| &s.name).collect::<Vec<_>>()}));
            }
            let out = json!({"seed": seed, "pieces": report, "generation_ms_total": gen_ms});
            std::fs::write(format!("{dir}/report.json"), serde_json::to_string_pretty(&out).unwrap_or_default()).expect("write report");
            println!("{} pieces in {dir} ({gen_ms:.1} ms)", list.len());
        }
        Some("houses") => {
            let Some(dir) = args.get(1).filter(|a| !a.starts_with("--")) else {
                eprintln!("usage: pp-procgen houses <dir> [--seed=N]");
                std::process::exit(2);
            };
            std::fs::create_dir_all(dir).expect("create output folder");
            for (id, spec) in procgen::building::templates(&content::repo_root()) {
                // the footprint, for scenes that stand houses wall to wall
                std::fs::write(format!("{dir}/{id}.json"), format!("{{\"w\": {}, \"d\": {}}}", spec.w, spec.d)).expect("write footprint");
                let design = procgen::building::Design::of_spec(spec, procgen::building::Use::HomeShop, 1);
                let full = procgen::building::build(&kit, seed, &design);
                let far = procgen::building::build(&kit, seed, &design.simplified());
                std::fs::write(format!("{dir}/{id}.glb"), procgen::glb::to_glb_patterned(&full, &kit, &id)).expect("write glb");
                std::fs::write(format!("{dir}/{id}_far.glb"), procgen::glb::to_glb(&far, &kit.palette, &format!("{id}_far"))).expect("write glb");
                let b = full.bounds().map(|b| b.size()).unwrap_or([0.0; 3]);
                println!("{id}: {} triangles, far {} triangles, {:.2} x {:.2} x {:.2} m", full.triangle_count(), far.triangle_count(), b[0], b[1], b[2]);
            }
        }
        Some("props") => {
            // street props as the client builds them (crates/client/src/world/code_models.rs),
            // for scenes rendered outside the game (tools/procgen-sheet/street_scene.py)
            let Some(dir) = args.get(1).filter(|a| !a.starts_with("--")) else {
                eprintln!("usage: pp-procgen props <dir> [--seed=N]");
                std::process::exit(2);
            };
            std::fs::create_dir_all(dir).expect("create output folder");
            use procgen::nature::Tree;
            let mut props: Vec<(String, procgen::Mesh)> = vec![
                ("bench".into(), procgen::town::park_bench(&kit)),
                ("litter_bin".into(), procgen::town::litter_bin(&kit)),
                ("bollard".into(), procgen::town::bollard(&kit)),
                ("postbox".into(), procgen::town::postbox(&kit)),
                ("tree_grate".into(), procgen::town::tree_grate(&kit)),
                ("parcel_locker".into(), procgen::street::parcel_locker(&kit, 5)),
                ("cafe_table".into(), procgen::street::cafe_table(&kit)),
                ("cafe_table_laid_0".into(), procgen::street::cafe_table_laid(&kit, seed, 0)),
                ("cafe_table_laid_1".into(), procgen::street::cafe_table_laid(&kit, seed, 1)),
                ("bike_rack".into(), procgen::street::bike_rack(&kit, 3)),
                ("cafe_chair".into(), procgen::street::cafe_chair(&kit)),
                ("a_board".into(), procgen::street::a_board(&kit)),
                ("post_lantern".into(), procgen::street::post_lantern(&kit)),
                ("arc_lamp".into(), procgen::street::arc_lamp(&kit)),
                ("lamp".into(), procgen::linear::lamp(&kit, seed, 1)),
                ("track".into(), procgen::linear::track(&kit, seed, &[[-40.0, 0.0], [40.0, 0.0]], 0, 1)),
            ];
            // paving pieces to tile streets with: cobbles and slabs 10 m and
            // 8 m square, rails, kerb corner, zebra crossing over 8 m
            // cobbles_<w>x<d in dm>_<k>, slabs_<w>x<d in dm> (top at 0.15), kerb_10
            // cobbles_<w>x<d in dm> (rows along x) and cobbles_arcs_<w>x<d in dm>:
            // one patterned face each (pattern.cobble_rows / cobble_arcs)
            for (w, d) in [(10.0_f32, 10.0_f32), (10.0, 3.0), (10.0, 1.5)] {
                props.push((format!("cobbles_{w}x{}", (d * 10.0).round()), procgen::paving::cobbles(&kit, w, d, false)));
                props.push((format!("cobbles_arcs_{w}x{}", (d * 10.0).round()), procgen::paving::cobbles(&kit, w, d, true)));
            }
            for (w, d) in [(10.0_f32, 6.2_f32), (10.0, 6.0)] {
                let mut m = procgen::Mesh::new();
                m.cuboid([-w / 2.0, 0.0, -d / 2.0], [w / 2.0, 0.15, d / 2.0], kit.color("road.sidewalk"), false);
                m.extend_placed(&procgen::town::paving_joints(&kit, w, d, 0.15 + kit.num("road.paint_lift")), &procgen::mesh::Place::at([0.0, 0.0, 0.0]));
                props.push((format!("slabs_{w}x{}", (d * 10.0).round()), m));
            }
            props.push(("kerb_10".into(), {
                let mut m = procgen::Mesh::new();
                let cw = kit.num("road.curb_width") / 2.0;
                m.cuboid([-5.0, 0.0, -cw], [5.0, kit.num("road.curb_height"), cw], kit.color("road.curb"), false);
                m
            }));
            props.push(("paving_strip_10".into(), procgen::paving::strip(&kit, 10.0)));
            props.push(("tram_track_10".into(), procgen::paving::tram_track(&kit, 10.0)));
            props.push(("kerb_corner".into(), procgen::paving::kerb_corner(&kit, 3.0, 6.0)));
            // the wide kerb arc of an old junction (referenzen/stadtbild/05: about
            // 8 m) and cobbles in rings round it out to 18 m
            props.push(("kerb_corner_8".into(), procgen::paving::kerb_corner(&kit, 8.0, 9.0)));
            props.push(("cobble_ring_8".into(), procgen::paving_ring::cobble_ring(&kit, 8.0, 18.0, procgen::pattern::Pattern::CobbleRows, kit.color("paving.cobble"))));
            // cobbles in the plain and the large pattern, on the cobble colour
            // and on other ground colours (cobbles_<kind>_<colour>_<w>x<d dm>,
            // cobble_ring_8_<kind>_<colour>), to set them side by side against
            // the reference
            use procgen::pattern::Pattern;
            for (kind, pattern) in [("rows", Pattern::CobbleRows), ("large", Pattern::CobbleRowsLarge)] {
                for colour in ["concrete", "pavement_warm", "light", "snow"] {
                    let col = kit.palette.index(colour).expect("palette colour");
                    props.push((format!("cobble_ring_8_{kind}_{colour}"), procgen::paving_ring::cobble_ring(&kit, 8.0, 18.0, pattern, col)));
                    for (w, d) in [(10.0_f32, 1.5_f32), (10.0, 3.0), (10.0, 10.0)] {
                        props.push((format!("cobbles_{kind}_{colour}_{w}x{}", (d * 10.0).round()), procgen::paving_ring::cobbles(w, d, pattern, col)));
                    }
                }
            }
            // a short kerb for the ends of a parking bay
            props.push(("kerb_3".into(), {
                let mut m = procgen::Mesh::new();
                let cw = kit.num("road.curb_width") / 2.0;
                m.cuboid([-1.5, 0.0, -cw], [1.5, kit.num("road.curb_height"), cw], kit.color("road.curb"), false);
                m
            }));
            // the dark gutter at the foot of the kerb, straight and round the arc
            props.push(("gutter_ring_8".into(), procgen::paving_ring::gutter_ring(&kit, 8.0)));
            props.push(("gutter_10".into(), {
                let mut m = procgen::Mesh::new();
                let w = kit.num("road.gutter_width");
                m.quad([-5.0, 0.0, 0.0], [-5.0, 0.0, w], [5.0, 0.0, w], [5.0, 0.0, 0.0], kit.color("road.gutter"));
                m
            }));
            props.push(("crosswalk_8".into(), procgen::town::crosswalk(&kit, 8.0, kit.num("road.paint_lift"))));
            for v in 0..5 {
                props.push((format!("bicycle_{v}"), procgen::street::bicycle(&kit, seed, v)));
            }
            for v in 0..3 {
                props.push((format!("pot_plant_{v}"), procgen::street::pot_plant(&kit, seed, v)));
                props.push((format!("planter_{v}"), procgen::town::planter(&kit, seed, v)));
                props.push((format!("tree_small_{v}"), procgen::nature::tree(&kit, seed, Tree::Ball(0), v)));
                props.push((format!("tree_medium_{v}"), procgen::nature::tree(&kit, seed, Tree::Ball(1), v)));
            }
            for (id, m) in &props {
                std::fs::write(format!("{dir}/{id}.glb"), procgen::glb::to_glb_patterned(m, &kit, id)).expect("write glb");
            }
            println!("{} props in {dir}", props.len());
        }
        Some("bench") => {
            let mut times: Vec<(String, f64, usize)> = Vec::new();
            for p in pieces(&kit, seed, &filter) {
                let id = p.id.clone();
                let t0 = Instant::now();
                let n = 20;
                let mut tris = 0;
                for _ in 0..n {
                    tris = pieces(&kit, seed, &id).iter().find(|q| q.id == id).map_or(0, |q| q.mesh.triangle_count());
                }
                times.push((id, t0.elapsed().as_secs_f64() * 1000.0 / f64::from(n), tris));
            }
            times.sort_by(|a, b| b.1.total_cmp(&a.1));
            let total: f64 = times.iter().map(|t| t.1).sum();
            println!("{:<40} {:>9} {:>9}", "piece", "ms", "tris");
            for (id, ms, tris) in &times {
                println!("{id:<40} {ms:>9.3} {tris:>9}");
            }
            println!("total {total:.1} ms for {} pieces", times.len());
        }
        Some("sea") => {
            // wave statistics per wind force: height, slope, share of white caps
            let mut ocean = Ocean::new(&kit, seed, 1);
            println!(
                "{:>4} {:>7} {:>7} {:>8} {:>8} {:>8} {:>8}",
                "bft", "Hs m", "Tp s", "top m", "slope", "J min", "foam %"
            );
            for bft in 0..=12u8 {
                ocean.set_wind(bft, 0.6, 0.0);
                ocean.finish_change();
                ocean.update(17.0);
                let (mut slope, mut jmin, mut foam, mut n) = (0.0f32, f32::MAX, 0usize, 0usize);
                for c in &ocean.cascades {
                    for g in &c.grad {
                        slope = slope.max((g[0] * g[0] + g[1] * g[1]).sqrt());
                    }
                }
                for i in 0..200 {
                    for j in 0..200 {
                        let g = ocean.grad(i as f32 * 3.7, j as f32 * 4.1);
                        jmin = jmin.min(g[2]);
                        foam += usize::from(g[2] < procgen::sea::foam_below(&kit));
                        n += 1;
                    }
                }
                println!(
                    "{bft:>4} {:>7.2} {:>7.2} {:>8.2} {:>8.2} {:>8.2} {:>8.2}",
                    ocean.hs,
                    ocean.peak_period,
                    ocean.top,
                    slope,
                    jmin,
                    100.0 * foam as f32 / n as f32
                );
            }
        }
        Some("ships") => {
            // stylised ship sizes of the city view (world-style.ron)
            let hulls = [
                (
                    "fishing boat 12 m",
                    Hull {
                        length: 12.0,
                        beam: 4.6,
                        draft: 0.7,
                    },
                ),
                (
                    "feeder 19 m",
                    Hull {
                        length: 19.4,
                        beam: 7.5,
                        draft: 1.0,
                    },
                ),
                (
                    "container ship 31 m",
                    Hull {
                        length: 31.3,
                        beam: 12.0,
                        draft: 1.4,
                    },
                ),
            ];
            println!(
                "{:<22} {:>4} {:>7} {:>10} {:>10} {:>10}",
                "hull", "bft", "Hs m", "heave m", "pitch deg", "roll deg"
            );
            let mut ocean = Ocean::new(&kit, seed, 1);
            let t0 = std::time::Instant::now();
            let mut updates = 0u32;
            for bft in [2u8, 6, 10] {
                ocean.set_wind(bft, 0.6, 0.0);
                ocean.finish_change();
                for (name, hull) in hulls {
                    let mut ship = ShipBody::new(&kit, hull);
                    let (mut h, mut p, mut r) = (0.0f32, 0.0f32, 0.0f32);
                    let dt = 1.0 / 30.0;
                    for i in 1..=(120 * 30) {
                        let t = i as f32 * dt;
                        ocean.update(t);
                        updates += 1;
                        ship.step(&ocean, [0.0, 0.0], 0.3, 1.0, dt);
                        if t > 30.0 {
                            h = h.max(ship.motion.heave.abs());
                            p = p.max(ship.motion.pitch.abs());
                            r = r.max(ship.motion.roll.abs());
                        }
                    }
                    println!(
                        "{name:<22} {bft:>4} {:>7.2} {h:>10.2} {:>10.2} {:>10.2}",
                        ocean.hs,
                        p.to_degrees(),
                        r.to_degrees()
                    );
                }
            }
            println!(
                "ocean update: {:.2} ms",
                t0.elapsed().as_secs_f64() * 1000.0 / f64::from(updates)
            );
        }
        _ => {
            eprintln!(
                "usage: pp-procgen gallery <dir> | bench | sea | ships  [--seed=N] [--filter=text]"
            );
            std::process::exit(2);
        }
    }
}
