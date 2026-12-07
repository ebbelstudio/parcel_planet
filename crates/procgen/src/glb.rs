//! Writes a mesh as binary glTF, the format of all models in the game.
//!
//! One primitive per palette colour, each with a material named after the
//! palette id (base colour only, roughness 0.85, metal 0, as the art style
//! prescribes), and an empty node per socket. Used for the contact sheet and
//! for any piece the view wants to load like a Meshy model.

use crate::kit::Palette;
use crate::mesh::Mesh;
use serde_json::{Value, json};

pub fn to_glb(mesh: &Mesh, palette: &Palette, name: &str) -> Vec<u8> {
    let mut colors: Vec<u8> = mesh.colors.iter().step_by(3).copied().collect();
    colors.sort_unstable();
    colors.dedup();
    let mut bin: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut materials = Vec::new();
    let mut primitives = Vec::new();
    for (mi, &c) in colors.iter().enumerate() {
        let idx: Vec<usize> = (0..mesh.positions.len())
            .filter(|&i| mesh.colors[i] == c)
            .collect();
        let mut min = [f32::MAX; 3];
        let mut max = [f32::MIN; 3];
        let pos_off = bin.len();
        for &i in &idx {
            for k in 0..3 {
                min[k] = min[k].min(mesh.positions[i][k]);
                max[k] = max[k].max(mesh.positions[i][k]);
                bin.extend_from_slice(&mesh.positions[i][k].to_le_bytes());
            }
        }
        let nrm_off = bin.len();
        for &i in &idx {
            for v in mesh.normals[i] {
                bin.extend_from_slice(&v.to_le_bytes());
            }
        }
        let bytes = idx.len() * 12;
        views.push(
            json!({"buffer": 0, "byteOffset": pos_off, "byteLength": bytes, "target": 34962}),
        );
        views.push(
            json!({"buffer": 0, "byteOffset": nrm_off, "byteLength": bytes, "target": 34962}),
        );
        let v = views.len();
        accessors.push(json!({"bufferView": v - 2, "componentType": 5126, "count": idx.len(), "type": "VEC3", "min": min, "max": max}));
        accessors.push(
            json!({"bufferView": v - 1, "componentType": 5126, "count": idx.len(), "type": "VEC3"}),
        );
        let a = accessors.len();
        let lin = palette.linear(c);
        materials.push(json!({
            "name": palette.id(c),
            "pbrMetallicRoughness": {"baseColorFactor": lin, "metallicFactor": 0.0, "roughnessFactor": 0.85}
        }));
        primitives
            .push(json!({"attributes": {"POSITION": a - 2, "NORMAL": a - 1}, "material": mi}));
    }
    let mut nodes: Vec<Value> = vec![
        json!({"name": name, "mesh": 0, "children": (1..=mesh.sockets.len()).collect::<Vec<_>>()}),
    ];
    for s in &mesh.sockets {
        nodes.push(json!({"name": s.name, "translation": s.pos, "extras": {"normal": s.normal}}));
    }
    let doc = json!({
        "asset": {"version": "2.0", "generator": "parcel-planet procgen"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": nodes,
        "meshes": [{"name": name, "primitives": primitives}],
        "materials": materials,
        "accessors": accessors,
        "bufferViews": views,
        "buffers": [{"byteLength": bin.len()}],
        "extras": {"pp_asset_id": name, "procedural": true}
    });
    let mut js = serde_json::to_vec(&doc).unwrap_or_default();
    while !js.len().is_multiple_of(4) {
        js.push(b' ');
    }
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }
    let total = 12 + 8 + js.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(js.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&js);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}
