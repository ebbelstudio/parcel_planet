//! HUD of the world view, built from the kit's HUD plates (bold blocks with
//! slanted ends):
//!
//! - top left: company block with round badge, name, place in the ranking with
//!   progress towards the next place, and the balance (click: balance sheet);
//! - top right: ranking, best three places plus the player's own place;
//! - bottom left: clock with weekday and the speed buttons;
//! - bottom: menu buttons and the week timeline.
//!
//! All numbers come from the simulation queries `firm.balance_sheet`,
//! `firm.ranking` and `world.summary` (docs/katalog.md); the HUD computes
//! nothing itself. Refreshed twice a second of real time.

use crate::world::GameLink;
use crate::world::style::WorldStyle;
use bevy::prelude::*;
use bevy::ui::{Checked, InteractionDisabled};
use serde_json::{Value, json};
use ui_kit::model::{ComponentKind as K, Intent};
use ui_kit::text::{Label, TextArg, TextRef};
use ui_kit::tokens::{ColorToken, FontSize, FontWeight, Space};
use ui_kit::widgets::build::*;
use ui_kit::widgets::theme::color;
use ui_kit::widgets::{
    Explain, HudTone, SlantSide, Styled, Theme, UiActivatedMsg, UiElement,
    UiIcon, UiText,
};
use ui_kit::{UiId, t, ui_id};

/// The firm the player runs. The world view starts one game with the player
/// as firm 0 and the others as competitors.
pub const PLAYER_FIRM: u32 = 0;

pub const BALANCE_BUTTON: &str = "hud.company.balance";
const BALANCE_AMOUNT: &str = "hud.company.balance_amount";
const FIRM_NAME: &str = "hud.company.name";
const PLACE: &str = "hud.company.place";
const PLACE_PROGRESS: &str = "hud.company.place_progress";
const CLOCK_TIME: &str = "hud.clock.time";
const CLOCK_DAY: &str = "hud.clock.day";
const CLOCK_ZONE: &str = "hud.clock.zone";
const CLOCK_WORLD: &str = "hud.clock.world";
const CLOCK_SKY: &str = "hud.clock.sky";
const TIMELINE: &str = "hud.timeline.track";
pub const SHEET_PANEL: &str = "hud.balance_sheet.panel";
const WORLD_PANEL: &str = "hud.world.panel";
const RANKING_CARD: &str = "hud.ranking.card";
/// Rows of the ranking: three places and the own place below a gap.
const ROWS: [&str; 4] = [
    "hud.ranking.place_1",
    "hud.ranking.place_2",
    "hud.ranking.place_3",
    "hud.ranking.own",
];
const OWN_GAP: &str = "hud.ranking.gap";

const OPEN_SHEET: &str = "hud.balance_sheet.open";
const SET_SPEED: &str = "hud.speed.set";
/// Client commands handled here.
pub const COMMANDS: [&str; 2] = [OPEN_SHEET, SET_SPEED];

/// Short weekday names, Monday first (day 0 of the game is a Monday).
const WEEKDAYS: [&str; 7] = [
    "time-weekday-short-0",
    "time-weekday-short-1",
    "time-weekday-short-2",
    "time-weekday-short-3",
    "time-weekday-short-4",
    "time-weekday-short-5",
    "time-weekday-short-6",
];

/// Speed buttons: id, icon, tooltip key. Step 0 pauses, step n runs at the
/// n-th speed of `balance/time.ron`.
const SPEEDS: [(&str, &str, &str); 4] = [
    ("hud.clock.pause", "pause", "ui-hud-speed-pause"),
    ("hud.clock.speed_1", "play", "ui-hud-speed-1"),
    ("hud.clock.speed_2", "fast-forward", "ui-hud-speed-2"),
    ("hud.clock.speed_3", "lightning", "ui-hud-speed-3"),
];

#[derive(Clone, Copy, Debug)]
enum MenuAction {
    Sheet,
    World,
    Lot,
}

/// Menu bar: id, icon, tooltip key, what it opens (None = not built yet).
const MENU: [(&str, &str, &str, Option<MenuAction>); 8] = [
    ("hud.menu.build", "hammer", "ui-hud-menu-build", None),
    ("hud.menu.land", "map-pin-area", "ui-hud-menu-land", Some(MenuAction::Lot)),
    ("hud.menu.routes", "path", "ui-hud-menu-routes", None),
    ("hud.menu.staff", "users-three", "ui-hud-menu-staff", None),
    ("hud.menu.finance", "coins", "ui-hud-menu-finance", Some(MenuAction::Sheet)),
    ("hud.menu.contracts", "handshake", "ui-hud-menu-contracts", None),
    ("hud.menu.overlays", "stack", "ui-hud-menu-overlays", None),
    ("hud.menu.world", "globe", "ui-hud-menu-world", Some(MenuAction::World)),
];

