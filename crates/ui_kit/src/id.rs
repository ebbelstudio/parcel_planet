//! Fixed ids of UI elements: `<screen>.<area>.<element>`, lists add keys,
//! e.g. `finance.prices.state_2.parcel_m.tier`. Ids never change with text,
//! language or layout; tests and the control port address elements by them.

use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UiIdError {
    #[error("ui id {0:?} needs at least three parts: <screen>.<area>.<element>")]
    TooShort(String),
    #[error("ui id {0:?} may only contain a-z, 0-9 and _ between dots")]
    BadPart(String),
}

/// A validated UI id.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct UiId(String);

impl UiId {
    pub fn new(id: impl Into<String>) -> Result<Self, UiIdError> {
        let id = id.into();
        let parts: Vec<&str> = id.split('.').collect();
        if parts.len() < 3 {
            return Err(UiIdError::TooShort(id));
        }
        let valid = |p: &&str| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        if !parts.iter().all(valid) {
            return Err(UiIdError::BadPart(id));
        }
        Ok(Self(id))
    }

    /// Id of a child element, e.g. a list row or a tab of a tab bar.
    pub fn child(&self, part: impl fmt::Display) -> Result<Self, UiIdError> {
        Self::new(format!("{}.{part}", self.0))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The screen part (first segment).
    pub fn screen(&self) -> &str {
        self.0.split('.').next().unwrap_or_default()
    }
}

impl TryFrom<String> for UiId {
    type Error = UiIdError;
    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::new(s)
    }
}

impl From<UiId> for String {
    fn from(id: UiId) -> Self {
        id.0
    }
}

impl fmt::Display for UiId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Shorthand for ids written in code. Panics on an invalid id, which is a
/// programming error caught by the gallery test.
pub fn ui_id(id: &str) -> UiId {
    UiId::new(id).unwrap_or_else(|e| panic!("{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_spec_examples() {
        assert!(UiId::new("finance.prices.state_2.parcel_m.tier").is_ok());
        assert_eq!(ui_id("gallery.buttons.primary").screen(), "gallery");
    }

    #[test]
    fn rejects_bad_ids() {
        assert!(matches!(
            UiId::new("finance.prices"),
            Err(UiIdError::TooShort(_))
        ));
        assert!(matches!(
            UiId::new("Finance.prices.x"),
            Err(UiIdError::BadPart(_))
        ));
        assert!(matches!(
            UiId::new("finance..x"),
            Err(UiIdError::BadPart(_))
        ));
        assert!(serde_json::from_str::<UiId>("\"a.b\"").is_err());
    }

    #[test]
    fn child_ids() {
        let tabs = ui_id("finance.panel.tabs");
        assert_eq!(
            tabs.child("overview").unwrap().as_str(),
            "finance.panel.tabs.overview"
        );
        assert!(tabs.child("Bad").is_err());
    }
}
