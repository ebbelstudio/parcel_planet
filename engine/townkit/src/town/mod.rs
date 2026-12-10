//! Streets, blocks and plots of a city.
//!
//! Towns on the building grid of the planet, laid out block by block:
//!
//! 1. `site`: ground and height on a raster.
//! 2. `net`: the skeleton (market square, main roads, ring road) and side
//!    streets on the lines of the grid; cross streets end on the streets
//!    they meet.
//! 3. `graph`: the lines become a planar graph; its faces are the blocks,
//!    each with its building land between the edges of the streets.
//! 4. `lots`: the building land is cut into plots that are rectangles of
//!    whole cells, each with its front on a street: rows wall to wall in
//!    the centre, gardens farther out, yards in the estates. A plot for
//!    every building the town plans; land nobody asks for stays free.
//!
//! The network is laid out at once for the larger city the town can grow
//! into. Every segment and plot has a growth stage (distance bands from the
//! centre); the town starts with the stages its citizens need and grows
//! into the rest later. See `docs/specs/stadtgenerierung.md` and
//! `docs/konzepte/bauraster.md`.
//!
//! All lengths are decimetres on the city's cube face, integer only and
//! deterministic for a seed.

pub mod address;
pub mod geom;
mod graph;
pub mod lots;
mod net;
mod site;
pub use site::{BANK, DRY, RIVER, SEA, SiteGround};

use crate::rng::Rng;
use crate::trig::dir;
use crate::params::StreetGen;
use geom::{P, dist, inside};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadClass {
    Lane,
    Street,
    Main,
}

impl RoadClass {
    pub fn index(self) -> usize {
        self as usize
    }
}

/// What a street is used for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoadUse {
    /// An ordinary street.
    #[default]
    Street,
    /// Pedestrian zone: no cars but deliveries, no lanes, no parking.
    Pedestrian,
    /// Access street of a trade or industrial estate, built for lorries.
    /// Where one ends blind, it ends in a turning head.
    Estate,
    /// A footpath: no cars at all, no lanes, no parking, no fronts.
    Footpath,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoadNode {
    pub x_dm: i32,
    pub y_dm: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoadSegment {
    pub a: u32,
    pub b: u32,
    pub class: RoadClass,
    /// Who the street is for; its width follows the class.
    #[serde(default)]
    pub usage: RoadUse,
    pub bridge: bool,
    /// Growth stage: distance band of the segment from the centre.
    pub stage: u16,
    /// Exists already (false: reserved for later growth).
    pub built: bool,
}

/// The house on a plot (set when a building is placed).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct House {
    pub x_dm: i32,
    pub y_dm: i32,
    pub width_dm: u32,
    pub depth_dm: u32,
}

/// What an outbuilding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutbuildingKind {
    /// A shed or workshop at the back of the yard.
    Shed,
    /// A second house at the back of a deep plot.
    RearHouse,
}

/// A small building behind the house, at the back of the plot. It faces
/// the same way as the house (`Plot::front_deg`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Outbuilding {
    pub kind: OutbuildingKind,
    pub x_dm: i32,
    pub y_dm: i32,
    pub width_dm: u32,
    pub depth_dm: u32,
}

/// A plot: a four-cornered piece of a block with its front on a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plot {
    /// Corners of the plot relative to (`x_dm`, `y_dm`), counter-clockwise:
    /// both ends of the front on the road (the right one first, seen from
    /// the road), then the back. Sides follow the bend of the road, the
    /// back the middle of the block. Read them with `corners`.
    pub outline: [(i16, i16); 4],
    /// What lies around the house: not every house has a garden.
    pub yard: Yard,
    /// How cars reach a garage or parking spaces in the yard.
    pub access: Access,
    /// The house faces a footpath: no car reaches the plot, its people
    /// park at the street it belongs to.
    #[serde(default)]
    pub on_path: bool,
    /// Rectangle on the front edge that lies inside the outline: its
    /// centre, the compass direction the front faces (towards the road),
    /// its width along the road and its depth. Houses are placed in it.
    pub x_dm: i32,
    pub y_dm: i32,
    pub front_deg: u16,
    pub width_dm: u32,
    pub depth_dm: u32,
    /// Front garden; 0 means the house stands on the pavement line.
    pub front_dm: u32,
    /// Largest house that fits (width, depth).
    pub house_max_dm: (u32, u32),
    /// Semi-detached pairs: the house leans to one side of its plot, -1
    /// towards the right neighbour seen from the road, 1 towards the left
    /// one; 0 centred.
    pub house_side: i8,
    /// Houses stand wall to wall with the neighbours.
    pub attached: bool,
    /// Corner plot at the corner of a block.
    pub corner: bool,
    /// Large plot facing the market square, for a town hall or church.
    pub landmark: bool,
    /// Attached neighbours in the same row, seen from the road.
    pub left: Option<u32>,
    pub right: Option<u32>,
    /// A side wall of the house is exposed: no house stands on that side
    /// in the row. Set once buildings are placed (`mark_row_ends`).
    pub open_left: bool,
    pub open_right: bool,
    /// In the dense centre.
    pub central: bool,
    /// Road segment the front lies on.
    pub segment: u32,
    /// Block the plot belongs to; None on the outer edge of the town.
    pub block: Option<u32>,
    /// Growth stage: distance band from the centre.
    pub stage: u16,
    /// Building index (global) once a building stands here.
    pub building: Option<u32>,
    pub house: Option<House>,
    /// A shed or rear house behind the house (set with the house).
    #[serde(default)]
    pub outbuilding: Option<Outbuilding>,
    /// Storeys of the house (0 while no house stands here).
    #[serde(default)]
    pub storeys: u8,
    /// What the ground floor of the house is used for.
    #[serde(default)]
    pub ground_use: crate::params::GroundUse,
    /// The shop or workshop in the ground floor of a house with flats
    /// above: a building of its own (global index) on the same plot.
    #[serde(default)]
    pub ground_building: Option<u32>,
    /// A hall stands here: the side with its loading gates and ramps,
    /// seen from the street.
    #[serde(default)]
    pub hall_yard: Option<crate::params::HallYard>,
    /// Parking spaces in the yard of a business, for staff and
    /// customers.
    #[serde(default)]
    pub stalls: u16,
}

