//! Guards of the contract of the shipment chain (Spur 0,
//! `docs/specs/sendungskette-abnahme/spur-0.md`): every track has its own
//! file, the simulation calls the chain at fixed places only, and every
//! name of the spec is in the catalog.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn files(rel: &str, ext: &str) -> BTreeSet<String> {
    std::fs::read_dir(root().join(rel))
        .unwrap_or_else(|e| panic!("{rel}: {e}"))
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with(ext))
        .collect()
}

/// The files of the parallel plan, with their track (0-39).
const TRACK_FILES: &[(&str, char)] = &[
    ("parcel.rs", 'A'),
    ("demand.rs", 'A'),
    ("site.rs", 'B'),
    ("counter.rs", 'B'),
    ("staff.rs", 'B'),
    ("tour.rs", 'C'),
    ("delivery.rs", 'C'),
    ("sorting.rs", 'E'),
    ("units.rs", 'E'),
    ("line.rs", 'G'),
    ("network.rs", 'G'),
    ("terminal.rs", 'H'),
    ("voyage.rs", 'H'),
    ("border.rs", 'H'),
    ("contract.rs", 'I'),
    ("handover.rs", 'I'),
    ("build.rs", 'K'),
    ("state_post.rs", 'O'),
    ("insolvency.rs", 'O'),
];

#[test]
fn chain_skeleton_is_complete() {
    let mut expected: BTreeSet<String> = TRACK_FILES.iter().map(|(f, _)| f.to_string()).collect();
    expected.insert("mod.rs".into());
    expected.insert("testkit.rs".into());
    assert_eq!(files("crates/sim/src/chain", ".rs"), expected);
    for (file, track) in TRACK_FILES {
        let text = read(&format!("crates/sim/src/chain/{file}"));
        let first = text.lines().next().unwrap_or_default();
        assert!(
            first.starts_with(&format!("//! Track {track} (Spur {track}), section ")),
            "{file} must start with its track and section: {first}"
        );
    }
}

/// Lines of `rel` that call into the chain module.
fn chain_calls(rel: &str) -> Vec<String> {
    read(rel)
        .lines()
        .filter(|l| l.contains("chain::") && l.contains('('))
        .filter(|l| !l.trim_start().starts_with("//"))
        .filter(|l| !l.contains("fn ") && !l.contains("protocol::chain::"))
        .map(|l| l.trim().to_string())
        .collect()
}

/// The simulation hands the chain its work at fixed places only (0-44):
/// world generation, the refusal of a wound-up firm, commands, tick, new
/// day and a citizen's arrival in `game.rs`, one branch in `query.rs`, one
/// call in `invariants.rs`, nothing in the headless host.
#[test]
fn chain_has_one_hook() {
    let game: Vec<String> = chain_calls("crates/sim/src/game.rs")
        .iter()
        .filter_map(|l| {
            let at = l.find("crate::chain::")? + "crate::chain::".len();
            let call = l[at..].split('(').next()?;
            // a type such as `crate::chain::Out` is no call
            call.chars()
                .all(|c| c.is_ascii_lowercase() || c == '_' || c == ':')
                .then(|| call.to_string())
        })
        .collect();
    assert_eq!(
        game,
        [
            "world_generated",
            "is_liquidated",
            "apply",
            "step",
            "start_day",
            "citizen_arrived"
        ],
        "{game:?}"
    );
    let query = chain_calls("crates/sim/src/query.rs");
    assert_eq!(query.len(), 1, "{query:?}");
    assert!(query[0].contains("crate::chain::query("), "{query:?}");
    let checks = chain_calls("crates/sim/src/invariants.rs");
    assert_eq!(checks, ["crate::chain::invariants(self, &mut out);"]);
    assert!(chain_calls("crates/headless/src/game.rs").is_empty());
}

/// Names in backticks in the spec that are not names of the game
/// (0-37): placeholders and methods of the test interface. The list only
/// gets shorter.
const NOT_NAMES: &[&str] = &["build.*", "grid.*", "firm_primary", "perf.stats"];

