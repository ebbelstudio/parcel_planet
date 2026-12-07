//! Build check for language files: every key exists in all languages, every
//! key used by code or data exists, unused keys are reported.

use crate::{LANGUAGES, read_language};
use fluent_syntax::ast::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IssueKind {
    /// Syntax error or unreadable file.
    Broken,
    /// Key exists in one language but not in another.
    MissingInLanguage,
    /// Key used by code or data but missing everywhere it is needed.
    MissingRequired,
    /// Key exists but nothing known uses it (warning).
    Unused,
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub kind: IssueKind,
    pub lang: String,
    pub key: String,
    pub file: Option<PathBuf>,
    pub message: String,
}

#[derive(Debug, Default)]
pub struct CheckReport {
    pub errors: Vec<Issue>,
    pub warnings: Vec<Issue>,
}

impl CheckReport {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Check the language files in `dir` against the keys that code and data use.
///
/// `known_prefixes` are key prefixes owned by systems that this check cannot
/// see yet (for example `ui-` for the UI kit); keys with these prefixes are
/// never reported as unused.
pub fn check_locales(
    dir: &Path,
    required: &BTreeSet<String>,
    known_prefixes: &[&str],
) -> CheckReport {
    let mut report = CheckReport::default();
    let mut keys: BTreeMap<&str, BTreeMap<String, PathBuf>> = BTreeMap::new();
    for lang in LANGUAGES {
        let mut lang_keys = BTreeMap::new();
        match read_language(dir, lang) {
            Ok(files) => {
                for (path, source) in files {
                    match fluent_syntax::parser::parse(source.as_str()) {
                        Ok(res) => collect(&res.body, &path, &mut lang_keys),
                        Err((res, errs)) => {
                            collect(&res.body, &path, &mut lang_keys);
                            report.errors.push(Issue {
                                kind: IssueKind::Broken,
                                lang: lang.into(),
                                key: String::new(),
                                file: Some(path.clone()),
                                message: format!("{errs:?}"),
                            });
                        }
                    }
                }
            }
            Err(e) => report.errors.push(Issue {
                kind: IssueKind::Broken,
                lang: lang.into(),
                key: String::new(),
                file: None,
                message: e.to_string(),
            }),
        }
        keys.insert(lang, lang_keys);
    }

    let all: BTreeSet<&String> = keys.values().flat_map(|m| m.keys()).collect();
    for key in &all {
        for lang in LANGUAGES {
            if !keys[lang].contains_key(*key) {
                let file = keys.values().find_map(|m| m.get(*key).cloned());
                report.errors.push(Issue {
                    kind: IssueKind::MissingInLanguage,
                    lang: lang.into(),
                    key: (*key).clone(),
                    file,
                    message: format!("key {key} is missing in language {lang}"),
                });
            }
        }
        if !required.contains(*key) && !known_prefixes.iter().any(|p| key.starts_with(p)) {
            report.warnings.push(Issue {
                kind: IssueKind::Unused,
                lang: String::new(),
                key: (*key).clone(),
                file: keys.values().find_map(|m| m.get(*key).cloned()),
                message: format!("key {key} is not used by code or data"),
            });
        }
    }
    for key in required {
        for lang in LANGUAGES {
            if !keys[lang].contains_key(key) {
                report.errors.push(Issue {
                    kind: IssueKind::MissingRequired,
                    lang: lang.into(),
                    key: key.clone(),
                    file: None,
                    message: format!("key {key} is used but missing in language {lang}"),
                });
            }
        }
    }
    report
}

fn collect(body: &[Entry<&str>], path: &Path, out: &mut BTreeMap<String, PathBuf>) {
    for entry in body {
        if let Entry::Message(m) = entry {
            out.insert(m.id.name.to_string(), path.to_path_buf());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, lang: &str, body: &str) {
        std::fs::create_dir_all(dir.join(lang)).unwrap();
        std::fs::write(dir.join(lang).join("test.ftl"), body).unwrap();
    }

    #[test]
    fn missing_english_key_fails() {
        let dir = std::env::temp_dir().join(format!("pp-l10n-check-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write(&dir, "de", "a-one = Eins\na-two = Zwei\n");
        write(&dir, "en", "a-one = One\n");
        let required: BTreeSet<String> = ["a-one".to_string(), "a-three".to_string()].into();
        let report = check_locales(&dir, &required, &[]);
        assert!(!report.is_ok());
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.kind == IssueKind::MissingInLanguage
                    && i.key == "a-two"
                    && i.lang == "en")
        );
        assert!(
            report
                .errors
                .iter()
                .any(|i| i.kind == IssueKind::MissingRequired && i.key == "a-three")
        );
        assert!(
            report
                .warnings
                .iter()
                .any(|i| i.kind == IssueKind::Unused && i.key == "a-two")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
