//! Animation gallery (`--view figures`, spec `docs/specs/animation.md`,
//! "Abnahme"): figures in rows, one column per clip, each clip held at a fixed
//! point so screenshots repeat. Space lets the clips run.
//!
//! `--crowd N` instead puts N walking figures (all models) on circles, for the
//! load test of the spec (2,000 figures at 60 frames per second); the frame
//! time is logged every few seconds and is in `perf.stats`.

use crate::world::anim::{self, Figure, FigureLibrary, Motion};
use crate::world::style::Palette;
use bevy::prelude::*;
use std::path::PathBuf;

/// Where each clip is held in the still gallery (share of its length).
const HOLD: f32 = 0.35;
/// Distance between figures in the grid.
const STEP_M: f32 = 1.6;
/// Figures shown, one per row: the Tripo figures of series pops/03.
const ROWS: [&str; 18] = [
    "chr_pop_woman_a", "chr_pop_woman_dress_a", "chr_pop_elder_f_a", "chr_pop_girl_a", "chr_pop_man_a", "chr_pop_man_cap_a",
    "chr_pop_man_coat_a", "chr_pop_man_suit_a", "chr_pop_man_track_a", "chr_pop_worker_a", "chr_pop_elder_m_a", "chr_pop_elder_m_b",
    "chr_pop_teen_a", "chr_pop_boy_a", "chr_pop_staff_f_a", "chr_pop_staff_f_b", "chr_pop_staff_m_a", "chr_pop_customs_a",
];

pub struct FigureGalleryPlugin {
    pub root: PathBuf,
    pub crowd: Option<u32>,
}

/// A walker of the crowd: radius and speed of its circle, start angle.
#[derive(Component)]
struct Circle {
    centre: Vec2,
    radius: f32,
    speed: f32,
    phase: f32,
}

#[derive(Resource, Default)]
struct Playing(bool);

/// Floor material of the gallery: a palette colour, so screenshots match the
/// look of the game.
#[derive(Resource)]
struct Floor(Handle<StandardMaterial>);

/// Palette colour of the floor.
const FLOOR_COLOR: &str = "concrete";