impl Plot {
    /// Corners of the plot in dm on the face (see `outline`).
    pub fn corners(&self) -> [(i32, i32); 4] {
        self.outline
            .map(|(x, y)| (self.x_dm + i32::from(x), self.y_dm + i32::from(y)))
    }
}

/// What a park is laid out as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ParkKind {
    Meadow,
    Playground,
    Fountain,
}

/// Where a path enters a park: a point on the edge of its land and the
/// side it lies on ("s", "e", "n", "w", at a cut corner "sw" and so on).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ParkEntrance {
    pub x_dm: i32,
    pub y_dm: i32,
    pub side: &'static str,
}

/// Layout of a park for the view: its kind and its entrances. Derived
/// from the seed and the block, not stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParkLayout {
    pub kind: ParkKind,
    pub entrances: Vec<ParkEntrance>,
}

impl Block {
    /// The layout of a park block: None for other blocks and for parks
    /// that are no rectangle of the building grid.
    pub fn park(
        &self,
        seed: u64,
        city: u32,
        index: u32,
        p: &StreetGen,
        module_m: u32,
    ) -> Option<ParkLayout> {
        let cell = self.cell.filter(|_| self.kind == BlockKind::Park)?;
        let roll =
            Rng::stream(seed ^ 0x9A4B, u64::from(city) << 32 | u64::from(index)).below(1000) as u32;
        let (play, fountain) = p.park_kind_permille;
        let (play_m2, fountain_m2) = p.park_kind_min_m2;
        let kind = if roll < fountain && self.area_m2 >= fountain_m2 {
            ParkKind::Fountain
        } else if roll < fountain + play && self.area_m2 >= play_m2 {
            ParkKind::Playground
        } else {
            ParkKind::Meadow
        };
        let module = module_m.max(1) as i32 * 10;
        let on_line = |v: i32| (v + module / 2).div_euclid(module) * module;
        let r = cell.rect;
        let (x1, y1) = (r.x_dm + r.w_dm, r.y_dm + r.h_dm);
        // Cut corners: south-west, south-east, north-east, north-west.
        let cut = cell.cut.map(i32::from);
        let mut entrances = Vec::new();
        for (k, side) in ["s", "e", "n", "w"].into_iter().enumerate() {
            if cell.sides[k].is_none() {
                continue;
            }
            // The side between its cut corners, from west or south.
            let (from, to) = match k {
                0 => (r.x_dm + cut[0], x1 - cut[1]),
                1 => (r.y_dm + cut[1], y1 - cut[2]),
                2 => (r.x_dm + cut[3], x1 - cut[2]),
                _ => (r.y_dm + cut[0], y1 - cut[3]),
            };
            if to <= from {
                continue;
            }
            let two = to - from > p.park_two_entrances_m as i32 * 10;
            let at: &[i32] = if two { &[1, 2] } else { &[3] };
            for &t in at {
                let a = on_line(from + (to - from) * t / if two { 3 } else { 6 });
                let (x_dm, y_dm) = match k {
                    0 => (a, r.y_dm),
                    1 => (x1, a),
                    2 => (a, y1),
                    _ => (r.x_dm, a),
                };
                entrances.push(ParkEntrance { x_dm, y_dm, side });
            }
        }
        for (k, side) in ["sw", "se", "ne", "nw"].into_iter().enumerate() {
            let half = cut[k] / 2;
            if half == 0 || cell.diagonals[k].is_none() {
                continue;
            }
            let (x_dm, y_dm) = match k {
                0 => (r.x_dm + half, r.y_dm + half),
                1 => (x1 - half, r.y_dm + half),
                2 => (x1 - half, y1 - half),
                _ => (r.x_dm + half, y1 - half),
            };
            entrances.push(ParkEntrance { x_dm, y_dm, side });
        }
        Some(ParkLayout { kind, entrances })
    }
}

/// A park, as a circle inside its block (see `Block` for the outline).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Park {
    pub x_dm: i32,
    pub y_dm: i32,
    pub radius_dm: u32,
}

/// Market square in the centre of larger cities, as a circle inside its
/// block (see `Block` for the outline).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Square {
    pub x_dm: i32,
    pub y_dm: i32,
    pub radius_dm: u32,
}

/// What a plot holds besides its house.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Yard {
    Garden,
    /// A garage beside or behind the house, the rest garden.
    Garage,
    /// Parking spaces instead of a garden.
    Parking,
    /// Paved yard.
    Paved,
}

/// How a car gets from the street to the yard of a plot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    None,
    /// A drive beside the house.
    Drive,
    /// A gateway through the house, as rows have them.
    Passage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlockKind {
    /// Plots along the edge, yards and gardens inside.
    Housing,
    /// The market square.
    Market,
    Park,
    /// Too small to build on: a little square or green.
    Green,
    /// A small square of the town, laid out by the street net: paved, no
    /// plots; the blocks around it front it.
    Square,
    /// A canal between its quays.
    Water,
    /// A railway line between the lanes beside it.
    Rails,
}

/// A block: the area between streets. The outline runs along the street
/// centre lines, counter-clockwise.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Block {
    pub kind: BlockKind,
    /// Building zone: what may stand on the plots of the block.
    #[serde(default)]
    pub zone: crate::params::Zone,
    /// Its building land on the planet grid, between the edges of its
    /// streets, where it is one rectangle; None for other blocks.
    #[serde(default)]
    pub cell: Option<geom::CellBlock>,
    /// Its building land as rectangles of the grid that do not overlap:
    /// one for a plain block, several for a block with a bend or a lane
    /// that ends in it, none for land that is no such block.
    #[serde(default)]
    pub cells: Vec<geom::CellBlock>,
    pub central: bool,
    pub area_m2: u32,
    pub outline: Vec<(i32, i32)>,
}

/// A canal or a railway line of the town plan: its middle line and width.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeWay {
    pub pts: Vec<(i32, i32)>,
    pub width_dm: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CityStreets {
    pub city: u16,
    pub face: u8,
    pub square: Option<Square>,
    /// Radius of the dense centre; 0 for towns without one.
    pub centre_radius_dm: u32,
    pub parks: Vec<Park>,
    pub nodes: Vec<RoadNode>,
    pub segments: Vec<RoadSegment>,
    pub blocks: Vec<Block>,
    pub plots: Vec<Plot>,
    /// Canals and railway lines through the town; streets cross them on
    /// bridges, no plot lies on them.
    #[serde(default)]
    pub canals: Vec<MadeWay>,
    #[serde(default)]
    pub rails: Vec<MadeWay>,
}

