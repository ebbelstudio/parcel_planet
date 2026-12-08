//! Build checks of the UI spec: no hard-coded colors or visible strings in
//! UI code, and every text key used by UI code exists in all languages.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Rust files of the kit's widgets and the client.
fn ui_sources() -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    for dir in ["engine/ui_kit/src/widgets", "crates/client/src"] {
        collect(&root().join(dir), &mut out);
    }
    assert!(!out.is_empty(), "no ui sources found");
    out
}

fn collect(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            out.push((p.clone(), std::fs::read_to_string(&p).unwrap()));
        }
    }
}

fn is_hex_color(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 7 && b[0] == b'#' && b[1..7].iter().all(u8::is_ascii_hexdigit)
}

#[test]
fn no_hard_coded_colors_or_texts() {
    // Raw colors are only allowed where tokens are converted to Bevy colors
    // and in the client's token tests, which compare the file with the spec.
    let color_ok = ["theme.rs", "tokens.rs"];
    let mut problems = Vec::new();
    for (path, src) in ui_sources() {
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        for (n, line) in src.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            let at = format!("{}:{}", path.display(), n + 1);
            if !color_ok.contains(&name.as_str()) {
                if code.contains("Color::srgb")
                    || code.contains("Color::linear_rgb")
                    || code.contains("Color::hsl")
                {
                    problems.push(format!("{at}: color constructor outside theme"));
                }
                if code.split('"').skip(1).step_by(2).any(is_hex_color) {
                    problems.push(format!("{at}: hex color literal"));
                }
            }
            if code.contains("Text::new(\"") || code.contains("Text(\"") {
                problems.push(format!("{at}: visible string literal, use a text key"));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// Text keys written literally in UI code: `"ui-..."`, `"price-tier-..."`.
fn used_keys() -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for (_, src) in ui_sources() {
        for literal in src.split('"').skip(1).step_by(2) {
            let is_key = literal.starts_with("ui-")
                || literal.starts_with("money-")
                || literal.starts_with("time-");
            if is_key
                && literal
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                keys.insert(literal.to_string());
            }
        }
    }
    keys
}

#[test]
fn used_text_keys_exist_in_all_languages() {
    let keys = used_keys();
    assert!(
        keys.contains("ui-common-close"),
        "key scan finds nothing: {keys:?}"
    );
    let report = l10n::check_locales(
        &root().join("locales"),
        &keys,
        &[
            "ui-",
            "goods-",
            "parcel-",
            "addon-",
            "price-",
            "reject-",
            "manufacturer-",
            "vehicle-",
            "building-",
            "money-",
            "time-",
            "game-",
            "start-",
        ],
    );
    let errors: Vec<String> = report.errors.iter().map(|i| i.message.clone()).collect();
    assert!(errors.is_empty(), "{}", errors.join("\n"));
}

#[test]
fn every_ui_text_has_both_languages() {
    let read = |lang: &str| -> BTreeSet<String> {
        std::fs::read_to_string(root().join("locales").join(lang).join("ui.ftl"))
            .unwrap()
            .lines()
            .filter_map(|l| l.split_once(" = ").map(|(k, _)| k.trim().to_string()))
            .filter(|k| !k.starts_with('#') && !k.starts_with(' '))
            .collect()
    };
    assert_eq!(read("de"), read("en"));
}
