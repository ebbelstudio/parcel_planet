//! Guards of track O (docs/specs/sendungskette-abnahme/spur-o.md): the
//! state post is a firm like any other, without a special path.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(root().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// Code lines of a Rust file without line comments, lower case.
fn code_lines(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .enumerate()
        .map(|(i, l)| {
            let code = l.split("//").next().unwrap_or("");
            (i + 1, code.to_lowercase())
        })
        .filter(|(_, l)| !l.trim().is_empty())
        .collect()
}

fn findings(rel: &str, words: &[&str], allowed: impl Fn(&str) -> bool) -> Vec<String> {
    code_lines(&read(rel))
        .into_iter()
        .filter(|(_, l)| words.iter().any(|w| l.contains(w)) && !allowed(l))
        .map(|(n, l)| format!("{rel}:{n}: {}", l.trim()))
        .collect()
}

const STATE_POST_WORDS: &[&str] = &["state_post", "statepost", "staatspost"];

/// O-01: no chain logic asks whether a firm is the state post. Allowed:
/// the distributor lines in `chain/mod.rs`, the lookup in `handover.rs` and
/// `border.rs` (hand-over at the foreign post office).
#[test]
fn no_state_post_branch_in_chain_logic() {
    let dir = root().join("crates/sim/src/chain");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .expect("chain dir")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".rs"))
        .filter(|n| !["state_post.rs", "handover.rs", "border.rs", "testkit.rs"].contains(&n.as_str()))
        .map(|n| format!("crates/sim/src/chain/{n}"))
        .collect();
    files.push("crates/sim/src/game.rs".into());
    files.push("crates/sim/src/score.rs".into());
    let mut found = Vec::new();
    for f in &files {
        let is_mod = f.ends_with("chain/mod.rs");
        found.extend(findings(f, STATE_POST_WORDS, |l| {
            is_mod
                && (l.contains("pub mod state_post")
                    || l.contains("state_post::")
                    || l.contains("pub state_post:"))
        }));
    }
    for f in ["crates/sim/src/chain/handover.rs", "crates/sim/src/chain/border.rs"] {
        found.extend(findings(f, STATE_POST_WORDS, |l| {
            l.contains("state_post::state_post_of") || l.contains("state_post::country_of_state_post")
        }));
    }
    assert!(found.is_empty(), "state post special path:\n{}", found.join("\n"));
}

/// O-02, O-07: no command or refusal exists only for the state post, and
/// no command buys or takes over a firm.
#[test]
fn no_command_only_for_the_state_post() {
    let mut found = Vec::new();
    for f in ["crates/protocol/src/command.rs", "crates/protocol/src/reject.rs"] {
        found.extend(findings(f, STATE_POST_WORDS, |_| false));
        found.extend(findings(f, &["\"firm.buy\"", "\"firm.take_over\""], |_| false));
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// O-06: slowness follows from the timetable; the balance file has no
/// field that sets a delay or a transit time.
#[test]
fn state_post_balance_has_no_delay_field() {
    let text = read("balance/state_post.ron");
    let bad: Vec<&str> = text
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .filter_map(|l| l.split_once(':').map(|(k, _)| k.trim()))
        .filter(|k| ["delay", "penalty", "transit", "slow"].iter().any(|w| k.contains(w)))
        .collect();
    assert!(bad.is_empty(), "fields that set a delay: {bad:?}");
}

/// O-33, O-34: one decision logic for all AI firms, no branch on the state
/// post, and the AI never depends on the simulation.
#[test]
fn bots_have_no_state_post_branch_and_no_sim() {
    let found = findings(
        "crates/bots/src/lib.rs",
        &["is_state_post", "state_post_of", "country_of_state_post", "statepoststate", "staatspost"],
        |_| false,
    );
    assert!(found.is_empty(), "{}", found.join("\n"));
    let manifest = read("crates/bots/Cargo.toml");
    let deps = manifest.split("[dev-dependencies]").next().unwrap_or("");
    assert!(
        !deps.lines().any(|l| l.trim_start().starts_with("sim")),
        "bots must not depend on sim"
    );
}
