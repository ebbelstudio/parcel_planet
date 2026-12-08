//! UI kit for Bevy games (engine crate, no game knowledge). Spec in Parcel
//! Planet: `docs/specs/ui-designsystem.md`.
//!
//! - [`tokens`]: design tokens from the game's token file, the only source of colors and sizes.
//! - [`id`]: fixed element ids for tests and the control port.
//! - [`text`]: text keys with arguments, resolved through `l10n`.
//! - [`model`]: window-free model: component kinds, intents (commands), test
//!   input, the UI tree and the value logic of controls.
//! - `widgets` (feature `bevy`): the components as Bevy UI.

pub mod id;
pub mod model;
pub mod text;
pub mod tokens;

#[cfg(feature = "bevy")]
pub mod widgets;

pub use id::{UiId, ui_id};
pub use model::{ComponentKind, Intent, UiActivated, UiInput, UiNode, UiTree};
pub use text::{Label, TextArg, TextRef, t};
pub use tokens::Tokens;
