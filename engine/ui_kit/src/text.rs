//! Text references: components get a key and arguments, never finished
//! text. Numbers, money and game time are formatted by `l10n` in the active
//! language when the text is resolved.

use l10n::{Arg, Localizer};
use serde::{Deserialize, Serialize};

/// One argument of a text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextArg {
    Int(i64),
    /// A plain number with the grouping of the language.
    Number(i64),
    /// Money in hundredths of the game currency.
    Money(i64),
    /// A text that is not translated, e.g. a generated city or company name.
    Name(String),
    /// Another text key, resolved first (e.g. a weekday or tier name).
    Key(String),
    /// Game time: day, weekday 0..7, hour, minute.
    GameTime {
        day: u32,
        weekday: u8,
        hour: u8,
        minute: u8,
    },
}

/// A key with arguments.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextRef {
    pub key: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<(String, TextArg)>,
}

impl TextRef {
    pub fn key(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            args: Vec::new(),
        }
    }

    pub fn arg(mut self, name: impl Into<String>, value: TextArg) -> Self {
        self.args.push((name.into(), value));
        self
    }

    /// Resolve in the active language of `l10n`.
    pub fn resolve(&self, l10n: &Localizer) -> String {
        let formatted: Vec<(String, Formatted)> = self
            .args
            .iter()
            .map(|(name, arg)| {
                let value = match arg {
                    TextArg::Int(i) => Formatted::Int(*i),
                    TextArg::Number(n) => Formatted::Text(l10n.format_int(*n)),
                    TextArg::Money(c) => Formatted::Text(l10n.format_money(*c)),
                    TextArg::Name(s) => Formatted::Text(s.clone()),
                    TextArg::Key(k) => Formatted::Text(l10n.text(k, &[])),
                    TextArg::GameTime {
                        day,
                        weekday,
                        hour,
                        minute,
                    } => Formatted::Text(l10n.format_game_time(*day, *weekday, *hour, *minute)),
                };
                (name.clone(), value)
            })
            .collect();
        let args: Vec<(&str, Arg<'_>)> = formatted
            .iter()
            .map(|(n, v)| {
                let a = match v {
                    Formatted::Int(i) => Arg::Int(*i),
                    Formatted::Text(s) => Arg::Text(s.as_str()),
                };
                (n.as_str(), a)
            })
            .collect();
        l10n.text(&self.key, &args)
    }
}

enum Formatted {
    Int(i64),
    Text(String),
}

/// What a label shows: a translated text or a formatted value without a key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Label {
    Text(TextRef),
    Money(i64),
    Number(i64),
    GameTime {
        day: u32,
        weekday: u8,
        hour: u8,
        minute: u8,
    },
    /// Untranslated name (generated names, player input).
    Name(String),
}

impl Label {
    pub fn resolve(&self, l10n: &Localizer) -> String {
        match self {
            Label::Text(t) => t.resolve(l10n),
            Label::Money(c) => l10n.format_money(*c),
            Label::Number(n) => l10n.format_int(*n),
            Label::GameTime {
                day,
                weekday,
                hour,
                minute,
            } => l10n.format_game_time(*day, *weekday, *hour, *minute),
            Label::Name(s) => s.clone(),
        }
    }

    /// The text key, if this label has one (for the UI tree).
    pub fn key(&self) -> Option<&str> {
        match self {
            Label::Text(t) => Some(&t.key),
            _ => None,
        }
    }
}

impl From<TextRef> for Label {
    fn from(t: TextRef) -> Self {
        Label::Text(t)
    }
}

/// Shorthand: a label from a key without arguments.
pub fn t(key: &str) -> Label {
    Label::Text(TextRef::key(key))
}
