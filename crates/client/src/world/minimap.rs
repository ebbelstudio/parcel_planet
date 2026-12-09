//! Minimap at the bottom right of the world view: the planet as a small
//! globe in its biome colours, the cities as dots, the shown city marked.
//! Dragging turns the globe, a click on a city opens that city in the view
//! (the game goes on), a click elsewhere turns the globe to that place.
//!
//! The globe is drawn by its own camera into an image that a UI node shows;
//! globe, dots and light live on their own render layer. The planet comes
//! from `world.globe` (cube-sphere cells with one letter per biome); while
//! the game does not answer that query, the globe is built from the cities
//! of `city.list` on the six cube faces: sea everywhere, land around each
//! country in its lead biome.
//!
//! Coordinates: planet x, y, z with z towards north become scene x = x,
//! y = z, z = -y. Display only.

use super::style::{MinimapStyle, Palette, WorldStyle};
use super::{GameLink, KeepOnRestart, PendingRestart, Restart};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget};
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Face, TextureFormat, TextureUsages};
use bevy::ui::RelativeCursorPosition;
use serde_json::{Value, json};
use ui_kit::model::{ComponentKind as K, Intent};
use ui_kit::widgets::build::*;
use ui_kit::tokens::{ColorToken, FontSize, FontWeight};
use ui_kit::widgets::{HudTone, SlantSide, UiActivatedMsg, UiElement, UiIcon, UiText};
use ui_kit::{Label, t, ui_id};

pub const PANEL: &str = "hud.minimap.panel";
pub const GLOBE: &str = "hud.minimap.globe";
const BODY: &str = "hud.minimap.body";
const HOME: &str = "hud.minimap.home";
const ZOOM_IN: &str = "hud.minimap.zoom_in";
const ZOOM_OUT: &str = "hud.minimap.zoom_out";
const COLLAPSE: &str = "hud.minimap.collapse";
pub const NETWORK: &str = "hud.minimap.network";
/// Flag icon in the country's colour and name with code of the country
/// the shown city lies in.
pub const COUNTRY_FLAG: &str = "hud.minimap.country_flag";
pub const COUNTRY: &str = "hud.minimap.country";

/// Client commands handled here.
pub const COMMANDS: [&str; 5] =
    ["minimap.home", "minimap.zoom_in", "minimap.zoom_out", "minimap.collapse", "minimap.network"];

/// Render layer of the globe, its dots and its light.
const LAYER: usize = 7;

