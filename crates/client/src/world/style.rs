//! Look of the world view: `crates/client/world-style.ron` with colours from the
//! fixed palette `assets/pipeline/palette.json`.

use bevy::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Resource, Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldStyle {
    pub sun_color: String,
    pub sun_illuminance: f32,
    pub sun_elevation_deg: f32,
    pub sun_azimuth_deg: f32,
    pub sky_color: String,
    pub ambient_brightness: f32,
    pub shadow_distance_m: f32,
    pub clear_color: String,
    pub fog_color: String,
    pub fog_start_m: f32,
    pub fog_end_m: f32,
    pub terrain_tile_m: f32,
    pub terrain_step_m: i64,
    pub chunk_cells: usize,
    pub view_margin_m: i64,
    pub view_max_m: i64,
    pub chunks_per_frame: usize,
    pub scatter_radius_m: f32,
    pub scatter_small: Vec<String>,
    pub scatter_small_radius_m: f32,
    pub water_fill_m: f32,
    pub water_alpha: f32,
    pub water_flow_m_per_s: f32,
    pub road_color: String,
    pub road_half_width_m: i64,
    pub road_lift_m: f32,
    pub walk_offset_m: f32,
    pub drive_offset_m: f32,
    pub car_colors: Vec<String>,
    pub bus_color: String,
    pub window_color: String,
    pub tyre_color: String,
    pub start_hour: u64,
    pub max_travellers: usize,
    pub camera: CameraStyle,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CameraStyle {
    pub pitch_deg: f32,
    pub min_pitch_deg: f32,
    pub max_pitch_deg: f32,
    pub start_distance_m: f32,
    pub min_distance_m: f32,
    pub max_distance_m: f32,
    pub zoom_factor: f32,
    pub pan_speed: f32,
    pub rotate_speed_deg: f32,
    pub fov_deg: f32,
}

impl WorldStyle {
    pub const SOURCE: &'static str = include_str!("../../world-style.ron");

    pub fn builtin() -> Result<Self, String> {
        ron::from_str(Self::SOURCE).map_err(|e| format!("world-style.ron: {e}"))
    }
}

/// The 24 palette colours by id.
#[derive(Resource, Clone, Debug, Default)]
pub struct Palette(BTreeMap<String, Color>);

impl Palette {
    pub fn load(root: &Path) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct File {
            colors: Vec<Entry>,
        }
        #[derive(Deserialize)]
        struct Entry {
            id: String,
            hex: String,
        }
        let path = root.join("assets/pipeline/palette.json");
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let file: File = serde_json::from_str(&text).map_err(|e| format!("palette: {e}"))?;
        let mut map = BTreeMap::new();
        for e in file.colors {
            let c = Srgba::hex(e.hex.trim_start_matches('#'))
                .map_err(|err| format!("palette {}: {err:?}", e.id))?;
            map.insert(e.id, Color::Srgba(c));
        }
        Ok(Self(map))
    }

    /// Colour by palette id. Unknown ids are a data error: logged, shown as the
    /// darkest palette colour so they stand out without breaking the view.
    pub fn get(&self, id: &str) -> Color {
        self.0.get(id).copied().unwrap_or_else(|| {
            error!(system = "client", code = "E-CLIENT-0010", id, "unknown palette colour");
            self.0
                .get("shadow")
                .copied()
                .unwrap_or(Color::srgb(0.23, 0.18, 0.23))
        })
    }

    #[cfg(test)]
    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_parses_and_uses_only_palette_colours() {
        let style = WorldStyle::builtin().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let palette = Palette::load(&root).unwrap();
        let ids: Vec<&str> = palette.ids().collect();
        assert!(!ids.is_empty());
        let mut used = vec![
            &style.sun_color,
            &style.sky_color,
            &style.clear_color,
            &style.fog_color,
            &style.road_color,
            &style.bus_color,
            &style.window_color,
            &style.tyre_color,
        ];
        used.extend(style.car_colors.iter());
        for c in used {
            assert!(ids.contains(&c.as_str()), "{c} is not a palette colour");
        }
        assert!(style.camera.min_distance_m < style.camera.max_distance_m);
        assert!(style.terrain_step_m > 0 && 40 % style.terrain_step_m == 0);
        assert!(style.road_half_width_m % style.terrain_step_m == 0);
    }
}
