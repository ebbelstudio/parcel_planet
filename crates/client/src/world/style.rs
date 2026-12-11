//! Look of the world view: `crates/client/world-style.ron` with colours from the
//! fixed palette `assets/pipeline/palette.json`.

use bevy::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Resource, Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldStyle {
    /// Models drawn by a code-built stand-in (`code_models`): ids that start
    /// with the key are drawn as one of the listed models, picked per place.
    #[serde(default)]
    pub model_swap: BTreeMap<String, Vec<String>>,
    /// Row and corner houses built by the procedural building kit.
    pub code_houses: CodeHouses,
    pub house_detail: HouseDetail,
    pub sun_color: String,
    pub sun_illuminance: f32,
    pub sun_elevation_deg: f32,
    pub sun_azimuth_deg: f32,
    pub sky_color: String,
    pub sky_reflection_color: String,
    pub ambient_brightness: f32,
    /// Warm light thrown back by the sunlit ground onto walls in the shade
    /// (no shadows): colour, strength in lux and how steeply it rises.
    pub fill_color: String,
    pub fill_illuminance: f32,
    pub fill_rise_deg: f32,
    /// Tone curve of the world camera: "none" keeps the colours as lit,
    /// "tony" compresses bright light (and greys it).
    pub tonemapping: String,
    /// Small shadows where things touch the ground, traced in the picture:
    /// ray length in metres, steps and assumed thickness; `None` switches them off.
    pub contact_shadows: Option<(f32, u32, f32)>,
    /// Camera distance in metres up to which they are traced; further out
    /// they are smaller than a pixel and only cost frame time.
    pub contact_shadows_until_m: f32,
    pub shadow_distance_m: f32,
    /// Shadows reach this many camera distances, at least `shadow_min_m`
    /// and at most `shadow_distance_m`: the shadow maps stay sharp near the
    /// street and still cover the whole city from above.
    pub shadow_reach: f32,
    pub shadow_min_m: f32,
    /// Size (texels) of each shadow cascade's map.
    pub shadow_map_px: usize,
    pub clear_color: String,
    pub fog_color: String,
    pub terrain_tile_m: f32,
    /// Distance from the camera between which the city's ground loses its
    /// textures and facets and takes the flat colours of the planet tiles.
    pub terrain_flat_m: (f32, f32),
    pub terrain_step_m: i64,
    pub chunk_cells: usize,
    pub view_margin_m: i64,
    pub view_max_m: i64,
    pub chunks_per_frame: usize,
    pub scatter_radius_m: f32,
    pub plots: PlotStyle,
    pub scatter_small: Vec<String>,
    pub scatter_small_radius_m: f32,
    pub cover_radius_m: f64,
    pub flower_radius_m: f64,
    pub water_fill_m: f32,
    /// Lines of the lot tool (`world/lots.rs`).
    pub lot_tool: LotToolStyle,
    pub selection: SelectionStyle,
    pub water_alpha: f32,
    pub water_flow_m_per_s: f32,
    pub road_class: String,
    pub road_lift_m: f32,
    /// Curb radius at street corners, metres.
    pub curb_radius_m: f32,
    /// Centre-line radius that rounds a sharp bend between two street pieces.
    pub bend_radius_m: f32,
    /// How far the turning circle at the end of a blind street reaches past
    /// the carriageway edge, metres.
    pub turning_extra_m: f32,
    pub car_colors: Vec<String>,
    pub bus_color: String,
    pub start_hour: u64,
    pub max_travellers: usize,
    /// Radius (m) of the curve through which travellers without a planned
    /// drive turn at a corner of their path (buses, walkers without a walk).
    pub vehicle_turn_radius_m: f32,
    pub walker_turn_radius_m: f32,
    /// Half the width of a car and of a bus: they keep this far from the curb.
    pub car_half_width_m: f32,
    pub bus_half_width_m: f32,
    /// Length of a bus, metres: the game plans its front, the model stands
    /// with its middle half this far behind.
    pub bus_length_m: f32,
    pub sea: SeaStyle,
    pub camera: CameraStyle,
    /// The planet around the city and the zoom out to the orbit (world::globe_view).
    pub globe: GlobeViewStyle,
    pub minimap: MinimapStyle,
    pub daylight: DaylightStyle,
    pub furniture: FurnitureStyle,
    pub signals: SignalStyle,
    pub build_grid: BuildGridStyle,
    /// How far each class of object is drawn, metres from the camera
    /// (`docs/specs/zoomstufen-und-kamera.md`).
    pub view_ranges: viewrange::ViewRanges,
    /// Model id prefix to class of `view_ranges`, first match wins; a model
    /// without a match is drawn at every distance.
    pub view_models: Vec<(String, String)>,
    pub clouds: CloudStyle,
}

