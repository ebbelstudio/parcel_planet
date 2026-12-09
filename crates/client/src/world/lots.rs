//! The lot tool (Keith 08.12.2026, `docs/konzepte/grundstueckskauf.md`):
//! drag a rectangle on the ground, Shift adds rectangles beside it, Alt
//! snaps finer, Esc clears. Rectangles follow the rows and columns of the
//! building grid and never turn. The simulation lays out
//! and checks the lot (`lot.preview`); this module only draws the outline
//! and fills the buy panel on the right. "Buy" sends the `lot.buy` command
//! the preview answered.

use super::frame::WorldFrame;
use super::style::WorldStyle;
use super::terrain::HeightGrid;
use super::{CityView, GameLink};
use crate::hud::PLAYER_FIRM;
use bevy::picking::hover::HoverMap;
use bevy::prelude::*;
use protocol::{Command, CommandOutcome, FirmId};
use serde_json::{Value, json};
use ui_kit::model::{ComponentKind as K, Intent};
use ui_kit::text::{Label, TextArg, TextRef};
use ui_kit::tokens::{ColorToken, FontSize, FontWeight};
use ui_kit::widgets::build::*;
use ui_kit::widgets::style::{ButtonVariant, Styled};
use ui_kit::widgets::theme::color;
use ui_kit::widgets::{Theme, UiActivatedMsg, UiElement, UiText};
use ui_kit::{UiId, t, ui_id};

/// Client commands of the tool.
pub const TOGGLE: &str = "hud.lot.toggle";
const BUY: &str = "hud.lot.buy";
const CANCEL: &str = "hud.lot.cancel";
pub const COMMANDS: [&str; 3] = [TOGGLE, BUY, CANCEL];

pub const PANEL: &str = "hud.lot.panel";
const BUY_BUTTON: &str = "hud.lot.panel.buy";
const CANCEL_BUTTON: &str = "hud.lot.panel.cancel";
/// Lines of the panel: id part and label key.
const LINES: [(&str, &str); 7] = [
    ("area", "ui-lot-area"),
    ("price", "ui-lot-price"),
    ("tax", "ui-lot-tax"),
    ("levelling", "ui-lot-levelling"),
    ("rise", "ui-lot-rise"),
    ("road", "ui-lot-road"),
    ("shore", "ui-lot-shore"),
];
/// Rows for the facility kinds of `balance/land.ron`; unused rows hide.
const SITE_ROWS: usize = 6;
/// Gizmos of the lot tool, drawn with their own line width.
#[derive(Default, Reflect, GizmoConfigGroup)]
struct LotGizmos;

/// State of the tool.
#[derive(Resource, Default, Debug)]
pub struct LotTool {
    pub active: bool,
    /// Drags on the chart in whole metres: x0, y0, x1, y1.
    pub drags: Vec<[i64; 4]>,
    dragging: bool,
    fine: bool,
    /// Last answer of `lot.preview`.
    pub preview: Option<Value>,
    dirty: bool,
    /// Text key of the last purchase result.
    status: Option<String>,
}

impl LotTool {
    /// An active tool with these drags, as `lot.drag` sets it.
    pub fn with_drags(drags: Vec<[i64; 4]>, fine: bool) -> Self {
        Self {
            active: true,
            drags,
            fine,
            ..Default::default()
        }
    }

    fn clear(&mut self) {
        self.drags.clear();
        self.dragging = false;
        self.preview = None;
    }
}

pub struct LotPlugin;

impl Plugin for LotPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LotTool>()
            .init_gizmo_group::<LotGizmos>()
            .add_systems(Startup, (spawn_panel, configure_gizmos))
            .add_systems(
                Update,
                (
                    handle_commands,
                    input.run_if(resource_exists::<CityView>),
                    update_preview.run_if(resource_exists::<GameLink>),
                    fill_panel,
                    draw.run_if(resource_exists::<HeightGrid>)
                        .run_if(resource_exists::<WorldStyle>),
                )
                    .chain(),
            );
    }
}

/// The camera may drag the ground unless the tool is drawing.
pub fn camera_free(tool: Option<Res<LotTool>>, buttons: Res<ButtonInput<MouseButton>>) -> bool {
    !tool.is_some_and(|t| t.active && (t.dragging || buttons.pressed(MouseButton::Left)))
}

fn id(s: &str) -> UiId {
    ui_id(s)
}

fn child(part: &str) -> UiId {
    id(PANEL).child(part).unwrap_or_else(|e| panic!("{e}"))
}

