//! Guards over the crate's own files: D-41, D-47, D-48, D-50, D-51 and
//! D-54 of track D. This file names the banned words, so it skips itself.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Text files of the crate below `dir`, as (path relative to the crate, text).
fn files(dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs" || e == "toml" || e == "md") {
            let rel = path.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/");
            out.push((rel, std::fs::read_to_string(&path).unwrap()));
        }
    }
}

fn all_files() -> Vec<(String, String)> {
    let mut out = Vec::new();
    files(&root(), &mut out);
    out.retain(|(p, _)| p != "tests/source_rules.rs");
    assert!(out.iter().any(|(p, _)| p == "src/lib.rs"));
    out
}

/// Library sources: `src/` without the measuring program in `src/bin/`.
fn library_files() -> Vec<(String, String)> {
    all_files().into_iter().filter(|(p, _)| p.starts_with("src/") && !p.starts_with("src/bin/")).collect()
}

/// Places where `word` starts a word (case ignored); `_` and `::` count as
/// word boundaries, so `item_word` and `.word_x` are found too.
fn word_starts(text: &str, word: &str) -> Vec<usize> {
    let lower = text.to_lowercase();
    let w = word.to_lowercase();
    let bytes = lower.as_bytes();
    lower
        .match_indices(&w)
        .map(|(i, _)| i)
        .filter(|&i| i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
        .collect()
}

fn line_of(text: &str, at: usize) -> &str {
    let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[at..].find('\n').map_or(text.len(), |i| at + i);
    &text[start..end]
}

/// D-50: no game words anywhere in the crate. `postcard` is the name of the
/// binary format crate used by the save test, not a game word.
#[test]
fn d50_crate_speaks_no_game_words() {
    let words = ["parcel", "letter", "post", "firm", "customs", "coin", "chute", "scanner", "sort", "parcel planet"];
    for (path, text) in all_files() {
        for word in words {
            for at in word_starts(&text, word) {
                let line = line_of(&text, at);
                let allowed = word == "post" && text.to_lowercase()[at..].starts_with("postcard");
                assert!(allowed, "{path}: game word `{word}` in: {line}");
            }
        }
    }
}

/// D-41: no notion of being looked at; an unwatched network computes the
/// same times.
#[test]
fn d41_no_view_dependent_state() {
    for (path, text) in library_files() {
        for word in ["visible", "observed", "lod", "detail"] {
            assert!(word_starts(&text, word).is_empty(), "{path} mentions `{word}`");
        }
    }
}

/// D-47: no random iteration order, clock or random crate in the computation.
#[test]
fn d47_no_hidden_nondeterminism() {
    for (path, text) in library_files() {
        for word in ["HashMap", "HashSet", "Instant", "SystemTime", "rand::"] {
            assert!(!text.contains(word), "{path} uses `{word}`");
        }
    }
}

/// D-48: integers only.
#[test]
fn d48_integers_only() {
    let lib = std::fs::read_to_string(root().join("src/lib.rs")).unwrap();
    assert!(lib.contains("#![deny(clippy::float_arithmetic)]"));
    for (path, text) in library_files() {
        for word in ["f32", "f64"] {
            assert!(word_starts(&text, word).is_empty(), "{path} uses `{word}`");
        }
    }
}

/// D-51: the crate reads no files and holds no values of game parts.
#[test]
fn d51_reads_no_files() {
    for (path, text) in library_files() {
        for word in ["std::fs", "content/", "balance/", "locales/"] {
            assert!(!text.contains(word), "{path} mentions `{word}`");
        }
    }
}

/// D-54: documented interface with the rules in the head comment.
#[test]
fn d54_rules_are_documented() {
    let lib = std::fs::read_to_string(root().join("src/lib.rs")).unwrap();
    assert!(lib.contains("#![warn(missing_docs)]"));
    for rule in ["R1 ", "R2 ", "R3 ", "R4 ", "R5 ", "R6 ", "R7 ", "R8 ", "R9 ", "R10 "] {
        assert!(lib.contains(&format!("//! - **{rule}")), "rule {rule}missing in the head comment");
    }
}
