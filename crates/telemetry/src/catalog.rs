//! Fixed error codes `E-<SYSTEM>-<NUMBER>` and their catalog.
//!
//! The catalog lives in `crates/telemetry/error-codes.ron` and is compiled into the binary,
//! so every program can explain every code without extra files.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const CATALOG_SOURCE: &str = include_str!("../error-codes.ron");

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

    /// The catalog compiled into this binary.
    pub fn builtin() -> &'static Catalog {
        static CATALOG: OnceLock<Catalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            // The catalog is validated by a unit test; a broken catalog must never ship.
            Catalog::parse(CATALOG_SOURCE).unwrap_or_else(|err| panic!("{err}"))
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
        let catalog = Catalog::parse(CATALOG_SOURCE).expect("builtin catalog must parse");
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
}