/// Grid overlay and pointer of the build mode (world::build_grid).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildGridStyle {
    pub cell: String,
    pub block: String,
    pub large: String,
    pub seam: String,
    pub meridian: String,
    pub pointer: String,
    /// Opacity of cell, block and large lines and of seams and meridians.
    pub alpha: (f32, f32, f32, f32),
    /// Line widths in pixels, same order.
    pub width_px: (f32, f32, f32, f32),
    /// Spacing on screen in pixels at which a set of lines is gone and full.
    pub fade_px: (f32, f32),
    pub lift_m: f32,
    pub depth_bias: f32,
    /// Size of the pointer mark.
    pub pointer_m: f32,
    /// Seams and meridians farther from the camera focus are not passed on.
    pub reach_m: f64,
}

/// Lamps of the traffic lights (`world::signals`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignalStyle {
    /// Palette ids of the red, amber and green lamp.
    pub colors: [String; 3],
    /// Emissive strength of a lit lamp.
    pub glow: f32,
    pub lamp_radius_m: f32,
    /// Share of the clearing phase after the green that shows amber (then all red).
    pub amber_share: f32,
    /// How far (m) the game's junction may lie from the drawn one, and how
    /// far (degrees) its arm from the drawn arm, for a light to follow it.
    pub match_m: f32,
    pub match_deg: f32,
}

/// Street furniture (`world::furniture`): distances in metres.
/// What stands before a shop, measured from its front wall outwards:
/// a table with two chairs before some, an A-board before some, potted
/// plants at the ends of the front of some.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShopFrontStyle {
    pub cafe_percent: u8,
    pub cafe_table: String,
    pub cafe_chair: String,
    pub cafe_out_m: f32,
    pub chair_apart_m: f32,
    pub board_percent: u8,
    pub board: String,
    pub board_out_m: f32,
    pub plant_percent: u8,
    pub plants: Vec<String>,
    pub plant_out_m: f32,
    pub plant_from_end_m: f32,
    /// Least width of a front that gets a table or a board.
    pub min_front_m: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FurnitureStyle {
    /// Bicycles at a rack: models, how many stands a rack has, their
    /// distance, and the share of stands that hold a bicycle.
    pub rack_bikes: Vec<String>,
    pub rack_stands: u8,
    pub rack_step_m: f32,
    pub rack_bike_percent: u8,
    /// Before a shop (`ShopFrontStyle`).
    pub shop_front: ShopFrontStyle,
    pub spacing_m: f32,
    /// Share of the places that get a piece.
    pub fill_percent: u8,
    /// Pieces by weight: a model id, `bike_rack` or `ad_column`.
    pub pieces: Vec<(String, u32)>,
    /// From the carriageway edge to the middle of a piece.
    pub curb_clear_m: f32,
    pub min_sidewalk_m: f32,
    pub lamp_clear_m: f32,
    pub end_clear_m: f32,
    pub billboard_spacing_m: f32,
    pub billboard_sidewalk_m: f32,
    pub billboard_back_m: f32,
    pub billboard_clear_m: f32,
    /// Utility cabinets: distance from each street end, share of the ends
    /// that get one, least sidewalk, from the house line to its middle.
    pub cabinet_from_end_m: f32,
    pub cabinet_percent: u8,
    pub cabinet_sidewalk_m: f32,
    pub cabinet_back_m: f32,
    /// Trees along the streets: an avenue on both sides of a main road
    /// (`avenue_trees` every `avenue_spacing_m`), single trees on changing
    /// sides of other streets; only on a sidewalk at least
    /// `tree_sidewalk_m` wide, a tree grate (`tree_grate`) under each.
    pub avenue_trees: Vec<String>,
    pub avenue_spacing_m: f32,
    pub street_trees: Vec<String>,
    pub street_tree_spacing_m: f32,
    pub tree_sidewalk_m: f32,
    pub tree_clear_m: f32,
    pub tree_grate: String,
}

