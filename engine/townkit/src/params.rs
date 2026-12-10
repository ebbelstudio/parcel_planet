//! Parameters of towns and road traffic, read by the game from its data
//! files (Parcel Planet: `balance/`).

use serde::{Deserialize, Serialize};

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

/// A canal and a railway line through a town: each runs straight along the
/// building grid past the centre, with one stretch at 45 degrees. A town
/// has one from `min_population` on (0: never); it lies `offset_permille`
/// (least, most) of the town radius from the centre.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeGen {
    pub canal: MadeWayGen,
    pub rail: MadeWayGen,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MadeWayGen {
    pub min_population: u32,
    /// Width of the way.
    pub across_m: u32,
    pub offset_permille: (u32, u32),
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
    /// Canal and railway line that are part of the plan of larger towns.
    #[serde(default)]
    pub made: MadeGen,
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
    /// A town below this population gets no storeys from the rings, and
    /// its rows are no higher than the second number (0: no limit).
    #[serde(default)]
    pub small_town_storeys: (u32, u8),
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
    /// Buses are planned this long before they leave the first stop, so
    /// passengers can plan to meet them (clock minutes).
    pub bus_plan_ahead_minutes: u32,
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
