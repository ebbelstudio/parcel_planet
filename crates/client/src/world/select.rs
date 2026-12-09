//! Selecting a citizen or a car in the world (Keith 09.12.2026): a click on
//! a figure or a car marks it with a ring on the ground and opens the
//! citizen panel on the right (name, class, home, work, what they do now,
//! parcels and loyalty). "Follow" keeps the camera on them, also when they
//! change from foot to car and back; any manual camera move ends it. A car
//! stands for its owner. Esc, the panel's close button or a click on empty
//! ground clears the selection. The game is only read (`citizen.profile`).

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
pub const COMMANDS: [&str; 1] = [FOLLOW];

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

/// Gizmos of the selection ring, drawn with their own line width.
#[derive(Default, Reflect, GizmoConfigGroup)]
struct SelectGizmos;

/// The selected citizen.
#[derive(Resource, Default, Debug)]
pub struct Selection {
    pub citizen: Option<u64>,
    /// Picked by the car: the parked car is marked too.
    pub by_car: bool,
    /// The camera keeps the citizen in view.
    pub follow: bool,
    /// Last answer of `citizen.profile`.
    pub profile: Option<Value>,
    /// Game tick of that answer.
    read_tick: Option<u64>,
    /// Where the left button went down (a click, not a drag, selects).
    press: Option<Vec2>,
}

