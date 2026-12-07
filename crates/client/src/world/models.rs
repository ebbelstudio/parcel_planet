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
        let mut complete = true;
        for root in gltf.nodes.iter().filter(|n| !children.contains(&n.id())) {
            complete &= collect(root, Transform::IDENTITY, &nodes, &meshes, &assets, &path, &mut model);
        }
        if complete {
            *slot = Slot::Ready(model);
        }
    }
}

fn collect(
    node: &Handle<GltfNode>,
    parent: Transform,
    nodes: &Assets<GltfNode>,
    meshes: &Assets<GltfMesh>,
    assets: &AssetServer,
    path: &bevy::asset::AssetPath<'static>,
    out: &mut ModelParts,
) -> bool {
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
                transform: world,
            });
        }
    }
    let mut ok = true;
    for child in &n.children {
        ok &= collect(child, world, nodes, meshes, assets, path, out);
    }
    ok
}

/// Spawns the parts of instances whose model is ready.
pub fn spawn_waiting(
    mut commands: Commands,
    mut library: ResMut<ModelLibrary>,
    assets: Res<AssetServer>,
    waiting: Query<(Entity, &WantsModel), Without<ModelSpawned>>,
) {
    for (entity, want) in &waiting {
        library.request(&want.id, &assets);
        if !library.settled(&want.id) {
            continue;
        }
        let mut e = commands.entity(entity);
        e.insert(ModelSpawned);
        let Some(model) = library.get(&want.id) else {
            continue;
        };
        e.with_children(|c| {
            for part in &model.parts {
                c.spawn((
                    Mesh3d(part.mesh.clone()),
                    MeshMaterial3d(part.material.clone()),
                    part.transform,
                ));
            }
        });
    }
}

/// Static instances (scatter objects) grouped by model, spawned as flat
/// mesh entities without a parent once their model is ready.
#[derive(Resource, Default)]
pub struct StaticInstances {
    pub by_model: HashMap<String, Vec<Transform>>,
    pub spawned: usize,
}

pub fn spawn_static(
    mut commands: Commands,
    mut library: ResMut<ModelLibrary>,
    assets: Res<AssetServer>,
    mut pending: ResMut<StaticInstances>,
) {
    if pending.by_model.is_empty() {
        return;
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
        commands.spawn_batch(batch);
    }
    for id in done {
        if let Some(list) = pending.by_model.remove(&id) {
            pending.spawned += list.len();
        }
    }
}
