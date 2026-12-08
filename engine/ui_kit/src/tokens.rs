//! Design tokens: every color, size, spacing and duration of the UI.
//!
//! The game owns its token file (Parcel Planet: `crates/client/tokens.ron`),
//! embeds it and hands the parsed [`Tokens`] to the kit; [`Tokens::load`]
//! reads another file for tests and live tuning.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// Token file for the kit's own tests (a copy of a real game's look).
#[cfg(test)]
const FIXTURE_TOKENS: &str = include_str!("../fixtures/tokens.ron");

#[derive(Debug, thiserror::Error)]
pub enum TokenError {
    #[error("cannot read {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("token file is invalid: {0}")]
    Parse(String),
    #[error("invalid color {value:?} for {name}")]
    Color { name: String, value: String },
    #[error("token rule broken: {0}")]
    Rule(String),
}

/// An sRGB color with alpha, 8 bit per channel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    /// Parse `#RRGGBB` or `#RRGGBBAA`.
    pub fn parse(s: &str) -> Option<Self> {
        let hex = s.strip_prefix('#')?;
        if !(hex.len() == 6 || hex.len() == 8) || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        Some(Self {
            r: byte(0)?,
            g: byte(2)?,
            b: byte(4)?,
            a: if hex.len() == 8 { byte(6)? } else { 255 },
        })
    }

    /// Mix `self` towards `other` by `share` (0 = self, 1 = other). Alpha is kept.
    pub fn mix(self, other: Rgba, share: f32) -> Rgba {
        let t = share.clamp(0.0, 1.0);
        let m = |a: u8, b: u8| (f32::from(a) + (f32::from(b) - f32::from(a)) * t).round() as u8;
        Rgba {
            r: m(self.r, other.r),
            g: m(self.g, other.g),
            b: m(self.b, other.b),
            a: self.a,
        }
    }

    pub fn with_alpha(self, alpha: f32) -> Rgba {
        Rgba {
            a: (f32::from(self.a) * alpha.clamp(0.0, 1.0)).round() as u8,
            ..self
        }
    }

    /// Relative luminance after WCAG 2.1.
    pub fn luminance(self) -> f32 {
        let lin = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(self.r) + 0.7152 * lin(self.g) + 0.0722 * lin(self.b)
    }

    /// WCAG contrast ratio between two opaque colors, 1..21.
    pub fn contrast(self, other: Rgba) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        let (hi, lo) = if a > b { (a, b) } else { (b, a) };
        (hi + 0.05) / (lo + 0.05)
    }

    pub fn to_f32(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a].map(|c| f32::from(c) / 255.0)
    }
}