/// Day and night (`world::daylight`): hours of the game clock, angles in
/// degrees, light in lux, colours as palette ids.
#[derive(Clone, Debug, Deserialize)]
pub struct DaylightStyle {
    pub sunrise_hour: f32,
    pub sunset_hour: f32,
    pub max_elevation_deg: f32,
    /// Lowest sun drawn by day, so that shadows stay readable.
    pub min_elevation_deg: f32,
    pub noon_azimuth_deg: f32,
    /// Dusk runs from this elevation above to as far below the horizon.
    pub twilight_deg: f32,
    pub moon_elevation_deg: f32,
    pub moon_illuminance: f32,
    pub moon_color: String,
    pub night_ambient_brightness: f32,
    pub night_sky_color: String,
    pub night_clear_color: String,
    pub night_fog_color: String,
    pub lamp_color: String,
    /// Emissive strength of the lamp heads at night.
    pub lamp_glow: f32,
    pub pool_radius_m: f32,
    /// Share of the lamp colour the pool of light adds at its centre.
    pub pool_strength: f32,
}

/// Minimap with the planet globe (`world::minimap`). Distances in globe
/// radii, colours as palette ids.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MinimapStyle {
    /// Side of the globe image on screen, logical px; drawn at twice that.
    pub size_px: f32,
    pub margin_px: f32,
    /// Cells per cube face asked of `world.globe` and used by the stand-in.
    pub grid_n: usize,
    pub fov_deg: f32,
    pub distance: f32,
    pub min_distance: f32,
    pub max_distance: f32,
    pub zoom_step: f32,
    pub max_pitch_deg: f32,
    pub drag_deg_per_px: f32,
    /// Less movement than this between press and release is a click.
    pub click_px: f32,
    /// A click this close to a city (degrees on the globe) opens it.
    pub pick_deg: f32,
    /// Height of the highest land above the sea, globe radii.
    pub relief: f32,
    /// The night side: a shade of this colour and strength over the map,
    /// this much larger than the globe.
    pub night: String,
    pub night_alpha: f32,
    pub night_scale: f32,
    /// Biome key to palette id.
    pub biomes: std::collections::BTreeMap<String, String>,
    /// Letter of `world.globe` rows to biome key.
    pub letters: std::collections::BTreeMap<String, String>,
    pub ocean: String,
    /// Land of an unknown biome.
    pub land: String,
    pub city: String,
    pub city_here: String,
    pub dot_radius: f32,
    pub capital_scale: f32,
    pub here_scale: f32,
    pub atmosphere: String,
    pub atmosphere_alpha: f32,
    pub atmosphere_scale: f32,
    /// The six country colours by colour index of `world.countries`, the
    /// same palette ids as the set `country.main` of the flags.
    pub countries: Vec<String>,
    /// The political map: countries are pastel areas (this share of
    /// `map_light` mixed into the country colour), land without a country
    /// is `map_land`, sea and lakes are `map_sea`.
    pub country_pastel: f32,
    /// The same for the sea.
    pub sea_pastel: f32,
    pub map_light: String,
    pub map_land: String,
    pub map_sea: String,
    /// Border lines between countries: colour, width in globe radii, how
    /// far they float above the relief, and the level asked of
    /// `world.borders` (each level keeps every second point).
    pub border: String,
    pub border_width: f32,
    pub border_lift: f32,
    pub border_level: u64,
    /// Coast line of the political map.
    pub coast: String,
    pub coast_width: f32,
    /// Sea routes of the network, always shown as dashes: colour and the
    /// width, and the length of a dash and of a gap in degrees on the globe.
    pub sea_route: String,
    pub sea_width: f32,
    pub sea_dash_deg: f32,
    /// Long-distance network, switched on with the network button: colour
    /// per mode of `world.network` (modes without a colour are not drawn),
    /// line width, and the dots of the border crossings.
    pub network: std::collections::BTreeMap<String, String>,
    pub network_width: f32,
    pub crossing: String,
    pub crossing_radius: f32,
    /// Stand-in globe: planet radius for metres on a face, and how far land
    /// reaches around a city.
    pub radius_m: f32,
    pub land_deg: f32,
}

/// Outline and problem marks of the lot tool: line width in pixels, height
/// above the ground, half size of a problem cross.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LotToolStyle {
    pub line_px: f32,
    pub lift_m: f32,
    pub cross_m: f32,
}