impl CityStreets {
    /// Road width in decimetres for a class.
    pub fn width_dm(p: &StreetGen, class: RoadClass) -> u32 {
        let (l, s, m) = p.width_m;
        [l, s, m][class.index()] * 10
    }
}

/// Where and how large a city is laid out.
pub struct Site<'a> {
    pub city: u16,
    pub face: u8,
    /// The seams of the building grid south and north of the town, as
    /// y in decimetres from its origin: no building land lies across
    /// one, a street runs along it where the town reaches it.
    pub seams_dm: (i64, i64),
    pub centre_m: (i32, i32),
    pub population: u32,
    /// Side streets stay within this radius.
    pub radius_m: u32,
    /// Houses stand wall to wall within this radius; 0 for none. It does
    /// not grow with the town when a layout is tried again larger: the
    /// core holds as many rows as the town has homes for.
    pub core_radius_m: u32,
    /// Compass headings the first main roads take (neighbours, port).
    pub towards: &'a [i64],
    /// Landmark plots to lay out at the market square.
    pub landmarks: u8,
    /// The plots the planned buildings ask for, in the town.
    pub asks: &'a [PlotAsk],
    /// Module of the building grid in metres.
    pub module_m: u32,
    /// Land the industrial and the trade estate of the town need, in m².
    pub estates_m2: (u64, u64),
    /// Frontage the buildings of the estates ask for.
    pub estate_fronts_m: &'a [u32],
    /// Plots the halls of the estates ask for, the largest first.
    pub hall_plots: &'a [HallPlot],
}

/// The plot a planned building asks for: its front in a row of the core
/// and its front as a house in a garden, in metres; 0 where it does not
/// stand that way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlotAsk {
    pub row_m: u32,
    pub garden_m: u32,
}

/// The plot a hall asks for, in metres: width and depth, the least depth
/// it makes do with, and the land that stays free before the hall, to
/// each side of it and behind it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HallPlot {
    pub width_m: u32,
    pub depth_m: u32,
    pub depth_min_m: u32,
    pub front_m: u32,
    pub side_m: u32,
    pub back_m: u32,
}

