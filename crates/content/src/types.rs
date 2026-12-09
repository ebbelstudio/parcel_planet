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

/// What the ground floor of a house is used for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroundUse {
    #[default]
    Home,
    Shop,
    Kiosk,
    Workshop,
}

/// Building zones of a town, as European towns keep them apart: no home
/// stands between factories. Ordered from quiet to loud.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Zone {
    /// Homes, with the shops a neighbourhood needs.
    #[default]
    Housing,
    /// The core: homes, shops, offices and small workshops side by side.
    Mixed,
    /// Trade estate: workshops, halls, markets; no homes.
    Trade,
    /// Industrial estate: factories and large halls; no homes.
    Industry,
}

fn one_storey() -> (u8, u8) {
    (1, 1)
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
    /// Fewest and most storeys of a house of this type.
    #[serde(default = "one_storey")]
    pub storeys: (u8, u8),
    /// Shops and small workplaces: what they are as the ground floor of a
    /// house. None: by kind (a shop is a shop, anything else a home), and
    /// a workplace without it never moves into a ground floor.
    #[serde(default)]
    pub ground: Option<GroundUse>,
    /// Workplaces that belong into a trade or industrial estate (`trade`,
    /// `industry`): they stand there and not among homes. In the core
    /// (mixed zone) a trade building may still stand in a row.
    #[serde(default)]
    pub zone: Option<Zone>,
    /// A hall built by code instead of a model (`models` stays empty):
    /// what it is used for. A hall stands in an estate only, and its
    /// footprint is the size it has on a plot that is large enough; on a
    /// smaller plot the hall is smaller (see `hall_min_permille`).
    #[serde(default)]
    pub hall: Option<HallTrade>,
    /// Halls: depth of the forecourt between street and building, the
    /// car park of a supermarket.
    #[serde(default)]
    pub forecourt_m: u32,
    /// Towns with fewer inhabitants get no building of this type.
    #[serde(default)]
    pub min_population: u32,
    /// Parking spaces for customers on the plot of a business that
    /// stands on its own; spaces for the staff follow from the jobs
    /// (`staff_stall_permille`).
    #[serde(default)]
    pub customer_stalls: u32,
}

/// What a hall is used for; the look follows from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HallTrade {
    Workshop,
    Warehouse,
    Factory,
    /// Supermarket: glazed front to the car park, loading at the back.
    Market,
}

/// Side of a hall with the loading gates and ramps, seen from the street.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HallYard {
    Front,
    Left,
    Back,
    Right,
}

/// Parameters of world and city generation.
/// Given names of citizens by sex.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GivenNames {
    pub female: Vec<String>,
    pub male: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldGen {
    pub id: String,
    /// Language-neutral syllables for generated names of cities and firms.
    pub syllables: Vec<String>,
    pub name_syllables_min: u8,
    pub name_syllables_max: u8,
    /// Given names of citizens, language-neutral (not translated): female
    /// and male. A citizen's family name is made of `syllables`.
    pub given_names: GivenNames,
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
    /// Planets a setup can choose from, by name (`Setup::planet`).
    pub planets: std::collections::BTreeMap<String, PlanetGen>,
    pub terrain: TerrainGen,
    pub build_grid: BuildGrid,
    pub streets: StreetGen,
    pub ocean: OceanGen,
    pub weather: WeatherGen,
}

/// Building grid of the whole planet (docs/konzepte/bauraster.md). There is
/// no grid over the globe: every city and building area measures on its own
/// flat chart in these steps. Streets stay free curves and the grid follows
/// them: plot boundaries are whole modules along a street, building lines
/// and depths whole modules across it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildGrid {
    /// Fine step: sort centres, branches, fleet yards, street junctions.
    pub fine_m: u32,
    /// Base module: plots, building lines, house sizes, street space.
    pub module_m: u32,
    /// Coarse step: terminal places, grid overlay when zoomed out.
    pub coarse_m: u32,
}