/// Selecting citizens and cars (`select`): sizes in metres, pixels on
/// screen, the breathing of the ring in seconds.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SelectionStyle {
    pub line_px: f32,
    /// Ring radius around a figure and around a vehicle.
    pub figure_m: f32,
    pub car_m: f32,
    pub lift_m: f32,
    pub pin_m: f32,
    /// Height of the pin's tip over the ground: above a head, a roof.
    pub pin_over_figure_m: f32,
    pub pin_over_car_m: f32,
    pub pulse_s: f32,
    /// A press and release closer than this is a click, not a drag.
    pub click_px: f32,
    /// How far beside a figure or car a click still hits it.
    pub slack_px: f32,
    /// Following starts no farther away than this.
    pub follow_distance_m: f32,
    /// and looks down at least this steeply, so houses in front do not hide
    /// the one followed (Keith's report 09.12.2026).
    pub follow_pitch_deg: f32,
    /// Box of a house for picking and its outline: height of a storey, of
    /// the roof on top, and of a building without storeys (a hall).
    pub storey_m: f32,
    pub roof_m: f32,
    pub hall_m: f32,
    /// People listed by name in the building panel; the rest are counted.
    pub people_shown: usize,
}

/// Sea, harbour and ships at anchor (`world::sea`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeaStyle {
    pub harbour_margin_m: i64,
    pub max_terrain_cells: usize,
    pub roadstead_m: f32,
    pub grid_steps: usize,
    pub inner_step_m: f32,
    pub reach_m: f32,
    pub deep_color: String,
    pub shallow_color: String,
    pub foam_color: String,
    pub deep_color_depth_m: f32,
    pub depth_scale_m: f32,
    pub full_waves_depth_m: f32,
    pub shore_foam_m: f32,
    pub sky_reflection: f32,
    pub sky_brightness: f32,
    /// Deep water turns towards this colour in a storm (share at Bft 12).
    pub storm_color: String,
    /// Colour the water mirrors at the horizon (overhead: sky_reflection_color).
    pub horizon_color: String,
    /// The long swell lights up this many times stronger than it slopes.
    pub swell_light: f32,
    pub storm_tint: f32,
    /// Light shining through thin wave crests.
    pub scatter_color: String,
    pub scatter_strength: f32,
    /// Fine ripples: the small wave patch again, this many times smaller
    /// and turned, as surface detail with this strength.
    pub detail_scale: f32,
    pub detail_strength: f32,
    /// White caps: grain of the foam texture (per metre).
    pub foam_grain: f32,
    /// Hull outline for keeping the water out: the bow narrows over this
    /// share of the length to this share of the beam.
    pub bow_taper: f32,
    pub bow_tip: f32,
    pub deep_m: f32,
    pub weather_every_s: f32,
    pub quay_m: f32,
    pub ships: Vec<ShipStyle>,
}

/// One ship at anchor: its model (bow +Z, pivot at the waterline, sizes
/// from the model check), how deep it lies, the containers on its deck and
/// its place off the port (metres seaward, metres to the right seen from
/// land, bow turned from the seaward direction).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShipStyle {
    pub model: String,
    pub length_m: f32,
    pub beam_m: f32,
    pub draft_m: f32,
    pub cargo: Option<CargoStyle>,
    pub out_m: f32,
    pub side_m: f32,
    pub turn_deg: f32,
}

/// Where the containers stand on a ship's deck: on the deck at `deck_y_m`,
/// centred at `centre_z_m` (model metres), `gap_m` apart. How many there are
/// is the ship's load in `content/vehicles` (a ship carries exactly what is
/// visible).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CargoStyle {
    pub gap_m: f32,
    pub deck_y_m: f32,
    pub centre_z_m: f32,
}

