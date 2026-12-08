//! Component gallery: every kit component in its states (spec: dev-mode
//! screen and screenshot test). Ids start with `gallery.`.

use crate::intents::LANGUAGE_ORDER;
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use serde_json::json;
use ui_kit::model::{Intent, RangeModel};
use ui_kit::text::{Label, TextArg, TextRef};
use ui_kit::tokens::{ColorToken, FontSize, FontWeight, Space};
use ui_kit::widgets::build::*;
use ui_kit::widgets::{ButtonVariant as V, HudTone, SlantSide, Status, Styled, Theme};
use ui_kit::{t, ui_id};

pub struct GalleryPlugin;

impl Plugin for GalleryPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_gallery);
    }
}

fn client(name: &str, args: serde_json::Value) -> Intent {
    Intent::Client {
        name: name.into(),
        args,
    }
}

/// Example game command, so the gallery shows the real path into the simulation.
fn game(command: serde_json::Value, value_field: Option<&str>) -> Intent {
    Intent::Game {
        command,
        value_field: value_field.map(str::to_string),
    }
}

fn spawn_gallery(
    mut commands: Commands,
    theme: Res<Theme>,
    settings: Res<ui_kit::widgets::UiSettings>,
) {
    let pad = Val::Px(f32::from(theme.tokens.space(Space::S5)));
    let root = commands
        .spawn(screen(ui_id("gallery.screen.root")))
        .insert(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(pad),
            row_gap: pad,
            overflow: Overflow::scroll_y(),
            ..default()
        })
        .id();

    commands.entity(root).with_children(|p| {
        // Header: title, language, scale.
        p.spawn(row()).with_children(|r| {
            r.spawn(styled_text(
                ui_kit::widgets::UiText::new(t("ui-gallery-title"))
                    .size(ui_kit::tokens::FontSize::Xxl)
                    .weight(ui_kit::tokens::FontWeight::Bold),
            ));
            let lang = ui_id("gallery.header.language");
            let selected = LANGUAGE_ORDER.iter().position(|l| *l == settings.language).unwrap_or(0);
            r.spawn(segmented(lang.clone(), selected, client("ui.set_language", json!({})))).with_children(|s| {
                for (i, code) in LANGUAGE_ORDER.iter().enumerate() {
                    s.spawn(segment(&lang, code, i, i == selected, t(&format!("ui-language-{code}"))));
                }
            });
            r.spawn(caption(t("ui-common-scale")));
            r.spawn(slider(ui_id("gallery.header.scale"), RangeModel::new(75, 200, 25, 100), client("ui.set_scale", json!({}))));
        });

        // New world and the seed of the running world.
        p.spawn(section()).with_children(|s| {
            s.spawn(heading(t("ui-gallery-world")));
            s.spawn(row()).with_children(|r| {
                r.spawn(button(ui_id("gallery.world.new_game"), V::Primary, t("ui-newgame-open"), client("newgame.open", json!({}))));
                crate::new_game::spawn_seed_badge(r);
            });
        });

        // Buttons.
        p.spawn(section()).with_children(|s| {
            s.spawn(heading(t("ui-gallery-buttons")));
            s.spawn(row()).with_children(|r| {
                r.spawn(button(
                    ui_id("gallery.buttons.primary"),
                    V::Primary,
                    t("ui-gallery-button-primary"),
                    game(json!({"name": "vehicle.buy", "v": 1, "firm": 1, "model": "postvan_a"}), None),
                ));
                r.spawn(button(ui_id("gallery.buttons.secondary"), V::Secondary, t("ui-gallery-button-secondary"), client("ui.open", json!({"id": "gallery.panel.finance"}))));
                r.spawn(button(ui_id("gallery.buttons.subtle"), V::Subtle, t("ui-gallery-button-subtle"), Intent::Local));
                r.spawn(button(ui_id("gallery.buttons.danger"), V::Danger, t("ui-gallery-button-danger"), client("ui.open", json!({"id": "gallery.dialog.confirm"}))));
                r.spawn((button(ui_id("gallery.buttons.disabled"), V::Primary, t("ui-gallery-button-disabled"), Intent::Local), InteractionDisabled));
                r.spawn(icon_button(ui_id("gallery.buttons.icon"), "gear", t("ui-gallery-button-icon"), Intent::Local));
            });
        });

        // Toggles.
        p.spawn(section()).with_children(|s| {
            s.spawn(heading(t("ui-gallery-toggles")));
            s.spawn(row()).with_children(|r| {
                r.spawn(toggle(ui_id("gallery.toggles.night"), true, Intent::Local));
                r.spawn(text(t("ui-gallery-toggle-night")));
                r.spawn(toggle(ui_id("gallery.toggles.off"), false, Intent::Local));
                r.spawn((toggle(ui_id("gallery.toggles.disabled"), false, Intent::Local), InteractionDisabled));
                r.spawn(checkbox(ui_id("gallery.toggles.express"), true, t("ui-gallery-check-express"), Intent::Local));
                r.spawn(checkbox(ui_id("gallery.toggles.fragile"), false, t("ui-gallery-check-fragile"), Intent::Local));
            });
        });

        // Choices and values.
        p.spawn(section()).with_children(|s| {
            s.spawn(heading(t("ui-gallery-choices")));
            s.spawn(row()).with_children(|r| {
                r.spawn(caption(t("ui-gallery-price-tier")));
                let tier = ui_id("gallery.choices.price_tier");
                r.spawn(segmented(
                    tier.clone(),
                    1,
                    game(json!({"name": "price.set_tier", "v": 1, "firm": 1, "service": "parcel_m"}), Some("tier")),
                ))
                .with_children(|g| {
                    for (i, k) in ["cheap", "normal", "expensive"].iter().enumerate() {
                        g.spawn(segment(&tier, k, i, i == 1, t(&format!("price-tier-{k}-name"))));
                    }
                });
                r.spawn(caption(t("ui-gallery-wage")));
                r.spawn(slider(
                    ui_id("gallery.choices.wage"),
                    RangeModel::new(0, 10, 1, 5),
                    game(json!({"name": "staff.set_wage_level", "v": 1, "firm": 1}), Some("level")),
                ));
            });
        });

        // Status and progress.
        p.spawn(section()).with_children(|s| {
            s.spawn(heading(t("ui-gallery-status")));
            s.spawn(row()).with_children(|r| {
                r.spawn(status_light(ui_id("gallery.status.ok"), Status::Ok, t("ui-gallery-status-ok")));
                r.spawn(status_light(ui_id("gallery.status.warn"), Status::Warn, t("ui-gallery-status-warn")));
                r.spawn(status_light(ui_id("gallery.status.error"), Status::Error, t("ui-gallery-status-error")));
                r.spawn(status_light(ui_id("gallery.status.info"), Status::Info, t("ui-gallery-status-info")));
            });
            s.spawn(row()).with_children(|r| {
                r.spawn(caption(t("ui-gallery-progress-build")));
                r.spawn(progress_bar(ui_id("gallery.status.progress_empty"), 0, None));
                r.spawn(progress_bar(ui_id("gallery.status.progress_half"), 450, None));
                r.spawn(progress_bar(ui_id("gallery.status.progress_full"), 1000, Some(Status::Ok)));
            });
        });

        // Key figures and labels.
        p.spawn(section()).with_children(|s| {
            s.spawn(heading(t("ui-gallery-figures")));
            s.spawn(row()).with_children(|r| {
                let trend = |key: &str, v: i64| Label::Text(TextRef::key(key).arg("value", TextArg::Number(v)));
                r.spawn(kpi_tile(
                    ui_id("gallery.figures.balance"),
                    t("ui-gallery-kpi-balance"),
                    Label::Money(123_456_789),
                    Trend::Up,
                    Label::Text(TextRef::key("ui-trend-up").arg("value", TextArg::Money(48_250))),
                    t("ui-gallery-kpi-balance-explain"),
                ));
                r.spawn(kpi_tile(
                    ui_id("gallery.figures.delivered"),
                    t("ui-gallery-kpi-delivered"),
                    Label::Number(12_480),
                    Trend::Down,
                    trend("ui-trend-down", 312),
                    t("ui-gallery-kpi-delivered-explain"),
                ));
                r.spawn(kpi_tile(
                    ui_id("gallery.figures.trust"),
                    t("ui-gallery-kpi-trust"),
                    Label::Text(TextRef::key("ui-common-percent").arg("percent", TextArg::Int(72))),
                    Trend::Flat,
                    t("ui-trend-flat"),
                    t("ui-gallery-kpi-trust-explain"),
                ));
            });
            s.spawn(row()).with_children(|r| {
                r.spawn(caption(t("ui-gallery-labels")));
                r.spawn(money_label(ui_id("gallery.figures.money"), -98_765));
                r.spawn(date_time_label(ui_id("gallery.figures.time"), 3, 0, 7, 5));
            });
        });

        // Tabs.
        p.spawn(section()).with_children(|s| {
            s.spawn(heading(t("ui-gallery-tabs")));
            let tabs_id = ui_id("gallery.tabs.company");
            let keys = ["overview", "vehicles", "staff"];
            s.spawn(tabs(tabs_id.clone(), 0)).with_children(|b| {
                for (i, k) in keys.iter().enumerate() {
                    b.spawn(tab(&tabs_id, k, i, i == 0, t(&format!("ui-gallery-tab-{k}"))));
                }
            });
            for (i, k) in keys.iter().enumerate() {
                s.spawn(tab_page(&tabs_id, i, i == 0)).with_child(text(t(&format!("ui-gallery-tab-{k}-body"))));
            }
        });

        // HUD plates: three tones with slanted ends, badge and round buttons.
        p.spawn(section()).with_children(|s| {
            s.spawn(heading(t("ui-gallery-hud")));
            s.spawn(row()).with_children(|r| {
                r.spawn(hud_badge("package", ColorToken::AccentPrimary));
                r.spawn(hud_pill(ui_id("gallery.hud.pill"), t("ui-hud-balance-explain"), Intent::Local)).with_children(|b| {
                    b.spawn(icon("coins", ColorToken::TextPrimary));
                    b.spawn(hud_text(None, HudTone::Accent, Label::Money(1_234_567), FontSize::M, FontWeight::Bold));
                });
                for (tone, key) in [
                    (HudTone::Dark, "ui-gallery-hud-dark"),
                    (HudTone::Light, "ui-gallery-hud-light"),
                    (HudTone::Accent, "ui-gallery-hud-accent"),
                ] {
                    r.spawn(hud_plate(tone)).with_children(|plate| {
                        plate.spawn(hud_slant(tone, SlantSide::Left));
                        plate.spawn(hud_text(None, tone, t(key), FontSize::M, FontWeight::Bold));
                        plate.spawn(hud_slant(tone, SlantSide::Right));
                    });
                }
            });
            s.spawn(row()).with_children(|r| {
                r.spawn(hud_button(ui_id("gallery.hud.pause"), "pause", t("ui-hud-speed-pause"), Intent::Local));
                r.spawn((
                    hud_button(ui_id("gallery.hud.play"), "play", t("ui-hud-speed-1"), Intent::Local),
                    bevy::ui::Checked,
                ));
                r.spawn((
                    hud_button(ui_id("gallery.hud.disabled"), "hammer", t("ui-hud-menu-build"), Intent::Local),
                    InteractionDisabled,
                ));
            });
        });

        // Overlays.
        p.spawn(section()).with_children(|s| {
            s.spawn(heading(t("ui-gallery-overlays")));
            s.spawn(row()).with_children(|r| {
                r.spawn(button(ui_id("gallery.overlays.open_dialog"), V::Secondary, t("ui-gallery-open-dialog"), client("ui.open", json!({"id": "gallery.dialog.confirm"}))));
                r.spawn(button(
                    ui_id("gallery.overlays.show_toast"),
                    V::Secondary,
                    t("ui-gallery-show-toast"),
                    client(
                        "ui.toast",
                        json!({"stack": "gallery.toasts.stack", "message": "ui-gallery-toast-message", "status": "warn", "jump": {"id": "gallery.panel.finance"}}),
                    ),
                ));
                r.spawn(button(ui_id("gallery.overlays.open_panel"), V::Secondary, t("ui-gallery-open-panel"), client("ui.open", json!({"id": "gallery.panel.finance"}))));
            });
        });
    });

    // Floating panel, dialog (hidden), toast stack and tooltip layer.
    commands
        .spawn(panel(
            ui_id("gallery.panel.finance"),
            t("ui-gallery-panel-title"),
            PanelAnchor::TopRight {
                right: 48.0,
                top: 120.0,
            },
        ))
        .with_children(|p| {
            p.spawn(panel_body()).with_children(|b| {
                b.spawn(text(t("ui-gallery-panel-body")));
                b.spawn(money_label(
                    ui_id("gallery.panel.finance.balance"),
                    123_456_789,
                ));
            });
        });

    let dialog_id = ui_id("gallery.dialog.confirm");
    commands
        .spawn(dialog(
            dialog_id.clone(),
            t("ui-gallery-dialog-title"),
            t("ui-gallery-dialog-message"),
        ))
        .insert(Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            display: Display::None,
            ..default()
        });
    // Actions go into the dialog card (first child of the backdrop).
    commands.queue(move |world: &mut World| add_dialog_actions(world, dialog_id));

    commands.spawn(toast_stack(ui_id("gallery.toasts.stack")));
    commands.spawn(tooltip_layer());
}

fn add_dialog_actions(world: &mut World, dialog_id: ui_kit::UiId) {
    let mut q = world.query::<(Entity, &ui_kit::widgets::UiElement, &Children)>();
    let Some(card) = q
        .iter(world)
        .find(|(_, el, _)| el.id.as_ref() == Some(&dialog_id))
        .and_then(|(_, _, c)| c.first().copied())
    else {
        return;
    };
    let cancel = dialog_id.child("cancel").expect("valid id");
    let confirm = dialog_id.child("confirm").expect("valid id");
    world.entity_mut(card).with_children(|c| {
        c.spawn(dialog_actions()).with_children(|a| {
            a.spawn((
                button(cancel, V::Secondary, t("ui-common-cancel"), Intent::Local),
                ui_kit::widgets::Dismisses(dialog_id.clone()),
            ));
            a.spawn((
                button(
                    confirm,
                    V::Danger,
                    t("ui-common-confirm"),
                    game(
                        json!({"name": "branch.close", "v": 1, "firm": 1, "branch": 1}),
                        None,
                    ),
                ),
                ui_kit::widgets::Dismisses(dialog_id.clone()),
            ));
        });
    });
    let _ = Styled::DialogActions;
}