/// Lines of the balance sheet: (id part, text key, field of `firm.balance_sheet`).
const SHEET_LINES: [(&str, &str, &str); 7] = [
    ("cash", "ui-balance-cash", "cash_cents"),
    ("vehicles", "ui-balance-vehicles", "vehicles_value_cents"),
    ("land", "ui-balance-land", "land_value_cents"),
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
        app.insert_resource(Refresh {
            timer: Timer::from_seconds(0.5, TimerMode::Repeating),
            now: false,
        })
            .init_resource::<Speeds>()
            .add_systems(Startup, spawn_hud)
            .add_systems(
                Update,
                (
                    handle_commands,
                    refresh.run_if(resource_exists::<GameLink>),
                    move_timeline_marker,
                )
                    .chain(),
            )
            .add_systems(
                PostUpdate,
                place_sheet_below_company.after(bevy::ui::UiSystems::Layout),
            );
    }
}

#[derive(Resource)]
struct Refresh {
    timer: Timer,
    /// Refresh in this frame (after a click), not at the next timer tick.
    now: bool,
}

/// Game speeds in ticks per second (from `world.summary`) and the chosen step.
#[derive(Resource, Debug, Default)]
struct Speeds {
    ticks_per_second: Vec<f32>,
    /// 0 = paused, n = n-th speed.
    step: usize,
}

/// Color dot of a ranking row, colored with the firm of that place.
#[derive(Component)]
struct RankDot(usize);

/// Fill of the progress towards the next place.
#[derive(Component)]
struct PlaceFill;

/// The company block top left; the balance sheet opens right below it.
#[derive(Component)]
struct CompanyBlock;

/// The balance sheet panel.
#[derive(Component)]
struct SheetPanel;

/// The marker on the week timeline; `week_permille` is where it stands.
#[derive(Component, Default)]
struct TimelineMarker {
    week_permille: u32,
}

/// Fill of the week timeline up to the marker.
#[derive(Component)]
struct TimelineFill;

fn id(s: &str) -> UiId {
    ui_id(s)
}

fn child(base: &str, part: &str) -> UiId {
    id(base).child(part).unwrap_or_else(|e| panic!("{e}"))
}

fn client(name: &str, args: Value) -> Intent {
    Intent::Client {
        name: name.into(),
        args,
    }
}

