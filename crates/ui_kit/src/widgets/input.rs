//! Single-line text input on Bevy's `TextInput` widget: allowed characters,
//! length limit, placeholder, focus look, typing through the test interface
//! (`UiInput::Type`) and setting the text from code ([`UiSetText`]).

use super::behavior::UiKitSystems;
use super::style::Styled;
use super::theme::{Theme, color};
use super::{UiActivatedMsg, UiElement, UiIntent, UiText};
use crate::id::UiId;
use crate::model::{ComponentKind as K, Intent, UiActivated};
use crate::text::Label;
use crate::tokens::{ColorToken, FontSize, FontWeight, Interaction};
use bevy::input_focus::InputFocus;
use bevy::picking::Pickable;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::{EditableText, EditableTextFilter, TextCursorStyle, TextEdit, TextEditChange};
use bevy::ui_widgets::TextInput;

/// Characters a text input accepts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CharSet {
    #[default]
    Any,
    /// 0-9 only (seeds, codes).
    Digits,
}

impl CharSet {
    pub fn allows(self, c: char) -> bool {
        match self {
            CharSet::Any => !c.is_control(),
            CharSet::Digits => c.is_ascii_digit(),
        }
    }
}

/// How a text input behaves.
#[derive(Clone, Debug, Default)]
pub struct InputSpec {
    pub chars: CharSet,
    pub max_chars: Option<usize>,
    /// Shown while the input is empty.
    pub placeholder: Option<Label>,
    pub initial: String,
    /// Fixed digit width (numbers, seeds).
    pub tabular: bool,
}

impl InputSpec {
    /// Whether `text` may be put into the input as a whole.
    pub fn accepts(&self, text: &str) -> bool {
        text.chars().all(|c| self.chars.allows(c))
            && self.max_chars.is_none_or(|m| text.chars().count() <= m)
    }
}

/// Current text of a text input, on the input element. Mirrors the editor.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct UiTextValue(pub String);

/// The editable part inside a text input.
#[derive(Component, Clone, Debug)]
pub struct InputField {
    pub spec: InputSpec,
}

/// Placeholder text inside a text input.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct InputPlaceholder;

/// Replace the text of the input with this id, e.g. a "roll new seed" button.
/// Unlike `UiInput::Type` this also works while the input is hidden.
#[derive(Message, Clone, Debug)]
pub struct UiSetText {
    pub id: UiId,
    pub text: String,
}

/// A single-line text input. Each change emits a `UiActivatedMsg` with `text`.
pub fn text_input(id: UiId, spec: InputSpec, intent: Intent) -> impl Bundle {
    let mut editable = EditableText::new(&spec.initial);
    editable.max_characters = spec.max_chars;
    let chars = spec.chars;
    let placeholder = spec
        .placeholder
        .clone()
        .unwrap_or_else(|| Label::Name(String::new()));
    (
        UiElement::new(id, K::TextInput),
        UiIntent(intent),
        UiTextValue(spec.initial.clone()),
        Hovered::default(),
        Node {
            align_items: AlignItems::Center,
            ..default()
        },
        Styled::Input,
        BackgroundColor::default(),
        BorderColor::default(),
        children![
            (
                InputField { spec },
                TextInput,
                editable,
                EditableTextFilter::new(move |c| chars.allows(c)),
                TextCursorStyle::default(),
                Node {
                    flex_grow: 1.0,
                    ..default()
                },
            ),
            (
                InputPlaceholder,
                Pickable::IGNORE,
                Node {
                    position_type: PositionType::Absolute,
                    ..default()
                },
                Styled::InputPlaceholder,
                Text::default(),
                UiText::new(placeholder).color(ColorToken::TextSecondary),
            ),
        ],
    )
}

pub(super) fn register(app: &mut App) {
    app.add_message::<UiSetText>()
        .add_observer(on_text_change)
        .add_systems(Update, set_texts.in_set(UiKitSystems::Input))
        .add_systems(
            Update,
            (style_fields, show_placeholders).in_set(UiKitSystems::Sync),
        )
        .add_systems(
            Update,
            focus_look
                .in_set(UiKitSystems::Style)
                .after(super::style::restyle),
        );
}

/// Replace the whole text; the filter of the field still applies.
pub(super) fn replace_text(editable: &mut EditableText, text: &str) {
    editable.queue_edit(TextEdit::SelectAll);
    if text.is_empty() {
        editable.queue_edit(TextEdit::Backspace);
    } else {
        editable.queue_edit(TextEdit::Insert(text.into()));
    }
}

/// The field entity of the input `input`.
pub(super) fn field_of(
    input: Entity,
    children: &Query<&Children>,
    fields: &Query<(), With<InputField>>,
) -> Option<Entity> {
    children
        .get(input)
        .ok()?
        .iter()
        .find(|c| fields.contains(*c))
}

