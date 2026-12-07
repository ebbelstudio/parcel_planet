//! Types of content entries and balance files.
//!
//! Field names carry their unit (`_cents`, `_kmh`, `_g`, `_m`, `_mm`,
//! `_minutes`, `_permille`). No floating point numbers: everything is an
//! integer so all platforms compute the same.

use protocol::ids::*;
use serde::{Deserialize, Serialize};

/// Goods group (design: Warengruppen).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GoodsGroup {
    pub id: GoodsGroupId,
    pub name_key: String,
    pub desc_key: String,
    #[serde(default)]
    pub fragile: bool,
    #[serde(default)]
    pub chilled: bool,
    /// Valuable shipments need secured areas and insurance.
    #[serde(default)]
    pub valuable: bool,
    /// Often bound to a deadline (documents, food).
    #[serde(default)]
    pub deadline_bound: bool,
    /// Typical parcel tiers of this group.
    pub typical_tiers: Vec<ParcelTierId>,
}

/// Letter size or parcel tier XS..XL.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParcelTier {
    pub id: ParcelTierId,
    pub name_key: String,
    pub example_key: String,
    pub kind: ShipmentKind,
    pub max_weight_g: u32,
    /// Outer size in millimetres. Letters are flat (`d` = 0); parcels follow
    /// the A-series rule: two parcels of one tier make the next tier.
    pub size_mm: SizeMm,
    /// Sort order from smallest to largest.
    pub order: u8,
}

/// Width × height × depth in whole millimetres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeMm {
    pub w: u32,
    pub h: u32,
    pub d: u32,
}

impl SizeMm {
    /// Volume in cubic millimetres.
    pub fn volume_mm3(self) -> u64 {
        u64::from(self.w) * u64::from(self.h) * u64::from(self.d)
    }

    pub fn dims(self) -> [u32; 3] {
        [self.w, self.h, self.d]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipmentKind {
    Letter,
    Parcel,
}

/// Add-on service (Zusatzleistung).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddOn {
    pub id: AddOnId,
    pub name_key: String,
    pub desc_key: String,
    pub applies_to: Vec<ShipmentKind>,
}

/// Price tier a firm can choose per service.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceTier {
    pub id: PriceTierId,
    pub name_key: String,
    pub order: u8,
}

/// Vehicle manufacturer in the world.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manufacturer {
    pub id: ManufacturerId,
    pub name_key: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VehicleClass {
    Van,
    Transporter,
    Truck,
    Wagon,
    Ship,
    Plane,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fuel {
    /// Consumption and tank size in litres.
    Diesel { l_per_100km: u32, tank_l: u32 },
    /// Consumption and battery size in kilowatt hours.
    Electric {
        kwh_per_100km: u32,
        battery_kwh: u32,
    },
}

impl Fuel {
    /// Kilometres on a full tank or battery.
    pub fn range_km(self) -> u32 {
        let (per_100km, full) = match self {
            Fuel::Diesel {
                l_per_100km,
                tank_l,
            } => (l_per_100km, tank_l),
            Fuel::Electric {
                kwh_per_100km,
                battery_kwh,
            } => (kwh_per_100km, battery_kwh),
        };
        if per_100km == 0 {
            return 0;
        }
        (u64::from(full) * 100 / u64::from(per_100km)) as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InteriorGrid {
    pub w: u16,
    pub h: u16,
    pub levels: u8,
    /// Edge length of one grid cell in millimetres (spec draft had 0.5 m).
    pub cell_mm: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Availability {
    /// World wealth level from which the model is offered.
    pub min_world_wealth: u32,
}

/// ISO container length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ContainerSize {
    Ft20,
    Ft40,
}

/// Containers a ship carries: exactly the block that stands visibly on its
/// deck, `bays` along the ship, `rows` across, `tiers` high (Keith
/// 07.12.2026: a ship carries what one sees).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContainerLoad {
    pub size: ContainerSize,
    pub bays: u8,
    pub rows: u8,
    pub tiers: u8,
}

impl ContainerLoad {
    /// Number of containers.
    pub fn capacity(&self) -> u32 {
        u32::from(self.bays) * u32::from(self.rows) * u32::from(self.tiers)
    }
}

/// Vehicle model.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vehicle {
    pub id: VehicleModelId,
    pub name_key: String,
    pub manufacturer: ManufacturerId,
    /// Asset id of the 3D model (`assets/models/<model>.glb`).
    pub model: String,
    pub class: VehicleClass,
    pub interior_grid: InteriorGrid,
    pub speed_kmh: u32,
    pub fuel: Fuel,
    pub price_cents: i64,
    /// Fixed daily costs. Until vehicles drive, this is all their upkeep.
    pub maintenance_cents_per_day: i64,
    /// Kilometres between two services, as the manufacturer recommends.
    pub service_interval_km: u32,
    /// Parts and labour of one service in an own service bay; a public
    /// workshop adds `FleetBalance::public_workshop_markup_permille`.
    pub service_cents: i64,
    pub available: Availability,
    /// Ships only: the containers on deck, which are its whole capacity.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub containers: Option<ContainerLoad>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BuildingKind {
    Home,
    Workplace,
    Shop,
    Authority,
    PickupPoint,
}

/// Wealth level of citizens and homes: poor, middle, wealthy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Wealth {
    Poor,
    Mid,
    Rich,
}

