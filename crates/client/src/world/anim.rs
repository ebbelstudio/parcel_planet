//! Skinned figures (spec `docs/specs/animation.md`, "Figuren"): every figure
//! model (`assets/models/chr/`) carries the same skeleton, and one shared file
//! holds every clip (`assets/anim/chr/clips.glb`, table `clips.json`; both
//! made by the asset pipeline, `pp-assets clips`).
//!
//! The animation decides nothing. Whoever moves a figure sets its [`Motion`]:
//! which clip and where in it. Walking clips run by the distance walked
//! ([`FigureLibrary::walk_time`]), so feet do not slide and screenshots repeat.
//! A change of clip blends over a short time.
//!
//! Detail levels ("Animations-LOD"): near the camera a figure plays its clips
//! on the skeleton and casts a shadow. Farther away it shows poses baked once
//! per model, clip and frame from the same clips, as plain meshes without
//! skeleton or shadow (a skinned figure costs the graphics card far more than
//! a plain one; measured with `--view figures --crowd 2000`). Beyond the still
//! distance the pose no longer changes. Distances and frames per clip come
//! from `clips.json`.

use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle, AnimationNodeIndex};
use bevy::animation::{AnimatedBy, AnimationTargetId};
use bevy::asset::RenderAssetUsages;
use bevy::diagnostic::FrameCount;
use bevy::gltf::Gltf;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{PrimitiveTopology, VertexAttributeValues};
use bevy::platform::collections::{HashMap, HashSet};
use std::collections::VecDeque;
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
/// Standing with a parcel in both hands, and with a letter in the right hand.
pub const HOLD_BOX: &str = "hold_box";
pub const HOLD_LETTER: &str = "hold_letter";
pub const CLIPS: [&str; 12] = [IDLE, WALK, WAIT, DOOR_OPEN, WALK_CARRY_BAG, WALK_CARRY_BOX, SIT, TALK, SIT_DOWN, STAND_UP, HOLD_BOX, HOLD_LETTER];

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
    /// Poses baked for figures far from the camera, spread over the clip.
    #[serde(default = "one")]
    pub pose_frames: u32,
}

fn one() -> u32 {
    1
}

impl ClipInfo {
    /// The baked pose shown at time `t` of the clip.
    pub fn pose_frame(&self, t: f32) -> u32 {
        let n = self.pose_frames.max(1);
        if self.length_s <= 0.0 {
            return 0;
        }
        ((clip_time(Some(self), t) / self.length_s * n as f32) as u32).min(n - 1)
    }

    /// Clip time at which a pose frame is baked.
    pub fn pose_time(&self, frame: u32) -> f32 {
        frame as f32 * self.length_s / self.pose_frames.max(1) as f32
    }
}

/// Distances of the detail levels, metres from the camera.
#[derive(Clone, Copy, Debug, serde::Deserialize)]
pub struct Lod {
    pub skinned_m: f32,
    /// Skinned figures cast a shadow up to here.
    pub shadow_m: f32,
    pub still_m: f32,
    pub hysteresis_m: f32,
}