fn spawn_hud(mut commands: Commands, theme: Res<Theme>) {
    let tk = &theme.tokens;
    let px = |v: u16| Val::Px(f32::from(v));
    let edge = px(tk.space(Space::S3));
    let half_badge = Val::Px(f32::from(tk.hud.badge) / 2.0);

    // Top left: company block. The badge sits on the left end of the plates.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: edge,
                left: edge,
                padding: UiRect::left(half_badge),
                ..default()
            },
            CompanyBlock,
            Pickable::IGNORE,
        ))
        .with_children(|block| {
            block
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(hud_plate(HudTone::Dark))
                        .with_children(|p| {
                            // Room for the badge that overlaps the plates.
                            p.spawn(Node {
                                width: half_badge,
                                ..default()
                            });
                            p.spawn(hud_text(
                                Some(id(FIRM_NAME)),
                                HudTone::Dark,
                                Label::Name(String::new()),
                                FontSize::L,
                                FontWeight::Bold,
                            ));
                            p.spawn(Node {
                                flex_grow: 1.0,
                                ..default()
                            });
                            // The balance: an accent pill, a click opens the sheet.
                            p.spawn(hud_pill(
                                id(BALANCE_BUTTON),
                                t("ui-hud-balance-explain"),
                                client(OPEN_SHEET, json!({})),
                            ))
                            .with_children(|b| {
                                b.spawn(icon("coins", ColorToken::TextPrimary));
                                b.spawn(hud_text(
                                    Some(id(BALANCE_AMOUNT)),
                                    HudTone::Accent,
                                    Label::Money(0),
                                    FontSize::M,
                                    FontWeight::Bold,
                                ));
                            });
                            p.spawn(hud_slant(HudTone::Dark, SlantSide::Right));
                        });
                    col.spawn(hud_plate(HudTone::Light))
                        .with_children(|p| {
                            // Room for the badge that overlaps the plates.
                            p.spawn(Node {
                                width: half_badge,
                                ..default()
                            });
                            p.spawn((
                                UiElement::new(id(PLACE_PROGRESS), K::ProgressBar),
                                Node {
                                    flex_grow: 1.0,
                                    flex_direction: FlexDirection::Column,
                                    row_gap: px(tk.space(Space::S1)),
                                    ..default()
                                },
                                bevy::picking::hover::Hovered::default(),
                                Explain(t("ui-hud-place-explain")),
                            ))
                            .with_children(|c| {
                                c.spawn(row()).with_children(|r| {
                                    r.spawn(icon("trophy", ColorToken::TextPrimary));
                                    r.spawn(hud_text(
                                        Some(id(PLACE)),
                                        HudTone::Light,
                                        Label::Name(String::new()),
                                        FontSize::S,
                                        FontWeight::SemiBold,
                                    ));
                                });
                                c.spawn((
                                    Node {
                                        width: Val::Percent(100.0),
                                        min_width: px(tk.size.slider_width),
                                        ..default()
                                    },
                                    Styled::HudTrack,
                                    BackgroundColor::default(),
                                ))
                                .with_children(|tr| {
                                    tr.spawn((
                                        PlaceFill,
                                        Node {
                                            width: Val::Percent(0.0),
                                            ..default()
                                        },
                                        Styled::HudTrackFill,
                                        BackgroundColor::default(),
                                    ));
                                });
                            });
                            p.spawn(hud_slant(HudTone::Light, SlantSide::Right));
                        });
                });
            // Spawned last so it is drawn over the plates.
            block
                .spawn(hud_badge("package", ColorToken::Team(PLAYER_FIRM as u8)))
                .entry::<Node>()
                .and_modify(|mut n| {
                    n.position_type = PositionType::Absolute;
                    n.left = Val::Px(0.0);
                    n.top = Val::Px(0.0);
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
                align_items: AlignItems::FlexEnd,
                ..default()
            },
            bevy::picking::hover::Hovered::default(),
            Explain(t("ui-ranking-explain")),
        ))
        .with_children(|card| {
            card.spawn(hud_plate(HudTone::Dark)).with_children(|p| {
                p.spawn(icon("trophy", ColorToken::AccentSecondary));
                p.spawn(hud_text(
                    None,
                    HudTone::Dark,
                    t("ui-ranking-title"),
                    FontSize::M,
                    FontWeight::Bold,
                ));
                p.spawn(hud_slant(HudTone::Dark, SlantSide::Left));
            });
            card.spawn(hud_plate(HudTone::Light))
                .entry::<Node>()
                .and_modify(|mut n| {
                    n.flex_direction = FlexDirection::Column;
                })
                .entity()
                .with_children(|body| {
                    for (slot, row_id) in ROWS.iter().enumerate() {
                        if slot == 3 {
                            body.spawn((
                                named_text(
                                    id(OWN_GAP),
                                    UiText::new(t("ui-ranking-gap")).color(ColorToken::TextSecondary),
                                ),
                                Node {
                                    display: Display::None,
                                    ..default()
                                },
                            ));
                        }
                        spawn_rank_row(body, row_id, slot, &theme);
                    }
                });
        });

    // Bottom left: clock and speeds; next to it the menu bar over the timeline.
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: edge,
                left: edge,
                align_items: AlignItems::FlexEnd,
                column_gap: px(tk.hud.bar_height + tk.space(Space::S2)),
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|bottom| {
            bottom
                .spawn(hud_plate(HudTone::Accent))
                .entry::<Node>()
                .and_modify(|mut n| {
                    n.flex_direction = FlexDirection::Column;
                })
                .entity()
                .with_children(|clock| {
                    clock.spawn(row()).with_children(|r| {
                        r.spawn(hud_text(
                            Some(id(CLOCK_TIME)),
                            HudTone::Accent,
                            Label::Name(String::new()),
                            FontSize::Xxl,
                            FontWeight::Bold,
                        ));
                        // Local day, city with its time zone and sun or moon,
                        // world time small below (spec ortszeit.md).
                        r.spawn(Node {
                            flex_direction: FlexDirection::Column,
                            ..default()
                        })
                        .with_children(|c| {
                            c.spawn(hud_text(
                                Some(id(CLOCK_DAY)),
                                HudTone::Accent,
                                Label::Name(String::new()),
                                FontSize::M,
                                FontWeight::Bold,
                            ));
                            c.spawn(row()).with_children(|z| {
                                z.spawn((UiElement::new(id(CLOCK_SKY), K::Label), icon("sun", ColorToken::TextPrimary)));
                                z.spawn(hud_text(
                                    Some(id(CLOCK_ZONE)),
                                    HudTone::Accent,
                                    Label::Name(String::new()),
                                    FontSize::S,
                                    FontWeight::SemiBold,
                                ));
                            });
                            c.spawn(hud_text(
                                Some(id(CLOCK_WORLD)),
                                HudTone::Accent,
                                Label::Name(String::new()),
                                FontSize::Xs,
                                FontWeight::Regular,
                            ));
                        });
                    });
                    clock.spawn(row()).with_children(|r| {
                        for (step, (bid, icon_name, key)) in SPEEDS.iter().enumerate() {
                            r.spawn(hud_button(
                                id(bid),
                                icon_name,
                                t(key),
                                client(SET_SPEED, json!({"step": step})),
                            ));
                        }
                    });
                    clock.spawn(hud_slant(HudTone::Accent, SlantSide::Right));
                });
            bottom
                .spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(tk.space(Space::S2)),
                    ..default()
                })
                .with_children(|col| {
                    col.spawn(hud_plate(HudTone::Light))
                        .entry::<Node>()
                        .and_modify(|mut n| n.justify_content = JustifyContent::Center)
                        .entity()
                        .with_children(|bar| {
                        for (bid, icon_name, key, action) in MENU {
                            let intent = match action {
                                Some(MenuAction::Sheet) => client(OPEN_SHEET, json!({})),
                                Some(MenuAction::World) => {
                                    client("ui.open", json!({"id": WORLD_PANEL}))
                                }
                                Some(MenuAction::Lot) => client(crate::world::lots::TOGGLE, json!({})),
                                None => Intent::Local,
                            };
                            let mut b = bar.spawn(hud_button(id(bid), icon_name, t(key), intent));
                            if action.is_none() {
                                b.insert(InteractionDisabled);
                            }
                        }
                        bar.spawn(hud_slant(HudTone::Light, SlantSide::Right));
                    });
                    let timeline_width = px(tk.hud.timeline_width);
                    col.spawn(hud_plate(HudTone::Dark))
                        .entry::<Node>()
                        .and_modify(move |mut n| {
                            n.flex_direction = FlexDirection::Column;
                            n.width = timeline_width;
                        })
                        .entity()
                        .with_children(|tl| {
                            spawn_timeline(tl, &theme);
                            tl.spawn(hud_slant(HudTone::Dark, SlantSide::Right));
                        });
                });
        });

    // Balance sheet, hidden until the balance or the finance button is used.
    // Its top follows the height of the company block (place_sheet_below_company).
    let below = f32::from(tk.space(Space::S3) + tk.hud.badge + tk.space(Space::S3));
    let left = f32::from(tk.space(Space::S3));
    commands
        .spawn((
            panel(
                id(SHEET_PANEL),
                t("ui-balance-title"),
                PanelAnchor::TopLeft { left, top: below },
            ),
            SheetPanel,
        ))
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