impl Wealth {
    pub const ALL: [Wealth; 3] = [Wealth::Poor, Wealth::Mid, Wealth::Rich];

    /// Index into the per-class balance arrays (0 = poor).
    pub fn index(self) -> usize {
        self as usize
    }
}

/// How a building stands on its plot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BuildingForm {
    /// Free-standing, with space around it.
    #[default]
    Detached,
    /// Terraced house: flat blank side walls, stands wall to wall in a row.
    Row,
    /// Corner house of a row: closes a row end or a junction.
    Corner,
    /// Town hall, church: on a large plot facing the market square.
    Landmark,
}

/// Building type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    pub id: BuildingTypeId,
    pub name_key: String,
    pub kind: BuildingKind,
    pub residents: u32,
    pub jobs: u32,
    pub footprint_m: (u32, u32),
    /// Wealth level of the residents. Required for homes, absent otherwise:
    /// citizens take the level of the home they live in.
    #[serde(default)]
    pub wealth: Option<Wealth>,
    /// Model variants (asset ids); rendering picks `building id % len`.
    pub models: Vec<String>,
    #[serde(default)]
    pub form: BuildingForm,
}

/// Parameters of world and city generation.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldGen {
    pub id: String,
    /// Language-neutral syllables for generated names of cities and firms.
    pub syllables: Vec<String>,
    pub name_syllables_min: u8,
    pub name_syllables_max: u8,
    /// Distance between neighbouring city centres of one country.
    pub city_spacing_m: u32,
    /// Distance between the rows of cities of neighbouring countries on a
    /// face; the sea runs between them.
    pub country_spacing_m: u32,
    /// Building types with relative weights per kind. Homes are placed until
    /// every citizen has a flat, workplaces until every job seeker has a job.
    pub homes: Vec<(BuildingTypeId, u32)>,
    pub workplaces: Vec<(BuildingTypeId, u32)>,
    pub shops: Vec<(BuildingTypeId, u32)>,
    /// One shop per this many citizens.
    pub citizens_per_shop: u32,
    /// Landmarks on the market square with the population a city needs
    /// for each; only cities with a square get them.
    #[serde(default)]
    pub landmarks: Vec<(BuildingTypeId, u32)>,
    /// Cities are grouped into countries of about this many cities.
    pub cities_per_country: u16,
    /// Biomes countries are drawn from, with weights.
    pub biomes: Vec<(BiomeId, u32)>,
    pub terrain: TerrainGen,
    pub streets: StreetGen,
    pub ocean: OceanGen,
    pub weather: WeatherGen,
}

