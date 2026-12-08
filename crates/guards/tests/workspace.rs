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
            assert!(!game.contains(&dep), "{manifest} depends on game crate {dep}");
        }
    }
}