impl WorldGen {
    /// Every measure of this world generation that must be a whole number
    /// of grid modules, by its path in the data file.
    pub fn grid_measures(&self) -> Vec<(String, u32)> {
        let mut out = Vec::new();
        let s = &self.streets;
        let (a, b, c) = s.width_m;
        for (k, v) in [("lane", a), ("street", b), ("main", c)] {
            out.push((format!("streets.width_m.{k}"), v));
        }
        out.push(("streets.junction_apart_m".into(), s.junction_apart_m));
        let n = &s.net;
        for (name, pairs) in [
            ("depth_m", [n.depth_m.0, n.depth_m.1]),
            ("block_m", [n.block_m.0, n.block_m.1]),
            ("estate_depth_m", [n.estate_depth_m.0, n.estate_depth_m.1]),
            ("estate_block_m", [n.estate_block_m.0, n.estate_block_m.1]),
        ] {
            for (i, (lo, hi)) in pairs.into_iter().enumerate() {
                out.push((format!("streets.net.{name}.{i}.0"), lo));
                out.push((format!("streets.net.{name}.{i}.1"), hi));
            }
        }
        let centre = &s.centre;
        out.push((
            "streets.centre.landmark_plot_m.0".into(),
            centre.landmark_plot_m.0,
        ));
        out.push((
            "streets.centre.landmark_plot_m.1".into(),
            centre.landmark_plot_m.1,
        ));
        for (name, p) in [
            ("streets.centre.plots", &centre.plots),
            ("streets.plots", &s.plots),
        ] {
            for (i, w) in p.widths_m.iter().enumerate() {
                out.push((format!("{name}.widths_m.{i}"), *w));
            }
            out.push((format!("{name}.corner_m"), p.corner_m));
            out.push((format!("{name}.depth_m"), p.depth_m));
            out.push((format!("{name}.depth_min_m"), p.depth_min_m));
            out.push((format!("{name}.depth_max_m"), p.depth_max_m));
            out.push((format!("{name}.front_m.0"), p.front_m.0));
            out.push((format!("{name}.front_m.1"), p.front_m.1));
        }
        for (name, p) in &self.planets {
            out.push((
                format!("planets.{name}.seam_clearance_m"),
                p.seam_clearance_m,
            ));
        }
        let (workshop, warehouse, factory, market) = s.hall_apron_m;
        for (k, v) in [("workshop", workshop), ("warehouse", warehouse), ("factory", factory), ("market", market)] {
            out.push((format!("streets.hall_apron_m.{k}"), v));
        }
        out.push(("streets.hall_drive_m".into(), s.hall_drive_m));
        out
    }
}

