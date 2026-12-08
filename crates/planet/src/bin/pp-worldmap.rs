//! Draws a generated planet as a map image: the whole surface as a flat map
//! and two globe views.
//!
//! Usage: pp-worldmap --seed 7 --out welt-7.png [--cells 256] [--attempts 16]
//! A tool, not part of the simulation, so it may use floating point.

use planet::cube::UNIT;
use planet::generate::{NO_COUNTRY, attempt_world};
use planet::{Biome, Params, World};
use std::f64::consts::PI;
use std::time::Instant;

const COUNTRY_TINT: [[u8; 3]; 8] = [
    [214, 84, 72],
    [72, 118, 214],
    [232, 180, 60],
    [150, 90, 190],
    [60, 170, 160],
    [226, 126, 60],
    [120, 120, 120],
    [200, 110, 150],
];

fn mix(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    std::array::from_fn(|k| (f64::from(a[k]) * (1.0 - t) + f64::from(b[k]) * t) as u8)
}

fn cell_colours(w: &World, political: bool) -> Vec<[u8; 3]> {
    let g = &w.grid;
    let mut out = Vec::with_capacity(g.cells());
    for c in 0..g.cells() {
        let h = w.height_dm[c];
        let mut col = match w.biome[c] {
            Biome::Ocean => {
                let t = (f64::from(-h) / 9000.0).clamp(0.0, 1.0);
                let sea = mix([104, 176, 200], [40, 86, 134], t);
                if w.temp_10[c] < -90 {
                    mix(sea, [230, 238, 244], 0.8)
                } else {
                    sea
                }
            }
            Biome::Lake => [96, 170, 204],
            Biome::Ice => [238, 242, 246],
            Biome::Alpine => {
                if w.temp_10[c] < -30 {
                    [232, 234, 238]
                } else {
                    [156, 150, 140]
                }
            }
            Biome::Boreal => [72, 122, 92],
            Biome::Temperate => [126, 174, 94],
            Biome::Arid => [216, 192, 134],
            Biome::Tropical => [58, 148, 84],
        };
        let land = h > 0 && w.biome[c] != Biome::Lake;
        if land {
            // Relief: light from the north-west.
            let at = g.dirs[c];
            let east = [-(at[1] as f64), at[0] as f64, 0.0];
            let el = (east[0] * east[0] + east[1] * east[1]).sqrt().max(1.0);
            let north = [
                -(at[2] as f64) * at[0] as f64,
                -(at[2] as f64) * at[1] as f64,
                (at[0] as f64).powi(2) + (at[1] as f64).powi(2),
            ];
            let nl = (north[0].powi(2) + north[1].powi(2) + north[2].powi(2))
                .sqrt()
                .max(1.0);
            let mut shade = 0.0;
            for k in 0..8 {
                let n = g.nbr[c][k];
                if n == planet::NONE {
                    continue;
                }
                let d = planet::cube::sub(g.dirs[n as usize], at);
                let de = (d[0] as f64 * east[0] + d[1] as f64 * east[1]) / el;
                let dn =
                    (d[0] as f64 * north[0] + d[1] as f64 * north[1] + d[2] as f64 * north[2]) / nl;
                let len = (de * de + dn * dn).sqrt().max(1.0);
                let dh = f64::from(w.height_dm[n as usize].max(0) - h);
                shade += dh * (de - dn) / len;
            }
            let s = (shade / 6000.0).clamp(-0.45, 0.45);
            col = if s > 0.0 {
                mix(col, [30, 34, 40], s)
            } else {
                mix(col, [255, 252, 240], -s)
            };
            if w.country[c] != NO_COUNTRY {
                let tint = if political { 0.6 } else { 0.22 };
                col = mix(col, COUNTRY_TINT[w.country[c] as usize % 8], tint);
                // Postal districts as a thin light line.
                let other_district = [0, 2].iter().any(|&k| {
                    let n = g.nbr[c][k] as usize;
                    w.country[n] == w.country[c] && w.district[n] != w.district[c]
                });
                if political && other_district {
                    col = mix(col, [255, 255, 255], 0.55);
                }
            }
            if w.river[c] {
                let big = f64::from(w.flow[c]).log10() / 6.5;
                col = mix(col, [52, 120, 190], big.clamp(0.45, 1.0));
            }
            if w.road[c] {
                col = mix(col, [92, 60, 44], 0.75);
            }
            for k in [0, 2] {
                let n = g.nbr[c][k] as usize;
                let (a, b) = (w.country[c], w.country[n]);
                if !political
                    && a != b
                    && w.height_dm[n] > 0
                    && (a != NO_COUNTRY || b != NO_COUNTRY)
                {
                    col = [70, 30, 34];
                }
            }
        }
        out.push(col);
    }
    if political {
        // The smoothed border lines, coloured by what they run along.
        for line in planet::borders::border_lines(w, 0, false) {
            for section in &line.sections {
                let col = match section.kind {
                    planet::borders::BorderKind::River => [20, 70, 170],
                    planet::borders::BorderKind::Ridge => [90, 50, 20],
                    planet::borders::BorderKind::Open => [150, 20, 30],
                    planet::borders::BorderKind::Wilderness => [110, 110, 110],
                    planet::borders::BorderKind::Coast => [30, 30, 30],
                };
                for &p in &section.points {
                    out[g.cell_of(p) as usize] = col;
                }
            }
        }
    }
    for city in &w.cities {
        let (r, col) = if city.capital {
            (2, [200, 24, 36])
        } else {
            (1, [28, 28, 32])
        };
        for (n, d) in planet::generate::ring(g, city.cell, r) {
            out[n as usize] = if city.capital && d == 2 {
                [255, 255, 255]
            } else {
                col
            };
        }
        if city.port {
            out[city.cell as usize] = [255, 220, 60];
        }
    }
    out
}

