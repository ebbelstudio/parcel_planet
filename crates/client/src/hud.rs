//! HUD of the world view: balance at the top (a click opens the balance
//! sheet) and the ranking in the top right corner (best three places plus
//! the player's own place).
//!
//! All numbers come from the simulation queries `firm.balance_sheet`,
//! `firm.ranking` and `world.summary` (docs/katalog.md); the HUD computes
//! nothing itself. Refreshed twice a second of real time.

use crate::world::GameLink;
use bevy::prelude::*;
use serde_json::{Value, json};
use ui_kit::model::{ComponentKind as K, Intent};
use ui_kit::text::{Label, TextArg, TextRef};
use ui_kit::tokens::{ColorToken, FontWeight, Space};
use ui_kit::widgets::build::*;
use ui_kit::widgets::{
    ButtonVariant, Explain, Styled, Theme, UiActivatedMsg, UiElement, UiIntent, UiText,
    theme::color,
};
use ui_kit::{UiId, t, ui_id};

/// The firm the player runs. The world view starts one game with the player
/// as firm 0 and the others as competitors.
pub const PLAYER_FIRM: u32 = 0;

pub const BALANCE_BUTTON: &str = "hud.top.balance";
const BALANCE_AMOUNT: &str = "hud.top.balance_amount";
const FIRM_NAME: &str = "hud.top.firm";
const GAME_TIME: &str = "hud.top.time";
const TOP_BAR: &str = "hud.top.bar";
pub const SHEET_PANEL: &str = "hud.balance_sheet.panel";
const RANKING_CARD: &str = "hud.ranking.card";
/// Rows of the ranking: three places and the own place below a gap.
const ROWS: [&str; 4] = [
    "hud.ranking.place_1",
    "hud.ranking.place_2",
    "hud.ranking.place_3",
    "hud.ranking.own",
];
const OWN_GAP: &str = "hud.ranking.gap";

/// Client commands handled here.
pub const COMMANDS: [&str; 1] = ["hud.balance_sheet.open"];

/// Lines of the balance sheet: (id part, text key, field of `firm.balance_sheet`).
const SHEET_LINES: [(&str, &str, &str); 6] = [
    ("cash", "ui-balance-cash", "cash_cents"),
    ("vehicles", "ui-balance-vehicles", "vehicles_value_cents"),
    ("assets", "ui-balance-assets", "assets_cents"),
    ("liabilities", "ui-balance-liabilities", "liabilities_cents"),
    ("equity", "ui-balance-equity", "equity_cents"),
    ("daily_costs", "ui-balance-daily-costs", "daily_costs_cents"),
];
/// Lines of the score part of the sheet (id part, label key).
const SCORE_LINES: [(&str, &str); 7] = [
    ("score", "ui-balance-score-total"),
    ("value", "ui-balance-score-value"),
    ("delivered", "ui-balance-score-delivered"),
    ("transit", "ui-balance-score-transit"),
    ("pace", "ui-balance-score-pace"),
    ("time", "ui-balance-score-time"),
    ("per_km", "ui-balance-score-per-km"),
];

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Refresh(Timer::from_seconds(0.5, TimerMode::Repeating)))
            .add_systems(Startup, spawn_hud)
            .add_systems(
                Update,
                (open_sheet, refresh.run_if(resource_exists::<GameLink>)).chain(),
            );
    }
}

#[derive(Resource)]
struct Refresh(Timer);

/// Color dot of a ranking row, colored with the firm of that place.
#[derive(Component)]
struct RankDot(usize);

fn id(s: &str) -> UiId {
    ui_id(s)
}

fn child(base: &str, part: &str) -> UiId {
    id(base).child(part).unwrap_or_else(|e| panic!("{e}"))
}