/// Streets, blocks and plots of a city: the streets run along the rows
/// and columns of the building grid, the faces of the network are the
/// blocks and plots line their edges. Width-like triples are (lane, street, main road).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreetGen {
    /// Raster of the site map (height, water).
    pub cell_m: u32,
    /// Junctions closer than this merge into one.
    pub junction_min_m: u32,
    /// Two streets leave a junction at least this far apart in direction;
    /// of a sharper pair the lesser street is taken out.
    pub junction_min_deg: u32,
    /// Two streets that end on the same street meet it exactly opposite
    /// each other or at least this far apart.
    pub junction_apart_m: u32,
    /// A garage or parking in the yard needs a way in: a drive this wide
    /// beside a detached house, or a gateway through a row house at least
    /// this wide.
    pub drive_m: u32,
    /// A plot in a block is at its back at least this wide, per mille of
    /// its front: on the inside of a bend its sides close in, and it ends
    /// where it would become a spike (0: no limit).
    #[serde(default)]
    pub taper_min_permille: u32,
    pub passage_house_m: u32,
    /// A shop, kiosk or small workshop can be the ground floor of a row
    /// house with flats above: per mille of the homes in rows on busy
    /// streets (main roads, around the market) and elsewhere that take one
    /// while such a business looks for a place.
    #[serde(default)]
    pub ground_trade_busy_permille: u32,
    #[serde(default)]
    pub ground_trade_permille: u32,
    /// Land of a trade or industrial estate, per mille of the plots its
    /// buildings ask for (streets and odd ends come on top). 0: no
    /// estates, such buildings stand anywhere.
    #[serde(default)]
    pub zone_plot_permille: u32,
    /// Where the estate lies, per mille of the town radius: no nearer to
    /// the centre than the first, its first block nearest the second
    /// (measured: on a main road at half to two thirds of the radius).
    #[serde(default)]
    pub zone_ring_permille: (u32, u32),
    /// Land round a hall on its plot, per mille of the hall: to each side
    /// of its width, and before and behind its depth together (a third
    /// of it lies before the hall, the rest is the yard behind).
    #[serde(default)]
    pub hall_margin_permille: (u32, u32),
    /// A hall on a plot too small for its footprint is built smaller,
    /// down to this share of its width and depth.
    #[serde(default)]
    pub hall_min_permille: u32,
    /// Room behind a hall with loading gates for a lorry to turn and back
    /// up to a gate, in metres from the wall: workshop (van), warehouse
    /// and factory (articulated lorry), supermarket (rigid lorry).
    #[serde(default)]
    pub hall_apron_m: (u32, u32, u32, u32),
    /// Width of the drive beside a hall from the street to its yard.
    #[serde(default)]
    pub hall_drive_m: u32,
    /// Parking spaces for the staff on the plot of a business, per
    /// thousand jobs.
    #[serde(default)]
    pub staff_stall_permille: u32,
    /// Yard a parking space takes with its share of the lane; a plot
    /// holds no more spaces than its yard has room for.
    #[serde(default)]
    pub stall_m2: u32,
    /// Widest river a bridge crosses.
    pub bridge_max_m: u32,
    /// Road width including pavements.
    pub width_m: (u32, u32, u32),
    /// Land steeper than this from one side of a block to the other
    /// stays green.
    pub max_slope_permille: u32,
    /// Outside the centre a street of at least this length may end blind.
    pub dead_end_min_m: u32,
    /// Side of the square a cul-de-sac ends in; the lane and the footpath
    /// behind it take land as wide.
    pub turn_square_m: u32,
    /// Width of a footpath (usage "footpath").
    pub path_width_m: u32,
    /// The town edge swings in and out by up to this share of the radius.
    pub edge_noise_permille: u32,
    /// Measures of the building land between the streets.
    pub net: NetGen,
    /// The shopping street of larger towns.
    pub pedestrian: PedestrianGen,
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
    /// How many parks per mille are a playground and a square with a
    /// fountain; the rest are meadows.
    pub park_kind_permille: (u32, u32),
    /// Least area of a park with a playground and with a fountain, m².
    pub park_kind_min_m2: (u32, u32),
    /// A side of a park longer than this has two entrances, on its thirds.
    pub park_two_entrances_m: u32,
    /// Dense centre of larger cities.
    pub centre: CentreGen,
    /// Plots outside the centre (and in towns without one).
    pub plots: PlotStyle,
}

impl StreetGen {
    /// Room behind a hall of this trade to turn and back up to its gates,
    /// in metres (`hall_apron_m`).
    pub fn hall_apron_m(&self, trade: HallTrade) -> u32 {
        let (workshop, warehouse, factory, market) = self.hall_apron_m;
        match trade {
            HallTrade::Workshop => workshop,
            HallTrade::Warehouse => warehouse,
            HallTrade::Factory => factory,
            HallTrade::Market => market,
        }
    }
}

/// The pedestrian zone: one street from the market square that is closed
/// to cars (Keith, 08.12.2026: a shopping street as in Frankfurt).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PedestrianGen {
    /// Towns from this many inhabitants have one.
    pub min_citizens: u32,
    /// Its length: the first value in a town of `min_citizens`, the
    /// second from `full_citizens` on.
    pub length_m: (u32, u32),
    pub full_citizens: u32,
    /// From junction to junction it keeps its way within this angle.
    pub bend_deg: u32,
}

