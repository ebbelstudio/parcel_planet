//! Skinned figures (spec `docs/specs/animation.md`, "Figuren"): every figure
//! model (`assets/models/chr/`) carries the same skeleton, and one shared file
//! holds every clip (`assets/anim/chr/clips.glb`, table `clips.json`; both
//! made by the asset pipeline, `pp-assets clips`).
//!
//! The animation decides nothing. Whoever moves a figure sets its [`Motion`]:
//! which clip and where in it. Walking clips run by the distance walked
//! ([`FigureLibrary::walk_time`]), so feet do not slide and screenshots repeat.
//! A change of clip blends over a short time.

use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle, AnimationNodeIndex};
use bevy::animation::{AnimatedBy, AnimationTargetId};
use bevy::gltf::Gltf;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::path::{Path, PathBuf};

/// Clip names of `assets/pipeline/animation.json`.
pub const IDLE: &str = "idle";
pub const WALK: &str = "walk";
pub const WAIT: &str = "wait";
pub const DOOR_OPEN: &str = "door_open";
pub const WALK_CARRY_BAG: &str = "walk_carry_bag";
pub const WALK_CARRY_BOX: &str = "walk_carry_box";
pub const SIT: &str = "sit";
pub const TALK: &str = "talk";
pub const SIT_DOWN: &str = "sit_down";
pub const STAND_UP: &str = "stand_up";
pub const CLIPS: [&str; 10] = [IDLE, WALK, WAIT, DOOR_OPEN, WALK_CARRY_BAG, WALK_CARRY_BOX, SIT, TALK, SIT_DOWN, STAND_UP];

/// Root node of every rigged figure; clip targets are named from here.
const ARMATURE: &str = "Armature";

#[derive(Clone, Debug, serde::Deserialize)]
pub struct ClipInfo {
    pub name: String,
    pub length_s: f32,
    #[serde(rename = "loop")]
    pub looped: bool,
    /// Walking speed the clip shows (walking clips).
    #[serde(default)]
    pub speed_m_s: Option<f32>,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct ClipTable {
    pub crossfade_s: f32,
    pub clips: Vec<ClipInfo>,
    /// How far each figure model is lifted so its feet stay on the ground
    /// (the clips hold the hips at the reference figure's height).
    pub lift_m: std::collections::BTreeMap<String, f32>,
}

impl ClipTable {
    pub fn load(root: &Path) -> Result<Self, String> {
        let path = root.join("assets/anim/chr/clips.json");
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn get(&self, name: &str) -> Option<&ClipInfo> {
        self.clips.iter().find(|c| c.name == name)
    }

    /// How far a figure is lifted so its feet stay on the ground.
    pub fn lift(&self, model: &str) -> f32 {
        self.lift_m.get(model).copied().unwrap_or(0.0)
    }
}

/// The shared clips in one animation graph.
struct Clips {
    graph: Handle<AnimationGraph>,
    nodes: HashMap<String, AnimationNodeIndex>,
}

#[derive(Resource)]
pub struct FigureLibrary {
    root: PathBuf,
    pub table: ClipTable,
    source: Handle<Gltf>,
    clips: Option<Clips>,
    scenes: HashMap<String, Option<Handle<Gltf>>>,
}

impl FigureLibrary {
    pub fn new(root: &Path, assets: &AssetServer) -> Result<Self, String> {
        Ok(Self {
            root: root.to_path_buf(),
            table: ClipTable::load(root)?,
            source: assets.load("anim/chr/clips.glb"),
            clips: None,
            scenes: HashMap::default(),
        })
    }

    /// Whether a figure model is rigged (it is in the clip table).
    pub fn has_rig(&self, model: &str) -> bool {
        self.table.lift_m.contains_key(model)
    }

    /// Clip time after walking `distance_m` with a walking clip.
    pub fn walk_time(&self, clip: &str, distance_m: f32) -> f32 {
        match self.table.get(clip).and_then(|c| c.speed_m_s) {
            Some(v) if v > 0.0 => distance_m / v,
            _ => distance_m,
        }
    }