/// Every `<area>.<verb>` name of the spec is a command, event or query of
/// the catalog (0-37).
#[test]
fn chain_spec_names_are_in_the_catalog() {
    let spec = read("docs/specs/sendungskette.md");
    let mut known: BTreeSet<String> = protocol::catalog::command_examples()
        .iter()
        .map(|(c, _)| c.name().to_string())
        .collect();
    known.extend(
        protocol::catalog::event_examples()
            .iter()
            .map(|e| e.name().to_string()),
    );
    known.extend(
        protocol::catalog::QUERIES
            .iter()
            .map(|q| q.name.to_string()),
    );
    let mut missing = BTreeSet::new();
    for part in spec.split('`').skip(1).step_by(2) {
        let is_name = part.contains('.')
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '.' || c == '_' || c == '*')
            && !part.starts_with('.')
            && !part.ends_with('.');
        let is_file = [".rs", ".ron", ".md", ".ftl", ".glb", ".toml"]
            .iter()
            .any(|e| part.ends_with(e));
        if is_name && !is_file && !NOT_NAMES.contains(&part) && !known.contains(part) {
            missing.insert(part.to_string());
        }
    }
    assert!(
        missing.is_empty(),
        "names of the spec without a catalog entry: {missing:?}"
    );
}

/// Every track with game code has a language file in both languages, and
/// both languages have the same files (0-52).
#[test]
fn chain_locales_exist_per_track() {
    let de: BTreeSet<String> = files("locales/de", ".ftl")
        .into_iter()
        .filter(|f| f.starts_with("chain_"))
        .collect();
    let en: BTreeSet<String> = files("locales/en", ".ftl")
        .into_iter()
        .filter(|f| f.starts_with("chain_"))
        .collect();
    // track J brings its own file with engine/buildkit
    let expected: BTreeSet<String> = "abceghijklmno"
        .chars()
        .map(|t| format!("chain_{t}.ftl"))
        .collect();
    assert_eq!(de, expected);
    assert_eq!(en, expected);
    for (lang, f) in de
        .iter()
        .map(|f| ("de", f))
        .chain(en.iter().map(|f| ("en", f)))
    {
        let text = read(&format!("locales/{lang}/{f}"));
        let track = &f["chain_".len()..f.len() - ".ftl".len()];
        // track J's file came with engine/buildkit and names its keys
        // after the engine (`build-*`); it keeps its own layout
        if track == "j" {
            continue;
        }
        if lang == "de" {
            assert!(
                text.starts_with(&format!("# Spur {}", track.to_uppercase())),
                "{f}"
            );
        }
        let mut keys = BTreeSet::new();
        for line in text.lines().filter(|l| l.contains(" = ")) {
            assert!(line.starts_with(&format!("chain-{track}-")), "{f}: {line}");
            let key = line.split(" = ").next().unwrap_or_default();
            assert!(keys.insert(key.to_string()), "{f}: {key} twice");
        }
    }
}

/// The chain keeps to the rules of the simulation: ordered maps only and
/// no floating point (the crate-wide lint covers arithmetic, this covers
/// types in the chain's own files).
#[test]
fn chain_code_is_deterministic() {
    for dir in ["crates/sim/src/chain", "crates/content/src/chain"] {
        for f in files(dir, ".rs") {
            let text = read(&format!("{dir}/{f}"));
            let code: String = text
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .collect::<Vec<_>>()
                .join("\n");
            for bad in ["HashMap", "HashSet", "f32", "f64"] {
                assert!(!code.contains(bad), "{dir}/{f} uses {bad}");
            }
        }
    }
}

/// No field of a chain command, event or value refers to a thing by a bare
/// number or text (0-02).
#[test]
fn chain_fields_use_typed_ids() {
    let things = [
        "site", "unit", "tour", "line", "voyage", "contract", "parcel", "firm", "citizen",
    ];
    let bare = ["u8", "u16", "u32", "u64", "i64", "String"];
    let mut found = Vec::new();
    for rel in [
        "crates/protocol/src/chain.rs",
        "crates/protocol/src/command.rs",
        "crates/protocol/src/event.rs",
    ] {
        for (n, line) in read(rel).lines().enumerate() {
            let l = line.trim().trim_start_matches("pub ");
            let Some((name, ty)) = l.split_once(": ") else {
                continue;
            };
            let ty = ty.trim_end_matches(',');
            let refers = name.ends_with("_id")
                || things
                    .iter()
                    .any(|t| name == *t || name.ends_with(&format!("_{t}")));
            if refers && bare.contains(&ty) {
                found.push(format!("{rel}:{}: {l}", n + 1));
            }
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}
