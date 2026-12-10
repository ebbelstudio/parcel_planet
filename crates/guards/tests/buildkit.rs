//! Guards of `engine/buildkit` (Spur J): it knows no game values and no
//! words of the game.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sources() -> Vec<(PathBuf, String)> {
    let dir = root().join("engine/buildkit/src");
    let mut out: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "rs"))
        .map(|p| {
            let t = std::fs::read_to_string(&p).unwrap();
            (p, t)
        })
        .collect();
    out.sort();
    out
}

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase)
}

/// J-89, J-90: no kind names, no limits, no data files, no game words.
#[test]
fn buildkit_knows_no_game_values() {
    let names = [
        "hall", "storage", "counter_room", "office", "break_room", "workshop", "utility", "cold_room",
        "secure_room", "door", "window", "roller_door", "loading_gate", "shop_window", "exterior",
        "interior", "glass",
    ];
    let game_words = ["parcel", "post", "firm", "customs", "coin", "coins"];
    for (path, text) in sources() {
        let name = path.display();
        for n in names {
            assert!(!text.contains(&format!("\"{n}\"")), "{name} names the kind {n}");
        }
        for dir in ["content/", "balance/", "locales/"] {
            assert!(!text.contains(dir), "{name} reads {dir}");
        }
        for w in words(&text) {
            assert!(!game_words.contains(&w.as_str()), "{name} uses the word {w}");
        }
        // Limits come in with Rules; no literal 3, 4 or 12 next to a floor or height.
        for line in text.lines() {
            let l = line.to_lowercase();
            if l.contains("floor") || l.contains("height") {
                for n in ["3", "4", "12", "30", "120"] {
                    let hit = l
                        .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                        .any(|t| t == n);
                    assert!(!hit, "{name}: limit {n} in code: {line}");
                }
            }
        }
    }
    let manifest = std::fs::read_to_string(root().join("engine/buildkit/Cargo.toml")).unwrap();
    for game in ["sim", "protocol", "content", "server"] {
        assert!(!manifest.contains(&format!("{game}.workspace")), "buildkit depends on {game}");
    }
}

/// J-91: no float in a public type of the crate.
#[test]
fn buildkit_has_no_float_fields() {
    for (path, text) in sources() {
        assert!(!text.contains("f32") && !text.contains("f64"), "{} uses floats", path.display());
    }
}