/// The six cube faces as (normal, u, v) in planet axes, the order of the
/// planet's cube grid (`crates/planet` cube.rs).
const FACES: [([f32; 3], [f32; 3], [f32; 3]); 6] = [
    ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]),
    ([-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
    ([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]),
    ([0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
];

/// Planet axes (z north) to scene axes (y up).
fn scene(p: [f32; 3]) -> Vec3 {
    Vec3::new(p[0], p[2], -p[1])
}

/// Direction of a point on a cube face: `a`, `b` from -1 to 1 along the
/// face's u and v axes, equi-angular like the planet grid.
fn face_dir(face: usize, a: f32, b: f32) -> Vec3 {
    let (n, u, v) = FACES[face];
    let (ta, tb) = ((a * std::f32::consts::FRAC_PI_4).tan(), (b * std::f32::consts::FRAC_PI_4).tan());
    scene([n[0] + u[0] * ta + v[0] * tb, n[1] + u[1] * ta + v[1] * tb, n[2] + u[2] * ta + v[2] * tb]).normalize()
}

/// A city on the globe.
#[derive(Clone, Debug, PartialEq)]
pub struct GlobeCity {
    pub id: u64,
    pub name: String,
    /// Unit vector, scene axes.
    pub dir: Vec3,
    pub capital: bool,
    pub country: Option<u64>,
}

/// The planet as the minimap draws it: `n` × `n` cells per cube face, a
/// palette colour and a relief height (0 to 1) per cell, and the cities.
#[derive(Clone, Debug, Default)]
pub struct Globe {
    pub n: usize,
    /// Per cell, face by face, row by row: palette id and relief.
    pub cells: Vec<(String, f32)>,
    pub cities: Vec<GlobeCity>,
    /// `world.globe` or `city.list` (built from the cities).
    pub source: &'static str,
    /// Per cell the palette id of its country's colour, `None` for sea
    /// and wilderness. Empty while the game names no countries.
    pub country: Vec<Option<String>>,
    pub countries: Vec<GlobeCountry>,
    /// Border lines between countries: unit vectors, scene axes.
    pub borders: Vec<Vec<Vec3>>,
    /// Coast lines of the countries.
    pub coasts: Vec<Vec<Vec3>>,
    /// Lines of the long-distance network with their mode.
    pub network: Vec<(String, Vec<Vec3>)>,
    /// Border crossings of the network.
    pub crossings: Vec<Vec3>,
}

/// A country as the minimap shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct GlobeCountry {
    pub id: u64,
    pub name: String,
    pub code: String,
    /// Colour index of `world.countries` and the palette id it stands for.
    pub index: u8,
    pub colour: String,
    /// Middle of its land, where the map writes its name; zero while the
    /// game names no cells.
    pub centre: Vec3,
}

impl Globe {
    /// From the `world.globe` answer: per face text rows, one letter per
    /// biome (`style.letters`), heights in `height_dm`, cities with `dir` in
    /// millionths.
    pub fn from_query(v: &Value, style: &MinimapStyle) -> Option<Globe> {
        let n = v["n"].as_u64()? as usize;
        let faces = v["faces"].as_array()?;
        if faces.len() != 6 || n == 0 {
            return None;
        }
        let top = v["max_height_dm"].as_f64().unwrap_or(60_000.0).max(1.0);
        let mut cells = Vec::with_capacity(6 * n * n);
        for f in faces {
            let rows = f["rows"].as_array()?;
            // heights come as rows (or, older, as one flat list)
            let heights: Option<Vec<Value>> = f["height_dm"]
                .as_array()
                .map(|h| h.iter().flat_map(|r| r.as_array().cloned().unwrap_or_else(|| vec![r.clone()])).collect());
            let heights = heights.as_ref();
            for (j, row) in rows.iter().take(n).enumerate() {
                let row = row.as_str()?;
                for (i, letter) in row.chars().take(n).enumerate() {
                    let biome = style.letters.get(&letter.to_string()).map_or("ocean", String::as_str);
                    let colour = style.biomes.get(biome).cloned().unwrap_or_else(|| style.ocean.clone());
                    let h = heights
                        .and_then(|h| h.get(j * n + i))
                        .and_then(Value::as_f64)
                        .map_or(0.0, |h| (h / top).clamp(0.0, 1.0) as f32);
                    let h = if biome == "ocean" || biome == "lake" { 0.0 } else { h };
                    cells.push((colour, h));
                }
            }
        }
        if cells.len() != 6 * n * n {
            return None;
        }
        let cities = v["cities"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| {
                let d = c["dir"].as_array()?;
                let p = |k: usize| d.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
                Some(GlobeCity {
                    id: c["city"].as_u64()?,
                    name: c["name"].as_str().unwrap_or_default().to_owned(),
                    dir: scene([p(0), p(1), p(2)]).normalize_or_zero(),
                    capital: c["capital"].as_bool().unwrap_or(false),
                    country: c["country"].as_u64(),
                })
            })
            .collect();
        Some(Globe { n, cells, cities, source: "world.globe", ..Globe::default() })
    }

    /// Stand-in until the game answers `world.globe`: the cities of
    /// `city.list` on their cube faces (metres on the face as arc lengths
    /// on a planet of `radius_m`), land within `land_deg` of each city in
    /// its country's lead biome (`country.list`), sea elsewhere.
    pub fn from_cities(cities: &Value, countries: &Value, style: &MinimapStyle) -> Globe {
        let radius = style.radius_m;
        let biome_of: HashMap<u64, String> = countries["countries"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| Some((c["country"].as_u64()?, c["biome"].as_str()?.to_owned())))
            .collect();
        let mut list = Vec::new();
        let mut land: Vec<(Vec3, String)> = Vec::new();
        for c in cities["cities"].as_array().into_iter().flatten() {
            let face = c["face"].as_u64().unwrap_or(0) as usize % 6;
            let (x, y) = (c["x"].as_f64().unwrap_or(0.0) as f32, c["y"].as_f64().unwrap_or(0.0) as f32);
            let to = |m: f32| (m / radius / std::f32::consts::FRAC_PI_4).clamp(-0.99, 0.99);
            let dir = face_dir(face, to(x), to(y));
            let biome = c["country"].as_u64().and_then(|k| biome_of.get(&k)).cloned().unwrap_or_default();
            land.push((dir, biome));
            list.push(GlobeCity {
                id: c["city"].as_u64().unwrap_or(0),
                name: c["name"].as_str().unwrap_or_default().to_owned(),
                dir,
                capital: false,
                country: c["country"].as_u64(),
            });
        }
        let n = style.grid_n;
        let reach = style.land_deg.to_radians();
        let mut cells = Vec::with_capacity(6 * n * n);
        for f in 0..6 {
            for j in 0..n {
                for i in 0..n {
                    let at = |k: usize| (2.0 * k as f32 + 1.0) / n as f32 - 1.0;
                    let d = face_dir(f, at(i), at(j));
                    // ragged coasts: the reach wobbles with the direction
                    let wobble = 1.0
                        + 0.22 * (d.x * 7.0 + d.z * 2.0).sin() * (d.y * 5.0 + d.z * 3.0).cos()
                        + 0.12 * (d.x * 17.0 - d.y * 11.0).sin()
                        + 0.08 * (d.z * 23.0 + d.y * 13.0).cos();
                    let near = land
                        .iter()
                        .map(|(c, b)| (c.angle_between(d), b))
                        .filter(|(a, _)| *a < reach * wobble)
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    cells.push(match near {
                        Some((a, biome)) => {
                            let colour = style.biomes.get(biome.as_str()).cloned().unwrap_or_else(|| style.land.clone());
                            (colour, (1.0 - a / reach).clamp(0.0, 1.0) * 0.5)
                        }
                        None => (style.ocean.clone(), 0.0),
                    });
                }
            }
        }
        Globe { n, cells, cities: list, source: "city.list", ..Globe::default() }
    }

    /// Adds the political view: `countries` is the answer of
    /// `world.countries` (colour index per country), `layer` that of
    /// `world.globe` with layer "country" (one base-36 digit per cell, a
    /// dot outside the countries), `borders` that of `world.borders`.
    /// Lines to the sea and along the coast become the coast line. Land
    /// outside the countries and the sea take the paper colours of the map.
    pub fn with_countries(mut self, countries: &Value, layer: &Value, borders: &Value, style: &MinimapStyle) -> Globe {
        self.countries = countries["countries"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| {
                let index = c["colour"].as_u64()? as usize % style.countries.len().max(1);
                let colour = style.countries.get(index)?;
                Some(GlobeCountry {
                    index: index as u8,
                    centre: Vec3::ZERO,
                    id: c["country"].as_u64()?,
                    name: c["name"].as_str().unwrap_or_default().to_owned(),
                    code: c["code"].as_str().unwrap_or_default().to_owned(),
                    colour: colour.clone(),
                })
            })
            .collect();
        let n = self.n;
        let rows: Vec<&str> = layer["faces"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|f| f["rows"].as_array().into_iter().flatten())
            .filter_map(Value::as_str)
            .collect();
        if layer["n"].as_u64() == Some(n as u64) && rows.len() == 6 * n && !self.countries.is_empty() {
            self.country = rows
                .iter()
                .flat_map(|row| row.chars().chain(std::iter::repeat('.')).take(n))
                .map(|ch| {
                    let id = u64::from(ch.to_digit(36)?);
                    self.countries.iter().find(|c| c.id == id).map(|c| c.colour.clone())
                })
                .collect();
            let water = [style.biomes.get("ocean"), style.biomes.get("lake"), Some(&style.ocean)];
            let ice = style.biomes.get("ice");
            let mut sums = vec![Vec3::ZERO; self.countries.len()];
            for (k, cell) in self.cells.iter_mut().enumerate() {
                match &self.country[k] {
                    Some(colour) => {
                        let (f, j, i) = (k / (n * n), k / n % n, k % n);
                        let at = |v: usize| (2.0 * v as f32 + 1.0) / n as f32 - 1.0;
                        if let Some(c) = self.countries.iter().position(|c| &c.colour == colour) {
                            sums[c] += face_dir(f, at(i), at(j));
                        }
                    }
                    None if water.contains(&Some(&cell.0)) => cell.0 = style.map_sea.clone(),
                    None if Some(&cell.0) == ice => {}
                    None => cell.0 = style.map_land.clone(),
                }
            }
            for (c, sum) in self.countries.iter_mut().zip(sums) {
                c.centre = sum.normalize_or_zero();
            }
        }
        let mut lines = [Vec::new(), Vec::new()];
        for l in borders["lines"].as_array().into_iter().flatten() {
            for s in l["sections"].as_array().into_iter().flatten() {
                let line: Vec<Vec3> = s["points"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|p| {
                        let k = |i: usize| p.get(i).and_then(Value::as_f64).map(|v| v as f32);
                        Some(scene([k(0)?, k(1)?, k(2)?]).normalize_or_zero())
                    })
                    .collect();
                if line.len() >= 2 {
                    lines[usize::from(l["other"] == "sea" || s["kind"] == "coast")].push(line);
                }
            }
        }
        [self.borders, self.coasts] = lines;
        self
    }

    /// Adds the long-distance network from `world.network`: the lines of
    /// the modes the style has a colour for, and the border crossings.
    pub fn with_network(mut self, net: &Value, style: &MinimapStyle) -> Globe {
        let dir = |p: &Value| {
            let k = |i: usize| p.get(i).and_then(Value::as_f64).map(|v| v as f32);
            Some(scene([k(0)?, k(1)?, k(2)?]).normalize_or_zero())
        };
        self.network = net["edges"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| {
                let mode = e["mode"].as_str().filter(|m| *m == "sea" || style.network.contains_key(*m))?;
                let line: Vec<Vec3> = e["points"].as_array()?.iter().filter_map(dir).collect();
                (line.len() >= 2).then(|| (mode.to_owned(), line))
            })
            .collect();
        self.crossings = net["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|n| n["kind"] == "crossing")
            .filter_map(|n| dir(&n["dir"]))
            .collect();
        self
    }

    /// The border lines as flat ribbons of `width` on a sphere of `radius`.
    pub fn border_mesh(&self, radius: f32, width: f32) -> Mesh {
        ribbons(self.borders.iter(), radius, width)
    }

    pub fn coast_mesh(&self, radius: f32, width: f32) -> Mesh {
        ribbons(self.coasts.iter(), radius, width)
    }

    /// The network lines of one mode as ribbons.
    pub fn network_mesh(&self, mode: &str, radius: f32, width: f32) -> Mesh {
        ribbons(self.network.iter().filter(|(m, _)| m == mode).map(|(_, l)| l), radius, width)
    }

    /// The sea routes as dashes: `dash_deg` degrees drawn, as many left out.
    pub fn sea_route_mesh(&self, radius: f32, width: f32, dash_deg: f32) -> Mesh {
        let dash = dash_deg.to_radians().max(1e-3);
        let mut dashes: Vec<Vec<Vec3>> = Vec::new();
        for (_, line) in self.network.iter().filter(|(m, l)| m == "sea" && l.len() >= 2) {
            // `k` counts dashes and gaps along the line, even ones are drawn
            let (mut k, mut travelled) = (0usize, 0.0f32);
            let mut current = vec![line[0]];
            for pair in line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let length = a.angle_between(b);
                let mut done = 0.0f32;
                while length - done > 1e-6 {
                    let next = (k + 1) as f32 * dash;
                    let step = (next - travelled).min(length - done);
                    done += step;
                    travelled += step;
                    let p = a.lerp(b, done / length).normalize_or_zero();
                    if k % 2 == 0 {
                        current.push(p);
                    }
                    if next - travelled <= 1e-6 {
                        if k % 2 == 0 {
                            dashes.push(std::mem::take(&mut current));
                        } else {
                            current = vec![p];
                        }
                        k += 1;
                    }
                }
            }
            if current.len() >= 2 {
                dashes.push(current);
            }
        }
        ribbons(dashes.iter(), radius, width)
    }
}

/// Lines on the globe as flat ribbons of `width` on a sphere of `radius`.
fn ribbons<'a>(lines: impl Iterator<Item = &'a Vec<Vec3>>, radius: f32, width: f32) -> Mesh {
    {
        let mut positions: Vec<[f32; 3]> = Vec::new();
        let mut indices: Vec<u32> = Vec::new();
        for line in lines {
            for pair in line.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let side = a.cross(b - a).normalize_or_zero() * (width / 2.0);
                if side == Vec3::ZERO {
                    continue;
                }
                let base = positions.len() as u32;
                for p in [a - side, a + side, b + side, b - side] {
                    positions.push((p.normalize() * radius).to_array());
                }
                // counter-clockwise seen from outside
                let (p0, p1, p2) = (a - side, a + side, b + side);
                if (p1 - p0).cross(p2 - p0).dot(a) > 0.0 {
                    indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                } else {
                    indices.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
                }
            }
        }
        let normals: Vec<[f32; 3]> = positions.iter().map(|p| Vec3::from(*p).normalize().to_array()).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_indices(Indices::U32(indices))
    }
}