/// Generate streets, blocks and plots for one city. Plots carry no
/// buildings yet.
pub fn generate(ground: &dyn SiteGround, p: &StreetGen, rng: &mut Rng, site: &Site<'_>) -> CityStreets {
    let m: P = (
        i64::from(site.centre_m.0) * 10,
        i64::from(site.centre_m.1) * 10,
    );
    let radius = i64::from(site.radius_m) * 10;
    let centre_radius = i64::from(site.core_radius_m) * 10;
    let half = radius * 3 / 2 + 1000;
    let mut map = site::SiteMap::new(ground, p, site.face, m, half);
    let made = made_ways(p, rng, site, m, radius, half);
    for (tag, way) in made.iter().enumerate() {
        let Some((way, _)) = way else { continue };
        let pts = way.pts.iter().map(|&(x, y)| (i64::from(x), i64::from(y))).collect();
        map.lay(pts, i64::from(way.width_dm) / 2, site::RIVER, tag as u8);
    }
    let [canal, rail] = made.map(|w| w.map(|(way, _)| way));
    // A street on each bank of the canal, a lane on each side of the line.
    let cell = i64::from(site.module_m.max(1)) * 10;
    let mut quays = Vec::new();
    for (way, class) in [(&canal, RoadClass::Street), (&rail, RoadClass::Lane)] {
        let Some(way) = way else { continue };
        let street = i64::from(CityStreets::width_dm(p, class)) / 2;
        let off = (i64::from(way.width_dm) / 2 + i64::from(p.cell_m) * 5 + street + cell - 1) / cell * cell;
        for w in way.pts.windows(2) {
            let (a, b) = ((i64::from(w[0].0), i64::from(w[0].1)), (i64::from(w[1].0), i64::from(w[1].1)));
            if a.0 != b.0 && a.1 != b.1 {
                continue;
            }
            let vert = a.0 == b.0;
            let (axis, from, to) = if vert { (a.0, a.1.min(b.1), a.1.max(b.1)) } else { (a.1, a.0.min(b.0), a.0.max(b.0)) };
            // (both edges of the street on cell lines)
            quays.extend([-off, off].map(|o| {
                let c = axis + o;
                (vert, c + (street - c).rem_euclid(20) * o.signum(), from, to, class)
            }));
        }
    }
    let cut = canal.is_some() || rail.is_some();
    let mut net = net::Net::new(&mut map, m, radius, centre_radius);
    net.quays = quays;
    let (lines, square, estate_seat) = net.build(rng, site);
    // Outside the core a street may end blind: suburbs branch out, they
    // are no closed net.
    let blind = i64::from(p.dead_end_min_m) * 10;
    let graph = graph::build(
        &lines,
        m,
        half,
        i64::from(p.junction_min_m) * 10,
        (
            i64::from(p.junction_min_deg),
            i64::from(p.junction_apart_m) * 10,
        ),
        |shape| {
            // (a town a canal or a railway line cuts keeps its net closed:
            // no street ends blind on a bank)
            !cut
                && geom::length(shape) >= blind
                && !geom::in_core(
                    shape[shape.len() / 2],
                    m,
                    centre_radius,
                    p.centre.edge_swing_permille,
                )
        },
    );
    let core = |q: P| geom::in_core(q, m, centre_radius, p.centre.edge_swing_permille);
    let mut graph = graph;
    net::loosen(&mut graph, rng, p, site, &mut map, core);
    let faces = graph.faces();
    let mut usage: Vec<RoadUse> = graph
        .edges
        .iter()
        .map(|e| {
            if e.path {
                RoadUse::Footpath
            } else {
                RoadUse::Street
            }
        })
        .collect();
    for i in pedestrian_zone(&graph, &p.pedestrian, site.population, core) {
        usage[i] = RoadUse::Pedestrian;
    }

    // Nodes and segments: junctions first, then the bends of each street.
    let mut nodes: Vec<P> = graph.nodes.clone();
    let mut segments: Vec<RoadSegment> = Vec::new();
    // First segment of each edge.
    let mut first_seg: Vec<u32> = Vec::with_capacity(graph.edges.len());
    let band = i64::from(p.stage_m.max(1)) * 10;
    for (e, &usage) in graph.edges.iter().zip(&usage) {
        first_seg.push(segments.len() as u32);
        let n = e.shape.len();
        let mut prev = e.a;
        for i in 1..n {
            let next = if i == n - 1 {
                e.b
            } else {
                nodes.push(e.shape[i]);
                (nodes.len() - 1) as u32
            };
            let (pa, pb) = (e.shape[i - 1], e.shape[i]);
            let mid = ((pa.0 + pb.0) / 2, (pa.1 + pb.1) / 2);
            let wet = [
                mid,
                ((pa.0 + mid.0) / 2, (pa.1 + mid.1) / 2),
                ((pb.0 + mid.0) / 2, (pb.1 + mid.1) / 2),
            ]
            .iter()
            .any(|&q| map.kind(q) >= site::RIVER);
            segments.push(RoadSegment {
                a: prev,
                b: next,
                class: e.class,
                usage,
                bridge: wet,
                stage: (dist(mid, m) / band).min(i64::from(u16::MAX)) as u16,
                built: false,
            });
            prev = next;
        }
    }

    // Blocks: every face but the one around the town.
    // (Their building land on the grid, between the edges of the streets.)
    let half = [RoadClass::Lane, RoadClass::Street, RoadClass::Main]
        .map(|c| i64::from(CityStreets::width_dm(p, c)) / 2);
    // (Blocks that touch the market or a small square with one corner
    // have it cut off.)
    let shaping = graph.shaping(
        i64::from(p.plots.depth_min_m.min(p.centre.plots.depth_min_m)) * 10,
        0,
        i64::from(p.net.square_cut_m) * 10,
    );
    let mut cells = graph.cell_parts(&faces, half, i64::from(site.module_m.max(1)) * 10, &shaping);
    let mut blocks: Vec<Block> = Vec::new();
    let mut block_of_face: Vec<Option<u32>> = vec![None; faces.len()];
    let mut parks: Vec<Park> = Vec::new();
    let mut park_candidates: Vec<u32> = Vec::new();
    let (park_lo, park_hi) = p.park_radius_m;
    let park_area = |r: u32| i64::from(r) * i64::from(r) * 314;
    for (fi, f) in faces.iter().enumerate() {
        if f.area2 <= 0 {
            continue;
        }
        let outline: Vec<P> = f
            .edges
            .iter()
            .flat_map(|&h| {
                let s = graph.shape(h);
                s[..s.len() - 1].to_vec()
            })
            .collect();
        let c = centroid(&outline);
        let area_dm2 = f.area2 / 2;
        // (A small square: the block between exactly its four streets.)
        let (xs, ys) = (outline.iter().map(|q| q.0), outline.iter().map(|q| q.1));
        let lo = (xs.clone().min().unwrap_or(0), ys.clone().min().unwrap_or(0));
        let hi = (xs.max().unwrap_or(0), ys.max().unwrap_or(0));
        let kind = if square.is_some() && inside(&outline, m) {
            BlockKind::Market
        } else if graph.squares.contains(&(lo, hi)) {
            BlockKind::Square
        } else if let Some(way) = map.made_way(c).filter(|_| inside(&outline, c)) {
            // the land between the quays of a canal or a railway line
            if way == 0 { BlockKind::Water } else { BlockKind::Rails }
        } else if area_dm2 < 600 * 100 {
            BlockKind::Green
        } else {
            BlockKind::Housing
        };
        if kind == BlockKind::Housing
            && area_dm2 >= park_area(park_lo)
            && area_dm2 <= park_area(park_hi) * 2
            && dist(c, m) > centre_radius / 4
            && inside(&outline, c)
        {
            park_candidates.push(blocks.len() as u32);
        }
        block_of_face[fi] = Some(blocks.len() as u32);
        blocks.push(Block {
            kind,
            zone: crate::params::Zone::Housing,
            central: geom::in_core(c, m, centre_radius, p.centre.edge_swing_permille),
            area_m2: (area_dm2 / 100) as u32,
            outline: outline.iter().map(|q| (q.0 as i32, q.1 as i32)).collect(),
            cell: (cells[fi].len() == 1).then(|| cells[fi][0]),
            cells: std::mem::take(&mut cells[fi]),
        });
    }
    let want = site.population / p.citizens_per_park
        + u32::from(
            rng.below(u64::from(p.citizens_per_park))
                < u64::from(site.population % p.citizens_per_park),
        );
    // Town parks in the dense centre come first (Keith 08.12.2026: parks
    // belong into densely built quarters as well), then those anywhere.
    // In the centre the largest blocks that may be a park become one:
    // they would be the ones with the deepest yards.
    let mut core: Vec<u32> = park_candidates
        .iter()
        .copied()
        .filter(|&b| {
            let b = &blocks[b as usize];
            b.central && i64::from(b.area_m2) * 100 <= park_area(park_hi)
        })
        .collect();
    core.sort_by_key(|&b| (std::cmp::Reverse(blocks[b as usize].area_m2), b));
    let want_core = match p.centre.citizens_per_park {
        0 => 0,
        n => (site.population / n).min(core.len() as u32),
    };
    for n in 0..want_core + want {
        let b = if n < want_core {
            let b = core.remove(0);
            park_candidates.retain(|&c| c != b);
            b as usize
        } else if park_candidates.is_empty() {
            break;
        } else {
            let k = rng.below(park_candidates.len() as u64) as usize;
            park_candidates.swap_remove(k) as usize
        };
        blocks[b].kind = BlockKind::Park;
        let outline: Vec<P> = blocks[b]
            .outline
            .iter()
            .map(|q| (i64::from(q.0), i64::from(q.1)))
            .collect();
        let c = centroid(&outline);
        parks.push(Park {
            x_dm: c.0 as i32,
            y_dm: c.1 as i32,
            radius_dm: inner_radius(&outline, c) as u32,
        });
    }

    let flat: Vec<(i32, i32)> = nodes.iter().map(|q| (q.0 as i32, q.1 as i32)).collect();
    zone_blocks(
        &mut blocks,
        &flat,
        &segments,
        m,
        radius,
        p.zone_ring_permille,
        (site.estates_m2, estate_seat),
    );
    // Streets of the estate: with trade or industry on one side and no
    // homes on the other. The main roads that pass through stay what
    // they are.
    let mut sides = vec![(false, false); graph.edges.len()];
    for (f, &b) in faces.iter().zip(&block_of_face) {
        let Some(b) = b.map(|b| &blocks[b as usize]) else {
            continue;
        };
        for &(e, _) in &f.edges {
            let side = &mut sides[e as usize];
            side.0 |= b.zone >= crate::params::Zone::Trade;
            side.1 |= b.kind == BlockKind::Housing && b.zone < crate::params::Zone::Trade;
        }
    }
    for (e, _) in sides
        .iter()
        .enumerate()
        .filter(|&(_, &s)| s == (true, false))
    {
        let to = first_seg.get(e + 1).map_or(segments.len(), |&k| k as usize);
        for s in &mut segments[first_seg[e] as usize..to] {
            if s.class != RoadClass::Main && s.usage == RoadUse::Street {
                // The width stays: the land beside the street is laid out
                // in whole cells, and the net keeps lanes out of estates.
                s.usage = RoadUse::Estate;
            }
        }
    }

    // The sides of the blocks know what their street is used for.
    for b in &mut blocks {
        let parts = b.cell.iter_mut().chain(b.cells.iter_mut());
        for side in parts.flat_map(|c| c.sides.iter_mut().flatten()) {
            if let Some(&k) = first_seg.get(side.segment as usize) {
                side.usage = segments[k as usize].usage;
            }
        }
    }
    let mut plots = lots::layout(p, site, (m.0 as i32, m.1 as i32), &blocks, &first_seg, rng);
    drop_plots_on_made_ways(&mut plots, &map, i64::from(site.module_m.max(1)) * 20);
    lots::assign_segments(&mut plots, &nodes, &segments);
    // A plot at a footpath belongs to the nearest street cars drive on:
    // there it is reached and parked at.
    for plot in plots.iter_mut().filter(|q| q.on_path) {
        let at = (i64::from(plot.x_dm), i64::from(plot.y_dm));
        let node = |k: u32| nodes[k as usize];
        let near = (0..segments.len())
            .filter(|&i| segments[i].usage != RoadUse::Footpath)
            .min_by_key(|&i| {
                let s = &segments[i];
                (geom::dist2(geom::project(node(s.a), node(s.b), at), at), i)
            });
        if let Some(i) = near {
            plot.segment = i as u32;
        }
    }

    let square = square.map(|(a, b)| Square {
        x_dm: m.0 as i32,
        y_dm: m.1 as i32,
        radius_dm: (a.min(b) - i64::from(CityStreets::width_dm(p, RoadClass::Street)) / 2).max(10)
            as u32,
    });
    CityStreets {
        city: site.city,
        face: site.face,
        square,
        centre_radius_dm: centre_radius as u32,
        parks,
        nodes: nodes
            .iter()
            .map(|&(x, y)| RoadNode {
                x_dm: x as i32,
                y_dm: y as i32,
            })
            .collect(),
        segments,
        blocks,
        plots,
        canals: canal.into_iter().collect(),
        rails: rail.into_iter().collect(),
    }
}

