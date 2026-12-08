//! Looks of all components, derived only from tokens. A component carries a
//! [`Styled`] role; [`restyle`] fills in sizes and colors whenever the role,
//! the interaction state or the theme changes.

use super::theme::{Theme, color};
use crate::tokens::{ColorToken, Interaction, Radius, Space};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::{Checked, InteractionDisabled, Pressed};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    Primary,
    Secondary,
    Subtle,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    Warn,
    Error,
    Info,
}

impl Status {
    pub fn color(self) -> ColorToken {
        match self {
            Status::Ok => ColorToken::StatusOk,
            Status::Warn => ColorToken::StatusWarn,
            Status::Error => ColorToken::StatusError,
            Status::Info => ColorToken::StatusInfo,
        }
    }

    /// Icon that goes with the color, so status never depends on color alone.
    pub fn icon(self) -> &'static str {
        match self {
            Status::Ok => "check-circle",
            Status::Warn => "warning",
            Status::Error => "x-circle",
            Status::Info => "info",
        }
    }
}

/// Visual role of a node.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Styled {
    Screen,
    Row,
    Column,
    Section,
    Button(ButtonVariant),
    IconButton,
    Toggle,
    ToggleKnob,
    Checkbox,
    CheckMark,
    Segmented,
    Segment,
    TabBar,
    Tab,
    TabPage,
    SliderTrack,
    SliderFill,
    SliderThumb,
    ProgressTrack,
    ProgressFill(Option<Status>),
    StatusDot(Status),
    Panel,
    PanelHeader,
    PanelBody,
    Backdrop,
    Dialog,
    DialogActions,
    ToastStack,
    Toast(Status),
    Tooltip,
    Kpi,
    Card,
    Input,
    InputPlaceholder,
    /// HUD plate: a bold block over the world in one of three tones.
    HudPlate(HudTone),
    /// Clip box at one end of a HUD plate that holds its slanted cap.
    HudSlantClip(SlantSide),
    /// The tilted block inside a [`Styled::HudSlantClip`]; gives the plate its slanted end.
    HudSlantCap(HudTone, SlantSide),
    /// Round badge (company logo) in a company or accent color.
    HudBadge(ColorToken),
    /// Round menu button of the HUD.
    HudButton,
    /// Rounded pill on a HUD plate for a key figure that is also a button
    /// (the balance): accent fill, dark text, darker when hovered or pressed.
    HudPill,
    /// Thin line of the HUD timeline, and its filled part.
    HudTrack,
    HudTrackFill,
}

/// Tone of a HUD plate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HudTone {
    /// Shadow color with light text.
    Dark,
    /// Light surface with dark text.
    Light,
    /// Warm accent with dark text.
    Accent,
}

impl HudTone {
    pub fn fill(self) -> ColorToken {
        match self {
            HudTone::Dark => ColorToken::TextPrimary,
            HudTone::Light => ColorToken::SurfaceBase,
            HudTone::Accent => ColorToken::AccentSecondary,
        }
    }

    /// Text color that reads on this tone.
    pub fn text(self) -> ColorToken {
        match self {
            HudTone::Dark => ColorToken::TextInverse,
            HudTone::Light | HudTone::Accent => ColorToken::TextPrimary,
        }
    }
}

/// Which end of a plate is slanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SlantSide {
    Left,
    Right,
}

fn ix(disabled: bool, pressed: bool, hovered: bool) -> Interaction {
    if disabled {
        Interaction::Disabled
    } else if pressed {
        Interaction::Pressed
    } else if hovered {
        Interaction::Hover
    } else {
        Interaction::Idle
    }
}

type StyleQuery<'a> = (
    &'a Styled,
    &'a mut Node,
    Option<&'a mut BackgroundColor>,
    Option<&'a mut BorderColor>,
    Option<&'a mut BoxShadow>,
    Option<&'a Hovered>,
    Has<Pressed>,
    Has<InteractionDisabled>,
    Has<Checked>,
);

