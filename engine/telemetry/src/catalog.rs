//! Fixed error codes `E-<SYSTEM>-<NUMBER>` and their catalog.
//!
//! The engine's own codes live in `engine/telemetry/error-codes.ron`. A game adds its
//! codes once at program start with [`Catalog::add_codes`]; both are compiled into the
//! binary, so every program can explain every code without extra files.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Serialize};

/// Error codes of the engine crates (telemetry, control, l10n).
pub const ENGINE_CODES: &str = include_str!("../error-codes.ron");

/// Code lists added by the program, merged into [`Catalog::builtin`] on first use.
static ADDED: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());
static BUILTIN: OnceLock<Catalog> = OnceLock::new();

/// One documented error code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogEntry {
    pub code: String,
    pub system: String,
    pub summary: String,
    pub details: String,
}

/// All documented error codes, sorted by code.
#[derive(Debug)]
pub struct Catalog {
    entries: Vec<CatalogEntry>,
    index: HashMap<String, usize>,
}

impl Catalog {
    /// Parses a catalog and validates format and uniqueness of every code.
    pub fn parse(source: &str) -> Result<Self, String> {
        let entries: Vec<CatalogEntry> =
            ron::from_str(source).map_err(|err| format!("error-codes.ron: {err}"))?;
        let mut index = HashMap::with_capacity(entries.len());
        for (i, entry) in entries.iter().enumerate() {
            if !is_valid_code(&entry.code) {
                return Err(format!("error-codes.ron: malformed code {:?}", entry.code));
            }
            if entry.summary.trim().is_empty() || entry.details.trim().is_empty() {
                return Err(format!(
                    "error-codes.ron: {} has no explanation",
                    entry.code
                ));
            }
            if index.insert(entry.code.clone(), i).is_some() {
                return Err(format!("error-codes.ron: duplicate code {}", entry.code));
            }
        }
        if entries.windows(2).any(|w| w[0].code >= w[1].code) {
            return Err("error-codes.ron: codes must be sorted".to_owned());
        }
        Ok(Self { entries, index })
    }

    /// Adds the program's own codes (a RON list like `error-codes.ron`). Call once at
    /// program start, before anything logs; adding the same list again is a no-op.
    pub fn add_codes(source: &'static str) -> Result<(), String> {
        let mut added = ADDED.lock().unwrap_or_else(|e| e.into_inner());
        if added.iter().any(|s| std::ptr::eq(*s, source) || *s == source) {
            return Ok(());
        }
        if BUILTIN.get().is_some() {
            return Err("error codes added after the catalog was first used".to_owned());
        }
        added.push(source);
        Ok(())
    }

    /// Merges several catalogs; codes must not repeat across them.
    pub fn merge(sources: &[&str]) -> Result<Self, String> {
        let mut entries = Vec::new();
        for source in sources {
            entries.extend(Catalog::parse(source)?.entries);
        }
        entries.sort_by(|a, b| a.code.cmp(&b.code));
        let mut index = HashMap::with_capacity(entries.len());
        for (i, entry) in entries.iter().enumerate() {
            if index.insert(entry.code.clone(), i).is_some() {
                return Err(format!("error-codes.ron: duplicate code {}", entry.code));
            }
        }
        Ok(Self { entries, index })
    }

    /// The engine's codes plus every list added with [`Catalog::add_codes`].
    pub fn builtin() -> &'static Catalog {
        BUILTIN.get_or_init(|| {
            let added = ADDED.lock().unwrap_or_else(|e| e.into_inner());
            let mut sources = vec![ENGINE_CODES];
            sources.extend(added.iter().copied());
            // Every list is validated by a unit test; a broken catalog must never ship.
            Catalog::merge(&sources).unwrap_or_else(|err| panic!("{err}"))
        })
    }

    pub fn get(&self, code: &str) -> Option<&CatalogEntry> {
        self.index.get(code).map(|&i| &self.entries[i])
    }

    pub fn contains(&self, code: &str) -> bool {
        self.index.contains_key(code)
    }

    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }
}

/// Checks the shape `E-<SYSTEM>-<NUMBER>`: system starts with an upper-case ASCII letter and
/// continues with upper-case letters or digits (`L10N`), number with four digits.
pub fn is_valid_code(code: &str) -> bool {
    let mut parts = code.split('-');
    let (Some("E"), Some(system), Some(number), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    system
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_uppercase())
        && system
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        && number.len() == 4
        && number.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_valid() {
        let catalog = Catalog::parse(ENGINE_CODES).expect("engine catalog must parse");
        assert!(catalog.contains("E-CRASH-0001"));
        assert!(catalog.get("E-TEL-0003").is_some());
    }

    #[test]
    fn code_format() {
        assert!(is_valid_code("E-SIM-0012"));
        assert!(is_valid_code("E-L10N-0001"));
        assert!(!is_valid_code("E-1SIM-0001"));
        assert!(!is_valid_code("E-SIM-12"));
        assert!(!is_valid_code("E-sim-0012"));
        assert!(!is_valid_code("W-SIM-0012"));
        assert!(!is_valid_code("E-SIM-0012-1"));
        assert!(!is_valid_code("E--0012"));
    }

    #[test]
    fn rejects_duplicates_and_bad_codes() {
        let dup = r#"[(code:"E-A-0001",system:"a",summary:"x",details:"y"),
                      (code:"E-A-0001",system:"a",summary:"x",details:"y")]"#;
        assert!(Catalog::parse(dup).unwrap_err().contains("duplicate"));
        let bad = r#"[(code:"E-A-1",system:"a",summary:"x",details:"y")]"#;
        assert!(Catalog::parse(bad).unwrap_err().contains("malformed"));
    }

    #[test]
    fn merge_sorts_and_rejects_codes_in_two_lists() {
        let a = r#"[(code:"E-B-0001",system:"b",summary:"x",details:"y")]"#;
        let b = r#"[(code:"E-A-0001",system:"a",summary:"x",details:"y")]"#;
        let merged = Catalog::merge(&[a, b]).unwrap();
        assert_eq!(merged.entries()[0].code, "E-A-0001");
        assert!(Catalog::merge(&[a, a]).unwrap_err().contains("duplicate"));
    }
}