/// What the view builds on plots: firewalls at open row ends (thickness,
/// eave height as a share of the model height, facade colours picked per
/// house), park trees and the height of gardens above the terrain.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlotStyle {
    pub end_wall_m: f32,
    pub end_wall_eave: f32,
    /// Firewalls follow the model's side: points this close to the side
    /// plane count, the highest per piece of depth this long.
    pub end_wall_tolerance_m: f32,
    pub end_wall_step_m: f32,
    pub end_wall_colors: Vec<String>,
    pub park_trees: Vec<String>,
    pub park_props: Vec<String>,
    /// Market square: stalls and umbrellas (model ids) in rows this far
    /// apart, clear of the fountain in the middle, on a share of the places.
    pub market_stalls: Vec<String>,
    pub market_stall_spacing_m: (f32, f32),
    pub market_stall_clear_m: f32,
    pub market_stall_percent: u8,
    pub garden_lift_m: f32,
    /// Garage: width, depth, height (metres).
    pub garage_m: [f32; 3],
    /// Models that furnish green yards; `front_prop` (an index) goes into
    /// deep front gardens.
    pub garden_props: Vec<String>,
    /// Drive and gateway width, how far the drive reaches past the back of
    /// the house, gateway height.
    pub drive_m: f32,
    /// Trees on the common inside of housing blocks outside the town centre:
    /// grid spacing, share of grid points with a tree, distance from plots.
    pub inside_tree_spacing_m: f32,
    pub inside_tree_percent: u8,
    pub inside_tree_clear_m: f32,
    /// Row depth (m) of the lawn of a central courtyard, which leaves out
    /// the plots in steps this fine.
    pub courtyard_row_m: f32,
    pub drive_past_m: f32,
    pub passage_height_m: f32,
    pub garden_props_max: usize,
    /// Everyday things in the back yard (`plots::yard_life`): bin and log
    /// pile models, washing line, vegetable beds (width, depth).
    /// Sealed courtyards (paved yards): hoops of the bike rack, a tree in
    /// a pit of `courtyard_pit_m` from `courtyard_tree_from_depth_m` deep
    /// with `courtyard_tree_percent`, else a small bed with `courtyard_bed_percent`.
    pub bike_rack_slots: usize,
    pub courtyard_pit_m: f32,
    pub courtyard_tree_from_depth_m: f32,
    pub courtyard_tree_percent: u8,
    pub courtyard_bed_percent: u8,
    pub courtyard_bed_model: String,
    pub bin_model: String,
    pub logs_model: String,
    pub log_pile_percent: u8,
    pub washing_line_m: f32,
    pub washing_line_from_house_m: f32,
    pub washing_line_percent: u8,
    pub beds_from_depth_m: f32,
    pub beds_percent: u8,
    pub beds_max: usize,
    pub bed_size_m: (f32, f32),
    pub bed_gap_m: f32,
    pub garden_prop_margin_m: f32,
    /// Depth of asphalt behind the house on a parking plot (bays and aisle).
    pub parking_back_m: f32,
    /// Garden trees stand at least this far behind the house.
    pub yard_tree_from_house_m: f32,
    /// Grid and share of the trees on back lawns.
    pub yard_tree_spacing_m: f32,
    pub yard_tree_percent: u8,
    /// Share of garden boundaries that are hedges instead of picket fences;
    /// paved and parking yards are always hedged.
    pub hedge_percent: u8,
    /// Trees, props and sheds keep this far out of a street's space
    /// (house line to house line), metres.
    pub street_clear_m: f32,
    /// Car park on a hall's plot (Keith: parking instead of a garden): this
    /// far from the hall, and only where at least `forecourt_min_m` both ways.
    pub forecourt_inset_m: f32,
    pub forecourt_min_m: f32,
    pub car_park_min_len_m: f32,
    /// Room for trucks before the loading yard of a hall; a car park on
    /// that side lies beyond it.
    pub truck_yard_m: f32,
    pub front_prop: usize,
    /// Block outlines run along street centres: moved in by this much.
    pub block_inset_m: f32,
    pub market_inset_m: f32,
    /// The market paving lies over the sidewalks round it (a hair above
    /// them) up to this far from the curb, its corners rounded like the
    /// curbs; moved in by the house-line distance it left the corners at
    /// the junctions bare (Keith's screenshot 09.12.2026).
    pub market_paving_inset_m: f32,
    pub market_corner_radius_m: f32,
    pub park_tree_spacing_m: f32,
    pub pond_min_m2: f32,
    /// Parks on the building grid (Keith: real parks with paths and a
    /// playground): path width, a round path set in from the edge with
    /// 45-degree corners in parks at least `park_ring_min_m` across, the
    /// middle by kind (paved square with a fountain, playground, small
    /// square with benches), benches along the paths.
    /// Trees on small town squares this far apart.
    pub square_tree_spacing_m: f32,
    pub park_path_w_m: f32,
    pub park_ring_min_m: f32,
    pub park_ring_inset_m: f32,
    pub park_ring_chamfer_m: f32,
    pub park_plaza_m: f32,
    pub park_meadow_plaza_m: f32,
    pub park_playground_m: [f32; 2],
    pub park_bench_every_m: f32,
    /// A street side longer than this gets two entrances (at the thirds).
    pub park_entrance_split_m: f32,
    /// Until the game names the kind: meadow, playground and fountain in
    /// percent, playgrounds and fountains only in parks this large.
    pub park_kind_percent: [u8; 3],
    pub park_playground_min_m2: f32,
    pub park_fountain_min_m2: f32,
    /// Side of the slab joint square around the market fountain.
    pub market_joints_m: f32,
    /// Widest wedge between two row houses that a wall fills.
    pub wedge_max_m: f64,
}

