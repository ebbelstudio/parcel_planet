//! `pp-loadtest`: load test of the simulation with many single citizens.
//!
//! Measures world generation, tick duration (mean, p50, p99, max), events per
//! second, memory, checksum, save and load. Prints a Markdown report and
//! optionally writes it to a file.
//!
//! Usage: `pp-loadtest [--citizens N] [--cities N] [--days N] [--seed N] [--report FILE]`
//! Build with `--release`; debug numbers are meaningless.

use content::ContentSet;
use protocol::{GameSettings, SetupId};
use sim::Game;
use std::fmt::Write as _;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Args {
    citizens: u32,
    cities: Option<u16>,
    days: u64,
    seed: u64,
    report: Option<String>,
}

fn parse_args() -> Args {
    let mut a = Args {
        citizens: 100_000,
        cities: None,
        days: 2,
        seed: 1,
        report: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut val = || it.next().unwrap_or_else(|| panic!("{arg} needs a value"));
        match arg.as_str() {
            "--citizens" => a.citizens = val().parse().expect("number"),
            "--cities" => a.cities = Some(val().parse().expect("number")),
            "--days" => a.days = val().parse().expect("number"),
            "--seed" => a.seed = val().parse().expect("number"),
            "--report" => a.report = Some(val()),
            other => panic!("unknown argument {other}"),
        }
    }
    a
}