fn spawn_hud(mut commands: Commands, theme: Res<Theme>) {
    let edge = Val::Px(f32::from(theme.tokens.space(Space::S3)));
    let dot = Val::Px(f32::from(theme.tokens.size.status_light));

    // Top: firm, balance, game time. The full-width strip only centres the bar
    // and lets clicks through to the world.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: edge,
                left: Val::Px(0.0),
                right: Val::Px(0.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|strip| {
            strip
                .spawn((
                    UiElement::new(id(TOP_BAR), K::Panel),
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    Styled::Kpi,
                    BackgroundColor::default(),
                    BoxShadow::default(),
                ))
                .with_children(|bar| {
                    bar.spawn(row()).with_children(|r| {
                        r.spawn(named_text(
                            id(FIRM_NAME),
                            UiText::new(Label::Name(String::new())).weight(FontWeight::Bold),
                        ));
                        r.spawn(balance_button()).with_children(|b| {
                            b.spawn(icon("wallet", ColorToken::TextPrimary));
                            b.spawn(named_text(
                                id(BALANCE_AMOUNT),
                                UiText::new(Label::Money(0))
                                    .weight(FontWeight::SemiBold)
                                    .tabular(),
                            ));
                        });
                        r.spawn(named_text(
                            id(GAME_TIME),
                            UiText::new(Label::Name(String::new()))
                                .color(ColorToken::TextSecondary)
                                .tabular(),
                        ));
                    });
                });
        });

    // Top right: ranking.
    commands
        .spawn((
            UiElement::new(id(RANKING_CARD), K::Panel),
            Node {
                position_type: PositionType::Absolute,
                top: edge,
                right: edge,
                flex_direction: FlexDirection::Column,
                ..default()
            },
            Styled::Kpi,
            BackgroundColor::default(),
            BoxShadow::default(),
            bevy::picking::hover::Hovered::default(),
            Explain(t("ui-ranking-explain")),
        ))
        .with_children(|card| {
            card.spawn(caption(t("ui-ranking-title")));
            for (slot, row_id) in ROWS.iter().enumerate() {
                if slot == 3 {
                    card.spawn((
                        named_text(id(OWN_GAP), UiText::new(t("ui-ranking-gap")).color(ColorToken::TextSecondary)),
                        Node {
                            display: Display::None,
                            ..default()
                        },
                    ));
                }
                card.spawn((
                    UiElement::new(id(row_id), K::Label),
                    Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        display: Display::None,
                        ..default()
                    },
                    Styled::Row,
                ))
                .with_children(|r| {
                    r.spawn(named_text(child(row_id, "rank"), UiText::new(Label::Name(String::new())).tabular()));
                    r.spawn((
                        RankDot(slot),
                        Node {
                            width: dot,
                            height: dot,
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor::default(),
                    ));
                    r.spawn((
                        named_text(child(row_id, "name"), UiText::new(Label::Name(String::new()))),
                        Node {
                            flex_grow: 1.0,
                            ..default()
                        },
                    ));
                    r.spawn(named_text(child(row_id, "score"), UiText::new(Label::Number(0)).tabular()));
                });
            }
        });

    // Balance sheet, hidden until the balance is clicked; below the world panel.
    let below = f32::from(theme.tokens.layout.top_bar_height) * 4.0;
    let left = f32::from(theme.tokens.space(Space::S3));
    commands
        .spawn(panel(id(SHEET_PANEL), t("ui-balance-title"), PanelAnchor::TopLeft { left, top: below }))
        .with_children(|p| {
            p.spawn(panel_body()).with_children(|b| {
                for (part, key, _) in SHEET_LINES {
                    sheet_line(b, &child(SHEET_PANEL, part), t(key), Label::Money(0));
                }
                b.spawn(caption(t("ui-balance-score-title")));
                for (part, key) in SCORE_LINES {
                    sheet_line(b, &child(SHEET_PANEL, part), t(key), Label::Name(String::new()));
                }
            });
        })
        .entry::<Node>()
        .and_modify(|mut n| n.display = Display::None);
}