/// Streets, blocks and plots of a city: main roads search their way over
/// the terrain, side streets follow a direction field (main roads, shores,
/// contour lines, the market), the faces of the network are the blocks and
/// plots line their edges. Width-like triples are (lane, street, main road).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreetGen {
    /// Raster of the site map (height, water, direction field).
    pub cell_m: u32,
    /// Raster of the path search for main roads.
    pub skeleton_cell_m: u32,
    /// Length of one step of a side street following the direction field.
    pub step_m: u32,
    /// Junctions closer than this merge into one.
    pub junction_min_m: u32,
    /// Bends are rounded: the arc leaves the street at most this far
    /// before the bend, in pieces that turn at most `bend_step_deg`.
    pub bend_tangent_m: u32,
    pub bend_step_deg: u32,
    /// Widest river a bridge crosses.
    pub bridge_max_m: u32,
    /// Road width including pavements.
    pub width_m: (u32, u32, u32),
    /// Path cost of main roads: extra per mille of length for each per
    /// mille of slope squared (divided by 1000), factor for bridge
    /// metres, per mille of the cost on cells another main road uses.
    pub slope_cost: u32,
    pub bridge_cost: u32,
    pub reuse_permille: u32,
    /// Side streets end where the ground is steeper than this.
    pub max_slope_permille: u32,
    /// Main roads leaving the centre (towards neighbours, port, elsewhere).
    pub main_roads: (u32, u32),
    /// Length of a side street in each direction from where it starts.
    pub street_length_m: (u32, u32),
    /// A cross street ends at the first to n-th street it meets.
    pub cross_stops: (u32, u32),
    /// Share of side streets that end at a main road instead of crossing.
    pub main_stop_permille: u32,
    /// Cities from this many citizens get a ring road, at this share of
    /// the city radius.
    pub ring_min_population: u32,
    pub ring_radius_permille: u32,
    /// The town edge swings in and out by up to this share of the radius.
    pub edge_noise_permille: u32,
    /// Weights of the direction field.
    pub field: FieldGen,
    /// First guess of land per building (plot plus share of the street),
    /// for the starting radius.
    pub area_per_building_m2: u32,
    /// The network is laid out this much larger (per mille of the needed
    /// radius) as room to grow into.
    pub reserve_permille: u32,
    /// If the plots do not suffice, the radius grows by this and the city
    /// is laid out again, at most `max_attempts` times.
    pub grow_permille: u32,
    pub max_attempts: u32,
    /// Width of a growth stage (distance band from the centre).
    pub stage_m: u32,
    /// One park per this many citizens (the remainder by chance).
    pub citizens_per_park: u32,
    pub park_radius_m: (u32, u32),
    /// Dense centre of larger cities.
    pub centre: CentreGen,
    /// Plots outside the centre (and in towns without one).
    pub plots: PlotStyle,
}

/// Direction field of the side streets: each source pulls the street
/// direction towards its own with a weight that fades with distance
/// (half at `reach_m`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldGen {
    /// Constant direction of the town, so the field is never empty.
    pub base: u32,
    /// Along main roads, quays and the ring: (weight, reach).
    pub main: (u32, u32),
    /// Along river banks and the coast.
    pub shore: (u32, u32),
    /// Rings around the market square.
    pub market: (u32, u32),
    /// Along contour lines: weight per per mille of slope, and its cap.
    pub contour: (u32, u32),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CentreGen {
    /// Cities from this many citizens get a centre with a market square.
    pub min_population: u32,
    /// Radius of the centre, per mille of the city radius.
    pub radius_permille: u32,
    pub square_radius_m: u32,
    pub plots: PlotStyle,
    /// Plot of a landmark facing the square (width, depth).
    pub landmark_plot_m: (u32, u32),
}

