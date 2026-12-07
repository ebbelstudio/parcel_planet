//! `pp-procgen`: procedural world elements without a window.
//!
//! - `gallery <dir> [--seed=N] [--filter=text]` writes every gallery piece as
//!   `<id>.glb` plus `report.json` (triangles, size, generation time).
//! - `bench [--seed=N]` prints generation times of all pieces, slowest first.
//! - `ships [--seed=N]` prints heave, pitch and roll ranges of three hulls in
//!   calm, rough and storm seas (one simulated minute each).

use procgen::Kit;
use procgen::gallery::pieces;
use procgen::sea::{Hull, HullResponse, SeaState, ShipMotion};
use serde_json::json;
use std::time::Instant;

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .find_map(|a| a.strip_prefix(&format!("--{name}=")).map(str::to_string))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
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
                let bytes = procgen::glb::to_glb(&p.mesh, &kit.palette, &p.id);
                std::fs::write(format!("{dir}/{}.glb", p.id), bytes).expect("write glb");
                let b = p.mesh.bounds().map(|b| b.size()).unwrap_or([0.0; 3]);
                report.push(json!({"id": p.id, "triangles": p.mesh.triangle_count(), "size_m": b, "sockets": p.mesh.sockets.iter().map(|s| &s.name).collect::<Vec<_>>()}));
            }
            let out = json!({"seed": seed, "pieces": report, "generation_ms_total": gen_ms});
            std::fs::write(
                format!("{dir}/report.json"),
                serde_json::to_string_pretty(&out).unwrap_or_default(),
            )
            .expect("write report");
            println!("{} pieces in {dir} ({gen_ms:.1} ms)", list.len());
        }
        Some("bench") => {
            let mut times: Vec<(String, f64, usize)> = Vec::new();
            for p in pieces(&kit, seed, &filter) {
                let id = p.id.clone();
                let t0 = Instant::now();
                let n = 20;
                let mut tris = 0;
                for _ in 0..n {
                    tris = pieces(&kit, seed, &id)
                        .iter()
                        .find(|q| q.id == id)
                        .map_or(0, |q| q.mesh.triangle_count());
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
        Some("ships") => {
            let hulls = [
                (
                    "boat 12 m",
                    Hull {
                        length: 12.0,
                        beam: 4.0,
                        draft: 1.2,
                    },
                ),
                (
                    "feeder 140 m",
                    Hull {
                        length: 140.0,
                        beam: 22.0,
                        draft: 8.0,
                    },
                ),
                (
                    "container ship 300 m",
                    Hull {
                        length: 300.0,
                        beam: 45.0,
                        draft: 14.0,
                    },
                ),
            ];
            println!(
                "{:<22} {:>4} {:>10} {:>10} {:>10}",
                "hull", "bft", "heave m", "pitch deg", "roll deg"
            );
            for bft in [2u8, 6, 10] {
                let sea = SeaState::from_beaufort(&kit, seed, bft, 0.6, 1);
                for (name, hull) in hulls {
                    let resp = HullResponse::new(&kit, hull);
                    let mut m = ShipMotion::default();
                    let (mut h, mut p, mut r) = (0.0f32, 0.0f32, 0.0f32);
                    let dt = 1.0 / 30.0;
                    for i in 1..=(120 * 30) {
                        let t = i as f32 * dt;
                        m.step(&kit, &sea, hull, &resp, [0.0, 0.0], 0.0, t, dt);
                        if t > 60.0 {
                            h = h.max(m.heave.abs());
                            p = p.max(m.pitch.abs());
                            r = r.max(m.roll.abs());
                        }
                    }
                    println!(
                        "{name:<22} {bft:>4} {h:>10.2} {:>10.2} {:>10.2}",
                        p.to_degrees(),
                        r.to_degrees()
                    );
                }
            }
        }
        _ => {
            eprintln!(
                "usage: pp-procgen gallery <dir> | bench | ships  [--seed=N] [--filter=text]"
            );
            std::process::exit(2);
        }
    }
}
