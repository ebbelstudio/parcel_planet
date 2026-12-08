//! Localization: all visible texts come from Fluent files in `locales/`,
//! numbers and money are formatted per language through ICU4X.
//!
//! Spec: `docs/specs/lokalisierung.md`.

mod check;
mod pseudo;

pub use check::{CheckReport, Issue, IssueKind, check_locales};
pub use pseudo::pseudolocalize;

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};
use icu_decimal::DecimalFormatter;
use icu_decimal::input::Decimal;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use unic_langid::LanguageIdentifier;

/// Languages shipped with the game. `qps` is the pseudo language for layout
/// tests and is generated from English at load time.
pub const LANGUAGES: [&str; 2] = ["de", "en"];
pub const PSEUDO_LANGUAGE: &str = "qps";
pub const FALLBACK_LANGUAGE: &str = "en";

/// Text keys used directly by this crate's formatters.
pub fn code_keys() -> Vec<String> {
    let mut keys = vec![
        "money-amount".to_string(),
        "money-currency-name".to_string(),
        "time-game".to_string(),
    ];
    keys.extend((0..7).map(|d| format!("time-weekday-{d}")));
    keys.extend((0..7).map(|d| format!("time-weekday-short-{d}")));
    keys
}

#[derive(Debug, thiserror::Error)]
pub enum L10nError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("syntax error in {path}: {message}")]
    Syntax { path: PathBuf, message: String },
    #[error("duplicate key {key} in language {lang} ({path})")]
    DuplicateKey {
        lang: String,
        key: String,
        path: PathBuf,
    },
    #[error("unknown language {0}")]
    UnknownLanguage(String),
}

/// A text argument.
pub enum Arg<'a> {
    Int(i64),
    Text(&'a str),
}

struct Language {
    bundle: FluentBundle<FluentResource>,
    decimal: DecimalFormatter,
}

/// Holds all languages; the active one can be switched at run time without
/// a restart.
pub struct Localizer {
    languages: BTreeMap<String, Language>,
    active: String,
}

impl Localizer {
    /// Load `de` and `en` from `<dir>/<lang>/*.ftl` and build `qps` from `en`.
    pub fn load(dir: &Path) -> Result<Self, L10nError> {
        let mut languages = BTreeMap::new();
        for lang in LANGUAGES {
            let sources = read_language(dir, lang)?;
            languages.insert(lang.to_string(), build_language(lang, &sources, false)?);
        }
        let en = read_language(dir, FALLBACK_LANGUAGE)?;
        languages.insert(
            PSEUDO_LANGUAGE.to_string(),
            build_language(PSEUDO_LANGUAGE, &en, true)?,
        );
        Ok(Self {
            languages,
            active: FALLBACK_LANGUAGE.to_string(),
        })
    }

    pub fn languages(&self) -> impl Iterator<Item = &str> {
        self.languages.keys().map(String::as_str)
    }

    pub fn active(&self) -> &str {
        &self.active
    }

    pub fn set_language(&mut self, lang: &str) -> Result<(), L10nError> {
        if !self.languages.contains_key(lang) {
            return Err(L10nError::UnknownLanguage(lang.to_string()));
        }
        self.active = lang.to_string();
        Ok(())
    }

    /// Text for `key` in the active language. A missing key is logged and
    /// shown as `[key]`, so it is visible but never crashes the game.
    pub fn text(&self, key: &str, args: &[(&str, Arg<'_>)]) -> String {
        let lang = &self.languages[&self.active];
        let Some(msg) = lang.bundle.get_message(key) else {
            tracing::warn!(code = "E-L10N-0001", key, lang = %self.active, "missing text key");
            return format!("[{key}]");
        };
        let Some(pattern) = msg.value() else {
            tracing::warn!(code = "E-L10N-0002", key, lang = %self.active, "text key has no value");
            return format!("[{key}]");
        };
        let mut fargs = FluentArgs::new();
        for (name, value) in args {
            match value {
                Arg::Int(i) => fargs.set(*name, FluentValue::from(*i)),
                Arg::Text(t) => fargs.set(*name, FluentValue::from(*t)),
            }
        }
        let mut errors = Vec::new();
        let text = lang
            .bundle
            .format_pattern(pattern, Some(&fargs), &mut errors);
        if !errors.is_empty() {
            tracing::warn!(code = "E-L10N-0003", key, ?errors, "text formatting errors");
        }
        text.into_owned()
    }

    /// Format an integer with the grouping of the active language.
    pub fn format_int(&self, value: i64) -> String {
        self.languages[&self.active]
            .decimal
            .format(&Decimal::from(value))
            .to_string()
    }

    /// Format money given in cents, e.g. `1.234,56 C` in German.
    pub fn format_money(&self, cents: i64) -> String {
        let mut d = Decimal::from(cents);
        d.multiply_pow10(-2);
        let amount = self.languages[&self.active].decimal.format(&d).to_string();
        self.text("money-amount", &[("amount", Arg::Text(&amount))])
    }

    /// Format a game time (day number, weekday 0..7, hour, minute).
    pub fn format_game_time(&self, day: u32, weekday: u8, hour: u8, minute: u8) -> String {
        let weekday_key = format!("time-weekday-{weekday}");
        let weekday_text = self.text(&weekday_key, &[]);
        let clock = format!("{hour:02}:{minute:02}");
        self.text(
            "time-game",
            &[
                ("weekday", Arg::Text(&weekday_text)),
                ("day", Arg::Int(i64::from(day))),
                ("clock", Arg::Text(&clock)),
            ],
        )
    }
}

/// All `.ftl` files of one language, sorted by path.
pub(crate) fn read_language(dir: &Path, lang: &str) -> Result<Vec<(PathBuf, String)>, L10nError> {
    let lang_dir = dir.join(lang);
    let entries = std::fs::read_dir(&lang_dir).map_err(|source| L10nError::Io {
        path: lang_dir.clone(),
        source,
    })?;
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|e| e == "ftl"))
        .collect();
    paths.sort();
    paths
        .into_iter()
        .map(|p| {
            std::fs::read_to_string(&p)
                .map(|s| (p.clone(), s))
                .map_err(|source| L10nError::Io { path: p, source })
        })
        .collect()
}

