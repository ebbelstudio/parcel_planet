//! The design tokens of Parcel Planet (`crates/client/tokens.ron`), handed to
//! the UI kit. Spec: `docs/specs/ui-designsystem.md`.

use ui_kit::Tokens;

/// The token file shipped with the game, embedded at compile time.
pub const TOKENS: &str = include_str!("../tokens.ron");

/// The game's tokens. Panics only if the embedded file is broken, which the
/// tests below rule out.
pub fn builtin() -> Tokens {
    Tokens::parse(TOKENS).expect("embedded tokens.ron is valid")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ui_kit::tokens::{ColorToken, Rgba, Space};

    /// Number of company colors (team colors of the kit).
    const FIRM_COLORS: usize = 12;
    /// Number of country colors (region colors of the kit).
    const COUNTRY_COLORS: usize = 6;

    #[test]
    fn builtin_tokens_are_valid() {
        let t = builtin();
        assert_eq!(t.color(ColorToken::AccentPrimary), Rgba::parse("#EE6C4D").unwrap());
        assert_eq!(t.space(Space::S1), 4);
        assert_eq!(t.space(Space::S8), 64);
        let firm = FIRM_COLORS as u8;
        let country = COUNTRY_COLORS as u8;
        assert_eq!(t.color(ColorToken::Team(firm)), t.color(ColorToken::Team(0)));
        assert_ne!(t.color(ColorToken::Team(firm - 1)), t.color(ColorToken::Team(0)));
        assert_eq!(t.color(ColorToken::Region(country)), t.color(ColorToken::Region(0)));
        assert_ne!(t.color(ColorToken::Region(country - 1)), t.color(ColorToken::Region(0)));
    }

    #[test]
    fn spec_colors_match() {
        let t = builtin();
        for (token, hex) in [
            (ColorToken::SurfaceBase, "#FFF8EC"),
            (ColorToken::SurfaceSunken, "#F3E6CF"),
            (ColorToken::TextPrimary, "#3B2F3A"),
            (ColorToken::TextSecondary, "#6E5F68"),
            (ColorToken::AccentSecondary, "#F2B33D"),
        ] {
            assert_eq!(t.color(token), Rgba::parse(hex).unwrap(), "{token:?}");
        }
    }

    #[test]
    fn body_text_is_readable() {
        // WCAG AA: 4.5:1 for normal text on every surface.
        let t = builtin();
        for surface in [ColorToken::SurfaceBase, ColorToken::SurfaceRaised, ColorToken::SurfaceSunken] {
            for text in [ColorToken::TextPrimary, ColorToken::TextSecondary] {
                let ratio = t.color(text).contrast(t.color(surface));
                assert!(ratio >= 4.5, "{text:?} on {surface:?}: {ratio:.2}");
            }
        }
    }
}
