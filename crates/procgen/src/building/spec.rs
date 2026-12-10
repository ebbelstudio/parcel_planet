//! A house as data: the declarative description the builder turns into a
//! mesh. Templates are RON files under `assets/pipeline/houses/`, rolled
//! houses ([`super::Design::roll`]) fill in the same structure from a lot.
//!
//! Frame: metres, +Y up, the front faces +Z, +X is to the left seen from
//! the house, origin at the bottom centre of the footprint. A face has its
//! own x along the wall, seen from outside: on the front that is the house
//! x, on the rear the house's -x.
//!
//! Storeys count from 0 (the ground floor). Colours are palette ids from
//! `assets/pipeline/palette.json`.

use serde::{Deserialize, Serialize};

fn d_plinth() -> f32 {
    0.45
}
fn d_knee() -> f32 {
    0.35
}
fn d_sill() -> f32 {
    0.9
}
fn d_frame() -> f32 {
    0.1
}
fn d_true() -> bool {
    true
}

/// One whole house.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spec {
    /// Width along the street and depth.
    pub w: f32,
    pub d: f32,
    /// Storeys including the ground floor.
    pub storeys: u8,
    pub ground_h: f32,
    pub storey_h: f32,
    /// Wall above the floor of the top storey's ceiling up to the eaves.
    #[serde(default = "d_knee")]
    pub knee: f32,
    #[serde(default = "d_plinth")]
    pub plinth: f32,
    #[serde(default)]
    pub sides: Sides,
    pub colors: Colors,
    pub front: Face,
    #[serde(default)]
    pub rear: Face,
    pub roof: RoofSpec,
}

/// Which sides of the house have no neighbour, and which of those face a
/// street. A side that is not open is a blank party wall.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Sides {
    /// +X (left seen from the house).
    #[serde(default)]
    pub open_left: bool,
    #[serde(default)]
    pub open_right: bool,
    #[serde(default)]
    pub street_left: bool,
    #[serde(default)]
    pub street_right: bool,
}

/// Palette ids of one house.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Colors {
    pub wall: String,
    /// Party walls; the wall colour if not given.
    #[serde(default)]
    pub party_wall: Option<String>,
    /// Ground floor on the sides and the back; the wall colour if not given.
    #[serde(default)]
    pub ground: Option<String>,
    /// Sills, bands, cornices, window heads.
    pub trim: String,
    /// Shop surround and plinth; trim if not given.
    #[serde(default)]
    pub stone: Option<String>,
    /// Window surrounds; the stone colour if not given.
    #[serde(default)]
    pub surround: Option<String>,
    /// Arches and strips in a darker shade of the wall (brick).
    #[serde(default)]
    pub detail: Option<String>,
    pub roof: String,
    pub frame: String,
    /// Glazing bars of the windows; the frame colour if not given.
    #[serde(default)]
    pub bars: Option<String>,
    pub glass: String,
    /// Back wall of the lit shop room seen through the display windows
    /// (they have no pane); house.room_back if not given.
    #[serde(default)]
    pub shop_room: Option<String>,
    pub door: String,
    /// Frame round the doors; the window frame colour if not given.
    #[serde(default)]
    pub door_frame: Option<String>,
    /// Hoods over the windows; the trim colour if not given.
    #[serde(default)]
    pub hood: Option<String>,
    /// Awning, sign.
    pub accent: String,
    /// Sign band of a shop front; the surround colour if not given.
    #[serde(default)]
    pub fascia: Option<String>,
    /// Thin mortar courses across the street faces (brick), in this colour.
    #[serde(default)]
    pub courses: Option<String>,
    /// Iron railings, downpipes.
    pub rail: String,
    #[serde(default)]
    pub flowers: Vec<String>,
}

/// Window columns of a face.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Axes {
    /// `n` columns spread evenly, `margin` from both ends.
    Even { n: usize, margin: f32 },
    /// Columns at these x.
    At(Vec<f32>),
}

impl Default for Axes {
    fn default() -> Self {
        Axes::At(Vec::new())
    }
}

