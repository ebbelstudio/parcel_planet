//! Writes a mesh as binary glTF, the format of all models in the game.
//!
//! One primitive per palette colour, each with a material named after the
//! palette id (base colour only, roughness 0.85, metal 0, as the art style
//! prescribes), and an empty node per socket. Faces that carry a pattern
//! get a primitive per colour and pattern, whose material multiplies the
//! colour with the pattern's tile (an embedded grey PNG that repeats) and,
//! where the pattern has a relief, carries its normal map. Used for the contact sheet and
//! for any piece the view wants to load like a Meshy model.

use crate::kit::{Kit, Palette};
use crate::mesh::Mesh;
use crate::pattern::{self, Pattern, Tile};
use serde_json::{json, Value};

/// A pattern's tile inside a file: pattern id, key, tile size in metres,
/// colour texture, normal texture, gain.
type Embedded = (u8, &'static str, f32, usize, Option<usize>, f32);

/// The mesh in plain colours; patterns are left out.
pub fn to_glb(mesh: &Mesh, palette: &Palette, name: &str) -> Vec<u8> {
    write(mesh, palette, name, &|_| None)
}

/// The mesh with its patterns as textures.
pub fn to_glb_patterned(mesh: &Mesh, kit: &Kit, name: &str) -> Vec<u8> {
    write(mesh, &kit.palette, name, &|id| Pattern::from_id(id).map(|p| (p.key(), pattern::tile(kit, p))))
}

fn write(mesh: &Mesh, palette: &Palette, name: &str, tile_of: &dyn Fn(u8) -> Option<(&'static str, Tile)>) -> Vec<u8> {
    // one primitive per colour and pattern (0 = plain)
    let mut colors: Vec<(u8, u8)> = mesh.colors.iter().zip(&mesh.patterns).step_by(3).map(|(&c, &p)| (c, p)).collect();
    colors.sort_unstable();
    colors.dedup();
    let mut images = Vec::new();
    let mut textures = Vec::new();
    // pattern id, key, tile size, colour texture, normal texture, gain
    let mut tiles: Vec<Embedded> = Vec::new();
    let mut bin: Vec<u8> = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut materials = Vec::new();
    let mut primitives = Vec::new();
    for (mi, &(c, pat)) in colors.iter().enumerate() {
        let idx: Vec<usize> = (0..mesh.positions.len()).filter(|&i| mesh.colors[i] == c && mesh.patterns[i] == pat).collect();
        // the pattern's tile, embedded once
        let textured = if pat == 0 {
            None
        } else if let Some(k) = tiles.iter().position(|t| t.0 == pat) {
            Some(k)
        } else if let Some((key, tile)) = tile_of(pat) {
            let mut embed = |png: Vec<u8>, name: String| {
                views.push(json!({"buffer": 0, "byteOffset": bin.len(), "byteLength": png.len()}));
                bin.extend_from_slice(&png);
                while !bin.len().is_multiple_of(4) {
                    bin.push(0);
                }
                images.push(json!({"name": name, "bufferView": views.len() - 1, "mimeType": "image/png"}));
                textures.push(json!({"source": images.len() - 1, "sampler": 0}));
                textures.len() - 1
            };
            let colour = embed(pattern::png(&tile), key.to_string());
            let normal = pattern::normal_png(&tile).map(|png| embed(png, format!("{key}_normal")));
            tiles.push((pat, key, tile.size_m, colour, normal, tile.gain));
            Some(tiles.len() - 1)
        } else {
            None
        };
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
        views.push(json!({"buffer": 0, "byteOffset": pos_off, "byteLength": bytes, "target": 34962}));
        views.push(json!({"buffer": 0, "byteOffset": nrm_off, "byteLength": bytes, "target": 34962}));
        let v = views.len();
        accessors.push(json!({"bufferView": v - 2, "componentType": 5126, "count": idx.len(), "type": "VEC3", "min": min, "max": max}));
        accessors.push(json!({"bufferView": v - 1, "componentType": 5126, "count": idx.len(), "type": "VEC3"}));
        let a = accessors.len();
        let lin = palette.linear(c);
        match textured {
            None => {
                materials.push(json!({
                    "name": palette.id(c),
                    "pbrMetallicRoughness": {"baseColorFactor": lin, "metallicFactor": 0.0, "roughnessFactor": 0.85}
                }));
                primitives.push(json!({"attributes": {"POSITION": a - 2, "NORMAL": a - 1}, "material": mi}));
            }
            Some(k) => {
                let (_, key, size, colour, normal, gain) = tiles[k];
                let uv_off = bin.len();
                for &i in &idx {
                    for v in mesh.uvs[i] {
                        bin.extend_from_slice(&(v / size).to_le_bytes());
                    }
                }
                views.push(json!({"buffer": 0, "byteOffset": uv_off, "byteLength": idx.len() * 8, "target": 34962}));
                accessors.push(json!({"bufferView": views.len() - 1, "componentType": 5126, "count": idx.len(), "type": "VEC2"}));
                let mut material = json!({
                    "name": format!("{}+{key}", palette.id(c)),
                    "pbrMetallicRoughness": {"baseColorFactor": [(lin[0] * gain).min(1.0), (lin[1] * gain).min(1.0), (lin[2] * gain).min(1.0), lin[3]], "baseColorTexture": {"index": colour}, "metallicFactor": 0.0, "roughnessFactor": 0.85}
                });
                if let Some(normal) = normal {
                    material["normalTexture"] = json!({"index": normal});
                }
                materials.push(material);
                primitives.push(json!({"attributes": {"POSITION": a - 2, "NORMAL": a - 1, "TEXCOORD_0": accessors.len() - 1}, "material": mi}));
            }
        }
        // shaded corners as a vertex colour that multiplies the material's
        if idx.iter().any(|&i| mesh.shade(i) != 1.0) {
            let off = bin.len();
            for &i in &idx {
                let s = mesh.shade(i);
                for v in [s, s, s, 1.0] {
                    bin.extend_from_slice(&v.to_le_bytes());
                }
            }
            views.push(json!({"buffer": 0, "byteOffset": off, "byteLength": idx.len() * 16, "target": 34962}));
            accessors.push(json!({"bufferView": views.len() - 1, "componentType": 5126, "count": idx.len(), "type": "VEC4"}));
            let last = primitives.len() - 1;
            primitives[last]["attributes"]["COLOR_0"] = json!(accessors.len() - 1);
        }
    }
    let mut nodes: Vec<Value> = vec![json!({"name": name, "mesh": 0, "children": (1..=mesh.sockets.len()).collect::<Vec<_>>()})];
    for s in &mesh.sockets {
        nodes.push(json!({"name": s.name, "translation": s.pos, "extras": {"normal": s.normal}}));
    }
    let mut doc = json!({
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
    if !images.is_empty() {
        doc["images"] = json!(images);
        doc["textures"] = json!(textures);
        // linear with mip maps, repeating both ways
        doc["samplers"] = json!([{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]);
    }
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