fn dir(v: [f64; 3]) -> [i64; 3] {
    v.map(|x| (x * UNIT as f64) as i64)
}

/// Fine terrain around one city as an image, north up, 16 m per pixel.
fn chart_image(w: &World, city: usize, out: &str, half_m: Option<i64>) {
    use planet::fine::{Fine, FineParams};
    use planet::site::{ChartPos, Ground};
    let mut params = FineParams::default();
    if let Some(h) = half_m {
        params.half_m = h;
    }
    let t = Instant::now();
    let fine = Fine::new(w, w.cities[city].cell, &params);
    let built = t.elapsed();
    let px = 160;
    let side = (2 * params.half_m * 10 / px) as usize;
    let mut img = vec![0u8; side * side * 3];
    let t = Instant::now();
    let (mut lo, mut hi, mut kinds) = (i32::MAX, i32::MIN, [0usize; 4]);
    let mut steepest = 0;
    for y in 0..side {
        for x in 0..side {
            let at = ChartPos {
                x_dm: (x as i64 * px - params.half_m * 10 + px / 2) as i32,
                y_dm: (params.half_m * 10 - y as i64 * px - px / 2) as i32,
            };
            let s = fine.spot(at);
            let west = fine
                .spot(ChartPos {
                    x_dm: at.x_dm - px as i32,
                    ..at
                })
                .height_dm;
            let north = fine
                .spot(ChartPos {
                    y_dm: at.y_dm + px as i32,
                    ..at
                })
                .height_dm;
            let shade =
                (1.0 + f64::from(s.height_dm - west + s.height_dm - north) / 60.0).clamp(0.55, 1.3);
            steepest = steepest.max((s.height_dm - west).abs());
            lo = lo.min(s.height_dm);
            hi = hi.max(s.height_dm);
            kinds[s.ground as usize] += 1;
            let h = f64::from(s.height_dm);
            let col = match s.ground {
                Ground::Water => mix([70, 150, 200], [20, 60, 120], (-h / 300.0).clamp(0.0, 1.0)),
                Ground::River => [60, 130, 220],
                Ground::Shore => [225, 210, 160].map(|c| (f64::from(c) * shade).min(255.0) as u8),
                Ground::Dry => mix(
                    mix([120, 170, 90], [200, 190, 130], (h / 600.0).clamp(0.0, 1.0)),
                    [150, 130, 110],
                    ((h - 600.0) / 2500.0).clamp(0.0, 1.0),
                )
                .map(|c| (f64::from(c) * shade).min(255.0) as u8),
            };
            let col = if fine.inland_dm(at).abs() % 1000 < 40 && s.ground != Ground::Water {
                col.map(|c| c / 2 + 60)
            } else {
                col
            };
            img[(y * side + x) * 3..][..3].copy_from_slice(&col);
        }
    }
    let c = side / 2;
    for d in 0..5 {
        for (x, y) in [(c + d, c), (c - d, c), (c, c + d), (c, c - d)] {
            img[(y * side + x) * 3..][..3].copy_from_slice(&[230, 40, 40]);
        }
    }
    println!(
        "chart of city {city}: built in {built:?}, {} samples in {:?}, heights {lo}..{hi} dm, dry/shore/river/water {kinds:?}, steepest step {steepest} dm per 16 m, {} river pieces",
        side * side * 3,
        t.elapsed(),
        fine.rivers().len()
    );
    let file = std::fs::File::create(out).expect("output file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), side as u32, side as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("png header")
        .write_image_data(&img)
        .expect("png data");
    println!("wrote {out}");
}

fn g_of(w: &World) -> &planet::cube::Grid {
    &w.grid
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let seed: u64 = arg("--seed").and_then(|s| s.parse().ok()).unwrap_or(1);
    let out = arg("--out").unwrap_or_else(|| format!("welt-{seed}.png"));
    let attempts: u32 = arg("--attempts").and_then(|s| s.parse().ok()).unwrap_or(16);
    let mut params = Params::default();
    if let Some(n) = arg("--cells").and_then(|s| s.parse().ok()) {
        params.cells = n;
    }

    if let Some(count) = arg("--netstats").and_then(|s| s.parse::<u64>().ok()) {
        // Promises of the network over many seeds, on the world the game
        // would take.
        use planet::network::{Mode, NetParams, Network};
        let net_params = NetParams::standard();
        let mut failed: std::collections::BTreeMap<&str, u32> = Default::default();
        let (mut worst_ms, mut whole) = (0, 0);
        for seed in 1..=count {
            let w = planet::generate(seed, &params, attempts);
            let t = Instant::now();
            let net = Network::build(&w, &net_params);
            let ms = t.elapsed().as_millis();
            worst_ms = worst_ms.max(ms);
            whole += u32::from(net.checks.valid());
            let bad: Vec<&str> = net
                .checks
                .list()
                .into_iter()
                .filter(|c| !c.1)
                .map(|c| c.0)
                .collect();
            for name in &bad {
                *failed.entry(name).or_default() += 1;
            }
            let count_of = |m: Mode| net.edges.iter().filter(|e| e.mode == m).count();
            let pairs = w.neighbours.iter().map(|n| n.len()).sum::<usize>() / 2;
            let towns = w.cities.len() as u16;
            let mut routes = [0u32; 5];
            for a in 0..towns {
                for b in 0..towns {
                    if a != b {
                        routes[4] += u32::from(net.route(&w, a, b, None).is_some());
                        for (i, m) in Mode::ALL.into_iter().enumerate() {
                            routes[i] += u32::from(net.route(&w, a, b, Some(m)).is_some());
                        }
                    }
                }
            }
            println!(
                "seed {seed}: {ms} ms | nodes {} edges road {} rail {} sea {} air {} | borders {pairs} crossings {} | stations {} airports {} | routes of {} [road rail sea air any] {routes:?} | failed {bad:?}",
                net.nodes.len(),
                count_of(Mode::Road),
                count_of(Mode::Rail),
                count_of(Mode::Sea),
                count_of(Mode::Air),
                w.crossings.len(),
                net.station.iter().filter(|&&s| s).count(),
                net.facilities
                    .iter()
                    .filter(|f| f.kind == planet::network::FacilityKind::Airport)
                    .count(),
                u32::from(towns) * (u32::from(towns) - 1),
            );
        }
        println!(
            "{whole} of {count} networks keep every promise; slowest {worst_ms} ms; failed {failed:?}"
        );
        return;
    }

    if let Some(count) = arg("--stats").and_then(|s| s.parse::<u64>().ok()) {
        // Validity over many seeds: attempts needed and which checks fail.
        let (mut total, mut fails) = (0u32, [0u32; 7]);
        let (mut no_site, mut not_lead) = ([0u32; 5], [0u32; 5]);
        for seed in 1..=count {
            let mut used = attempts;
            for attempt in 0..attempts {
                let w = attempt_world(seed, attempt, &params);
                for (i, b) in planet::generate::HABITABLE.iter().enumerate() {
                    if !w.wanted_biome.contains(&Some(*b)) {
                        no_site[i] += 1;
                    } else if !w.lead_biome.contains(b) {
                        not_lead[i] += 1;
                    }
                }
                let c = w.checks;
                if c.valid() {
                    used = attempt;
                    break;
                }
                let failed = [
                    !(2..=3).contains(&c.continents_with_countries),
                    !c.land_border,
                    !c.island_country,
                    c.lead_biomes < 5,
                    !c.every_country_has_port,
                    !c.every_country_has_cities,
                    !c.towns_clear_of_borders,
                ];
                for (f, &x) in fails.iter_mut().zip(&failed) {
                    *f += u32::from(x);
                }
            }
            total += used + 1;
            println!(
                "seed {seed}: valid at attempt {}",
                if used == attempts {
                    "none".into()
                } else {
                    used.to_string()
                }
            );
        }
        println!(
            "[temperate boreal arid tropical alpine] no capital site {no_site:?}, not leading {not_lead:?}"
        );
        println!(
            "attempts {total} for {count} seeds; failed checks [continents border island biomes port cities clearance] {fails:?}"
        );
        return;
    }

    let start = Instant::now();
    let mut world = None;
    let mut first_ms = 0;
    for attempt in 0..attempts {
        let t = Instant::now();
        let w = attempt_world(seed, attempt, &params);
        if attempt == 0 {
            first_ms = t.elapsed().as_millis();
        }
        let ok = w.checks.valid();
        world = Some(w);
        if ok {
            break;
        }
    }
    let w = world.expect("one attempt");
    if let Some(city) = arg("--chart").and_then(|s| s.parse::<usize>().ok()) {
        chart_image(&w, city, &out, arg("--half").and_then(|s| s.parse().ok()));
        return;
    }
    let total_ms = start.elapsed().as_millis();

    let g = &w.grid;
    let land: u64 = (0..g.cells())
        .filter(|&c| w.height_dm[c] > 0)
        .map(|c| u64::from(g.area[c]))
        .sum();
    let all: u64 = g.area.iter().map(|&a| u64::from(a)).sum();
    let rivers = w.river.iter().filter(|&&r| r).count();
    let lakes = w.biome.iter().filter(|&&b| b == Biome::Lake).count();
    let ports = w.cities.iter().filter(|c| c.port).count();
    println!(
        "seed {seed} attempt {} valid {} | first attempt {first_ms} ms, total {total_ms} ms | surface {} km2, land {} km2 ({} permille) | peak {} m | cities {} ports {} | river cells {rivers} lake cells {lakes} | lead biomes {:?} | {:?}",
        w.attempt,
        w.checks.valid(),
        all / 1000,
        land / 1000,
        land * 1000 / all,
        w.height_dm.iter().max().unwrap_or(&0) / 10,
        w.cities.len(),
        ports,
        w.lead_biome,
        w.checks,
    );

    let mut by_biome = [0u64; 8];
    let mut rains: Vec<u16> = Vec::new();
    for c in 0..g.cells() {
        by_biome[w.biome[c] as usize] += u64::from(g.area[c]);
        if w.height_dm[c] > 0 {
            rains.push(w.rain[c]);
        }
    }
    rains.sort_unstable();
    let q = |p: usize| rains[rains.len() * p / 100];
    println!(
        "  biomes km2 [ocean lake ice alpine boreal temperate arid tropical] {:?} | rain quantiles 10/50/90: {} {} {}",
        by_biome.map(|a| a / 1000),
        q(10),
        q(50),
        q(90)
    );
    let per: Vec<(usize, usize)> = (0..params.countries as u8)
        .map(|st| {
            let own = w.cities.iter().filter(|c| c.country == st);
            (own.clone().count(), own.filter(|c| c.port).count())
        })
        .collect();
    println!("  cities and ports per country {per:?}");
    println!(
        "  wanted {:?}\n  km2 [temperate boreal arid tropical alpine] {:?}",
        w.wanted_biome, w.biome_km2
    );
    let mut colours = cell_colours(&w, std::env::args().any(|a| a == "--political"));
    if std::env::args().any(|a| a == "--network") {
        use planet::network::{Mode, NetParams, Network, NodeKind};
        let net = Network::build(&w, &NetParams::standard());
        println!("  network {:?}", net.checks);
        // Sea lanes below, then roads, rails on top.
        for mode in [Mode::Sea, Mode::Road, Mode::Rail] {
            for e in net.edges.iter().filter(|e| e.mode == mode) {
                let col = match (mode, e.expressway) {
                    (Mode::Sea, _) => [235, 240, 250],
                    (Mode::Road, false) => [70, 62, 52],
                    (Mode::Road, true) => [240, 130, 20],
                    _ => [20, 20, 24],
                };
                for (i, &c) in e.path.iter().enumerate() {
                    // Rails are dashed, so the road below shows.
                    if mode != Mode::Rail || i % 3 != 2 {
                        colours[c as usize] = col;
                    }
                }
            }
        }
        for node in &net.nodes {
            match node.kind {
                NodeKind::Crossing(_) => {
                    for (n, _) in planet::generate::ring(g_of(&w), node.cell, 1) {
                        colours[n as usize] = [255, 255, 255];
                    }
                    colours[node.cell as usize] = [200, 24, 36];
                }
                NodeKind::Airport(_) => {
                    for (n, _) in planet::generate::ring(g_of(&w), node.cell, 1) {
                        colours[n as usize] = [40, 200, 255];
                    }
                }
                _ => {}
            }
        }
    }
    let (mw, mh, gw) = (1440usize, 720usize, 360usize);
    let width = mw + gw;
    let mut img = vec![18u8; width * mh * 3];
    let mut put =
        |x: usize, y: usize, c: [u8; 3]| img[(y * width + x) * 3..][..3].copy_from_slice(&c);
    for y in 0..mh {
        let lat = PI / 2.0 - (y as f64 + 0.5) / mh as f64 * PI;
        for x in 0..mw {
            let lon = (x as f64 + 0.5) / mw as f64 * 2.0 * PI - PI;
            let d = dir([lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()]);
            put(x, y, colours[g.cell_of(d) as usize]);
        }
    }
    // Two globes: opposite sides, tilted so the north is in view.
    // The first globe looks at the middle of the countries, the second at
    // the far side.
    let mut mid = [0.0f64; 3];
    for city in &w.cities {
        for k in 0..3 {
            mid[k] += g.dirs[city.cell as usize][k] as f64;
        }
    }
    let norm = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
        v.map(|x| x / l)
    };
    let front = norm(mid);
    for (i, side) in [1.0f64, -1.0].into_iter().enumerate() {
        let f = front.map(|x| x * side);
        let r = norm([-f[1], f[0], 0.0]);
        let u = [
            f[1] * r[2] - f[2] * r[1],
            f[2] * r[0] - f[0] * r[2],
            f[0] * r[1] - f[1] * r[0],
        ];
        let (cx, cy, rad) = (
            mw as f64 + gw as f64 / 2.0,
            mh as f64 * (0.25 + 0.5 * i as f64),
            gw as f64 * 0.46,
        );
        for py in 0..mh / 2 {
            for px in 0..gw {
                let (x, y) = (mw + px, i * mh / 2 + py);
                let (sx, sy) = ((x as f64 + 0.5 - cx) / rad, -(y as f64 + 0.5 - cy) / rad);
                let rr = sx * sx + sy * sy;
                if rr >= 1.0 {
                    continue;
                }
                let sz = (1.0 - rr).sqrt();
                let v: [f64; 3] = std::array::from_fn(|k| sx * r[k] + sy * u[k] + sz * f[k]);
                let lit = (0.6 + 0.4 * (sz * 0.7 + (sy - sx) * 0.3).clamp(0.0, 1.0)).min(1.0);
                let col = colours[g.cell_of(dir(v)) as usize].map(|c| (f64::from(c) * lit) as u8);
                put(x, y, col);
            }
        }
    }
    let file = std::fs::File::create(&out).expect("output file");
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width as u32, mh as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .expect("png header")
        .write_image_data(&img)
        .expect("png data");
    println!("wrote {out}");
}
