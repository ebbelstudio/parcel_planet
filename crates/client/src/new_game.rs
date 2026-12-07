//! New-game dialog with the world seed, and the seed badge of the running world.
//!
//! The seed field starts empty, which means "random". The dice button puts a
//! fresh random seed into the field; a typed seed builds that exact world.
//! Starting emits [`NewGameRequest`] with the chosen seed; the link to the
//! session sends it as `game.new {seed}`.

use bevy::clipboard::Clipboard;
use bevy::prelude::*;
use serde_json::json;
use ui_kit::model::Intent;
use ui_kit::text::Label;
use ui_kit::widgets::build::*;
use ui_kit::widgets::{
    ButtonVariant as V, CharSet, Dismisses, InputSpec, UiActivatedMsg, UiElement, UiSetText,
    UiText, UiTextValue, text_input,
};
use ui_kit::{UiId, t, ui_id};

pub const DIALOG: &str = "newgame.dialog.main";
pub const SEED_INPUT: &str = "newgame.dialog.seed";
const SEED_ERROR: &str = "newgame.dialog.seed_error";
pub const SEED_BADGE: &str = "hud.world.seed";
const HUD_PANEL: &str = "hud.world.panel";
const HUD_NEW_GAME: &str = "hud.world.new_game";
/// A u64 has at most 20 digits; larger numbers are caught by parsing.
const SEED_MAX_DIGITS: usize = 20;

/// Client commands handled here.
pub const COMMANDS: [&str; 4] = [
    "newgame.open",
    "newgame.roll_seed",
    "newgame.start",
    "world.copy_seed",
];

/// The player started a new world with this seed.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewGameRequest {
    pub seed: u64,
}

/// Seed of the running world, shown in the seed badge. Set by the session
/// link from `world.summary`, and right away when a new game is requested.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WorldSeed(pub Option<u64>);

/// What the seed field holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeedChoice {
    Random,
    Fixed(u64),
    /// Digits that do not fit into a seed.
    TooLarge,
}

pub fn parse_seed(text: &str) -> SeedChoice {
    let digits = text.trim();
    if digits.is_empty() {
        return SeedChoice::Random;
    }
    digits
        .parse::<u64>()
        .map_or(SeedChoice::TooLarge, SeedChoice::Fixed)
}

pub struct NewGamePlugin;

impl Plugin for NewGamePlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<NewGameRequest>()
            .init_resource::<WorldSeed>()
            .add_systems(Startup, spawn_dialog)
            .add_systems(Update, (handle_commands, show_seed).chain());
    }
}

fn client(name: &str) -> Intent {
    Intent::Client {
        name: name.into(),
        args: json!({}),
    }
}

/// The badge with the seed of the running world and a copy button.
pub fn spawn_seed_badge(parent: &mut ChildSpawnerCommands) {
    parent.spawn(row()).with_children(|r| {
        r.spawn(caption(t("ui-world-seed")));
        r.spawn((named_text(
            ui_id(SEED_BADGE),
            UiText::new(t("ui-world-seed-none")).tabular(),
        ),));
        r.spawn(icon_button(
            ui_id("hud.world.seed_copy"),
            "copy",
            t("ui-world-seed-copy"),
            client("world.copy_seed"),
        ));
    });
}

/// Small panel of the world view: seed of the running world and a button
/// that opens the new-game dialog.
/// Hidden at start; the globe button of the HUD menu opens it.
pub fn spawn_world_hud(mut commands: Commands, theme: Res<ui_kit::widgets::Theme>) {
    let tk = &theme.tokens;
    let left = f32::from(tk.space(ui_kit::tokens::Space::S3));
    let top = left * 2.0 + f32::from(tk.hud.badge);
    commands
        .spawn(panel(ui_id(HUD_PANEL), t("ui-world-hud"), PanelAnchor::TopLeft { left, top }))
        .with_children(|p| {
            p.spawn(panel_body()).with_children(|b| {
                spawn_seed_badge(b);
                b.spawn(button(
                    ui_id(HUD_NEW_GAME),
                    V::Secondary,
                    t("ui-newgame-open"),
                    client("newgame.open"),
                ));
            });
        })
        .entry::<Node>()
        .and_modify(|mut n| n.display = Display::None);
}

fn spawn_dialog(mut commands: Commands) {
    let id = ui_id(DIALOG);
    commands
        .spawn(dialog_frame(id.clone()))
        .insert(Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            display: Display::None,
            ..default()
        })
        .with_children(|frame| {
            frame
                .spawn(dialog_card(t("ui-newgame-title")))
                .with_children(|card| {
                    card.spawn(text(t("ui-newgame-intro")));
                    card.spawn(column()).with_children(|c| {
                        c.spawn(caption(t("ui-newgame-seed")));
                        c.spawn(row()).with_children(|r| {
                            r.spawn(text_input(
                                ui_id(SEED_INPUT),
                                InputSpec {
                                    chars: CharSet::Digits,
                                    max_chars: Some(SEED_MAX_DIGITS),
                                    placeholder: Some(t("ui-newgame-seed-random")),
                                    initial: String::new(),
                                    tabular: true,
                                },
                                Intent::Local,
                            ));
                            r.spawn(icon_button(
                                ui_id("newgame.dialog.roll"),
                                "dice-five",
                                t("ui-newgame-seed-roll"),
                                client("newgame.roll_seed"),
                            ));
                        });
                        c.spawn(caption(t("ui-newgame-seed-hint")));
                        c.spawn((
                            named_text(
                                ui_id(SEED_ERROR),
                                UiText::new(t("ui-newgame-seed-too-large"))
                                    .color(ui_kit::tokens::ColorToken::StatusError),
                            ),
                            Node {
                                display: Display::None,
                                ..default()
                            },
                        ));
                    });
                    card.spawn(dialog_actions()).with_children(|a| {
                        a.spawn((
                            button(
                                id.child("cancel").expect("valid id"),
                                V::Secondary,
                                t("ui-common-cancel"),
                                Intent::Local,
                            ),
                            Dismisses(id.clone()),
                        ));
                        a.spawn(button(
                            id.child("start").expect("valid id"),
                            V::Primary,
                            t("ui-newgame-start"),
                            client("newgame.start"),
                        ));
                    });
                });
        });
}