fn set_texts(
    mut requests: MessageReader<UiSetText>,
    inputs: Query<(Entity, &UiElement)>,
    children: Query<&Children>,
    fields: Query<(), With<InputField>>,
    mut editors: Query<(&mut EditableText, &InputField)>,
) {
    for UiSetText { id, text } in requests.read() {
        let Some(field) = inputs
            .iter()
            .find(|(_, el)| el.kind == K::TextInput && el.id.as_ref() == Some(id))
            .and_then(|(e, _)| field_of(e, &children, &fields))
        else {
            warn!(code = "E-UI-0021", id = %id, "set text for unknown input");
            continue;
        };
        let Ok((mut editable, field)) = editors.get_mut(field) else {
            continue;
        };
        if !field.spec.accepts(text) {
            warn!(code = "E-UI-0025", id = %id, text, "text not allowed by this input");
            continue;
        }
        replace_text(&mut editable, text);
    }
}

fn on_text_change(
    ev: On<TextEditChange>,
    fields: Query<(&EditableText, &ChildOf), With<InputField>>,
    mut inputs: Query<(&UiElement, Option<&UiIntent>, &mut UiTextValue)>,
    mut out: MessageWriter<UiActivatedMsg>,
) {
    let Ok((editable, parent)) = fields.get(ev.event_target()) else {
        return;
    };
    let Ok((element, intent, mut value)) = inputs.get_mut(parent.parent()) else {
        return;
    };
    let text = editable.value().to_string();
    // Cursor moves also trigger the event; only report real changes.
    if value.0 == text {
        return;
    }
    value.0.clone_from(&text);
    if let Some(id) = element.id.clone() {
        out.write(UiActivatedMsg(UiActivated {
            id,
            intent: intent.map_or(Intent::Local, |i| i.0.clone()),
            value: None,
            text: Some(text),
        }));
    }
}

fn style_fields(
    theme: Res<Theme>,
    mut fields: Query<
        (
            Ref<InputField>,
            &mut TextFont,
            &mut TextColor,
            &mut TextCursorStyle,
        ),
        With<EditableText>,
    >,
) {
    let t = &theme.tokens;
    for (field, mut font, mut tint, mut cursor) in &mut fields {
        if !theme.is_changed() && !field.is_added() {
            continue;
        }
        *font = theme.text_font(
            t.font_px(FontSize::M),
            FontWeight::Regular,
            field.spec.tabular,
        );
        tint.0 = color(t.color(ColorToken::TextPrimary));
        *cursor = TextCursorStyle {
            color: color(t.color(ColorToken::TextPrimary)),
            selection_color: color(t.color(ColorToken::FocusRing).with_alpha(0.35)),
            unfocused_selection_color: Color::NONE,
            selected_text_color: None,
            selection_radius: 0.2,
        };
    }
}

fn show_placeholders(
    inputs: Query<(&UiTextValue, &Children), Changed<UiTextValue>>,
    mut placeholders: Query<&mut Visibility, With<InputPlaceholder>>,
) {
    for (value, children) in &inputs {
        for child in children.iter() {
            if let Ok(mut vis) = placeholders.get_mut(child) {
                *vis = if value.0.is_empty() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
            }
        }
    }
}

/// Border of an input: focus ring color while its field has the keyboard focus.
#[allow(clippy::type_complexity)]
fn focus_look(
    theme: Res<Theme>,
    focus: Res<InputFocus>,
    mut inputs: Query<(&Styled, &Children, &Hovered, &mut BorderColor), With<UiTextValue>>,
    changed: Query<(), (With<UiTextValue>, Or<(Changed<Styled>, Changed<Hovered>)>)>,
) {
    if !theme.is_changed() && !focus.is_changed() && changed.is_empty() {
        return;
    }
    let t = &theme.tokens;
    for (styled, children, hovered, mut border) in &mut inputs {
        if *styled != Styled::Input {
            continue;
        }
        let focused = focus.get().is_some_and(|f| children.contains(&f));
        let c = if focused {
            t.color(ColorToken::FocusRing)
        } else {
            let state = if hovered.0 {
                Interaction::Hover
            } else {
                Interaction::Idle
            };
            t.state_color(t.color(ColorToken::Border), state)
        };
        *border = BorderColor::all(color(c));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_checks_chars_and_length() {
        let spec = InputSpec {
            chars: CharSet::Digits,
            max_chars: Some(3),
            ..default()
        };
        assert!(spec.accepts("123"));
        assert!(spec.accepts(""));
        assert!(!spec.accepts("1234"));
        assert!(!spec.accepts("12a"));
        assert!(InputSpec::default().accepts("Grünstadt 7"));
        assert!(!InputSpec::default().accepts("a\nb"));
    }
}
