//! Guards for rules that are easy to break by accident.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Dependency names listed in the `[dependencies]` section of a manifest.
fn dependencies(manifest: &str) -> Vec<String> {
    let text = read(manifest);
    let mut in_deps = false;
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
            continue;
        }
        if in_deps && let Some((name, _)) = line.split_once('=') {
            let name = name.trim().trim_end_matches(".workspace");
            if !name.is_empty() && !name.starts_with('#') {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Spec kommandos-und-events: the client must not change game state, so it
/// never depends on `sim` directly; it talks to the server through `protocol`.
#[test]
fn client_does_not_depend_on_sim() {
    let deps = dependencies("crates/client/Cargo.toml");
    assert!(
        !deps.iter().any(|d| d == "sim"),
        "client depends on sim: {deps:?}"
    );
}

/// Design: `sim` has no dependency on Bevy, graphics or network.
#[test]
fn sim_stays_engine_free() {
    for manifest in [
        "crates/sim/Cargo.toml",
        "crates/protocol/Cargo.toml",
        "crates/content/Cargo.toml",
        "engine/townkit/Cargo.toml",
    ] {
        for dep in dependencies(manifest) {
            for banned in ["bevy", "wgpu", "winit", "tokio", "reqwest", "rand"] {
                assert!(!dep.starts_with(banned), "{manifest} depends on {dep}");
            }
        }
    }
}

/// CLAUDE.md: no floating point numbers in the game logic.
#[test]
fn game_logic_crates_deny_float_arithmetic() {
    for lib in [
        "crates/sim/src/lib.rs",
        "crates/protocol/src/lib.rs",
        "crates/content/src/lib.rs",
        "engine/det/src/lib.rs",
        "engine/grid/src/lib.rs",
        "engine/blueprint/src/lib.rs",
        "engine/buildkit/src/lib.rs",
        "engine/townkit/src/lib.rs",
        "engine/flow/src/lib.rs",
        "engine/timetable/src/lib.rs",
        "engine/packing/src/lib.rs",
    ] {
        assert!(
            read(lib).contains("#![deny(clippy::float_arithmetic)]"),
            "{lib} must deny float arithmetic"
        );
    }
}

/// Every repository path named in backticks in CLAUDE.md and the project
/// skills exists, so the agent instructions never point to stale places.
#[test]
fn paths_in_agent_instructions_exist() {
    let mut files = vec![PathBuf::from("CLAUDE.md")];
    let skills = root().join(".claude/skills");
    if let Ok(dirs) = std::fs::read_dir(&skills) {
        // Only skill folders: Finder leaves files like .DS_Store next to them.
        for d in dirs.flatten().filter(|d| d.path().is_dir()) {
            files.push(d.path().strip_prefix(root()).unwrap().join("SKILL.md"));
        }
    }
    for file in files {
        let text = read(file.to_str().unwrap());
        for (i, chunk) in text.split('`').enumerate() {
            if i % 2 == 0 || chunk.contains(' ') || chunk.contains('<') || chunk.contains('*') {
                continue;
            }
            let looks_like_path = chunk.contains('/')
                || [".md", ".ron", ".rs", ".toml", ".ftl"]
                    .iter()
                    .any(|ext| chunk.ends_with(ext));
            if looks_like_path && !chunk.starts_with("http") && !chunk.starts_with(['~', '/']) {
                assert!(
                    root().join(chunk).exists(),
                    "{}: path `{chunk}` does not exist",
                    file.display()
                );
            }
        }
    }
}

/// Every skill has valid front matter and is listed in the router table of
/// CLAUDE.md, and every table row points to an existing skill.
#[test]
fn skills_are_wired_into_claude_md() {
    let claude = read("CLAUDE.md");
    let dir = root().join(".claude/skills");
    let mut names = Vec::new();
    for d in std::fs::read_dir(&dir)
        .expect("skills folder")
        .flatten()
        .filter(|d| d.path().is_dir())
    {
        let name = d.file_name().to_string_lossy().to_string();
        let text = std::fs::read_to_string(d.path().join("SKILL.md")).expect("SKILL.md");
        assert!(text.starts_with("---\n"), "{name}: front matter missing");
        let front = text[4..].split("\n---").next().unwrap_or_default();
        assert!(
            front.contains(&format!("name: {name}")),
            "{name}: name must match folder"
        );
        assert!(
            front.contains("description: "),
            "{name}: description missing"
        );
        assert!(
            claude.contains(&format!("| `{name}` |")),
            "{name}: missing in CLAUDE.md router table"
        );
        names.push(name);
    }
    for line in claude
        .lines()
        .filter(|l| l.starts_with("| ") && l.contains("| `"))
    {
        if let Some(skill) = line.rsplit("| `").next().and_then(|s| s.split('`').next())
            && line.trim_end().ends_with(&format!("`{skill}` |"))
        {
            assert!(
                names.iter().any(|n| n == skill),
                "router row points to missing skill {skill}"
            );
        }
    }
}

/// All `fn` names in Rust files below `dir`.
fn rust_fn_names(dir: &Path, out: &mut String) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "target") {
                rust_fn_names(&p, out);
            }
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push_str(&std::fs::read_to_string(&p).unwrap_or_default());
        }
    }
}