/// Building zones (Keith, 08.12.2026: zones as in European towns, no home
/// between two factories). The core is a mixed zone. One estate grows from
/// a block on a main road at two thirds of the town radius, block by
/// block: industry first, trade around it, so that industry never borders
/// housing.
/// Canal and railway line of a town large enough for them, each with the
/// side of town it lies on (index of the compass heading east, north, west,
/// south). Each passes the centre at its offset, straight along the grid
/// across the whole site, with one stretch at 45 degrees that shifts it
/// outwards. The railway takes another side than the canal.
fn made_ways(p: &StreetGen, rng: &mut Rng, site: &Site<'_>, m: P, radius: i64, half: i64) -> [Option<(MadeWay, usize)>; 2] {
    let grid = i64::from(site.module_m.max(1)) * 20;
    let snap = |v: i64| v.div_euclid(grid) * grid;
    let mut taken: Option<usize> = None;
    let range = |rng: &mut Rng, lo: i64, hi: i64| lo + rng.below((hi.max(lo) - lo + 1) as u64) as i64;
    [&p.made.canal, &p.made.rail].map(|g| {
        if g.min_population == 0 || site.population < g.min_population {
            return None;
        }
        let sides: Vec<usize> = (0..4).filter(|&k| Some(k) != taken).collect();
        let side = sides[rng.below(sides.len() as u64) as usize];
        taken = Some(side);
        let (lo, hi) = g.offset_permille;
        let offset = snap(radius * range(rng, i64::from(lo), i64::from(hi)) / 1000);
        // out: away from the centre, along: the way the line runs
        let out = [(1, 0), (0, 1), (-1, 0), (0, -1)][side];
        let along = (-out.1, out.0);
        let at = |a: i64, o: i64| (m.0 + along.0 * a + out.0 * o, m.1 + along.1 * a + out.1 * o);
        // where the slanted stretch begins and how far it shifts the line
        let kink = snap(range(rng, -radius / 3, radius / 3));
        let shift = snap(radius * range(rng, 80, 200) / 1000);
        let pts = [at(-half, offset), at(kink, offset), at(kink + shift, offset + shift), at(half, offset + shift)];
        let way = MadeWay { pts: pts.iter().map(|q| (q.0 as i32, q.1 as i32)).collect(), width_dm: g.across_m * 10 };
        Some((way, side))
    })
}

/// No plot lies on a canal or a railway line: the land of a block that a
/// made way crosses stays free there. Neighbours in a row keep their links.
fn drop_plots_on_made_ways(plots: &mut Vec<Plot>, map: &site::SiteMap<'_, '_>, step: i64) {
    let keep: Vec<bool> = plots.iter().map(|p| !map.on_made_way(p.corners().map(|(x, y)| (i64::from(x), i64::from(y))), step)).collect();
    if keep.iter().all(|&k| k) {
        return;
    }
    let mut now = 0u32;
    let moved: Vec<Option<u32>> = keep
        .iter()
        .map(|&k| {
            k.then(|| {
                now += 1;
                now - 1
            })
        })
        .collect();
    let mut at = 0;
    plots.retain(|_| {
        at += 1;
        keep[at - 1]
    });
    for p in plots {
        p.left = p.left.and_then(|l| moved[l as usize]);
        p.right = p.right.and_then(|r| moved[r as usize]);
    }
}