impl Selection {
    pub fn select(&mut self, citizen: u64, by_car: bool) {
        if self.citizen != Some(citizen) {
            self.follow = false;
            self.profile = None;
            self.read_tick = None;
        }
        self.citizen = Some(citizen);
        self.by_car = by_car;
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

fn spawn_panel(mut commands: Commands, theme: Res<Theme>) {
    let tk = &theme.tokens;
    let edge = f32::from(tk.space(ui_kit::tokens::Space::S3));
    // Where the lot panel opens: below the ranking, above the minimap.
    let top = edge + f32::from(tk.hud.badge) * 1.75;
    let width = f32::from(tk.size.panel_min_width) * 2.0;
    commands
        .spawn(panel(ui_id(PANEL), t("ui-citizen-title"), PanelAnchor::TopRight { right: edge, top }))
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
    let close = child("close");
    for UiActivatedMsg(a) in activated.read() {
        if a.id == close {
            sel.clear();
            continue;
        }
        if matches!(&a.intent, Intent::Client { name, .. } if name == FOLLOW) && sel.citizen.is_some() {
            sel.follow = !sel.follow;
            info!(citizen = ?sel.citizen, follow = sel.follow, "follow citizen");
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
    tools: (Option<Res<super::lots::LotTool>>, Option<Res<super::build_grid::BuildMode>>),
) {
    let busy = tools.0.is_some_and(|t| t.active) || tools.1.is_some_and(|b| b.on);
    if busy {
        if sel.citizen.is_some() {
            sel.clear();
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape) && sel.citizen.is_some() {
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
    match pick(&things, camera, at, cursor, style.selection.slack_px) {
        Some(p) => {
            info!(citizen = p.citizen, car = p.car, "citizen selected");
            sel.select(p.citizen, p.car);
        }
        None if sel.citizen.is_some() => sel.clear(),
        None => {}
    }
}

/// Reads the profile once per game tick while someone is selected.
fn read_profile(mut sel: ResMut<Selection>, link: Res<GameLink>) {
    let Some(citizen) = sel.citizen else {
        return;
    };
    let tick = link.session.tick().0;
    if sel.read_tick == Some(tick) {
        return;
    }
    sel.read_tick = Some(tick);
    match link.query("citizen.profile", &json!({"citizen": citizen})) {
        Ok(p) => {
            if sel.profile.as_ref() != Some(&p) {
                sel.profile = Some(p);
            }
        }
        Err(e) => {
            warn!(code = "E-UI-0044", citizen, error = %e, "citizen profile failed");
            sel.clear();
        }
    }
}

/// A building of the profile: "Wohnhaus in Kalover".
fn place(v: &Value) -> Label {
    Label::Text(
        TextRef::key("ui-citizen-place")
            .arg("building", TextArg::Key(v["name_key"].as_str().unwrap_or_default().to_string()))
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
    let Some(p) = sel.profile.as_ref() else {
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
    out.push((child("home"), place(&p["home"]), plain));
    let work = if p["work"].is_null() { (t("ui-citizen-no-work"), empty) } else { (place(&p["work"]), plain) };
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

fn fill_panel(sel: Res<Selection>, mut texts: Query<(&UiElement, &mut UiText)>, mut nodes: Query<(&UiElement, &mut Node)>) {
    if !sel.is_changed() {
        return;
    }
    let now = panel_texts(&sel);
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
    let panel = ui_id(PANEL);
    let display = if sel.citizen.is_some() { Display::Flex } else { Display::None };
    for (el, mut node) in &mut nodes {
        if el.id.as_ref() == Some(&panel) && node.display != display {
            node.display = display;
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
) {
    if !sel.follow {
        return;
    }
    let Ok((cam_entity, mut cam, following)) = cams.single_mut() else {
        return;
    };
    let over_ui = hover.is_some_and(|h| h.values().any(|hits| hits.keys().any(|e| ui_nodes.contains(*e))));
    let manual = keys.get_pressed().any(|k| *k != KeyCode::Escape) || (!over_ui && buttons.get_pressed().next().is_some());
    if manual {
        sel.follow = false;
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
        }
        commands.entity(cam_entity).insert(Following(target));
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
    mut gizmos: Gizmos<SelectGizmos>,
) {
    let Some(travellers) = travellers else { return };
    let seen = |e: Entity| things.get(e).is_ok_and(|(_, v, _, _)| *v != Visibility::Hidden);
    let Some(target) = shown_entity(&sel, &travellers, parked.as_deref(), seen) else {
        return;
    };
    let Ok((g, _, is_parked, traveller)) = things.get(target) else {
        return;
    };
    let s = &style.selection;
    let vehicle = is_parked || traveller.is_some_and(|t| t.mode != protocol::TravelMode::Walk);
    let r = if vehicle { s.car_m } else { s.figure_m };
    let accent = color(theme.tokens.color(ColorToken::AccentPrimary));
    let p = g.translation() + Vec3::Y * s.lift_m;
    let flat = Quat::from_rotation_arc(Vec3::Z, Vec3::Y);
    // a ring that breathes slowly, and a still one inside it
    let pulse = 1.0 + 0.12 * (time.elapsed_secs() * std::f32::consts::TAU / s.pulse_s).sin();
    gizmos.circle(Isometry3d::new(p, flat), r * pulse, accent);
    gizmos.circle(Isometry3d::new(p, flat), r * 0.8, accent);
    // a pin above the head or the roof
    let top = g.translation() + Vec3::Y * if vehicle { s.pin_over_car_m } else { s.pin_over_figure_m };
    gizmos.line(top, top + Vec3::Y * s.pin_m, accent);
    gizmos.line(top, top + Vec3::new(s.pin_m * 0.4, s.pin_m * 0.5, 0.0), accent);
    gizmos.line(top, top + Vec3::new(-s.pin_m * 0.4, s.pin_m * 0.5, 0.0), accent);
}

/// Selects a citizen for the test interface (`world.select`): by citizen
/// or by car, optionally following. Answers the selection and the profile.
pub fn select(world: &mut World, citizen: Option<u64>, car: Option<u64>, follow: Option<bool>) -> Result<Value, String> {
    let link = world.get_resource::<GameLink>().ok_or("world.select needs the world view")?;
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
            return Ok(json!({"citizen": null}));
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
    let (citizen, by_car, follow) = (sel.citizen, sel.by_car, sel.follow);
    let w: &World = world;
    let marked = w.get_resource::<Travellers>().and_then(|t| {
        shown_entity(sel, t, w.get_resource::<ParkedCars>(), |e| w.get::<Visibility>(e).is_some_and(|v| *v != Visibility::Hidden))
    });
    let following = {
        let mut q = world.query::<&Following>();
        q.iter(world).next().map(|f| f.0)
    };
    json!({
        "citizen": citizen,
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
        for s in [PANEL, FOLLOW_BUTTON, FOLLOW] {
            assert!(UiId::new(s).is_ok(), "{s}");
        }
        for (part, _) in LINES {
            let _ = child(part);
        }
        let _ = child("close");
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