/// How frontage is cut into plots.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlotStyle {
    /// Distance between side roads along a road (block length).
    pub block_m: (u32, u32),
    /// Plot widths along the road, picked at random.
    pub widths_m: Vec<u32>,
    /// Width of corner plots at junctions; 0 for none.
    pub corner_m: u32,
    /// Usual depth from the road; streets lie two of these apart.
    pub depth_m: u32,
    /// Plots reach to the middle of their block, within these limits.
    pub depth_min_m: u32,
    pub depth_max_m: u32,
    /// Plots grow backwards into land left over in their block, up to
    /// this depth.
    pub reach_m: u32,
    /// Front garden depth.
    pub front_m: (u32, u32),
    /// Least yard or garden behind the house.
    pub back_min_m: u32,
    /// Least garden beside a detached house.
    pub side_min_m: u32,
    /// Houses wall to wall.
    pub attached: bool,
    /// Share of the houses in a row that fill their plot and have no
    /// yard (town houses), per mille.
    #[serde(default)]
    pub townhouse_permille: u32,
    /// Share of semi-detached pairs among detached houses.
    pub pair_permille: u32,
    /// What lies behind and beside the house, per mille of the plots:
    /// (garden, garage, parking spaces). The rest is a paved yard.
    pub yard_permille: (u32, u32, u32),
}

/// Sea and coasts: every country is a land strip along the line through its
/// cities; everything farther away is sea. Computed, never stored; only the
/// ports are part of the game state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OceanGen {
    /// Mean distance from a country's city line to its coast.
    pub coast_m: u32,
    /// The coast swings this far in and out (noise amplitude).
    pub coast_noise_m: u32,
    /// Lattice spacing of the coast noise: bays and headlands.
    pub coast_cell_m: u32,
    /// Land within this distance of the shore is beach.
    pub beach_m: u32,
    /// Land rises from the shore to its full height over this distance.
    pub shore_ramp_m: u32,
    /// The sea floor falls to `depth_dm` over this distance from the shore.
    pub shelf_m: u32,
    pub depth_dm: u32,
    /// A city gets a port if the sea is at most this far from its centre;
    /// a country without such a city gets one at its city nearest the sea.
    pub port_max_coast_m: u32,
    /// Step of the search for the coast from a city centre.
    pub port_step_m: u32,
}

/// Weather: computed from seed, place and game time, never stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherGen {
    /// Size of a weather region (lattice spacing of the weather noise).
    pub region_cell_m: u32,
    /// Weather changes every this many game minutes (blended in between).
    pub change_minutes: u32,
    /// Storm cells per cube face and day, moving across the face.
    pub storms_per_face_per_day: u32,
    pub storm_radius_m: (u32, u32),
    pub storm_speed_kmh: (u32, u32),
    pub storm_hours: (u32, u32),
    /// Wind in the storm centre (Beaufort); falls off towards the edge.
    pub storm_bft: u8,
    /// Storms start over the sea within this distance around the countries
    /// of their face.
    pub storm_area_m: u32,
    /// Extra wind over the open sea (Beaufort).
    pub sea_wind_bonus_bft: u8,
}

/// Terrain: a height field with ground types, plus rivers per city.
/// The ground is computed from the seed on demand, never stored; only the
/// rivers are part of the game state. Values that differ between climates
/// live in the biome (`content/biomes/`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainGen {
    /// Lattice spacing of the large hills and of the small bumps.
    pub hill_cell_m: u32,
    pub bump_cell_m: u32,
    pub bump_amplitude_dm: u32,
    /// Lattice spacing of bare soil patches in grassland.
    pub soil_cell_m: u32,
    pub river_width_m: (u32, u32),
    pub river_length_m: u32,
    pub river_segment_m: u32,
    /// Chance per segment that the river turns by one of 16 directions.
    pub river_turn_permille: u32,
    pub river_depth_dm: u32,
    /// Bank of sand or soil beside the water.
    pub bank_width_m: u32,
    /// No building plot closer than this to the water's edge.
    pub plot_clearance_m: u32,
    /// Grid for scatter objects (grass tufts, rocks, trees).
    pub scatter_cell_m: u32,
    /// Largest area one terrain query may cover, in square metres.
    pub max_query_area_m2: u64,
}