impl Lod {
    /// The level of a figure at `distance_m`, given its current one.
    pub fn choose(&self, distance_m: f32, now: Option<FigureLod>) -> FigureLod {
        let near = match now {
            Some(FigureLod::Skinned { .. }) => distance_m < self.skinned_m + self.hysteresis_m,
            Some(FigureLod::Posed { .. }) => distance_m < self.skinned_m - self.hysteresis_m,
            None => distance_m < self.skinned_m,
        };
        if near {
            FigureLod::Skinned { shadow: distance_m < self.shadow_m }
        } else {
            FigureLod::Posed { still: distance_m > self.still_m }
        }
    }
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct ClipTable {
    pub crossfade_s: f32,
    pub lod: Lod,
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

/// Detail level of a figure, chosen by its distance to the camera.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum FigureLod {
    /// Clips on the skeleton, near the camera with shadow.
    Skinned { shadow: bool },
    /// Baked poses; `still` keeps the first pose of the clip.
    Posed { still: bool },
}

/// Playback state of a figure drawn with its skeleton.
#[derive(Component, Default)]
pub struct FigureRig {
    /// The spawned scene below the figure.
    scene: Option<Entity>,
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
    waiting: Query<(Entity, &Figure, Option<&FigureLod>), Without<FigureRig>>,
) {
    for (entity, figure, lod) in &waiting {
        if lod.is_some_and(|l| !matches!(l, FigureLod::Skinned { .. })) {
            continue;
        }
        let Some(scene) = library.scene(&figure.model, &assets, &gltfs) else {
            continue;
        };
        let Some(scene) = scene else {
            commands.entity(entity).try_remove::<Figure>();
            continue;
        };
        let lift = library.table.lift(&figure.model);
        // figures may be despawned by commands of the same frame
        commands.entity(entity).queue_silenced(move |mut e: EntityWorldMut| {
            let mut child = None;
            e.with_children(|c| child = Some(c.spawn((WorldAssetRoot(scene), Transform::from_xyz(0.0, lift, 0.0))).id()));
            e.insert(FigureRig { scene: child, ..default() });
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

/// Plain copies of skinned meshes, for parts drawn without a skeleton.
#[derive(Resource, Default)]
pub struct Unskinned {
    copies: HashMap<AssetId<Mesh>, Handle<Mesh>>,
    /// Parts whose mesh was not loaded yet.
    waiting: Vec<Entity>,
}

/// A figure model spawned as a plain model part (not as a [`Figure`]) keeps
/// the skin weights of its mesh, which the renderer cannot draw without a
/// skeleton. Such parts get a copy without them, in the rest pose.
#[allow(clippy::type_complexity)]
pub fn unskin_plain_parts(
    mut state: ResMut<Unskinned>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut parts: ParamSet<(Query<Entity, (Added<Mesh3d>, Without<SkinnedMesh>)>, Query<&mut Mesh3d, Without<SkinnedMesh>>)>,
) {
    let mut todo = std::mem::take(&mut state.waiting);
    todo.extend(parts.p0().iter());
    let mut parts = parts.p1();
    for entity in todo {
        let Ok(mut part) = parts.get_mut(entity) else { continue };
        let id = part.0.id();
        if let Some(copy) = state.copies.get(&id) {
            part.0 = copy.clone();
            continue;
        }
        let Some(mesh) = meshes.get(id) else {
            state.waiting.push(entity);
            continue;
        };
        // meshes kept only for the renderer (built by code) have no skin
        if !mesh.asset_usage.contains(RenderAssetUsages::MAIN_WORLD) || mesh.attribute(Mesh::ATTRIBUTE_JOINT_INDEX).is_none() {
            continue;
        }
        let mut plain = mesh.clone();
        plain.remove_attribute(Mesh::ATTRIBUTE_JOINT_INDEX);
        plain.remove_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT);
        let copy = meshes.add(plain);
        state.copies.insert(id, copy.clone());
        part.0 = copy;
    }
}

/// Skinned figures far from the camera cast no shadow.
pub fn shade_figures(
    mut commands: Commands,
    figures: ChangedRigs,
    children: Query<&Children>,
    skinned: Query<(), With<SkinnedMesh>>,
) {
    for (entity, lod, rig) in &figures {
        let (FigureLod::Skinned { shadow }, Some(_)) = (lod, rig.player) else { continue };
        for e in children.iter_descendants(entity).filter(|e| skinned.contains(*e)) {
            if *shadow {
                commands.entity(e).remove::<NotShadowCaster>();
            } else {
                commands.entity(e).insert(NotShadowCaster);
            }
        }
    }
}

/// Plays the clip of every figure at its time and blends clip changes.
pub fn drive(
    time: Res<Time>,
    library: Res<FigureLibrary>,
    mut figures: Query<(&Motion, &mut FigureRig, Has<Baker>)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let Some(clips) = &library.clips else { return };
    let now = time.elapsed_secs();
    let fade = library.table.crossfade_s.max(1e-3);
    for (motion, mut rig, baker) in &mut figures {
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
                // a baker shows the new clip at once
                rig.switched_at = if baker { now - fade } else { now };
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

/// What a citizen's figure shows on a leg of its way (`citizen.walk`, spec
/// `docs/specs/fussgaenger.md`): `ms_in_leg` of `leg_ms` game milliseconds
/// have passed, `walked_m` metres were covered on foot. Doors and getting in
/// or out stretch their clip over the whole leg.
// the view of the city takes these up when it draws boarding (agents.rs)
#[allow(dead_code)]
pub fn leg_motion(library: &FigureLibrary, leg: &str, ms_in_leg: f32, leg_ms: f32, walked_m: f32, bag: bool) -> Motion {
    let share = if leg_ms > 0.0 { (ms_in_leg / leg_ms).clamp(0.0, 1.0) } else { 1.0 };
    let stretched = |clip: &'static str| Motion { clip, time: share * library.table.get(clip).map_or(0.0, |c| c.length_s) };
    match leg {
        "exit" | "enter" => stretched(DOOR_OPEN),
        "board" => stretched(SIT_DOWN),
        "alight" => stretched(STAND_UP),
        "wait" | "stop" => Motion { clip: WAIT, time: ms_in_leg / 1000.0 },
        "drive" => Motion { clip: SIT, time: ms_in_leg / 1000.0 },
        _ => {
            let clip = if bag { WALK_CARRY_BAG } else { WALK };
            Motion { clip, time: library.walk_time(clip, walked_m) }
        }
    }
}

/// How far a door stands open (0 shut, 1 open) on a leg: the house door
/// while stepping out or in, the car door while getting in or out. It opens
/// over the first quarter of the leg and shuts over the last.
pub fn door_open(leg: &str, ms_in_leg: f32, leg_ms: f32) -> f32 {
    if !matches!(leg, "exit" | "enter" | "board" | "alight") || leg_ms <= 0.0 {
        return 0.0;
    }
    let share = (ms_in_leg / leg_ms).clamp(0.0, 1.0);
    let edge = 0.25;
    let open = (share / edge).min((1.0 - share) / edge).clamp(0.0, 1.0);
    // ease in and out
    open * open * (3.0 - 2.0 * open)
}

/// Time in a clip: looping clips wrap, the others stop at their end.
pub fn clip_time(info: Option<&ClipInfo>, t: f32) -> f32 {
    match info {
        Some(c) if c.looped && c.length_s > 0.0 => t.rem_euclid(c.length_s),
        Some(c) => t.clamp(0.0, c.length_s),
        None => t.max(0.0),
    }
}

/// A baked pose: model, clip and frame.
type PoseKey = (String, &'static str, u32);

type ChangedRigs<'w, 's> = Query<'w, 's, (Entity, &'static FigureLod, &'static FigureRig), Or<(Changed<FigureLod>, Changed<FigureRig>)>>;
type Placed<'w, 's> = Query<'w, 's, (Entity, &'static GlobalTransform, Option<&'static FigureLod>), (With<Figure>, Without<Baker>)>;
type Posing<'w, 's> = Query<'w, 's, (Entity, &'static Figure, &'static Motion, &'static FigureLod, Option<&'static FigureRig>, Option<&'static mut FigurePose>), Without<Baker>>;

/// Baked poses of figures far from the camera, and the queue of poses still
/// to bake. A pose is baked from a hidden skinned figure of the model (a
/// [`Baker`]), so it shows exactly what the clip shows near the camera.
#[derive(Resource, Default)]
pub struct PoseBank {
    meshes: HashMap<PoseKey, Handle<Mesh>>,
    materials: HashMap<String, Handle<StandardMaterial>>,
    /// Poses asked for and not yet baked.
    queued: HashSet<PoseKey>,
    /// Poses that cannot be baked (the model has no skin); asked for once.
    failed: HashSet<PoseKey>,
    queue: HashMap<String, VecDeque<(&'static str, u32)>>,
    bakers: HashMap<String, Entity>,
}

impl PoseBank {
    /// Poses baked so far.
    pub fn baked(&self) -> usize {
        self.meshes.len()
    }

    /// Whether poses are still being baked (screenshots wait for them).
    pub fn pending(&self) -> bool {
        !self.queued.is_empty()
    }
}

/// Frames a baker with nothing to do stays before it is removed.
const BAKER_IDLE_FRAMES: u32 = 120;

/// Figures by detail level, for `world.stats`.
pub fn stats(world: &mut World) -> serde_json::Value {
    let mut q = world.query_filtered::<(&FigureLod, Option<&FigureRig>), Without<Baker>>();
    let (mut skinned, mut playing, mut posed, mut still) = (0, 0, 0, 0);
    for (lod, rig) in q.iter(world) {
        match lod {
            FigureLod::Skinned { .. } => {
                skinned += 1;
                playing += usize::from(rig.is_some_and(|r| r.player.is_some()));
            }
            FigureLod::Posed { still: s } => {
                posed += 1;
                still += usize::from(*s);
            }
        }
    }
    let bank = world.get_resource::<PoseBank>();
    serde_json::json!({
        "skinned": skinned,
        "playing": playing,
        "posed": posed,
        "still": still,
        "poses_baked": bank.map_or(0, PoseBank::baked),
        "poses_pending": bank.map_or(0, |b| b.queued.len()),
    })
}

/// A hidden figure that poses for the [`PoseBank`].
#[derive(Component)]
pub struct Baker {
    model: String,
    /// The pose it shows and the frame it was asked for.
    job: Option<((&'static str, u32), u32)>,
    /// Frame of its last job.
    last: u32,
}

/// The plain mesh shown while a figure is posed.
#[derive(Component)]
pub struct FigurePose {
    part: Entity,
    key: PoseKey,
}

/// Chooses each figure's detail level by its distance to the camera.
pub fn choose_lod(
    mut commands: Commands,
    library: Res<FigureLibrary>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    figures: Placed,
) {
    let Some(eye) = cameras.iter().find(|(c, _)| c.is_active).map(|(_, t)| t.translation()) else {
        return;
    };
    let lod = library.table.lod;
    for (entity, at, now) in &figures {
        let next = lod.choose(at.translation().distance(eye), now.copied());
        if now != Some(&next) {
            commands.entity(entity).insert(next);
        }
    }
}

/// Shows the baked pose of every posed figure (and asks for poses not yet
/// baked). A figure keeps its skeleton until its pose is there, and its pose
/// until the skeleton plays again, so nothing blinks when the level changes.
#[allow(clippy::too_many_arguments)]
pub fn pose_figures(
    mut commands: Commands,
    library: Res<FigureLibrary>,
    mut bank: ResMut<PoseBank>,
    mut figures: Posing,
    mut parts: Query<&mut Mesh3d>,
) {
    for (entity, figure, motion, lod, rig, pose) in &mut figures {
        let still = match lod {
            FigureLod::Skinned { .. } => {
                if let Some(pose) = pose
                    && rig.is_some_and(|r| r.player.is_some())
                {
                    commands.entity(pose.part).try_despawn();
                    commands.entity(entity).remove::<FigurePose>();
                }
                continue;
            }
            FigureLod::Posed { still } => *still,
        };
        let Some(info) = library.table.get(motion.clip) else { continue };
        let frame = if still { 0 } else { info.pose_frame(motion.time) };
        let key: PoseKey = (figure.model.clone(), motion.clip, frame);
        let (Some(mesh), Some(material)) = (bank.meshes.get(&key).cloned(), bank.materials.get(&figure.model).cloned()) else {
            if !bank.failed.contains(&key) && bank.queued.insert(key.clone()) {
                bank.queue.entry(key.0).or_default().push_back((key.1, key.2));
            }
            continue;
        };
        match pose {
            Some(mut pose) => {
                if pose.key != key {
                    if let Ok(mut m) = parts.get_mut(pose.part) {
                        m.0 = mesh;
                    }
                    pose.key = key;
                }
            }
            None => {
                let part = commands.spawn((Mesh3d(mesh), MeshMaterial3d(material), NotShadowCaster, Transform::default(), ChildOf(entity))).id();
                commands.entity(entity).insert(FigurePose { part, key });
            }
        }
        if let Some(rig) = rig {
            if let Some(scene) = rig.scene {
                commands.entity(scene).try_despawn();
            }
            commands.entity(entity).remove::<FigureRig>();
        }
    }
}

/// Bakes queued poses: one per model and frame, on a hidden figure of the
/// model that shows the pose a frame earlier.
#[allow(clippy::too_many_arguments)]
pub fn bake_poses(
    mut commands: Commands,
    frame: Res<FrameCount>,
    mut bank: ResMut<PoseBank>,
    library: Res<FigureLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
    bindposes: Res<Assets<SkinnedMeshInverseBindposes>>,
    mut bakers: Query<(Entity, &mut Baker, &mut Motion, Option<&FigureRig>)>,
    children: Query<&Children>,
    skins: Query<(&SkinnedMesh, &Mesh3d, &MeshMaterial3d<StandardMaterial>)>,
    globals: Query<&GlobalTransform>,
) {
    let models: Vec<String> = bank.queue.iter().filter(|(_, q)| !q.is_empty()).map(|(m, _)| m.clone()).collect();
    for model in models {
        if !bank.bakers.contains_key(&model) {
            let e = commands
                .spawn((
                    Name::new(format!("pose baker {model}")),
                    Baker { model: model.clone(), job: None, last: frame.0 },
                    Figure { model: model.clone() },
                    Motion::default(),
                    FigureLod::Skinned { shadow: false },
                    Transform::default(),
                    Visibility::Hidden,
                ))
                .id();
            bank.bakers.insert(model, e);
        }
    }
    for (entity, mut baker, mut motion, rig) in &mut bakers {
        if rig.is_none_or(|r| r.player.is_none()) {
            continue;
        }
        // the pose asked for two frames ago has been played and propagated
        if let Some(((clip, f), asked)) = baker.job
            && frame.0.wrapping_sub(asked) >= 2
        {
            let key: PoseKey = (baker.model.clone(), clip, f);
            let skin = children.iter_descendants(entity).find_map(|e| skins.get(e).ok());
            let root = globals.get(entity).map(|g| g.affine().inverse()).unwrap_or_default();
            if let Some((skin, mesh, material)) = skin
                && let Some(ibm) = bindposes.get(&skin.inverse_bindposes)
                && let Some(src) = meshes.get(&mesh.0)
            {
                let joints: Vec<Mat4> = skin
                    .joints
                    .iter()
                    .zip(ibm.iter())
                    .map(|(j, b)| Mat4::from(root) * globals.get(*j).map(|g| g.to_matrix()).unwrap_or_default() * *b)
                    .collect();
                if let Some(posed) = pose_mesh(src, &joints) {
                    let handle = meshes.add(posed);
                    bank.meshes.insert(key.clone(), handle);
                    bank.materials.entry(baker.model.clone()).or_insert_with(|| material.0.clone());
                }
            }
            if !bank.meshes.contains_key(&key) {
                warn!(system = "client", model = %key.0, clip = key.1, frame = key.2, "figure pose cannot be baked, the figure stays skinned");
                bank.failed.insert(key.clone());
            }
            bank.queued.remove(&key);
            baker.job = None;
        }
        if baker.job.is_some() {
            continue;
        }
        let next = bank.queue.get_mut(&baker.model).and_then(VecDeque::pop_front);
        let Some((clip, f)) = next else {
            if frame.0.wrapping_sub(baker.last) > BAKER_IDLE_FRAMES {
                bank.bakers.remove(&baker.model);
                commands.entity(entity).despawn();
            }
            continue;
        };
        let Some(info) = library.table.get(clip) else {
            bank.queued.remove(&(baker.model.clone(), clip, f));
            continue;
        };
        *motion = Motion { clip, time: info.pose_time(f) };
        baker.job = Some(((clip, f), frame.0));
        baker.last = frame.0;
    }
}

/// A skinned mesh as a plain mesh in the pose of `joints` (one matrix per
/// joint: figure space from bind space).
pub fn pose_mesh(src: &Mesh, joints: &[Mat4]) -> Option<Mesh> {
    if !src.asset_usage.contains(RenderAssetUsages::MAIN_WORLD) {
        return None;
    }
    let VertexAttributeValues::Float32x3(pos) = src.attribute(Mesh::ATTRIBUTE_POSITION)? else { return None };
    let VertexAttributeValues::Float32x4(weights) = src.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)? else { return None };
    let index: Vec<[u16; 4]> = match src.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)? {
        VertexAttributeValues::Uint16x4(v) => v.clone(),
        VertexAttributeValues::Uint8x4(v) => v.iter().map(|j| j.map(u16::from)).collect(),
        _ => return None,
    };
    let normals = match src.attribute(Mesh::ATTRIBUTE_NORMAL) {
        Some(VertexAttributeValues::Float32x3(n)) => Some(n),
        _ => None,
    };
    let blend = |i: usize| -> Mat4 {
        let mut m = Mat4::ZERO;
        for k in 0..4 {
            let w = weights[i][k];
            if w > 0.0 {
                m += joints.get(index[i][k] as usize).copied().unwrap_or(Mat4::IDENTITY) * w;
            }
        }
        m
    };
    let mut out_pos = Vec::with_capacity(pos.len());
    let mut out_nrm = Vec::with_capacity(pos.len());
    for (i, p) in pos.iter().enumerate() {
        let m = blend(i);
        out_pos.push(m.transform_point3(Vec3::from(*p)).to_array());
        if let Some(n) = normals {
            out_nrm.push(m.transform_vector3(Vec3::from(n[i])).normalize_or_zero().to_array());
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, out_pos);
    if normals.is_some() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, out_nrm);
    }
    if let Some(uv) = src.attribute(Mesh::ATTRIBUTE_UV_0) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv.clone());
    }
    if let Some(idx) = src.indices() {
        mesh.insert_indices(idx.clone());
    }
    Some(mesh)
}

/// Hand bones of the shared skeleton, left and right.
const HANDS: [&str; 2] = ["mixamorig:LeftHand", "mixamorig:RightHand"];
/// Where a carried parcel sits on a figure drawn without its skeleton: in
/// front of the chest (metres, figure space, the figure looks along +Z).
const CARRY_REST: Vec3 = Vec3::new(0.0, 1.05, 0.3);

/// A parcel a figure carries in both hands (clip [`WALK_CARRY_BOX`], walking
/// or held at one time for standing). The entity with this component has no
/// parent; every frame it is put between the two hand bones of the figure
/// and turned with the figure, so hands and parcel touch in every pose. Far
/// figures without skeleton hold it in front of the chest.
#[derive(Component, Clone, Copy, Debug)]
pub struct Carried {
    pub figure: Entity,
    /// The hand bones, found once the figure's skeleton is there.
    hands: Option<[Entity; 2]>,
    /// Held in the right hand only (a letter, clip hold_letter).
    one_hand: bool,
}

impl Carried {
    // the street view takes this up for its couriers
    #[allow(dead_code)]
    pub fn by(figure: Entity) -> Self {
        Self { figure, hands: None, one_hand: false }
    }

    /// Held in the right hand only, like a letter.
    pub fn in_right_hand(figure: Entity) -> Self {
        Self { one_hand: true, ..Self::by(figure) }
    }
}

/// Middle between the hands, turned like the figure; without hands the rest place.
pub fn carry_place(figure: &GlobalTransform, hands: Option<[Vec3; 2]>) -> Transform {
    let (_, rotation, _) = figure.to_scale_rotation_translation();
    let translation = match hands {
        Some([l, r]) => (l + r) * 0.5,
        None => figure.transform_point(CARRY_REST),
    };
    Transform { translation, rotation, ..default() }
}

/// Puts every carried parcel into the hands of its figure; a parcel whose
/// figure is gone is removed with it.
pub fn carry_parcels(
    mut commands: Commands,
    mut parcels: Query<(Entity, &mut Carried, &mut Transform, &mut GlobalTransform)>,
    figures: Query<(&GlobalTransform, Option<&FigureRig>), Without<Carried>>,
    children: Query<&Children>,
    names: Query<&Name>,
    bones: Query<&GlobalTransform, Without<Carried>>,
) {
    for (entity, mut carried, mut transform, mut global) in &mut parcels {
        let Ok((figure, rig)) = figures.get(carried.figure) else {
            commands.entity(entity).try_despawn();
            continue;
        };
        if carried.hands.is_some_and(|h| h.iter().any(|e| bones.get(*e).is_err())) {
            carried.hands = None;
        }
        if carried.hands.is_none() && rig.is_some_and(|r| r.player.is_some()) {
            let find = |bone: &str| children.iter_descendants(carried.figure).find(|e| names.get(*e).is_ok_and(|n| n.as_str() == bone));
            if let (Some(l), Some(r)) = (find(HANDS[0]), find(HANDS[1])) {
                carried.hands = Some([l, r]);
            }
        }
        let hands = carried.hands.and_then(|[l, r]| Some([bones.get(l).ok()?.translation(), bones.get(r).ok()?.translation()]));
        let hands = hands.map(|[l, r]| if carried.one_hand { [r, r] } else { [l, r] });
        *transform = carry_place(figure, hands);
        *global = GlobalTransform::from(*transform);
    }
}

/// Systems of skinned figures, for any view that shows them.
pub struct FigurePlugin {
    pub root: PathBuf,
}

impl Plugin for FigurePlugin {
    fn build(&self, app: &mut App) {
        let root = self.root.clone();
        app.init_resource::<PoseBank>()
            .init_resource::<Unskinned>()
            .add_systems(PostUpdate, unskin_plain_parts)
            .add_systems(PostUpdate, carry_parcels.after(TransformSystems::Propagate))
            .add_systems(PreStartup, move |mut commands: Commands, assets: Res<AssetServer>| {
            match FigureLibrary::new(&root, &assets) {
                Ok(lib) => commands.insert_resource(lib),
                Err(err) => error!(system = "client", code = "E-CLIENT-0014", error = %err, "figure clips missing, figures stay rigid"),
            }
        })
        .add_systems(
            Update,
            (load_clips, choose_lod, spawn_figures, attach_players, shade_figures, pose_figures, bake_poses, drive)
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
    fn a_carried_parcel_sits_between_the_hands_and_turns_with_the_figure() {
        let figure = GlobalTransform::from(Transform::from_xyz(10.0, 0.0, 5.0).with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)));
        let held = carry_place(&figure, Some([Vec3::new(10.2, 1.1, 4.8), Vec3::new(10.4, 1.0, 5.2)]));
        assert!((held.translation - Vec3::new(10.3, 1.05, 5.0)).length() < 1e-5);
        assert!((held.rotation.angle_between(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))).abs() < 1e-3);
        // without skeleton: in front of the chest, which is +X after the quarter turn
        let rest = carry_place(&figure, None);
        assert!((rest.translation - Vec3::new(10.0 + CARRY_REST.z, CARRY_REST.y, 5.0)).length() < 1e-4, "{:?}", rest.translation);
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
                lod: Lod { skinned_m: 80.0, shadow_m: 40.0, still_m: 300.0, hysteresis_m: 5.0 },
                clips: vec![ClipInfo { name: WALK.into(), length_s: 1.0, looped: true, speed_m_s: Some(1.4), pose_frames: 4 }],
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
        let once = ClipInfo { name: DOOR_OPEN.into(), length_s: 2.0, looped: false, speed_m_s: None, pose_frames: 2 };
        assert_eq!(clip_time(Some(&once), 5.0), 2.0);
    }

    #[test]
    fn legs_of_a_way_choose_their_clip() {
        let lib = FigureLibrary {
            root: root(),
            table: ClipTable::load(&root()).expect("clips.json"),
            source: Handle::default(),
            clips: None,
            scenes: HashMap::default(),
        };
        let m = leg_motion(&lib, "exit", 750.0, 1500.0, 0.0, false);
        assert_eq!(m.clip, DOOR_OPEN);
        assert!((m.time - lib.table.get(DOOR_OPEN).unwrap().length_s / 2.0).abs() < 1e-4);
        assert_eq!(leg_motion(&lib, "board", 2000.0, 2000.0, 0.0, false).time, lib.table.get(SIT_DOWN).unwrap().length_s);
        assert_eq!(leg_motion(&lib, "alight", 0.0, 2000.0, 0.0, false).clip, STAND_UP);
        assert_eq!(leg_motion(&lib, "wait", 10.0, 0.0, 3.0, false).clip, WAIT);
        let walk = leg_motion(&lib, "walk", 0.0, 9000.0, 1.4, true);
        assert_eq!(walk.clip, WALK_CARRY_BAG);
        assert!((walk.time - lib.walk_time(WALK_CARRY_BAG, 1.4)).abs() < 1e-6);
        assert_eq!(door_open("walk", 1.0, 2.0), 0.0);
        assert_eq!(door_open("board", 0.0, 2000.0), 0.0);
        assert_eq!(door_open("board", 1000.0, 2000.0), 1.0);
        assert_eq!(door_open("enter", 1500.0, 1500.0), 0.0);
        assert!((0.0..1.0).contains(&door_open("exit", 100.0, 1500.0)));
    }

    #[test]
    fn detail_level_follows_the_distance_without_flicker() {
        let lod = Lod { skinned_m: 80.0, shadow_m: 40.0, still_m: 300.0, hysteresis_m: 5.0 };
        assert_eq!(lod.choose(10.0, None), FigureLod::Skinned { shadow: true });
        assert_eq!(lod.choose(60.0, None), FigureLod::Skinned { shadow: false });
        assert_eq!(lod.choose(100.0, None), FigureLod::Posed { still: false });
        assert_eq!(lod.choose(400.0, None), FigureLod::Posed { still: true });
        // at the border a figure keeps its level
        assert_eq!(lod.choose(82.0, Some(FigureLod::Skinned { shadow: true })), FigureLod::Skinned { shadow: false });
        assert_eq!(lod.choose(78.0, Some(FigureLod::Posed { still: false })), FigureLod::Posed { still: false });
        assert_eq!(lod.choose(74.0, Some(FigureLod::Posed { still: false })), FigureLod::Skinned { shadow: false });
    }

    #[test]
    fn pose_frames_spread_over_the_clip() {
        let walk = ClipInfo { name: WALK.into(), length_s: 2.0, looped: true, speed_m_s: None, pose_frames: 4 };
        let frames: Vec<u32> = [0.0, 0.49, 0.5, 1.99, 2.1].iter().map(|t| walk.pose_frame(*t)).collect();
        assert_eq!(frames, [0, 0, 1, 3, 0]);
        assert_eq!(walk.pose_time(2), 1.0);
        let door = ClipInfo { name: DOOR_OPEN.into(), length_s: 2.0, looped: false, speed_m_s: None, pose_frames: 2 };
        assert_eq!(door.pose_frame(9.0), 1);
        let table = ClipTable::load(&root()).expect("clips.json");
        assert!(table.lod.skinned_m < table.lod.still_m && table.lod.hysteresis_m < table.lod.skinned_m);
        assert!(table.clips.iter().all(|c| c.pose_frames >= 1));
    }

    #[test]
    fn baked_pose_follows_the_joints() {
        let mut src = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]])
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 0.0, 1.0]; 3])
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[0, 1, 0, 0], [0, 0, 0, 0], [1, 0, 0, 0]]))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[0.5f32, 0.5, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]]);
        src.insert_indices(bevy::mesh::Indices::U16(vec![0, 1, 2]));
        // joint 0 stays, joint 1 moves up by 2 m and turns a quarter about Y
        let joints = [Mat4::IDENTITY, Mat4::from_translation(Vec3::Y * 2.0) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2)];
        let posed = pose_mesh(&src, &joints).expect("posed");
        let Some(VertexAttributeValues::Float32x3(p)) = posed.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("positions") };
        assert!(Vec3::from(p[0]).abs_diff_eq(Vec3::Y, 1e-5), "{:?}", p[0]);
        assert!(Vec3::from(p[1]).abs_diff_eq(Vec3::X, 1e-5));
        assert!(Vec3::from(p[2]).abs_diff_eq(Vec3::Y * 3.0, 1e-5));
        let Some(VertexAttributeValues::Float32x3(n)) = posed.attribute(Mesh::ATTRIBUTE_NORMAL) else { panic!("normals") };
        assert!(Vec3::from(n[2]).abs_diff_eq(Vec3::X, 1e-5), "{:?}", n[2]);
        assert!(posed.attribute(Mesh::ATTRIBUTE_JOINT_INDEX).is_none());
        assert_eq!(posed.indices().map(|i| i.len()), Some(3));
    }
}
