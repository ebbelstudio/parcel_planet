//! The contract between the world and the city generator.
//!
//! The world hands every city a `CitySite`: a flat local chart with the
//! ground, water and long-distance links it has to respect. The city
//! generator answers with a `CityFootprint`, which the world uses to level
//! ground, to connect roads and rails and to keep villages out of the way.
//!
//! All chart coordinates are decimetres on the city's flat chart, x to the
//! east and y to the north of the anchor. Heights are decimetres above sea
//! level. Nothing in here uses floating point.

use crate::generate::Biome;

/// Point on a city chart, decimetres east and north of the anchor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChartPos {
    pub x_dm: i32,
    pub y_dm: i32,
}

/// Position on the globe: cube face and two coordinates with 2^22 steps per
/// face edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlobePos {
    pub face: u8,
    pub u: u32,
    pub v: u32,
}

/// Spacing of the height raster inside the build window.
pub const HEIGHT_RASTER_DM: i32 = 160;
/// Width of one expansion ring around the build window.
pub const EXPANSION_RING_DM: i32 = 2_500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Dry land: streets and plots.
    Dry,
    /// Bank, beach or flood plain: streets yes, plots no.
    Shore,
    /// River bed: bridges only.
    River,
    /// Sea or lake: closed.
    Water,
}

/// What the world knows about one point of the chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroundSample {
    pub height_dm: i32,
    /// Steepest slope at the point, per mille.
    pub slope_permille: u16,
    pub ground: Ground,
}

/// Heights on a square raster covering the build window, row by row from
/// the south-west corner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeightRaster {
    pub origin: ChartPos,
    pub step_dm: i32,
    pub width: u32,
    pub height: u32,
    pub heights_dm: Vec<i32>,
}

/// A river with its carved bed: the centre line, and per vertex the width
/// between the bank edges, the depth of the bed below them and the level
/// of the water surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RiverCourse {
    pub line: Vec<ChartPos>,
    pub width_dm: Vec<u16>,
    pub depth_dm: Vec<u16>,
    pub water_dm: Vec<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShoreKind {
    Beach,
    Reeds,
    Cliff,
}

/// Closed or open shore line of the sea or of a lake; the water lies to the
/// right of the direction of travel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shore {
    pub line: Vec<ChartPos>,
    /// One kind per segment of the line.
    pub kind: Vec<ShoreKind>,
    pub water_dm: i32,
    pub lake: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoadClass {
    Motorway,
    Highway,
    Country,
}

/// Where a long-distance road meets the edge of the build window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gateway {
    pub at: ChartPos,
    /// Direction the road leaves in: compass degrees, 0 = north (+y),
    /// clockwise, so 90 = east (+x).
    pub heading_deg: u16,
    pub class: RoadClass,
    /// Index of the city the road leads to.
    pub to_city: u16,
}

/// Stretch of shore suited for a harbour, with deep water in front of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HarbourShore {
    pub from: ChartPos,
    pub to: ChartPos,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Climate {
    pub biome: Biome,
    /// Mean temperature of the year, tenths of a degree.
    pub temp_10: i16,
    /// Rain of the year in millimetres.
    pub rain_mm: u16,
    /// Direction the main wind blows from: compass degrees, 0 = north (+y),
    /// clockwise.
    pub wind_from_deg: u16,
}

/// Everything a city generator gets from the world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CitySite {
    pub city: u16,
    pub country: u8,
    pub capital: bool,
    pub target_population: u32,
    /// Own random stream of the city.
    pub seed: u64,
    /// Chart origin on the globe and the direction of north on the chart
    /// (always +y; kept so the client can place the chart on the sphere).
    pub anchor: GlobePos,
    /// The chart is valid up to this distance from the anchor. It covers
    /// the largest build radius the city may try (one and a half times that
    /// radius plus 100 m), so a retry with a larger radius needs no new site.
    pub chart_radius_dm: i32,
    /// The city builds inside this distance at first; it grows outwards in
    /// rings of `EXPANSION_RING_DM`.
    pub build_radius_dm: i32,
    pub heights: HeightRaster,
    pub rivers: Vec<RiverCourse>,
    pub shores: Vec<Shore>,
    pub gateways: Vec<Gateway>,
    /// Long-distance track through the chart, if any; the piece meant for
    /// the station is straight, level and 300 m or longer.
    pub rail: Vec<ChartPos>,
    pub harbour: Option<HarbourShore>,
    pub climate: Climate,
}

/// Point queries outside the raster and for the fine detail between its
/// points. Implemented by the world; the city generator only reads.
pub trait SiteGround {
    fn sample(&self, at: ChartPos) -> GroundSample;
}

/// Ground the city wants level, with the height it should get.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Levelled {
    pub outline: Vec<ChartPos>,
    pub height_dm: i32,
}

/// What the city generator hands back to the world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CityFootprint {
    pub city: u16,
    /// Centre of the city, at most 300 m from the anchor.
    pub market: ChartPos,
    /// Where the city streets take over each gateway, in the order of
    /// `CitySite::gateways`.
    pub connections: Vec<ChartPos>,
    /// Block kept free for the station, beside the rail.
    pub station: Option<Vec<ChartPos>>,
    /// Outline of the built-up area including its belt of gardens and
    /// fields; the world keeps villages and farms outside of it.
    pub outline: Vec<ChartPos>,
    pub levelled: Vec<Levelled>,
}