/// Semantic color names, the only way components pick a color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorToken {
    SurfaceBase,
    SurfaceRaised,
    SurfaceSunken,
    SurfaceOverlay,
    TextPrimary,
    TextSecondary,
    TextInverse,
    AccentPrimary,
    AccentSecondary,
    StatusOk,
    StatusWarn,
    StatusError,
    StatusInfo,
    Border,
    FocusRing,
    /// Team color by index from 0 (Parcel Planet: one per company); wraps around.
    Team(u8),
    /// Region color by index from 0 (Parcel Planet: the colour index of
    /// `world.countries`); wraps around.
    Region(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Space {
    S1,
    S2,
    S3,
    S4,
    S5,
    S6,
    S7,
    S8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Radius {
    S,
    M,
    L,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FontSize {
    Xs,
    S,
    M,
    L,
    Xl,
    Xxl,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FontWeight {
    Regular,
    SemiBold,
    Bold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Motion {
    Fast,
    Normal,
}

#[derive(Clone, Debug, Deserialize)]
struct ColorFile {
    surface_base: String,
    surface_raised: String,
    surface_sunken: String,
    surface_overlay: String,
    text_primary: String,
    text_secondary: String,
    text_inverse: String,
    accent_primary: String,
    accent_secondary: String,
    status_ok: String,
    status_warn: String,
    status_error: String,
    status_info: String,
    border: String,
    focus_ring: String,
    /// Team colors (companies, players), indexed from 0.
    #[serde(alias = "firm")]
    team: Vec<String>,
    /// Region colors (countries, territories): all different.
    #[serde(alias = "country")]
    region: Vec<String>,
}

#[derive(Clone, Debug, Deserialize)]
struct TokenFile {
    color: ColorFile,
    state: StateTokens,
    space: Vec<u16>,
    radius: RadiusTokens,
    font: FontTokens,
    font_files: FontFiles,
    shadow: ShadowTokens,
    motion: MotionTokens,
    size: SizeTokens,
    layout: LayoutTokens,
    hud: HudTokens,
    scale: ScaleTokens,
    toast_seconds: u16,
}

/// Sizes of the game HUD in px at 100 % UI scale.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct HudTokens {
    pub badge: u16,
    pub bar_height: u16,
    pub button: u16,
    pub slant_deg: u16,
    pub timeline_width: u16,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct StateTokens {
    pub hover_mix: f32,
    pub pressed_mix: f32,
    pub disabled_alpha: f32,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct RadiusTokens {
    pub s: u16,
    pub m: u16,
    pub l: u16,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct FontTokens {
    pub xs: u16,
    pub s: u16,
    pub m: u16,
    pub l: u16,
    pub xl: u16,
    pub xxl: u16,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct FontFiles {
    pub regular: String,
    pub semibold: String,
    pub bold: String,
    pub icons: String,
}

#[derive(Clone, Debug, Deserialize)]
struct ShadowFile {
    color: String,
    x: i16,
    y: i16,
    blur: u16,
    spread: i16,
}

#[derive(Clone, Debug, Deserialize)]
struct ShadowTokens {
    panel: ShadowFile,
    popup: ShadowFile,
}

/// A resolved drop shadow.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Shadow {
    pub color: Rgba,
    pub x: i16,
    pub y: i16,
    pub blur: u16,
    pub spread: i16,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct MotionTokens {
    pub fast_ms: u16,
    pub normal_ms: u16,
}

/// Fixed control sizes in px at 100 % scale.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct SizeTokens {
    pub control_height: u16,
    pub control_height_small: u16,
    pub icon: u16,
    pub icon_large: u16,
    pub border: u16,
    pub focus_ring: u16,
    pub toggle_width: u16,
    pub toggle_height: u16,
    pub checkbox: u16,
    pub slider_track: u16,
    pub slider_thumb: u16,
    pub slider_width: u16,
    pub progress_height: u16,
    pub status_light: u16,
    pub panel_min_width: u16,
    pub panel_header: u16,
    pub kpi_min_width: u16,
    pub toast_width: u16,
    pub dialog_width: u16,
    pub tooltip_max_width: u16,
    pub table_row: u16,
    pub input_width: u16,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct LayoutTokens {
    pub panel_max_coverage: f32,
    pub top_bar_height: u16,
    pub tool_bar_width: u16,
    pub inspector_width: u16,
    pub bottom_bar_height: u16,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub struct ScaleTokens {
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

/// All tokens, validated. Sizes are at 100 % UI scale; multiply with the
/// current scale (see [`Tokens::clamp_scale`]) when laying out.
#[derive(Clone, Debug)]
pub struct Tokens {
    colors: [Rgba; 15],
    team: Vec<Rgba>,
    region: Vec<Rgba>,
    pub state: StateTokens,
    space: [u16; 8],
    pub radius: RadiusTokens,
    pub font: FontTokens,
    pub font_files: FontFiles,
    pub shadow_panel: Shadow,
    pub shadow_popup: Shadow,
    pub motion: MotionTokens,
    pub size: SizeTokens,
    pub layout: LayoutTokens,
    pub hud: HudTokens,
    pub scale: ScaleTokens,
    pub toast_seconds: u16,
}

/// Smallest text size in px at 100 % scale (spec: 14 px at 1080p).
pub const MIN_TEXT_PX: u16 = 14;

impl Tokens {
    pub fn load(path: &Path) -> Result<Self, TokenError> {
        let text = std::fs::read_to_string(path).map_err(|source| TokenError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Self::parse(&text)
    }

    pub fn parse(text: &str) -> Result<Self, TokenError> {
        let file: TokenFile = ron::from_str(text).map_err(|e| TokenError::Parse(e.to_string()))?;
        let c = &file.color;
        let named = [
            ("surface_base", &c.surface_base),
            ("surface_raised", &c.surface_raised),
            ("surface_sunken", &c.surface_sunken),
            ("surface_overlay", &c.surface_overlay),
            ("text_primary", &c.text_primary),
            ("text_secondary", &c.text_secondary),
            ("text_inverse", &c.text_inverse),
            ("accent_primary", &c.accent_primary),
            ("accent_secondary", &c.accent_secondary),
            ("status_ok", &c.status_ok),
            ("status_warn", &c.status_warn),
            ("status_error", &c.status_error),
            ("status_info", &c.status_info),
            ("border", &c.border),
            ("focus_ring", &c.focus_ring),
        ];
        let mut colors = [Rgba {
            r: 0,
            g: 0,
            b: 0,
            a: 0,
        }; 15];
        for (slot, (name, value)) in colors.iter_mut().zip(named) {
            *slot = parse_color(name, value)?;
        }
        let team = c
            .team
            .iter()
            .enumerate()
            .map(|(i, v)| parse_color(&format!("team.{}", i + 1), v))
            .collect::<Result<Vec<_>, _>>()?;
        let region = c
            .region
            .iter()
            .enumerate()
            .map(|(i, v)| parse_color(&format!("region.{}", i + 1), v))
            .collect::<Result<Vec<_>, _>>()?;
        let shadow = |name: &str, s: &ShadowFile| -> Result<Shadow, TokenError> {
            Ok(Shadow {
                color: parse_color(name, &s.color)?,
                x: s.x,
                y: s.y,
                blur: s.blur,
                spread: s.spread,
            })
        };
        let tokens = Self {
            colors,
            team,
            region,
            state: file.state,
            space: file
                .space
                .as_slice()
                .try_into()
                .map_err(|_| TokenError::Rule("space needs 8 steps".into()))?,
            radius: file.radius,
            font: file.font,
            font_files: file.font_files,
            shadow_panel: shadow("shadow.panel", &file.shadow.panel)?,
            shadow_popup: shadow("shadow.popup", &file.shadow.popup)?,
            motion: file.motion,
            size: file.size,
            layout: file.layout,
            hud: file.hud,
            scale: file.scale,
            toast_seconds: file.toast_seconds,
        };
        tokens.validate()?;
        Ok(tokens)
    }

    fn validate(&self) -> Result<(), TokenError> {
        let rule = |ok: bool, msg: &str| {
            if ok {
                Ok(())
            } else {
                Err(TokenError::Rule(msg.to_string()))
            }
        };
        rule(
            self.hud.slant_deg < 45,
            "hud.slant_deg must be below 45",
        )?;
        rule(!self.team.is_empty(), "there must be at least one team color")?;
        rule(
            !self.region.is_empty()
                && (0..self.region.len()).all(|i| !self.region[..i].contains(&self.region[i])),
            "there must be at least one region color, all different",
        )?;
        rule(
            self.space.windows(2).all(|w| w[0] < w[1]),
            "space.1..8 must grow",
        )?;
        let f = self.font;
        rule(
            [f.xs, f.s, f.m, f.l, f.xl, f.xxl]
                .windows(2)
                .all(|w| w[0] < w[1]),
            "font.xs..xxl must grow",
        )?;
        rule(
            f.xs >= MIN_TEXT_PX,
            "smallest text must be at least 14 px at 100 %",
        )?;
        rule(
            self.radius.s < self.radius.m && self.radius.m < self.radius.l,
            "radius.s < m < l",
        )?;
        rule(
            self.motion.fast_ms < self.motion.normal_ms,
            "motion.fast < motion.normal",
        )?;
        rule(
            self.scale.min <= self.scale.default
                && self.scale.default <= self.scale.max
                && self.scale.min > 0.0,
            "scale.min <= default <= max",
        )?;
        rule(
            self.layout.panel_max_coverage > 0.0 && self.layout.panel_max_coverage <= 1.0,
            "panel_max_coverage in 0..1",
        )?;
        Ok(())
    }

    pub fn color(&self, token: ColorToken) -> Rgba {
        let i = match token {
            ColorToken::SurfaceBase => 0,
            ColorToken::SurfaceRaised => 1,
            ColorToken::SurfaceSunken => 2,
            ColorToken::SurfaceOverlay => 3,
            ColorToken::TextPrimary => 4,
            ColorToken::TextSecondary => 5,
            ColorToken::TextInverse => 6,
            ColorToken::AccentPrimary => 7,
            ColorToken::AccentSecondary => 8,
            ColorToken::StatusOk => 9,
            ColorToken::StatusWarn => 10,
            ColorToken::StatusError => 11,
            ColorToken::StatusInfo => 12,
            ColorToken::Border => 13,
            ColorToken::FocusRing => 14,
            ColorToken::Team(n) => return self.team[usize::from(n) % self.team.len()],
            ColorToken::Region(n) => return self.region[usize::from(n) % self.region.len()],
        };
        self.colors[i]
    }

    /// Fill color for an interaction state.
    pub fn state_color(&self, base: Rgba, state: Interaction) -> Rgba {
        let ink = self.color(ColorToken::TextPrimary);
        match state {
            Interaction::Idle => base,
            Interaction::Hover => base.mix(ink, self.state.hover_mix),
            Interaction::Pressed => base.mix(ink, self.state.pressed_mix),
            Interaction::Disabled => base.with_alpha(self.state.disabled_alpha),
        }
    }

    pub fn space(&self, s: Space) -> u16 {
        self.space[s as usize]
    }

    pub fn radius(&self, r: Radius) -> u16 {
        match r {
            Radius::S => self.radius.s,
            Radius::M => self.radius.m,
            Radius::L => self.radius.l,
        }
    }

    pub fn font_px(&self, f: FontSize) -> u16 {
        let t = self.font;
        match f {
            FontSize::Xs => t.xs,
            FontSize::S => t.s,
            FontSize::M => t.m,
            FontSize::L => t.l,
            FontSize::Xl => t.xl,
            FontSize::Xxl => t.xxl,
        }
    }

    pub fn font_file(&self, w: FontWeight) -> &str {
        match w {
            FontWeight::Regular => &self.font_files.regular,
            FontWeight::SemiBold => &self.font_files.semibold,
            FontWeight::Bold => &self.font_files.bold,
        }
    }

    pub fn motion_ms(&self, m: Motion) -> u16 {
        match m {
            Motion::Fast => self.motion.fast_ms,
            Motion::Normal => self.motion.normal_ms,
        }
    }

    /// Clamp a requested UI scale to the allowed range (75 to 200 %).
    pub fn clamp_scale(&self, requested: f32) -> f32 {
        if requested.is_finite() {
            requested.clamp(self.scale.min, self.scale.max)
        } else {
            self.scale.default
        }
    }
}

/// Visual interaction state of a control.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interaction {
    Idle,
    Hover,
    Pressed,
    Disabled,
}

fn parse_color(name: &str, value: &str) -> Result<Rgba, TokenError> {
    Rgba::parse(value).ok_or_else(|| TokenError::Color {
        name: name.to_string(),
        value: value.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Tokens {
        Tokens::parse(FIXTURE_TOKENS).expect("fixture tokens are valid")
    }

    #[test]
    fn team_and_region_colors_wrap_around() {
        let t = fixture();
        assert_eq!(t.space(Space::S1), 4);
        assert_eq!(t.space(Space::S8), 64);
        assert_eq!(t.color(ColorToken::Team(12)), t.color(ColorToken::Team(0)));
        assert_eq!(t.color(ColorToken::Region(6)), t.color(ColorToken::Region(0)));
        assert_ne!(t.color(ColorToken::Region(1)), t.color(ColorToken::Region(0)));
    }

    #[test]
    fn old_key_names_still_parse() {
        let old = FIXTURE_TOKENS.replace("team:", "firm:").replace("region:", "country:");
        assert_eq!(
            Tokens::parse(&old).unwrap().color(ColorToken::Team(1)),
            fixture().color(ColorToken::Team(1))
        );
    }

    #[test]
    fn rejects_broken_rules() {
        let broken = FIXTURE_TOKENS.replace("font: (xs: 14", "font: (xs: 12");
        assert!(matches!(Tokens::parse(&broken), Err(TokenError::Rule(_))));
        let bad_color = FIXTURE_TOKENS.replace("\"#FFF8EC\"", "\"#FFF8E\"");
        assert!(matches!(
            Tokens::parse(&bad_color),
            Err(TokenError::Color { .. })
        ));
    }

    #[test]
    fn scale_is_clamped() {
        let t = fixture();
        assert_eq!(t.clamp_scale(0.5), 0.75);
        assert_eq!(t.clamp_scale(3.0), 2.0);
        assert_eq!(t.clamp_scale(f32::NAN), 1.0);
    }

    #[test]
    fn state_colors_differ() {
        let t = fixture();
        let base = t.color(ColorToken::AccentPrimary);
        assert_ne!(t.state_color(base, Interaction::Hover), base);
        assert_ne!(
            t.state_color(base, Interaction::Pressed),
            t.state_color(base, Interaction::Hover)
        );
        assert!(t.state_color(base, Interaction::Disabled).a < 255);
    }
}
