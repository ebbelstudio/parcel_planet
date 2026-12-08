//! The UI tree for the test interface (`ui.tree`): every kit element with
//! id, component, text key, shown text, visibility, state and position.

use super::theme::{L10n, UiSettings};
use super::{UiElement, UiText, UiTextValue, UiValue};
use crate::model::{ComponentKind, Rect, UiNode, UiTree};
use bevy::ecs::system::SystemState;
use bevy::prelude::*;
use bevy::text::TextLayoutInfo;
use bevy::ui::{Checked, InteractionDisabled, UiGlobalTransform};
use bevy::window::PrimaryWindow;

type NodeQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static UiElement,
        &'static ComputedNode,
        &'static UiGlobalTransform,
        Option<&'static InheritedVisibility>,
        Has<InteractionDisabled>,
        Option<&'static UiValue>,
        Has<Checked>,
        Option<&'static UiTextValue>,
    ),
>;

type TextQuery<'w, 's> = Query<
    'w,
    's,
    (
        &'static UiText,
        &'static Text,
        Option<&'static TextLayoutInfo>,
        &'static ComputedNode,
    ),
>;

/// Build the tree from the current frame's layout.
#[allow(clippy::type_complexity)]
pub fn ui_tree(world: &mut World) -> UiTree {
    let mut state: SystemState<(
        NodeQuery,
        TextQuery,
        Query<&Children>,
        Query<&Window, With<PrimaryWindow>>,
        Res<UiSettings>,
        Res<L10n>,
        Res<UiScale>,
    )> = SystemState::new(world);
    let (nodes, texts, children, windows, settings, l10n, scale) =
        state.get(world).expect("ui tree resources exist");
    let viewport = windows
        .single()
        .map(|w| Rect {
            x: 0.0,
            y: 0.0,
            w: w.width() / scale.0,
            h: w.height() / scale.0,
        })
        .unwrap_or_default();

    let mut out = Vec::new();
    for (entity, element, computed, transform, visibility, disabled, value, checked, typed) in
        &nodes
    {
        let k = computed.inverse_scale_factor;
        let size = computed.size * k;
        let center = transform.translation * k;
        let rect = Rect {
            x: center.x - size.x / 2.0,
            y: center.y - size.y / 2.0,
            w: size.x,
            h: size.y,
        };
        let visible = visibility.is_none_or(|v| v.get()) && size.x > 0.0 && size.y > 0.0;
        // A text input reports what is typed, not its placeholder.
        let (text_key, text, clipped) = match typed {
            Some(t) => (None, Some(t.0.clone()), false),
            None => first_text(entity, &texts, &children),
        };
        out.push(UiNode {
            id: element.id.clone(),
            component: element.kind,
            text_key,
            text,
            visible,
            enabled: !disabled,
            rect,
            // Segments and tabs report whether they are selected.
            value: value.map(|v| v.0).or_else(|| {
                matches!(element.kind, ComponentKind::Segment | ComponentKind::Tab)
                    .then_some(i64::from(checked))
            }),
            clipped,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    UiTree {
        language: l10n.0.active().to_string(),
        scale: settings.scale,
        viewport,
        nodes: out,
    }
}

/// Text of the element itself or its first text descendant (depth first).
fn first_text(
    entity: Entity,
    texts: &TextQuery,
    children: &Query<&Children>,
) -> (Option<String>, Option<String>, bool) {
    let mut stack = vec![entity];
    while let Some(e) = stack.pop() {
        if let Ok((ui, text, layout, computed)) = texts.get(e) {
            let clipped = layout.is_some_and(|l| {
                l.size.x > computed.size.x + 1.0 || l.size.y > computed.size.y + 1.0
            });
            return (
                ui.label.key().map(str::to_string),
                Some(text.0.clone()),
                clipped,
            );
        }
        if let Ok(c) = children.get(e) {
            stack.extend(c.iter().rev());
        }
    }
    (None, None, false)
}