impl Globe {
    /// Sphere of the cells with one flat colour per cell, radius 1 plus
    /// relief. With countries it is the political map: every country a
    /// pastel area in its colour.
    pub fn mesh(&self, palette: &Palette, style: &MinimapStyle) -> Mesh {
        let n = self.n;
        let light = palette.get(&style.map_light).to_linear().to_vec4();
        let colour = |k: usize| match self.country.get(k) {
            Some(Some(c)) => palette.get(c).to_linear().to_vec4().lerp(light, style.country_pastel),
            _ if self.cells[k].0 == style.map_sea && !self.country.is_empty() => {
                palette.get(&style.map_sea).to_linear().to_vec4().lerp(light, style.sea_pastel)
            }
            _ => palette.get(&self.cells[k].0).to_linear().to_vec4(),
        };
        let height = |f: usize, j: usize, i: usize| self.cells[f * n * n + j.min(n - 1) * n + i.min(n - 1)].1;
        // a corner is as high as the highest cell around it on its face
        let corner = |f: usize, j: usize, i: usize| {
            let at = |k: usize| 2.0 * k as f32 / n as f32 - 1.0;
            let h = height(f, j.saturating_sub(1), i.saturating_sub(1))
                .max(height(f, j.saturating_sub(1), i))
                .max(height(f, j, i.saturating_sub(1)))
                .max(height(f, j, i));
            let d = face_dir(f, at(i), at(j));
            (d * (1.0 + style.relief * h), d)
        };
        let cells = 6 * n * n;
        let mut positions = Vec::with_capacity(cells * 4);
        let mut normals = Vec::with_capacity(cells * 4);
        let mut colors = Vec::with_capacity(cells * 4);
        let mut indices: Vec<u32> = Vec::with_capacity(cells * 6);
        for f in 0..6 {
            for j in 0..n {
                for i in 0..n {
                    let base = positions.len() as u32;
                    let c = colour(f * n * n + j * n + i).to_array();
                    let quad = [corner(f, j, i), corner(f, j, i + 1), corner(f, j + 1, i + 1), corner(f, j + 1, i)];
                    for (p, d) in quad {
                        positions.push(p.to_array());
                        normals.push(d.to_array());
                        colors.push(c);
                    }
                    // outward winding: counter-clockwise seen from outside
                    let (pa, pb, pc) = (quad[0].0, quad[1].0, quad[2].0);
                    if (pb - pa).cross(pc - pa).dot(pa) > 0.0 {
                        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
                    } else {
                        indices.extend([base, base + 2, base + 1, base, base + 3, base + 2]);
                    }
                }
            }
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32(indices))
    }
}

/// State of the minimap.
#[derive(Resource)]
pub struct Minimap {
    /// Camera place: around the north axis, above the equator, distance in
    /// globe radii.
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub distance: f32,
    pub collapsed: bool,
    /// Whether the long-distance network shows.
    pub network: bool,
    /// The image the globe camera draws into (screenshot target `minimap`).
    pub image: Handle<Image>,
    pub globe: Globe,
    /// City shown in the view.
    pub current: Option<u64>,
    drag: Option<Drag>,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    moved_px: f32,
}

/// The globe image node; its cursor position drives dragging and picking.
#[derive(Component)]
pub struct GlobeImage;

#[derive(Component)]
pub struct GlobeCamera;

/// Globe meshes of the running game, rebuilt with it.
#[derive(Component)]
struct GlobePart;

/// Name of a country over the globe image, at this place of the globe.
#[derive(Component)]
pub struct GlobeLabel(pub Vec3);

/// Lines and crossings of the network: shown with `Minimap::network`.
#[derive(Component)]
pub struct NetworkPart;

/// What a click on the globe does.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    /// Open this city in the view.
    City(u64),
    /// Turn the globe to this place (unit vector).
    Centre(Vec3),
    Nothing,
}

impl Minimap {
    fn eye(&self) -> Vec3 {
        let (y, p) = (self.yaw_deg.to_radians(), self.pitch_deg.to_radians());
        Vec3::new(p.cos() * y.sin(), p.sin(), p.cos() * y.cos()) * self.distance
    }

    pub fn camera_transform(&self) -> Transform {
        Transform::from_translation(self.eye()).looking_at(Vec3::ZERO, Vec3::Y)
    }

    /// Turns the globe so that `dir` faces the camera.
    pub fn centre_on(&mut self, dir: Vec3) {
        let d = dir.normalize_or_zero();
        self.pitch_deg = d.y.clamp(-1.0, 1.0).asin().to_degrees();
        self.yaw_deg = d.x.atan2(d.z).to_degrees();
    }

