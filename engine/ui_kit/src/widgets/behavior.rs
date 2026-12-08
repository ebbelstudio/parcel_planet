//! Behavior of kit components: turning widget events into [`UiActivatedMsg`],
//! test input by id, localization, tooltips, toasts and dev-mode checks.

use super::input::{InputField, field_of, replace_text};
use super::style::Styled;
use super::theme::{L10n, Theme, UiSettings, color};
use super::{
    ChoiceIndex, Dismisses, Explain, TabPage, UiActivatedMsg, UiElement, UiIcon, UiInputMsg,
    UiIntent, UiRange, UiText, UiValue,
};
use crate::id::UiId;
use crate::model::{ComponentKind as K, Intent, UiActivated, UiInput};
use crate::text::Label;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::text::EditableText;
use bevy::ui::{Checked, InteractionDisabled, UiGlobalTransform};
use bevy::ui_widgets::{
    Activate, Button, Checkbox, SetChecked, SetSliderValue, SliderThumb, SliderValue,
    SliderValueChange, ToggleChecked, ValueChange,
};
use std::collections::BTreeSet;

/// Header of a panel; dragging it moves the panel.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct DragHandle;

/// Time left before a toast closes by itself.
#[derive(Component, Clone, Debug)]
pub struct ToastTimer(pub Timer);

/// Marks the screen's tooltip node.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct TooltipLayer;

/// Element hovered through the test interface (`ui.hover`), shown like a
/// pointer hover until another element is hovered.
#[derive(Resource, Default, Debug)]
pub struct ForcedHover(pub Option<Entity>);

/// Set order of the kit's update systems.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum UiKitSystems {
    Input,
    Sync,
    Style,
}

pub(super) fn register(app: &mut App) {
    app.init_resource::<ForcedHover>()
        .configure_sets(
            Update,
            (UiKitSystems::Input, UiKitSystems::Sync, UiKitSystems::Style).chain(),
        )
        .add_observer(on_activate)
        .add_observer(on_checked)
        .add_observer(on_slider)
        .add_observer(on_drag)
        .add_observer(on_start_checked)
        .add_systems(
            Update,
            (apply_settings, handle_input)
                .chain()
                .in_set(UiKitSystems::Input),
        )
        .add_systems(
            Update,
            (
                localize,
                render_icons,
                sync_slider_thumbs,
                sync_progress,
                mirror_checked,
                tick_toasts,
                show_tooltip,
            )
                .in_set(UiKitSystems::Sync),
        )
        .add_systems(Update, super::style::restyle.in_set(UiKitSystems::Style))
        .add_systems(Update, super::style::slant_rotation.in_set(UiKitSystems::Style))
        .add_systems(PostUpdate, dev_checks.after(bevy::ui::UiSystems::Layout));
}

