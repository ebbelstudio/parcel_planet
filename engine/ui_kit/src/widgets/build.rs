//! Builders for all kit components. Each returns a bundle to spawn; looks
//! come from [`Styled`], texts from [`UiText`], so screens stay free of
//! colors, sizes and strings.

use super::style::{ButtonVariant, HudTone, SlantSide, Status, Styled};
use super::{
    ChoiceIndex, Dismisses, Explain, TabPage, UiElement, UiIcon, UiIntent, UiRange, UiText, UiValue,
};
use crate::id::UiId;
use crate::model::{ComponentKind as K, Intent, RangeModel};
use crate::text::{Label, TextRef};
use crate::tokens::{ColorToken, FontSize, FontWeight};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::{
    Button, Checkbox, Slider, SliderRange, SliderStep, SliderThumb, SliderValue,
};

/// Plain text.
pub fn text(label: impl Into<Label>) -> impl Bundle {
    (
        UiElement::anonymous(K::Label),
        Text::default(),
        UiText::new(label),
    )
}

/// Text with explicit style.
pub fn styled_text(t: UiText) -> impl Bundle {
    (UiElement::anonymous(K::Label), Text::default(), t)
}

/// Text with explicit style and a fixed id, for texts tests read or code changes.
pub fn named_text(id: UiId, t: UiText) -> impl Bundle {
    (UiElement::new(id, K::Label), Text::default(), t)
}

pub fn heading(label: impl Into<Label>) -> impl Bundle {
    styled_text(
        UiText::new(label)
            .size(FontSize::L)
            .weight(FontWeight::Bold),
    )
}

pub fn caption(label: impl Into<Label>) -> impl Bundle {
    styled_text(
        UiText::new(label)
            .size(FontSize::Xs)
            .color(ColorToken::TextSecondary),
    )
}

pub fn icon(name: &str, color: ColorToken) -> impl Bundle {
    (
        Text::default(),
        UiIcon {
            name: name.to_string(),
            large: false,
            color,
        },
    )
}

/// Formatted money in hundredths of the game currency, fixed digit width.
pub fn money_label(id: UiId, cents: i64) -> impl Bundle {
    (
        UiElement::new(id, K::MoneyLabel),
        Text::default(),
        UiText::new(Label::Money(cents)).tabular(),
    )
}

/// Game time label.
pub fn date_time_label(id: UiId, day: u32, weekday: u8, hour: u8, minute: u8) -> impl Bundle {
    (
        UiElement::new(id, K::DateTimeLabel),
        Text::default(),
        UiText::new(Label::GameTime {
            day,
            weekday,
            hour,
            minute,
        })
        .tabular(),
    )
}

pub fn row() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            ..default()
        },
        Styled::Row,
    )
}

pub fn column() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            ..default()
        },
        Styled::Column,
    )
}

/// A titled block of the gallery or a panel.
pub fn section() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            ..default()
        },
        Styled::Section,
        BackgroundColor::default(),
    )
}