/// Measures of the building land between the streets. Pairs are
/// (centre, outside).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetGen {
    /// Depth of the building land between two streets that run the same
    /// way: (least, most). Two rows of plots stand back to back in it.
    pub depth_m: ((u32, u32), (u32, u32)),
    /// Length of the building land between two cross streets: (least, most).
    pub block_m: ((u32, u32), (u32, u32)),
    /// Trade and industrial estates have larger blocks
    /// (`docs/berichte/stadtmuster-gewerbe.md`). Like `depth_m` and
    /// `block_m`, as pairs for (trade, industry).
    pub estate_depth_m: ((u32, u32), (u32, u32)),
    pub estate_block_m: ((u32, u32), (u32, u32)),
    /// Land the net lays out for an estate, in per mille of the land its
    /// plots need: streets and odd corners take the rest.
    pub estate_land_permille: u32,
    /// A through street runs on over open land between two built parts
    /// of the town if they are no farther apart.
    pub gap_max_m: u32,
    /// The town reaches out along its main roads and falls back between
    /// them, by this share of the radius in all.
    pub lobe_permille: u32,
    /// Towns from this many citizens get diagonal streets: so many
    /// (least, most), each from a corner of the market at 45 degrees
    /// through its quarter.
    pub diagonal_min_population: u32,
    pub diagonals: (u32, u32),
    /// Outside the core, of a hundred streets between two blocks: so
    /// many are a cul-de-sac with a footpath on to the street behind,
    /// so many are left out, which joins two blocks to an L or a T.
    pub court_percent: u32,
    pub merge_percent: u32,
    /// Of a hundred such streets that end in a crossing, in the core as
    /// well: so many are left out, which makes the crossing a T-junction.
    pub cross_percent: u32,
    /// Grown quarters: the core, and land with water within
    /// `grown_reach_m` or rising by more than `grown_slope_permille`
    /// across twice that reach. There so many of a hundred streets
    /// between two blocks are left out, and no lane ends blind.
    pub grown_percent: u32,
    pub grown_reach_m: u32,
    pub grown_slope_permille: u32,
    /// Least length of the footpath behind a cul-de-sac.
    pub path_min_m: u32,
    /// One small square in the core per this many citizens (0: none),
    /// a block with sides of (least, most); the blocks that touch a
    /// square or the market with a corner have it cut off by so much.
    pub citizens_per_square: u32,
    pub square_side_m: (u32, u32),
    pub square_cut_m: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CentreGen {
    /// Cities from this many citizens get a centre with a market square.
    pub min_population: u32,
    /// Radius of the centre, per mille of the city radius.
    pub radius_permille: u32,
    /// The edge of the centre is no circle: so far it swings in and out.
    pub edge_swing_permille: u32,
    pub square_radius_m: u32,
    /// Main roads leave the market along its sides and run straight for
    /// this far, so that the blocks next to the square have right angles.
    pub exit_m: u32,
    pub plots: PlotStyle,
    /// Plot of a landmark facing the square (width, depth).
    pub landmark_plot_m: (u32, u32),
    /// Houses in rows are higher towards the middle: storeys on top of
    /// those of the building type, up to a distance from the middle in
    /// per mille of the centre radius; nearest ring first.
    #[serde(default)]
    pub storey_rings: Vec<(u32, u8)>,
    /// The middle of a town is sealed: per mille of the gardens that are
    /// paved yards instead, up to a distance from the middle in per
    /// mille of the centre radius; nearest ring first.
    #[serde(default)]
    pub sealed_rings: Vec<(u32, u32)>,
    /// One more park inside the dense centre per this many citizens, on
    /// top of the parks of the town (0: none).
    #[serde(default)]
    pub citizens_per_park: u32,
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
    /// Depth of a plot on the open edge of the town, within these limits;
    /// inside a block plots reach its middle, however deep it is.
    pub depth_min_m: u32,
    pub depth_max_m: u32,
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
    /// Share of garden plots that take up to twice the frontage their
    /// house needs: plots are not all of one size.
    #[serde(default)]
    pub wide_permille: u32,
    /// A strip between two streets that is too shallow for a plot still
    /// takes houses from this depth on; they reach from street to street.
    /// 0: such strips stay empty.
    #[serde(default)]
    pub strip_min_m: u32,
    /// Share of plots with a shed at the back of the yard, and its size
    /// (width, depth).
    #[serde(default)]
    pub shed_permille: u32,
    #[serde(default)]
    pub shed_m: (u32, u32),
    /// Share of plots with a second house at the back, where the plot is
    /// deep enough, and its size (width, depth).
    #[serde(default)]
    pub rear_house_permille: u32,
    #[serde(default)]
    pub rear_house_m: (u32, u32),
    /// Share of semi-detached pairs among detached houses.
    pub pair_permille: u32,
    /// What lies behind and beside the house, per mille of the plots:
    /// (garden, garage, parking spaces). The rest is a paved yard.
    pub yard_permille: (u32, u32, u32),
}

/// Sea ports. The sea itself comes from the planet; only the ports are part
/// of the game state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OceanGen {
    /// A city gets a port if the sea is at most this far from its centre;
    /// a country without such a city gets one at its city nearest the sea.
    pub port_max_coast_m: u32,
    /// Step of the search for the coast from a city centre.
    pub port_step_m: u32,
}