fn client(name: &str) -> Intent {
    Intent::Client {
        name: name.into(),
        args: json!({}),
    }
}

/// An equal share of a row: the panel lays its values out in a grid,
/// each label tight above its value.
fn cell() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        flex_grow: 1.0,
        flex_basis: Val::Px(0.0),
        ..default()
    }
}

/// A share of a row with a facility's name and verdict side by side.
fn site_cell() -> impl Bundle {
    (
        Node {
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Baseline,
            flex_grow: 1.0,
            flex_basis: Val::Px(0.0),
            ..default()
        },
        Styled::Row,
    )
}

fn spawn_panel(mut commands: Commands, theme: Res<Theme>) {
    let tk = &theme.tokens;
    let edge = f32::from(tk.space(ui_kit::tokens::Space::S3));
    // Below the ranking card on the right, above the minimap; narrow, so
    // that it covers little of the world.
    let top = edge + f32::from(tk.hud.badge) * 1.75;
    let width = f32::from(tk.size.panel_min_width) * 1.875;
    commands
        .spawn(panel(
            id(PANEL),
            t("ui-lot-title"),
            PanelAnchor::TopRight { right: edge, top },
        ))
        .with_children(|p| {
            p.spawn(panel_body()).with_children(|b| {
                b.spawn(named_text(
                    child("hint"),
                    UiText::new(t("ui-lot-hint"))
                        .size(FontSize::Xs)
                        .color(ColorToken::TextSecondary),
                ));
                for line in LINES.chunks(4) {
                    b.spawn(row()).with_children(|r| {
                        for (part, key) in line {
                            r.spawn(cell()).with_children(|c| {
                                c.spawn(caption(t(key)));
                                c.spawn(named_text(
                                    child(part),
                                    UiText::new(Label::Name(String::new()))
                                        .size(FontSize::S)
                                        .tabular(),
                                ));
                            });
                        }
                    });
                }
                for pair in (0..SITE_ROWS).collect::<Vec<_>>().chunks(2) {
                    b.spawn(row()).with_children(|r| {
                        for i in pair {
                            r.spawn((
                                site_cell(),
                                UiElement::new(child(&format!("site_{i}")), K::Label),
                            ))
                            .with_children(|c| {
                                c.spawn(named_text(
                                    child(&format!("site_{i}_name")),
                                    UiText::new(Label::Name(String::new()))
                                        .size(FontSize::S)
                                        .weight(FontWeight::SemiBold),
                                ));
                                c.spawn(named_text(
                                    child(&format!("site_{i}_fit")),
                                    UiText::new(Label::Name(String::new())).size(FontSize::Xs),
                                ));
                            });
                        }
                    });
                }
                b.spawn(row()).with_children(|r| {
                    r.spawn(cell()).with_children(|c| {
                        c.spawn(named_text(
                            child("status"),
                            UiText::new(Label::Name(String::new()))
                                .size(FontSize::S)
                                .weight(FontWeight::SemiBold),
                        ));
                    });
                    r.spawn(button(
                        id(BUY_BUTTON),
                        ButtonVariant::Primary,
                        t("ui-lot-buy"),
                        client(BUY),
                    ));
                    r.spawn(button(
                        id(CANCEL_BUTTON),
                        ButtonVariant::Secondary,
                        t("ui-lot-cancel"),
                        client(CANCEL),
                    ));
                });
            });
        })
        .entry::<Node>()
        .and_modify(move |mut n| {
            n.display = Display::None;
            n.width = Val::Px(width);
        });
}

fn handle_commands(
    mut activated: MessageReader<UiActivatedMsg>,
    mut tool: ResMut<LotTool>,
    mut link: Option<ResMut<GameLink>>,
) {
    for UiActivatedMsg(a) in activated.read() {
        let Intent::Client { name, .. } = &a.intent else {
            continue;
        };
        match name.as_str() {
            TOGGLE => {
                tool.active = !tool.active;
                tool.clear();
                tool.status = None;
                info!(active = tool.active, "lot tool");
            }
            CANCEL => {
                tool.active = false;
                tool.clear();
                tool.status = None;
            }
            BUY => {
                let Some(link) = link.as_mut() else { continue };
                let Some(command) = tool
                    .preview
                    .as_ref()
                    .filter(|p| p["ok"] == true)
                    .and_then(|p| serde_json::from_value::<Command>(p["command"].clone()).ok())
                else {
                    continue;
                };
                match link.session.send(FirmId(PLAYER_FIRM), command) {
                    CommandOutcome::Accepted { .. } => {
                        info!("lot bought");
                        tool.status = Some("ui-lot-bought".into());
                        tool.clear();
                    }
                    CommandOutcome::Rejected { reject } => {
                        warn!(
                            code = "E-UI-0043",
                            reject = reject.code.code(),
                            "lot not bought"
                        );
                        tool.status = Some(reject.message_key);
                        tool.dirty = true;
                    }
                }
            }
            _ => {}
        }
    }
}