fn control_node() -> Node {
    Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

/// Button with text. Disabled buttons get `InteractionDisabled` from the caller.
pub fn button(
    id: UiId,
    variant: ButtonVariant,
    label: impl Into<Label>,
    intent: Intent,
) -> impl Bundle {
    let color = match variant {
        ButtonVariant::Primary | ButtonVariant::Danger => ColorToken::TextPrimary,
        ButtonVariant::Secondary | ButtonVariant::Subtle => ColorToken::TextPrimary,
    };
    (
        UiElement::new(id, K::Button),
        Button,
        Hovered::default(),
        UiIntent(intent),
        control_node(),
        Styled::Button(variant),
        BackgroundColor::default(),
        BorderColor::default(),
        children![styled_text(
            UiText::new(label).weight(FontWeight::SemiBold).color(color)
        )],
    )
}

/// Square button with an icon; `label` is the accessible name and tooltip.
pub fn icon_button(
    id: UiId,
    icon_name: &str,
    label: impl Into<Label>,
    intent: Intent,
) -> impl Bundle {
    (
        UiElement::new(id, K::IconButton),
        Button,
        Hovered::default(),
        UiIntent(intent),
        control_node(),
        Styled::IconButton,
        BackgroundColor::default(),
        Explain(label.into()),
        children![(
            Text::default(),
            UiIcon {
                name: icon_name.to_string(),
                large: false,
                color: ColorToken::TextPrimary
            }
        )],
    )
}

fn check_state(on: bool) -> impl Bundle {
    (UiValue(i64::from(on)), StartChecked(on))
}

/// Initial checked state; turned into `Checked` when spawned.
#[derive(Component, Clone, Copy, Debug)]
pub struct StartChecked(pub bool);

/// On/off switch. `intent` gets the value 0 or 1.
pub fn toggle(id: UiId, on: bool, intent: Intent) -> impl Bundle {
    (
        UiElement::new(id, K::Toggle),
        Checkbox,
        Hovered::default(),
        UiIntent(intent),
        check_state(on),
        Node {
            align_items: AlignItems::Center,
            ..default()
        },
        Styled::Toggle,
        BackgroundColor::default(),
        children![(
            Node::default(),
            Styled::ToggleKnob,
            BackgroundColor::default()
        )],
    )
}

/// Checkbox with a label to its right.
pub fn checkbox(id: UiId, on: bool, label: impl Into<Label>, intent: Intent) -> impl Bundle {
    (
        UiElement::new(id, K::Checkbox),
        Checkbox,
        Hovered::default(),
        UiIntent(intent),
        check_state(on),
        row(),
        children![
            (
                control_node(),
                Styled::Checkbox,
                BackgroundColor::default(),
                BorderColor::default(),
                children![(
                    Text::default(),
                    UiIcon {
                        name: "check".into(),
                        large: false,
                        color: ColorToken::TextInverse
                    }
                )]
            ),
            text(label),
        ],
    )
}

/// One-of-many choice. Segments are spawned as children with [`segment`].
pub fn segmented(id: UiId, selected: usize, intent: Intent) -> impl Bundle {
    (
        UiElement::new(id, K::SegmentedControl),
        UiIntent(intent),
        UiValue(selected as i64),
        Node {
            flex_direction: FlexDirection::Row,
            ..default()
        },
        Styled::Segmented,
        BackgroundColor::default(),
    )
}

/// A segment of a [`segmented`] control; its id is the group id plus a key.
pub fn segment(
    group: &UiId,
    key: &str,
    index: usize,
    selected: bool,
    label: impl Into<Label>,
) -> impl Bundle {
    (
        UiElement::new(
            group.child(key).unwrap_or_else(|e| panic!("{e}")),
            K::Segment,
        ),
        Button,
        Hovered::default(),
        ChoiceIndex(index),
        StartChecked(selected),
        control_node(),
        Styled::Segment,
        BackgroundColor::default(),
        BoxShadow::default(),
        children![styled_text(UiText::new(label).weight(FontWeight::SemiBold))],
    )
}

/// Tab bar. Tabs are children made with [`tab`], pages anywhere with [`tab_page`].
pub fn tabs(id: UiId, selected: usize) -> impl Bundle {
    (
        UiElement::new(id, K::Tabs),
        UiIntent(Intent::Local),
        UiValue(selected as i64),
        Node {
            flex_direction: FlexDirection::Row,
            ..default()
        },
        Styled::TabBar,
        BorderColor::default(),
    )
}

pub fn tab(
    tabs_id: &UiId,
    key: &str,
    index: usize,
    selected: bool,
    label: impl Into<Label>,
) -> impl Bundle {
    (
        UiElement::new(tabs_id.child(key).unwrap_or_else(|e| panic!("{e}")), K::Tab),
        Button,
        Hovered::default(),
        ChoiceIndex(index),
        StartChecked(selected),
        control_node(),
        Styled::Tab,
        BackgroundColor::default(),
        BorderColor::default(),
        children![styled_text(UiText::new(label).weight(FontWeight::SemiBold))],
    )
}

pub fn tab_page(tabs_id: &UiId, index: usize, selected: bool) -> impl Bundle {
    (
        TabPage {
            tabs: tabs_id.clone(),
            index,
        },
        Node {
            flex_direction: FlexDirection::Column,
            display: if selected {
                Display::Flex
            } else {
                Display::None
            },
            ..default()
        },
        Styled::TabPage,
    )
}

/// Integer slider. `intent` gets the value when the drag ends.
pub fn slider(id: UiId, range: RangeModel, intent: Intent) -> impl Bundle {
    (
        UiElement::new(id, K::Slider),
        Slider::default(),
        SliderRange::new(range.min as f32, range.max as f32),
        SliderStep(range.step as f32),
        SliderValue(range.value as f32),
        UiRange(range),
        UiValue(range.value),
        UiIntent(intent),
        Hovered::default(),
        Node {
            align_items: AlignItems::Center,
            ..default()
        },
        Styled::SliderTrack,
        children![
            (
                Node {
                    width: Val::Percent(100.0),
                    ..default()
                },
                Styled::SliderFill,
                BackgroundColor::default()
            ),
            (
                SliderThumb,
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                Styled::SliderThumb,
                BackgroundColor::default(),
                BorderColor::default(),
                BoxShadow::default(),
            ),
        ],
    )
}

/// Progress in per mille (0..=1000).
pub fn progress_bar(id: UiId, per_mille: i64, status: Option<Status>) -> impl Bundle {
    (
        UiElement::new(id, K::ProgressBar),
        UiValue(per_mille.clamp(0, 1000)),
        Node::default(),
        Styled::ProgressTrack,
        BackgroundColor::default(),
        children![(
            Node {
                height: Val::Percent(100.0),
                width: Val::Percent(per_mille.clamp(0, 1000) as f32 / 10.0),
                ..default()
            },
            Styled::ProgressFill(status),
            BackgroundColor::default(),
        )],
    )
}

/// Status light: colored dot plus icon plus text, never color alone.
pub fn status_light(id: UiId, status: Status, label: impl Into<Label>) -> impl Bundle {
    (
        UiElement::new(id, K::StatusLight),
        row(),
        children![
            (
                Node::default(),
                Styled::StatusDot(status),
                BackgroundColor::default()
            ),
            icon(status.icon(), ColorToken::TextPrimary),
            text(label),
        ],
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trend {
    Up,
    Down,
    Flat,
}

/// Key figure with trend. `explain` says where the number comes from.
pub fn kpi_tile(
    id: UiId,
    title: impl Into<Label>,
    value: Label,
    trend: Trend,
    trend_text: Label,
    explain: Label,
) -> impl Bundle {
    let (icon_name, tone) = match trend {
        Trend::Up => ("trend-up", ColorToken::TextPrimary),
        Trend::Down => ("trend-down", ColorToken::TextPrimary),
        Trend::Flat => ("minus", ColorToken::TextSecondary),
    };
    (
        UiElement::new(id, K::KpiTile),
        Node {
            flex_direction: FlexDirection::Column,
            ..default()
        },
        Styled::Kpi,
        BackgroundColor::default(),
        BoxShadow::default(),
        Hovered::default(),
        Explain(explain),
        children![
            caption(title),
            styled_text(
                UiText::new(value)
                    .size(FontSize::Xl)
                    .weight(FontWeight::Bold)
                    .tabular()
            ),
            (
                row(),
                children![
                    icon(icon_name, tone),
                    styled_text(
                        UiText::new(trend_text)
                            .size(FontSize::S)
                            .color(tone)
                            .tabular()
                    )
                ]
            ),
        ],
    )
}

/// Where a panel starts, in px from a screen edge.
#[derive(Clone, Copy, Debug)]
pub enum PanelAnchor {
    TopLeft { left: f32, top: f32 },
    TopRight { right: f32, top: f32 },
}

/// Movable panel with header and close button. Content goes into the child
/// with [`Styled::PanelBody`]; spawn it with [`panel_body`].
pub fn panel(id: UiId, title: impl Into<Label>, anchor: PanelAnchor) -> impl Bundle {
    let (left, right, top) = match anchor {
        PanelAnchor::TopLeft { left, top } => (Val::Px(left), Val::Auto, top),
        PanelAnchor::TopRight { right, top } => (Val::Auto, Val::Px(right), top),
    };
    let close = id.child("close").unwrap_or_else(|e| panic!("{e}"));
    (
        UiElement::new(id.clone(), K::Panel),
        Node {
            position_type: PositionType::Absolute,
            left,
            right,
            top: Val::Px(top),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        Styled::Panel,
        BackgroundColor::default(),
        BorderColor::default(),
        BoxShadow::default(),
        children![(
            super::behavior::DragHandle,
            Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            Styled::PanelHeader,
            BorderColor::default(),
            children![
                heading(title),
                (
                    icon_button(close, "x", TextRef::key("ui-common-close"), Intent::Local),
                    Dismisses(id)
                ),
            ],
        )],
    )
}

pub fn panel_body() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            ..default()
        },
        Styled::PanelBody,
    )
}

/// Modal dialog on a backdrop. Buttons go into the child made with [`dialog_actions`].
pub fn dialog(id: UiId, title: impl Into<Label>, message: impl Into<Label>) -> impl Bundle {
    (
        UiElement::new(id, K::Dialog),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        GlobalZIndex(100),
        Styled::Backdrop,
        BackgroundColor::default(),
        children![(
            Node {
                flex_direction: FlexDirection::Column,
                ..default()
            },
            Styled::Dialog,
            BackgroundColor::default(),
            BoxShadow::default(),
            children![heading(title), text(message)],
        )],
    )
}

/// Backdrop of a dialog with its own content: add a [`dialog_card`] as child.
pub fn dialog_frame(id: UiId) -> impl Bundle {
    (
        UiElement::new(id, K::Dialog),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        GlobalZIndex(100),
        Styled::Backdrop,
        BackgroundColor::default(),
    )
}

/// The card of a dialog made with [`dialog_frame`], starting with its title.
pub fn dialog_card(title: impl Into<Label>) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Column,
            ..default()
        },
        Styled::Dialog,
        BackgroundColor::default(),
        BoxShadow::default(),
        children![heading(title)],
    )
}