/// The public long-distance network of a planet: rail, airports, sea
/// lanes and the speeds that give the travel times of `world.route`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NetworkGen {
    /// Steepest rail line.
    pub rail_max_rise_permille: u32,
    /// The trunk line takes a town along for at most this much detour.
    pub rail_detour_percent: u32,
    /// Stations a country gets, if it has that many towns.
    pub rail_stations: u32,
    /// An airport lies this far outside its town (least, most).
    pub airport_ring_m: (u32, u32),
    /// The largest town beside the capital gets the second airport of its
    /// country, if it is further than this by road from the capital.
    pub second_airport_road_m: u32,
    /// A country with fewer towns has one airport only.
    pub second_airport_min_towns: u32,
    /// Cost of sea that already carries a lane, and of sea next to land.
    pub lane_reuse_permille: u32,
    pub shallow_cost_permille: u32,
    /// Speeds on the public network.
    pub road_kmh: u32,
    pub rail_kmh: u32,
    pub sea_kmh: u32,
    pub air_kmh: u32,
}

/// One planet: size, grid and the rules for land, countries and towns
/// (`docs/specs/weltkugel.md`). The planet is computed from the seed and
/// never stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanetGen {
    pub radius_m: u32,
    /// Coarse cells per edge of a cube face; even.
    pub cells: u32,
    pub land_permille: u32,
    pub plates: u32,
    pub countries: u32,
    pub cities_per_country: u32,
    /// Least distance between capitals.
    pub capital_spacing_m: u32,
    /// Least and greatest distance between the towns of a country.
    pub city_spacing_m: (u32, u32),
    /// The lead biome of a country is counted within this distance of its capital.
    pub capital_region_m: u32,
    /// A harbour shore lies at most this far from a capital.
    pub coast_reach_m: u32,
    /// Towns closer than this get a direct road.
    pub shortcut_m: u32,
    /// A town keeps this distance from the border to another country.
    pub border_clearance_m: u32,
    /// One road crossing per this length of a land border, at least one
    /// and at most `crossings_max`, `crossing_spacing_m` apart.
    pub crossing_per_border_m: u32,
    pub crossings_max: u32,
    pub crossing_spacing_m: u32,
    /// A town centre keeps this distance from the seams of the building
    /// grid and from the ice caps.
    pub seam_clearance_m: u32,
    pub network: NetworkGen,
    pub country_area_km2: u32,
    pub lead_biome_km2: u32,
    /// Height of the highest peak.
    pub peak_dm: u32,
    pub erosion_rounds: u32,
    /// Worlds tried per seed until one passes the checks of the spec.
    pub attempts: u32,
    /// Countries must pass the checks of the full planet (continents,
    /// borders, island country, five lead biomes). Off for test planets.
    pub strict: bool,
    /// Building grid over the whole sphere (docs/konzepte/bauraster.md).
    pub grid: PlanetGridGen,
}

/// Global building grid after Dyson Sphere Program: rows of one module,
/// latitude bands with a fixed column count, seams between them, meridians
/// on cell edges, ice caps. The radius is the planet's `radius_m`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanetGridGen {
    /// Rows from the equator to a pole: a quarter meridian in modules.
    pub rows_per_quarter: u32,
    /// Row height and nominal cell width; equals `build_grid.module_m`.
    pub module_m: u32,
    /// Greatest stretch or squeeze of a cell's width within a band.
    pub tolerance_permille: u32,
    /// Column counts are multiples of this (24 meridians × 16 cells of the 32-m lines).
    pub col_multiple: u32,
    /// Meridians on cell edges in every band; they are the time zone borders.
    pub meridians: u32,
    /// Seams lie on multiples of this many rows (the 32-m lines).
    pub seam_rows: u32,
    /// First row of the ice caps, which are never built on.
    pub ice_row: u32,
}

impl PlanetGen {
    /// The numbers of the planet grid crate.
    pub fn grid_params(&self) -> grid::Params {
        let g = self.grid;
        grid::Params {
            radius_m: self.radius_m,
            rows_per_quarter: g.rows_per_quarter,
            module_m: g.module_m,
            tolerance_permille: g.tolerance_permille,
            col_multiple: g.col_multiple,
            meridians: g.meridians,
            seam_rows: g.seam_rows,
            ice_row: g.ice_row,
        }
    }
}