/// Climate of a country: shapes the land, the vegetation and the resources.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Biome {
    pub id: BiomeId,
    pub name_key: String,
    pub hill_amplitude_dm: u32,
    /// Ground above this height is rock, above the second one snow.
    pub rock_above_dm: i32,
    pub snow_above_dm: Option<i32>,
    /// Share of bare soil in grassland; ground that would be grass is sand
    /// instead where `grass_is_sand` (deserts).
    pub soil_permille: u32,
    pub grass_is_sand: bool,
    pub rivers_per_city: (u32, u32),
    /// Share of river bank that is sand (rest soil).
    pub bank_sand_permille: u32,
    /// Scatter objects per ground kind, with density per hectare.
    pub scatter: Vec<(Ground, Vec<Scatter>)>,
    /// Resources found in countries of this biome.
    pub resources: Vec<ResourceId>,
    /// Usual wind range (Beaufort) and share of hours with precipitation.
    pub wind_bft: (u8, u8),
    pub rain_permille: u32,
}

/// A natural resource. Only a location factor: it decides which industries
/// settle in a country. Resources are never shipped; the game carries
/// letters and parcels only.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub id: ResourceId,
    pub name_key: String,
    /// Landmark where the resource is won (field, pit, log pile).
    pub model: String,
}

/// An industry. Every country has one industry that works there with a
/// bonus (`balance/economy.ron`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Industry {
    pub id: IndustryId,
    pub name_key: String,
    /// Resources the country must have for the industry to settle there
    /// (location factors, never transported).
    pub inputs: Vec<ResourceId>,
    /// Goods groups its plants send as parcels, besides the letters every
    /// firm sends.
    pub ships: Vec<GoodsGroupId>,
}

/// Where a grid part can be built.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GridSite {
    SortCentre,
    Branch,
    VehicleInterior,
    Wagon,
    FreightTerminal,
    /// An own fleet yard: parking, fuel and service for vehicles away
    /// from the sort centre.
    FleetYard,
}

/// What a grid part does with the parcels that reach it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GridRole {
    /// Takes parcels from a docked truck, swap body or container; staff
    /// put them on the belt.
    Unload,
    /// Carries parcels along.
    Belt,
    /// Reads the destination from the label; may fail (`ScannerSpec`).
    Scanner,
    /// A fork: sends each parcel left or right by its scan result.
    Diverter,
    /// Raised belt that drops each parcel into the chute of its destination.
    ChuteSorter,
    /// Spiral conveyor between levels.
    Spiral,
    /// Staff read rejected parcels by hand and put them back on the belt.
    ManualCheck,
    /// Diesel pump for the firm's own vehicles.
    FuelPump,
    /// Charging point for the firm's own electric vehicles.
    Charger,
    /// Workshop bay where mechanics service and repair vehicles.
    ServiceBay,
}

impl GridRole {
    /// Parts that serve vehicles, not parcels: they count vehicles per
    /// day instead of parcels per hour.
    pub fn serves_vehicles(self) -> bool {
        matches!(
            self,
            GridRole::FuelPump | GridRole::Charger | GridRole::ServiceBay
        )
    }
}

/// How well a scanner reads labels. Failure is never without cause: it
/// depends on the scanner and on the label of the parcel.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScannerSpec {
    /// Unread parcels with a clean printed label, in permille.
    pub fail_printed_permille: u32,
    /// Unread parcels with a handwritten label, in permille.
    pub fail_handwritten_permille: u32,
    /// Unread parcels with a damaged or covered label, in permille.
    pub fail_damaged_permille: u32,
}