    /// Where a point of the globe lands in the image: `u`, `v` from -0.5
    /// to 0.5 (v down), and whether it faces the camera.
    pub fn project(&self, dir: Vec3, fov_deg: f32) -> (Vec2, bool) {
        let cam = self.camera_transform();
        let local = cam.compute_affine().inverse().transform_point3(dir);
        let k = (fov_deg.to_radians() / 2.0).tan() * -local.z.min(-1e-4);
        let uv = Vec2::new(local.x / k / 2.0, -local.y / k / 2.0);
        let eye = self.eye();
        (uv, dir.dot(eye) > 1.0)
    }

    /// The globe point under `uv` (image coordinates as in `project`).
    pub fn hit(&self, uv: Vec2, fov_deg: f32) -> Option<Vec3> {
        let cam = self.camera_transform();
        let k = (fov_deg.to_radians() / 2.0).tan();
        let ray = cam.rotation * Vec3::new(uv.x * 2.0 * k, -uv.y * 2.0 * k, -1.0).normalize();
        let o = cam.translation;
        // |o + t ray| = 1
        let b = o.dot(ray);
        let c = o.length_squared() - 1.0;
        let disc = b * b - c;
        (disc >= 0.0).then(|| (o + ray * (-b - disc.sqrt())).normalize())
    }

    pub fn pick(&self, uv: Vec2, style: &MinimapStyle) -> Pick {
        let Some(at) = self.hit(uv, style.fov_deg) else {
            return Pick::Nothing;
        };
        let near = self
            .globe
            .cities
            .iter()
            .map(|c| (c.dir.angle_between(at).to_degrees(), c.id))
            .filter(|(a, _)| *a <= style.pick_deg)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match near {
            Some((_, id)) => Pick::City(id),
            None => Pick::Centre(at),
        }
    }

    pub fn state(&self, style: &MinimapStyle) -> Value {
        let cities: Vec<Value> = self
            .globe
            .cities
            .iter()
            .map(|c| {
                let (uv, visible) = self.project(c.dir, style.fov_deg);
                json!({"city": c.id, "name": c.name, "u": uv.x, "v": uv.y, "visible": visible})
            })
            .collect();
        json!({
            "yaw_deg": self.yaw_deg,
            "pitch_deg": self.pitch_deg,
            "distance": self.distance,
            "collapsed": self.collapsed,
            "current": self.current,
            "source": self.globe.source,
            "cities": cities,
            "countries": self.globe.countries.iter().map(|c| json!({
                "country": c.id, "name": c.name, "code": c.code, "colour": c.colour,
            })).collect::<Vec<_>>(),
            "political": !self.globe.country.is_empty(),
            "coast_lines": self.globe.coasts.len(),
            "labels": self.globe.countries.iter().filter(|c| c.centre != Vec3::ZERO).map(|c| {
                let (uv, visible) = self.project(c.centre, style.fov_deg);
                json!({"country": c.id, "name": c.name, "u": uv.x, "v": uv.y, "visible": visible})
            }).collect::<Vec<_>>(),
            "network": self.network,
            "network_lines": self.globe.network.len(),
            "crossings": self.globe.crossings.len(),
            "border_lines": self.globe.borders.len(),
        })
    }
}

/// Acts on a pick: another city rebuilds the view, elsewhere the globe turns.
fn apply_pick(map: &mut Minimap, pick: &Pick, commands: &mut Commands) {
    match *pick {
        Pick::City(id) if map.current != Some(id) => {
            info!(system = "client", city = id, "minimap: open city");
            commands.insert_resource(PendingRestart(Restart::City(id)));
        }
        Pick::City(id) => {
            if let Some(c) = map.globe.cities.iter().find(|c| c.id == id) {
                let dir = c.dir;
                map.centre_on(dir);
            }
        }
        Pick::Centre(dir) => map.centre_on(dir),
        Pick::Nothing => {}
    }
}

fn client(name: &str) -> Intent {
    Intent::Client { name: name.into(), args: json!({}) }
}

/// Camera and image of the globe, and the panel at the bottom right.
pub fn spawn(mut commands: Commands, style: Res<WorldStyle>, mut images: ResMut<Assets<Image>>) {
    let s = &style.minimap;
    let px = (s.size_px * 2.0) as u32;
    let mut image = Image::new_target_texture(px, px, TextureFormat::Rgba8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let image = images.add(image);
    let map = Minimap {
        yaw_deg: 0.0,
        pitch_deg: 20.0,
        distance: s.distance,
        collapsed: false,
        network: false,
        image: image.clone(),
        globe: Globe::default(),
        current: None,
        drag: None,
    };
    commands
        .spawn((
            Camera3d::default(),
            // a printed map keeps its colours as they are
            bevy::core_pipeline::tonemapping::Tonemapping::None,
            bevy::core_pipeline::tonemapping::DebandDither::Disabled,
            Camera {
                order: -1,
                clear_color: ClearColorConfig::Custom(Color::NONE),
                ..default()
            },
            RenderTarget::from(image.clone()),
            Projection::Perspective(PerspectiveProjection {
                fov: s.fov_deg.to_radians(),
                near: 0.05,
                far: 50.0,
                ..default()
            }),
            map.camera_transform(),
            RenderLayers::layer(LAYER),
            GlobeCamera,
            KeepOnRestart,
            Name::new("minimap camera"),
        ))
        ;
    commands.insert_resource(map);

    // HUD style like the ranking: dark title plate with the country, slanted
    // to the left, over a light body.
    commands
        .spawn((
            UiElement::new(ui_id(PANEL), K::Panel),
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(s.margin_px),
                bottom: Val::Px(s.margin_px),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                ..default()
            },
        ))
        .with_children(|p| {
            p.spawn(hud_plate(HudTone::Dark)).with_children(|r| {
                r.spawn(hud_slant(HudTone::Dark, SlantSide::Left));
                r.spawn((UiElement::new(ui_id(COUNTRY_FLAG), K::Label), icon("flag", ColorToken::Region(0))));
                r.spawn(hud_text(Some(ui_id(COUNTRY)), HudTone::Dark, Label::Name(String::new()), FontSize::M, FontWeight::Bold));
            });
            // Like the ranking: a light body under the title, globe (folds
            // away) above a row of round buttons.
            p.spawn(hud_plate(HudTone::Light))
                .entry::<Node>()
                .and_modify(|mut n| n.flex_direction = FlexDirection::Column)
                .entity()
                .with_children(|body| {
                    body.spawn((UiElement::new(ui_id(BODY), K::Panel), Node::default())).with_children(|b| {
                        b.spawn((
                            UiElement::new(ui_id(GLOBE), K::Chart),
                            ImageNode::new(image),
                            Node {
                                width: Val::Px(s.size_px),
                                height: Val::Px(s.size_px),
                                ..default()
                            },
                            RelativeCursorPosition::default(),
                            GlobeImage,
                        ));
                    });
                    body.spawn(row()).with_children(|r| {
                        r.spawn(hud_button(ui_id(HOME), "crosshair", t("ui-minimap-home"), client("minimap.home")));
                        r.spawn(hud_button(ui_id(ZOOM_IN), "plus", t("ui-minimap-zoom-in"), client("minimap.zoom_in")));
                        r.spawn(hud_button(ui_id(ZOOM_OUT), "minus", t("ui-minimap-zoom-out"), client("minimap.zoom_out")));
                        r.spawn(hud_button(ui_id(NETWORK), "path", t("ui-minimap-network"), client("minimap.network")));
                        r.spawn(hud_button(ui_id(COLLAPSE), "globe-hemisphere-east", t("ui-minimap-collapse"), client("minimap.collapse")));
                    });
                });
        });
}

