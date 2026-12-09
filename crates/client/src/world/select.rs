//! Selecting a citizen or a car in the world (Keith 09.12.2026): a click on
//! a figure or a car marks it with a ring on the ground and opens the
//! citizen panel on the right (name, class, home, work, what they do now,
//! parcels and loyalty). "Follow" keeps the camera on them, also when they
//! change from foot to car and back; any manual camera move ends it. A car
//! stands for its owner. Esc, the panel's close button or a click on empty
//! ground clears the selection. The game is only read (`citizen.profile`).
//!
//! A click on a house (Keith 09.12.2026) outlines it and opens the building
//! panel: type, street address and the people who live or work there by
//! name (`building.profile`); a name selects that citizen.

use super::agents::{Travellers, Traveller, Walker};
use super::camera::{CityCamera, Following};
use super::parked::{ParkedCar, ParkedCars};
use super::style::WorldStyle;
use super::GameLink;
use bevy::picking::hover::HoverMap;
use bevy::prelude::*;
use serde_json::{Value, json};
use ui_kit::model::Intent;
use ui_kit::text::{Label, TextArg, TextRef};
use ui_kit::tokens::{ColorToken, FontSize, FontWeight};
use ui_kit::widgets::build::*;
use ui_kit::widgets::style::ButtonVariant;
use ui_kit::widgets::theme::color;
use ui_kit::widgets::{Theme, UiActivatedMsg, UiElement, UiText};
use ui_kit::{UiId, t, ui_id};

/// Client commands of the panel.
pub const FOLLOW: &str = "hud.citizen.follow";
/// A person in the building panel: selects that citizen.
pub const PICK: &str = "hud.building.pick";
pub const COMMANDS: [&str; 2] = [FOLLOW, PICK];

pub const BUILDING_PANEL: &str = "hud.building.panel";

pub const PANEL: &str = "hud.citizen.panel";
const FOLLOW_BUTTON: &str = "hud.citizen.panel.follow";
/// Lines of the panel below the name: id part and label key.
const LINES: [(&str, &str); 7] = [
    ("class", "ui-citizen-class"),
    ("now", "ui-citizen-now"),
    ("home", "ui-citizen-home"),
    ("work", "ui-citizen-work"),
    ("parcels", "ui-citizen-parcels"),
    ("loyalty", "ui-citizen-loyalty"),
    ("car", "ui-citizen-car"),
];

/// The list of people in the building panel.
#[derive(Component)]
struct PeopleList;

/// Gizmos of the selection ring, drawn with their own line width.
#[derive(Default, Reflect, GizmoConfigGroup)]
struct SelectGizmos;

/// The selected citizen or building (never both).
#[derive(Resource, Default, Debug)]
pub struct Selection {
    pub citizen: Option<u64>,
    pub building: Option<u64>,
    /// Picked by the car: the parked car is marked too.
    pub by_car: bool,
    /// The camera keeps the citizen in view.
    pub follow: bool,
    /// Last answer of `citizen.profile` or `building.profile`.
    pub profile: Option<Value>,
    /// Game tick of that answer.
    read_tick: Option<u64>,
    /// Where the left button went down (a click, not a drag, selects).
    press: Option<Vec2>,
}

impl Selection {
    pub fn select(&mut self, citizen: u64, by_car: bool) {
        if self.citizen != Some(citizen) {
            self.clear();
        }
        self.citizen = Some(citizen);
        self.by_car = by_car;
    }

    pub fn select_building(&mut self, building: u64) {
        if self.building != Some(building) {
            self.clear();
        }
        self.building = Some(building);
    }

    /// Something is selected.
    pub fn any(&self) -> bool {
        self.citizen.is_some() || self.building.is_some()
    }

    pub fn clear(&mut self) {
        *self = Self { press: self.press, ..Self::default() };
    }
}

pub struct SelectPlugin;

impl Plugin for SelectPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Selection>()
            .init_gizmo_group::<SelectGizmos>()
            .add_systems(Startup, (spawn_panel, configure_gizmos))
            .add_systems(
                Update,
                (
                    handle_commands,
                    input.run_if(resource_exists::<GameLink>),
                    read_profile.run_if(resource_exists::<GameLink>),
                    fill_panel,
                    fill_people.run_if(resource_exists::<WorldStyle>),
                    draw.run_if(resource_exists::<WorldStyle>),
                )
                    .chain(),
            )
            .add_systems(
                Update,
                follow
                    .after(super::camera::keep_following)
                    .before(super::camera::place)
                    .after(super::agents::move_walkers),
            );
    }
}

fn child(part: &str) -> UiId {
    ui_id(PANEL).child(part).unwrap_or_else(|e| panic!("{e}"))
}

fn building_child(part: &str) -> UiId {
    ui_id(BUILDING_PANEL).child(part).unwrap_or_else(|e| panic!("{e}"))
}

/// Where both panels open: below the ranking, above the minimap.
fn panel_place(theme: &Theme) -> (PanelAnchor, f32) {
    let tk = &theme.tokens;
    let edge = f32::from(tk.space(ui_kit::tokens::Space::S3));
    let top = edge + f32::from(tk.hud.badge) * 1.75;
    (PanelAnchor::TopRight { right: edge, top }, f32::from(tk.size.panel_min_width) * 2.0)
}

