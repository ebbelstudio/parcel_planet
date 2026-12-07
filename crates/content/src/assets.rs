//! Lookup of 3D model files by asset id.
//!
//! Layout from the art style spec: `assets/models/<prefix>/<id>_v<NN>.glb`,
//! where `<prefix>` is the part of the id before the first `_` (`veh`, `bld`,
//! `prop`, ...). Several versions may exist; the highest one is used.

use std::path::{Path, PathBuf};

/// A model file found for an asset id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelFile {
    pub path: PathBuf,
    pub version: u32,
}

/// Folder that holds the models of an asset id, relative to the data root.
pub fn model_dir(id: &str) -> PathBuf {
    let prefix = id.split('_').next().unwrap_or(id);
    Path::new("assets/models").join(prefix)
}

/// Highest version of the model for `id` below `root`, if any.
pub fn resolve_model(root: &Path, id: &str) -> Option<ModelFile> {
    let dir = root.join(model_dir(id));
    let entries = std::fs::read_dir(&dir).ok()?;
    entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let version = model_version(&name, id)?;
            Some(ModelFile {
                path: e.path(),
                version,
            })
        })
        .max_by_key(|m| m.version)
}

/// Outer size in metres (x, height, z) measured by the asset pipeline and
/// stored next to the model as `<file>.meta.ron` (`check.size_m`).
pub fn model_size_m(model: &ModelFile) -> Option<(f64, f64, f64)> {
    #[derive(serde::Deserialize)]
    struct Meta {
        check: Check,
    }
    #[derive(serde::Deserialize)]
    struct Check {
        size_m: (f64, f64, f64),
    }
    let meta = model.path.with_extension("meta.ron");
    let text = std::fs::read_to_string(meta).ok()?;
    ron::from_str::<Meta>(&text).ok().map(|m| m.check.size_m)
}

/// Version number if `file_name` is `<id>_v<digits>.glb`.
fn model_version(file_name: &str, id: &str) -> Option<u32> {
    let rest = file_name.strip_prefix(id)?.strip_prefix("_v")?;
    let digits = rest.strip_suffix(".glb")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_needs_exact_id_and_glb() {
        assert_eq!(
            model_version("veh_postvan_a_v02.glb", "veh_postvan_a"),
            Some(2)
        );
        assert_eq!(
            model_version("veh_postvan_a_v02.meta.ron", "veh_postvan_a"),
            None
        );
        assert_eq!(
            model_version("veh_postvan_ab_v01.glb", "veh_postvan_a"),
            None
        );
        assert_eq!(model_version("veh_postvan_a_v.glb", "veh_postvan_a"), None);
        assert_eq!(model_dir("bld_house_a"), Path::new("assets/models/bld"));
    }

    #[test]
    fn highest_version_wins() {
        let root = std::env::temp_dir().join(format!("pp-assets-{}", std::process::id()));
        let dir = root.join("assets/models/veh");
        std::fs::create_dir_all(&dir).unwrap();
        for f in [
            "veh_x_a_v01.glb",
            "veh_x_a_v03.glb",
            "veh_x_a_v02.glb",
            "veh_x_a_v09.meta.ron",
        ] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let m = resolve_model(&root, "veh_x_a").unwrap();
        assert_eq!(m.version, 3);
        assert!(m.path.ends_with("veh_x_a_v03.glb"));
        assert_eq!(resolve_model(&root, "veh_y_a"), None);
        std::fs::remove_dir_all(root).unwrap();
    }
}