fn build_language(
    lang: &str,
    sources: &[(PathBuf, String)],
    pseudo: bool,
) -> Result<Language, L10nError> {
    let langid: LanguageIdentifier = if pseudo { FALLBACK_LANGUAGE } else { lang }
        .parse()
        .map_err(|_| L10nError::UnknownLanguage(lang.to_string()))?;
    let mut bundle = FluentBundle::new_concurrent(vec![langid]);
    // Unicode isolation marks around arguments confuse logs and tests; the
    // UI only shows left-to-right languages for now.
    bundle.set_use_isolating(false);
    for (path, source) in sources {
        let source = if pseudo {
            pseudolocalize_ftl(source)
        } else {
            source.clone()
        };
        let resource = FluentResource::try_new(source).map_err(|(_, errs)| L10nError::Syntax {
            path: path.clone(),
            message: format!("{errs:?}"),
        })?;
        bundle.add_resource(resource).map_err(|errs| {
            let key = errs
                .iter()
                .find_map(|e| match e {
                    fluent_bundle::FluentError::Overriding { id, .. } => Some(id.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            L10nError::DuplicateKey {
                lang: lang.to_string(),
                key,
                path: path.clone(),
            }
        })?;
    }
    let locale: icu_locale_core::Locale = if pseudo { FALLBACK_LANGUAGE } else { lang }
        .parse()
        .map_err(|_| L10nError::UnknownLanguage(lang.to_string()))?;
    let decimal = DecimalFormatter::try_new(locale.into(), Default::default())
        .map_err(|_| L10nError::UnknownLanguage(lang.to_string()))?;
    Ok(Language { bundle, decimal })
}

/// Pseudo-localize the values of an FTL source, keeping keys, comments and
/// placeables intact.
fn pseudolocalize_ftl(source: &str) -> String {
    source
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if trimmed.starts_with('#') || trimmed.is_empty() {
                return line.to_string();
            }
            if let Some((key, value)) = line.split_once(" = ")
                && !key.starts_with(' ')
            {
                return format!("{key} = {}", pseudolocalize(value));
            }
            if line.starts_with(' ')
                && !trimmed.starts_with('[')
                && !trimmed.starts_with('*')
                && !trimmed.starts_with('}')
            {
                return pseudolocalize(line);
            }
            line.to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn locales() -> Localizer {
        Localizer::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../locales")).unwrap()
    }

    #[test]
    fn switches_language_without_restart() {
        let mut l = locales();
        l.set_language("de").unwrap();
        let de = l.format_money(123_456);
        l.set_language("en").unwrap();
        let en = l.format_money(123_456);
        assert_eq!(de, "1.234,56 C");
        assert_eq!(en, "1,234.56 C");
        assert!(l.set_language("xx").is_err());
    }

    #[test]
    fn missing_key_is_visible_not_fatal() {
        let l = locales();
        assert_eq!(l.text("does-not-exist", &[]), "[does-not-exist]");
    }

    #[test]
    fn pseudo_language_is_longer() {
        let mut l = locales();
        l.set_language("en").unwrap();
        let en = l.text(
            "reject-vehicle-buy-insufficient-funds",
            &[("needed", Arg::Text("10")), ("available", Arg::Text("5"))],
        );
        l.set_language(PSEUDO_LANGUAGE).unwrap();
        let qps = l.text(
            "reject-vehicle-buy-insufficient-funds",
            &[("needed", Arg::Text("10")), ("available", Arg::Text("5"))],
        );
        assert!(
            qps.chars().count() >= en.chars().count() * 13 / 10,
            "{en} / {qps}"
        );
        assert!(qps.contains("10") && qps.contains('5'));
    }

    #[test]
    fn game_time_format() {
        let mut l = locales();
        l.set_language("de").unwrap();
        assert_eq!(l.format_game_time(3, 0, 7, 5), "Montag, Tag 3, 07:05");
    }
}

#[cfg(test)]
mod send_sync {
    /// The UI shares one Localizer between threads (Bevy resources).
    #[test]
    fn localizer_is_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<super::Localizer>();
    }
}