fn rss_bytes() -> u64 {
    memory_stats::memory_stats()
        .map(|m| m.physical_mem as u64)
        .unwrap_or(0)
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

fn mb(b: u64) -> f64 {
    b as f64 / (1024.0 * 1024.0)
}

/// Seeds for the planet timing: 1 is the default of the load test, 19 and 21
/// need the most attempts among the seeds 1 to 30 (four each, 2026-12-08).
const PLANET_SEEDS: [u64; 4] = [1, 7, 19, 21];

/// Time to find the planet of a seed and to rebuild it as a save game does.
fn planet_rows(content: &ContentSet) -> String {
    let wg = &content.worldgen["default"].planets["standard"];
    let params = sim::land::planet_params(wg);
    let mut out = String::from(
        "\n| Startwert | Versuch | Planet suchen (neues Spiel) | Planet bauen (Laden) | Fernnetz (erste Abfrage) |\n| --- | --- | --- | --- | --- |\n",
    );
    for seed in PLANET_SEEDS {
        let t = Instant::now();
        let world = planet::generate(seed, &params, wg.attempts);
        let search = t.elapsed();
        let attempt = world.attempt;
        drop(world);
        let t = Instant::now();
        let again = planet::generate::attempt_world(seed, attempt, &params);
        let rebuild = t.elapsed();
        let t = Instant::now();
        let net = planet::network::Network::build(&again, &sim::land::net_params(&wg.network));
        let network = t.elapsed();
        assert!(net.checks.valid(), "seed {seed}: {:?}", net.checks);
        let _ = writeln!(
            out,
            "| {seed} | {} | {:.0} ms | {:.0} ms | {:.0} ms |",
            again.attempt + 1,
            ms(search),
            ms(rebuild),
            ms(network)
        );
    }
    out
}

/// Terrain tiles of the globe over the first city, and the largest step in
/// height on the way out of every city's chart into the globe's ground.
fn globe_rows(game: &Game) -> String {
    use serde_json::{Value, json};
    let charts = game.query("world.charts", &json!({})).expect("charts");
    let list = charts["charts"].as_array().expect("list");
    let v3 = |v: &Value| -> [f64; 3] { [0, 1, 2].map(|k| v[k].as_f64().expect("number")) };

    // The tile of each level that holds the origin of the first city.
    let anchor = v3(&list[0]["point_mm"]);
    let dot = |a: [f64; 3], b: planet::V3| (0..3).map(|k| a[k] * b[k] as f64).sum::<f64>();
    let face = (0..6)
        .max_by(|&a, &b| {
            let along = |f: usize| dot(anchor, planet::cube::face_axes(f).0);
            along(a).total_cmp(&along(b))
        })
        .expect("six faces");
    let (normal, u, v) = planet::cube::face_axes(face);
    let part = |axis: planet::V3| {
        ((dot(anchor, axis) / dot(anchor, normal)).atan() / std::f64::consts::FRAC_PI_4 + 1.0) / 2.0
    };
    let mut times = Vec::new();
    for level in [0u32, 4, 8, 12] {
        let side = f64::from(1u32 << level);
        let pick = |axis: planet::V3| ((part(axis) * side) as u64).min((1 << level) - 1);
        let args = json!({"face": face, "level": level, "x": pick(u), "y": pick(v)});
        let t = Instant::now();
        let tile = game.query("world.tile", &args).expect("tile");
        times.push(format!("{:.1}", ms(t.elapsed())));
        assert!(level == 0 || tile["cities"].as_array().is_some_and(|c| !c.is_empty()));
    }

    let mut worst = 0i64;
    let land = game.land();
    for (i, c) in list.iter().enumerate() {
        let half = c["half_m"].as_f64().expect("half") * 10.0;
        let band = charts["blend_m"].as_f64().expect("band") * 10.0;
        for (dx, dy) in [(1.0, 0.3), (-0.4, 1.0), (-1.0, -0.7), (0.2, -1.0)] {
            let mut last: Option<i64> = None;
            let mut at = half - 1000.0;
            while at <= half + band + 1000.0 {
                let pos = land.charts[i]
                    .chart
                    .on_sphere(planet::site::ChartPos {
                        x_dm: (dx * at) as i32,
                        y_dm: (dy * at) as i32,
                    })
                    .map(|v| v * 100);
                let p = game
                    .query("world.locate", &json!({"point_mm": pos}))
                    .expect("point");
                let h = p["height_dm"].as_i64().expect("height");
                if let Some(l) = last {
                    worst = worst.max((h - l).abs());
                }
                last = Some(h);
                at += 200.0;
            }
        }
    }
    format!(
        "| Geländekachel der Kugel, 33 × 33 Punkte (Stufe 0 / 4 / 8 / 12) | {} ms |\n\
         | Größter Höhensprung am Rand des Stadtgeländes (20-m-Schritte, {} Städte) | {:.1} m |\n",
        times.join(" / "),
        list.len(),
        worst as f64 / 10.0
    )
}

fn main() {
    let args = parse_args();
    let rss_start = rss_bytes();

    let t = Instant::now();
    let loaded = ContentSet::load_repo_default().unwrap_or_else(|e| {
        for err in e {
            eprintln!("{err}");
        }
        std::process::exit(1)
    });
    let content = Arc::new(loaded.content);
    let content_time = t.elapsed();

    let mut settings = GameSettings::new(args.seed, SetupId::new("load_test").expect("valid id"));
    settings.citizens = Some(args.citizens);
    settings.cities = args.cities;

    let t = Instant::now();
    let (mut game, _) = Game::new(settings.clone(), content.clone()).expect("game starts");
    let worldgen_time = t.elapsed();
    let rss_after_gen = rss_bytes();

    let tpd = game.clock().ticks_per_day;
    let total_ticks = args.days * tpd;
    let mut durations: Vec<u64> = Vec::with_capacity(total_ticks as usize);
    let handled_before = game.handled_citizen_events();
    let run_start = Instant::now();
    let mut peak_rss = rss_after_gen;
    for i in 0..total_ticks {
        let t = Instant::now();
        let events = game.step();
        durations.push(t.elapsed().as_nanos() as u64);
        drop(events);
        if i % tpd == 0 {
            peak_rss = peak_rss.max(rss_bytes());
        }
    }
    let run_time = run_start.elapsed();
    peak_rss = peak_rss.max(rss_bytes());
    let handled = game.handled_citizen_events() - handled_before;

    // Session checkpoints hash the full state regularly, so take the mean of
    // several runs instead of a single noisy one.
    const CHECKSUM_RUNS: u32 = 20;
    let checksum = game.checksum();
    let t = Instant::now();
    for _ in 0..CHECKSUM_RUNS {
        std::hint::black_box(game.checksum());
    }
    let checksum_time = t.elapsed() / CHECKSUM_RUNS;

    let t = Instant::now();
    let save = game.save();
    let save_time = t.elapsed();

    let t = Instant::now();
    let mut loaded_game = Game::load(&save, content.clone()).expect("save loads");
    let load_time = t.elapsed();
    let load_ok = loaded_game.checksum() == checksum;

    let t = Instant::now();
    let violations = game.check_invariants();
    let invariant_time = t.elapsed();

    // Determinism: a second game with the same seed and the loaded game must
    // match the first after one more day.
    let t = Instant::now();
    for _ in 0..tpd {
        game.step();
        loaded_game.step();
    }
    let continue_ok = game.checksum() == loaded_game.checksum();
    let continue_time = t.elapsed();

    let mut sorted = durations.clone();
    sorted.sort_unstable();
    let pct = |p: usize| sorted[(sorted.len() * p / 100).min(sorted.len() - 1)] as f64 / 1e6;
    let mean = durations.iter().sum::<u64>() as f64 / durations.len() as f64 / 1e6;
    let max = *sorted.last().unwrap_or(&0) as f64 / 1e6;
    let max_tick = durations
        .iter()
        .enumerate()
        .max_by_key(|(_, d)| **d)
        .map(|(i, _)| i as u64 + 1)
        .unwrap_or(0);
    let max_time = game.clock().time(protocol::Tick(max_tick));
    let speeds = &content.balance.time.speeds_ticks_per_second;
    let fastest = *speeds.last().unwrap_or(&36) as f64;
    let budget_ms = 1000.0 / fastest;
    let counts = game
        .query("perf.counts", &serde_json::json!({}))
        .unwrap_or_default();
    let sim_mem = counts["sim_memory_bytes"].as_u64().unwrap_or(0);

    let mut r = String::new();
    let _ = writeln!(r, "# Lasttest Simulation\n");
    let _ = writeln!(r, "- Datum: automatisch erzeugt von `pp-loadtest`");
    let _ = writeln!(
        r,
        "- Build: {}",
        if cfg!(debug_assertions) {
            "debug (Zahlen nicht aussagekräftig)"
        } else {
            "release"
        }
    );
    let _ = writeln!(
        r,
        "- Plattform: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let _ = writeln!(
        r,
        "- Einwohner: {}, Städte: {}, Gebäude: {}",
        game.state().citizens.len(),
        game.state().cities.len(),
        game.state().buildings.len()
    );
    let _ = writeln!(
        r,
        "- Simulierte Spieltage: {} ({} Ticks à {} s Spielzeit)",
        args.days,
        total_ticks,
        game.clock().seconds_per_tick
    );
    let _ = writeln!(r, "- Startwert: {}\n", args.seed);
    let _ = writeln!(r, "| Messgröße | Wert |\n| --- | --- |");
    let _ = writeln!(
        r,
        "| Content laden und prüfen | {:.1} ms |",
        ms(content_time)
    );
    let _ = writeln!(r, "| Welt erzeugen | {:.1} ms |", ms(worldgen_time));
    let _ = writeln!(r, "| Tickdauer Mittel | {mean:.3} ms |");
    let _ = writeln!(
        r,
        "| Tickdauer p50 / p99 | {:.3} / {:.3} ms |",
        pct(50),
        pct(99)
    );
    let _ = writeln!(
        r,
        "| Tickdauer max | {max:.3} ms (Tag {}, {:02}:{:02}) |",
        max_time.day, max_time.hour, max_time.minute
    );
    let _ = writeln!(
        r,
        "| Budget je Tick bei schnellstem Tempo ({fastest} Ticks/s) | {budget_ms:.1} ms |"
    );
    let _ = writeln!(
        r,
        "| Anteil p99 am Budget | {:.2} % |",
        pct(99) / budget_ms * 100.0
    );
    let _ = writeln!(
        r,
        "| Ticks pro Sekunde (reine Simulation) | {:.0} |",
        total_ticks as f64 / run_time.as_secs_f64()
    );
    let _ = writeln!(
        r,
        "| Einwohner-Ereignisse gesamt | {handled} ({:.1} je Einwohner und Tag) |",
        handled as f64 / game.state().citizens.len() as f64 / args.days as f64
    );
    let _ = writeln!(
        r,
        "| Einwohner-Ereignisse pro Sekunde | {:.0} |",
        handled as f64 / run_time.as_secs_f64()
    );
    let _ = writeln!(
        r,
        "| Speicher Simulation (Schätzung) | {:.1} MB ({:.0} Byte je Einwohner) |",
        mb(sim_mem),
        sim_mem as f64 / game.state().citizens.len() as f64
    );
    let _ = writeln!(
        r,
        "| Prozess-Speicher vor / nach Welt / Spitze | {:.1} / {:.1} / {:.1} MB |",
        mb(rss_start),
        mb(rss_after_gen),
        mb(peak_rss)
    );
    let _ = writeln!(
        r,
        "| Prüfsumme über Gesamtzustand (Mittel aus {CHECKSUM_RUNS}) | {:.2} ms ({checksum:016x}) |",
        ms(checksum_time)
    );
    let _ = writeln!(
        r,
        "| Spielstand speichern / laden | {:.2} / {:.2} ms, {:.1} MB |",
        ms(save_time),
        ms(load_time),
        mb(save.len() as u64)
    );
    let _ = writeln!(
        r,
        "| Selbstprüfungen | {:.2} ms, {} Verstöße |",
        ms(invariant_time),
        violations.len()
    );
    let _ = writeln!(
        r,
        "| Geladener Stand gleich Original | {} |",
        if load_ok { "ja" } else { "NEIN" }
    );
    let _ = writeln!(
        r,
        "| Nach weiterem Tag gleich (geladen vs. original) | {} ({:.0} ms für 2 Spiele) |",
        if continue_ok { "ja" } else { "NEIN" },
        ms(continue_time)
    );
    r += &globe_rows(&game);
    r += &planet_rows(&content);
    for v in &violations {
        let _ = writeln!(r, "\nVerstoß {}: {}", v.code, v.message);
    }

    print!("{r}");
    if let Some(path) = args.report {
        std::fs::write(&path, &r).expect("report written");
        eprintln!("report written to {path}");
    }
    if !violations.is_empty() || !load_ok || !continue_ok {
        std::process::exit(1);
    }
}