/// Fine ground around a town: shore, lakes and river beds between the
/// coarse cells of the planet. Lengths in metres, heights in decimetres.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FineGen {
    /// Half the side of the square of ground a town can see.
    pub half_m: u32,
    /// Beyond that square the town's ground runs out into the ground of
    /// the globe over this distance.
    pub globe_blend_m: u32,
    /// Spacing of the points that carry the planet's coarse values.
    pub node_m: u32,
    /// Bays and headlands: lattice spacing and how far the shore swings, in
    /// thousandths of the way from a land cell to a sea cell.
    pub coast_cell_m: u32,
    pub coast_swing_permille: u32,
    /// Share of that way over which the land rises from the shore.
    pub shore_band_permille: u32,
    /// Lowest land behind the shore.
    pub land_min_dm: u32,
    /// Land lower than the first ends in a beach, higher than the second in a cliff.
    pub beach_below_dm: u32,
    pub cliff_above_dm: u32,
    pub sea_depth_max_dm: u32,
    pub lake_depth_dm: u32,
    /// Banks stand this high above the water.
    pub freeboard_dm: u32,
    /// Land this close above the water is shore.
    pub shore_kind_dm: u32,
    /// The town centre keeps dry ground within this radius.
    pub centre_pad_m: u32,
    /// River width per square root of the flow, in thousandths of a
    /// decimetre, and its limits.
    pub river_width_permille: u32,
    pub river_width_dm: (u32, u32),
    /// River depth in thousandths of the width, and its limits.
    pub river_depth_permille: u32,
    pub river_depth_dm: (u32, u32),
    /// The water lies this far below the valley floor.
    pub river_incision_dm: u32,
    /// Slope from the bank up to the valley floor.
    pub bank_slope_m: u32,
    /// Hills start this far from a river.
    pub valley_m: u32,
    /// How far a river leaves the cell centres, in thousandths of the cell spacing.
    pub river_jitter_permille: u32,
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

/// Terrain: a height field with ground types on top of the planet.
/// The ground is computed from the seed on demand, never stored. Values that
/// differ between climates live in the biome (`content/biomes/`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerrainGen {
    /// Lattice spacing of the large hills and of the small bumps.
    pub hill_cell_m: u32,
    pub bump_cell_m: u32,
    pub bump_amplitude_dm: u32,
    /// Lattice spacing of bare soil patches in grassland.
    pub soil_cell_m: u32,
    /// Bank of sand or soil beside the water.
    pub bank_width_m: u32,
    /// No building plot closer than this to the water's edge.
    pub plot_clearance_m: u32,
    /// Grid for scatter objects (grass tufts, rocks, trees).
    pub scatter_cell_m: u32,
    pub fine: FineGen,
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

/// A standard plot for blueprints (`content/standard_plots/`): a fixed
/// size in whole grid cells, so a player's blueprint fits every plot of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandardPlot {
    pub id: String,
    pub name_key: String,
    /// East–west and north–south in cells of the planet grid.
    pub cols: u32,
    pub rows: u32,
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
    /// Planet of the world generator this setup plays on.
    pub planet: String,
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
    /// Width of a time zone in minutes of local time: every city runs on
    /// the sun's time rounded to this step (60 = whole hours).
    pub time_zone_step_minutes: u32,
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
    /// How citizens without a car travel: 0 = walk, 1 = bus.
    pub travel_mode: PerClass<u8>,
    /// Share of citizens who own a car, per wealth class. Owners always
    /// drive it; every car belongs to one citizen.
    pub car_owner_permille: PerClass<u32>,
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
    pub customs: CustomsBalance,
    pub ranking: RankingBalance,
    pub fleet: FleetBalance,
    pub traffic: TrafficBalance,
    pub land: LandBalance,
}

/// `balance/ranking.ron`: the score behind the firm ranking.
///
/// score = value points + (delivered + counted in transit) points x pace.
/// Delivered and pace count only the last `window_days` days.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RankingBalance {
    /// Company value per point (hundredths of a Coin).
    pub value_cents_per_point: i64,
    /// Points per shipment delivered within the window.
    pub delivered_points: i64,
    /// Points per shipment in transit. At most as many shipments count as
    /// were delivered within the window, so taking parcels and sitting on
    /// them earns nothing.
    pub in_transit_points: i64,
    /// Length of the sliding window in game days.
    pub window_days: u32,
    /// Expected delivery time: base plus distance at the reference speed.
    pub expected_base_minutes: u32,
    pub expected_speed_kmh: u32,
    /// Pace factor = expected / actual delivery time, clamped, in permille.
    pub pace_min_permille: u32,
    pub pace_max_permille: u32,
}