impl Plugin for FigureGalleryPlugin {
    fn build(&self, app: &mut App) {
        let palette = Palette::load(&self.root).unwrap_or_else(|err| {
            error!(system = "client", code = "E-CLIENT-0013", error = %err, "palette missing");
            Palette::default()
        });
        let floor = palette.get(FLOOR_COLOR);
        app.add_plugins(anim::FigurePlugin { root: self.root.clone() })
            .init_resource::<Playing>()
            .add_systems(PreStartup, move |mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>| {
                commands.insert_resource(Floor(materials.add(StandardMaterial { base_color: floor, perceptual_roughness: 0.9, ..default() })));
            });
        match self.crowd {
            None => {
                app.add_systems(Startup, setup)
                    .add_systems(Update, (toggle, advance).before(anim::spawn_figures));
            }
            Some(n) => {
                app.add_systems(Startup, move |commands: Commands, library: Option<Res<FigureLibrary>>, meshes: ResMut<Assets<Mesh>>, floor: Res<Floor>| {
                    setup_crowd(n, commands, library, meshes, floor)
                })
                .add_systems(Update, (walk_crowd.before(anim::spawn_figures), log_frames));
            }
        }
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, floor: Res<Floor>) {
    let cols = anim::CLIPS.len() as f32;
    let rows = ROWS.len() as f32;
    let centre = Vec3::new((cols - 1.0) * STEP_M / 2.0, 0.8, (rows - 1.0) * STEP_M / 2.0);
    commands.spawn((
        Camera3d::default(),
        Transform::from_translation(centre + Vec3::new(0.0, 6.0, 10.0)).looking_at(centre, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight { shadow_maps_enabled: true, illuminance: 9000.0, ..default() },
        Transform::from_xyz(4.0, 10.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(cols * STEP_M + 2.0, rows * STEP_M + 2.0))),
        MeshMaterial3d(floor.0.clone()),
        Transform::from_translation(Vec3::new(centre.x, 0.0, centre.z)),
    ));
    for (r, model) in ROWS.iter().enumerate() {
        for (c, clip) in anim::CLIPS.iter().enumerate() {
            commands.spawn((
                Name::new(format!("{model}/{clip}")),
                Figure { model: (*model).to_owned() },
                Motion { clip, time: 0.0 },
                Transform::from_xyz(c as f32 * STEP_M, 0.0, r as f32 * STEP_M),
                Visibility::default(),
            ));
        }
    }
}

fn toggle(keys: Res<ButtonInput<KeyCode>>, mut playing: ResMut<Playing>) {
    if keys.just_pressed(KeyCode::Space) {
        playing.0 = !playing.0;
    }
}

fn advance(time: Res<Time>, playing: Res<Playing>, library: Option<Res<FigureLibrary>>, mut figures: Query<&mut Motion>) {
    let Some(library) = library else { return };
    for mut m in &mut figures {
        let length = library.table.get(m.clip).map_or(1.0, |c| c.length_s);
        m.time = if playing.0 { time.elapsed_secs() } else { HOLD * length };
    }
}

fn setup_crowd(n: u32, mut commands: Commands, library: Option<Res<FigureLibrary>>, mut meshes: ResMut<Assets<Mesh>>, floor: Res<Floor>) {
    let Some(library) = library else { return };
    let models: Vec<String> = library.table.lift_m.keys().cloned().collect();
    if models.is_empty() {
        return;
    }
    // walkers on circles in a square field, about 4 m apart
    let side = (n as f32).sqrt().ceil().max(1.0);
    let extent = side * 4.0;
    let centre = Vec3::new(extent / 2.0, 0.0, extent / 2.0);
    commands.spawn((
        Camera3d::default(),
        // low at one edge, as a player looks down a street: figures near and far
        Transform::from_xyz(centre.x, 20.0, -15.0).looking_at(Vec3::new(centre.x, 0.0, extent * 0.4), Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight { shadow_maps_enabled: true, illuminance: 9000.0, ..default() },
        Transform::from_xyz(4.0, 10.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(extent + 8.0, extent + 8.0))),
        MeshMaterial3d(floor.0.clone()),
        Transform::from_translation(centre),
    ));
    for i in 0..n {
        let (x, z) = ((i as f32 % side) * 4.0 + 2.0, (i as f32 / side).floor() * 4.0 + 2.0);
        commands.spawn((
            Figure { model: models[i as usize % models.len()].clone() },
            Motion { clip: anim::WALK, time: 0.0 },
            Circle { centre: Vec2::new(x, z), radius: 1.2 + (i % 5) as f32 * 0.15, speed: 0.6 + (i % 7) as f32 * 0.08, phase: i as f32 * 0.7 },
            Transform::from_xyz(x, 0.0, z),
            Visibility::default(),
        ));
    }
    info!(system = "client", figures = n, models = models.len(), "crowd load test");
}

fn walk_crowd(time: Res<Time>, library: Option<Res<FigureLibrary>>, mut walkers: Query<(&Circle, &mut Transform, &mut Motion)>) {
    let Some(library) = library else { return };
    let t = time.elapsed_secs();
    for (c, mut tr, mut m) in &mut walkers {
        let walked = c.speed * t;
        let a = c.phase + walked / c.radius;
        tr.translation = Vec3::new(c.centre.x + c.radius * a.cos(), 0.0, c.centre.y + c.radius * a.sin());
        // facing along the circle (figures look along +Z)
        tr.rotation = Quat::from_rotation_y(-a);
        m.time = library.walk_time(anim::WALK, walked);
    }
}

fn log_frames(time: Res<Time>, bank: Res<anim::PoseBank>, levels: Query<&anim::FigureLod>, mut acc: Local<(f32, u32, f32)>) {
    let dt = time.delta_secs();
    acc.0 += dt;
    acc.1 += 1;
    acc.2 = acc.2.max(dt);
    if acc.0 >= 5.0 {
        let mean = acc.0 / acc.1 as f32 * 1000.0;
        let skinned = levels.iter().filter(|l| matches!(l, anim::FigureLod::Skinned { .. })).count();
        info!(
            system = "client",
            frame_ms_mean = mean,
            frame_ms_max = acc.2 * 1000.0,
            fps = 1000.0 / mean,
            skinned,
            posed = levels.iter().count() - skinned,
            poses_baked = bank.baked(),
            "crowd frame times"
        );
        *acc = (0.0, 0, 0.0);
    }
}