/// docs/features.md (skill zusammenfuehren): every feature names files that
/// exist and guard tests that exist, so the register cannot drift from the code.
#[test]
fn features_register_is_valid() {
    let text = read("docs/features.md");
    let mut code = String::new();
    rust_fn_names(&root().join("crates"), &mut code);
    rust_fn_names(&root().join("engine"), &mut code);
    let ticks = |line: &str| -> Vec<String> {
        line.split('`')
            .enumerate()
            .filter(|(i, _)| i % 2 == 1)
            .map(|(_, s)| s.to_string())
            .collect()
    };
    let mut count = 0;
    for section in text.split("\n## ").skip(1) {
        let name = section.lines().next().unwrap_or_default();
        let field = |key: &str| {
            section
                .lines()
                .find(|l| l.starts_with(&format!("- {key}:")))
                .map(ticks)
                .unwrap_or_default()
        };
        let files = field("Dateien");
        let guards = field("Wächter");
        assert!(!files.is_empty(), "feature {name}: no `- Dateien:` line");
        assert!(!guards.is_empty(), "feature {name}: no guard test");
        for f in files.iter().chain(&field("Spec")) {
            assert!(
                root().join(f).exists(),
                "feature {name}: `{f}` does not exist"
            );
        }
        for g in guards {
            assert!(
                code.contains(&format!("fn {g}(")),
                "feature {name}: guard test `{g}` not found"
            );
        }
        count += 1;
    }
    assert!(count > 0, "docs/features.md lists no feature");
}