/// `balance/traffic.ron`: road traffic in the cities. Vehicles keep to
/// their right-hand lane, keep their distance and never drive through
/// each other.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrafficBalance {
    /// Speed limit per road class (lane, street, main road).
    pub speed_kmh: (u32, u32, u32),
    /// Speed while turning or crossing a junction.
    pub junction_speed_kmh: u32,
    /// A car and the least gap to the one ahead. Together they are the
    /// shortest cell of a lane: one vehicle per cell.
    pub car_length_dm: u32,
    pub gap_dm: u32,
    /// Gap between cars standing in a queue (Keith, 08.12.2026: waiting
    /// cars close up). Lanes are cut into cells of a car and this gap,
    /// counted back from the stop line, so a queue stands this close.
    pub queue_gap_dm: u32,
    pub car_width_dm: u32,
    /// Fixed lane widths (Keith, 08.12.2026: every vehicle fits, side by
    /// side they never touch): per town road class (lane, street, main);
    /// every road has one lane each way, so the carriageway is two lanes.
    /// Vehicles drive in the middle of their lane.
    pub lane_width_cm: (u32, u32, u32),
    /// Lanes of the roads between towns: country road and motorway.
    pub country_lane_width_cm: u32,
    pub motorway_lane_width_cm: u32,
    /// Room a vehicle keeps to each edge of its lane at least.
    pub lane_margin_cm: u32,
    /// Cross-section per road class (lane, street, main) as the client
    /// draws it: two lanes, one parking strip and one sidewalk; house line
    /// to house line is the carriageway + 2 parking + 2 sidewalks. The kerb
    /// lies behind the parking strip.
    pub parking_dm: (u32, u32, u32),
    pub sidewalk_dm: (u32, u32, u32),
    /// Parking stands in the parking strip: length of one marked bay, and
    /// how far bays keep clear of a drive and of a junction (beyond its
    /// stop line).
    pub bay_dm: u32,
    pub bay_drive_clear_dm: u32,
    pub bay_junction_clear_dm: u32,
    /// Bus bays in the middle of main roads and streets at least this
    /// long, no two stops closer than `bus_stop_gap_dm` (straight): length
    /// with tapers and depth from the carriageway edge.
    pub bus_bay_min_way_dm: u32,
    pub bus_stop_gap_dm: u32,
    pub bus_bay_dm: u32,
    pub bus_bay_depth_dm: u32,
    /// Street geometry as the client draws it: radius of rounded bends of
    /// the centre line, of curb corners at junctions, and how far the
    /// turning circle at a blind end reaches past the carriageway (its
    /// centre lies as far back along the street).
    pub bend_radius_dm: u32,
    pub curb_radius_dm: u32,
    pub turning_extra_dm: u32,
    /// Pedestrian crossings at junctions of three or more arms: middle of
    /// the crossing and the stop line behind it, from the edge of the
    /// junction plate.
    pub crossing_dm: u32,
    pub stop_line_dm: u32,
    /// Traffic lights where a main road meets: green per arm in turn, then
    /// for all pedestrians.
    pub signal_car_green_ms: u32,
    pub signal_walk_green_ms: u32,
    /// Clearance after each green for cars (amber and all red): no car
    /// enters, the ones that entered on green clear the junction.
    pub signal_clear_ms: u32,
    /// Bus lines (Keith, 09.12.2026: buses are shared, not one per
    /// passenger): a bus leaves the first stop of each line every
    /// `bus_interval_minutes` of the clock within the service hours,
    /// stands `bus_dwell_ms` (street time) at each bus bay and takes
    /// `bus_cells` cells of a lane (it is longer than a car).
    pub bus_interval_minutes: u32,
    pub bus_service_hours: (u32, u32),
    pub bus_dwell_ms: u32,
    pub bus_cells: u32,
    /// Stops of a line: the next bay at least the first and at most the
    /// second distance away (straight); at most `bus_lines_max` lines.
    pub bus_stop_spacing_dm: (u32, u32),
    pub bus_lines_max: u32,
    pub bus_line_stops_max: u32,
    /// Stepping out of or into a building, getting into and out of a car.
    pub door_ms: u32,
    pub board_ms: u32,
    pub alight_ms: u32,
    /// Street time (Keith, 08.12.2026): movements in the cities run this
    /// many times slower than the clock, so that cars and people move at a
    /// believable speed on screen. All street times above count in street
    /// time.
    pub street_slowdown: u32,
}