#[allow(clippy::too_many_arguments)]
fn handle_commands(
    mut activated: MessageReader<UiActivatedMsg>,
    mut set_text: MessageWriter<UiSetText>,
    mut requests: MessageWriter<NewGameRequest>,
    mut world_seed: ResMut<WorldSeed>,
    mut clipboard: ResMut<Clipboard>,
    inputs: Query<(&UiElement, &UiTextValue)>,
    mut nodes: Query<(&UiElement, &mut Node)>,
) {
    let seed_input = ui_id(SEED_INPUT);
    for UiActivatedMsg(a) in activated.read() {
        let Intent::Client { name, .. } = &a.intent else {
            continue;
        };
        match name.as_str() {
            "newgame.open" => {
                set_display(&mut nodes, DIALOG, true);
                set_display(&mut nodes, SEED_ERROR, false);
                set_text.write(UiSetText {
                    id: seed_input.clone(),
                    text: String::new(),
                });
            }
            "newgame.roll_seed" => {
                set_display(&mut nodes, SEED_ERROR, false);
                set_text.write(UiSetText {
                    id: seed_input.clone(),
                    text: protocol::GameSettings::random_seed().to_string(),
                });
            }
            "newgame.start" => {
                let typed = inputs
                    .iter()
                    .find(|(el, _)| el.id.as_ref() == Some(&seed_input))
                    .map_or("", |(_, v)| v.0.as_str());
                let seed = match parse_seed(typed) {
                    SeedChoice::Random => protocol::GameSettings::random_seed(),
                    SeedChoice::Fixed(seed) => seed,
                    SeedChoice::TooLarge => {
                        warn!(code = "E-UI-0026", seed = typed, "seed too large");
                        set_display(&mut nodes, SEED_ERROR, true);
                        continue;
                    }
                };
                info!(seed, random = typed.is_empty(), "new game requested");
                world_seed.0 = Some(seed);
                requests.write(NewGameRequest { seed });
                set_display(&mut nodes, DIALOG, false);
            }
            "world.copy_seed" => {
                if let Some(seed) = world_seed.0
                    && let Err(e) = clipboard.set_text(seed.to_string())
                {
                    warn!(code = "E-UI-0027", error = ?e, "cannot copy seed");
                }
            }
            _ => {}
        }
    }
}

fn set_display(nodes: &mut Query<(&UiElement, &mut Node)>, id: &str, shown: bool) {
    let id: UiId = ui_id(id);
    for (el, mut node) in nodes.iter_mut() {
        if el.id.as_ref() == Some(&id) {
            node.display = if shown { Display::Flex } else { Display::None };
        }
    }
}

/// Keep the badge text in step with [`WorldSeed`].
fn show_seed(seed: Res<WorldSeed>, mut badges: Query<(&UiElement, &mut UiText)>) {
    if !seed.is_changed() {
        return;
    }
    let badge = ui_id(SEED_BADGE);
    for (el, mut text) in &mut badges {
        if el.id.as_ref() == Some(&badge) {
            // Raw digits without grouping, so the text can be typed back as is.
            text.label = match seed.0 {
                Some(s) => Label::Name(s.to_string()),
                None => t("ui-world-seed-none"),
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_field_means_random() {
        assert_eq!(parse_seed(""), SeedChoice::Random);
        assert_eq!(parse_seed("  "), SeedChoice::Random);
    }

    #[test]
    fn typed_seed_is_kept_exactly() {
        assert_eq!(parse_seed("42"), SeedChoice::Fixed(42));
        assert_eq!(parse_seed("007"), SeedChoice::Fixed(7));
        assert_eq!(
            parse_seed("18446744073709551615"),
            SeedChoice::Fixed(u64::MAX)
        );
    }

    #[test]
    fn hud_ids_are_valid() {
        // ui_id panics at start on an invalid id (07.12.2026: "hud.world" had two parts)
        for id in [HUD_PANEL, HUD_NEW_GAME, SEED_BADGE, DIALOG, SEED_INPUT, SEED_ERROR] {
            assert!(UiId::new(id).is_ok(), "{id}");
        }
    }

    #[test]
    fn too_large_seed_is_rejected() {
        assert_eq!(parse_seed("18446744073709551616"), SeedChoice::TooLarge);
    }
}