fn zone_blocks(
    blocks: &mut [Block],
    nodes: &[(i32, i32)],
    segments: &[RoadSegment],
    m: P,
    radius: i64,
    ring_permille: (u32, u32),
    (need_m2, net_seat): ((u64, u64), Option<P>),
) {
    use crate::params::Zone;
    use std::collections::{BTreeMap, BTreeSet};
    type Side = ((i32, i32), (i32, i32));
    let side = |a: (i32, i32), b: (i32, i32)| -> Side { if a <= b { (a, b) } else { (b, a) } };
    for b in blocks.iter_mut() {
        if b.kind == BlockKind::Housing && b.central {
            b.zone = Zone::Mixed;
        }
    }
    if need_m2.0 + need_m2.1 == 0 {
        return;
    }
    let main: BTreeSet<Side> = segments
        .iter()
        .filter(|s| s.class == RoadClass::Main)
        .map(|s| side(nodes[s.a as usize], nodes[s.b as usize]))
        .collect();
    let sides_of = |b: &Block| -> Vec<Side> {
        (0..b.outline.len())
            .map(|i| side(b.outline[i], b.outline[(i + 1) % b.outline.len()]))
            .collect()
    };
    let mut at: BTreeMap<Side, Vec<u32>> = BTreeMap::new();
    for (i, b) in blocks.iter().enumerate() {
        for s in sides_of(b) {
            at.entry(s).or_default().push(i as u32);
        }
    }
    let next: Vec<Vec<u32>> = blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mut n: Vec<u32> = sides_of(b)
                .iter()
                .flat_map(|s| at[s].iter().copied())
                .filter(|&j| j as usize != i)
                .collect();
            n.sort_unstable();
            n.dedup();
            n
        })
        .collect();
    let mid: Vec<P> = blocks
        .iter()
        .map(|b| {
            let o: Vec<P> = b
                .outline
                .iter()
                .map(|q| (i64::from(q.0), i64::from(q.1)))
                .collect();
            centroid(&o)
        })
        .collect();
    let (from, seat) = (
        radius * i64::from(ring_permille.0) / 1000,
        radius * i64::from(ring_permille.1) / 1000,
    );
    let free = |i: usize| blocks[i].kind == BlockKind::Housing && dist(mid[i], m) >= from;
    // The estate starts at a main road, takes whole blocks next to each
    // other: as many as bring it nearest to the land its buildings need,
    // and at least the land of the industry. Of the places to start, the
    // one nearest its seat in the ring that has room enough.
    let need = need_m2.0 + need_m2.1;
    let grow = |seed: usize| -> (Vec<usize>, u64) {
        let mut area = u64::from(blocks[seed].area_m2);
        let mut estate = vec![seed];
        while area < need {
            let Some(b) = estate
                .iter()
                .flat_map(|&e| next[e].iter().map(|&j| j as usize))
                .filter(|&j| free(j) && !estate.contains(&j))
                .min_by_key(|&j| (dist(mid[j], mid[seed]), j))
            else {
                break;
            };
            let more = u64::from(blocks[b].area_m2);
            if area >= need_m2.0 && (area + more).saturating_sub(need) > need - area {
                break;
            }
            area += more;
            estate.push(b);
        }
        (estate, area)
    };
    let mut seeds: Vec<usize> = (0..blocks.len())
        .filter(|&i| free(i) && sides_of(&blocks[i]).iter().any(|s| main.contains(s)))
        .collect();
    // The net has laid out large blocks around its seat for the estate:
    // it starts there.
    seeds.sort_by_key(|&i| match net_seat {
        Some(q) => (dist(mid[i], q), i),
        None => ((dist(mid[i], m) - seat).abs(), i),
    });
    let grown: Vec<(Vec<usize>, u64)> = seeds.into_iter().map(grow).collect();
    let enough = |area: u64| area * 3 >= need * 2 && area <= need * 2;
    let Some((estate, _)) = grown
        .iter()
        .find(|g| enough(g.1))
        .or_else(|| grown.iter().filter(|g| g.1 <= need * 2).max_by_key(|g| g.1))
        .or_else(|| grown.iter().filter(|_| need_m2.0 > 0).min_by_key(|g| g.1))
        .cloned()
    else {
        return;
    };
    let mut taken = 0u64;
    for &b in &estate {
        blocks[b].zone = if taken < need_m2.0 {
            Zone::Industry
        } else {
            Zone::Trade
        };
        taken += u64::from(blocks[b].area_m2);
    }
    // No homes alone next to industry: the blocks around it are mixed.
    for &b in &estate {
        if blocks[b].zone != Zone::Industry {
            continue;
        }
        for &j in &next[b] {
            if blocks[j as usize].kind == BlockKind::Housing
                && blocks[j as usize].zone == Zone::Housing
            {
                blocks[j as usize].zone = Zone::Mixed;
            }
        }
    }
}

/// Ways the search for the shopping street looks at, at most.
const PEDESTRIAN_TRIES: u32 = 2000;