/// A part for the grid editors (`content/grid_parts/`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GridPart {
    pub id: GridPartId,
    pub name_key: String,
    pub desc_key: String,
    pub role: GridRole,
    pub sites: Vec<GridSite>,
    /// Footprint in cells of the site (width, depth).
    pub size_cells: (u32, u32),
    /// Height in levels.
    pub levels: u32,
    /// Parcels per hour at full staff (parts for parcels only).
    #[serde(default)]
    pub throughput_per_hour: u32,
    /// Vehicles per day at full staff (parts for vehicles only).
    #[serde(default)]
    pub vehicles_per_day: u32,
    /// Workers needed at full throughput; fewer workers, less throughput.
    pub staff: u32,
    /// Chutes of a chute sorter, one destination each.
    #[serde(default)]
    pub chutes: u32,
    /// Scanners only.
    #[serde(default)]
    pub scanner: Option<ScannerSpec>,
    pub price_cents: i64,
    pub upkeep_cents_per_day: i64,
}

/// The five ground kinds the terrain generator knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Ground {
    Grass,
    Soil,
    Sand,
    Rock,
    Snow,
    Water,
}

impl Ground {
    pub const ALL: [Ground; 6] = [
        Ground::Grass,
        Ground::Soil,
        Ground::Sand,
        Ground::Rock,
        Ground::Snow,
        Ground::Water,
    ];

    /// One distinct letter for text maps (`terrain.patch`).
    pub fn letter(self) -> char {
        match self {
            Ground::Grass => 'g',
            Ground::Soil => 'd',
            Ground::Sand => 's',
            Ground::Rock => 'r',
            Ground::Snow => 'n',
            Ground::Water => 'w',
        }
    }

    /// Stable lower-case name used in queries and file names.
    pub fn as_str(self) -> &'static str {
        match self {
            Ground::Grass => "grass",
            Ground::Soil => "soil",
            Ground::Sand => "sand",
            Ground::Rock => "rock",
            Ground::Snow => "snow",
            Ground::Water => "water",
        }
    }
}

/// Look and decoration of one ground kind (`content/terrain/`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GroundType {
    pub ground: Ground,
    pub name_key: String,
    /// Texture `assets/terrain/<texture>.png`.
    pub texture: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scatter {
    pub model: String,
    pub per_hectare: u32,
}

/// Game start preset. Settings are data, not special code.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    pub id: SetupId,
    pub name_key: String,
    pub worldgen: String,
    pub cities: u16,
    pub citizens: u32,
    pub start_capital_cents: i64,
    pub world_wealth: u32,
    /// Foreign markets open from the start, as if every state post were
    /// gone: a scenario and test setting.
    #[serde(default)]
    pub open_markets: bool,
}

/// `balance/time.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TimeBalance {
    /// Game seconds per simulation tick.
    pub seconds_per_tick: u32,
    pub days_per_week: u8,
    /// Weekdays 0..days_per_week that are working days.
    pub workdays: Vec<u8>,
    /// Ticks per real second for the three game speeds.
    pub speeds_ticks_per_second: Vec<u32>,
    /// Hour at which a new day starts (day.started event, daily costs).
    pub day_start_hour: u8,
}

/// Per social class values. Index 0 = poor, 1 = middle, 2 = wealthy.
pub type PerClass<T> = [T; 3];

/// `balance/citizens.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CitizenBalance {
    pub class_share_permille: PerClass<u32>,
    pub start_wealth_cents: PerClass<i64>,
    /// Share of citizens with a job (others: children, retired, unemployed).
    pub employed_permille: u32,
    pub work_start_earliest_minute: u32,
    pub work_start_spread_minutes: u32,
    pub shift_minutes: u32,
    pub shopping_permille: PerClass<u32>,
    pub shopping_stay_minutes: u32,
    /// Minute of day at which citizens without work go shopping (plus spread).
    pub errand_earliest_minute: u32,
    pub errand_spread_minutes: u32,
    /// 0 = walk, 1 = bus, 2 = car.
    pub travel_mode: PerClass<u8>,
    pub walk_speed_kmh: u32,
    pub bus_speed_kmh: u32,
    pub car_speed_kmh: u32,
}