impl TrafficBalance {
    /// Carriageway of a town road class (0 lane, 1 street, 2 main) in dm:
    /// one lane each way.
    pub fn carriageway_dm(&self, class: usize) -> u32 {
        let l = self.lane_width_cm;
        [l.0, l.1, l.2][class] * 2 / 10
    }
}

impl TrafficBalance {
    pub fn speed_of(&self, class_index: usize) -> u32 {
        let (l, s, m) = self.speed_kmh;
        [l, s, m][class_index]
    }

    /// Length of a car plus the gap behind it.
    pub fn spacing_dm(&self) -> u32 {
        self.car_length_dm + self.gap_dm
    }

    /// Length of a car plus the gap in a standing queue: one lane cell.
    pub fn queue_dm(&self) -> u32 {
        self.car_length_dm + self.queue_gap_dm
    }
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

/// `balance/customs.ron`: customs on entering the destination country.
/// A truck clears at the road crossing; rail, ship and plane clear at the
/// station, harbour or airport they arrive at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomsBalance {
    /// Clearance without a queue, per kind of customs post.
    pub road_minutes: u32,
    pub rail_minutes: u32,
    pub sea_minutes: u32,
    pub air_minutes: u32,
    /// Check when passing through a country that is not the destination.
    pub transit_check_minutes: u32,
    /// Share of the clearance time a known shipper needs, in permille.
    pub trusted_time_permille: u32,
    /// Shipments per hour the public lane of a post clears.
    pub road_per_hour: u32,
    pub rail_per_hour: u32,
    pub sea_per_hour: u32,
    pub air_per_hour: u32,
    /// Fee per shipment by parcel tier.
    pub fee_cents: Vec<(ParcelTierId, i64)>,
    /// Every country has its own rate within this range, in permille of
    /// the fee.
    pub country_rate_min_permille: u32,
    pub country_rate_max_permille: u32,
    /// Share of shipments customs inspects for contraband, in permille.
    pub inspect_permille: u32,
}

/// `balance/economy.ron`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EconomyBalance {
    /// Extra output of a country's favoured industry, in permille.
    pub favoured_industry_bonus_permille: u32,
    /// Vehicles lose their value linearly over this many game days ...
    pub vehicle_writeoff_days: u32,
    /// ... down to this share of the purchase price, in permille.
    pub vehicle_residual_permille: u32,
}

/// `balance/land.ron`: buying land with the lot tool (`docs/konzepte/grundstueckskauf.md`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LandBalance {
    /// Step of a drawn rectangle; `fine_m` with the fine modifier.
    pub cell_m: u32,
    pub fine_m: u32,
    /// Shortest side of a lot and longest side of one rectangle.
    pub min_side_m: u32,
    pub max_side_m: u32,
    /// Rectangles one lot may join.
    pub max_rects: u32,
    /// Spacing of the ground checks inside a lot.
    pub sample_m: u32,
    /// Ground price far from towns, per square metre.
    pub price_cents_per_m2: i64,
    /// Extra price at the town centre; it falls to nothing at
    /// `centre_radius_m`.
    pub centre_extra_permille: u32,
    pub centre_radius_m: u32,
    /// Extra price where a street is within `road_near_m`.
    pub road_extra_permille: u32,
    pub road_near_m: u32,
    /// Estimated cost of levelling one cubic metre of ground (paid when
    /// building, shown when buying).
    pub levelling_cents_per_m3: i64,
    /// Land tax per day in millionths of the price paid, to the treasury of
    /// the lot's country.
    pub tax_ppm_per_day: i64,
    /// Extra land tax per day and square kilometre the firm owns in all:
    /// whoever hoards land pays more for every square metre of it.
    pub tax_extra_ppm_per_km2: i64,
    /// Kinds of facility a lot can be checked for.
    pub sites: Vec<SiteRule>,
}

/// What a lot needs for one kind of facility.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteRule {
    pub id: String,
    pub name_key: String,
    /// Longest side and the width across it, of one rectangle of the lot.
    pub min_length_m: u32,
    pub min_width_m: u32,
    /// Largest height difference of the ground inside the lot.
    pub max_rise_dm: u32,
    /// Shore of the sea along the lot, 0 for none needed.
    pub shore_m: u32,
    /// A street at most this far from the lot, 0 for none needed.
    pub road_m: u32,
}
