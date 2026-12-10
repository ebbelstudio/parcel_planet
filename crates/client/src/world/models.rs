//! Model library: glTF models by asset id, flattened into (mesh, material,
//! transform) parts once loaded. Instances get the parts as plain mesh children
//! that share the handles of their model, so Bevy batches all instances of a
//! model into instanced draw calls (no glTF scene spawning per instance).

use bevy::gltf::{Gltf, GltfAssetLabel, GltfMesh, GltfNode};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::path::{Path, PathBuf};

/// One drawable piece of a model, in model space.
#[derive(Clone, Debug)]
pub struct Part {
    pub mesh: Handle<Mesh>,
    pub material: Handle<StandardMaterial>,
    /// Material name in the glTF file (e.g. `petal` for tintable flowers).
    pub material_name: Option<String>,
    /// Name of the glTF node the part hangs on (e.g. `wheel_fl`).
    pub node: String,
    pub transform: Transform,
}

#[derive(Clone, Debug, Default)]
pub struct ModelParts {
    pub parts: Vec<Part>,
    /// Empty `socket_*` nodes (art style spec), model space.
    pub sockets: Vec<(String, Transform)>,
}

enum Slot {
    Missing,
    Loading(Handle<Gltf>),
    Ready(ModelParts),
    Failed,
}

#[derive(Resource)]
pub struct ModelLibrary {
    root: PathBuf,
    slots: HashMap<String, Slot>,
}

/// A model instance waiting for its model to load.
#[derive(Component, Clone, Debug)]
pub struct WantsModel {
    pub id: String,
}

/// Colour for the parts of a model whose material has this name (vehicle
/// paint `firm_primary`, flower `petal`).
#[derive(Component, Clone, Debug)]
pub struct Tint {
    pub material: &'static str,
    pub color: Color,
}

/// Tinted materials, by material name and colour.
type TintCache = HashMap<(&'static str, [u8; 4]), Handle<StandardMaterial>>;

/// A wheel of a vehicle model: a part on a `wheel_*` node, turned about its
/// own x axis by the distance driven.
#[derive(Component, Clone, Copy, Debug)]
pub struct Wheel {
    pub radius: f32,
}

/// Wheel radius of vehicle models (asset pipeline: wheel nodes sit at the
/// wheel centre, which is the radius above the ground).
fn wheel_radius(part: &Part) -> f32 {
    part.transform.translation.y.max(0.1)
}

/// Marks an entity whose model has been spawned.
#[derive(Component)]
pub struct ModelSpawned;

impl ModelLibrary {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            slots: HashMap::default(),
        }
    }

    /// Size (width, height, length) of a model from its pipeline check
    /// (`size_m` in the model's meta file).
    pub fn size(&self, id: &str) -> Option<[f32; 3]> {
        let file = content::assets::resolve_model(&self.root, id)?;
        let meta = std::fs::read_to_string(file.path.with_extension("meta.ron")).ok()?;
        let rest = &meta[meta.find("size_m: (")? + 9..];
        let v: Vec<f32> = rest[..rest.find(')')?].split(',').filter_map(|v| v.trim().parse().ok()).collect();
        (v.len() == 3).then(|| [v[0], v[1], v[2]])
    }

    /// Start loading a model (no-op when already known).
    pub fn request(&mut self, id: &str, assets: &AssetServer) {
        if self.slots.contains_key(id) {
            return;
        }
        let slot = match content::assets::resolve_model(&self.root, id) {
            Some(file) => {
                let rel = file
                    .path
                    .strip_prefix(self.root.join("assets"))
                    .map(Path::to_path_buf)
                    .unwrap_or(file.path);
                Slot::Loading(assets.load(rel))
            }
            None => {
                warn!(system = "client", code = "E-CLIENT-0011", model = id, "model file missing");
                Slot::Missing
            }
        };
        self.slots.insert(id.to_owned(), slot);
    }

    /// Puts a model built by code into the library (`code_models`).
    pub fn insert(&mut self, id: &str, parts: ModelParts) {
        self.slots.insert(id.to_owned(), Slot::Ready(parts));
    }

    pub fn get(&self, id: &str) -> Option<&ModelParts> {
        match self.slots.get(id) {
            Some(Slot::Ready(p)) => Some(p),
            _ => None,
        }
    }

    /// True once the model is ready or can never be shown.
    pub fn settled(&self, id: &str) -> bool {
        matches!(
            self.slots.get(id),
            Some(Slot::Ready(_) | Slot::Missing | Slot::Failed)
        )
    }

    pub fn loading(&self) -> usize {
        self.slots
            .values()
            .filter(|s| matches!(s, Slot::Loading(_)))
            .count()
    }

    pub fn ready(&self) -> usize {
        self.slots
            .values()
            .filter(|s| matches!(s, Slot::Ready(_)))
            .count()
    }
}

