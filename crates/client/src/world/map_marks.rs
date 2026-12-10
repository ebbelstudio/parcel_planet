//! Names and borders on the planet (`docs/specs/zoomstufen-und-kamera.md`):
//! from the region band on, the cities carry their names, the borders of
//! the countries lie as lines over the land, and further out the countries
//! are named. The names are UI texts that follow their place on the
//! sphere; places behind the planet's edge are hidden.

use bevy::gizmos::config::GizmoLineConfig;
use bevy::gizmos::retained::Gizmo;
use bevy::math::DVec3;
use bevy::prelude::*;
use serde_json::{Value, json};
use ui_kit::tokens::{ColorToken, FontSize, FontWeight};
use ui_kit::widgets::UiText;
use ui_kit::widgets::build::named_text;
use ui_kit::{Label, ui_id};

use super::camera::CityCamera;
use super::globe_view::{Planet, PlanetGround};
use super::minimap::Minimap;
use super::style::{MarkStyle, Palette, WorldStyle};
use super::{GameLink, KeepOnRestart};

/// What a name stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    City { capital: bool },
    Country,
}

/// A name over a place: the scene point it follows.
#[derive(Component)]
pub struct MapLabel {
    kind: Kind,
    at: Vec3,
}

/// The border lines.
#[derive(Component)]
pub struct BorderLines;

/// What the marks were built for; they are rebuilt when the game changes.
#[derive(Resource, PartialEq, Clone, Copy)]
pub struct MapMarks {
    key: (u64, usize, usize, usize),
    root: Entity,
}

/// Whether a name of this kind shows at a camera distance.
pub fn shown(kind: Kind, distance: f32, s: &MarkStyle) -> bool {
    match kind {
        Kind::City { capital } => distance >= s.names_from_m && (capital || distance < s.capitals_only_from_m),
        Kind::Country => distance >= s.country_names_from_m,
    }
}

/// Whether a point on the sphere lies on the camera's side of the planet's
/// edge, with `margin` (0 to 1) kept clear of the edge itself.
pub fn before_the_edge(point_from_centre: DVec3, eye_from_centre: DVec3, radius: f64, margin: f64) -> bool {
    let e = eye_from_centre.length();
    if e <= radius {
        return true;
    }
    // the horizon lies where the angle to the eye is acos(R / e)
    let cos = point_from_centre.normalize_or_zero().dot(eye_from_centre / e);
    cos > (radius / e) + margin * (1.0 - radius / e)
}

/// Minimap scene axes (unit vector) to the scene direction of the planet view.
fn scene_dir(planet: &Planet, d: Vec3) -> (DVec3, DVec3) {
    let pd = DVec3::new(f64::from(d.x), -f64::from(d.z), f64::from(d.y)).normalize_or_zero();
    (planet.to_scene * pd, pd)
}

