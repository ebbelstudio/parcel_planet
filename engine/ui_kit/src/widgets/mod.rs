//! Bevy layer of the UI kit (feature `bevy`).
//!
//! Screens are built from the functions in [`build`]; they return bundles and
//! never set colors, sizes or text themselves. Using a control emits
//! [`UiActivatedMsg`]; the client turns that into a command. The test
//! interface drives the same controls through [`UiInputMsg`] and reads
//! [`tree::ui_tree`].

pub mod behavior;
pub mod build;
pub mod input;
pub mod style;
pub mod theme;
pub mod tree;

use crate::id::UiId;
use crate::model::{ComponentKind, Intent, RangeModel, UiActivated, UiInput};
use crate::text::Label;
use crate::tokens::{ColorToken, FontSize, FontWeight, Tokens};
use bevy::prelude::*;
use std::path::PathBuf;

pub use input::{CharSet, InputSpec, UiSetText, UiTextValue, text_input};
pub use style::{ButtonVariant, HudTone, SlantSide, Status, Styled};
pub use theme::{L10n, Theme, UiSettings};

/// Identity of a kit element: its fixed id and component kind.
#[derive(Component, Clone, Debug)]
pub struct UiElement {
    pub id: Option<UiId>,
    pub kind: ComponentKind,
}

impl UiElement {
    pub fn new(id: UiId, kind: ComponentKind) -> Self {
        Self { id: Some(id), kind }
    }

    pub fn anonymous(kind: ComponentKind) -> Self {
        Self { id: None, kind }
    }
}

/// What using this control asks for.
#[derive(Component, Clone, Debug)]
pub struct UiIntent(pub Intent);

/// Current value of a value control (toggle 0/1, slider, selected index,
/// progress in per mille).
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiValue(pub i64);

/// Range of a slider or number input.
#[derive(Component, Clone, Copy, Debug)]
pub struct UiRange(pub RangeModel);

/// Index of a segment or tab inside its group.
#[derive(Component, Clone, Copy, Debug)]
pub struct ChoiceIndex(pub usize);

/// A page shown when tab `index` of the tab bar `tabs` is selected.
#[derive(Component, Clone, Debug)]
pub struct TabPage {
    pub tabs: UiId,
    pub index: usize,
}

/// Using this control hides the element with this id (dialog close, toast close).
#[derive(Component, Clone, Debug)]
pub struct Dismisses(pub UiId);

/// Explanation shown in a tooltip while hovering ("woraus entsteht diese Zahl").
#[derive(Component, Clone, Debug)]
pub struct Explain(pub Label);

/// Translated text of a node. Resolved again when the language changes.
#[derive(Component, Clone, Debug)]
pub struct UiText {
    pub label: Label,
    pub size: FontSize,
    pub weight: FontWeight,
    pub color: ColorToken,
    /// Fixed digit width for numbers.
    pub tabular: bool,
}

impl UiText {
    pub fn new(label: impl Into<Label>) -> Self {
        Self {
            label: label.into(),
            size: FontSize::M,
            weight: FontWeight::Regular,
            color: ColorToken::TextPrimary,
            tabular: false,
        }
    }

    pub fn size(mut self, size: FontSize) -> Self {
        self.size = size;
        self
    }

    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }

    pub fn color(mut self, color: ColorToken) -> Self {
        self.color = color;
        self
    }

    pub fn tabular(mut self) -> Self {
        self.tabular = true;
        self
    }
}

/// An icon from the icon font, by name.
#[derive(Component, Clone, Debug)]
pub struct UiIcon {
    pub name: String,
    pub large: bool,
    pub color: ColorToken,
}

/// Input from the test interface (or any other source), addressed by id.
#[derive(Message, Clone, Debug)]
pub struct UiInputMsg(pub UiInput);

/// A control was used. The client turns this into a command.
#[derive(Message, Clone, Debug)]
pub struct UiActivatedMsg(pub UiActivated);

/// Where the kit finds its files.
#[derive(Clone, Debug)]
pub struct UiKitPlugin {
    pub locales_dir: PathBuf,
    pub assets_dir: PathBuf,
    /// The game's design tokens (its own token file, parsed).
    pub tokens: Tokens,
    pub settings: UiSettings,
}

impl Plugin for UiKitPlugin {
    fn build(&self, app: &mut App) {
        let localizer = l10n::Localizer::load(&self.locales_dir).unwrap_or_else(|e| {
            panic!(
                "cannot load locales from {}: {e}",
                self.locales_dir.display()
            )
        });
        let tokens = self.tokens.clone();
        let assets_dir = self.assets_dir.clone();
        let theme = {
            let assets = app.world().resource::<AssetServer>();
            Theme::new(tokens, &assets_dir, assets)
        };
        if !app.is_plugin_added::<bevy::ui_widgets::ButtonPlugin>() {
            app.add_plugins(bevy::ui_widgets::UiWidgetsPlugins);
        }
        app.insert_resource(theme)
            .insert_resource(L10n(localizer))
            .insert_resource(self.settings.clone())
            .add_message::<UiInputMsg>()
            .add_message::<UiActivatedMsg>();
        behavior::register(app);
        input::register(app);
    }
}
