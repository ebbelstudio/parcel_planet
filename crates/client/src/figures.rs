//! Animation gallery (`--view figures`, spec `docs/specs/animation.md`,
//! "Abnahme"): figures in rows, one column per clip, each clip held at a fixed
//! point so screenshots repeat. Space lets the clips run.

use crate::world::anim::{self, Figure, FigureLibrary, Motion};
use bevy::prelude::*;
use std::path::PathBuf;

/// Where each clip is held in the still gallery (share of its length).
const HOLD: f32 = 0.35;
/// Distance between figures in the grid.
const STEP_M: f32 = 1.6;
/// Figures shown, one per row: both sexes of every wealth class.
const ROWS: [&str; 6] = ["chr_poor_f_a", "chr_poor_m_b", "chr_mid_f_a", "chr_mid_m_c", "chr_rich_f_d", "chr_rich_m_e"];

pub struct FigureGalleryPlugin {
    pub root: PathBuf,
}

#[derive(Resource, Default)]
struct Playing(bool);

impl Plugin for FigureGalleryPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(anim::FigurePlugin { root: self.root.clone() })
            .init_resource::<Playing>()
            .add_systems(Startup, setup)
            .add_systems(Update, (toggle, advance).before(anim::spawn_figures));
    }
}

fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<StandardMaterial>>) {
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
        MeshMaterial3d(materials.add(StandardMaterial { base_color: Color::srgb(0.79, 0.76, 0.72), perceptual_roughness: 0.9, ..default() })),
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
