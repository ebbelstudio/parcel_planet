//! Palette and shape values of the procedural kit.
//!
//! Colours come only from `assets/pipeline/palette.json` (the fixed palette
//! of the art style). Which palette colour a part gets, its sizes and the
//! darker shade used for decay are data in `assets/pipeline/procgen.ron`,
//! never numbers or colours in the code. Generators ask by role name
//! (`kit.color("road.asphalt")`, `kit.num("road.curb_height")`); a missing
//! role is a data error and fails loudly (every generator runs in the tests).

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Asset root set by the game at start (see [`set_default_root`]).
static DEFAULT_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// Sets the folder [`Kit::load_default`] reads from. Call once at program
/// start; later calls are ignored.
pub fn set_default_root(root: impl Into<PathBuf>) {
    let _ = DEFAULT_ROOT.set(root.into());
}

/// The asset root: the one the game set, else the nearest folder above the
/// working directory that holds `assets/pipeline/palette.json`, else the
/// workspace this crate was built in.
pub fn default_root() -> PathBuf {
    if let Some(root) = DEFAULT_ROOT.get() {
        return root.clone();
    }
    let has_kit = |p: &Path| p.join("assets/pipeline/palette.json").is_file();
    if let Ok(cwd) = std::env::current_dir()
        && let Some(found) = cwd.ancestors().find(|p| has_kit(p))
    {
        return found.to_path_buf();
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[derive(Debug, thiserror::Error)]
pub enum KitError {
    #[error("cannot read {path}: {source}")]
    Read { path: String, source: std::io::Error },
    #[error("{path}: {message}")]
    Parse { path: String, message: String },
    #[error("procgen.ron names palette colour '{0}', which palette.json does not have")]
    UnknownColor(String),
}

#[derive(Deserialize)]
struct PaletteFile {
    colors: Vec<PaletteEntry>,
}

#[derive(Deserialize)]
struct PaletteEntry {
    id: String,
    hex: String,
}

/// Colour slots a game recolours at run time (an owner's colour, for
/// example), named like materials: `slot_<i>` in a mesh is the index
/// [`SLOT_BASE`] + i, never a palette colour. Until the game recolours them
/// they show the palette colour of the role `slot.<name>` in `procgen.ron`.
pub const SLOTS: [&str; 5] = ["firm_primary", "firm_secondary", "firm_band", "firm_wall", "firm_roof"];

/// Index of the first slot; palette indices stay below it.
pub const SLOT_BASE: u8 = 250;

/// The fixed palette: ids in file order, sRGB and linear colours.
#[derive(Clone, Debug)]
pub struct Palette {
    pub ids: Vec<String>,
    pub srgb: Vec<[u8; 3]>,
    /// Palette colour each slot shows until the game recolours it.
    pub slot_preview: [u8; SLOTS.len()],
}

impl Palette {
    pub fn index(&self, id: &str) -> Option<u8> {
        self.ids.iter().position(|i| i == id).map(|i| i as u8).or_else(|| Self::slot(id))
    }

    /// Mesh colour index of a slot by name (`firm_primary`, ...).
    pub fn slot(name: &str) -> Option<u8> {
        SLOTS.iter().position(|s| *s == name).map(|i| SLOT_BASE + i as u8)
    }

    /// Whether `index` is a slot, not a palette colour.
    pub fn is_slot(index: u8) -> bool {
        usize::from(index.wrapping_sub(SLOT_BASE)) < SLOTS.len() && index >= SLOT_BASE
    }

    /// Whether a mesh may use `index`: a palette colour or a slot.
    pub fn knows(&self, index: u8) -> bool {
        usize::from(index) < self.ids.len() || Self::is_slot(index)
    }

    /// The palette colour behind `index`: itself, or a slot's preview.
    pub fn resolve(&self, index: u8) -> u8 {
        if Self::is_slot(index) { self.slot_preview[usize::from(index - SLOT_BASE)] } else { index }
    }

    pub fn id(&self, index: u8) -> &str {
        if Self::is_slot(index) {
            return SLOTS[usize::from(index - SLOT_BASE)];
        }
        &self.ids[usize::from(index)]
    }

    /// Linear RGBA of a palette index (for engine vertex colours and glTF);
    /// a slot gives its preview colour.
    pub fn linear(&self, index: u8) -> [f32; 4] {
        let [r, g, b] = self.srgb[usize::from(self.resolve(index))];
        let lin = |c: u8| {
            let c = f32::from(c) / 255.0;
            if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
        };
        [lin(r), lin(g), lin(b), 1.0]
    }

    fn parse_hex(hex: &str) -> Option<[u8; 3]> {
        let h = hex.strip_prefix('#')?;
        let v = u32::from_str_radix(h, 16).ok()?;
        Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
    }
}

#[derive(Deserialize)]
struct KitFile {
    colors: BTreeMap<String, String>,
    color_sets: BTreeMap<String, Vec<String>>,
    numbers: BTreeMap<String, f32>,
    /// Palette colour -> darker palette colour, one step of decay.
    darker: BTreeMap<String, String>,
}

/// Everything a generator needs besides the seed.
#[derive(Clone, Debug)]
pub struct Kit {
    pub palette: Palette,
    colors: BTreeMap<String, u8>,
    color_sets: BTreeMap<String, Vec<u8>>,
    numbers: BTreeMap<String, f32>,
    darker: Vec<u8>,
}

fn read(path: &Path) -> Result<String, KitError> {
    std::fs::read_to_string(path).map_err(|source| KitError::Read { path: path.display().to_string(), source })
}

impl Kit {
    /// Loads palette and kit from an asset root
    /// (`assets/pipeline/palette.json`, `assets/pipeline/procgen.ron`).
    pub fn load(root: &Path) -> Result<Self, KitError> {
        let ppath = root.join("assets/pipeline/palette.json");
        let kpath = root.join("assets/pipeline/procgen.ron");
        let pfile: PaletteFile = serde_json::from_str(&read(&ppath)?)
            .map_err(|e| KitError::Parse { path: ppath.display().to_string(), message: e.to_string() })?;
        let mut palette = Palette { ids: Vec::new(), srgb: Vec::new(), slot_preview: [0; SLOTS.len()] };
        for e in pfile.colors {
            let rgb = Palette::parse_hex(&e.hex)
                .ok_or_else(|| KitError::Parse { path: ppath.display().to_string(), message: format!("bad hex {}", e.hex) })?;
            palette.ids.push(e.id);
            palette.srgb.push(rgb);
        }
        let kfile: KitFile = ron::from_str(&read(&kpath)?)
            .map_err(|e| KitError::Parse { path: kpath.display().to_string(), message: e.to_string() })?;
        let idx = |id: &String| palette.index(id).ok_or_else(|| KitError::UnknownColor(id.clone()));
        let colors = kfile.colors.iter().map(|(k, v)| Ok((k.clone(), idx(v)?))).collect::<Result<_, KitError>>()?;
        let color_sets = kfile
            .color_sets
            .iter()
            .map(|(k, v)| Ok((k.clone(), v.iter().map(idx).collect::<Result<Vec<_>, _>>()?)))
            .collect::<Result<_, KitError>>()?;
        let mut preview = [0u8; SLOTS.len()];
        for (i, slot) in SLOTS.iter().enumerate() {
            // a kit without slot roles (old data) previews slots in its first colour
            if let Some(id) = kfile.colors.get(&format!("slot.{slot}")) {
                preview[i] = palette.resolve(idx(id)?);
            }
        }
        let mut darker: Vec<u8> = (0..palette.ids.len() as u8).collect();
        for (from, to) in &kfile.darker {
            darker[usize::from(idx(from)?)] = idx(to)?;
        }
        palette.slot_preview = preview;
        Ok(Self { palette, colors, color_sets, numbers: kfile.numbers, darker })
    }

    /// Loads from the asset root ([`default_root`]).
    pub fn load_default() -> Result<Self, KitError> {
        Self::load(&default_root())
    }

    /// Palette index of a colour role.
    pub fn color(&self, role: &str) -> u8 {
        *self.colors.get(role).unwrap_or_else(|| panic!("procgen.ron: colour role '{role}' missing"))
    }

    /// Palette indices of a colour set (flower petals, container paint, ...).
    pub fn colors(&self, set: &str) -> &[u8] {
        self.color_sets.get(set).unwrap_or_else(|| panic!("procgen.ron: colour set '{set}' missing"))
    }

    /// A shape value (metres, counts, factors).
    pub fn num(&self, name: &str) -> f32 {
        *self.numbers.get(name).unwrap_or_else(|| panic!("procgen.ron: number '{name}' missing"))
    }

    /// A shape value that may be left out.
    pub fn try_num(&self, name: &str) -> Option<f32> {
        self.numbers.get(name).copied()
    }

    /// Whole grid cells (`kit.grid`, the cell of the planet grid) that
    /// `metres` cover, to the nearest cell and at least one.
    pub fn cells(&self, metres: f32) -> u16 {
        (metres / self.num("kit.grid")).round().max(1.0) as u16
    }

    /// Nominal length of `cells` grid cells.
    pub fn span(&self, cells: u16) -> f32 {
        f32::from(cells) * self.num("kit.grid")
    }

    /// The palette colour `steps` decay steps darker (stays put at the end of a chain).
    /// Slots stay slots: the game darkens the colour it puts in.
    pub fn darker(&self, color: u8, steps: u8) -> u8 {
        (0..steps).fold(color, |c, _| self.darker.get(usize::from(c)).copied().unwrap_or(c))
    }

    /// Every darker mapping, for the engine to tint a Meshy model's materials.
    pub fn darker_table(&self) -> Vec<(String, String)> {
        (0..self.darker.len())
            .filter(|&i| self.darker[i] as usize != i)
            .map(|i| (self.palette.ids[i].clone(), self.palette.ids[usize::from(self.darker[i])].clone()))
            .collect()
    }

    /// Mesh colour index of a slot (`firm_primary`, ...); panics on an unknown name.
    pub fn slot(&self, name: &str) -> u8 {
        Palette::slot(name).unwrap_or_else(|| panic!("unknown colour slot '{name}'"))
    }

    /// The same kit with slot `name` previewed in palette colour `color`
    /// (contact sheets in two firm colours).
    pub fn with_slot_preview(mut self, name: &str, color: u8) -> Self {
        let i = usize::from(self.slot(name) - SLOT_BASE);
        self.palette.slot_preview[i] = color;
        self
    }

    pub fn number_names(&self) -> impl Iterator<Item = &String> {
        self.numbers.keys()
    }
}
