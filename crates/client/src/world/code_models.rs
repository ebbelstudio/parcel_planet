//! Models built by code instead of loaded from a file: trees, bushes and
//! street pieces of the mesh kit, kept in the model library under ids that
//! start with `code_`. Everything that places a model by id (scatter, yards,
//! parks, sidewalks) can name one of them; instances share one mesh each.
//!
//! An id ends in a variant number (`code_tree_medium_2`): the variant picks
//! colour and shape, so a handful of ids gives a varied row.

use super::models::{ModelLibrary, ModelParts, Part};
use bevy::prelude::*;
use procgen::nature::Tree;
use procgen::Kit;

/// Prefix of every id this module builds.
pub const PREFIX: &str = "code_";

/// The kinds and how many variants each has.
const KINDS: [(&str, u64); 15] = [
    ("tree_small", 3),
    ("tree_medium", 4),
    ("tree_large", 3),
    ("conifer", 2),
    ("bush", 3),
    ("bench", 1),
    ("litter_bin", 1),
    ("postbox", 1),
    ("planter", 3),
    ("bollard", 1),
    ("market_stall", 5),
    ("market_umbrella", 4),
    ("pot_plant", 3),
    ("cafe_table_laid", 2),
    ("bicycle", 5),
];
/// Pieces without variants beside `KINDS`.
const SINGLE: [&str; 9] = ["fountain", "tree_grate", "parcel_locker", "cafe_table", "cafe_chair", "a_board", "post_lantern", "arc_lamp", "bike_rack"];

/// Every id of a code model.
pub fn ids() -> Vec<String> {
    let variants = KINDS.iter().flat_map(|(kind, n)| (0..*n).map(move |v| format!("{PREFIX}{kind}_{v}")));
    variants.chain(SINGLE.iter().map(|s| format!("{PREFIX}{s}"))).collect()
}

/// The mesh of code model `id`, None for an id this module does not build.
pub fn mesh(kit: &Kit, seed: u64, id: &str) -> Option<procgen::Mesh> {
    let name = id.strip_prefix(PREFIX)?;
    let (kind, variant) = match name.rsplit_once('_') {
        Some((kind, v)) if v.chars().all(|c| c.is_ascii_digit()) && !v.is_empty() => (kind, v.parse::<u64>().ok()?),
        _ => (name, 0),
    };
    if !SINGLE.contains(&kind) && !KINDS.iter().any(|(k, n)| *k == kind && variant < *n) {
        return None;
    }
    Some(match kind {
        "tree_small" => procgen::nature::tree(kit, seed, Tree::Ball(0), variant),
        "tree_medium" => procgen::nature::tree(kit, seed, Tree::Ball(1), variant),
        "tree_large" => procgen::nature::tree(kit, seed, Tree::Ball(2), variant),
        "conifer" => procgen::nature::tree(kit, seed, Tree::Conifer, variant),
        "bush" => procgen::nature::tree(kit, seed, Tree::Bush, variant),
        "bench" => procgen::town::park_bench(kit),
        "litter_bin" => procgen::town::litter_bin(kit),
        "postbox" => procgen::town::postbox(kit),
        "planter" => procgen::town::planter(kit, seed, variant),
        "bollard" => procgen::town::bollard(kit),
        "market_stall" => procgen::town::market_stall(kit, seed, variant),
        "market_umbrella" => procgen::town::market_umbrella(kit, seed, variant),
        "fountain" => procgen::town::fountain(kit),
        "tree_grate" => procgen::town::tree_grate(kit),
        "pot_plant" => procgen::street::pot_plant(kit, seed, variant),
        "cafe_table_laid" => procgen::street::cafe_table_laid(kit, seed, variant),
        "bicycle" => procgen::street::bicycle(kit, seed, variant),
        "parcel_locker" => procgen::street::parcel_locker(kit, 5),
        "cafe_table" => procgen::street::cafe_table(kit),
        "cafe_chair" => procgen::street::cafe_chair(kit),
        "a_board" => procgen::street::a_board(kit),
        "post_lantern" => procgen::street::post_lantern(kit),
        "arc_lamp" => procgen::street::arc_lamp(kit),
        "bike_rack" => procgen::street::bike_rack(kit, 4),
        _ => return None,
    })
}

/// Builds every code model and puts it into the library, drawn with
/// `material` (vertex colours of the palette).
pub fn register(library: &mut ModelLibrary, meshes: &mut Assets<Mesh>, material: &Handle<StandardMaterial>, kit: &Kit, seed: u64) {
    for id in ids() {
        let Some(built) = mesh(kit, seed, &id) else { continue };
        let part = Part {
            mesh: meshes.add(super::streets::to_bevy(&built, kit)),
            material: material.clone(),
            material_name: None,
            node: id.clone(),
            transform: Transform::IDENTITY,
        };
        library.insert(&id, ModelParts { parts: vec![part], sockets: Vec::new() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_model_builds_and_stands_on_the_ground() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let all = ids();
        assert!(all.len() > 20);
        for id in &all {
            let m = mesh(&kit, 5, id).unwrap_or_else(|| panic!("{id} does not build"));
            let b = m.bounds().unwrap();
            assert!(m.triangle_count() > 3 && b.min[1] > -0.15 && b.max[1] > 0.02, "{id}: {b:?}");
        }
        // a tree stays within the budget of a scatter object
        assert!(mesh(&kit, 5, "code_tree_large_0").unwrap().triangle_count() < 120);
        assert!(mesh(&kit, 5, "code_tree_medium_9").is_none() && mesh(&kit, 5, "nat_tree_a").is_none());
    }
}