pub fn dialog_actions() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::FlexEnd,
            ..default()
        },
        Styled::DialogActions,
    )
}

/// Container in the bottom right for toasts.
pub fn toast_stack(id: UiId) -> impl Bundle {
    (
        UiElement::new(id, K::Screen),
        Node {
            position_type: PositionType::Absolute,
            flex_direction: FlexDirection::ColumnReverse,
            ..default()
        },
        GlobalZIndex(90),
        Styled::ToastStack,
    )
}

/// A toast; clicking it runs `jump` (e.g. `ui.open` on the cause).
pub fn toast(
    id: UiId,
    status: Status,
    message: impl Into<Label>,
    jump: Intent,
    seconds: u16,
) -> impl Bundle {
    (
        UiElement::new(id, K::Toast),
        Button,
        Hovered::default(),
        UiIntent(jump),
        super::behavior::ToastTimer(Timer::from_seconds(f32::from(seconds), TimerMode::Once)),
        Node {
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            ..default()
        },
        Styled::Toast(status),
        BackgroundColor::default(),
        BorderColor::default(),
        BoxShadow::default(),
        children![icon(status.icon(), ColorToken::TextPrimary), text(message)],
    )
}

/// The single tooltip node of a screen; [`super::behavior`] moves and fills it.
pub fn tooltip_layer() -> impl Bundle {
    (
        UiElement::anonymous(K::Tooltip),
        super::behavior::TooltipLayer,
        Node {
            position_type: PositionType::Absolute,
            display: Display::None,
            ..default()
        },
        GlobalZIndex(200),
        Pickable::IGNORE,
        Styled::Tooltip,
        BackgroundColor::default(),
        BoxShadow::default(),
        children![(
            Text::default(),
            UiText::new(Label::Name(String::new()))
                .size(FontSize::S)
                .color(ColorToken::TextInverse),
            Pickable::IGNORE,
        )],
    )
}