/// The merge gate and the lock on main belong together: the hook lets main
/// move only to the commit the gate announces.
#[test]
fn merge_gate_is_wired() {
    let gate = read("scripts/merge-to-main.sh");
    let hook = read("scripts/githooks/reference-transaction");
    assert!(gate.contains("pp-merge-gate\"") && hook.contains("pp-merge-gate\""));
    assert!(gate.contains("merge_check.py") && gate.contains("--ff-only"));
    let batch = read("scripts/merge_batch.py");
    assert!(gate.contains("merge_batch.py") && batch.contains("merge_check.py"));
    assert!(hook.contains("refs/heads/main"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for f in [
            "scripts/merge-to-main.sh",
            "scripts/merge_check.py",
            "scripts/merge_batch.py",
            "scripts/githooks/reference-transaction",
            "scripts/install-hooks.sh",
        ] {
            let mode = std::fs::metadata(root().join(f))
                .expect(f)
                .permissions()
                .mode();
            assert!(mode & 0o111 != 0, "{f} is not executable");
        }
    }
}

/// Engine crates under `engine/` are reusable in other games: they never
/// depend on a crate of Parcel Planet (everything under `crates/`).
#[test]
fn engine_crates_do_not_depend_on_game_crates() {
    let game: Vec<String> = std::fs::read_dir(root().join("crates"))
        .expect("crates/")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect();
    let engine: Vec<String> = std::fs::read_dir(root().join("engine"))
        .expect("engine/")
        .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
        .filter(|name| !name.starts_with('.'))
        .collect();
    assert!(!engine.is_empty(), "engine/ holds no crates");
    for name in engine {
        let manifest = format!("engine/{name}/Cargo.toml");
        for dep in dependencies(&manifest) {
            assert!(
                !game.contains(&dep),
                "{manifest} depends on game crate {dep}"
            );
        }
    }
}

/// Number after `key` in a RON text (`key: 1.5` or `"key": 1.5`).
fn ron_number(text: &str, key: &str) -> f64 {
    let at = text.find(key).unwrap_or_else(|| panic!("{key} missing"));
    let rest = text[at + key.len()..]
        .trim_start_matches(|c: char| c == '"' || c == ':' || c.is_whitespace());
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    rest[..end].parse().unwrap_or_else(|e| panic!("{key}: {e}"))
}

/// The lanes of the simulation follow the streets the client draws
/// (Keith, 08.12.2026: vehicles drive on the road): carriageway shares,
/// bend, curb and turning circle radii in `balance/traffic.ron` match the
/// client's style and street kit.
#[test]
fn traffic_lanes_match_the_drawn_streets() {
    let traffic = read("balance/traffic.ron");
    let style = read("crates/client/world-style.ron");
    let kit = read("assets/pipeline/procgen.ron");
    for (sim, client) in [
        ("bend_radius_dm", "bend_radius_m"),
        ("curb_radius_dm", "curb_radius_m"),
        ("turning_extra_dm", "turning_extra_m"),
    ] {
        let (a, b) = (ron_number(&traffic, sim), ron_number(&style, client) * 10.0);
        assert!(
            (a - b).abs() < 0.5,
            "{sim} = {a} but the client draws {client} = {b} dm"
        );
    }
    let triple = |text: &str, key: &str| -> Vec<f64> {
        let at = text.find(&format!(" {key}:")).expect(key);
        let rest = &text[at..];
        let inner = &rest[rest.find('(').unwrap() + 1..rest.find(')').unwrap()];
        inner
            .split(',')
            .map(|x| x.trim().parse::<f64>().unwrap())
            .collect()
    };
    let widths = triple(&read("content/worldgen/default.ron"), "width_m");
    // the carriageway is one lane each way
    let lanes = triple(&traffic, "lane_width_cm");
    let mut parts: Vec<Vec<f64>> = vec![lanes.iter().map(|l| l * 2.0 / 10.0).collect()];
    parts.extend(["parking_dm", "sidewalk_dm"].iter().map(|k| triple(&traffic, k)));
    for (i, class) in ["lane", "street", "main"].iter().enumerate() {
        // carriageway, parking strip and sidewalk as the kit draws them
        for (k, part) in ["carriageway", "parking", "sidewalk"].iter().enumerate() {
            let want = ron_number(&kit, &format!("road.{class}.{part}\"")) * 10.0;
            assert!(
                (parts[k][i] - want).abs() < 0.5,
                "{class}.{part}: {} dm, the kit draws {want} dm",
                parts[k][i]
            );
        }
        // house line to house line is the street width
        let sum = parts[0][i] + 2.0 * (parts[1][i] + parts[2][i]);
        assert!(
            (sum - widths[i] * 10.0).abs() < 0.5,
            "{class}: cross-section {sum} dm, the street is {} m wide",
            widths[i]
        );
    }
    // pedestrian crossings and stop lines (client world/streets.rs: the
    // zebra after half a metre, the stop line half a metre behind it)
    let depth = ron_number(&kit, "town.crosswalk_depth\"") * 10.0;
    for (key, want) in [
        ("crossing_dm", 5.0 + depth / 2.0),
        ("stop_line_dm", 5.0 + depth + 5.0),
    ] {
        let got = ron_number(&traffic, key);
        assert!(
            (got - want).abs() < 0.5,
            "{key} = {got} but the client draws it at {want} dm"
        );
    }
}

/// Keith, 08.12.2026: every road vehicle fits its lane with room to spare
/// on both sides, so that two vehicles side by side never touch; the lane
/// widths are fixed per road type (balance/traffic.ron lane_width_cm).
#[test]
fn vehicles_fit_their_lanes() {
    let traffic = read("balance/traffic.ron");
    let at = traffic.find(" lane_width_cm:").expect("lane_width_cm");
    let rest = &traffic[at..];
    let narrowest = rest[rest.find('(').unwrap() + 1..rest.find(',').unwrap()]
        .trim()
        .parse::<f64>()
        .unwrap();
    let margin = ron_number(&traffic, "lane_margin_cm:");
    let car = ron_number(&traffic, "car_width_dm") * 10.0;
    assert!(car + 2.0 * margin <= narrowest, "a car of {car} cm in a lane of {narrowest} cm");
    let dir = root().join("assets/models/veh");
    let mut checked = 0;
    for e in std::fs::read_dir(&dir).unwrap() {
        let name = e.unwrap().file_name().into_string().unwrap();
        let road = ["veh_car", "veh_bus", "veh_postvan", "veh_van", "veh_truck", "veh_tractor", "veh_trailer"]
            .iter()
            .any(|p| name.starts_with(p));
        if !road || !name.ends_with(".meta.ron") {
            continue;
        }
        let meta = read(&format!("assets/models/veh/{name}"));
        let Some(at) = meta.find("size_m:") else { continue };
        let rest = &meta[at..];
        let width_m = rest[rest.find('(').unwrap() + 1..rest.find(',').unwrap()]
            .trim()
            .parse::<f64>()
            .unwrap();
        assert!(
            width_m * 100.0 + 2.0 * margin <= narrowest,
            "{name}: {width_m} m wide does not fit a lane of {narrowest} cm with {margin} cm each side"
        );
        checked += 1;
    }
    assert!(checked >= 3, "road vehicle models checked: {checked}");
}

/// Spec weltbild: the one description of how the world looks must not drift
/// from the repo. Every path it names exists, every zoom band of the client
/// has its row with the same far end, and it states the palette size.
#[test]
fn the_world_spec_matches_the_repo() {
    let spec = read("docs/specs/weltbild.md");
    for (i, chunk) in spec.split('`').enumerate() {
        if i % 2 == 1 && chunk.contains('/') && !chunk.contains(' ') {
            assert!(
                root().join(chunk).exists(),
                "weltbild.md: path `{chunk}` does not exist"
            );
        }
    }

    let style = read("crates/client/world-style.ron");
    let bands = style
        .lines()
        .find(|l| l.trim_start().starts_with("bands:"))
        .expect("globe.bands in world-style.ron");
    let mut seen = 0;
    for part in bands.split("(\"").skip(1) {
        let (name, rest) = part.split_once('"').expect("band name");
        let far: f64 = rest
            .trim_start_matches([',', ' '])
            .split(')')
            .next()
            .and_then(|n| n.trim().parse().ok())
            .expect("band far end");
        let row = spec
            .lines()
            .find(|l| l.contains(&format!("`{name}`")))
            .unwrap_or_else(|| panic!("weltbild.md: no row for zoom band `{name}`"));
        if far > 0.0 {
            let text = if far < 1000.0 {
                format!("{far} m")
            } else {
                format!("{} km", far / 1000.0).replace('.', ",")
            };
            let range = row.split('|').nth(2).unwrap_or_default();
            assert!(
                range.trim_end().ends_with(&format!("bis {text}")),
                "weltbild.md: band `{name}` must end at {text}, row says `{}`",
                range.trim()
            );
        }
        seen += 1;
    }
    assert_eq!(seen, 5, "five zoom bands");

    let colours = read("assets/pipeline/palette.json").matches("\"hex\"").count();
    assert!(
        spec.contains(&format!("Palette mit {colours} Farben")),
        "weltbild.md must state the palette size of {colours} colours"
    );
}

/// The simulation builds all files of crates/sim/tests as one test program
/// (`autotests = false`, tests/main.rs). A file without its `mod` line in
/// main.rs would never be compiled or run.
#[test]
fn sim_tests_are_all_in_main() {
    let main = read("crates/sim/tests/main.rs");
    let dir = root().join("crates/sim/tests");
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let Some(module) = name.strip_suffix(".rs") else { continue };
        if module != "main" && !main.lines().any(|l| l.trim() == format!("mod {module};")) {
            missing.push(name);
        }
    }
    assert!(missing.is_empty(), "add `mod <name>;` to crates/sim/tests/main.rs for {missing:?}");
}