/// Builds the globe of a game that just started (new game or other city).
pub fn rebuild(world: &mut World) {
    let style = world.resource::<WorldStyle>().minimap.clone();
    let palette = world.resource::<Palette>().clone();
    let Some(link) = world.get_resource::<GameLink>() else {
        return;
    };
    let current = link.city;
    let globe = match link.query("world.globe", &json!({"n": style.grid_n})).ok().and_then(|v| Globe::from_query(&v, &style)) {
        Some(g) => g,
        None => Globe::from_cities(
            &link.query("city.list", &json!({})).unwrap_or_default(),
            &link.query("country.list", &json!({})).unwrap_or_default(),
            &style,
        ),
    };
    // the minimap globe always shows the political view
    let globe = if globe.source == "world.globe" {
        let ask = |name: &str, args: Value| link.query(name, &args).unwrap_or_default();
        globe.with_countries(
            &ask("world.countries", json!({})),
            &ask("world.globe", json!({"n": style.grid_n, "layer": "country"})),
            &ask("world.borders", json!({"level": style.border_level, "coast": true})),
            &style,
        )
        .with_network(&ask("world.network", json!({})), &style)
    } else {
        globe
    };
    let show_network = world.get_resource::<Minimap>().is_some_and(|m| m.network);
    let old: Vec<Entity> = world.query_filtered::<Entity, With<GlobePart>>().iter(world).collect();
    for e in old {
        world.entity_mut(e).despawn();
    }
    let mesh = world.resource_mut::<Assets<Mesh>>().add(globe.mesh(&palette, &style));
    let coast_mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(globe.coast_mesh(1.0 + style.relief + style.border_lift, style.coast_width));
    let sea_mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(globe.sea_route_mesh(1.0 + style.border_lift, style.sea_width, style.sea_dash_deg));
    let lines = world
        .resource_mut::<Assets<Mesh>>()
        .add(globe.border_mesh(1.0 + style.relief + style.border_lift, style.border_width));
    let mut materials = world.resource_mut::<Assets<StandardMaterial>>();
    // a printed map: the colours show as they are, the night is a shade
    let ground = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        ..default()
    });
    let night = materials.add(StandardMaterial {
        base_color: palette.get(&style.night).with_alpha(style.night_alpha),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        ..default()
    });
    let unlit = |materials: &mut Assets<StandardMaterial>, id: &str, alpha: f32| {
        materials.add(StandardMaterial {
            base_color: palette.get(id).with_alpha(alpha),
            unlit: true,
            alpha_mode: if alpha < 1.0 { AlphaMode::Blend } else { AlphaMode::Opaque },
            ..default()
        })
    };
    let dot = unlit(&mut materials, &style.city, 1.0);
    let here = unlit(&mut materials, &style.city_here, 1.0);
    let border = unlit(&mut materials, &style.border, 1.0);
    let crossing = unlit(&mut materials, &style.crossing, 1.0);
    let coast = unlit(&mut materials, &style.coast, 1.0);
    let sea_route = unlit(&mut materials, &style.sea_route, 1.0);
    let mut air = StandardMaterial {
        base_color: palette.get(&style.atmosphere).with_alpha(style.atmosphere_alpha),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: Some(Face::Front),
        ..default()
    };
    air.double_sided = false;
    let air = materials.add(air);
    let mut meshes = world.resource_mut::<Assets<Mesh>>();
    let sphere = meshes.add(Sphere::new(1.0).mesh().uv(48, 24));
    let layer = RenderLayers::layer(LAYER);
    world.spawn((Mesh3d(mesh), MeshMaterial3d(ground), Transform::IDENTITY, layer.clone(), GlobePart, KeepOnRestart, Name::new("minimap globe")));
    let shown = if show_network { Visibility::Inherited } else { Visibility::Hidden };
    let lift = 1.0 + style.relief + style.border_lift * 2.0;
    for (mode, colour) in &style.network {
        if !globe.network.iter().any(|(m, _)| m == mode) {
            continue;
        }
        let mesh = world.resource_mut::<Assets<Mesh>>().add(globe.network_mesh(mode, lift, style.network_width));
        let mat = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
            base_color: palette.get(colour),
            unlit: true,
            ..default()
        });
        world.spawn((Mesh3d(mesh), MeshMaterial3d(mat), Transform::IDENTITY, shown, layer.clone(), GlobePart, NetworkPart, KeepOnRestart, Name::new(format!("minimap network {mode}"))));
    }
    for c in &globe.crossings {
        world.spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(crossing.clone()),
            Transform::from_translation(*c * lift).with_scale(Vec3::splat(style.crossing_radius)),
            shown,
            layer.clone(),
            GlobePart,
            NetworkPart,
            KeepOnRestart,
        ));
    }
    if !globe.coasts.is_empty() {
        world.spawn((Mesh3d(coast_mesh), MeshMaterial3d(coast), Transform::IDENTITY, layer.clone(), GlobePart, KeepOnRestart, Name::new("minimap coast")));
    }
    if globe.network.iter().any(|(m, _)| m == "sea") {
        world.spawn((Mesh3d(sea_mesh), MeshMaterial3d(sea_route), Transform::IDENTITY, layer.clone(), GlobePart, KeepOnRestart, Name::new("minimap sea routes")));
    }
    // the names of the countries lie over the globe image
    let image = world.query_filtered::<Entity, With<GlobeImage>>().iter(world).next();
    for c in globe.countries.iter().filter(|c| c.centre != Vec3::ZERO) {
        let label = world
            .spawn((
                Node { position_type: PositionType::Absolute, width: Val::Px(0.0), height: Val::Px(0.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                GlobeLabel(c.centre),
                GlobePart,
                KeepOnRestart,
            ))
            .with_children(|l| {
                l.spawn((
                    named_text(ui_id(&format!("hud.minimap.label_{}", c.id)), UiText::new(Label::Name(c.name.clone())).size(FontSize::Xs).weight(FontWeight::Bold)),
                    TextLayout::no_wrap(),
                ));
            })
            .id();
        if let Some(image) = image {
            world.entity_mut(image).add_child(label);
        }
    }
    if !globe.borders.is_empty() {
        world.spawn((Mesh3d(lines), MeshMaterial3d(border), Transform::IDENTITY, layer.clone(), GlobePart, KeepOnRestart, Name::new("minimap borders")));
    }
    let shade = world.resource_mut::<Assets<Mesh>>().add(night_mesh());
    world.spawn((
        Mesh3d(shade),
        MeshMaterial3d(night),
        Transform::from_scale(Vec3::splat(style.night_scale)),
        layer.clone(),
        GlobePart,
        GlobeSun,
        KeepOnRestart,
        Name::new("minimap night"),
    ));
    world.spawn((
        Mesh3d(sphere.clone()),
        MeshMaterial3d(air),
        Transform::from_scale(Vec3::splat(style.atmosphere_scale)),
        layer.clone(),
        GlobePart,
        KeepOnRestart,
    ));
    for c in &globe.cities {
        let is_here = c.id == current;
        let r = style.dot_radius * if is_here { style.here_scale } else if c.capital { style.capital_scale } else { 1.0 };
        world.spawn((
            Mesh3d(sphere.clone()),
            MeshMaterial3d(if is_here { here.clone() } else { dot.clone() }),
            Transform::from_translation(c.dir * (1.0 + style.relief)).with_scale(Vec3::splat(r)),
            layer.clone(),
            GlobePart,
            KeepOnRestart,
            Name::new(format!("minimap city {}", c.id)),
        ));
    }
    let here_dir = globe.cities.iter().find(|c| c.id == current).map(|c| c.dir);
    // name, code and colour of the country the shown city lies in
    let home = globe
        .cities
        .iter()
        .find(|c| c.id == current)
        .and_then(|c| globe.countries.iter().find(|k| Some(k.id) == c.country))
        .cloned();
    let label = Label::Name(home.as_ref().map(|c| format!("{} · {}", c.name, c.code)).unwrap_or_default());
    let mut texts = world.query::<(&UiElement, &mut UiText)>();
    for (el, mut text) in texts.iter_mut(world) {
        if el.id.as_ref() == Some(&ui_id(COUNTRY)) && text.label != label {
            text.label = label.clone();
        }
    }
    let mut icons = world.query::<(&UiElement, &mut UiIcon)>();
    for (el, mut icon) in icons.iter_mut(world) {
        if el.id.as_ref() == Some(&ui_id(COUNTRY_FLAG)) {
            icon.color = home.as_ref().map_or(ColorToken::TextSecondary, |c| ColorToken::Region(c.index));
        }
    }
    let mut map = world.resource_mut::<Minimap>();
    map.globe = globe;
    map.current = Some(current);
    if let Some(d) = here_dir {
        map.centre_on(d);
    }
}

/// Whether the pointer is free for the city camera (not on the globe, not
/// dragging it).
pub fn pointer_free(map: Option<Res<Minimap>>, images: Query<&RelativeCursorPosition, With<GlobeImage>>) -> bool {
    let over = images.iter().any(|r| r.cursor_over());
    !over && map.is_none_or(|m| m.drag.is_none())
}

/// Drag to turn, click to pick.
pub fn input(
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    style: Res<WorldStyle>,
    images: Query<&RelativeCursorPosition, With<GlobeImage>>,
    mut map: ResMut<Minimap>,
    mut commands: Commands,
) {
    let s = &style.minimap;
    let Ok(cursor) = images.single() else {
        return;
    };
    if buttons.just_pressed(MouseButton::Left) && cursor.cursor_over() && !map.collapsed {
        map.drag = Some(Drag { moved_px: 0.0 });
    }
    let Some(mut drag) = map.drag else {
        return;
    };
    if buttons.pressed(MouseButton::Left) {
        drag.moved_px += motion.delta.length();
        let k = s.drag_deg_per_px * map.distance / s.distance;
        map.yaw_deg -= motion.delta.x * k;
        map.pitch_deg = (map.pitch_deg + motion.delta.y * k).clamp(-s.max_pitch_deg, s.max_pitch_deg);
        map.drag = Some(drag);
    }
    if buttons.just_released(MouseButton::Left) {
        map.drag = None;
        if drag.moved_px < s.click_px
            && let Some(uv) = cursor.normalized
        {
            let pick = map.pick(uv, s);
            apply_pick(&mut map, &pick, &mut commands);
        }
    }
}

/// Buttons of the panel.
pub fn commands(
    mut activated: MessageReader<UiActivatedMsg>,
    style: Res<WorldStyle>,
    mut map: ResMut<Minimap>,
    mut nodes: Query<(&UiElement, &mut Node)>,
    mut network: Query<&mut Visibility, With<NetworkPart>>,
    buttons: Query<(Entity, &UiElement)>,
    mut cmd: Commands,
) {
    let s = &style.minimap;
    for UiActivatedMsg(a) in activated.read() {
        let Intent::Client { name, .. } = &a.intent else {
            continue;
        };
        match name.as_str() {
            "minimap.home" => {
                let here = map.current.and_then(|id| map.globe.cities.iter().find(|c| c.id == id)).map(|c| c.dir);
                if let Some(d) = here {
                    map.centre_on(d);
                }
                map.distance = s.distance;
            }
            "minimap.zoom_in" => map.distance = (map.distance / s.zoom_step).max(s.min_distance),
            "minimap.zoom_out" => map.distance = (map.distance * s.zoom_step).min(s.max_distance),
            "minimap.network" => {
                map.network = !map.network;
                for mut v in &mut network {
                    *v = if map.network { Visibility::Inherited } else { Visibility::Hidden };
                }
                // The button stays highlighted while the network is shown.
                let id = ui_id(NETWORK);
                for (e, el) in &buttons {
                    if el.id.as_ref() == Some(&id) {
                        if map.network {
                            cmd.entity(e).try_insert(bevy::ui::Checked);
                        } else {
                            cmd.entity(e).try_remove::<bevy::ui::Checked>();
                        }
                    }
                }
            }
            "minimap.collapse" => {
                map.collapsed = !map.collapsed;
                let body = ui_id(BODY);
                for (el, mut node) in &mut nodes {
                    if el.id.as_ref() == Some(&body) {
                        node.display = if map.collapsed { Display::None } else { Display::Flex };
                    }
                }
            }
            _ => {}
        }
    }
}

/// Puts the globe camera where the minimap state says.
pub fn place_camera(map: Res<Minimap>, mut cams: Query<(&mut Transform, &mut Camera), With<GlobeCamera>>) {
    if !map.is_changed() {
        return;
    }
    for (mut t, mut cam) in &mut cams {
        *t = map.camera_transform();
        // a folded map draws nothing
        cam.is_active = !map.collapsed;
    }
}

/// A name whose middle lies further from the middle of the image than this
/// share of its size would stick out of it.
const LABEL_REACH: f32 = 0.36;

/// Keeps the names of the countries over their land while the globe
/// turns; names on the far side and at the rim are hidden.
pub fn labels(map: Res<Minimap>, style: Res<WorldStyle>, mut labels: Query<(&GlobeLabel, &mut Node, &mut Visibility)>) {
    if !map.is_changed() {
        return;
    }
    let s = &style.minimap;
    for (label, mut node, mut vis) in &mut labels {
        let (uv, front) = map.project(label.0, s.fov_deg);
        let rim = label.0.dot(map.eye().normalize_or_zero()) < 0.45;
        let inside = uv.abs().max_element() < LABEL_REACH;
        *vis = if front && !rim && inside && !map.collapsed { Visibility::Inherited } else { Visibility::Hidden };
        node.left = Val::Px((uv.x + 0.5) * s.size_px);
        node.top = Val::Px((uv.y + 0.5) * s.size_px);
    }
}

/// Marks the night shade of the globe, which `sun` turns away from the sun.
#[derive(Component)]
pub struct GlobeSun;

/// Half a unit sphere around -Z: the night side, as seen along the sun's rays.
fn night_mesh() -> Mesh {
    const RINGS: u32 = 8;
    const SEGMENTS: u32 = 48;
    let mut positions = vec![[0.0, 0.0, -1.0]];
    for r in 1..=RINGS {
        let (sin, cos) = (r as f32 / RINGS as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
        for s in 0..SEGMENTS {
            let a = s as f32 / SEGMENTS as f32 * std::f32::consts::TAU;
            positions.push([sin * a.cos(), sin * a.sin(), -cos]);
        }
    }
    let at = |r: u32, s: u32| 1 + (r - 1) * SEGMENTS + s % SEGMENTS;
    let mut indices = Vec::new();
    for s in 0..SEGMENTS {
        indices.extend([0, at(1, s), at(1, s + 1)]);
        for r in 1..RINGS {
            indices.extend([at(r, s), at(r + 1, s), at(r + 1, s + 1), at(r, s), at(r + 1, s + 1), at(r, s + 1)]);
        }
    }
    let normals = positions.clone();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_indices(Indices::U32(indices))
}

/// Where the sun stands over the globe (unit vector towards it, scene axes)
/// when the shown city has local time `hour`: over the equator, on the
/// city's meridian at noon, moving west by 15 degrees an hour. Until the
/// game names local times and the sun itself, the clock of the view counts
/// as the local time of the shown city.
pub fn sun_dir(here: Vec3, hour: f32) -> Vec3 {
    let flat = Vec3::new(here.x, 0.0, here.z).normalize_or(Vec3::X);
    Quat::from_rotation_y(-(hour - 12.0) * 15f32.to_radians()) * flat
}

/// Direction to the sun in the scene frame of the globe, from the game
/// (`world.summary` sun_dir, planet frame in millionths). Read a few times a
/// second, it moves 15° an hour.
#[derive(Resource, Default)]
pub struct SunFromGame(pub Option<Vec3>);

pub fn follow_sun(
    time: Res<Time>,
    link: Option<Res<super::GameLink>>,
    mut sun: ResMut<SunFromGame>,
    mut since: Local<f32>,
) {
    *since += time.delta_secs();
    if *since < SUN_READ_S && sun.0.is_some() {
        return;
    }
    *since = 0.0;
    let Some(link) = link else {
        return;
    };
    let summary = link.query("world.summary", &serde_json::json!({})).unwrap_or_default();
    let k = |i: usize| summary["sun_dir"][i].as_f64().map(|v| v as f32 / 1_000_000.0);
    sun.0 = (|| Some(scene([k(0)?, k(1)?, k(2)?]).normalize_or_zero()))().filter(|d| d.length_squared() > 0.5);
}

/// Seconds between two readings of the sun's direction from the game.
const SUN_READ_S: f32 = 0.5;

/// Turns the globe's night shade with the time of day, so the line between
/// day and night shows on the minimap: the game's sun, or while the view is
/// held at an hour (`world.daylight`) the sun of that local hour.
pub fn sun(
    map: Res<Minimap>,
    day: Res<super::daylight::Daylight>,
    game: Res<SunFromGame>,
    mut lights: Query<&mut Transform, With<GlobeSun>>,
) {
    let held = day.hour_override.is_some();
    let towards = match game.0 {
        Some(d) if !held => d,
        _ => {
            let Some(here) = map.current.and_then(|c| map.globe.cities.iter().find(|g| g.id == c)).map(|g| g.dir) else {
                return;
            };
            sun_dir(here, day.hour)
        }
    };
    for mut t in &mut lights {
        t.rotation = Transform::default().looking_to(-towards, Vec3::Y).rotation;
    }
}

/// `minimap.click` of the control port: like a click at `uv` on the globe.
pub fn click(world: &mut World, uv: Vec2) -> Option<Value> {
    let style = world.get_resource::<WorldStyle>()?.minimap.clone();
    let pick = world.get_resource::<Minimap>()?.pick(uv, &style);
    world.resource_scope(|world, mut map: Mut<Minimap>| {
        let mut queue = bevy::ecs::world::CommandQueue::default();
        let mut commands = Commands::new(&mut queue, world);
        apply_pick(&mut map, &pick, &mut commands);
        queue.apply(world);
    });
    let result = match pick {
        Pick::City(id) => json!({"action": "city", "city": id}),
        Pick::Centre(d) => json!({"action": "centre", "dir": [d.x, d.y, d.z]}),
        Pick::Nothing => json!({"action": "none"}),
    };
    Some(result)
}

/// `minimap.rotate`: sets the camera place; missing values stay.
pub fn rotate(world: &mut World, yaw_deg: Option<f32>, pitch_deg: Option<f32>, distance: Option<f32>) -> Option<Value> {
    let style = world.get_resource::<WorldStyle>()?.minimap.clone();
    let mut map = world.get_resource_mut::<Minimap>()?;
    if let Some(y) = yaw_deg {
        map.yaw_deg = y;
    }
    if let Some(p) = pitch_deg {
        map.pitch_deg = p.clamp(-style.max_pitch_deg, style.max_pitch_deg);
    }
    if let Some(d) = distance {
        map.distance = d.clamp(style.min_distance, style.max_distance);
    }
    Some(map.state(&style))
}

pub fn state(world: &mut World) -> Option<Value> {
    let style = world.get_resource::<WorldStyle>()?.minimap.clone();
    Some(world.get_resource::<Minimap>()?.state(&style))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style() -> MinimapStyle {
        WorldStyle::builtin().unwrap().minimap
    }

    fn map(globe: Globe) -> Minimap {
        Minimap {
            yaw_deg: 0.0,
            pitch_deg: 0.0,
            distance: style().distance,
            collapsed: false,
            network: false,
            image: Handle::default(),
            globe,
            current: Some(0),
            drag: None,
        }
    }

    #[test]
    fn face_centres_are_the_axes_and_north_is_up() {
        assert!(face_dir(0, 0.0, 0.0).abs_diff_eq(Vec3::X, 1e-6));
        assert!(face_dir(4, 0.0, 0.0).abs_diff_eq(Vec3::Y, 1e-6), "planet +z is north, up in the scene");
        // the corner of a face lies on the diagonal of the cube
        let c = face_dir(0, 1.0, 1.0);
        assert!((c.x - c.y).abs() < 1e-5 && (c.x - (1.0f32 / 3.0).sqrt()).abs() < 1e-5);
    }

    #[test]
    fn globes_read_the_query_and_fall_back_to_the_cities() {
        let s = style();
        let rows: Vec<String> = (0..2).map(|_| "ot".to_owned()).collect();
        let faces: Vec<Value> = (0..6).map(|_| json!({"rows": rows, "height_dm": [0, 9000, 0, 30000]})).collect();
        let v = json!({"n": 2, "faces": faces, "max_height_dm": 30000,
            "cities": [{"city": 3, "name": "Nono", "dir": [0, 0, 1_000_000], "capital": true}]});
        let g = Globe::from_query(&v, &s).expect("globe");
        assert_eq!((g.n, g.cells.len(), g.source), (2, 24, "world.globe"));
        assert_eq!(g.cells[0].0, s.ocean);
        assert_eq!(g.cells[1].0, s.biomes["temperate"]);
        assert!((g.cells[3].1 - 1.0).abs() < 1e-6);
        assert!(g.cities[0].dir.abs_diff_eq(Vec3::Y, 1e-6) && g.cities[0].capital);
        // the game sends the heights as rows
        let faces: Vec<Value> = (0..6).map(|_| json!({"rows": rows, "height_dm": [[0, 9000], [0, 30000]]})).collect();
        let v = json!({"n": 2, "faces": faces, "max_height_dm": 30000});
        let rows_g = Globe::from_query(&v, &s).expect("globe");
        assert!((rows_g.cells[1].1 - 0.3).abs() < 1e-6 && (rows_g.cells[3].1 - 1.0).abs() < 1e-6);
        // stand-in: land around the cities
        let cities = json!({"cities": [{"city": 0, "name": "A", "face": 2, "x": 0, "y": 0, "country": 0}]});
        let countries = json!({"countries": [{"country": 0, "biome": "arid"}]});
        let g = Globe::from_cities(&cities, &countries, &s);
        assert_eq!(g.cells.len(), 6 * s.grid_n * s.grid_n);
        assert!(g.cells.iter().any(|c| c.0 == s.biomes["arid"]) && g.cells.iter().any(|c| c.0 == s.ocean));
        assert!(g.cities[0].dir.abs_diff_eq(face_dir(2, 0.0, 0.0), 1e-6));
    }

    #[test]
    fn countries_tint_their_land_and_borders_become_ribbons_facing_outwards() {
        let s = style();
        let palette = Palette::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let rows: Vec<String> = (0..2).map(|_| "ot".to_owned()).collect();
        let faces: Vec<Value> = (0..6).map(|_| json!({"rows": rows})).collect();
        let layer_rows: Vec<String> = (0..2).map(|_| ".1".to_owned()).collect();
        let layer: Vec<Value> = (0..6).map(|_| json!({"rows": layer_rows})).collect();
        let countries = json!({"colours": 6, "countries": [
            {"country": 0, "name": "Aa", "code": "AAA", "colour": 4},
            {"country": 1, "name": "Bb", "code": "BBB", "colour": 2}]});
        let borders = json!({"lines": [
            {"country": 0, "other": 1, "sections": [
                {"kind": "open", "points": [[1_000_000, 0, 0], [900_000, 300_000, 0], [800_000, 500_000, 100_000]]},
                {"kind": "coast", "points": [[0, 1_000_000, 0], [0, 900_000, 300_000]]}]},
            {"country": 0, "other": "sea", "sections": [{"kind": "open", "points": [[0, 0, 1_000_000], [0, 300_000, 900_000]]}]}]});
        let plain = Globe::from_query(&json!({"n": 2, "faces": faces}), &s).expect("globe");
        let g = plain.clone().with_countries(&countries, &json!({"n": 2, "faces": layer}), &borders, &s);
        assert_eq!((g.countries[1].index, &g.countries[1].colour), (2, &s.countries[2]));
        // the UI tokens name the same six colours as the palette ids here
        let tokens = crate::tokens::builtin();
        for (i, id) in s.countries.iter().enumerate() {
            let c = palette.get(id).to_srgba();
            let t = tokens.color(ColorToken::Region(i as u8));
            let byte = |v: f32| (v * 255.0).round() as u8;
            assert_eq!((byte(c.red), byte(c.green), byte(c.blue)), (t.r, t.g, t.b), "country colour {i} ({id})");
        }
        assert_eq!(g.country.len(), 24);
        assert_eq!((&g.country[0], &g.country[1]), (&None, &Some(s.countries[2].clone())));
        // the land border is a border, the coast and the line to the sea are coast
        assert_eq!((g.borders.len(), g.coasts.len()), (1, 2));
        assert_eq!(g.borders[0].len(), 3);
        // sea and land without a country take the paper colours, names sit on the land
        assert_eq!(g.cells[0].0, s.map_sea);
        assert!(g.countries[1].centre.length() > 0.99 && g.countries[0].centre == Vec3::ZERO);
        let colours = |g: &Globe| match g.mesh(&palette, &s).attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(bevy::mesh::VertexAttributeValues::Float32x4(c)) => c.clone(),
            _ => panic!("colours"),
        };
        assert_ne!(colours(&plain), colours(&g), "country colours show on the land");
        let m = g.border_mesh(1.01, s.border_width);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("positions")
        };
        let Some(Indices::U32(idx)) = m.indices() else { panic!("indices") };
        assert_eq!((p.len(), idx.len()), (8, 12));
        for t in idx.chunks(3) {
            let (a, b, c) = (Vec3::from(p[t[0] as usize]), Vec3::from(p[t[1] as usize]), Vec3::from(p[t[2] as usize]));
            assert!((b - a).cross(c - a).dot(a) > 0.0);
            assert!((a.length() - 1.01).abs() < 1e-4);
        }
        // the network: lines of the modes with a colour, crossings as dots
        let net = json!({"nodes": [
                {"kind": "town", "dir": [1_000_000, 0, 0]},
                {"kind": "crossing", "dir": [0, 1_000_000, 0]}],
            "edges": [
                {"mode": "road", "points": [[1_000_000, 0, 0], [0, 1_000_000, 0]]},
                {"mode": "rail", "points": [[1_000_000, 0, 0], [900_000, 0, 300_000], [0, 0, 1_000_000]]},
                {"mode": "air"}]});
        let g = g.with_network(&net, &s);
        assert_eq!((g.network.len(), g.crossings.len()), (2, 1));
        assert!(g.crossings[0].abs_diff_eq(scene([0.0, 1.0, 0.0]), 1e-6));
        assert_eq!(g.network_mesh("rail", 1.0, 0.01).count_vertices(), 8);
        assert_eq!(g.network_mesh("air", 1.0, 0.01).count_vertices(), 0);
        // sea routes are dashes by length: ten degrees with dashes of two are three dashes
        let mut g = g;
        g.network.push(("sea".into(), vec![Vec3::X, Quat::from_rotation_y(10f32.to_radians()) * Vec3::X]));
        assert_eq!(g.sea_route_mesh(1.0, 0.01, 2.0).count_vertices(), 3 * 4);
        // a layer of another size is ignored instead of colouring wrong cells
        let off = plain.with_countries(&countries, &json!({"n": 4, "faces": []}), &json!({}), &s);
        assert!(off.country.is_empty() && off.borders.is_empty());
    }

    #[test]
    fn the_sun_stands_over_the_city_at_noon_and_moves_west() {
        let here = Vec3::new(0.0, 0.5, -1.0).normalize();
        assert!(sun_dir(here, 12.0).distance(Vec3::new(0.0, 0.0, -1.0)) < 1e-5);
        // six hours later a quarter turn on; at midnight on the far side
        assert!(sun_dir(here, 18.0).dot(Vec3::new(0.0, 0.0, -1.0)).abs() < 1e-5);
        assert!(sun_dir(here, 0.0).distance(Vec3::new(0.0, 0.0, 1.0)) < 1e-5);
    }

    #[test]
    fn the_globe_mesh_faces_outwards() {
        let s = style();
        let palette = Palette::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let g = Globe::from_cities(&json!({"cities": []}), &json!({}), &s);
        let m = g.mesh(&palette, &s);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION) else {
            panic!("positions")
        };
        let Some(Indices::U32(idx)) = m.indices() else { panic!("indices") };
        for t in idx.chunks(3) {
            let (a, b, c) = (Vec3::from(p[t[0] as usize]), Vec3::from(p[t[1] as usize]), Vec3::from(p[t[2] as usize]));
            assert!((b - a).cross(c - a).dot(a) > 0.0);
        }
    }

    #[test]
    fn clicks_hit_the_globe_and_pick_the_nearest_city() {
        let s = style();
        let near = face_dir(0, 0.1, 0.0);
        let globe = Globe {
            cities: vec![
                GlobeCity { id: 0, name: "A".into(), dir: Vec3::Z, capital: false, country: None },
                GlobeCity { id: 5, name: "B".into(), dir: near, capital: false, country: None },
            ],
            ..Globe::default()
        };
        let mut m = map(globe);
        // the camera looks at +Z: the middle of the image is the point +Z
        assert!(m.hit(Vec2::ZERO, s.fov_deg).unwrap().abs_diff_eq(Vec3::Z, 1e-5));
        assert_eq!(m.pick(Vec2::ZERO, &s), Pick::City(0));
        assert_eq!(m.pick(Vec2::new(0.49, 0.49), &s), Pick::Nothing, "the corner misses the globe");
        // a city's projected place picks it back
        m.centre_on(near);
        let (uv, visible) = m.project(near, s.fov_deg);
        assert!(visible && uv.length() < 1e-4);
        assert_eq!(m.pick(uv, &s), Pick::City(5));
        // the back side is hidden
        assert!(!m.project(-near, s.fov_deg).1);
        let st = m.state(&s);
        assert_eq!(st["cities"].as_array().unwrap().len(), 2);
    }
}