/// One wall to a street or a yard: the window grid and what sits on it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Face {
    #[serde(default)]
    pub axes: Axes,
    #[serde(default)]
    pub ground: Ground,
    /// The window of every upper storey and axis.
    #[serde(default)]
    pub window: Option<Window>,
    /// The window of the top storey, if it differs.
    #[serde(default)]
    pub top: Option<Window>,
    /// Other windows, or none, at some storeys and axes.
    #[serde(default)]
    pub windows: Vec<Override>,
    /// Windows in the gable above the eaves: x, bottom above the eaves.
    #[serde(default)]
    pub gable: Vec<GableWindow>,
    #[serde(default)]
    pub features: Vec<Feature>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Override {
    pub storey: u8,
    pub axes: Vec<usize>,
    pub window: Option<Window>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GableWindow {
    pub x: f32,
    pub y: f32,
    pub window: Window,
}

/// What the ground floor of a face holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Ground {
    /// A window in every axis, a door in one of them.
    Windows {
        #[serde(default)]
        door: Option<usize>,
        #[serde(default)]
        window: Option<Window>,
    },
    /// A shop front.
    Shop(Shop),
    /// A plain wall, a door at x.
    Plain {
        #[serde(default)]
        door: Option<f32>,
    },
}

impl Default for Ground {
    fn default() -> Self {
        Ground::Plain { door: None }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShopStyle {
    /// Sign band with a cornice, display window on a riser, pilasters.
    #[default]
    Classic,
    /// Large panes in dark frames, a stone surround.
    Modern,
    /// Panes between piers, no sign band.
    Piers,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shop {
    #[serde(default)]
    pub style: ShopStyle,
    /// The shop front from x `from` to x `to`.
    pub from: f32,
    pub to: f32,
    /// Centre of the shop door.
    pub door: f32,
    /// Door to the flats above, outside the shop front.
    #[serde(default)]
    pub house_door: Option<f32>,
    /// Stone surround over the whole ground floor of the face.
    #[serde(default)]
    pub surround: bool,
    /// Shelves with goods behind the display window.
    #[serde(default)]
    pub goods: bool,
    /// An emblem on the sign band.
    #[serde(default)]
    pub emblem: bool,
    /// Glazing bars across the top of the display window.
    #[serde(default)]
    pub transom: bool,
    /// Piers in the surround colour between the panes, at these x.
    #[serde(default)]
    pub piers: Vec<f32>,
    /// A cafe: small round tables with cups and lamps above them behind
    /// the panes instead of shelves.
    #[serde(default)]
    pub cafe: bool,
    /// Spacing of the goods on the shelves as a factor of
    /// `house.loaf_step`; none = `house.loaf_spacing` (rolled shops).
    #[serde(default)]
    pub goods_spacing: Option<f32>,
    /// Dark glass over the display windows instead of a view into the shop.
    #[serde(default)]
    pub glazed: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Head {
    /// Frame only.
    #[default]
    Plain,
    /// Flat hood moulding.
    Hood,
    /// Segmental arch in the wall above.
    Arch,
    /// Small triangular pediment.
    Pediment,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Bars {
    #[default]
    None,
    /// One mullion, one transom.
    Cross,
    /// A transom in the upper third, a mullion below it.
    Tee,
    /// A mullion all the way, a transom in the upper quarter.
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub w: f32,
    pub h: f32,
    /// Bottom above the floor of its storey.
    #[serde(default = "d_sill")]
    pub sill: f32,
    #[serde(default)]
    pub head: Head,
    #[serde(default)]
    pub bars: Bars,
    #[serde(default = "d_frame")]
    pub frame: f32,
    /// A sill below the glass.
    #[serde(default = "d_true")]
    pub ledge: bool,
    /// Width of a flat stone surround round the opening; none at 0.
    #[serde(default)]
    pub surround: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Railing {
    #[default]
    Iron,
    Balusters,
    Solid,
}

/// Something on a face besides windows and the ground floor.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Feature {
    /// Band across the face at the floor of `storey`.
    Band {
        storey: u8,
        h: f32,
        depth: f32,
    },
    /// Cornice under the eaves.
    Cornice { h: f32, depth: f32 },
    /// Box bay window over the axes `axes`, storeys `from` to `to`.
    Oriel {
        axes: (usize, usize),
        from: u8,
        to: u8,
        depth: f32,
        /// A balcony on its top.
        #[serde(default)]
        balcony: Option<Railing>,
        /// Flower boxes standing on the handrail of that balcony.
        #[serde(default)]
        boxes: u8,
    },
    /// Balcony across the axes at the floor of `storey`; `posts` carry the
    /// balcony of the storey above.
    Balcony {
        axes: (usize, usize),
        storey: u8,
        reach: f32,
        #[serde(default)]
        railing: Railing,
        #[serde(default)]
        posts: bool,
        #[serde(default)]
        slab: Option<f32>,
    },
    /// Flower boxes under the windows of these storeys (all axes if empty).
    FlowerBoxes {
        storeys: Vec<u8>,
        #[serde(default)]
        axes: Vec<usize>,
    },
    Awning { from: f32, to: f32, reach: f32, drop: f32 },
    /// Sign hanging out from the wall, board `w` by `h` and `t` thick,
    /// bottom at `y`.
    Sign {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        #[serde(default)]
        t: Option<f32>,
        /// A golden loaf standing out on both faces (bakery).
        #[serde(default)]
        emblem: bool,
    },
    /// A cross (pharmacy) hanging out from the wall on a bracket, `size`
    /// across, bottom at `y`, in the accent colour.
    Cross { x: f32, y: f32, size: f32 },
    /// A flat cross in the accent colour with a light rim on a shop window,
    /// `size` across, bottom at `y`.
    GlassCross { x: f32, y: f32, size: f32 },
    Downpipe { x: f32 },
    /// Flat strips between the axes from storey `from` to the eaves, with
    /// arches over each bay at the top of every storey.
    Lesenes {
        xs: Vec<f32>,
        from: u8,
        #[serde(default)]
        arches: bool,
    },
    /// Wall anchors (dark slits) at these x on these storeys.
    Anchors { xs: Vec<f32>, storeys: Vec<u8> },
    /// Gateway through the ground floor to the yard, centre x, clear width.
    Passage { x: f32, w: f32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ridge {
    /// Ridge along the street, eaves to the front.
    #[default]
    Along,
    /// Gable to the street.
    Across,
    /// Flat roof with a parapet.
    Flat,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Gable {
    #[default]
    Plain,
    /// Stepped gable wall rising above the roof.
    Stepped { steps: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dormer {
    pub x: f32,
    pub w: f32,
    pub h: f32,
    #[serde(default)]
    pub rear: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallDormerShape {
    /// Scrolled outline with a round top.
    #[default]
    Curved,
    Gabled,
}

/// A front wall carried up through the eaves (Zwerchhaus).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WallDormer {
    pub x: f32,
    pub w: f32,
    /// Height above the eaves.
    pub h: f32,
    #[serde(default)]
    pub shape: WallDormerShape,
    pub window: Window,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoofSpec {
    #[serde(default)]
    pub ridge: Ridge,
    /// Rise per metre of the slopes.
    pub pitch: f32,
    /// Flat strip along the top.
    #[serde(default)]
    pub top: f32,
    /// Overhang at the eaves.
    #[serde(default)]
    pub overhang: f32,
    /// Front gable (ridge across).
    #[serde(default)]
    pub gable: Gable,
    /// Party walls rise above the roof.
    #[serde(default)]
    pub fire_walls: bool,
    /// Tile rows on the slopes.
    #[serde(default)]
    pub tiles: bool,
    #[serde(default)]
    pub dormers: Vec<Dormer>,
    #[serde(default)]
    pub wall_dormers: Vec<WallDormer>,
    /// Chimneys at (x, z) on the roof.
    #[serde(default)]
    pub chimneys: Vec<[f32; 2]>,
}

impl Spec {
    /// Reads a template, e.g. `assets/pipeline/houses/haus_02.ron`.
    pub fn load(path: &std::path::Path) -> Result<Spec, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        ron::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Floor level of storey `s`; `s == storeys` is the top of the last one.
    pub fn floor(&self, s: u8) -> f32 {
        if s == 0 { 0.0 } else { self.ground_h + f32::from(s - 1) * self.storey_h }
    }

    /// Height of the walls up to the eaves.
    pub fn eaves(&self) -> f32 {
        self.floor(self.storeys) + self.knee
    }

    /// Whether the front holds a shop.
    pub fn shop(&self) -> bool {
        matches!(self.front.ground, Ground::Shop(_))
    }
}

impl Face {
    /// x of every window column on a wall `w` wide.
    pub fn axis_xs(&self, w: f32) -> Vec<f32> {
        match &self.axes {
            Axes::Even { n, margin } => {
                let step = (w - 2.0 * margin) / (*n).max(1) as f32;
                (0..*n).map(|i| -w / 2.0 + margin + (i as f32 + 0.5) * step).collect()
            }
            Axes::At(xs) => xs.clone(),
        }
    }
}