fn spawn_rank_row(body: &mut ChildSpawnerCommands, row_id: &str, slot: usize, theme: &Theme) {
    let dot = Val::Px(f32::from(theme.tokens.size.status_light));
    body.spawn((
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
        r.spawn(named_text(
            child(row_id, "rank"),
            UiText::new(Label::Name(String::new())).tabular(),
        ));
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
        r.spawn(named_text(
            child(row_id, "score"),
            UiText::new(Label::Number(0)).tabular(),
        ));
    });
}

/// Week timeline: a line with a tick per day boundary, the day names under it
/// and a truck marker at the current time.
fn spawn_timeline(parent: &mut ChildSpawnerCommands, theme: &Theme) {
    let tk = &theme.tokens;
    let dot_px = f32::from(tk.size.status_light);
    let marker_px = f32::from(tk.size.icon_large + tk.space(Space::S2));
    parent
        .spawn((
            UiElement::new(id(TIMELINE), K::ProgressBar),
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(marker_px),
                justify_content: JustifyContent::Center,
                flex_direction: FlexDirection::Column,
                ..default()
            },
        ))
        .with_children(|area| {
            area.spawn((
                Node {
                    width: Val::Percent(100.0),
                    ..default()
                },
                Styled::HudTrack,
                BackgroundColor::default(),
            ))
            .with_children(|track| {
                track.spawn((
                    TimelineFill,
                    Node {
                        width: Val::Percent(0.0),
                        ..default()
                    },
                    Styled::HudTrackFill,
                    BackgroundColor::default(),
                ));
                for day in 0..8u8 {
                    track.spawn((
                        Node {
                            position_type: PositionType::Absolute,
                            left: Val::Percent(f32::from(day) * 100.0 / 7.0),
                            top: Val::Percent(50.0),
                            width: Val::Px(dot_px),
                            height: Val::Px(dot_px),
                            margin: UiRect {
                                left: Val::Px(-dot_px / 2.0),
                                top: Val::Px(-dot_px / 2.0),
                                ..default()
                            },
                            border_radius: BorderRadius::MAX,
                            ..default()
                        },
                        BackgroundColor(color(tk.color(ColorToken::SurfaceBase))),
                    ));
                }
            });
            area.spawn((
                TimelineMarker::default(),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Percent(0.0),
                    width: Val::Px(marker_px),
                    height: Val::Px(marker_px),
                    margin: UiRect::left(Val::Px(-marker_px / 2.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(color(tk.color(ColorToken::AccentSecondary))),
            ))
            .with_children(|m| {
                m.spawn(icon("truck", ColorToken::TextPrimary));
            });
        });
    parent
        .spawn(Node {
            width: Val::Percent(100.0),
            justify_content: JustifyContent::SpaceAround,
            ..default()
        })
        .with_children(|days| {
            for key in WEEKDAYS {
                days.spawn(hud_text(
                    None,
                    HudTone::Dark,
                    t(key),
                    FontSize::Xs,
                    FontWeight::SemiBold,
                ));
            }
        });
}

/// The balance as a button: wallet icon, caption and amount; a click opens the sheet.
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

fn handle_commands(
    mut activated: MessageReader<UiActivatedMsg>,
    mut nodes: Query<(&UiElement, &mut Node)>,
    mut refresh: ResMut<Refresh>,
    mut speeds: ResMut<Speeds>,
    mut link: Option<ResMut<GameLink>>,
) {
    for UiActivatedMsg(a) in activated.read() {
        let Intent::Client { name, args } = &a.intent else {
            continue;
        };
        match name.as_str() {
            OPEN_SHEET => {
                let sheet = id(SHEET_PANEL);
                for (el, mut node) in &mut nodes {
                    if el.id.as_ref() == Some(&sheet) {
                        node.display = Display::Flex;
                    }
                }
                // Fill the sheet in this frame, not half a second later.
                refresh.now = true;
            }
            SET_SPEED => {
                let step = args.get("step").and_then(Value::as_u64).unwrap_or(1) as usize;
                let Some(link) = link.as_mut() else { continue };
                if step == 0 {
                    link.paused = true;
                } else if let Some(&tps) = speeds.ticks_per_second.get(step - 1) {
                    link.paused = false;
                    link.ticks_per_second = tps;
                } else {
                    warn!(code = "E-UI-0042", step, "unknown game speed");
                    continue;
                }
                speeds.step = step;
                info!(step, "game speed set");
                refresh.now = true;
            }
            _ => {}
        }
    }
}

/// What the HUD shows, read from the game.
#[derive(Debug, Default, PartialEq)]
struct HudData {
    texts: Vec<(UiId, Label)>,
    /// Shown ranking rows (three places, own place).
    rows: [Option<RowData>; 4],
    /// Progress towards the next place, permille.
    place_permille: u32,
    /// Position in the week, permille.
    week_permille: u32,
    /// Night in the shown city: the clock shows a moon.
    night: bool,
    speeds: Vec<f32>,
}

#[derive(Debug, PartialEq)]
struct RowData {
    firm: u32,
    own: bool,
}

fn read_hud(link: &GameLink, day: DayHours) -> Result<HudData, String> {
    let firm = PLAYER_FIRM;
    let sheet = link.query("firm.balance_sheet", &json!({"firm": firm, "viewer": firm}))?;
    let ranking = link.query("firm.ranking", &json!({"viewer": firm, "top": 3}))?;
    let summary = link.query("world.summary", &json!({}))?;
    let cities = link.query("city.list", &json!({}))?;
    let city = cities["cities"]
        .as_array()
        .and_then(|a| a.iter().find(|c| c["city"].as_u64() == Some(link.city)))
        .cloned()
        .unwrap_or(Value::Null);
    Ok(hud_data(&sheet, &ranking, &summary, &city, day))
}

/// Daylight hours of the city view (world style), for sun or moon at the clock.
#[derive(Clone, Copy, Debug)]
struct DayHours {
    sunrise: f32,
    sunset: f32,
}

impl DayHours {
    fn is_night(&self, hour: i64, minute: i64) -> bool {
        let h = hour as f32 + minute as f32 / 60.0;
        !(self.sunrise..self.sunset).contains(&h)
    }
}

/// Time zone as written after "UTC": +3, -2, +5:30, +0.
fn utc_offset(minutes: i64) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let (h, m) = (minutes.abs() / 60, minutes.abs() % 60);
    if m == 0 {
        format!("{sign}{h}")
    } else {
        format!("{sign}{h}:{m:02}")
    }
}