/// Full-screen root of a screen.
pub fn screen(id: UiId) -> impl Bundle {
    (
        UiElement::new(id, K::Screen),
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        Styled::Screen,
        BackgroundColor::default(),
    )
}

/// HUD plate: a bold block over the world. Give it a slanted end by spawning
/// [`hud_slant`] as its child.
pub fn hud_plate(tone: HudTone) -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Row,
            ..default()
        },
        Styled::HudPlate(tone),
        BackgroundColor::default(),
    )
}

/// Slanted end of a HUD plate, spawned as the plate's child.
pub fn hud_slant(tone: HudTone, side: SlantSide) -> impl Bundle {
    (
        Node::default(),
        Styled::HudSlantClip(side),
        bevy::picking::Pickable::IGNORE,
        children![(
            Node::default(),
            Styled::HudSlantCap(tone, side),
            BackgroundColor::default(),
            UiTransform::default(),
        )],
    )
}

/// Text in the color that reads on a HUD tone.
pub fn hud_text(id: Option<UiId>, tone: HudTone, label: impl Into<Label>, size: FontSize, weight: FontWeight) -> impl Bundle {
    let t = UiText::new(label).size(size).weight(weight).color(tone.text()).tabular();
    (
        id.map_or_else(|| UiElement::anonymous(K::Label), |id| UiElement::new(id, K::Label)),
        Text::default(),
        t,
    )
}

/// Round company badge with a large icon.
pub fn hud_badge(icon_name: &str, color: ColorToken) -> impl Bundle {
    (
        Node::default(),
        Styled::HudBadge(color),
        BackgroundColor::default(),
        BorderColor::default(),
        BoxShadow::default(),
        children![(
            Text::default(),
            UiIcon {
                name: icon_name.to_string(),
                large: true,
                color: ColorToken::TextInverse,
            }
        )],
    )
}

/// Round HUD menu button with a large icon; `label` is the tooltip.
/// Accent pill for a key figure that opens more on a click (the balance);
/// children: icon and text.
pub fn hud_pill(id: UiId, label: impl Into<Label>, intent: Intent) -> impl Bundle {
    (
        UiElement::new(id, K::Button),
        Button,
        Hovered::default(),
        UiIntent(intent),
        Node::default(),
        Styled::HudPill,
        BackgroundColor::default(),
        BorderColor::default(),
        Explain(label.into()),
    )
}

pub fn hud_button(id: UiId, icon_name: &str, label: impl Into<Label>, intent: Intent) -> impl Bundle {
    (
        UiElement::new(id, K::IconButton),
        Button,
        Hovered::default(),
        UiIntent(intent),
        Node::default(),
        Styled::HudButton,
        BackgroundColor::default(),
        BorderColor::default(),
        Explain(label.into()),
        children![(
            Text::default(),
            UiIcon {
                name: icon_name.to_string(),
                large: true,
                color: ColorToken::TextPrimary,
            }
        )],
    )
}
