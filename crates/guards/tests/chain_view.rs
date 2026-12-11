//! Guards of the shipment chain view (track N, `crates/client/src/world/chain/`),
//! criteria N-03 and N-64 of `docs/specs/sendungskette-abnahme/spur-n.md`.

use std::path::{Path, PathBuf};

fn sources() -> Vec<(PathBuf, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/client/src/world/chain");
    let mut out = Vec::new();
    for e in std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten() {
        let p = e.path();
        if p.extension().is_some_and(|x| x == "rs") {
            let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            out.push((p, text));
        }
    }
    assert!(!out.is_empty(), "no sources in {}", dir.display());
    out
}

/// N-03: the chain view only reads the game; it never sends a command.
#[test]
fn chain_view_sends_no_commands() {
    for (path, text) in sources() {
        for needle in ["cmd.send", "submit(", "Command::", "protocol::command"] {
            assert!(!text.contains(needle), "{} contains {needle}: the chain view must not send commands", path.display());
        }
    }
}

/// N-64: firm colours come from tokens and the firm query only; no colour value in the code.
#[test]
fn chain_view_has_no_colour_values() {
    for (path, text) in sources() {
        for needle in ["Color::srgb", "Color::linear_rgb", "Color::hsl", "Srgba::", "LinearRgba::new"] {
            assert!(!text.contains(needle), "{} contains {needle}: colours belong to the palette and tokens", path.display());
        }
        for word in text.split(|c: char| !c.is_ascii_alphanumeric() && c != '#') {
            let hex = word.strip_prefix('#').is_some_and(|h| (h.len() == 6 || h.len() == 8) && h.chars().all(|c| c.is_ascii_hexdigit()));
            assert!(!hex, "{} contains the colour {word}", path.display());
        }
    }
}