fn spawn_panel(mut commands: Commands, theme: Res<Theme>) {
    let (anchor, width) = panel_place(&theme);
    commands
        .spawn(panel(ui_id(BUILDING_PANEL), t("ui-building-title"), anchor))
        .with_children(|p| {
            p.spawn(panel_body()).with_children(|b| {
                b.spawn(named_text(
                    building_child("name"),
                    UiText::new(Label::Name(String::new())).size(FontSize::L).weight(FontWeight::SemiBold),
                ));
                b.spawn(named_text(building_child("address"), UiText::new(Label::Name(String::new()))));
                b.spawn(named_text(building_child("count"), UiText::new(Label::Name(String::new())).size(FontSize::S)));
                // the people, rebuilt by `fill_people`
                // two names a row, so the panel stays above the minimap
                b.spawn((PeopleList, Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, ..default() }));
                b.spawn(named_text(
                    building_child("more"),
                    UiText::new(Label::Name(String::new())).size(FontSize::S).color(ColorToken::TextSecondary),
                ));
            });
        })
        .entry::<Node>()
        .and_modify(move |mut n| {
            n.display = Display::None;
            n.width = Val::Px(width);
        });
    commands
        .spawn(panel(ui_id(PANEL), t("ui-citizen-title"), anchor))
        .with_children(|p| {
            p.spawn(panel_body()).with_children(|b| {
                b.spawn(named_text(
                    child("name"),
                    UiText::new(Label::Name(String::new())).size(FontSize::L).weight(FontWeight::SemiBold),
                ));
                // two values a row, each label tight above its value, so
                // the panel stays short above the minimap
                for pair in LINES.chunks(2) {
                    b.spawn(row()).with_children(|r| {
                        for (part, key) in pair {
                            r.spawn(Node {
                                flex_direction: FlexDirection::Column,
                                flex_grow: 1.0,
                                flex_basis: Val::Px(0.0),
                                ..default()
                            })
                            .with_children(|c| {
                                c.spawn(caption(t(key)));
                                c.spawn(named_text(child(part), UiText::new(Label::Name(String::new())).size(FontSize::S)));
                            });
                        }
                    });
                }
                b.spawn(row()).with_children(|r| {
                    r.spawn(button(
                        ui_id(FOLLOW_BUTTON),
                        ButtonVariant::Primary,
                        t("ui-citizen-follow"),
                        Intent::Client { name: FOLLOW.into(), args: json!({}) },
                    ));
                    r.spawn(named_text(
                        child("following"),
                        UiText::new(Label::Name(String::new())).size(FontSize::S).color(ColorToken::AccentPrimary),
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

fn handle_commands(mut activated: MessageReader<UiActivatedMsg>, mut sel: ResMut<Selection>) {
    let close = [child("close"), building_child("close")];
    for UiActivatedMsg(a) in activated.read() {
        if close.contains(&a.id) {
            sel.clear();
            continue;
        }
        let Intent::Client { name, args } = &a.intent else { continue };
        if name == FOLLOW && sel.citizen.is_some() {
            sel.follow = !sel.follow;
            info!(citizen = ?sel.citizen, follow = sel.follow, "follow citizen");
        }
        if name == PICK
            && let Some(citizen) = args["citizen"].as_u64()
        {
            info!(citizen, building = ?sel.building, "citizen picked in building panel");
            sel.select(citizen, false);
        }
    }
}

/// A thing in the world that stands for a citizen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pickable {
    pub citizen: u64,
    pub car: bool,
    /// Middle of the thing, scene.
    pub at: Vec3,
    /// Its size around the middle, metres.
    pub radius_m: f32,
}

/// The pickable nearest to `cursor` on screen, if the cursor is on it or
/// within `slack_px` of it; nearer to the camera wins a tie.
pub fn pick(things: &[Pickable], camera: &Camera, at: &GlobalTransform, cursor: Vec2, slack_px: f32) -> Option<Pickable> {
    let right = at.right().as_vec3();
    let eye = at.translation();
    things
        .iter()
        .filter_map(|p| {
            let centre = camera.world_to_viewport(at, p.at).ok()?;
            let edge = camera.world_to_viewport(at, p.at + right * p.radius_m).ok()?;
            let reach = centre.distance(edge) + slack_px;
            let d = centre.distance(cursor);
            (d <= reach).then_some((d, p.at.distance(eye), *p))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|(_, _, p)| p)
}

/// A house as a box for picking and outlining: footprint centre on the
/// ground (scene), half width along the street and half depth, turn about
/// +Y (the plot's yaw), height to the ridge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HouseBox {
    pub building: u64,
    pub base: Vec3,
    pub half: Vec2,
    pub yaw: f32,
    pub height: f32,
}

impl HouseBox {
    /// How far along the ray it enters the box (slab test in the box's
    /// own frame), `None` when it misses.
    pub fn hit(&self, ray: Ray3d) -> Option<f32> {
        let inv = Quat::from_rotation_y(-self.yaw);
        let o = inv * (ray.origin - self.base);
        let d = inv * *ray.direction;
        let lo = Vec3::new(-self.half.x, 0.0, -self.half.y);
        let hi = Vec3::new(self.half.x, self.height, self.half.y);
        let (mut near, mut far) = (0.0_f32, f32::INFINITY);
        for a in 0..3 {
            if d[a].abs() < 1e-6 {
                if o[a] < lo[a] || o[a] > hi[a] {
                    return None;
                }
                continue;
            }
            let (t1, t2) = ((lo[a] - o[a]) / d[a], (hi[a] - o[a]) / d[a]);
            near = near.max(t1.min(t2));
            far = far.min(t1.max(t2));
            if near > far {
                return None;
            }
        }
        Some(near)
    }

    /// The eight corners: four on the ground, then four at the top.
    pub fn corners(&self) -> [Vec3; 8] {
        let rot = Quat::from_rotation_y(self.yaw);
        let (w, d, h) = (self.half.x, self.half.y, self.height);
        let mut out = [Vec3::ZERO; 8];
        for (i, (x, z)) in [(-w, -d), (w, -d), (w, d), (-w, d)].into_iter().enumerate() {
            out[i] = self.base + rot * Vec3::new(x, 0.0, z);
            out[i + 4] = self.base + rot * Vec3::new(x, h, z);
        }
        out
    }
}

/// Houses of the shown city, built with the world view (`populate`).
#[derive(Resource, Default, Debug)]
pub struct Houses(pub Vec<HouseBox>);

impl Houses {
    /// The house the ray meets first.
    pub fn pick(&self, ray: Ray3d) -> Option<u64> {
        self.0.iter().filter_map(|h| Some((h.hit(ray)?, h.building))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, b)| b)
    }

    pub fn of(&self, building: u64) -> Option<&HouseBox> {
        self.0.iter().find(|h| h.building == building)
    }
}

/// Everything that can be picked now: figures, cars and buses on the way,
/// parked cars.
#[allow(clippy::type_complexity)]
fn pickables(
    travellers: &Query<(&Traveller, &GlobalTransform, &InheritedVisibility)>,
    walkers: &Query<(&Walker, &GlobalTransform, &InheritedVisibility)>,
    parked: &Query<(&ParkedCar, &GlobalTransform, &InheritedVisibility)>,
    style: &WorldStyle,
) -> Vec<Pickable> {
    let s = &style.selection;
    let lift = |g: &GlobalTransform, h: f32| g.translation() + Vec3::Y * h;
    let mut out = Vec::new();
    for (t, g, v) in travellers {
        if v.get() {
            let car = t.mode == protocol::TravelMode::Car;
            let r = if t.mode == protocol::TravelMode::Walk { s.figure_m } else { s.car_m };
            out.push(Pickable { citizen: t.citizen, car, at: lift(g, r * 0.5), radius_m: r });
        }
    }
    for (w, g, v) in walkers {
        if v.get() {
            out.push(Pickable { citizen: w.citizen, car: false, at: lift(g, s.figure_m * 0.5), radius_m: s.figure_m });
        }
    }
    for (p, g, v) in parked {
        if v.get() {
            out.push(Pickable { citizen: p.owner, car: true, at: lift(g, s.car_m * 0.3), radius_m: s.car_m });
        }
    }
    out
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn input(
    mut sel: ResMut<Selection>,
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    hover: Res<HoverMap>,
    ui_nodes: Query<(), With<Node>>,
    windows: Query<&Window>,
    cams: Query<(&Camera, &GlobalTransform), With<CityCamera>>,
    travellers: Query<(&Traveller, &GlobalTransform, &InheritedVisibility)>,
    walkers: Query<(&Walker, &GlobalTransform, &InheritedVisibility)>,
    parked: Query<(&ParkedCar, &GlobalTransform, &InheritedVisibility)>,
    style: Option<Res<WorldStyle>>,
    houses: Option<Res<Houses>>,
    tools: (Option<Res<super::lots::LotTool>>, Option<Res<super::build_grid::BuildMode>>),
) {
    let busy = tools.0.is_some_and(|t| t.active) || tools.1.is_some_and(|b| b.on);
    if busy {
        if sel.any() {
            sel.clear();
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) && sel.any() {
        sel.clear();
        return;
    }
    let cursor = windows.iter().find_map(Window::cursor_position);
    let over_ui = hover.values().any(|hits| hits.keys().any(|e| ui_nodes.contains(*e)));
    if buttons.just_pressed(MouseButton::Left) {
        sel.press = cursor.filter(|_| !over_ui);
    }
    if !buttons.just_released(MouseButton::Left) {
        return;
    }
    let (Some(press), Some(cursor), Some(style)) = (sel.press.take(), cursor, style) else {
        return;
    };
    if press.distance(cursor) > style.selection.click_px {
        return; // the camera was dragged
    }
    let Some((camera, at)) = cams.iter().next() else {
        return;
    };
    let things = pickables(&travellers, &walkers, &parked, &style);
    // people and cars first: they stand in front of the houses
    if let Some(p) = pick(&things, camera, at, cursor, style.selection.slack_px) {
        info!(citizen = p.citizen, car = p.car, "citizen selected");
        sel.select(p.citizen, p.car);
        return;
    }
    let house = camera.viewport_to_world(at, cursor).ok().and_then(|ray| houses.as_ref()?.pick(ray));
    match house {
        Some(b) => {
            info!(building = b, "building selected");
            sel.select_building(b);
        }
        None if sel.any() => sel.clear(),
        None => {}
    }
}

/// The query that describes what is selected.
fn profile_query(sel: &Selection) -> Option<(&'static str, Value)> {
    match (sel.citizen, sel.building) {
        (Some(c), _) => Some(("citizen.profile", json!({"citizen": c}))),
        (None, Some(b)) => Some(("building.profile", json!({"building": b}))),
        (None, None) => None,
    }
}

/// Reads the profile once per game tick while something is selected.
fn read_profile(mut sel: ResMut<Selection>, link: Res<GameLink>) {
    let Some((method, params)) = profile_query(&sel) else {
        return;
    };
    let tick = link.session.tick().0;
    if sel.read_tick == Some(tick) {
        return;
    }
    sel.read_tick = Some(tick);
    match link.query(method, &params) {
        Ok(p) => {
            if sel.profile.as_ref() != Some(&p) {
                sel.profile = Some(p);
            }
        }
        Err(e) => {
            warn!(code = "E-UI-0044", method, params = %params, error = %e, "profile of the selection failed");
            sel.clear();
        }
    }
}

fn text_of(v: &Value) -> String {
    v.as_str().map(str::to_owned).unwrap_or_else(|| v.to_string())
}

/// A building of the profile. With an address the street and number
/// ("Kaloverstraße 12"; a workplace also names its trade: "Bäckerei,
/// Hafenweg 3"), else type and city ("Wohnhaus in Salin").
fn place(v: &Value, with_type: bool) -> Label {
    let building = TextArg::Key(v["name_key"].as_str().unwrap_or_default().to_string());
    let a = &v["address"];
    if a.is_object() {
        // the ending follows the kind of street: lane, street, main
        let class = a["class"].as_str().filter(|c| matches!(*c, "lane" | "main")).unwrap_or("street");
        let key = if with_type { format!("ui-citizen-work-address-{class}") } else { format!("ui-address-{class}") };
        let mut r = TextRef::key(&key)
            .arg("street", TextArg::Name(text_of(&a["street"])))
            .arg("number", TextArg::Name(text_of(&a["number"])));
        if with_type {
            r = r.arg("building", building);
        }
        return Label::Text(r);
    }
    Label::Text(
        TextRef::key("ui-citizen-place")
            .arg("building", building)
            .arg("city", TextArg::Name(v["city_name"].as_str().unwrap_or_default().to_string())),
    )
}

/// Texts of the panel: (id, label, colour).
pub fn panel_texts(sel: &Selection) -> Vec<(UiId, Label, ColorToken)> {
    let plain = ColorToken::TextPrimary;
    let empty = ColorToken::TextSecondary;
    let mut out = Vec::new();
    let following = if sel.follow { t("ui-citizen-following") } else { Label::Name(String::new()) };
    out.push((child("following"), following, ColorToken::AccentPrimary));
    let Some(p) = sel.profile.as_ref().filter(|_| sel.citizen.is_some()) else {
        out.push((child("name"), Label::Name(String::new()), plain));
        for (part, _) in LINES {
            out.push((child(part), Label::Name(String::new()), plain));
        }
        return out;
    };
    let name = format!("{} {}", p["given_name"].as_str().unwrap_or_default(), p["family_name"].as_str().unwrap_or_default());
    out.push((child("name"), Label::Name(name), plain));
    let class = p["class"].as_str().unwrap_or("poor");
    out.push((child("class"), t(&format!("ui-citizen-class-{class}")), plain));
    out.push((child("home"), place(&p["home"], false), plain));
    let work = if p["work"].is_null() { (t("ui-citizen-no-work"), empty) } else { (place(&p["work"], true), plain) };
    out.push((child("work"), work.0, work.1));
    let state = p["state"].as_str().unwrap_or("at_home");
    let now = if state == "travelling" {
        format!("ui-citizen-now-travelling-{}", p["travel_mode"].as_str().unwrap_or("walk"))
    } else {
        format!("ui-citizen-now-{}", state.replace('_', "-"))
    };
    out.push((child("now"), t(&now), plain));
    let car = if p["car"].is_null() { "ui-citizen-car-no" } else { "ui-citizen-car-yes" };
    out.push((child("car"), t(car), plain));
    // The game has no shipments and no brand loyalty yet: say so, never make values up.
    for part in ["parcels", "loyalty"] {
        if p[part].is_null() {
            out.push((child(part), t("ui-citizen-no-data"), empty));
        }
    }
    out
}

/// Whom the building panel lists: residents of a home, else the staff.
fn people_of(p: &Value) -> (&'static str, &[Value], u64) {
    let none: &[Value] = &[];
    let list = |k: &str| p[k].as_array().map_or(none, Vec::as_slice);
    if p["residents_max"].as_u64().unwrap_or(0) > 0 || !list("residents").is_empty() {
        ("ui-building-residents", list("residents"), p["residents_max"].as_u64().unwrap_or(0))
    } else {
        ("ui-building-workers", list("workers"), p["jobs"].as_u64().unwrap_or(0))
    }
}

/// Texts of the building panel: (id, label, colour). The names themselves
/// are buttons (`fill_people`); `more` counts those left out.
pub fn building_texts(sel: &Selection, shown: usize) -> Vec<(UiId, Label, ColorToken)> {
    let plain = ColorToken::TextPrimary;
    let quiet = ColorToken::TextSecondary;
    let blank = Label::Name(String::new());
    let Some(p) = sel.profile.as_ref().filter(|_| sel.building.is_some()) else {
        return ["name", "address", "count", "more"].iter().map(|part| (building_child(part), blank.clone(), plain)).collect();
    };
    let name = Label::Text(TextRef::key(p["name_key"].as_str().unwrap_or_default()));
    let address = if p["address"].is_object() {
        place(p, false)
    } else {
        Label::Text(TextRef::key("ui-building-no-address").arg("city", TextArg::Name(text_of(&p["city_name"]))))
    };
    let (key, people, max) = people_of(p);
    let count = Label::Text(
        TextRef::key(key)
            .arg("count", TextArg::Number(people.len() as i64))
            .arg("max", TextArg::Number(max as i64)),
    );
    let more = match people.len().saturating_sub(shown) {
        _ if people.is_empty() => t("ui-building-nobody"),
        0 => blank,
        n => Label::Text(TextRef::key("ui-building-more").arg("count", TextArg::Number(n as i64))),
    };
    vec![
        (building_child("name"), name, plain),
        (building_child("address"), address, plain),
        (building_child("count"), count, quiet),
        (building_child("more"), more, quiet),
    ]
}

/// Rebuilds the names of the building panel when the people change.
fn fill_people(
    sel: Res<Selection>,
    style: Res<WorldStyle>,
    list: Query<Entity, With<PeopleList>>,
    mut shown: Local<Vec<(u64, String)>>,
    mut commands: Commands,
) {
    if !sel.is_changed() {
        return;
    }
    let people: Vec<(u64, String)> = sel
        .profile
        .as_ref()
        .filter(|_| sel.building.is_some())
        .map(|p| {
            people_of(p)
                .1
                .iter()
                .take(style.selection.people_shown)
                .map(|c| {
                    let name = format!("{} {}", text_of(&c["given_name"]), text_of(&c["family_name"]));
                    (c["citizen"].as_u64().unwrap_or(0), name)
                })
                .collect()
        })
        .unwrap_or_default();
    if *shown == people {
        return;
    }
    let Ok(list) = list.single() else { return };
    commands.entity(list).despawn_related::<Children>().with_children(|l| {
        for (i, (citizen, name)) in people.iter().enumerate() {
            l.spawn(button(
                building_child(&format!("person_{i}")),
                ButtonVariant::Subtle,
                Label::Name(name.clone()),
                Intent::Client { name: PICK.into(), args: json!({"citizen": citizen}) },
            ))
            .entry::<Node>()
            .and_modify(|mut n| {
                n.width = Val::Percent(50.0);
                n.justify_content = JustifyContent::FlexStart;
            });
        }
    });
    *shown = people;
}

fn fill_panel(
    sel: Res<Selection>,
    style: Option<Res<WorldStyle>>,
    mut texts: Query<(&UiElement, &mut UiText)>,
    mut nodes: Query<(&UiElement, &mut Node)>,
) {
    if !sel.is_changed() {
        return;
    }
    let shown = style.map_or(0, |s| s.selection.people_shown);
    let mut now = panel_texts(&sel);
    now.extend(building_texts(&sel, shown));
    for (el, mut text) in &mut texts {
        let Some(id) = el.id.as_ref() else { continue };
        if let Some((_, label, colour)) = now.iter().find(|(i, _, _)| i == id) {
            if text.label != *label {
                text.label = label.clone();
            }
            if text.color != *colour {
                text.color = *colour;
            }
        }
    }
    let shows = |on: bool| if on { Display::Flex } else { Display::None };
    let panels = [(ui_id(PANEL), shows(sel.citizen.is_some())), (ui_id(BUILDING_PANEL), shows(sel.building.is_some()))];
    for (el, mut node) in &mut nodes {
        let Some(id) = el.id.as_ref() else { continue };
        if let Some((_, display)) = panels.iter().find(|(p, _)| p == id)
            && node.display != *display
        {
            node.display = *display;
        }
    }
}

/// The entity that shows the selected citizen now: the figure while it is
/// seen, else the vehicle they travel in, else their parked car when the
/// car was picked. `None` while they are inside a building.
pub fn shown_entity(world_sel: &Selection, travellers: &Travellers, parked: Option<&ParkedCars>, seen: impl Fn(Entity) -> bool) -> Option<Entity> {
    let citizen = world_sel.citizen?;
    if let Some(&e) = travellers.walkers.get(&citizen).filter(|e| seen(**e)) {
        return Some(e);
    }
    if let Some(&e) = travellers.by_citizen.get(&citizen).filter(|e| seen(**e)) {
        return Some(e);
    }
    if world_sel.by_car || world_sel.follow {
        return parked.and_then(|p| p.entity_of_owner(citizen));
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn follow(
    mut sel: ResMut<Selection>,
    travellers: Option<Res<Travellers>>,
    parked: Option<Res<ParkedCars>>,
    visible: Query<&Visibility>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    hover: Option<Res<HoverMap>>,
    ui_nodes: Query<(), With<Node>>,
    mut cams: Query<(Entity, &mut CityCamera, Option<&Following>)>,
    style: Option<Res<WorldStyle>>,
    mut commands: Commands,
    mut ours: Local<bool>,
) {
    if !sel.follow {
        // following ended with the selection (Esc, another pick, the button)
        if std::mem::take(&mut *ours)
            && let Ok((cam_entity, _, Some(_))) = cams.single()
        {
            commands.entity(cam_entity).remove::<Following>();
        }
        return;
    }
    let Ok((cam_entity, mut cam, following)) = cams.single_mut() else {
        return;
    };
    let over_ui = hover.is_some_and(|h| h.values().any(|hits| hits.keys().any(|e| ui_nodes.contains(*e))));
    let manual = keys.get_pressed().any(|k| *k != KeyCode::Escape) || (!over_ui && buttons.get_pressed().next().is_some());
    if manual {
        sel.follow = false;
        *ours = false;
        commands.entity(cam_entity).remove::<Following>();
        return;
    }
    let Some(travellers) = travellers else { return };
    let seen = |e: Entity| visible.get(e).is_ok_and(|v| *v != Visibility::Hidden);
    let Some(target) = shown_entity(&sel, &travellers, parked.as_deref(), seen) else {
        return; // inside a building: the camera waits at the door
    };
    if following.map(|f| f.0) != Some(target) {
        if following.is_none()
            && let Some(style) = style
        {
            cam.distance_m = cam.distance_m.min(style.selection.follow_distance_m);
            cam.pitch_deg = cam.pitch_deg.max(style.selection.follow_pitch_deg);
        }
        commands.entity(cam_entity).insert(Following(target));
        *ours = true;
    }
}

fn configure_gizmos(mut store: ResMut<GizmoConfigStore>, style: Option<Res<WorldStyle>>) {
    let (config, _) = store.config_mut::<SelectGizmos>();
    if let Some(style) = style {
        config.line.width = style.selection.line_px;
    }
    config.depth_bias = -1.0;
}

#[allow(clippy::too_many_arguments)]
fn draw(
    sel: Res<Selection>,
    travellers: Option<Res<Travellers>>,
    parked: Option<Res<ParkedCars>>,
    things: Query<(&GlobalTransform, &Visibility, Has<ParkedCar>, Option<&Traveller>)>,
    theme: Res<Theme>,
    style: Res<WorldStyle>,
    time: Res<Time>,
    houses: Option<Res<Houses>>,
    mut gizmos: Gizmos<SelectGizmos>,
) {
    let accent = color(theme.tokens.color(ColorToken::AccentPrimary));
    let s = &style.selection;
    if let Some(house) = sel.building.zip(houses.as_ref()).and_then(|(b, h)| h.of(b)) {
        outline(&mut gizmos, house, s, accent);
        return;
    }
    let Some(travellers) = travellers else { return };
    let seen = |e: Entity| things.get(e).is_ok_and(|(_, v, _, _)| *v != Visibility::Hidden);
    let Some(target) = shown_entity(&sel, &travellers, parked.as_deref(), seen) else {
        return;
    };
    let Ok((g, _, is_parked, traveller)) = things.get(target) else {
        return;
    };
    let vehicle = is_parked || traveller.is_some_and(|t| t.mode != protocol::TravelMode::Walk);
    let r = if vehicle { s.car_m } else { s.figure_m };
    let p = g.translation() + Vec3::Y * s.lift_m;
    let flat = Quat::from_rotation_arc(Vec3::Z, Vec3::Y);
    // a ring that breathes slowly, and a still one inside it
    let pulse = 1.0 + 0.12 * (time.elapsed_secs() * std::f32::consts::TAU / s.pulse_s).sin();
    gizmos.circle(Isometry3d::new(p, flat), r * pulse, accent);
    gizmos.circle(Isometry3d::new(p, flat), r * 0.8, accent);
    // a pin above the head or the roof
    let top = g.translation() + Vec3::Y * if vehicle { s.pin_over_car_m } else { s.pin_over_figure_m };
    pin(&mut gizmos, top, s.pin_m, accent);
}

/// An arrow pointing down at `top`.
fn pin(gizmos: &mut Gizmos<SelectGizmos>, top: Vec3, size: f32, accent: Color) {
    gizmos.line(top, top + Vec3::Y * size, accent);
    gizmos.line(top, top + Vec3::new(size * 0.4, size * 0.5, 0.0), accent);
    gizmos.line(top, top + Vec3::new(-size * 0.4, size * 0.5, 0.0), accent);
}

/// The edges of a selected house and a pin over its roof.
fn outline(gizmos: &mut Gizmos<SelectGizmos>, house: &HouseBox, s: &super::style::SelectionStyle, accent: Color) {
    let c = house.corners();
    let lift = Vec3::Y * s.lift_m;
    for i in 0..4 {
        let j = (i + 1) % 4;
        gizmos.line(c[i] + lift, c[j] + lift, accent);
        gizmos.line(c[i + 4], c[j + 4], accent);
        gizmos.line(c[i] + lift, c[i + 4], accent);
    }
    let top = house.base + Vec3::Y * (house.height + s.pin_m);
    pin(gizmos, top, s.pin_m * 2.0, accent);
}

/// Selects a citizen for the test interface (`world.select`): by citizen
/// or by car, optionally following. Answers the selection and the profile.
pub fn select(world: &mut World, citizen: Option<u64>, car: Option<u64>, building: Option<u64>, follow: Option<bool>) -> Result<Value, String> {
    let link = world.get_resource::<GameLink>().ok_or("world.select needs the world view")?;
    if let (None, None, Some(b)) = (citizen, car, building) {
        let profile = link.query("building.profile", &json!({"building": b}))?;
        let tick = link.session.tick().0;
        let at = world.get_resource::<Houses>().and_then(|h| h.of(b)).map(|h| [h.base.x, h.base.z]);
        let mut sel = world.resource_mut::<Selection>();
        sel.select_building(b);
        sel.profile = Some(profile.clone());
        sel.read_tick = Some(tick);
        // `at`: scene x, z of the outlined house, to look at it (`camera.set`)
        return Ok(json!({"building": b, "outlined": at.is_some(), "at": at, "profile": profile}));
    }
    let (citizen, by_car) = match (citizen, car) {
        (Some(c), _) => (c, false),
        (None, Some(car)) => {
            let cars = link.query("city.cars", &json!({"city": link.city}))?;
            let owner = cars["cars"]
                .as_array()
                .into_iter()
                .flatten()
                .find(|c| c["car"].as_u64() == Some(car))
                .and_then(|c| c["owner"].as_u64())
                .ok_or_else(|| format!("no car {car} in the shown city"))?;
            (owner, true)
        }
        (None, None) => {
            world.resource_mut::<Selection>().clear();
            return Ok(json!({"citizen": null, "building": null}));
        }
    };
    let profile = link.query("citizen.profile", &json!({"citizen": citizen}))?;
    let tick = link.session.tick().0;
    let mut sel = world.resource_mut::<Selection>();
    sel.select(citizen, by_car);
    sel.profile = Some(profile.clone());
    sel.read_tick = Some(tick);
    if let Some(f) = follow {
        sel.follow = f;
    }
    Ok(json!({"citizen": citizen, "by_car": by_car, "follow": sel.follow, "profile": profile}))
}

/// State for `world.stats`: who is selected, whether the camera follows
/// and whether a marker is drawn.
pub fn stats(world: &mut World) -> Value {
    let Some(sel) = world.get_resource::<Selection>() else {
        return Value::Null;
    };
    let (citizen, building, by_car, follow) = (sel.citizen, sel.building, sel.by_car, sel.follow);
    let w: &World = world;
    let houses = w.get_resource::<Houses>().map_or(0, |h| h.0.len());
    let outlined = building.is_some_and(|b| w.get_resource::<Houses>().is_some_and(|h| h.of(b).is_some()));
    let marked = w.get_resource::<Travellers>().and_then(|t| {
        shown_entity(sel, t, w.get_resource::<ParkedCars>(), |e| w.get::<Visibility>(e).is_some_and(|v| *v != Visibility::Hidden))
    });
    let following = {
        let mut q = world.query::<&Following>();
        q.iter(world).next().map(|f| f.0)
    };
    json!({
        "citizen": citizen,
        "building": building,
        "building_outlined": outlined,
        "houses": houses,
        "by_car": by_car,
        "follow": follow,
        "marked": marked.is_some(),
        "camera_on_marked": marked.is_some() && following == marked,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_valid() {
        for s in [PANEL, FOLLOW_BUTTON, FOLLOW, PICK, BUILDING_PANEL] {
            assert!(UiId::new(s).is_ok(), "{s}");
        }
        for (part, _) in LINES {
            let _ = child(part);
        }
        let _ = child("close");
        for part in ["name", "address", "count", "more", "close", "person_0"] {
            let _ = building_child(part);
        }
    }

    #[test]
    fn panel_shows_profile_and_leaves_missing_data_empty() {
        let sel = Selection {
            citizen: Some(4),
            follow: true,
            profile: Some(json!({
                "given_name": "Mira", "family_name": "Kalover", "class": "middle",
                "home": {"name_key": "building-home-house-mid-name", "city_name": "Torva"},
                "work": null, "state": "travelling", "travel_mode": "car", "car": 2,
                "parcels": null, "loyalty": null,
            })),
            ..default()
        };
        let texts = panel_texts(&sel);
        let find = |part: &str| texts.iter().find(|(i, _, _)| *i == child(part)).unwrap().clone();
        assert_eq!(find("name").1, Label::Name("Mira Kalover".into()));
        assert_eq!(find("class").1.key(), Some("ui-citizen-class-middle"));
        assert_eq!(find("work").1.key(), Some("ui-citizen-no-work"));
        assert_eq!(find("now").1.key(), Some("ui-citizen-now-travelling-car"));
        assert_eq!(find("car").1.key(), Some("ui-citizen-car-yes"));
        assert_eq!(find("parcels").1.key(), Some("ui-citizen-no-data"));
        assert_eq!(find("loyalty").2, ColorToken::TextSecondary);
        assert_eq!(find("following").1.key(), Some("ui-citizen-following"));
        let Label::Text(home) = find("home").1 else { panic!() };
        assert_eq!(home.key, "ui-citizen-place");
        assert_eq!(home.args[0].1, TextArg::Key("building-home-house-mid-name".into()));
        assert_eq!(home.args[1].1, TextArg::Name("Torva".into()));
    }

    #[test]
    fn addresses_name_street_and_number_and_the_building_lists_its_people() {
        let address = json!({"street": "Kalover", "class": "lane", "number": 12});
        let sel = Selection {
            citizen: Some(4),
            profile: Some(json!({
                "given_name": "Mira", "family_name": "Kalover", "class": "middle",
                "home": {"name_key": "building-home", "city_name": "Torva", "address": address},
                "work": {"name_key": "building-bakery", "city_name": "Torva", "address": address},
                "state": "at_home", "car": null, "parcels": null, "loyalty": null,
            })),
            ..default()
        };
        let texts = panel_texts(&sel);
        let find = |part: &str| texts.iter().find(|(i, _, _)| *i == child(part)).unwrap().1.clone();
        let Label::Text(home) = find("home") else { panic!() };
        assert_eq!(home.key, "ui-address-lane");
        assert!(home.args.contains(&("street".into(), TextArg::Name("Kalover".into()))));
        assert!(home.args.contains(&("number".into(), TextArg::Name("12".into()))));
        let Label::Text(work) = find("work") else { panic!() };
        assert_eq!(work.key, "ui-citizen-work-address-lane");
        assert!(work.args.contains(&("building".into(), TextArg::Key("building-bakery".into()))));

        let person = |c: u64| json!({"citizen": c, "given_name": "A", "family_name": "B", "class": "poor"});
        let mut sel = Selection::default();
        sel.select_building(3);
        sel.profile = Some(json!({
            "name_key": "building-home", "city_name": "Torva", "address": address,
            "residents_max": 4, "jobs": 0, "residents": [person(1), person(2), person(5)], "workers": [],
        }));
        let texts = building_texts(&sel, 2);
        let find = |part: &str| texts.iter().find(|(i, _, _)| *i == building_child(part)).unwrap().1.clone();
        let Label::Text(count) = find("count") else { panic!() };
        assert_eq!(count.key, "ui-building-residents");
        assert_eq!(count.args, vec![("count".into(), TextArg::Number(3)), ("max".into(), TextArg::Number(4))]);
        let Label::Text(more) = find("more") else { panic!() };
        assert_eq!(more.args, vec![("count".into(), TextArg::Number(1))]);
        assert_eq!(find("address").key(), Some("ui-address-lane"));
        // a citizen and a building are never selected together
        sel.select(1, false);
        assert_eq!((sel.citizen, sel.building), (Some(1), None));
    }

    #[test]
    fn a_ray_picks_the_nearest_house_it_meets() {
        let near = HouseBox { building: 1, base: Vec3::new(0.0, 0.0, 0.0), half: Vec2::new(5.0, 4.0), yaw: 0.6, height: 9.0 };
        let far = HouseBox { building: 2, base: Vec3::new(0.0, 0.0, -30.0), half: Vec2::new(5.0, 4.0), yaw: 0.0, height: 14.0 };
        let houses = Houses(vec![far, near]);
        let ray = |o: Vec3, to: Vec3| Ray3d::new(o, Dir3::new(to - o).unwrap());
        // from the front, through both: the near one
        assert_eq!(houses.pick(ray(Vec3::new(0.0, 5.0, 40.0), Vec3::new(0.0, 5.0, -40.0))), Some(1));
        // above the near roof, onto the far wall
        assert_eq!(houses.pick(ray(Vec3::new(0.0, 10.0, 40.0), Vec3::new(0.0, 10.0, -40.0))), Some(2));
        // beside both
        assert_eq!(houses.pick(ray(Vec3::new(20.0, 5.0, 40.0), Vec3::new(20.0, 5.0, -40.0))), None);
        // the turned box: a corner sticks out where the unturned one would not
        let c = near.corners()[0];
        assert!(c.y.abs() < 1e-4 && (near.corners()[4].y - 9.0).abs() < 1e-4, "{:?}", near.corners());
        let corner = Vec3::new(c.x, 1.0, c.z) * 0.98;
        assert_eq!(houses.pick(ray(corner + Vec3::Y * 50.0, corner)), Some(1));
    }

    #[test]
    fn every_state_has_a_text_key() {
        let ftl = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../locales/de/ui.ftl")).unwrap();
        for state in ["at_home", "at_work", "at_shop"] {
            let key = format!("ui-citizen-now-{}", state.replace('_', "-"));
            assert!(ftl.contains(&format!("{key} =")), "{key}");
        }
        for mode in ["walk", "bus", "car"] {
            let key = format!("ui-citizen-now-travelling-{mode}");
            assert!(ftl.contains(&format!("{key} =")), "{key}");
        }
        for class in ["poor", "middle", "wealthy"] {
            let key = format!("ui-citizen-class-{class}");
            assert!(ftl.contains(&format!("{key} =")), "{key}");
        }
        for road in ["lane", "street", "main"] {
            for key in [format!("ui-address-{road}"), format!("ui-citizen-work-address-{road}")] {
                assert!(ftl.contains(&format!("{key} =")), "{key}");
            }
        }
    }

    #[test]
    fn picks_the_thing_under_the_cursor_and_nothing_beside_it() {
        let mut world = World::new();
        let at = GlobalTransform::from(Transform::from_xyz(0.0, 50.0, 50.0).looking_at(Vec3::ZERO, Vec3::Y));
        let mut camera = Camera::default();
        camera.computed.target_info = Some(bevy::camera::RenderTargetInfo {
            physical_size: UVec2::new(800, 600),
            scale_factor: 1.0,
        });
        let mut proj = PerspectiveProjection::default();
        bevy::camera::CameraProjection::update(&mut proj, 800.0, 600.0);
        camera.computed.clip_from_view = bevy::camera::CameraProjection::get_clip_from_view(&proj);
        let _ = &mut world;
        let figure = Pickable { citizen: 7, car: false, at: Vec3::new(0.0, 0.9, 0.0), radius_m: 1.0 };
        let car = Pickable { citizen: 9, car: true, at: Vec3::new(10.0, 0.6, 0.0), radius_m: 2.5 };
        let on = camera.world_to_viewport(&at, figure.at).unwrap();
        assert_eq!(pick(&[figure, car], &camera, &at, on, 6.0).map(|p| p.citizen), Some(7));
        let on_car = camera.world_to_viewport(&at, car.at).unwrap();
        assert_eq!(pick(&[figure, car], &camera, &at, on_car + Vec2::new(3.0, 0.0), 6.0).map(|p| p.citizen), Some(9));
        assert_eq!(pick(&[figure, car], &camera, &at, Vec2::new(5.0, 5.0), 6.0), None);
    }
}