/// The shopping street: the edges of the straightest way from the market
/// square through the core, as long as a town of this size has it. A side
/// street if one runs far enough, else one of the main roads: the old
/// high street is closed to cars, as in most towns. Empty for small
/// towns, towns without a square, and where no street is long enough.
fn pedestrian_zone(
    graph: &graph::Graph,
    p: &crate::params::PedestrianGen,
    citizens: u32,
    core: impl Fn(P) -> bool,
) -> Vec<usize> {
    if citizens < p.min_citizens {
        return Vec::new();
    }
    let (lo, hi) = (i64::from(p.length_m.0), i64::from(p.length_m.1));
    let grown = i64::from(citizens.min(p.full_citizens) - p.min_citizens);
    let span = i64::from(p.full_citizens.saturating_sub(p.min_citizens).max(1));
    let want = (lo + (hi - lo) * grown / span) * 10;
    let mut at_node: Vec<Vec<usize>> = vec![Vec::new(); graph.nodes.len()];
    for (i, e) in graph.edges.iter().enumerate() {
        at_node[e.a as usize].push(i);
        at_node[e.b as usize].push(i);
    }
    // The heading an edge leaves a node with, and its far end.
    let run = |i: usize, from: u32| {
        let e = &graph.edges[i];
        let (a, b) = (e.shape[0], e.shape[e.shape.len() - 1]);
        let h = crate::trig::angle_of(b.0 - a.0, b.1 - a.1);
        if e.a == from {
            (h, e.b)
        } else {
            (h + 180, e.a)
        }
    };
    for main in [false, true] {
        let free = |e: &graph::Edge| {
            !e.market && (main || e.class != RoadClass::Main) && core(e.shape[e.shape.len() / 2])
        };
        // Every way out from the square is followed to its end, depth
        // first: a street has few ways on that keep its heading. The best
        // is as long as wanted and turns least.
        let mut best: ((i64, i64), Vec<usize>) = ((0, 0), Vec::new());
        let mut stack: Vec<(Vec<usize>, i64, i64, i64, u32)> = Vec::new();
        for (start, e) in graph.edges.iter().enumerate() {
            if !free(e) {
                continue;
            }
            for from in [e.a, e.b] {
                if at_node[from as usize]
                    .iter()
                    .any(|&k| graph.edges[k].market)
                {
                    let (h, node) = run(start, from);
                    stack.push((vec![start], geom::length(&e.shape), 0, h, node));
                }
            }
        }
        let mut tries = 0;
        while let Some((way, len, turns, h, node)) = stack.pop() {
            let score = (len.min(want), -turns);
            if score > best.0 {
                best = (score, way.clone());
            }
            tries += 1;
            if len >= want || tries > PEDESTRIAN_TRIES {
                continue;
            }
            for &k in &at_node[node as usize] {
                let (to, next) = run(k, node);
                let turn = geom::angle_diff(to, h);
                if free(&graph.edges[k]) && !way.contains(&k) && turn <= i64::from(p.bend_deg) {
                    let mut longer = way.clone();
                    longer.push(k);
                    let len = len + geom::length(&graph.edges[k].shape);
                    stack.push((longer, len, turns + turn, to, next));
                }
            }
        }
        // Two thirds of the shortest zone is still a shopping street.
        if best.0.0 * 3 >= lo * 10 * 2 {
            return best.1;
        }
    }
    Vec::new()
}

fn centroid(poly: &[P]) -> P {
    let n = poly.len().max(1) as i64;
    (
        poly.iter().map(|q| q.0).sum::<i64>() / n,
        poly.iter().map(|q| q.1).sum::<i64>() / n,
    )
}

/// Distance from a point inside a polygon to its nearest edge.
fn inner_radius(poly: &[P], c: P) -> i64 {
    (0..poly.len())
        .map(|i| {
            let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
            dist(geom::project(a, b, c), c)
        })
        .min()
        .unwrap_or(0)
}

/// Mark the exposed side walls of attached houses: where the neighbouring
/// plot of the row is missing or still empty. The renderer closes them.
pub fn mark_row_ends(streets: &mut CityStreets) {
    let built: Vec<bool> = streets.plots.iter().map(|p| p.building.is_some()).collect();
    let open = |n: Option<u32>| n.is_none_or(|i| !built[i as usize]);
    for i in 0..streets.plots.len() {
        let p = streets.plots[i];
        let attached = p.attached && built[i];
        streets.plots[i].open_left = attached && open(p.left);
        streets.plots[i].open_right = attached && open(p.right);
    }
}

/// Put a house of `size_dm` (width, depth) on a free plot.
pub fn place_house(plot: &mut Plot, size_dm: (u32, u32)) -> House {
    let (w, d) = (i64::from(size_dm.0), i64::from(size_dm.1));
    let back = dir(i64::from(plot.front_deg) + 180);
    let along = dir(i64::from(plot.front_deg) + 90);
    let shift_u = i64::from(plot.house_side) * (i64::from(plot.width_dm) - w) / 2;
    let v = i64::from(plot.front_dm) + d / 2 - i64::from(plot.depth_dm) / 2;
    let x = i64::from(plot.x_dm) + (back.0 * v + along.0 * shift_u) / 1024;
    let y = i64::from(plot.y_dm) + (back.1 * v + along.1 * shift_u) / 1024;
    let house = House {
        x_dm: x as i32,
        y_dm: y as i32,
        width_dm: w as u32,
        depth_dm: d as u32,
    };
    plot.house = Some(house);
    house
}

/// A garage or parking spaces behind a house need a way in from the
/// street (Keith, 07.12.2026): a drive beside a detached house, a gateway
/// through a house in a row. Where neither fits, the yard is a garden or
/// a paved court instead. Call once the house stands.
pub fn settle_yard(plot: &mut Plot, p: &StreetGen) {
    let Some(house) = plot.house else {
        return;
    };
    plot.outbuilding = outbuilding(plot, &house, p);
    if !matches!(plot.yard, Yard::Garage | Yard::Parking) {
        return;
    }
    plot.access = if plot.on_path {
        Access::None
    } else if plot.attached {
        if house.width_dm >= p.passage_house_m * 10 && house.depth_dm < plot.depth_dm {
            Access::Passage
        } else {
            Access::None
        }
    } else if drive_fits(plot, p) {
        Access::Drive
    } else {
        Access::None
    };
    if plot.access == Access::None {
        plot.yard = if plot.attached {
            Yard::Paved
        } else {
            Yard::Garden
        };
    }
}

/// A drive fits beside the house of a detached plot.
pub fn drive_fits(plot: &Plot, p: &StreetGen) -> bool {
    if plot.on_path {
        return false;
    }
    let Some(house) = plot.house else {
        return false;
    };
    let free = plot.width_dm.saturating_sub(house.width_dm);
    let beside = if plot.house_side == 0 { free / 2 } else { free };
    beside >= p.drive_m * 10
}

