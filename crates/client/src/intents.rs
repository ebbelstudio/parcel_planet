//! Turns used controls into commands. Game commands are queued for the
//! simulation (the session link comes with the foundation's server); client
//! commands change only the display.

use bevy::prelude::*;
use serde_json::Value;
use ui_kit::model::Intent;
use ui_kit::widgets::build::toast;
use ui_kit::widgets::{Status, Theme, UiActivatedMsg, UiElement, UiSettings};
use ui_kit::{UiId, ui_id};

/// Game commands produced by the UI, oldest first. The session drains it.
#[derive(Resource, Default, Debug)]
pub struct OutgoingCommands(pub Vec<Value>);

/// Languages in the order of the language switch.
pub const LANGUAGE_ORDER: [&str; 3] = ["de", "en", "qps"];

pub struct IntentsPlugin;

impl Plugin for IntentsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<OutgoingCommands>()
            .add_systems(Update, route_intents);
    }
}

#[allow(clippy::too_many_arguments)]
fn route_intents(
    mut activated: MessageReader<UiActivatedMsg>,
    mut outgoing: ResMut<OutgoingCommands>,
    mut settings: ResMut<UiSettings>,
    mut elements: Query<(&UiElement, &mut Node)>,
    stacks: Query<(Entity, &UiElement)>,
    theme: Res<Theme>,
    mut toast_counter: Local<u32>,
    mut commands: Commands,
) {
    for UiActivatedMsg(a) in activated.read() {
        info!(id = %a.id, intent = ?a.intent, value = ?a.value, "control used");
        if let Some(cmd) = a.game_command() {
            outgoing.0.push(cmd);
            continue;
        }
        let Intent::Client { name, args } = &a.intent else {
            continue;
        };
        match name.as_str() {
            "ui.set_language" => {
                if let Some(lang) = a
                    .value
                    .and_then(|v| LANGUAGE_ORDER.get(usize::try_from(v).ok()?))
                {
                    settings.language = (*lang).to_string();
                }
            }
            "ui.set_scale" => {
                if let Some(percent) = a.value {
                    settings.scale = percent as f32 / 100.0;
                }
            }
            "ui.open" => {
                let Some(target) = args.get("id").and_then(Value::as_str) else {
                    continue;
                };
                for (el, mut node) in &mut elements {
                    if el.id.as_ref().is_some_and(|i| i.as_str() == target) {
                        node.display = Display::Flex;
                    }
                }
            }
            "ui.toast" => {
                let (Some(stack), Some(key)) = (
                    args.get("stack").and_then(Value::as_str),
                    args.get("message").and_then(Value::as_str),
                ) else {
                    continue;
                };
                let status: Status = args
                    .get("status")
                    .cloned()
                    .and_then(|s| serde_json::from_value(s).ok())
                    .unwrap_or(Status::Info);
                let Some((stack_entity, stack_el)) = stacks
                    .iter()
                    .find(|(_, el)| el.id.as_ref().is_some_and(|i| i.as_str() == stack))
                else {
                    continue;
                };
                let base: UiId = stack_el
                    .id
                    .clone()
                    .unwrap_or_else(|| ui_id("hud.toasts.stack"));
                *toast_counter += 1;
                let id = base
                    .child(format!("t{}", *toast_counter))
                    .unwrap_or_else(|_| ui_id("hud.toasts.unknown"));
                let jump = args
                    .get("jump")
                    .cloned()
                    .map_or(Intent::Local, |j| Intent::Client {
                        name: "ui.open".into(),
                        args: j,
                    });
                commands.entity(stack_entity).with_child(toast(
                    id,
                    status,
                    ui_kit::t(key),
                    jump,
                    theme.tokens.toast_seconds,
                ));
            }
            other if crate::new_game::COMMANDS.contains(&other) || crate::hud::COMMANDS.contains(&other) => {}
            other if crate::world::minimap::COMMANDS.contains(&other) => {}
            other if crate::world::lots::COMMANDS.contains(&other) => {}
            other if crate::world::select::COMMANDS.contains(&other) => {}
            other => warn!(
                code = "E-UI-0030",
                command = other,
                "unknown client command"
            ),
        }
    }
}