/// Limits and speeds of the city camera (engine crate `orbitcam`).
pub type CameraStyle = orbitcam::OrbitSettings;

/// The planet around the city (`world::globe_view`).
#[derive(Clone, Debug, Deserialize)]
pub struct GlobeViewStyle {
    /// Cells per cube face edge asked of `world.globe`.
    pub grid_n: usize,
    /// Farthest camera distance, metres (the orbit).
    pub max_distance_m: f32,
    /// Zoom bands by camera distance, nearest first: name and far end in
    /// metres (the last band has no end).
    pub bands: Vec<(String, f32)>,
    /// Pole lock: the camera focus stays within this latitude.
    pub max_lat_deg: f32,
    /// Planet water lies this far below its surface, under the city's
    /// sea grid.
    pub sink_m: f32,
    /// Ground tiles (`world::planet_tiles`): steps per tile edge asked of
    /// `world.tile`, the finest level, and a tile splits in four when the
    /// camera is closer than `split` tile edges.
    pub tile_n: u32,
    /// Seen from the orbit the planet is at least this fine.
    pub tile_min_level: u32,
    pub tile_max_level: u32,
    pub tile_split: f64,
    /// Time per frame for building new tiles, milliseconds (at least one).
    pub tile_budget_ms: f32,
    /// Tiles kept in memory; unused ones beyond this are dropped.
    pub tile_keep: usize,
    /// Edges hang down this many grid steps against cracks between levels.
    pub tile_skirt_steps: f64,
    /// Under the city ground (inset by `city_inset_m`) tiles drop by
    /// `city_sink_m`, hidden by the city's own terrain.
    pub city_inset_m: f32,
    pub city_sink_m: f32,
    /// Palette colour by ground letter of `world.tile`; water deeper than
    /// `deep_water_m` takes `deep_water`.
    pub grounds: BTreeMap<String, String>,
    pub deep_water: String,
    pub deep_water_m: f32,
    /// Background in space, blended in between the two distances.
    pub space: String,
    pub space_from_m: f32,
    pub space_full_m: f32,
    pub sky: SkyStyle,
    pub marks: MarkStyle,
    /// Other cities seen from afar: a flat disc of this radius and colour.
    pub city_radius_m: f32,
    pub city: String,
}

impl WorldStyle {
    pub const SOURCE: &'static str = include_str!("../../world-style.ron");

    pub fn builtin() -> Result<Self, String> {
        let style: Self = ron::from_str(Self::SOURCE).map_err(|e| format!("world-style.ron: {e}"))?;
        style.view_ranges.check().map_err(|e| format!("world-style.ron: {e}"))?;
        if let Some((prefix, class)) = style.view_models.iter().find(|(_, c)| !style.view_ranges.classes.contains_key(c)) {
            return Err(format!("world-style.ron: view_models: {prefix} names the unknown class {class}"));
        }
        Ok(style)
    }

    /// Class of `view_ranges` a model is drawn by.
    pub fn view_class(&self, model: &str) -> Option<&str> {
        self.view_models.iter().find(|(prefix, _)| model.starts_with(prefix.as_str())).map(|(_, c)| c.as_str())
    }

    /// Components that draw the meshes of `model` by its class's distances.
    /// No class has a simpler stand-in yet, so the full model stays up to
    /// the class's last distance.
    pub fn view_tag(&self, model: &str) -> Option<viewrange::Tag> {
        self.view_ranges.tag(self.view_class(model)?, viewrange::Step::Whole)
    }

    /// The model drawn for `id`: its stand-in from `model_swap` (the longest
    /// key that `id` starts with, the entry picked by `pick`), else `id`.
    pub fn swapped(&self, id: &str, pick: u64) -> String {
        let hit = self.model_swap.iter().filter(|(k, v)| id.starts_with(k.as_str()) && !v.is_empty()).max_by_key(|(k, _)| k.len());
        hit.map_or_else(|| id.to_owned(), |(_, v)| v[(pick % v.len() as u64) as usize].clone())
    }
}