    /// The scene of a figure model once loaded; `Some(None)` when it cannot load.
    fn scene(&mut self, model: &str, assets: &AssetServer, gltfs: &Assets<Gltf>) -> Option<Option<Handle<WorldAsset>>> {
        let root = self.root.clone();
        let slot = self.scenes.entry(model.to_owned()).or_insert_with(|| {
            let file = content::assets::resolve_model(&root, model)?;
            let rel = file.path.strip_prefix(root.join("assets")).ok()?.to_path_buf();
            Some(assets.load(rel))
        });
        let Some(handle) = slot else { return Some(None) };
        if let Some(bevy::asset::LoadState::Failed(err)) = assets.get_load_state(handle.id()) {
            error!(system = "client", code = "E-CLIENT-0014", model = model, error = %err, "figure failed to load");
            *slot = None;
            return Some(None);
        }
        let gltf = gltfs.get(&*handle)?;
        Some(gltf.default_scene.clone().or_else(|| gltf.scenes.first().cloned()))
    }
}

/// Builds the animation graph once the shared clip file is loaded.
pub fn load_clips(mut library: ResMut<FigureLibrary>, gltfs: Res<Assets<Gltf>>, mut graphs: ResMut<Assets<AnimationGraph>>) {
    if library.clips.is_some() {
        return;
    }
    let Some(gltf) = gltfs.get(&library.source) else { return };
    let mut graph = AnimationGraph::new();
    let root = graph.root;
    let nodes = gltf
        .named_animations
        .iter()
        .map(|(name, clip)| (name.to_string(), graph.add_clip(clip.clone(), 1.0, root)))
        .collect();
    library.clips = Some(Clips { graph: graphs.add(graph), nodes });
}

/// A figure drawn with its skeleton.
#[derive(Component, Clone, Debug)]
pub struct Figure {
    pub model: String,
}

/// What a figure does now: a clip and the time in it (seconds; looping clips
/// wrap, the others hold their last pose).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub clip: &'static str,
    pub time: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self { clip: IDLE, time: 0.0 }
    }
}