/// Turns loaded glTF files into part lists.
pub fn finish_loading(
    mut library: ResMut<ModelLibrary>,
    assets: Res<AssetServer>,
    gltfs: Res<Assets<Gltf>>,
    nodes: Res<Assets<GltfNode>>,
    meshes: Res<Assets<GltfMesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (id, slot) in library.slots.iter_mut() {
        let Slot::Loading(handle) = slot else {
            continue;
        };
        if let Some(bevy::asset::LoadState::Failed(err)) = assets.get_load_state(handle.id()) {
            error!(system = "client", code = "E-CLIENT-0012", model = %id, error = %err, "model failed to load");
            *slot = Slot::Failed;
            continue;
        }
        let Some(gltf) = gltfs.get(&*handle) else {
            continue;
        };
        let Some(path) = handle.path().cloned() else {
            continue;
        };
        let mut model = ModelParts::default();
        let children: std::collections::HashSet<_> = gltf
            .nodes
            .iter()
            .filter_map(|n| nodes.get(n))
            .flat_map(|n| n.children.iter().map(Handle::id))
            .collect();
        let names: HashMap<_, String> = gltf
            .named_materials
            .iter()
            .map(|(name, h)| (h.id(), name.to_string()))
            .collect();
        let ctx = Ctx {
            nodes: &nodes,
            meshes: &meshes,
            assets: &assets,
            path: &path,
            names: &names,
        };
        let mut complete = true;
        for root in gltf.nodes.iter().filter(|n| !children.contains(&n.id())) {
            complete &= collect(root, Transform::IDENTITY, &ctx, &mut model);
        }
        if complete {
            // generated models have thin shells (awnings, stall roofs,
            // canopies) seen from both sides: culling their back faces
            // tore holes into them (Keith's report 09.12.2026)
            for part in &model.parts {
                if let Some(mut m) = materials.get_mut(&part.material) {
                    m.double_sided = true;
                    m.cull_mode = None;
                }
            }
            *slot = Slot::Ready(model);
        }
    }
}

/// What `collect` needs from the loaded glTF file.
struct Ctx<'a> {
    nodes: &'a Assets<GltfNode>,
    meshes: &'a Assets<GltfMesh>,
    assets: &'a AssetServer,
    path: &'a bevy::asset::AssetPath<'static>,
    names: &'a HashMap<AssetId<bevy::gltf::GltfMaterial>, String>,
}

fn collect(node: &Handle<GltfNode>, parent: Transform, ctx: &Ctx, out: &mut ModelParts) -> bool {
    let Ctx {
        nodes,
        meshes,
        assets,
        path,
        names,
    } = *ctx;
    let Some(n) = nodes.get(node) else {
        return false;
    };
    let world = parent.mul_transform(n.transform);
    if n.name.starts_with("socket_") {
        out.sockets.push((n.name.clone(), world));
    }
    if let Some(mesh) = &n.mesh {
        let Some(m) = meshes.get(mesh) else {
            return false;
        };
        for p in &m.primitives {
            let label = p
                .material
                .as_ref()
                .and_then(|h| h.path())
                .and_then(|p| p.label().map(str::to_owned))
                .unwrap_or_else(|| GltfAssetLabel::DefaultMaterial.to_string());
            let material = assets.load(path.clone().with_label(format!("{label}/std")));
            out.parts.push(Part {
                mesh: p.mesh.clone(),
                material,
                material_name: p.material.as_ref().and_then(|h| names.get(&h.id()).cloned()),
                node: n.name.clone(),
                transform: world,
            });
        }
    }
    let mut ok = true;
    for child in &n.children {
        ok &= collect(child, world, ctx, out);
    }
    ok
}

/// Spawns the parts of instances whose model is ready.
pub fn spawn_waiting(
    mut commands: Commands,
    mut library: ResMut<ModelLibrary>,
    assets: Res<AssetServer>,
    waiting: Query<(Entity, &WantsModel, Option<&Tint>), Without<ModelSpawned>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut tints: Local<TintCache>,
    style: Res<super::style::WorldStyle>,
) {
    for (entity, want, tint) in &waiting {
        library.request(&want.id, &assets);
        if !library.settled(&want.id) {
            continue;
        }
        let Some(model) = library.get(&want.id) else {
            commands.entity(entity).try_insert(ModelSpawned);
            continue;
        };
        let tinted = tint.map(|t| {
            tints
                .entry((t.material, t.color.to_srgba().to_u8_array()))
                .or_insert_with(|| {
                    materials.add(StandardMaterial {
                        base_color: t.color,
                        perceptual_roughness: 0.55,
                        ..default()
                    })
                })
                .clone()
        });
        let parts: Vec<_> = model
            .parts
            .iter()
            .map(|part| {
                let material = match (tint, &tinted) {
                    (Some(t), Some(m)) if part.material_name.as_deref() == Some(t.material) => m.clone(),
                    _ => part.material.clone(),
                };
                let wheel = part.node.starts_with("wheel_").then(|| Wheel { radius: wheel_radius(part) });
                let door = part
                    .node
                    .starts_with(super::doors::DOOR_NODE_PREFIX)
                    .then(|| super::doors::DoorLeaf { node: part.node.clone(), rest: part.transform.rotation });
                ((Mesh3d(part.mesh.clone()), MeshMaterial3d(material), part.transform), wheel, door)
            })
            .collect();
        // drawn by the distances of the model's class; the range sits on
        // every mesh, it does not pass down from the parent
        let tag = style.view_tag(&want.id);
        // travellers may be despawned by commands of the same frame: then
        // there is nothing to attach the parts to
        commands.entity(entity).queue_silenced(move |mut e: EntityWorldMut| {
            e.insert(ModelSpawned);
            e.with_children(|c| {
                for (bundle, wheel, door) in parts {
                    let mut child = c.spawn(bundle);
                    if let Some(t) = &tag {
                        child.insert(t.clone());
                    }
                    if let Some(w) = wheel {
                        child.insert(w);
                    }
                    if let Some(d) = door {
                        child.insert(d);
                    }
                }
            });
        });
    }
}