/// `balance/prices.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceBalance {
    pub default_tier: PriceTierId,
    pub tier_factor_permille: Vec<(PriceTierId, u32)>,
    pub base_price_cents: Vec<(ParcelTierId, i64)>,
    pub addon_surcharge_cents: Vec<(AddOnId, i64)>,
}

/// All balance files.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Balance {
    pub time: TimeBalance,
    pub citizens: CitizenBalance,
    pub prices: PriceBalance,
    pub economy: EconomyBalance,
    pub licenses: LicenseBalance,
    pub fleet: FleetBalance,
}

/// `balance/fleet.ron`: fuel, service and breakdowns of vehicles. The
/// automatic fleet care plans with these values; the player only sets the
/// policy (refuel level, service interval, reserve vehicles).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FleetBalance {
    /// Base price of diesel and of power.
    pub diesel_cents_per_l: i64,
    pub power_cents_per_kwh: i64,
    /// Extra at public stations and chargers, in permille of the base price.
    pub public_fuel_markup_permille: u32,
    /// Discount at the firm's own pumps (bulk delivery), in permille.
    pub own_fuel_discount_permille: u32,
    /// Extra a public workshop charges on `Vehicle::service_cents`.
    pub public_workshop_markup_permille: u32,
    /// Time a vehicle is away for one service.
    pub own_service_minutes: u32,
    pub public_service_minutes: u32,
    /// A stop at a public station; a public fast charge to 80 %.
    pub refuel_stop_minutes: u32,
    pub public_fast_charge_minutes: u32,
    /// Range the planner always keeps in the tank, in permille of the
    /// full range.
    pub range_reserve_permille: u32,
    /// Default policy: refuel below this level, in permille of the tank.
    pub default_refuel_below_permille: u32,
    /// Service interval the player may set, in permille of the
    /// manufacturer's interval.
    pub service_interval_min_permille: u32,
    pub service_interval_max_permille: u32,
    /// Breakdowns per 1000 km in permille: when serviced on time, extra
    /// per full interval overdue, extra per 100 days of age.
    pub breakdown_base_permille_per_1000km: u32,
    pub breakdown_overdue_permille_per_1000km: u32,
    pub breakdown_age_permille_per_1000km_per_100_days: u32,
    /// Waiting for the tow truck after a breakdown.
    pub breakdown_wait_minutes: u32,
    /// Towing to the workshop: fixed and per km.
    pub tow_base_cents: i64,
    pub tow_cents_per_km: i64,
    /// A repair after a breakdown, in permille of a service.
    pub repair_permille_of_service: u32,
}

/// `balance/licenses.ron`: the postal licence a firm buys in a country
/// whose state post is gone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LicenseBalance {
    /// Price of a first licence in a country.
    pub base_price_cents: i64,
    /// Extra on the base price for every earlier revocation in that
    /// country, in permille of the base price.
    pub surcharge_permille_per_revocation: u32,
    /// Licence fee, due every `fee_interval_days`.
    pub fee_cents: i64,
    pub fee_interval_days: u32,
    /// Unpaid fees in a row that revoke the licence.
    pub missed_fees_to_revoke: u32,
    /// Warnings within `warning_days` that revoke the licence.
    pub warnings_to_revoke: u32,
    /// Days a warning counts.
    pub warning_days: u32,
    /// Days after a revocation before the licence can be bought again.
    pub lockout_days: u32,
}

/// `balance/economy.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EconomyBalance {
    /// Extra output of a country's favoured industry, in permille.
    pub favoured_industry_bonus_permille: u32,
}
