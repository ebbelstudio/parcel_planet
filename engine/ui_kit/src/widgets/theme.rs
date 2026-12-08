//! Bevy resources of the kit: theme (tokens as Bevy types, fonts, icons),
//! localization and the player's UI settings.

use crate::tokens::{FontWeight as KitWeight, Rgba, Shadow, Tokens};
use bevy::prelude::*;
use bevy::text::{FontFeatureTag, FontFeatures, FontSource, FontWeight};
use std::collections::BTreeMap;
use std::path::Path;

pub fn color(c: Rgba) -> Color {
    Color::srgba_u8(c.r, c.g, c.b, c.a)
}

fn shadow_style(s: Shadow) -> ShadowStyle {
    ShadowStyle {
        color: color(s.color),
        x_offset: Val::Px(f32::from(s.x)),
        y_offset: Val::Px(f32::from(s.y)),
        spread_radius: Val::Px(f32::from(s.spread)),
        blur_radius: Val::Px(f32::from(s.blur)),
    }
}

/// Tokens plus loaded fonts and the icon glyph table.
#[derive(Resource)]
pub struct Theme {
    pub tokens: Tokens,
    pub shadow_panel: ShadowStyle,
    pub shadow_popup: ShadowStyle,
    fonts: [Option<Handle<Font>>; 3],
    icon_font: Option<Handle<Font>>,
    icons: BTreeMap<String, char>,
}

impl Theme {
    /// Build the theme. Font files that are missing fall back to the engine
    /// font with a warning, so a fresh checkout still runs.
    pub fn new(tokens: Tokens, assets_dir: &Path, assets: &AssetServer) -> Self {
        let load = |rel: &str| -> Option<Handle<Font>> {
            if assets_dir.join(rel).is_file() {
                Some(assets.load(rel.to_string()))
            } else {
                warn!(
                    code = "E-UI-0010",
                    file = rel,
                    "font file missing, using fallback font"
                );
                None
            }
        };
        let fonts = [
            load(tokens.font_file(KitWeight::Regular)),
            load(tokens.font_file(KitWeight::SemiBold)),
            load(tokens.font_file(KitWeight::Bold)),
        ];
        let icon_font = load(&tokens.font_files.icons);
        let icons = load_icon_table(
            &assets_dir
                .join(&tokens.font_files.icons)
                .with_extension("ron"),
        );
        Self {
            shadow_panel: shadow_style(tokens.shadow_panel),
            shadow_popup: shadow_style(tokens.shadow_popup),
            tokens,
            fonts,
            icon_font,
            icons,
        }
    }

    /// Theme without fonts, for tests without an asset server.
    pub fn headless(tokens: Tokens) -> Self {
        Self {
            shadow_panel: shadow_style(tokens.shadow_panel),
            shadow_popup: shadow_style(tokens.shadow_popup),
            tokens,
            fonts: [None, None, None],
            icon_font: None,
            icons: BTreeMap::new(),
        }
    }

    pub fn text_font(&self, size_px: u16, weight: KitWeight, tabular: bool) -> TextFont {
        let (slot, w) = match weight {
            KitWeight::Regular => (0, FontWeight::NORMAL),
            KitWeight::SemiBold => (1, FontWeight::SEMIBOLD),
            KitWeight::Bold => (2, FontWeight::BOLD),
        };
        let mut font = TextFont {
            font: self.fonts[slot]
                .clone()
                .map_or_else(FontSource::default, FontSource::Handle),
            font_size: bevy::text::FontSize::Px(f32::from(size_px)),
            weight: w,
            ..default()
        };
        if tabular {
            // Fixed digit width for all numbers (spec: "Zahlen immer mit fester Ziffernbreite").
            font.font_features = FontFeatures::builder()
                .enable(FontFeatureTag::TABULAR_FIGURES)
                .build();
        }
        font
    }

    pub fn icon_font(&self, size_px: u16) -> TextFont {
        TextFont {
            font: self
                .icon_font
                .clone()
                .map_or_else(FontSource::default, FontSource::Handle),
            font_size: bevy::text::FontSize::Px(f32::from(size_px)),
            ..default()
        }
    }

    /// Glyph for an icon name, empty if the icon font or table is missing.
    pub fn icon(&self, name: &str) -> String {
        if self.icon_font.is_none() {
            return String::new();
        }
        match self.icons.get(name) {
            Some(c) => c.to_string(),
            None => {
                warn!(code = "E-UI-0011", icon = name, "unknown icon");
                String::new()
            }
        }
    }
}

/// `name: "e9a0"` pairs generated from the icon font's CSS.
fn load_icon_table(path: &Path) -> BTreeMap<String, char> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return BTreeMap::new();
    };
    match ron::from_str::<BTreeMap<String, String>>(&text) {
        Ok(map) => map
            .into_iter()
            .filter_map(|(k, v)| {
                u32::from_str_radix(&v, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .map(|c| (k, c))
            })
            .collect(),
        Err(e) => {
            warn!(code = "E-UI-0012", error = %e, "icon table unreadable");
            BTreeMap::new()
        }
    }
}

/// Localization shared by all screens.
#[derive(Resource)]
pub struct L10n(pub l10n::Localizer);

/// Settings the player can change at run time.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct UiSettings {
    pub language: String,
    /// 0.75 ..= 2.0
    pub scale: f32,
    /// Dev mode: missing ids and clipped texts are logged as errors.
    pub dev_mode: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            language: l10n::FALLBACK_LANGUAGE.to_string(),
            scale: 1.0,
            dev_mode: cfg!(debug_assertions),
        }
    }
}