/// Some yards have a shed at the back, deep plots now and then a second
/// house (measured on real towns, 08.12.2026). Which plot gets one follows
/// from where it lies, so that the same town comes out the same.
fn outbuilding(plot: &Plot, house: &House, p: &StreetGen) -> Option<Outbuilding> {
    if plot.landmark {
        return None;
    }
    let style = if plot.attached {
        &p.centre.plots
    } else {
        &p.plots
    };
    let mix = (plot.x_dm as u32)
        .wrapping_mul(2_654_435_761)
        .wrapping_add((plot.y_dm as u32).wrapping_mul(40_503))
        .wrapping_mul(2_246_822_519);
    let (roll, corner) = ((mix >> 10) % 1000, mix & 1 == 0);
    let c = plot.corners().map(|q| (i64::from(q.0), i64::from(q.1)));
    let back = ((c[2].0 + c[3].0) / 2, (c[2].1 + c[3].1) / 2);
    let front_deg = i64::from(plot.front_deg);
    let fits = |kind: OutbuildingKind, (w, d): (u32, u32), gap: i64| {
        let (w, d) = (i64::from(w) * 10, i64::from(d) * 10);
        if w == 0 || d == 0 {
            return None;
        }
        // In a back corner of the yard, or in the middle of its back.
        let slide = if corner {
            (dist(c[2], c[3]) - w) / 2 - 10
        } else {
            0
        };
        // As far back as it stands inside the plot: a back that runs
        // askew to the street leaves no room in its far corner.
        [0, 20, 40, 80, 160].into_iter().find_map(|off| {
            let m = geom::step(
                geom::step(back, front_deg, d / 2 + 10 + off),
                front_deg + 90,
                slide.max(0),
            );
            let corners = [(1, 1), (1, -1), (-1, -1), (-1, 1)].map(|(a, b)| {
                geom::step(
                    geom::step(m, front_deg + 90, a * w / 2),
                    front_deg,
                    b * d / 2,
                )
            });
            let f = dir(front_deg);
            let h = (i64::from(house.x_dm), i64::from(house.y_dm));
            // Distance behind the back wall of the house.
            let behind = ((h.0 - m.0) * f.0 + (h.1 - m.1) * f.1) / 1024
                - i64::from(house.depth_dm) / 2
                - d / 2;
            (behind >= gap && corners.iter().all(|&q| inside(&c, q))).then_some(Outbuilding {
                kind,
                x_dm: m.0 as i32,
                y_dm: m.1 as i32,
                width_dm: w as u32,
                depth_dm: d as u32,
            })
        })
    };
    if roll < style.rear_house_permille {
        fits(OutbuildingKind::RearHouse, style.rear_house_m, 40)
    } else if roll < style.rear_house_permille + style.shed_permille {
        fits(OutbuildingKind::Shed, style.shed_m, 20)
    } else {
        None
    }
}

/// Streets that exist today: main roads, every stretch with a house on it and the
/// shortest way from there to the middle of the town. The rest of the net
/// is planned and appears as the town grows.
pub fn mark_built(layout: &mut CityStreets) {
    let n = layout.nodes.len();
    let mut next: Vec<Vec<(u32, u32)>> = vec![Vec::new(); n];
    for (i, s) in layout.segments.iter().enumerate() {
        next[s.a as usize].push((s.b, i as u32));
        next[s.b as usize].push((s.a, i as u32));
    }
    let Some(first) = layout.nodes.first() else {
        return;
    };
    let (cx, cy) = layout
        .square
        .map_or((first.x_dm, first.y_dm), |s| (s.x_dm, s.y_dm));
    let d2 = |k: usize| {
        let (dx, dy) = (
            i64::from(layout.nodes[k].x_dm - cx),
            i64::from(layout.nodes[k].y_dm - cy),
        );
        dx * dx + dy * dy
    };
    let Some(root) = (0..n).min_by_key(|&k| (d2(k), k)) else {
        return;
    };
    // Shortest ways by length from the node nearest the middle.
    let mut best = vec![u64::MAX; n];
    let mut via = vec![u32::MAX; n];
    let mut heap = std::collections::BinaryHeap::new();
    best[root] = 0;
    heap.push(std::cmp::Reverse((0u64, root as u32)));
    while let Some(std::cmp::Reverse((d, k))) = heap.pop() {
        if d != best[k as usize] {
            continue;
        }
        for &(to, seg) in &next[k as usize] {
            let (a, b) = (layout.nodes[k as usize], layout.nodes[to as usize]);
            let len = dist(
                (i64::from(a.x_dm), i64::from(a.y_dm)),
                (i64::from(b.x_dm), i64::from(b.y_dm)),
            ) as u64;
            if d + len < best[to as usize] {
                best[to as usize] = d + len;
                via[to as usize] = seg;
                heap.push(std::cmp::Reverse((d + len, to)));
            }
        }
    }
    // Main roads lead on to the next town. Every built stretch is tied to
    // the middle by its shortest way, so the built net is one piece.
    let mut wanted: Vec<u32> = layout
        .plots
        .iter()
        .filter(|p| p.building.is_some())
        .map(|p| p.segment)
        .collect();
    wanted.extend(
        (0..layout.segments.len() as u32)
            .filter(|&i| layout.segments[i as usize].class == RoadClass::Main),
    );
    let mut reached = vec![false; layout.segments.len()];
    for seg in wanted {
        if std::mem::replace(&mut reached[seg as usize], true) {
            continue;
        }
        let s = layout.segments[seg as usize];
        let mut k = if best[s.a as usize] <= best[s.b as usize] {
            s.a
        } else {
            s.b
        };
        while via[k as usize] != u32::MAX {
            let i = via[k as usize] as usize;
            if std::mem::replace(&mut reached[i], true) {
                break;
            }
            let t = layout.segments[i];
            k = if t.a == k { t.b } else { t.a };
        }
    }
    // A street is built from one junction to the next: no stub ends in
    // front of the last house.
    let mut todo: Vec<u32> = (0..layout.segments.len() as u32)
        .filter(|&i| reached[i as usize])
        .collect();
    while let Some(i) = todo.pop() {
        let s = layout.segments[i as usize];
        for k in [s.a, s.b] {
            if let [(_, one), (_, two)] = next[k as usize][..] {
                let other = if one == i { two } else { one };
                if !std::mem::replace(&mut reached[other as usize], true) {
                    todo.push(other);
                }
            }
        }
    }
    // A footpath has no houses of its own: it is laid once the streets
    // at both its ends exist, so that it never ends in a field.
    for i in 0..layout.segments.len() {
        let s = layout.segments[i];
        if s.usage == RoadUse::Footpath && !reached[i] {
            reached[i] = [s.a, s.b]
                .iter()
                .all(|&k| next[k as usize].iter().any(|&(_, j)| reached[j as usize]));
        }
    }
    for (s, r) in layout.segments.iter_mut().zip(reached) {
        s.built = r;
    }
}
