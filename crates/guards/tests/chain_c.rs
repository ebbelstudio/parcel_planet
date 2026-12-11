//! Guards of track C of the shipment chain (tours and delivery,
//! `docs/specs/sendungskette-abnahme/spur-c.md`).

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// All source files of track C: `tour.rs`, `delivery.rs` and their
/// submodules.
fn sources() -> Vec<(String, String)> {
    let chain = root().join("crates/sim/src/chain");
    let mut out = Vec::new();
    for name in ["tour", "delivery"] {
        let file = chain.join(format!("{name}.rs"));
        out.push((format!("{name}.rs"), std::fs::read_to_string(&file).expect("track file")));
        if let Ok(dir) = std::fs::read_dir(chain.join(name)) {
            let mut subs: Vec<_> = dir.flatten().map(|e| e.path()).collect();
            subs.sort();
            for p in subs.into_iter().filter(|p| p.extension().is_some_and(|e| e == "rs")) {
                let text = std::fs::read_to_string(&p).expect("submodule");
                out.push((p.file_name().unwrap().to_string_lossy().into_owned(), text));
            }
        }
    }
    out
}

/// Code lines without comments.
fn code(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|l| !l.trim_start().starts_with("//"))
}

/// C-45: delivery is the same for every firm; the code never asks whether a
/// firm is the state post.
#[test]
fn delivery_is_the_same_for_every_firm() {
    for (file, text) in sources() {
        for line in code(&text) {
            let l = line.to_ascii_lowercase();
            assert!(
                !l.contains("state_post") && !l.contains("statepost") && !l.contains("is_bot"),
                "{file}: branches on the kind of firm: {line}"
            );
        }
    }
}

/// C-82: no floating point numbers and no randomness outside `det`.
#[test]
fn delivery_has_no_floats_and_no_free_randomness() {
    for (file, text) in sources() {
        for line in code(&text) {
            for bad in ["f32", "f64", "rand::"] {
                assert!(!line.contains(bad), "{file}: {bad} in {line}");
            }
        }
    }
}

/// C-84: no sentence for players in the code; texts are keys in
/// `locales/*/chain_c.ftl`.
#[test]
fn delivery_texts_are_keys() {
    let de = std::fs::read_to_string(root().join("locales/de/chain_c.ftl")).unwrap();
    let en = std::fs::read_to_string(root().join("locales/en/chain_c.ftl")).unwrap();
    let keys = |t: &str| -> Vec<String> {
        t.lines()
            .filter_map(|l| l.split_once(" = ").map(|(k, _)| k.trim().to_string()))
            .filter(|k| !k.starts_with('#'))
            .collect()
    };
    assert_eq!(keys(&de), keys(&en), "chain_c.ftl has the same keys in DE and EN");
    assert!(keys(&de).iter().all(|k| k.starts_with("chain-c-")));
}