/// Static instances (scatter objects) grouped by model, spawned as flat
/// mesh entities without a parent once their model is ready.
#[derive(Resource, Default)]
pub struct StaticInstances {
    pub by_model: HashMap<String, Vec<Transform>>,
    /// Instances whose `petal` material takes a colour of their own (flowers).
    pub tinted: HashMap<String, Vec<(Transform, Color)>>,
    pub spawned: usize,
}

impl StaticInstances {
    pub fn waiting(&self) -> usize {
        self.by_model.values().map(Vec::len).sum::<usize>()
            + self.tinted.values().map(Vec::len).sum::<usize>()
    }
}

/// Material name of the tintable part of flower models (asset pipeline).
pub const PETAL: &str = "petal";

/// Spawns a batch of mesh entities, drawn by `tag`'s distances if given.
fn spawn_tagged<B: Bundle<Effect: bevy::ecs::bundle::NoBundleEffect>>(commands: &mut Commands, batch: Vec<B>, tag: Option<viewrange::Tag>) {
    match tag {
        Some(tag) => commands.spawn_batch(batch.into_iter().map(move |b| (b, tag.clone())).collect::<Vec<_>>()),
        None => commands.spawn_batch(batch),
    }
}

pub fn spawn_static(
    mut commands: Commands,
    mut library: ResMut<ModelLibrary>,
    assets: Res<AssetServer>,
    mut pending: ResMut<StaticInstances>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut petals: Local<HashMap<[u8; 4], Handle<StandardMaterial>>>,
    style: Res<super::style::WorldStyle>,
) {
    if pending.by_model.is_empty() && pending.tinted.is_empty() {
        return;
    }
    let mut done_tinted = Vec::new();
    for (id, list) in pending.tinted.iter() {
        library.request(id, &assets);
        if !library.settled(id) {
            continue;
        }
        done_tinted.push(id.clone());
        let Some(model) = library.get(id) else {
            continue;
        };
        let tag = style.view_tag(id);
        let mut batch = Vec::with_capacity(list.len() * model.parts.len());
        for (t, color) in list {
            let petal = petals
                .entry(color.to_srgba().to_u8_array())
                .or_insert_with(|| {
                    materials.add(StandardMaterial {
                        base_color: *color,
                        perceptual_roughness: 0.8,
                        double_sided: true,
                        cull_mode: None,
                        ..default()
                    })
                })
                .clone();
            for p in &model.parts {
                let material = if p.material_name.as_deref() == Some(PETAL) {
                    petal.clone()
                } else {
                    p.material.clone()
                };
                batch.push((
                    Mesh3d(p.mesh.clone()),
                    MeshMaterial3d(material),
                    t.mul_transform(p.transform),
                    bevy::light::NotShadowCaster,
                ));
            }
        }
        spawn_tagged(&mut commands, batch, tag);
    }
    for id in done_tinted {
        if let Some(list) = pending.tinted.remove(&id) {
            pending.spawned += list.len();
        }
    }
    let mut done = Vec::new();
    for (id, transforms) in pending.by_model.iter() {
        library.request(id, &assets);
        if !library.settled(id) {
            continue;
        }
        done.push(id.clone());
        let Some(model) = library.get(id) else {
            continue;
        };
        let batch: Vec<_> = transforms
            .iter()
            .flat_map(|t| {
                model.parts.iter().map(move |p| {
                    (
                        Mesh3d(p.mesh.clone()),
                        MeshMaterial3d(p.material.clone()),
                        t.mul_transform(p.transform),
                    )
                })
            })
            .collect();
        spawn_tagged(&mut commands, batch, style.view_tag(id));
    }
    for id in done {
        if let Some(list) = pending.by_model.remove(&id) {
            pending.spawned += list.len();
        }
    }
}