fn int(v: &Value) -> i64 {
    v.as_i64().unwrap_or(0)
}

fn points(n: i64) -> Label {
    TextRef::key("ui-ranking-points")
        .arg("points", TextArg::Number(n))
        .into()
}

/// Progress of `own` towards the score of the place above, in permille;
/// 1000 for the leader.
fn progress_to_next(own: i64, above: Option<i64>) -> u32 {
    match above {
        Some(above) if above > 0 => (own.max(0) * 1000 / above).clamp(0, 1000) as u32,
        _ => 1000,
    }
}

/// Pure mapping from query results to texts and rows (tested without Bevy).
fn hud_data(sheet: &Value, ranking: &Value, summary: &Value, city: &Value, day_hours: DayHours) -> HudData {
    // The clock, the day and the week follow the local time of the shown
    // city; without one they fall back to the world time.
    let local = if city["local"].is_object() { &city["local"] } else { summary };
    let hour = int(&local["hour"]);
    let minute = int(&local["minute"]);
    let weekday = int(&local["weekday"]);
    let world_time = format!("{:02}:{:02}", int(&summary["hour"]), int(&summary["minute"]));
    let mut texts = vec![
        (
            id(FIRM_NAME),
            Label::Name(sheet["name"].as_str().unwrap_or_default().to_string()),
        ),
        (id(BALANCE_AMOUNT), Label::Money(int(&sheet["cash_cents"]))),
        // Digits only: the clock reads the same in every language.
        (id(CLOCK_TIME), Label::Name(format!("{hour:02}:{minute:02}"))),
        (
            id(CLOCK_DAY),
            TextRef::key("ui-hud-day")
                .arg("weekday", TextArg::Key(WEEKDAYS[weekday.rem_euclid(7) as usize].to_owned()))
                .arg("day", TextArg::Int(int(&local["day"])))
                .into(),
        ),
        (
            id(CLOCK_ZONE),
            TextRef::key("ui-hud-zone")
                .arg("city", TextArg::Name(city["name"].as_str().unwrap_or_default().to_string()))
                .arg("offset", TextArg::Name(utc_offset(int(&city["utc_offset_minutes"]))))
                .into(),
        ),
        (
            id(CLOCK_WORLD),
            TextRef::key("ui-hud-world-time").arg("time", TextArg::Name(world_time)).into(),
        ),
    ];
    for (part, _, field) in SHEET_LINES {
        texts.push((child(SHEET_PANEL, part), Label::Money(int(&sheet[field]))));
    }

    let own = &ranking["own"];
    let own_firm = own["firm"].as_u64();
    let mut rows: [Option<RowData>; 4] = Default::default();
    let entries = ranking["top"].as_array().cloned().unwrap_or_default();
    let own_in_top = entries.iter().any(|e| e["firm"].as_u64() == own_firm);
    let extra = (!own_in_top).then(|| own.clone()).filter(|o| !o.is_null());
    for (slot, e) in entries
        .iter()
        .take(3)
        .cloned()
        .enumerate()
        .chain(extra.map(|o| (3, o)))
    {
        let row = ROWS[slot];
        texts.push((
            child(row, "rank"),
            TextRef::key("ui-ranking-rank")
                .arg("rank", TextArg::Int(int(&e["rank"])))
                .into(),
        ));
        texts.push((
            child(row, "name"),
            Label::Name(e["name"].as_str().unwrap_or_default().to_string()),
        ));
        texts.push((child(row, "score"), points(int(&e["score"]))));
        rows[slot] = Some(RowData {
            firm: int(&e["firm"]) as u32,
            own: e["firm"].as_u64() == own_firm,
        });
    }

    // Place and progress towards the firm one place above.
    texts.push((
        id(PLACE),
        TextRef::key("ui-hud-place")
            .arg("rank", TextArg::Int(int(&own["rank"])))
            .arg("firms", TextArg::Int(int(&ranking["firms"])))
            .into(),
    ));
    let place_permille = progress_to_next(int(&own["score"]), own["score_above"].as_i64());

    let p = &own["parts"];
    let days = int(&ranking["window_days"]);
    let none = || t("ui-balance-score-none");
    let score_texts: [(&str, Label); 7] = [
        ("score", points(int(&own["score"]))),
        ("value", points(int(&p["value_points"]))),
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
            TextRef::key("ui-balance-score-pace-value")
                .arg("percent", TextArg::Int(int(&p["pace_permille"]) / 10))
                .into(),
        ),
        (
            "time",
            p["avg_delivery_minutes"].as_i64().map_or_else(none, |m| {
                TextRef::key("ui-balance-score-minutes")
                    .arg("minutes", TextArg::Number(m))
                    .into()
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

    let days_per_week = int(&summary["days_per_week"]).max(1);
    let minute_of_week = weekday * 1440 + hour * 60 + minute;
    let week_permille = (minute_of_week * 1000 / (days_per_week * 1440)).clamp(0, 1000) as u32;
    let speeds = summary["speeds_ticks_per_second"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_f64).map(|v| v as f32).collect())
        .unwrap_or_default();
    HudData {
        texts,
        rows,
        place_permille,
        week_permille,
        night: day_hours.is_night(hour, minute),
        speeds,
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn refresh(
    time: Res<Time>,
    mut timer: ResMut<Refresh>,
    link: Res<GameLink>,
    theme: Res<Theme>,
    mut speeds: ResMut<Speeds>,
    style: Res<WorldStyle>,
    mut texts: Query<(&UiElement, &mut UiText)>,
    mut icons: Query<(&UiElement, &mut UiIcon)>,
    mut parts: ParamSet<(
        Query<(&UiElement, &mut Node)>,
        Query<(&RankDot, &mut BackgroundColor)>,
        Query<&mut Node, With<PlaceFill>>,
        Query<&mut TimelineMarker>,
        Query<(Entity, &UiElement, Has<Checked>)>,
    )>,
    mut commands: Commands,
    mut last_error: Local<Option<String>>,
) {
    // A new game (start or new-game dialog) shows its numbers at once.
    let due = timer.timer.tick(time.delta()).just_finished();
    if !(due || std::mem::take(&mut timer.now) || link.is_added()) {
        return;
    }
    let day = DayHours {
        sunrise: style.daylight.sunrise_hour,
        sunset: style.daylight.sunset_hour,
    };
    let data = match read_hud(&link, day) {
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
    if link.is_added() || speeds.ticks_per_second.is_empty() {
        speeds.ticks_per_second = data.speeds.clone();
        speeds.step = usize::from(!link.paused);
    }
    for (el, mut text) in &mut texts {
        let Some(el_id) = el.id.as_ref() else { continue };
        let Some((_, label)) = data.texts.iter().find(|(i, _)| i == el_id) else {
            continue;
        };
        // Change detection re-lays out the text, so only touch what changed.
        if text.label != *label {
            text.label = label.clone();
        }
        if let Some(slot) = ROWS.iter().position(|r| el_id.as_str().starts_with(r)) {
            let own = data.rows[slot].as_ref().is_some_and(|d| d.own);
            let weight = if own { FontWeight::Bold } else { FontWeight::Regular };
            if text.weight != weight {
                text.weight = weight;
            }
        }
    }
    let sky = if data.night { "moon" } else { "sun" };
    let sky_id = id(CLOCK_SKY);
    for (el, mut icon) in &mut icons {
        if el.id.as_ref() == Some(&sky_id) && icon.name != sky {
            icon.name = sky.to_string();
        }
    }
    let gap_shown = data.rows[3].is_some();
    for (el, mut node) in &mut parts.p0() {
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
    for (dot, mut bg) in &mut parts.p1() {
        if let Some(row) = &data.rows[dot.0] {
            let c = color(theme.tokens.color(ColorToken::Team(row.firm as u8)));
            if bg.0 != c {
                bg.0 = c;
            }
        }
    }
    let fill = Val::Percent(data.place_permille as f32 / 10.0);
    for mut node in &mut parts.p2() {
        if node.width != fill {
            node.width = fill;
        }
    }
    for mut marker in &mut parts.p3() {
        if marker.week_permille != data.week_permille {
            marker.week_permille = data.week_permille;
        }
    }
    // The running speed shows as the checked button.
    let active_step = if link.paused { 0 } else { speeds.step.max(1) };
    for (entity, el, checked) in &parts.p4() {
        let Some(step) = SPEEDS
            .iter()
            .position(|(bid, _, _)| el.id.as_ref().is_some_and(|i| i.as_str() == *bid))
        else {
            continue;
        };
        let active = step == active_step;
        if active && !checked {
            commands.entity(entity).try_insert(Checked);
        } else if !active && checked {
            commands.entity(entity).try_remove::<Checked>();
        }
    }
}

/// Keeps the timeline marker and fill at the marker's position in the week.
/// Keep the balance sheet right below the company block, whatever height the
/// block gets from its texts (language, font size).
fn place_sheet_below_company(
    theme: Res<Theme>,
    blocks: Query<&ComputedNode, (With<CompanyBlock>, Changed<ComputedNode>)>,
    mut sheets: Query<&mut Node, With<SheetPanel>>,
) {
    let Ok(block) = blocks.single() else { return };
    let gap = f32::from(theme.tokens.space(Space::S3));
    let top = Val::Px(gap + block.size.y * block.inverse_scale_factor + gap);
    for mut node in &mut sheets {
        if node.top != top {
            node.top = top;
        }
    }
}

type MovedMarkers = (Changed<TimelineMarker>, Without<TimelineFill>);

fn move_timeline_marker(
    mut markers: Query<(&TimelineMarker, &mut Node), MovedMarkers>,
    mut fills: Query<&mut Node, With<TimelineFill>>,
) {
    for (m, mut node) in &mut markers {
        let at = Val::Percent(m.week_permille as f32 / 10.0);
        node.left = at;
        for mut f in &mut fills {
            f.width = at;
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
        let fixed = [
            BALANCE_BUTTON,
            BALANCE_AMOUNT,
            FIRM_NAME,
            PLACE,
            PLACE_PROGRESS,
            CLOCK_TIME,
            CLOCK_DAY,
            CLOCK_ZONE,
            CLOCK_WORLD,
            CLOCK_SKY,
            TIMELINE,
            SHEET_PANEL,
            WORLD_PANEL,
            RANKING_CARD,
            OWN_GAP,
        ];
        let buttons = SPEEDS.iter().map(|s| s.0).chain(MENU.iter().map(|m| m.0));
        for s in fixed.into_iter().chain(ROWS).chain(buttons) {
            assert!(UiId::new(s).is_ok(), "{s}");
        }
    }

    #[test]
    fn own_place_below_the_top_three() {
        let mut own = entry(5, 0, 10);
        own["score_above"] = json!(40);
        let r = ranking(own, vec![entry(1, 3, 90), entry(2, 1, 50), entry(3, 2, 40)]);
        let summary = json!({"hour": 7, "minute": 5, "weekday": 1, "day": 8, "days_per_week": 7,
                             "speeds_ticks_per_second": [12, 24, 36]});
        let d = hud_data(&json!({"name": "Mine", "cash_cents": 1234}), &r, &summary, &Value::Null, DAY);
        assert!(d.rows.iter().all(Option::is_some));
        assert!(d.rows[3].as_ref().unwrap().own);
        assert!(!d.rows[0].as_ref().unwrap().own);
        assert_eq!(label(&d, BALANCE_AMOUNT), &Label::Money(1234));
        assert_eq!(label(&d, CLOCK_TIME), &Label::Name("07:05".into()));
        assert_eq!(label(&d, "hud.ranking.place_1.name"), &Label::Name("F3".into()));
        assert_eq!(
            label(&d, "hud.balance_sheet.panel.per_km"),
            &Label::from(
                TextRef::key("ui-balance-score-per-km-value")
                    .arg("minutes", TextArg::Int(1))
                    .arg("seconds", TextArg::Int(35))
            )
        );
        assert_eq!(label(&d, "hud.balance_sheet.panel.time"), &t("ui-balance-score-none"));
        assert_eq!(d.place_permille, 250);
        // Tuesday 07:05 of a 7-day week.
        assert_eq!(d.week_permille, (1440 + 425) * 1000 / (7 * 1440));
        assert_eq!(d.speeds, vec![12.0, 24.0, 36.0]);
    }

    const DAY: DayHours = DayHours {
        sunrise: 6.0,
        sunset: 20.0,
    };

    #[test]
    fn the_clock_shows_the_local_time_of_the_shown_city() {
        let r = ranking(entry(1, 0, 10), vec![entry(1, 0, 10)]);
        // World: Monday 22:30; the city is 5 hours ahead: Tuesday 03:30.
        let summary = json!({"hour": 22, "minute": 30, "weekday": 0, "day": 0, "days_per_week": 7});
        let city = json!({"name": "Sami", "utc_offset_minutes": 300,
                          "local": {"day": 1, "weekday": 1, "hour": 3, "minute": 30}});
        let d = hud_data(&json!({}), &r, &summary, &city, DAY);
        assert_eq!(label(&d, CLOCK_TIME), &Label::Name("03:30".into()));
        assert_eq!(
            label(&d, CLOCK_DAY),
            &Label::from(
                TextRef::key("ui-hud-day")
                    .arg("weekday", TextArg::Key("time-weekday-short-1".into()))
                    .arg("day", TextArg::Int(1))
            )
        );
        assert_eq!(
            label(&d, CLOCK_ZONE),
            &Label::from(
                TextRef::key("ui-hud-zone")
                    .arg("city", TextArg::Name("Sami".into()))
                    .arg("offset", TextArg::Name("+5".into()))
            )
        );
        assert_eq!(
            label(&d, CLOCK_WORLD),
            &Label::from(TextRef::key("ui-hud-world-time").arg("time", TextArg::Name("22:30".into())))
        );
        assert!(d.night);
        assert_eq!(d.week_permille, (1440 + 210) * 1000 / (7 * 1440));
        assert_eq!((utc_offset(-120), utc_offset(330), utc_offset(0)), ("-2".into(), "+5:30".into(), "+0".into()));
    }

    #[test]
    fn own_place_in_the_top_three_is_not_repeated() {
        let r = ranking(entry(2, 0, 50), vec![entry(1, 3, 90), entry(2, 0, 50), entry(3, 2, 40)]);
        let d = hud_data(&json!({}), &r, &json!({}), &Value::Null, DAY);
        assert!(d.rows[3].is_none());
        assert!(d.rows[1].as_ref().unwrap().own);
    }

    #[test]
    fn fewer_firms_than_places() {
        let r = ranking(entry(1, 0, 50), vec![entry(1, 0, 50)]);
        let d = hud_data(&json!({}), &r, &json!({}), &Value::Null, DAY);
        assert!(d.rows[0].is_some() && d.rows[1].is_none() && d.rows[3].is_none());
        assert_eq!(d.place_permille, 1000, "the leader has nobody to catch up with");
    }

    #[test]
    fn progress_towards_the_next_place() {
        assert_eq!(progress_to_next(50, Some(100)), 500);
        assert_eq!(progress_to_next(-5, Some(100)), 0);
        assert_eq!(progress_to_next(100, Some(100)), 1000);
        assert_eq!(progress_to_next(10, Some(0)), 1000);
        assert_eq!(progress_to_next(10, None), 1000);
    }
}