type StyleChanged = Or<(
    Changed<Styled>,
    Changed<Hovered>,
    Added<Pressed>,
    Added<InteractionDisabled>,
    Added<Checked>,
)>;

/// Apply the look of changed nodes. Runs for all nodes when the theme changes.
pub fn restyle(
    theme: Res<Theme>,
    mut queries: ParamSet<(Query<StyleQuery, StyleChanged>, Query<StyleQuery>)>,
    mut removed_pressed: RemovedComponents<Pressed>,
    mut removed_disabled: RemovedComponents<InteractionDisabled>,
    mut removed_checked: RemovedComponents<Checked>,
) {
    if theme.is_changed() {
        for item in &mut queries.p1() {
            apply(&theme, item);
        }
        return;
    }
    for item in &mut queries.p0() {
        apply(&theme, item);
    }
    let removed: Vec<Entity> = removed_pressed
        .read()
        .chain(removed_disabled.read())
        .chain(removed_checked.read())
        .collect();
    let mut all = queries.p1();
    for e in removed {
        if let Ok(item) = all.get_mut(e) {
            apply(&theme, item);
        }
    }
}

#[allow(clippy::type_complexity)]
fn apply(
    theme: &Theme,
    (styled, mut node, bg, border, shadow, hovered, pressed, disabled, checked): (
        &Styled,
        Mut<Node>,
        Option<Mut<BackgroundColor>>,
        Option<Mut<BorderColor>>,
        Option<Mut<BoxShadow>>,
        Option<&Hovered>,
        bool,
        bool,
        bool,
    ),
) {
    let t = &theme.tokens;
    let sp = |s: Space| px(t.space(s));
    let rad = |r: Radius| BorderRadius::all(px(t.radius(r)));
    let state = ix(disabled, pressed, hovered.is_some_and(|h| h.0));
    let fill = |token: ColorToken| color(t.state_color(t.color(token), state));
    let size = t.size;
    let mut background = None;
    let mut border_color = None;
    let mut drop_shadow = None;

    match *styled {
        Styled::Screen => {
            background = Some(Color::NONE);
        }
        Styled::Row => {
            node.column_gap = sp(Space::S3);
            node.row_gap = sp(Space::S3);
        }
        Styled::Column => {
            node.row_gap = sp(Space::S3);
        }
        Styled::Section => {
            node.row_gap = sp(Space::S3);
            node.padding = UiRect::all(sp(Space::S4));
            node.border_radius = rad(Radius::M);
            background = Some(color(t.color(ColorToken::SurfaceSunken)));
        }
        Styled::Button(variant) => {
            node.min_height = px(size.control_height);
            node.padding = UiRect::axes(sp(Space::S4), sp(Space::S2));
            node.column_gap = sp(Space::S2);
            node.border = UiRect::all(px(size.border));
            node.border_radius = rad(Radius::M);
            let (base, edge) = match variant {
                ButtonVariant::Primary => (ColorToken::AccentPrimary, ColorToken::AccentPrimary),
                ButtonVariant::Secondary => (ColorToken::SurfaceRaised, ColorToken::Border),
                ButtonVariant::Subtle => (ColorToken::SurfaceBase, ColorToken::SurfaceBase),
                ButtonVariant::Danger => (ColorToken::StatusError, ColorToken::StatusError),
            };
            background = Some(fill(base));
            border_color = Some(fill(edge));
        }
        Styled::IconButton => {
            node.width = px(size.control_height);
            node.height = px(size.control_height);
            node.border_radius = rad(Radius::M);
            background = Some(if state == Interaction::Idle {
                Color::NONE
            } else {
                fill(ColorToken::SurfaceSunken)
            });
        }
        Styled::Toggle => {
            node.width = px(size.toggle_width);
            node.height = px(size.toggle_height);
            node.padding = UiRect::all(px(2));
            node.border_radius = BorderRadius::all(px(size.toggle_height));
            node.justify_content = if checked {
                JustifyContent::FlexEnd
            } else {
                JustifyContent::FlexStart
            };
            background = Some(fill(if checked {
                ColorToken::StatusOk
            } else {
                ColorToken::Border
            }));
        }
        Styled::ToggleKnob => {
            let knob = size.toggle_height.saturating_sub(4);
            node.width = px(knob);
            node.height = px(knob);
            node.border_radius = BorderRadius::all(px(knob));
            background = Some(color(t.color(ColorToken::SurfaceRaised)));
        }
        Styled::Checkbox => {
            node.width = px(size.checkbox);
            node.height = px(size.checkbox);
            node.border = UiRect::all(px(size.focus_ring));
            node.border_radius = rad(Radius::S);
            background = Some(fill(if checked {
                ColorToken::AccentPrimary
            } else {
                ColorToken::SurfaceRaised
            }));
            border_color = Some(fill(if checked {
                ColorToken::AccentPrimary
            } else {
                ColorToken::TextSecondary
            }));
        }
        Styled::CheckMark => {}
        Styled::Segmented => {
            node.padding = UiRect::all(px(2));
            node.column_gap = px(2);
            node.border_radius = rad(Radius::M);
            background = Some(color(t.color(ColorToken::SurfaceSunken)));
        }
        Styled::Segment => {
            node.min_height = px(size.control_height_small);
            node.padding = UiRect::axes(sp(Space::S3), sp(Space::S1));
            node.border_radius = rad(Radius::S);
            background = Some(if checked {
                fill(ColorToken::SurfaceRaised)
            } else {
                fill(ColorToken::SurfaceSunken)
            });
            drop_shadow = checked.then_some(theme.shadow_panel);
        }
        Styled::TabBar => {
            node.column_gap = sp(Space::S1);
            node.border = UiRect::bottom(px(size.border));
            border_color = Some(color(t.color(ColorToken::Border)));
        }
        Styled::Tab => {
            node.min_height = px(size.control_height);
            node.padding = UiRect::axes(sp(Space::S4), sp(Space::S2));
            node.border = UiRect::bottom(px(size.focus_ring));
            background = Some(if state == Interaction::Idle {
                Color::NONE
            } else {
                fill(ColorToken::SurfaceSunken)
            });
            border_color = Some(if checked {
                color(t.color(ColorToken::AccentPrimary))
            } else {
                Color::NONE
            });
        }
        Styled::TabPage => {
            node.row_gap = sp(Space::S3);
            node.padding = UiRect::vertical(sp(Space::S3));
        }
        Styled::SliderTrack => {
            node.width = px(size.slider_width);
            node.height = px(size.slider_thumb);
        }
        Styled::SliderFill => {
            node.height = px(size.slider_track);
            node.border_radius = BorderRadius::all(px(size.slider_track));
            background = Some(color(t.color(ColorToken::Border)));
        }
        Styled::SliderThumb => {
            node.width = px(size.slider_thumb);
            node.height = px(size.slider_thumb);
            node.border = UiRect::all(px(size.focus_ring));
            node.border_radius = BorderRadius::all(px(size.slider_thumb));
            background = Some(fill(ColorToken::AccentPrimary));
            border_color = Some(color(t.color(ColorToken::SurfaceRaised)));
            drop_shadow = Some(theme.shadow_panel);
        }
        Styled::ProgressTrack => {
            node.height = px(size.progress_height);
            node.min_width = px(size.slider_width);
            node.border_radius = BorderRadius::all(px(size.progress_height));
            background = Some(color(t.color(ColorToken::Border)));
        }
        Styled::ProgressFill(status) => {
            node.border_radius = BorderRadius::all(px(size.progress_height));
            background = Some(color(
                t.color(status.map_or(ColorToken::AccentSecondary, Status::color)),
            ));
        }
        Styled::StatusDot(status) => {
            node.width = px(size.status_light);
            node.height = px(size.status_light);
            node.border_radius = BorderRadius::all(px(size.status_light));
            background = Some(color(t.color(status.color())));
        }
        Styled::Panel => {
            node.min_width = px(size.panel_min_width);
            node.border_radius = rad(Radius::L);
            node.border = UiRect::all(px(size.border));
            background = Some(color(t.color(ColorToken::SurfaceBase)));
            border_color = Some(color(t.color(ColorToken::Border)));
            drop_shadow = Some(theme.shadow_panel);
        }
        Styled::PanelHeader => {
            node.min_height = px(size.panel_header);
            node.padding = UiRect::axes(sp(Space::S4), sp(Space::S1));
            node.column_gap = sp(Space::S2);
            node.border = UiRect::bottom(px(size.border));
            border_color = Some(color(t.color(ColorToken::Border)));
        }
        Styled::PanelBody => {
            node.padding = UiRect::all(sp(Space::S4));
            node.row_gap = sp(Space::S3);
        }
        Styled::Backdrop => {
            background = Some(color(t.color(ColorToken::SurfaceOverlay)));
        }
        Styled::Dialog => {
            node.width = px(size.dialog_width);
            node.padding = UiRect::all(sp(Space::S5));
            node.row_gap = sp(Space::S4);
            node.border_radius = rad(Radius::L);
            background = Some(color(t.color(ColorToken::SurfaceBase)));
            drop_shadow = Some(theme.shadow_popup);
        }
        Styled::DialogActions => {
            node.column_gap = sp(Space::S3);
        }
        Styled::ToastStack => {
            node.row_gap = sp(Space::S2);
            node.right = sp(Space::S5);
            node.bottom = sp(Space::S5);
        }
        Styled::Toast(status) => {
            node.width = px(size.toast_width);
            node.padding = UiRect::all(sp(Space::S3));
            node.column_gap = sp(Space::S3);
            node.border = UiRect::left(px(size.border * 4));
            node.border_radius = rad(Radius::M);
            background = Some(fill(ColorToken::SurfaceRaised));
            border_color = Some(color(t.color(status.color())));
            drop_shadow = Some(theme.shadow_popup);
        }
        Styled::Tooltip => {
            node.max_width = px(size.tooltip_max_width);
            node.padding = UiRect::axes(sp(Space::S3), sp(Space::S2));
            node.border_radius = rad(Radius::S);
            background = Some(color(t.color(ColorToken::TextPrimary)));
            drop_shadow = Some(theme.shadow_popup);
        }
        Styled::Kpi => {
            node.min_width = px(size.kpi_min_width);
            node.padding = UiRect::all(sp(Space::S4));
            node.row_gap = sp(Space::S1);
            node.border_radius = rad(Radius::M);
            background = Some(color(t.color(ColorToken::SurfaceRaised)));
            drop_shadow = Some(theme.shadow_panel);
        }
        Styled::HudPlate(tone) => {
            node.min_height = px(t.hud.bar_height);
            node.padding = UiRect::axes(sp(Space::S4), sp(Space::S1));
            node.column_gap = sp(Space::S3);
            node.align_items = AlignItems::Center;
            background = Some(color(t.color(tone.fill())));
        }
        Styled::HudSlantClip(side) => {
            let w = f32::from(t.hud.bar_height);
            node.position_type = PositionType::Absolute;
            node.top = Val::Px(0.0);
            node.bottom = Val::Px(0.0);
            node.width = Val::Px(w);
            node.overflow = Overflow::clip();
            match side {
                SlantSide::Right => node.right = Val::Px(-w),
                SlantSide::Left => node.left = Val::Px(-w),
            }
        }
        Styled::HudSlantCap(tone, side) => {
            // Centred on the plate's edge, tilted by `hud.slant_deg` in `slant_rotation`.
            let w = f32::from(t.hud.bar_height);
            node.position_type = PositionType::Absolute;
            node.width = Val::Px(w);
            node.height = Val::Percent(300.0);
            node.top = Val::Percent(-100.0);
            node.left = Val::Px(match side {
                SlantSide::Right => -w / 2.0,
                SlantSide::Left => w / 2.0,
            });
            background = Some(color(t.color(tone.fill())));
        }
        Styled::HudBadge(token) => {
            node.width = px(t.hud.badge);
            node.height = px(t.hud.badge);
            node.border = UiRect::all(px(size.focus_ring * 2));
            node.border_radius = BorderRadius::MAX;
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
            background = Some(color(t.color(token)));
            border_color = Some(color(t.color(ColorToken::SurfaceBase)));
            drop_shadow = Some(theme.shadow_panel);
        }
        Styled::HudButton => {
            node.width = px(t.hud.button);
            node.height = px(t.hud.button);
            node.border = UiRect::all(px(size.focus_ring + 1));
            node.border_radius = BorderRadius::MAX;
            node.align_items = AlignItems::Center;
            node.justify_content = JustifyContent::Center;
            // Checked = the active choice (e.g. the running game speed).
            // Accent primary, so it stands out on the yellow accent plate too.
            background = Some(fill(if checked {
                ColorToken::AccentPrimary
            } else {
                ColorToken::SurfaceRaised
            }));
            border_color = Some(color(t.color(ColorToken::TextPrimary)));
        }
        Styled::HudPill => {
            node.min_height = px(t.hud.button - size.focus_ring * 2);
            node.padding = UiRect::axes(sp(Space::S3), sp(Space::S1));
            node.column_gap = sp(Space::S2);
            node.border_radius = BorderRadius::MAX;
            node.align_items = AlignItems::Center;
            background = Some(fill(ColorToken::AccentSecondary));
        }
        Styled::HudTrack => {
            node.height = px(size.focus_ring * 2);
            node.border_radius = BorderRadius::MAX;
            background = Some(color(t.color(ColorToken::SurfaceBase)));
        }
        Styled::HudTrackFill => {
            node.height = Val::Percent(100.0);
            node.border_radius = BorderRadius::MAX;
            background = Some(color(t.color(ColorToken::AccentSecondary)));
        }
        Styled::Card => {
            node.padding = UiRect::all(sp(Space::S4));
            node.row_gap = sp(Space::S2);
            node.border_radius = rad(Radius::M);
            background = Some(color(t.color(ColorToken::SurfaceRaised)));
        }
        Styled::Input => {
            node.width = px(size.input_width);
            node.min_height = px(size.control_height);
            node.padding = UiRect::axes(sp(Space::S3), sp(Space::S2));
            node.border = UiRect::all(px(size.border));
            node.border_radius = rad(Radius::M);
            background = Some(color(t.color(ColorToken::SurfaceRaised)));
            border_color = Some(fill(ColorToken::Border));
        }
        Styled::InputPlaceholder => {
            node.left = sp(Space::S3);
        }
    }

    if let (Some(mut bg), Some(c)) = (bg, background) {
        bg.0 = c;
    }
    if let (Some(mut b), Some(c)) = (border, border_color) {
        *b = BorderColor::all(c);
    }
    if let Some(mut s) = shadow {
        *s = drop_shadow.map_or_else(BoxShadow::default, |sh| BoxShadow(vec![sh]));
    }
}

type NewCaps = Or<(Changed<Styled>, Added<UiTransform>)>;
type Caps<'w, 's, F = ()> = Query<'w, 's, (&'static Styled, &'static mut UiTransform), F>;

/// Tilt the slanted caps of HUD plates by `hud.slant_deg`: new or restyled
/// nodes each frame, all nodes when the theme changes.
pub fn slant_rotation(
    theme: Res<Theme>,
    mut caps: ParamSet<(Caps<NewCaps>, Caps)>,
) {
    let deg = f32::from(theme.tokens.hud.slant_deg);
    let tilt = |styled: &Styled, tf: &mut UiTransform| {
        let d = match styled {
            Styled::HudSlantCap(_, SlantSide::Right) => -deg,
            Styled::HudSlantCap(_, SlantSide::Left) => deg,
            _ => return,
        };
        tf.rotation = Rot2::degrees(d);
    };
    if theme.is_changed() {
        caps.p1().iter_mut().for_each(|(s, mut tf)| tilt(s, &mut tf));
    } else {
        caps.p0().iter_mut().for_each(|(s, mut tf)| tilt(s, &mut tf));
    }
}

fn px(v: u16) -> Val {
    Val::Px(f32::from(v))
}