/// Builds names and borders once the planet and the globe of the minimap
/// are there, and again when the game changed.
pub fn build(world: &mut World) {
    let (Some(planet), Some(ground), Some(map), Some(link)) =
        (world.get_resource::<Planet>().copied(), world.get_resource::<PlanetGround>(), world.get_resource::<Minimap>(), world.get_resource::<GameLink>())
    else {
        return;
    };
    let globe = &map.globe;
    let key = (link.city, globe.cities.len(), globe.countries.len(), globe.borders.len());
    let old = world.get_resource::<MapMarks>().copied();
    if globe.cities.is_empty() || old.is_some_and(|m| m.key == key && world.get_entity(m.root).is_ok()) {
        return;
    }
    let style = world.resource::<WorldStyle>().globe.marks.clone();
    let palette = world.resource::<Palette>().clone();
    let place = |d: Vec3, lift: f32| -> Vec3 {
        let (dir, pd) = scene_dir(&planet, d);
        planet.point(dir, f64::from(ground.height(pd).max(0.0) + lift)).as_vec3()
    };
    let cities: Vec<(String, String, Kind, Vec3)> = globe
        .cities
        .iter()
        .map(|c| (format!("world.label.city_{}", c.id), c.name.clone(), Kind::City { capital: c.capital }, place(c.dir, style.label_lift_m)))
        .collect();
    let countries: Vec<(String, String, Kind, Vec3)> = globe
        .countries
        .iter()
        .filter(|c| c.centre != Vec3::ZERO)
        .map(|c| (format!("world.label.country_{}", c.id), c.name.clone(), Kind::Country, place(c.centre, style.label_lift_m)))
        .collect();
    let lines: Vec<Vec<Vec3>> = globe.borders.iter().map(|line| line.iter().map(|&d| place(d, style.border_lift_m)).collect()).collect();

    if let Some(old) = old
        && let Ok(e) = world.get_entity_mut(old.root)
    {
        e.despawn();
    }
    let old_lines: Vec<Entity> = world.query_filtered::<Entity, With<BorderLines>>().iter(world).collect();
    for e in old_lines {
        world.entity_mut(e).despawn();
    }
    let shadow = TextShadow { offset: Vec2::splat(style.shadow_px), color: palette.get(&style.shadow_color).with_alpha(style.shadow_alpha) };
    let root = world
        .spawn((
            Node { position_type: PositionType::Absolute, width: Val::Percent(100.0), height: Val::Percent(100.0), ..default() },
            // below the HUD, and no hindrance to the pointer
            GlobalZIndex(-10),
            Pickable::IGNORE,
            KeepOnRestart,
            Name::new("map labels"),
        ))
        .with_children(|root| {
            for (id, name, kind, at) in cities.into_iter().chain(countries) {
                let (size, weight) = match kind {
                    Kind::Country => (FontSize::L, FontWeight::Bold),
                    Kind::City { capital: true } => (FontSize::M, FontWeight::Bold),
                    Kind::City { capital: false } => (FontSize::S, FontWeight::SemiBold),
                };
                root.spawn((
                    Node { position_type: PositionType::Absolute, width: Val::Px(0.0), height: Val::Px(0.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                    MapLabel { kind, at },
                    Visibility::Hidden,
                    Pickable::IGNORE,
                ))
                .with_children(|l| {
                    l.spawn((
                        named_text(ui_id(&id), UiText::new(Label::Name(name)).size(size).weight(weight).color(ColorToken::TextInverse)),
                        TextLayout::no_wrap(),
                        shadow,
                        Pickable::IGNORE,
                    ));
                });
            }
        })
        .id();
    if !lines.is_empty() {
        let mut asset = GizmoAsset::default();
        let color = palette.get(&style.border_color).with_alpha(style.border_alpha);
        for line in lines {
            asset.linestrip(line, color);
        }
        let handle = world.resource_mut::<Assets<GizmoAsset>>().add(asset);
        world.spawn((
            BorderLines,
            Gizmo { handle, line_config: GizmoLineConfig { width: style.border_px, ..default() }, depth_bias: style.border_depth_bias },
            Visibility::Hidden,
            Name::new("country borders"),
        ));
    }
    world.insert_resource(MapMarks { key, root });
}

/// Keeps the names over their places and shows what the camera distance calls for.
pub fn update(
    style: Res<WorldStyle>,
    planet: Option<Res<Planet>>,
    cams: Query<(&CityCamera, &Camera, &GlobalTransform)>,
    mut labels: Query<(&MapLabel, &mut Node, &mut Visibility), Without<BorderLines>>,
    mut borders: Query<&mut Visibility, With<BorderLines>>,
) {
    let (Some(planet), Ok((cam, camera, at))) = (planet, cams.single()) else {
        return;
    };
    let s = &style.globe.marks;
    let d = cam.distance_m;
    for mut v in &mut borders {
        v.set_if_neq(if d >= s.borders_from_m { Visibility::Inherited } else { Visibility::Hidden });
    }
    if d < s.names_from_m {
        for (_, _, mut v) in &mut labels {
            v.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let centre = planet.centre();
    let eye = at.translation().as_dvec3() - centre;
    for (label, mut node, mut v) in &mut labels {
        let on_screen = (shown(label.kind, d, s) && before_the_edge(label.at.as_dvec3() - centre, eye, planet.radius, f64::from(s.edge_margin)))
            .then(|| camera.world_to_viewport(at, label.at).ok())
            .flatten();
        match on_screen {
            Some(p) => {
                node.left = Val::Px(p.x);
                node.top = Val::Px(p.y);
                v.set_if_neq(Visibility::Inherited);
            }
            None => {
                v.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// State for the test interface (`world.stats` → `view.globe.marks`).
pub fn state(world: &mut World) -> Value {
    if world.get_resource::<MapMarks>().is_none() {
        return Value::Null;
    }
    let mut labels = world.query::<(&MapLabel, &Visibility)>();
    let count = |world: &World, labels: &mut QueryState<(&MapLabel, &Visibility)>, want: fn(Kind) -> bool| {
        let (mut all, mut seen) = (0, 0);
        for (l, v) in labels.iter(world).filter(|(l, _)| want(l.kind)) {
            let _ = l;
            all += 1;
            seen += usize::from(*v != Visibility::Hidden);
        }
        json!({"all": all, "shown": seen})
    };
    let cities = count(world, &mut labels, |k| matches!(k, Kind::City { .. }));
    let countries = count(world, &mut labels, |k| k == Kind::Country);
    let borders = world.query_filtered::<&Visibility, With<BorderLines>>().iter(world).any(|v| *v != Visibility::Hidden);
    json!({"city_names": cities, "country_names": countries, "borders": borders})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_by_distance_and_far_out_only_capitals_stay() {
        let s = WorldStyle::builtin().unwrap().globe.marks;
        let (town, capital) = (Kind::City { capital: false }, Kind::City { capital: true });
        assert!(!shown(town, 5_000.0, &s) && !shown(capital, 5_000.0, &s));
        assert!(shown(town, 15_000.0, &s) && !shown(Kind::Country, 15_000.0, &s));
        assert!(shown(Kind::Country, 60_000.0, &s));
        assert!(!shown(town, 500_000.0, &s) && shown(capital, 500_000.0, &s) && shown(Kind::Country, 500_000.0, &s));
    }

    #[test]
    fn places_behind_the_planets_edge_carry_no_name() {
        let r = 350_141.0;
        let eye = DVec3::new(0.0, r + 1_000_000.0, 0.0);
        // below the camera: seen; on the far side and at right angles: not
        assert!(before_the_edge(DVec3::Y * r, eye, r, 0.1));
        assert!(!before_the_edge(DVec3::NEG_Y * r, eye, r, 0.1));
        assert!(!before_the_edge(DVec3::X * r, eye, r, 0.1));
        // just inside the true edge (cos = R / e = 0.259) the margin still hides it
        let near_edge = DVec3::new((1.0f64 - 0.27 * 0.27).sqrt(), 0.27, 0.0) * r;
        assert!(before_the_edge(near_edge, eye, r, 0.0));
        assert!(!before_the_edge(near_edge, eye, r, 0.1));
        // a camera close to the ground sees what lies before it
        assert!(before_the_edge(DVec3::new(0.01, 1.0, 0.0) * r, DVec3::Y * (r + 500.0), r, 0.0));
    }
}