/// Point of the ground under the cursor, in chart metres.
fn ground_under_cursor(
    windows: &Query<&Window>,
    cams: &Query<(&Camera, &GlobalTransform), With<super::camera::CityCamera>>,
    frame: WorldFrame,
    grid: &HeightGrid,
) -> Option<(i64, i64)> {
    let cursor = windows.iter().find_map(Window::cursor_position)?;
    let (camera, at) = cams.iter().next()?;
    let ray = camera.viewport_to_world(at, cursor).ok()?;
    // Meet the ground: start on the plane at height 0, then follow the
    // terrain height a few times.
    let mut h = 0.0_f32;
    let mut hit = None;
    for _ in 0..4 {
        let d = ray.intersect_plane(Vec3::new(0.0, h, 0.0), InfinitePlane3d::new(Vec3::Y))?;
        let p = ray.get_point(d);
        let (x, y) = frame.to_face(p);
        h = grid.height_at(x, y);
        hit = Some((x.round() as i64, y.round() as i64));
    }
    hit
}

#[allow(clippy::too_many_arguments)]
fn input(
    mut tool: ResMut<LotTool>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    hover: Res<HoverMap>,
    ui_nodes: Query<(), With<Node>>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<super::camera::CityCamera>>,
    frame: Option<Res<WorldFrame>>,
    grid: Option<Res<HeightGrid>>,
) {
    if !tool.active {
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        tool.clear();
        return;
    }
    let fine = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    if fine != tool.fine {
        tool.fine = fine;
        tool.dirty = true;
    }
    let (Some(frame), Some(grid)) = (frame, grid) else {
        return;
    };
    let over_ui = hover
        .values()
        .any(|hits| hits.keys().any(|e| ui_nodes.contains(*e)));
    if buttons.just_released(MouseButton::Left) {
        tool.dragging = false;
    }
    let Some((x, y)) = ground_under_cursor(&windows, &cams, *frame, &grid) else {
        return;
    };
    if buttons.just_pressed(MouseButton::Left) && !over_ui {
        let add = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        if !add {
            tool.drags.clear();
        }
        tool.drags.push([x, y, x, y]);
        tool.dragging = true;
        tool.status = None;
        tool.dirty = true;
    } else if tool.dragging
        && let Some(last) = tool.drags.last_mut()
        && (last[2], last[3]) != (x, y)
    {
        last[2] = x;
        last[3] = y;
        tool.dirty = true;
    }
}

/// Ask the simulation for the lot of the current drags.
pub fn preview(link: &GameLink, tool: &LotTool) -> Result<Value, String> {
    link.query(
        "lot.preview",
        &json!({
            "viewer": PLAYER_FIRM, "city": link.city, "drags": tool.drags, "fine": tool.fine,
        }),
    )
}

fn update_preview(mut tool: ResMut<LotTool>, link: Res<GameLink>) {
    if !std::mem::take(&mut tool.dirty) {
        return;
    }
    if tool.drags.is_empty() {
        tool.preview = None;
        return;
    }
    match preview(&link, &tool) {
        Ok(p) => tool.preview = Some(p),
        Err(e) => {
            warn!(code = "E-UI-0043", error = %e, "lot preview failed");
            tool.preview = None;
        }
    }
}

fn metres(v: &Value) -> Label {
    match v.as_i64() {
        Some(m) => Label::Text(TextRef::key("ui-lot-metres").arg("m", TextArg::Number(m))),
        None => t("ui-lot-none"),
    }
}

