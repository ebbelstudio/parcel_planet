//! Guards of track H of the shipment chain
//! (`docs/specs/sendungskette-abnahme/spur-h.md`): the terminal, voyage and
//! customs files hold no game values and no floats outside their tests.

use std::path::{Path, PathBuf};

const FILES: &[&str] = &["terminal.rs", "voyage.rs", "border.rs"];

/// Number literals allowed outside tests: neutral values and unit factors.
const ALLOWED: &[&str] = &["0", "1", "60", "1000"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Code lines of a file before its first `#[cfg(test)]`, without comments
/// and string literals.
fn code(file: &str) -> Vec<(usize, String)> {
    let rel = format!("crates/sim/src/chain/{file}");
    let text = std::fs::read_to_string(root().join(&rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("#[cfg(test)]") {
            break;
        }
        let mut kept = String::new();
        let mut in_str = false;
        let mut prev = ' ';
        let chars: Vec<char> = line.chars().collect();
        let mut k = 0;
        while k < chars.len() {
            let c = chars[k];
            if !in_str && c == '/' && chars.get(k + 1) == Some(&'/') {
                break;
            }
            if c == '"' && prev != '\\' {
                in_str = !in_str;
            } else if !in_str {
                kept.push(c);
            }
            prev = c;
            k += 1;
        }
        out.push((i + 1, kept));
    }
    out
}

/// Number literals of a code line, without `_` and type suffix.
fn numbers(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = line.chars().collect();
    let mut k = 0;
    while k < chars.len() {
        let starts = chars[k].is_ascii_digit()
            && (k == 0 || !(chars[k - 1].is_alphanumeric() || chars[k - 1] == '_'));
        if !starts {
            k += 1;
            continue;
        }
        let mut word = String::new();
        while k < chars.len() && (chars[k].is_alphanumeric() || chars[k] == '_') {
            word.push(chars[k]);
            k += 1;
        }
        let digits: String = word
            .split(['u', 'i'])
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|c| *c != '_')
            .collect();
        out.push(digits);
    }
    out
}

/// No game values in code: prices, minutes, wind and places come from data (H-60).
#[test]
fn track_h_has_no_game_values_in_code() {
    let mut found = Vec::new();
    for file in FILES {
        for (n, line) in code(file) {
            for num in numbers(&line) {
                if !ALLOWED.contains(&num.as_str()) {
                    found.push(format!("{file}:{n}: {num}"));
                }
            }
        }
    }
    assert!(found.is_empty(), "number literals outside tests: {found:#?}");
}

/// No floats in the logic of track H (H-61).
#[test]
fn track_h_has_no_floats() {
    for file in FILES {
        for (n, line) in code(file) {
            assert!(
                !line.contains("f32") && !line.contains("f64"),
                "{file}:{n} uses a float: {line}"
            );
        }
    }
}

#[test]
fn the_number_scan_finds_literals_and_skips_names() {
    assert_eq!(numbers("let x = a1 + 3_600_u64 * 2;"), ["3600", "2"]);
    assert!(numbers("E_SIM_0201 v2").is_empty());
    assert!(code("border.rs").iter().all(|(_, l)| !l.contains("E-SIM")));
}