/// The balance as a button: wallet icon and amount, a click opens the sheet.
fn balance_button() -> impl Bundle {
    (
        UiElement::new(id(BALANCE_BUTTON), K::Button),
        bevy::ui_widgets::Button,
        bevy::picking::hover::Hovered::default(),
        UiIntent(Intent::Client {
            name: COMMANDS[0].into(),
            args: json!({}),
        }),
        Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        Styled::Button(ButtonVariant::Subtle),
        BackgroundColor::default(),
        BorderColor::default(),
        Explain(t("ui-hud-balance-explain")),
    )
}

/// One line of the sheet: label left, value right (value id = `line`).
fn sheet_line(parent: &mut ChildSpawnerCommands, line: &UiId, label: Label, value: Label) {
    parent
        .spawn((
            Node {
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            Styled::Row,
        ))
        .with_children(|r| {
            r.spawn(text(label));
            r.spawn(named_text(line.clone(), UiText::new(value).tabular()));
        });
}

fn open_sheet(mut activated: MessageReader<UiActivatedMsg>, mut nodes: Query<(&UiElement, &mut Node)>, mut refresh: ResMut<Refresh>) {
    for UiActivatedMsg(a) in activated.read() {
        if let Intent::Client { name, .. } = &a.intent
            && name == COMMANDS[0]
        {
            let sheet = id(SHEET_PANEL);
            for (el, mut node) in &mut nodes {
                if el.id.as_ref() == Some(&sheet) {
                    node.display = Display::Flex;
                }
            }
            // Fill the sheet in this frame, not half a second later.
            let left = refresh.0.remaining();
            refresh.0.tick(left);
        }
    }
}

/// What the HUD shows, read from the game.
#[derive(Debug, Default, PartialEq)]
struct HudData {
    texts: Vec<(UiId, Label)>,
    /// Shown rows (0..4), the own-place gap, row weights, dot firms.
    rows: [Option<RowData>; 4],
}

#[derive(Debug, PartialEq)]
struct RowData {
    firm: u32,
    own: bool,
}

fn read_hud(link: &GameLink) -> Result<HudData, String> {
    let firm = PLAYER_FIRM;
    let sheet = link.query("firm.balance_sheet", &json!({"firm": firm, "viewer": firm}))?;
    let ranking = link.query("firm.ranking", &json!({"viewer": firm, "top": 3}))?;
    let summary = link.query("world.summary", &json!({}))?;
    Ok(hud_data(&sheet, &ranking, &summary))
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

/// Pure mapping from query results to texts and rows (tested without Bevy).
fn hud_data(sheet: &Value, ranking: &Value, summary: &Value) -> HudData {
    let mut texts = vec![
        (id(FIRM_NAME), Label::Name(sheet["name"].as_str().unwrap_or_default().to_string())),
        (id(BALANCE_AMOUNT), Label::Money(int(&sheet["cash_cents"]))),
        (
            id(GAME_TIME),
            Label::GameTime {
                day: int(&summary["day"]) as u32,
                weekday: int(&summary["weekday"]) as u8,
                hour: int(&summary["hour"]) as u8,
                minute: int(&summary["minute"]) as u8,
            },
        ),
    ];
    for (part, _, field) in SHEET_LINES {
        texts.push((child(SHEET_PANEL, part), Label::Money(int(&sheet[field]))));
    }

    let own_firm = ranking["own"]["firm"].as_u64();
    let mut rows: [Option<RowData>; 4] = Default::default();
    let entries = ranking["top"].as_array().cloned().unwrap_or_default();
    let own_in_top = entries.iter().any(|e| e["firm"].as_u64() == own_firm);
    let own = (!own_in_top).then(|| ranking["own"].clone()).filter(|o| !o.is_null());
    for (slot, e) in entries.iter().take(3).cloned().enumerate().chain(own.map(|o| (3, o))) {
        let row = ROWS[slot];
        texts.push((
            child(row, "rank"),
            TextRef::key("ui-ranking-rank").arg("rank", TextArg::Int(int(&e["rank"]))).into(),
        ));
        texts.push((child(row, "name"), Label::Name(e["name"].as_str().unwrap_or_default().to_string())));
        texts.push((
            child(row, "score"),
            TextRef::key("ui-ranking-points").arg("points", TextArg::Number(int(&e["score"]))).into(),
        ));
        rows[slot] = Some(RowData {
            firm: int(&e["firm"]) as u32,
            own: e["firm"].as_u64() == own_firm,
        });
    }

    let p = &ranking["own"]["parts"];
    let days = int(&ranking["window_days"]);
    let none = || t("ui-balance-score-none");
    let score_texts: [(&str, Label); 7] = [
        ("score", TextRef::key("ui-ranking-points").arg("points", TextArg::Number(int(&ranking["own"]["score"]))).into()),
        ("value", TextRef::key("ui-ranking-points").arg("points", TextArg::Number(int(&p["value_points"]))).into()),
        (
            "delivered",
            TextRef::key("ui-balance-score-delivered-value")
                .arg("count", TextArg::Number(int(&p["delivered_window"])))
                .arg("days", TextArg::Int(days))
                .arg("points", TextArg::Number(int(&p["delivered_points"])))
                .into(),
        ),
        (
            "transit",
            TextRef::key("ui-balance-score-transit-value")
                .arg("count", TextArg::Number(int(&p["in_transit"])))
                .arg("counted", TextArg::Number(int(&p["in_transit_counted"])))
                .arg("points", TextArg::Number(int(&p["in_transit_points"])))
                .into(),
        ),
        (
            "pace",
            TextRef::key("ui-balance-score-pace-value").arg("percent", TextArg::Int(int(&p["pace_permille"]) / 10)).into(),
        ),
        (
            "time",
            p["avg_delivery_minutes"].as_i64().map_or_else(none, |m| {
                TextRef::key("ui-balance-score-minutes").arg("minutes", TextArg::Number(m)).into()
            }),
        ),
        (
            "per_km",
            p["seconds_per_km"].as_i64().map_or_else(none, |s| {
                TextRef::key("ui-balance-score-per-km-value")
                    .arg("minutes", TextArg::Int(s / 60))
                    .arg("seconds", TextArg::Int(s % 60))
                    .into()
            }),
        ),
    ];
    for (part, label) in score_texts {
        texts.push((child(SHEET_PANEL, part), label));
    }
    HudData { texts, rows }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn refresh(
    time: Res<Time>,
    mut timer: ResMut<Refresh>,
    link: Res<GameLink>,
    theme: Res<Theme>,
    mut texts: Query<(&UiElement, &mut UiText)>,
    mut nodes: Query<(&UiElement, &mut Node), Without<RankDot>>,
    mut dots: Query<(&RankDot, &mut BackgroundColor)>,
    mut last_error: Local<Option<String>>,
) {
    // A new game (start or new-game dialog) shows its numbers at once.
    if !timer.0.tick(time.delta()).just_finished() && !link.is_added() {
        return;
    }
    let data = match read_hud(&link) {
        Ok(d) => d,
        Err(e) => {
            if last_error.as_ref() != Some(&e) {
                warn!(code = "E-UI-0041", error = %e, "hud cannot read the game");
                *last_error = Some(e);
            }
            return;
        }
    };
    *last_error = None;
    for (el, mut text) in &mut texts {
        let Some(el_id) = el.id.as_ref() else { continue };
        let Some((_, label)) = data.texts.iter().find(|(i, _)| i == el_id) else {
            continue;
        };
        let own_row = ROWS.iter().enumerate().any(|(slot, r)| {
            el_id.as_str().starts_with(r) && data.rows[slot].as_ref().is_some_and(|d| d.own)
        });
        let weight = if own_row { FontWeight::Bold } else { FontWeight::Regular };
        let is_row_text = ROWS.iter().any(|r| el_id.as_str().starts_with(r));
        // Change detection re-lays out the text, so only touch what changed.
        if text.label != *label {
            text.label = label.clone();
        }
        if is_row_text && text.weight != weight {
            text.weight = weight;
        }
    }
    let gap_shown = data.rows[3].is_some();
    for (el, mut node) in &mut nodes {
        let Some(el_id) = el.id.as_ref() else { continue };
        let shown = if let Some(slot) = ROWS.iter().position(|r| el_id.as_str() == *r) {
            data.rows[slot].is_some()
        } else if el_id.as_str() == OWN_GAP {
            gap_shown
        } else {
            continue;
        };
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    for (dot, mut bg) in &mut dots {
        if let Some(row) = &data.rows[dot.0] {
            let c = color(theme.tokens.color(ColorToken::Firm(row.firm as u8)));
            if bg.0 != c {
                bg.0 = c;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranking(own: Value, top: Vec<Value>) -> Value {
        json!({"day": 1, "window_days": 30, "firms": 5, "top": top, "own": own})
    }

    fn entry(rank: u64, firm: u64, score: i64) -> Value {
        json!({"rank": rank, "firm": firm, "name": format!("F{firm}"), "score": score,
               "parts": {"pace_permille": 1000, "avg_delivery_minutes": null, "seconds_per_km": 95}})
    }

    fn label<'a>(d: &'a HudData, s: &str) -> &'a Label {
        &d.texts.iter().find(|(i, _)| i.as_str() == s).unwrap().1
    }

    #[test]
    fn ids_are_valid() {
        for s in [BALANCE_BUTTON, BALANCE_AMOUNT, FIRM_NAME, GAME_TIME, TOP_BAR, SHEET_PANEL, RANKING_CARD, OWN_GAP]
            .into_iter()
            .chain(ROWS)
        {
            assert!(UiId::new(s).is_ok(), "{s}");
        }
    }

    #[test]
    fn own_place_below_the_top_three() {
        let r = ranking(entry(5, 0, 10), vec![entry(1, 3, 90), entry(2, 1, 50), entry(3, 2, 40)]);
        let d = hud_data(&json!({"name": "Mine", "cash_cents": 1234}), &r, &json!({}));
        assert!(d.rows.iter().all(Option::is_some));
        assert!(d.rows[3].as_ref().unwrap().own);
        assert!(!d.rows[0].as_ref().unwrap().own);
        assert_eq!(label(&d, BALANCE_AMOUNT), &Label::Money(1234));
        assert_eq!(label(&d, "hud.ranking.place_1.name"), &Label::Name("F3".into()));
        assert_eq!(
            label(&d, "hud.balance_sheet.panel.per_km"),
            &Label::from(TextRef::key("ui-balance-score-per-km-value").arg("minutes", TextArg::Int(1)).arg("seconds", TextArg::Int(35)))
        );
        assert_eq!(label(&d, "hud.balance_sheet.panel.time"), &t("ui-balance-score-none"));
    }

    #[test]
    fn own_place_in_the_top_three_is_not_repeated() {
        let r = ranking(entry(2, 0, 50), vec![entry(1, 3, 90), entry(2, 0, 50), entry(3, 2, 40)]);
        let d = hud_data(&json!({}), &r, &json!({}));
        assert!(d.rows[3].is_none());
        assert!(d.rows[1].as_ref().unwrap().own);
    }

    #[test]
    fn fewer_firms_than_places() {
        let r = ranking(entry(1, 0, 50), vec![entry(1, 0, 50)]);
        let d = hud_data(&json!({}), &r, &json!({}));
        assert!(d.rows[0].is_some() && d.rows[1].is_none() && d.rows[3].is_none());
    }
}