/// Texts of the panel from the preview: (id, label, colour).
fn panel_texts(tool: &LotTool) -> Vec<(UiId, Label, ColorToken)> {
    let plain = ColorToken::TextPrimary;
    let mut out = Vec::new();
    let status = tool
        .status
        .clone()
        .map_or(Label::Name(String::new()), |k| t(&k));
    let Some(p) = tool.preview.as_ref() else {
        for (part, _) in LINES {
            out.push((child(part), Label::Name(String::new()), plain));
        }
        out.push((child("status"), status, plain));
        return out;
    };
    let area = p["area_m2"].as_i64().unwrap_or(0);
    out.push((
        child("area"),
        Label::Text(TextRef::key("ui-lot-square-metres").arg("m2", TextArg::Number(area))),
        plain,
    ));
    out.push((
        child("price"),
        Label::Money(p["price_cents"].as_i64().unwrap_or(0)),
        plain,
    ));
    out.push((
        child("tax"),
        Label::Money(p["tax_cents_per_day"].as_i64().unwrap_or(0)),
        plain,
    ));
    out.push((
        child("levelling"),
        Label::Money(p["levelling_cents"].as_i64().unwrap_or(0)),
        plain,
    ));
    out.push((
        child("rise"),
        Label::Text(
            TextRef::key("ui-lot-decimetres")
                .arg("dm", TextArg::Number(p["rise_dm"].as_i64().unwrap_or(0))),
        ),
        plain,
    ));
    out.push((child("road"), metres(&p["road_m"]), plain));
    out.push((child("shore"), metres(&p["shore_m"]), plain));
    let sites = p["sites"].as_array().cloned().unwrap_or_default();
    for (i, s) in sites.iter().take(SITE_ROWS).enumerate() {
        let name = s["name_key"].as_str().unwrap_or_default();
        out.push((child(&format!("site_{i}_name")), t(name), plain));
        let (fit, colour) = if s["ok"] == true {
            (t("ui-lot-fits"), ColorToken::StatusOk)
        } else {
            let missing: Vec<String> = s["missing"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(|m| format!("ui-lot-missing-{m}"))
                .collect();
            let more = missing.len().saturating_sub(1) as i64;
            let key = if more == 0 {
                "ui-lot-lacks"
            } else {
                "ui-lot-lacks-more"
            };
            let mut r = TextRef::key(key);
            r = r.arg(
                "first",
                TextArg::Key(missing.first().cloned().unwrap_or_default()),
            );
            r = r.arg("more", TextArg::Int(more));
            (Label::Text(r), ColorToken::StatusError)
        };
        out.push((child(&format!("site_{i}_fit")), fit, colour));
    }
    let status = if tool.status.is_some() {
        status
    } else if p["ok"] == true {
        t("ui-lot-ready")
    } else {
        let kind = p["problems"][0]["kind"].as_str().unwrap_or("shape");
        t(&format!("ui-lot-problem-{kind}"))
    };
    let colour = if p["ok"] == true {
        ColorToken::StatusOk
    } else {
        ColorToken::StatusError
    };
    out.push((child("status"), status, colour));
    out
}

fn fill_panel(
    tool: Res<LotTool>,
    mut texts: Query<(&UiElement, &mut UiText)>,
    mut nodes: Query<(&UiElement, &mut Node)>,
    mut buttons: Query<(Entity, &UiElement, Has<bevy::ui::InteractionDisabled>)>,
    mut commands: Commands,
) {
    if !tool.is_changed() {
        return;
    }
    let texts_now = panel_texts(&tool);
    for (el, mut text) in &mut texts {
        let Some(el_id) = el.id.as_ref() else {
            continue;
        };
        if let Some((_, label, colour)) = texts_now.iter().find(|(i, _, _)| i == el_id) {
            if text.label != *label {
                text.label = label.clone();
            }
            if text.color != *colour && !el_id.as_str().ends_with("_name") {
                text.color = *colour;
            }
        }
    }
    let sites = tool
        .preview
        .as_ref()
        .and_then(|p| p["sites"].as_array().map(Vec::len))
        .unwrap_or(0);
    let panel = id(PANEL);
    for (el, mut node) in &mut nodes {
        let Some(el_id) = el.id.as_ref() else {
            continue;
        };
        let shown = if *el_id == panel {
            tool.active
        } else if let Some(i) = el_id
            .as_str()
            .strip_prefix("hud.lot.panel.site_")
            .and_then(|s| s.parse::<usize>().ok())
        {
            i < sites
        } else {
            continue;
        };
        let display = if shown { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    let can_buy = tool.preview.as_ref().is_some_and(|p| p["ok"] == true);
    let buy = id(BUY_BUTTON);
    for (entity, el, disabled) in &mut buttons {
        if el.id.as_ref() != Some(&buy) {
            continue;
        }
        if can_buy && disabled {
            commands
                .entity(entity)
                .remove::<bevy::ui::InteractionDisabled>();
        } else if !can_buy && !disabled {
            commands
                .entity(entity)
                .insert(bevy::ui::InteractionDisabled);
        }
    }
}

fn configure_gizmos(mut store: ResMut<GizmoConfigStore>, style: Option<Res<WorldStyle>>) {
    let (config, _) = store.config_mut::<LotGizmos>();
    if let Some(style) = style {
        config.line.width = style.lot_tool.line_px;
    }
    // Always on top of the ground the lot lies on.
    config.depth_bias = -1.0;
}

fn draw(
    tool: Res<LotTool>,
    frame: Option<Res<WorldFrame>>,
    grid: Res<HeightGrid>,
    theme: Res<Theme>,
    style: Res<WorldStyle>,
    mut gizmos: Gizmos<LotGizmos>,
) {
    let (lift, cross) = (style.lot_tool.lift_m, style.lot_tool.cross_m);
    let (Some(p), Some(frame)) = (tool.preview.as_ref(), frame) else {
        return;
    };
    if !tool.active {
        return;
    }
    let ok = p["ok"] == true;
    let line = color(theme.tokens.color(if ok {
        ColorToken::SurfaceBase
    } else {
        ColorToken::AccentPrimary
    }));
    let bad = color(theme.tokens.color(ColorToken::StatusError));
    let at = |x_dm: i64, y_dm: i64| {
        let (x, y) = (x_dm as f64 / 10.0, y_dm as f64 / 10.0);
        frame.to_scene(x, y, grid.height_at(x, y) + lift)
    };
    for r in p["rects"].as_array().into_iter().flatten() {
        let c: Vec<Vec3> = r["corners_dm"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| Some(at(c[0].as_i64()?, c[1].as_i64()?)))
            .collect();
        for i in 0..c.len() {
            // Follow the ground along long edges.
            let (a, b) = (c[i], c[(i + 1) % c.len()]);
            let steps = ((a - b).length() / 8.0).ceil().max(1.0) as usize;
            let mut prev = a;
            for s in 1..=steps {
                let q = a.lerp(b, s as f32 / steps as f32);
                let (x, y) = frame.to_face(q);
                let q = frame.to_scene(x, y, grid.height_at(x, y) + lift);
                gizmos.line(prev, q, line);
                prev = q;
            }
        }
    }
    for pr in p["problems"].as_array().into_iter().flatten() {
        let (Some(x), Some(y)) = (pr["x_dm"].as_i64(), pr["y_dm"].as_i64()) else {
            continue;
        };
        let c = at(x, y);
        gizmos.line(
            c + Vec3::new(-cross, 0.0, -cross),
            c + Vec3::new(cross, 0.0, cross),
            bad,
        );
        gizmos.line(
            c + Vec3::new(-cross, 0.0, cross),
            c + Vec3::new(cross, 0.0, -cross),
            bad,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_valid() {
        for s in [PANEL, BUY_BUTTON, CANCEL_BUTTON] {
            assert!(UiId::new(s).is_ok(), "{s}");
        }
        for (part, _) in LINES {
            let _ = child(part);
        }
        for i in 0..SITE_ROWS {
            let _ = child(&format!("site_{i}_fit"));
        }
    }

    #[test]
    fn panel_names_the_first_problem_and_what_sites_lack() {
        let tool = LotTool {
            active: true,
            preview: Some(json!({
                "ok": false, "area_m2": 6144, "price_cents": 100, "levelling_cents": 5,
                "rise_dm": 12, "road_m": null, "shore_m": 0,
                "problems": [{"kind": "water", "x_dm": 0, "y_dm": 0}],
                "sites": [{"site": "depot", "name_key": "site-depot", "ok": false, "missing": ["road", "slope"]}],
            })),
            ..default()
        };
        let texts = panel_texts(&tool);
        let find = |part: &str| {
            texts
                .iter()
                .find(|(i, _, _)| *i == child(part))
                .unwrap()
                .1
                .clone()
        };
        assert_eq!(find("status").key(), Some("ui-lot-problem-water"));
        assert_eq!(find("road").key(), Some("ui-lot-none"));
        let Label::Text(lacks) = find("site_0_fit") else {
            panic!()
        };
        assert_eq!(lacks.key, "ui-lot-lacks-more");
        assert_eq!(lacks.args[0].1, TextArg::Key("ui-lot-missing-road".into()));
        assert_eq!(lacks.args[1].1, TextArg::Int(1));
    }
}