/// Playback state of a spawned figure.
#[derive(Component, Default)]
pub struct FigureRig {
    /// The armature entity that plays the clips, once the scene is there.
    player: Option<Entity>,
    current: Option<(&'static str, AnimationNodeIndex)>,
    /// The clip blended out, with its frozen time.
    previous: Option<(AnimationNodeIndex, f32)>,
    switched_at: f32,
}

/// Loads the model of every new figure and puts its scene under it, lifted
/// by its hip height.
pub fn spawn_figures(
    mut commands: Commands,
    mut library: ResMut<FigureLibrary>,
    assets: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    waiting: Query<(Entity, &Figure), Without<FigureRig>>,
) {
    for (entity, figure) in &waiting {
        let Some(scene) = library.scene(&figure.model, &assets, &gltfs) else {
            continue;
        };
        let Some(scene) = scene else {
            commands.entity(entity).try_remove::<Figure>();
            continue;
        };
        let lift = library.table.lift(&figure.model);
        commands.entity(entity).queue_silenced(move |mut e: EntityWorldMut| {
            e.insert(FigureRig::default());
            e.with_child((WorldAssetRoot(scene), Transform::from_xyz(0.0, lift, 0.0)));
        });
    }
}

/// Once a figure's scene is spawned: the armature gets the player and the
/// shared graph, every bone below it its clip target name.
pub fn attach_players(
    mut commands: Commands,
    library: Res<FigureLibrary>,
    mut rigs: Query<(Entity, &mut FigureRig)>,
    children: Query<&Children>,
    names: Query<&Name>,
) {
    let Some(clips) = &library.clips else { return };
    for (figure, mut rig) in &mut rigs {
        if rig.player.is_some() {
            continue;
        }
        let Some(armature) = children
            .iter_descendants(figure)
            .find(|e| names.get(*e).is_ok_and(|n| n.as_str() == ARMATURE))
        else {
            continue;
        };
        rig.player = Some(armature);
        commands
            .entity(armature)
            .insert((AnimationPlayer::default(), AnimationGraphHandle(clips.graph.clone())));
        let mut stack = vec![(armature, Vec::<Name>::new())];
        while let Some((e, mut path)) = stack.pop() {
            let Ok(name) = names.get(e) else { continue };
            path.push(name.clone());
            commands
                .entity(e)
                .insert((AnimationTargetId::from_names(path.iter()), AnimatedBy(armature)));
            for c in children.get(e).into_iter().flatten() {
                stack.push((*c, path.clone()));
            }
        }
    }
}

/// Plays the clip of every figure at its time and blends clip changes.
pub fn drive(
    time: Res<Time>,
    library: Res<FigureLibrary>,
    mut figures: Query<(&Motion, &mut FigureRig)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let Some(clips) = &library.clips else { return };
    let now = time.elapsed_secs();
    let fade = library.table.crossfade_s.max(1e-3);
    for (motion, mut rig) in &mut figures {
        let Some(player) = rig.player else { continue };
        let Ok(mut player) = players.get_mut(player) else { continue };
        let Some(&node) = clips.nodes.get(motion.clip) else { continue };
        let t = clip_time(library.table.get(motion.clip), motion.time);
        if rig.current.map(|c| c.0) != Some(motion.clip) {
            if let Some((_, old)) = rig.current {
                let frozen = player.animation(old).map_or(0.0, |a| a.seek_time());
                if let Some((stale, _)) = rig.previous.take() {
                    player.stop(stale);
                }
                rig.previous = Some((old, frozen));
                rig.switched_at = now;
            }
            rig.current = Some((motion.clip, node));
        }
        let w = ((now - rig.switched_at) / fade).clamp(0.0, 1.0);
        match rig.previous {
            Some((old, _)) if w >= 1.0 || old == node => {
                player.stop(old);
                rig.previous = None;
            }
            Some((old, frozen)) => {
                player.play(old).pause().seek_to(frozen).set_weight(1.0 - w);
            }
            None => {}
        }
        let weight = if rig.previous.is_some() { w } else { 1.0 };
        player.play(node).pause().seek_to(t).set_weight(weight);
    }
}

/// Time in a clip: looping clips wrap, the others stop at their end.
pub fn clip_time(info: Option<&ClipInfo>, t: f32) -> f32 {
    match info {
        Some(c) if c.looped && c.length_s > 0.0 => t.rem_euclid(c.length_s),
        Some(c) => t.clamp(0.0, c.length_s),
        None => t.max(0.0),
    }
}

/// Systems of skinned figures, for any view that shows them.
pub struct FigurePlugin {
    pub root: PathBuf,
}

impl Plugin for FigurePlugin {
    fn build(&self, app: &mut App) {
        let root = self.root.clone();
        app.add_systems(PreStartup, move |mut commands: Commands, assets: Res<AssetServer>| {
            match FigureLibrary::new(&root, &assets) {
                Ok(lib) => commands.insert_resource(lib),
                Err(err) => error!(system = "client", code = "E-CLIENT-0014", error = %err, "figure clips missing, figures stay rigid"),
            }
        })
        .add_systems(
            Update,
            (load_clips, spawn_figures, attach_players, drive)
                .chain()
                .run_if(resource_exists::<FigureLibrary>),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    #[test]
    fn clip_names_match_the_pipeline_table() {
        let table = ClipTable::load(&root()).expect("clips.json");
        let mut names: Vec<_> = table.clips.iter().map(|c| c.name.as_str()).collect();
        names.sort_unstable();
        let mut ours = CLIPS.to_vec();
        ours.sort_unstable();
        assert_eq!(names, ours);
        for c in &table.clips {
            assert!(c.length_s > 0.0, "{}", c.name);
        }
        for walk in [WALK, WALK_CARRY_BAG, WALK_CARRY_BOX] {
            assert!(table.get(walk).and_then(|c| c.speed_m_s).is_some_and(|v| (0.3..2.5).contains(&v)), "{walk} needs its walking speed");
        }
    }

    #[test]
    fn every_figure_model_is_rigged_with_the_clip_skeleton() {
        let root = root();
        let table = ClipTable::load(&root).expect("clips.json");
        let joints = |path: &Path| -> Vec<String> {
            let bytes = std::fs::read(path).unwrap_or_else(|_| panic!("{}", path.display()));
            let gltf = gltf::Gltf::from_slice(&bytes).expect("valid glb");
            let mut names: Vec<_> = gltf.nodes().filter_map(|n| n.name().map(str::to_owned)).filter(|n| n.starts_with("mixamorig:")).collect();
            names.sort();
            names
        };
        let clip_bones = joints(&root.join("assets/anim/chr/clips.glb"));
        assert!(clip_bones.len() >= 20);
        let mut figures = 0;
        for e in std::fs::read_dir(root.join("assets/models/chr")).expect("chr models").flatten() {
            let name = e.file_name().into_string().unwrap_or_default();
            if !name.ends_with(".glb") {
                continue;
            }
            let id = name.rsplit_once("_v").map_or(name.as_str(), |(id, _)| id);
            figures += 1;
            assert!(table.lift_m.contains_key(id), "{id}: missing in clips.json");
            assert_eq!(joints(&e.path()), clip_bones, "{id}: skeleton differs from the clips");
        }
        assert!(figures >= 48, "found {figures} figures");
    }

    #[test]
    fn walk_time_follows_the_distance() {
        let lib = FigureLibrary {
            root: root(),
            table: ClipTable {
                crossfade_s: 0.2,
                clips: vec![ClipInfo { name: WALK.into(), length_s: 1.0, looped: true, speed_m_s: Some(1.4) }],
                lift_m: [("chr_x".to_owned(), -0.1)].into_iter().collect(),
            },
            source: Handle::default(),
            clips: None,
            scenes: HashMap::default(),
        };
        assert!((lib.walk_time(WALK, 2.8) - 2.0).abs() < 1e-6);
        assert!((lib.table.lift("chr_x") + 0.1).abs() < 1e-6);
        let info = lib.table.get(WALK);
        assert!((clip_time(info, 2.25) - 0.25).abs() < 1e-6);
        let once = ClipInfo { name: DOOR_OPEN.into(), length_s: 2.0, looped: false, speed_m_s: None };
        assert_eq!(clip_time(Some(&once), 5.0), 2.0);
    }
}