/// Names and borders on the planet (`world::map_marks`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkStyle {
    /// City names show from this camera distance, metres.
    pub names_from_m: f32,
    /// From here on only capitals keep their name.
    pub capitals_only_from_m: f32,
    pub country_names_from_m: f32,
    pub borders_from_m: f32,
    /// Names sit this far over the ground of their place, metres.
    pub label_lift_m: f32,
    /// Names closer to the planet's edge than this share are hidden.
    pub edge_margin: f32,
    pub shadow_color: String,
    pub shadow_alpha: f32,
    pub shadow_px: f32,
    pub border_color: String,
    pub border_alpha: f32,
    /// Width of the border lines on screen, pixels.
    pub border_px: f32,
    pub border_lift_m: f32,
    /// How much nearer to the camera than the land the lines are drawn (0 to -1).
    pub border_depth_bias: f32,
}

/// The cloud layer (`world::clouds`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CloudStyle {
    /// Height of the layer over the sea level, metres.
    pub height_m: f32,
    /// Side of the square of clouds that repeats around the camera focus.
    pub area_m: f32,
    /// Clouds in the square when all fly.
    pub count: usize,
    /// Size of a cloud in units of the mesh kit's cloud.
    pub size: f32,
    /// Share of the clouds that fly by the game's precipitation (dry, light,
    /// moderate, heavy).
    pub cover_by_rain: Vec<f32>,
    /// A cloud dissolves between these distances to the camera, metres
    /// (measured to its middle); its shadow stays.
    pub dissolve_m: (f32, f32),
    /// Clouds fade out between these distances to the camera.
    pub far_m: (f32, f32),
    /// Drift in metres per second for each Beaufort of wind.
    pub drift_per_bft: f32,
    pub weather_every_s: f32,
    /// From this camera distance on the sun's shadows reach over the whole
    /// view, coarse: object shadows end, cloud shadows carry the picture.
    pub shadows_from_m: f32,
}