fn emit(
    out: &mut MessageWriter<UiActivatedMsg>,
    element: &UiElement,
    intent: Option<&UiIntent>,
    value: Option<i64>,
) {
    let Some(id) = element.id.clone() else { return };
    let intent = intent.map_or(Intent::Local, |i| i.0.clone());
    out.write(UiActivatedMsg(UiActivated {
        id,
        intent,
        value,
        text: None,
    }));
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn on_activate(
    ev: On<Activate>,
    controls: Query<(
        &UiElement,
        Option<&UiIntent>,
        Option<&ChoiceIndex>,
        Option<&Dismisses>,
        Option<&ChildOf>,
    )>,
    mut groups: Query<(&UiElement, &mut UiValue, Option<&UiIntent>, &Children)>,
    choices: Query<&ChoiceIndex>,
    mut pages: Query<(&TabPage, &mut Node)>,
    targets: Query<(Entity, &UiElement)>,
    mut commands: Commands,
    mut out: MessageWriter<UiActivatedMsg>,
) {
    let Ok((element, intent, choice, dismisses, parent)) = controls.get(ev.entity) else {
        return;
    };
    if let Some(target) = dismisses {
        hide(&mut commands, &targets, &target.0);
    }
    match (element.kind, choice, parent) {
        (K::Segment | K::Tab, Some(choice), Some(parent)) => {
            let Ok((group, mut value, group_intent, children)) = groups.get_mut(parent.parent())
            else {
                return;
            };
            if value.0 == choice.0 as i64 {
                return;
            }
            value.0 = choice.0 as i64;
            for child in children.iter() {
                if let Ok(c) = choices.get(child) {
                    if c.0 == choice.0 {
                        commands.entity(child).insert(Checked);
                    } else {
                        commands.entity(child).remove::<Checked>();
                    }
                }
            }
            if group.kind == K::Tabs
                && let Some(tabs_id) = &group.id
            {
                for (page, mut node) in &mut pages {
                    if &page.tabs == tabs_id {
                        node.display = if page.index == choice.0 {
                            Display::Flex
                        } else {
                            Display::None
                        };
                    }
                }
            }
            emit(&mut out, group, group_intent, Some(choice.0 as i64));
        }
        _ => {
            if element.kind == K::Toast {
                commands.entity(ev.entity).despawn();
            }
            emit(&mut out, element, intent, None);
        }
    }
}

fn hide(commands: &mut Commands, targets: &Query<(Entity, &UiElement)>, id: &UiId) {
    for (e, el) in targets {
        if el.id.as_ref() == Some(id) {
            if el.kind == K::Toast {
                commands.entity(e).despawn();
            } else {
                commands
                    .entity(e)
                    .entry::<Node>()
                    .and_modify(|mut n| n.display = Display::None);
            }
        }
    }
}

fn on_start_checked(
    ev: On<Add<super::build::StartChecked>>,
    q: Query<&super::build::StartChecked>,
    mut commands: Commands,
) {
    if q.get(ev.entity).is_ok_and(|s| s.0) {
        commands.entity(ev.entity).insert(Checked);
    }
}

fn on_checked(
    ev: On<ValueChange<bool>>,
    controls: Query<(&UiElement, Option<&UiIntent>)>,
    mut commands: Commands,
    mut out: MessageWriter<UiActivatedMsg>,
) {
    let entity = ev.source;
    let mut e = commands.entity(entity);
    if ev.value {
        e.insert(Checked);
    } else {
        e.remove::<Checked>();
    }
    e.insert(UiValue(i64::from(ev.value)));
    if let Ok((element, intent)) = controls.get(entity) {
        emit(&mut out, element, intent, Some(i64::from(ev.value)));
    }
}

fn on_slider(
    ev: On<ValueChange<f32>>,
    mut sliders: Query<(&UiElement, &mut UiRange, Option<&UiIntent>)>,
    mut commands: Commands,
    mut out: MessageWriter<UiActivatedMsg>,
) {
    let Ok((element, mut range, intent)) = sliders.get_mut(ev.source) else {
        return;
    };
    let value = range.0.set(ev.value.round() as i64);
    commands
        .entity(ev.source)
        .insert((SliderValue(value as f32), UiValue(value)));
    if ev.is_final {
        emit(&mut out, element, intent, Some(value));
    }
}

fn on_drag(
    ev: On<bevy::picking::events::PointerDrag>,
    handles: Query<&ChildOf, With<DragHandle>>,
    mut nodes: Query<&mut Node>,
    scale: Res<UiScale>,
) {
    let Ok(parent) = handles.get(ev.entity) else {
        return;
    };
    let Ok(mut node) = nodes.get_mut(parent.parent()) else {
        return;
    };
    let d = ev.delta / scale.0.max(0.01);
    if let Val::Px(x) = node.left {
        node.left = Val::Px(x + d.x);
    } else if let Val::Px(x) = node.right {
        node.right = Val::Px(x - d.x);
    }
    if let Val::Px(y) = node.top {
        node.top = Val::Px(y + d.y);
    }
}

fn apply_settings(
    settings: Res<UiSettings>,
    theme: Res<Theme>,
    mut l10n: ResMut<L10n>,
    mut scale: ResMut<UiScale>,
) {
    if !settings.is_changed() {
        return;
    }
    if l10n.0.active() != settings.language
        && let Err(e) = l10n.0.set_language(&settings.language)
    {
        error!(code = "E-UI-0020", error = %e, "cannot switch language");
    }
    let s = theme.tokens.clamp_scale(settings.scale);
    if scale.0 != s {
        scale.0 = s;
    }
}

#[allow(clippy::type_complexity)]
fn handle_input(
    mut inputs: MessageReader<UiInputMsg>,
    elements: Query<(
        Entity,
        &UiElement,
        Has<Button>,
        Has<Checkbox>,
        Has<UiRange>,
        Has<InteractionDisabled>,
        Option<&ComputedNode>,
        Option<&InheritedVisibility>,
    )>,
    children: Query<&Children>,
    fields: Query<(), With<InputField>>,
    mut editors: Query<(&mut EditableText, &InputField)>,
    mut forced: ResMut<ForcedHover>,
    mut commands: Commands,
) {
    for UiInputMsg(input) in inputs.read() {
        let id = input.id();
        let Some((entity, element, is_button, is_check, is_range, disabled, computed, visibility)) =
            elements
                .iter()
                .find(|(_, el, ..)| el.id.as_ref() == Some(id))
        else {
            warn!(code = "E-UI-0021", id = %id, "ui input for unknown id");
            continue;
        };
        // A hidden control (closed dialog, other tab) cannot be used by a
        // person, so the test interface cannot use it either.
        let shown = computed.is_some_and(|c| c.size.x > 0.0 && c.size.y > 0.0)
            && visibility.is_none_or(|v| v.get());
        if !shown {
            warn!(code = "E-UI-0024", id = %id, "ui input on hidden element ignored");
            continue;
        }
        if disabled && !matches!(input, UiInput::Hover { .. }) {
            warn!(code = "E-UI-0022", id = %id, "ui input on disabled element ignored");
            continue;
        }
        match input {
            UiInput::Click { .. } if is_check => commands.trigger(ToggleChecked { entity }),
            UiInput::Click { .. } if is_button => commands.trigger(Activate { entity }),
            UiInput::SetValue { value, .. } if is_range => commands.trigger(SetSliderValue {
                entity,
                change: SliderValueChange::Absolute(*value as f32),
            }),
            UiInput::SetValue { value, .. } if is_check => commands.trigger(SetChecked {
                entity,
                checked: *value != 0,
            }),
            UiInput::Hover { .. } => forced.0 = Some(entity),
            UiInput::Type { text, .. } if element.kind == K::TextInput => {
                let Some((mut editable, field)) =
                    field_of(entity, &children, &fields).and_then(|f| editors.get_mut(f).ok())
                else {
                    continue;
                };
                if field.spec.accepts(text) {
                    replace_text(&mut editable, text);
                } else {
                    warn!(code = "E-UI-0025", id = %id, text, "text not allowed by this input");
                }
            }
            _ => warn!(code = "E-UI-0023", id = %id, ?input, "element does not accept this input"),
        }
    }
}

fn localize(
    l10n: Res<L10n>,
    theme: Res<Theme>,
    mut texts: Query<(Ref<UiText>, &mut Text, &mut TextFont, &mut TextColor)>,
) {
    let all = l10n.is_changed() || theme.is_changed();
    for (ui, mut text, mut font, mut tint) in &mut texts {
        if !all && !ui.is_changed() {
            continue;
        }
        let s = ui.label.resolve(&l10n.0);
        if text.0 != s {
            text.0 = s;
        }
        *font = theme.text_font(theme.tokens.font_px(ui.size), ui.weight, ui.tabular);
        tint.0 = color(theme.tokens.color(ui.color));
    }
}

fn render_icons(
    theme: Res<Theme>,
    mut icons: Query<(Ref<UiIcon>, &mut Text, &mut TextFont, &mut TextColor)>,
) {
    for (icon, mut text, mut font, mut tint) in &mut icons {
        if !theme.is_changed() && !icon.is_changed() {
            continue;
        }
        text.0 = theme.icon(&icon.name);
        let size = if icon.large {
            theme.tokens.size.icon_large
        } else {
            theme.tokens.size.icon
        };
        *font = theme.icon_font(size);
        tint.0 = color(theme.tokens.color(icon.color));
    }
}

fn sync_slider_thumbs(
    theme: Res<Theme>,
    sliders: Query<(&UiRange, &Children), Changed<UiRange>>,
    mut thumbs: Query<&mut Node, With<SliderThumb>>,
) {
    let thumb = f32::from(theme.tokens.size.slider_thumb);
    for (range, children) in &sliders {
        let f = range.0.fraction();
        for child in children.iter() {
            if let Ok(mut node) = thumbs.get_mut(child) {
                node.left = Val::Percent(f * 100.0);
                node.margin.left = Val::Px(-thumb * f);
            }
        }
    }
}

fn sync_progress(
    bars: Query<(&UiElement, &UiValue, &Children), Changed<UiValue>>,
    mut fills: Query<(&Styled, &mut Node)>,
) {
    for (el, value, children) in &bars {
        if el.kind != K::ProgressBar {
            continue;
        }
        for child in children.iter() {
            if let Ok((Styled::ProgressFill(_), mut node)) = fills.get_mut(child) {
                node.width = Val::Percent(value.0.clamp(0, 1000) as f32 / 10.0);
            }
        }
    }
}

/// The box of a checkbox is a child; it shows the checked state of its parent.
#[allow(clippy::type_complexity)]
fn mirror_checked(
    boxes: Query<
        (&Children, Has<Checked>),
        (With<Checkbox>, Or<(Added<Checked>, Changed<UiValue>)>),
    >,
    styled: Query<&Styled>,
    mut commands: Commands,
) {
    for (children, checked) in &boxes {
        for child in children.iter() {
            if matches!(styled.get(child), Ok(Styled::Checkbox)) {
                if checked {
                    commands.entity(child).insert(Checked);
                } else {
                    commands.entity(child).remove::<Checked>();
                }
            }
        }
    }
}

fn tick_toasts(
    time: Res<Time>,
    mut toasts: Query<(Entity, &mut ToastTimer, Option<&Hovered>)>,
    mut commands: Commands,
) {
    for (e, mut timer, hovered) in &mut toasts {
        if hovered.is_some_and(|h| h.0) {
            continue;
        }
        if timer.0.tick(time.delta()).is_finished() {
            commands.entity(e).despawn();
        }
    }
}

#[allow(clippy::type_complexity)]
fn show_tooltip(
    l10n: Res<L10n>,
    mut forced: ResMut<ForcedHover>,
    hovered: Query<(
        Entity,
        &Explain,
        &Hovered,
        &ComputedNode,
        &UiGlobalTransform,
    )>,
    explained: Query<(&Explain, &ComputedNode, &UiGlobalTransform)>,
    mut layer: Query<(&mut Node, &Children), With<TooltipLayer>>,
    mut texts: Query<&mut UiText>,
) {
    if forced.0.is_some_and(|e| explained.get(e).is_err()) {
        forced.0 = None;
    }
    let pointer = hovered.iter().find(|(_, _, h, ..)| h.0).map(|(e, ..)| e);
    if pointer.is_some() {
        forced.0 = None;
    }
    let target = pointer.or(forced.0).and_then(|e| explained.get(e).ok());
    for (mut node, children) in &mut layer {
        let Some((explain, computed, transform)) = target else {
            if node.display != Display::None {
                node.display = Display::None;
            }
            continue;
        };
        let k = computed.inverse_scale_factor;
        let center = transform.translation * k;
        let size = computed.size * k;
        node.display = Display::Flex;
        node.left = Val::Px(center.x - size.x / 2.0);
        node.top = Val::Px(center.y + size.y / 2.0 + 4.0);
        for child in children.iter() {
            if let Ok(mut t) = texts.get_mut(child) {
                let resolved = Label::Name(explain.0.resolve(&l10n.0));
                if t.label != resolved {
                    t.label = resolved;
                }
            }
        }
    }
}

/// Dev mode: log interactive elements without id, duplicate ids and clipped
/// texts, each once.
fn dev_checks(world: &mut World, mut reported: Local<BTreeSet<String>>, mut frame: Local<u32>) {
    *frame = frame.wrapping_add(1);
    if !world.resource::<UiSettings>().dev_mode || !(*frame).is_multiple_of(30) {
        return;
    }
    let tree = super::tree::ui_tree(world);
    for issue in tree.issues() {
        if reported.insert(issue.message.clone()) {
            error!(code = issue.code, "{}", issue.message);
        }
    }
}