/// Haze before the horizon, the atmosphere's rim and the stars (`world::sky`).
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkyStyle {
    /// The ground fades into the sky colour from this share of the way
    /// between the ground below the camera and the horizon.
    pub horizon_fade_from: f32,
    /// The horizon counts as at least this far, metres.
    pub horizon_min_m: f32,
    /// The far plane lies this share of the planet's radius beyond the
    /// horizon, so the rim behind the planet's edge is drawn.
    pub beyond_horizon: f32,
    pub rim_color: String,
    /// Shells of the rim seen from space: (size in planet radii, opacity).
    pub rim_shells: Vec<(f32, f32)>,
    pub star_color: String,
    pub star_count: usize,
    /// Half side of a mean star, in radians of the sky.
    pub star_size: f32,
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
            self.0.get("shadow").copied().unwrap_or(Color::BLACK)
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
    fn models_are_drawn_by_the_distances_of_their_class() {
        let style = WorldStyle::builtin().unwrap();
        // the first matching prefix decides
        assert_eq!(style.view_class("nat_tree_c"), Some("trees"));
        assert_eq!(style.view_class("nat_flowers_a"), Some("small_props"));
        assert_eq!(style.view_class("nat_flower_daisy_a"), Some("ground_cover"));
        assert_eq!(style.view_class("nat_rock_b"), Some("bushes_rocks"));
        assert_eq!(style.view_class("prop_bench_a"), Some("street_furniture"));
        assert_eq!(style.view_class("veh_truck_tractor_a"), Some("heavy_vehicles"));
        assert_eq!(style.view_class("veh_car_compact_a"), Some("cars"));
        // buildings wait for their stand-ins
        assert_eq!(style.view_class("bld_house_a"), None);
        assert!(style.view_tag("bld_house_a").is_none());
        // without a stand-in the model stays to its class's last distance
        // and fades out over the next 15 percent
        let (_, range) = style.view_tag("veh_car_compact_a").unwrap();
        assert_eq!(range.end_margin, 3000.0..3450.0);
        let (_, range) = style.view_tag("prop_bench_a").unwrap();
        assert_eq!(range.end_margin, 600.0..690.0);
        // the distances of the spec the other threads build on
        assert_eq!(style.view_ranges.classes["buildings"], [600.0, 2000.0, 8000.0, 40000.0]);
    }

    #[test]
    fn style_parses_and_uses_only_palette_colours() {
        let style = WorldStyle::builtin().unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let palette = Palette::load(&root).unwrap();
        let ids: Vec<&str> = palette.ids().collect();
        assert!(!ids.is_empty());
        let mut used = vec![
            &style.sun_color,
            &style.fill_color,
            &style.sky_color,
            &style.clear_color,
            &style.fog_color,
            &style.bus_color,
            &style.sky_reflection_color,
            &style.sea.deep_color,
            &style.sea.shallow_color,
            &style.sea.foam_color,
            &style.sea.storm_color,
            &style.sea.horizon_color,
            &style.sea.scatter_color,
            &style.daylight.moon_color,
            &style.daylight.night_sky_color,
            &style.daylight.night_clear_color,
            &style.daylight.night_fog_color,
            &style.daylight.lamp_color,
        ];
        // every furniture and garden model exists
        let exists = |id: &str| {
            ["prop", "nat"].iter().any(|dir| {
                root.join("assets/models").join(dir).read_dir().unwrap().any(|f| f.unwrap().file_name().to_string_lossy().starts_with(&format!("{id}_v")))
            })
        };
        // ... or is built by code
        let kit = procgen::Kit::load(&root).unwrap();
        let known = |id: &str| if id.starts_with(super::super::code_models::PREFIX) { super::super::code_models::mesh(&kit, 1, id).is_some() } else { exists(id) };
        let f = &style.furniture;
        let p = &style.plots;
        let named = f.pieces.iter().map(|p| &p.0).chain(&p.garden_props).chain(&p.park_trees).chain(&p.park_props).chain(&p.market_stalls);
        let named = named.chain(&f.avenue_trees).chain(&f.street_trees).chain([&f.tree_grate, &p.bin_model, &p.logs_model, &p.courtyard_bed_model]).chain(style.model_swap.values().flatten());
        for id in named {
            assert!(id == "bike_rack" || id == "ad_column" || known(id), "{id}");
        }
        assert!(!f.avenue_trees.is_empty() && !f.street_trees.is_empty() && !p.park_trees.is_empty());
        assert_eq!(style.swapped("nat_tree_a", 0), style.model_swap["nat_tree"][0]);
        assert_eq!(style.swapped("veh_car_a", 3), "veh_car_a");
        assert!(style.plots.front_prop < style.plots.garden_props.len());
        used.extend(style.car_colors.iter());
        used.extend(style.plots.end_wall_colors.iter());
        let m = &style.minimap;
        used.extend(m.biomes.values());
        used.extend([&m.ocean, &m.land, &m.city, &m.city_here, &m.atmosphere, &m.night]);
        used.extend([&style.globe.sky.rim_color, &style.globe.sky.star_color, &style.globe.marks.shadow_color, &style.globe.marks.border_color]);
        for biome in m.letters.values() {
            assert!(m.biomes.contains_key(biome), "letter for unknown biome {biome}");
        }
        for c in used {
            assert!(ids.contains(&c.as_str()), "{c} is not a palette colour");
        }
        assert!(style.camera.min_distance_m < style.camera.max_distance_m);
        // the pitch curve starts at the start pitch and runs outwards
        let curve = &style.camera.pitch_curve;
        assert_eq!(curve.first().map(|k| k.pitch_deg), Some(style.camera.pitch_deg));
        assert!(curve.windows(2).all(|w| w[0].distance_m < w[1].distance_m && w[0].pitch_deg <= w[1].pitch_deg));
        assert!(curve.iter().all(|k| k.min_pitch_deg <= k.pitch_deg && k.pitch_deg <= style.camera.max_pitch_deg));
        // zoom bands: growing far ends, the last one open, reaching the orbit
        let bands = &style.globe.bands;
        assert!(bands.len() >= 2 && bands.last().is_some_and(|b| b.1 == 0.0));
        assert!(bands[..bands.len() - 1].windows(2).all(|w| w[0].1 < w[1].1));
        assert!(bands[bands.len() - 2].1 < style.globe.max_distance_m);
        assert!(style.terrain_step_m > 0 && 40 % style.terrain_step_m == 0);
        assert!(super::super::streets::class_of(&style.road_class).is_some());
    }
}

/// Detail of the kit's houses by distance (`house_lod`): the full house
/// within the first step of the class `buildings` in `view_ranges`, kept
/// until `hold` times that; at most
/// `chunks_per_frame` terrain chunks are built in one frame.
#[derive(Clone, Debug, Deserialize)]
pub struct HouseDetail {
    pub hold: f32,
    pub chunks_per_frame: usize,
}

/// Houses of the building kit.
#[derive(Clone, Debug, Deserialize)]
pub struct CodeHouses {
    /// Living space per resident (m²) for poor, middle and rich homes; the
    /// storeys follow from the type's residents over the footprint.
    pub m2_per_resident: [f32; 3],
    /// Fewest and most storeys.
    pub storeys: (u8, u8),
}
