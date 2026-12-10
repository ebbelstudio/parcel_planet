//! Plots of the city view (`city.plots`) and what the view builds on them
//! besides the house: the yard the game chose (garden, garage, parking or
//! paved), fences and hedges along the plot outline, a firewall that closes
//! an open row end and the wall that fills the wedge between two houses of
//! a curved row.
//!
//! A plot's own frame: +Z is the front (towards the street, `front_deg`),
//! +X to the left seen from the house (the procgen convention), the centre
//! of the plot's front rectangle at the origin. Display only: nothing here
//! feeds back into the game.

use super::frame::WorldFrame;
use super::poly;
use super::style::PlotStyle;
use super::terrain::HeightGrid;
use bevy::platform::collections::{HashMap, HashSet};
use bevy::prelude::*;
use procgen::linear::Boundary;
use procgen::mesh::{Place, V3};
use procgen::Kit;
use serde_json::Value;

/// How a car reaches the yard (`city.plots` access): a drive beside the
/// house, a gateway through a row house, or not at all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Access {
    #[default]
    None,
    Drive,
    Passage,
}

impl Access {
    fn from_key(key: &str) -> Access {
        match key {
            "drive" => Access::Drive,
            "passage" => Access::Passage,
            _ => Access::None,
        }
    }
}

/// What lies around a house (`city.plots` yard).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Yard {
    #[default]
    Garden,
    /// A garage beside or behind the house, the rest garden.
    Garage,
    /// Parking spaces instead of a garden.
    Parking,
    Paved,
}

impl Yard {
    fn from_key(key: &str) -> Yard {
        match key {
            "garage" => Yard::Garage,
            "parking" => Yard::Parking,
            "paved" => Yard::Paved,
            _ => Yard::Garden,
        }
    }

    /// Yards with a lawn and a fence around it.
    pub fn green(self) -> bool {
        matches!(self, Yard::Garden | Yard::Garage)
    }
}

/// One plot in face metres.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plot {
    pub id: u64,
    /// Centre of the front rectangle (the part of the plot the house
    /// stands in).
    pub centre: (f64, f64),
    /// Corners in order: front start, front end, back end, back start; a
    /// plot on the building grid with a cut (45°) corner has one more,
    /// where the cut is.
    pub outline: Vec<(f64, f64)>,
    pub yard: Yard,
    pub access: Access,
    /// Neighbour plot ids in the row.
    pub left: Option<u64>,
    pub right: Option<u64>,
    /// Compass bearing of the front: 0 is +y (north), clockwise.
    pub front_deg: f32,
    pub width: f32,
    pub depth: f32,
    pub attached: bool,
    pub central: bool,
    pub landmark: bool,
    pub open_left: bool,
    pub open_right: bool,
    /// The open side looks onto a street (the row turns a corner there or
    /// the block ends); set by `open_beside_detached`.
    pub street_left: bool,
    pub street_right: bool,
    pub building: Option<u64>,
    /// Block of the city the plot lies in (`city.blocks`).
    pub block: Option<u64>,
    /// The trade on the ground floor of the house (a shop, kiosk or
    /// workshop of its own in `city.buildings`), drawn as part of the house.
    pub ground_building: Option<u64>,
    /// Storeys the game gives the house; 0 without one.
    pub storeys: u8,
    /// A hall stands here: the side with its loading yard, in the kit's
    /// frame (the game gives it seen from the street).
    pub hall_yard: Option<procgen::industry::Side>,
    /// Depth between the street and the house front, metres.
    pub front_m: f32,
    /// Parking spaces for staff and customers of a business (`stalls`):
    /// in a parking yard behind the house, else in front of it; on a
    /// hall's paved yard.
    pub stalls: u16,
    /// House centre (face metres), width along the street, depth.
    pub house: Option<((f64, f64), f32, f32)>,
    /// Shed or rear house at the back, facing the street like the house:
    /// whether it is a rear house, centre (face metres), width, depth.
    pub outbuilding: Option<(bool, (f64, f64), f32, f32)>,
}

/// The kit's side of a hall from the game's side seen from the street:
/// left seen from the street is the kit's right (-X).
pub fn hall_side(key: Option<&str>) -> Option<procgen::industry::Side> {
    use procgen::industry::Side;
    Some(match key? {
        "front" => Side::Front,
        "back" => Side::Back,
        "left" => Side::Right,
        "right" => Side::Left,
        _ => return None,
    })
}

impl Plot {
    pub fn list(v: &Value) -> Vec<Plot> {
        let m = |x: &Value| x.as_f64().unwrap_or(0.0) / 10.0;
        let flag = |p: &Value, k: &str| p[k].as_bool().unwrap_or(false);
        v["plots"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Plot {
                id: p["id"].as_u64().unwrap_or(0),
                centre: (m(&p["x_dm"]), m(&p["y_dm"])),
                outline: p["outline"].as_array().into_iter().flatten().map(|c| (m(&c[0]), m(&c[1]))).collect(),
                yard: Yard::from_key(p["yard"].as_str().unwrap_or_default()),
                access: Access::from_key(p["access"].as_str().unwrap_or_default()),
                left: p["left"].as_u64(),
                right: p["right"].as_u64(),
                front_deg: p["front_deg"].as_f64().unwrap_or(0.0) as f32,
                width: m(&p["width_dm"]) as f32,
                depth: m(&p["depth_dm"]) as f32,
                attached: flag(p, "attached"),
                central: flag(p, "central"),
                landmark: flag(p, "landmark"),
                open_left: flag(p, "open_left"),
                open_right: flag(p, "open_right"),
                street_left: false,
                street_right: false,
                building: p["building"].as_u64(),
                block: p["block"].as_u64(),
                ground_building: p["ground_building"].as_u64(),
                storeys: p["storeys"].as_u64().unwrap_or(0).min(u64::from(u8::MAX)) as u8,
                hall_yard: hall_side(p["hall_yard"].as_str()),
                front_m: m(&p["front_dm"]) as f32,
                stalls: p["stalls"].as_u64().unwrap_or(0).min(u64::from(u16::MAX)) as u16,
                house: p["house"].is_object().then(|| {
                    let h = &p["house"];
                    ((m(&h["x_dm"]), m(&h["y_dm"])), m(&h["width_dm"]) as f32, m(&h["depth_dm"]) as f32)
                }),
                outbuilding: p["outbuilding"].is_object().then(|| {
                    let o = &p["outbuilding"];
                    (o["kind"] == "rear_house", (m(&o["x_dm"]), m(&o["y_dm"])), m(&o["width_dm"]) as f32, m(&o["depth_dm"]) as f32)
                }),
            })
            .collect()
    }

    /// Unit vector of the front in face coordinates.
    pub fn front(&self) -> (f32, f32) {
        let a = self.front_deg.to_radians();
        (a.sin(), a.cos())
    }

    /// Rotation about +Y (procgen `Place` yaw) that turns +Z to the front.
    pub fn yaw(&self) -> f32 {
        let (dx, dy) = self.front();
        // face +y is scene -Z
        dx.atan2(-dy)
    }

    /// A face point in the plot's own frame (x, z).
    pub fn local(&self, p: (f64, f64)) -> [f32; 2] {
        let (sx, sz) = ((p.0 - self.centre.0) as f32, -((p.1 - self.centre.1) as f32));
        let (s, c) = self.yaw().sin_cos();
        // inverse of procgen's rot_y
        [sx * c - sz * s, sx * s + sz * c]
    }

    /// A point of the plot frame in face metres (inverse of `local`).
    pub fn face(&self, p: [f32; 2]) -> (f64, f64) {
        let (s, c) = self.yaw().sin_cos();
        let (sx, sz) = (p[0] * c + p[1] * s, -p[0] * s + p[1] * c);
        (self.centre.0 + f64::from(sx), self.centre.1 - f64::from(sz))
    }

    /// The outline in the plot frame.
    pub fn outline_local(&self) -> Vec<[f32; 2]> {
        self.outline.iter().map(|&p| self.local(p)).collect()
    }

    /// The house footprint in the plot frame: min and max corner.
    pub fn house_local(&self) -> Option<([f32; 2], [f32; 2])> {
        let (c, w, d) = self.house?;
        let c = self.local(c);
        Some(([c[0] - w / 2.0, c[1] - d / 2.0], [c[0] + w / 2.0, c[1] + d / 2.0]))
    }
}

/// Opens the side walls of attached houses that no neighbour covers: the
/// game marks only sides without any house, but a neighbour that is no row
/// house (`row` of its building id: a detached house, a low shop) or a row that turns a street corner (the
/// neighbour faces another street, more than `ROW_TURN_DEG` off) leaves the
/// wall in view too, and it must not stay a blank party wall. A side at a
/// corner or with no plot beside it at all looks onto a street.
pub fn open_beside_detached(list: &mut [Plot], row: impl Fn(u64) -> bool) {
    let joined: HashMap<u64, (bool, f32)> = list.iter().map(|p| (p.id, (p.attached && p.house.is_some() && p.building.is_some_and(&row), p.front_deg))).collect();
    let turn = |a: f32, b: f32| ((a - b).rem_euclid(360.0) + 180.0).rem_euclid(360.0) - 180.0;
    for p in list.iter_mut().filter(|p| p.attached && p.house.is_some()) {
        let side = |n: Option<u64>| match n.and_then(|i| joined.get(&i)) {
            None => (true, true),
            Some(&(false, _)) => (true, false),
            Some(&(true, deg)) => {
                let corner = turn(deg, p.front_deg).abs() > ROW_TURN_DEG;
                (corner, corner)
            }
        };
        let (l, r) = (side(p.left), side(p.right));
        p.open_left |= l.0;
        p.open_right |= r.0;
        p.street_left = p.open_left && l.1;
        p.street_right = p.open_right && r.1;
    }
}

/// Fronts of neighbours in one row differ by at most this much; more is a
/// row turning a street corner.
pub const ROW_TURN_DEG: f32 = 35.0;

/// Places where no scatter object (tree, rock) may stand: houses, paved
/// yards, squares, parks. Discs and polygons in face metres, bucketed for
/// quick lookups.
#[derive(Default)]
pub struct Keepout {
    cells: HashMap<(i64, i64), Vec<Shape>>,
    polys: Vec<Vec<[f32; 2]>>,
}

#[derive(Clone, Copy)]
enum Shape {
    /// Centre and radius, face metres.
    Disc((f64, f64), f64),
    Poly(usize),
}

impl Keepout {
    const CELL: f64 = 32.0;

    fn cover(&mut self, min: (f64, f64), max: (f64, f64), shape: Shape) {
        let k = |v: f64| (v / Self::CELL).floor() as i64;
        for i in k(min.0)..=k(max.0) {
            for j in k(min.1)..=k(max.1) {
                self.cells.entry((i, j)).or_default().push(shape);
            }
        }
    }

    pub fn add(&mut self, c: (f64, f64), r: f64) {
        self.cover((c.0 - r, c.1 - r), (c.0 + r, c.1 + r), Shape::Disc(c, r));
    }

    pub fn add_polygon(&mut self, pts: &[(f64, f64)]) {
        if pts.len() < 3 {
            return;
        }
        let fold = |f: fn(f64, f64) -> f64, start: f64, axis: usize| {
            pts.iter().map(|p| if axis == 0 { p.0 } else { p.1 }).fold(start, f)
        };
        let min = (fold(f64::min, f64::MAX, 0), fold(f64::min, f64::MAX, 1));
        let max = (fold(f64::max, f64::MIN, 0), fold(f64::max, f64::MIN, 1));
        self.polys.push(pts.iter().map(|p| [p.0 as f32, p.1 as f32]).collect());
        self.cover(min, max, Shape::Poly(self.polys.len() - 1));
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        let key = ((x / Self::CELL).floor() as i64, (y / Self::CELL).floor() as i64);
        self.cells.get(&key).is_some_and(|l| {
            l.iter().any(|s| match *s {
                Shape::Disc(c, r) => (c.0 - x).hypot(c.1 - y) < r,
                Shape::Poly(i) => poly::contains(&self.polys[i], [x as f32, y as f32]),
            })
        })
    }
}

/// Firewall closing an open row end, in the house model's frame (front +Z,
/// pivot bottom centre): a wall `thickness` thick against the side wall at
/// x = `side` · w/2 (+1 left, -1 right seen from the house), as deep as the
/// house and as high as the model's own side (`profile`: (z, height) from
/// back to front, see `side_profile`), so that a flat roof gets a flat wall
/// and a gable a gable. Covers the ragged edge the row models leave where
/// the neighbour would stand.
#[derive(Clone, Debug)]
pub struct EndWall {
    /// House footprint width along the street.
    pub w: f32,
    pub profile: Vec<[f32; 2]>,
    pub side: f32,
    pub thickness: f32,
    pub facade: u8,
}

pub fn end_wall(kit: &Kit, wall: &EndWall) -> procgen::Mesh {
    let mut m = procgen::Mesh::new();
    let p = &wall.profile;
    if p.len() < 2 {
        return m;
    }
    let (w, t, facade) = (wall.w, wall.thickness, wall.facade);
    let (x0, x1) = if wall.side > 0.0 { (w / 2.0, w / 2.0 + t) } else { (-w / 2.0 - t, -w / 2.0) };
    let xm = (x0 + x1) / 2.0;
    let cap = kit.darker(facade, 1);
    for pair in p.windows(2) {
        let ([za, ya], [zb, yb]) = (pair[0], pair[1]);
        if zb - za < 1e-4 {
            continue;
        }
        let inside = [xm, (ya.min(yb)) / 2.0, (za + zb) / 2.0];
        for x in [x0, x1] {
            m.convex_quad([[x, 0.0, za], [x, 0.0, zb], [x, yb, zb], [x, ya, za]], inside, facade);
        }
        m.convex_quad([[x0, ya, za], [x1, ya, za], [x1, yb, zb], [x0, yb, zb]], inside, cap);
    }
    // the two ends, back and front
    for (i, inward) in [(0, 1.0), (p.len() - 1, -1.0)] {
        let [z, y] = p[i];
        let centre = [xm, y / 2.0, z + inward];
        m.convex_quad([[x0, 0.0, z], [x1, 0.0, z], [x1, y, z], [x0, y, z]], centre, facade);
    }
    m
}

/// The outline of a model's side wall seen from the side: of the model's
/// points (model frame) within `tol` of the side plane x = `side` · w/2, the
/// highest in each `step`-long piece of depth, from back (-d/2) to front
/// (d/2), with the ends carried out to the full depth. None when no point
/// lies on that side.
pub fn side_profile(points: &[[f32; 3]], w: f32, d: f32, side: f32, tol: f32, step: f32) -> Option<Vec<[f32; 2]>> {
    let plane = side * w / 2.0;
    let n = ((d / step).ceil() as usize).max(1);
    let mut best: Vec<Option<[f32; 2]>> = vec![None; n];
    for q in points.iter().filter(|q| (q[0] - plane).abs() <= tol && q[2].abs() <= d / 2.0 + tol) {
        let z = q[2].clamp(-d / 2.0, d / 2.0);
        let i = (((z + d / 2.0) / step) as usize).min(n - 1);
        if best[i].is_none_or(|b| q[1] > b[1]) {
            best[i] = Some([z, q[1]]);
        }
    }
    let mut out: Vec<[f32; 2]> = best.into_iter().flatten().collect();
    let (first, last) = (*out.first()?, *out.last()?);
    if first[0] > -d / 2.0 + 1e-3 {
        out.insert(0, [-d / 2.0, first[1]]);
    }
    if last[0] < d / 2.0 - 1e-3 {
        out.push([d / 2.0, last[1]]);
    }
    Some(out)
}

/// What a yard brings besides its draped mesh: places where the cars of the
/// house can park (plot frame position and yaw; `city.cars` says which
/// cars stand there).
#[derive(Default)]
pub struct YardParts {
    pub mesh: procgen::Mesh,
    pub cars: Vec<([f32; 2], f32)>,
    /// Garden props: index into `garden_props`, place and turn in the plot frame.
    pub props: Vec<(usize, [f32; 2], f32)>,
    /// Trees on the back lawn: place in the plot frame and a pick.
    pub trees: Vec<([f32; 2], usize)>,
    /// Car parks drawn on a hall's plot.
    pub car_parks: usize,
    /// Parking spaces drawn for staff and customers (`Plot::stalls`).
    pub stalls: usize,
    /// Drives from the street to a car park behind a hall.
    pub drives: usize,
    /// Models of the back yard's everyday things (bins, log pile): model,
    /// place and turn in the plot frame.
    pub models: Vec<(String, [f32; 2], f32)>,
    /// Ground taken by beds, line and the like (min x, min z, max x, max z),
    /// kept free of trees and garden props.
    pub taken: Vec<[f32; 4]>,
}

impl YardParts {
    fn free(&self, p: [f32; 2], r: f32) -> bool {
        self.taken.iter().all(|t| p[0] + r < t[0] || p[0] - r > t[2] || p[1] + r < t[1] || p[1] - r > t[3])
    }
}

/// The yard of a plot in the plot frame, from the outline and the house:
/// a lawn with a path to the door, a garage with a driveway and a car,
/// parking bays with cars on asphalt, or paving. Fences come separately
/// (`fences`), because neighbours share them.
#[cfg(test)]
pub fn yard(kit: &Kit, seed: u64, plot: &Plot, style: &PlotStyle) -> YardParts {
    yard_with(kit, seed, plot, style, None)
}

/// As `yard`, for a house that builds its own gateway: `gate` is its centre
/// (x from the house centre, in the plot frame) and clear width; the lane
/// runs through it and no gateway is painted on the facade.
pub fn yard_with(kit: &Kit, seed: u64, plot: &Plot, style: &PlotStyle, gate: Option<(f32, f32)>) -> YardParts {
    let mut out = YardParts::default();
    let Some((h0, h1)) = plot.house_local() else {
        return out;
    };
    let outline = plot.outline_local();
    let hd = plot.depth / 2.0;
    let lawn_y = kit.num("garden.lawn_height");
    let mut rng = SmallRng(seed ^ plot.id.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    if let Some(side) = plot.hall_yard {
        hall_yard(kit, seed, plot, style, (h0, h1), side, &mut out);
        return out;
    }
    let door_x = (h0[0] + h1[0]) / 2.0;
    let front_room = hd - h1[1];
    // garages and parking need a way in from the street; without one the
    // yard is a garden (detached house) or paved (row)
    let kind = match (plot.yard, plot.access) {
        (Yard::Garage | Yard::Parking, Access::None) => {
            if plot.attached {
                Yard::Paved
            } else {
                Yard::Garden
            }
        }
        (y, _) => y,
    };
    let lane = way_in(kit, plot, style, (h0, h1), gate, &mut out);
    let hw = plot.width / 2.0;
    // a business without a parking yard has its stalls in front of the house
    // (perpendicular bays where the front is deep enough, else along the curb)
    let bays = if front_room >= kit.num("town.bay_depth") + 0.3 { procgen::town::Bays::Perpendicular } else { procgen::town::Bays::Parallel };
    let front_stalls = plot.stalls > 0 && kind != Yard::Parking && front_room >= bays.size(kit).0.min(kit.num("town.bay_depth")) + 0.3;
    match kind {
        Yard::Garden | Yard::Garage => {
            poly::fill(&mut out.mesh, &outline, lawn_y * 0.5, kit.color("garden.lawn"));
            out.mesh.extend(&procgen::town::lawn(kit, plot.width - 0.3, plot.depth - 0.3));
            if front_room > 0.8 && !front_stalls {
                // straight out from the door to the plot's edge: at a diagonal
                // street the front is slant and nearer than the rectangle's
                let start = [door_x, h1[1] + 0.3];
                let end = poly::reach_z(&outline, start, hd);
                if end > start[1] + 0.3 {
                    out.mesh.extend(&procgen::town::garden_path(kit, seed, &[start, [door_x, end]], plot.id));
                }
            }
            if kind == Yard::Garage {
                garage(kit, plot, style, (h0, h1), lane, &mut out);
            }
            yard_life(kit, seed, plot, style, (h0, h1), h0[1], false, &mut out, &mut rng);
            garden_props(plot, style, (h0, h1), !front_stalls, &mut out, &mut rng);
            if kind == Yard::Garden {
                lawn_trees(&poly::below(&outline, h0[1] - style.yard_tree_from_house_m), plot, style, &mut out, &mut rng);
            }
        }
        Yard::Parking if plot.stalls > 0 && business_lot(kit, seed, plot, style, (h0, h1), lane, &mut out) => {}
        Yard::Parking => {
            // asphalt in front of the house and `parking_back_m` behind it
            // (one row of bays and its aisle), the rest of a deep plot a lawn
            let y = kit.num("road.surface_height");
            let back = (h0[1] - style.parking_back_m).max(-hd);
            poly::fill(&mut out.mesh, &poly::above(&outline, back), y, kit.color("road.asphalt"));
            let behind = poly::below(&outline, back);
            if behind.len() >= 3 {
                poly::fill(&mut out.mesh, &behind, lawn_y * 0.5, kit.color("garden.lawn"));
                lawn_trees(&behind, plot, style, &mut out, &mut rng);
            }
            let bay_d = kit.num("town.bay_depth");
            let back_room = h0[1] - back;
            // bays behind the house or in front of it, wherever there is
            // room; a business fills its stalls behind first
            let mut left = if plot.stalls > 0 { usize::from(plot.stalls) } else { usize::MAX };
            let parallel_d = procgen::town::Bays::Parallel.size(kit).0;
            for (room, dir) in [(back_room, -1.0), (front_room, 1.0)] {
                // a shallow front still takes bays along the curb
                let kind = if room >= bay_d + 0.3 {
                    procgen::town::Bays::Perpendicular
                } else if dir > 0.0 && plot.stalls > 0 && room >= parallel_d + 0.3 {
                    procgen::town::Bays::Parallel
                } else {
                    continue;
                };
                // behind the house the drive takes a strip of the width
                let (lo, hi) = match lane {
                    Some((a, b)) if dir < 0.0 && plot.access == Access::Drive => {
                        if a > 0.0 { (-hw + 0.3, a) } else { (b, hw - 0.3) }
                    }
                    _ => (-hw + 0.3, hw - 0.3),
                };
                let n = bay_row(kit, plot, kind, (lo, hi), dir, back, left, &mut out, &mut rng);
                left -= n;
                if plot.stalls > 0 {
                    out.stalls += n;
                }
            }
        }
        Yard::Paved => {
            // a sealed courtyard as in a town centre (Keith, 08.12.2026):
            // paved to the back edge, with bins, bikes, a washing line and
            // at most a tree in its pit or a small bed
            let y = lawn_y * 0.5;
            poly::fill(&mut out.mesh, &outline, y, kit.color("road.sidewalk"));
            let [x_lo, z_lo, x_hi] = back_area(plot);
            let joints = procgen::town::paving_joints(kit, x_hi - x_lo - 0.2, hd - z_lo - 0.2, y + kit.num("road.paint_lift"));
            out.mesh.extend_placed(&joints, &Place::at([(x_lo + x_hi) / 2.0, 0.0, (hd + z_lo) / 2.0]));
            yard_life(kit, seed, plot, style, (h0, h1), h0[1], true, &mut out, &mut rng);
        }
    }
    if front_stalls {
        poly::fill(&mut out.mesh, &poly::above(&outline, h1[1] + 0.1), kit.num("road.surface_height"), kit.color("road.asphalt"));
        out.stalls += bay_row(kit, plot, bays, (-hw + 0.3, hw - 0.3), 1.0, 0.0, usize::from(plot.stalls), &mut out, &mut rng);
    }
    out
}

/// The yard of a business with a drive: a car park behind the house as
/// deep as its `stalls` need (and the plot allows), asphalt to the street,
/// the rest of the plot a lawn. False when not even one row fits.
fn business_lot(kit: &Kit, seed: u64, plot: &Plot, style: &PlotStyle, (h0, _): ([f32; 2], [f32; 2]), lane: Option<(f32, f32)>, out: &mut YardParts) -> bool {
    let outline = plot.outline_local();
    let (bw, bd, aisle, margin) = (kit.num("town.bay_w"), kit.num("town.bay_depth"), kit.num("town.lot_aisle"), kit.num("town.lot_margin"));
    let [x_lo, z_lo, x_hi] = back_area(plot);
    // the drive beside the house keeps its strip
    let (lo, hi) = match lane {
        Some((a, b)) if plot.access == Access::Drive => {
            if a > (x_lo + x_hi) / 2.0 { (x_lo + 0.3, a) } else { (b, x_hi - 0.3) }
        }
        _ => (x_lo + 0.3, x_hi - 0.3),
    };
    let cols = ((hi - lo - 2.0 * margin) / bw).floor().max(0.0) as usize;
    let top = h0[1] - style.forecourt_inset_m;
    let room = top - (z_lo + 0.3);
    let depth = |k: usize| 2.0 * margin + k as f32 * bd + k.div_ceil(2) as f32 * aisle;
    let mut rows = usize::from(plot.stalls).div_ceil(cols.max(1));
    while rows > 0 && depth(rows) > room {
        rows -= 1;
    }
    if cols == 0 || rows == 0 {
        return false;
    }
    let d = depth(rows);
    let y = kit.num("road.surface_height");
    poly::fill(&mut out.mesh, &poly::above(&outline, top), y, kit.color("road.asphalt"));
    let behind = poly::below(&outline, top - d);
    let lawn_y = kit.num("garden.lawn_height");
    if behind.len() >= 3 {
        poly::fill(&mut out.mesh, &behind, lawn_y * 0.5, kit.color("garden.lawn"));
    }
    let w = hi - lo;
    out.mesh.extend_placed(&procgen::town::parking_lot(kit, seed, w, d, 0, plot.id), &Place::at([(lo + hi) / 2.0, 0.0, top - d / 2.0]));
    out.car_parks += 1;
    out.stalls += cols * rows;
    true
}

/// One row of perpendicular bays across the plot between `lo` and `hi`,
/// at most `max`: along the front edge (`dir` > 0) or along `back` behind
/// the house, a car in each. Returns the bays drawn.
#[allow(clippy::too_many_arguments)]
fn bay_row(kit: &Kit, plot: &Plot, kind: procgen::town::Bays, (lo, hi): (f32, f32), dir: f32, back: f32, max: usize, out: &mut YardParts, rng: &mut SmallRng) -> usize {
    use procgen::town::Bays;
    let (bay_d, bay_w) = match kind {
        Bays::Parallel => kind.size(kit),
        Bays::Perpendicular => (kit.num("town.bay_depth"), kit.num("town.bay_w")),
    };
    let hd = plot.depth / 2.0;
    let y = kit.num("road.surface_height");
    let count = (((hi - lo) / bay_w).floor().max(0.0) as usize).min(max);
    if count == 0 {
        return 0;
    }
    let mid = (lo + hi) / 2.0;
    let x0 = mid - (count as f32) * bay_w / 2.0;
    let paint = y + kit.num("road.paint_lift");
    let bays = procgen::town::parking_bays(kit, kind, count, paint);
    // the kit's curb runs along +Z with bays towards +X: turn it so
    // the curb lies on the front (or back) edge, bays reaching inwards
    let (anchor, yaw) = if dir > 0.0 {
        ([x0, hd], std::f32::consts::FRAC_PI_2)
    } else {
        ([x0 + count as f32 * bay_w, back], -std::f32::consts::FRAC_PI_2)
    };
    out.mesh.extend_placed(&bays, &Place::at([anchor[0], 0.0, anchor[1]]).yaw(yaw));
    for i in 0..count {
        let x = x0 + bay_w * (i as f32 + 0.5);
        let z = if dir > 0.0 { hd - bay_d / 2.0 } else { back + bay_d / 2.0 };
        let flip = if rng.permille() < 500 { 0.0 } else { std::f32::consts::PI };
        let turn = if kind == Bays::Parallel { std::f32::consts::FRAC_PI_2 + flip } else { flip };
        out.cars.push(([x, z], turn));
    }
    count
}

/// Where the car park of a hall plot lies: a strip between the hall and
/// the plot edge, as (min x, min z, max x, max z) in the plot frame, and
/// its side. The forecourt if it is deep enough, else the largest other
/// strip; on the side of the loading yard only beyond room for trucks.
pub fn hall_car_park(plot: &Plot, house: ([f32; 2], [f32; 2]), yard: procgen::industry::Side, style: &PlotStyle) -> Option<([f32; 4], procgen::industry::Side)> {
    use procgen::industry::Side;
    let (h0, h1) = house;
    let hd = plot.depth / 2.0;
    // the plot often reaches back far behind its front rectangle
    let [x_lo, z_lo, x_hi] = back_area(plot);
    let gap = |s: Side| style.forecourt_inset_m + if s == yard { style.truck_yard_m } else { 0.0 };
    let strips = [
        (Side::Front, [x_lo, h1[1] + gap(Side::Front), x_hi, hd]),
        (Side::Left, [h1[0] + gap(Side::Left), z_lo, x_hi, hd]),
        (Side::Right, [x_lo, z_lo, h0[0] - gap(Side::Right), hd]),
        (Side::Back, [x_lo, z_lo, x_hi, h0[1] - gap(Side::Back)]),
    ];
    // one row of bays at least: as deep as a bay with its margins, and
    // long enough for a few bays
    let fits = |r: &[f32; 4]| {
        let (a, b) = (r[2] - r[0], r[3] - r[1]);
        a.min(b) >= style.forecourt_min_m && a.max(b) >= style.car_park_min_len_m
    };
    let area = |r: &[f32; 4]| (r[2] - r[0]) * (r[3] - r[1]);
    // the market's glazed front opens onto its car park
    let front = strips[0];
    if fits(&front.1) && (front.0 != yard || yard == Side::Front) {
        return Some((front.1, Side::Front));
    }
    strips
        .iter()
        .filter(|(_, r)| fits(r))
        .max_by(|a, b| area(&a.1).total_cmp(&area(&b.1)))
        .map(|&(s, r)| (r, s))
}

/// A hall's plot: paved all over, no garden, and a car park for customers
/// and staff where there is room (`hall_car_park`).
fn hall_yard(kit: &Kit, seed: u64, plot: &Plot, style: &PlotStyle, house: ([f32; 2], [f32; 2]), yard: procgen::industry::Side, out: &mut YardParts) {
    use procgen::industry::Side;
    let outline = plot.outline_local();
    let y = kit.num("garden.lawn_height") * 0.5;
    let park = if plot.stalls > 0 { hall_car_park(plot, house, yard, style) } else { None };
    // the paving leaves the car park strip free, so that the two never overlap
    let (paved, tarmac) = match park {
        Some((r, Side::Front)) => (poly::below(&outline, r[1]), poly::above(&outline, r[1])),
        Some((r, Side::Back)) => (poly::above(&outline, r[3]), poly::below(&outline, r[3])),
        Some((r, Side::Left)) => (poly::left_of(&outline, r[0]), poly::right_of(&outline, r[0])),
        Some((r, Side::Right)) => (poly::right_of(&outline, r[2]), poly::left_of(&outline, r[2])),
        None => (outline.to_vec(), Vec::new()),
    };
    poly::fill(&mut out.mesh, &paved, y, kit.color("road.sidewalk"));
    // the car park's strip is asphalt to the plot's real edges, so that the
    // lots of neighbours meet as one; a little under the lot's own pad
    let road_y = kit.num("road.surface_height");
    if tarmac.len() >= 3 {
        poly::fill(&mut out.mesh, &tarmac, road_y - 0.005, kit.color("road.asphalt"));
    }
    let Some((r, side)) = park else {
        if plot.stalls > 0 {
            out.stalls += side_bays(kit, plot, house, yard, style, out);
        }
        return;
    };
    // rows of bays run along the strip's long side; the lot is only as
    // long as the stalls need, starting at the street end
    let (bw, bd, aisle, margin) = (kit.num("town.bay_w"), kit.num("town.bay_depth"), kit.num("town.lot_aisle"), kit.num("town.lot_margin"));
    let along_x = r[2] - r[0] >= r[3] - r[1];
    let (long, short) = if along_x { (r[2] - r[0], r[3] - r[1]) } else { (r[3] - r[1], r[2] - r[0]) };
    let rows = lot_rows(short - 2.0 * margin, bd, aisle).max(1);
    let cols = (usize::from(plot.stalls)).div_ceil(rows);
    let len = (cols as f32 * bw + 2.0 * margin).clamp(style.car_park_min_len_m.min(long), long);
    // (the rest of the strip stays plain asphalt)
    // the end of the strip towards the street (+Z) or, along x, the
    // side away from the hall
    let lot = if along_x {
        let toward_hall_right = side == Side::Right;
        if toward_hall_right { [r[2] - len, r[1], r[2], r[3]] } else { [r[0], r[1], r[0] + len, r[3]] }
    } else {
        [r[0], r[3] - len, r[2], r[3]]
    };
    // a car park behind the hall gets a drive to the street beside it
    if side == Side::Back {
        let (h0, h1) = house;
        let [x_lo, _, x_hi] = back_area(plot);
        let (right, left) = (h0[0] - x_lo, x_hi - h1[0]);
        let w = style.drive_m.min(right.max(left) - 0.4);
        if w >= style.drive_m * 0.6 {
            let (a, b) = if left >= right { (h1[0] + 0.2, h1[0] + 0.2 + w) } else { (h0[0] - 0.2 - w, h0[0] - 0.2) };
            let top = plot.depth / 2.0;
            poly::fill(&mut out.mesh, &[[a, r[3] - 0.5], [b, r[3] - 0.5], [b, top], [a, top]], road_y - 0.002, kit.color("road.asphalt"));
            out.drives += 1;
        }
    }
    let (w, d) = (lot[2] - lot[0], lot[3] - lot[1]);
    let at = Place::at([(lot[0] + lot[2]) / 2.0, 0.0, (lot[1] + lot[3]) / 2.0]);
    let fit = ((if along_x { w } else { d }) - 2.0 * margin) / bw;
    if along_x {
        out.mesh.extend_placed(&procgen::town::parking_lot(kit, seed, w, d, 0, plot.id), &at);
    } else {
        out.mesh.extend_placed(&procgen::town::parking_lot(kit, seed, d, w, 0, plot.id), &at.yaw(std::f32::consts::FRAC_PI_2));
    }
    out.car_parks += 1;
    out.stalls += fit.floor().max(0.0) as usize * rows;
}

/// Staff parking where a hall's plot has no room for a car park: bays
/// along the curb of the strips beside the hall (not the loading side),
/// cars parallel to the wall, as many as `stalls` and the strips hold.
fn side_bays(kit: &Kit, plot: &Plot, house: ([f32; 2], [f32; 2]), yard: procgen::industry::Side, style: &PlotStyle, out: &mut YardParts) -> usize {
    use procgen::industry::Side;
    let (h0, h1) = house;
    let [x_lo, _, x_hi] = back_area(plot);
    let (across, along) = procgen::town::Bays::Parallel.size(kit);
    let paint = kit.num("road.surface_height") + kit.num("road.paint_lift");
    let (z0, z1) = (h0[1], plot.depth / 2.0 - style.forecourt_inset_m);
    let mut left = usize::from(plot.stalls);
    let mut drawn = 0;
    // (side, width of the strip, outer edge x)
    let mut sides = [(Side::Left, x_hi - h1[0], x_hi), (Side::Right, h0[0] - x_lo, x_lo)];
    sides.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (side, room, edge) in sides {
        let count = (((z1 - z0) / along).floor().max(0.0) as usize).min(left);
        if side == yard || room < across + style.forecourt_inset_m || count == 0 {
            continue;
        }
        let bays = procgen::town::parking_bays(kit, procgen::town::Bays::Parallel, count, paint);
        // the kit's curb runs along +Z from z = 0 with bays towards +X
        let place = if side == Side::Right {
            Place::at([edge + 0.3, 0.0, z0])
        } else {
            Place::at([edge - 0.3, 0.0, z0 + count as f32 * along]).yaw(std::f32::consts::PI)
        };
        out.mesh.extend_placed(&bays, &place);
        left -= count;
        drawn += count;
    }
    drawn
}

/// Rows of bays a car park `inner` metres deep holds: back to back in
/// pairs with an aisle between the pairs, as `procgen::town::parking_lot`
/// lays them out.
fn lot_rows(inner: f32, bay: f32, aisle: f32) -> usize {
    let mut z = 0.0;
    let mut rows = 0;
    while z + bay <= inner + 1e-3 {
        z += bay + if rows % 2 == 0 { aisle } else { 0.0 };
        rows += 1;
    }
    rows
}

/// Everyday things in the back yard behind a house, as in a lived-in
/// town (Keith's reference, 08.12.2026): bins at the back door, a washing
/// line, vegetable beds in a deep garden and a log pile at the back fence.
/// Each clear of the edges and the shed; what they take is kept free of
/// trees and props.
#[allow(clippy::too_many_arguments)]
fn yard_life(kit: &Kit, seed: u64, plot: &Plot, style: &PlotStyle, house: ([f32; 2], [f32; 2]), lawn_from: f32, sealed: bool, out: &mut YardParts, rng: &mut SmallRng) {
    let (h0, h1) = house;
    let m = style.garden_prop_margin_m;
    // the yard reaches back to the plot's back edge, often far behind the
    // front rectangle: the long narrow garden of a town plot
    let [x_lo, z_lo, x_hi] = back_area(plot);
    let hw = (x_hi - x_lo) / 2.0;
    let mid = (x_lo + x_hi) / 2.0;
    let back = h0[1] - z_lo;
    if back < 2.0 + m || hw < 1.0 {
        return;
    }
    let shed = plot.outbuilding.map(|(_, c, w, d)| {
        let c = plot.local(c);
        [c[0] - w / 2.0 - 0.5, c[1] - d / 2.0 - 0.5, c[0] + w / 2.0 + 0.5, c[1] + d / 2.0 + 0.5]
    });
    out.taken.extend(shed);
    let inside = |r: &[f32; 4]| r[0] >= x_lo + 0.4 && r[2] <= x_hi - 0.4 && r[1] >= z_lo + 0.4 && r[3] <= h0[1] - 0.3;
    let fits = |out: &YardParts, r: [f32; 4]| inside(&r) && out.taken.iter().all(|t| r[2] < t[0] || r[0] > t[2] || r[3] < t[1] || r[1] > t[3]);
    let chance = |rng: &mut SmallRng, percent: u8| rng.permille() < u32::from(percent) * 10;
    let key = plot.id;
    // bins beside the back door, at the corner of the house
    let x = if rng.permille().is_multiple_of(2) { h0[0] + 0.6 } else { h1[0] - 1.3 };
    let bins = [x - 0.1, h0[1] - 1.1, x + 0.8, h0[1] - 0.3];
    if fits(out, bins) {
        for k in 0..2 {
            out.models.push((style.bin_model.clone(), [x + 0.35 * k as f32 * 2.0, h0[1] - 0.7], std::f32::consts::PI));
        }
        out.taken.push(bins);
    }
    // washing line across the lawn behind the house
    let len = (2.0 * (hw - m)).min(style.washing_line_m);
    let z = lawn_from.min(h0[1]) - style.washing_line_from_house_m;
    let line = [mid - len / 2.0, z - 0.6, mid + len / 2.0, z + 0.6];
    if len >= 2.5 && chance(rng, style.washing_line_percent) && fits(out, line) {
        out.mesh.extend_placed(&procgen::town::washing_line(kit, seed, len, key), &Place::at([mid, 0.0, z]));
        out.taken.push(line);
    }
    if sealed {
        courtyard_things(kit, style, [x_lo, z_lo, x_hi], h0[1], &fits, out, rng);
        return;
    }
    // vegetable beds in rows in a deep garden
    let bed_w = (2.0 * (hw - m)).min(style.bed_size_m.0);
    if back >= style.beds_from_depth_m && bed_w >= 1.5 && chance(rng, style.beds_percent) {
        let d = style.bed_size_m.1;
        let mut z = lawn_from.min(h0[1]) - style.washing_line_from_house_m - 2.0;
        let mut n = 0;
        while n < style.beds_max && z - d > z_lo + m {
            let r = [mid - bed_w / 2.0, z - d, mid + bed_w / 2.0, z];
            if fits(out, r) {
                out.mesh.extend_placed(&procgen::town::veg_bed(kit, seed, bed_w, d, key * 8 + n as u64), &Place::at([mid, 0.0, z - d / 2.0]));
                out.taken.push(r);
                n += 1;
            }
            z -= d + style.bed_gap_m;
        }
    }
    // a log pile at the back fence
    let x = mid + (rng.permille() as f32 / 1000.0 - 0.5) * (2.0 * (hw - m) - 2.0).max(0.0);
    let logs = [x - 1.0, z_lo + 0.5, x + 1.0, z_lo + 1.6];
    if chance(rng, style.log_pile_percent) && fits(out, logs) {
        out.models.push((style.logs_model.clone(), [x, z_lo + 1.05], 0.0));
        out.taken.push(logs);
    }
}

/// What stands in a sealed courtyard besides bins and washing line: a bike
/// rack along a side wall, and sometimes one tree in a pit of soil or a
/// small flower bed. `fits` checks a rectangle against the edges and what
/// already stands there.
#[allow(clippy::too_many_arguments)]
fn courtyard_things(kit: &Kit, style: &PlotStyle, [x_lo, z_lo, x_hi]: [f32; 3], house_back: f32, fits: &dyn Fn(&YardParts, [f32; 4]) -> bool, out: &mut YardParts, rng: &mut SmallRng) {
    let chance = |rng: &mut SmallRng, percent: u8| rng.permille() < u32::from(percent) * 10;
    let deep = house_back - z_lo;
    // bike rack: hoops along a side wall, a little behind the house
    let slots = style.bike_rack_slots;
    let len = slots as f32 * kit.num("street.rack_gap");
    let left = rng.permille().is_multiple_of(2);
    let x = if left { x_lo + 0.6 } else { x_hi - 0.6 };
    let z = house_back - 2.0 - len / 2.0;
    let rack = [x - 0.5, z - len / 2.0, x + 0.5, z + len / 2.0];
    if deep > len + 3.0 && fits(out, rack) {
        out.mesh.extend_placed(&procgen::town::bike_rack(kit, slots), &Place::at([x, 0.0, z]).yaw(std::f32::consts::FRAC_PI_2));
        out.taken.push(rack);
    }
    // one tree in its pit, else perhaps a small bed, in the deep part
    let mid = (x_lo + x_hi) / 2.0;
    let r = style.courtyard_pit_m / 2.0;
    let z = z_lo + (deep * 0.35).max(r + 1.0);
    let pit = [mid - r, z - r, mid + r, z + r];
    if deep >= style.courtyard_tree_from_depth_m && chance(rng, style.courtyard_tree_percent) && fits(out, pit) {
        let soil = kit.color("garden.soil");
        poly::fill(&mut out.mesh, &[[pit[0], pit[1]], [pit[2], pit[1]], [pit[2], pit[3]], [pit[0], pit[3]]], kit.num("garden.lawn_height") * 0.5 + 0.01, soil);
        let tree = &style.park_trees[rng.permille() as usize % style.park_trees.len().max(1)];
        out.models.push((tree.clone(), [mid, z], 0.0));
        out.taken.push(pit);
    } else if chance(rng, style.courtyard_bed_percent) && fits(out, pit) {
        out.models.push((style.courtyard_bed_model.clone(), [mid, z], 0.0));
        out.taken.push(pit);
    }
}

/// The back of a plot as a rectangle inside its outline, in the plot
/// frame: left x, back z, right x. The outline often reaches far behind
/// the front rectangle (`depth`) and may taper or have a cut corner; this
/// is the part every corner covers.
fn back_area(plot: &Plot) -> [f32; 3] {
    let o = plot.outline_local();
    let (hw, hd) = (plot.width / 2.0, plot.depth / 2.0);
    let x_lo = o.iter().filter(|c| c[0] < 0.0).fold(-hw, |a, c| a.max(c[0]));
    let x_hi = o.iter().filter(|c| c[0] > 0.0).fold(hw, |a, c| a.min(c[0]));
    let z_lo = o.iter().filter(|c| c[1] < 0.0).fold(f32::MIN, |a, c| a.max(c[1])).min(-hd);
    [x_lo, z_lo, x_hi]
}

/// Furniture of a green yard so that no lawn stays empty: behind the house
/// up to `garden_props_max` pieces (seating, a flower bed, a shed, ...), in
/// a deep front garden a bed or a bush beside the path.
fn garden_props(plot: &Plot, style: &PlotStyle, house: ([f32; 2], [f32; 2]), front_garden: bool, out: &mut YardParts, rng: &mut SmallRng) {
    let n = style.garden_props.len();
    if n == 0 {
        return;
    }
    let (h0, h1) = house;
    let (hw, hd) = (plot.width / 2.0, plot.depth / 2.0);
    let [x_lo, z_lo, x_hi] = back_area(plot);
    let back = h0[1] - z_lo;
    let m = style.garden_prop_margin_m;
    if back >= 2.0 * m + 1.0 && x_hi - x_lo > 2.0 * m {
        let count = 1 + rng.permille() as usize % style.garden_props_max.max(1);
        for k in 0..count {
            // spread across the width, at a random depth behind the house
            let slot = (k as f32 + 0.5) / count as f32;
            let x = x_lo + m + (x_hi - x_lo - 2.0 * m) * slot;
            let z = z_lo + m + (back - 2.0 * m) * (rng.permille() as f32 / 1000.0);
            let turn = std::f32::consts::FRAC_PI_2 * (rng.permille() % 4) as f32;
            if out.free([x, z], style.garden_prop_margin_m) {
                out.props.push((rng.permille() as usize % n, [x, z], turn));
            }
        }
    }
    let front = hd - h1[1];
    if front_garden && front >= 2.0 * m + 1.0 {
        let door = (h0[0] + h1[0]) / 2.0;
        let x = if rng.permille().is_multiple_of(2) { door + 1.6 } else { door - 1.6 };
        if x.abs() < hw - m {
            out.props.push((style.front_prop % n, [x, h1[1] + front / 2.0], 0.0));
        }
    }
}

/// Trees on the lawn `area` of a deep yard, as in the inside of a block:
/// on a grid `yard_tree_spacing_m` apart, `yard_tree_percent` of the
/// places, each `inside_tree_clear_m` clear of the edges (fences, house).
fn lawn_trees(area: &[[f32; 2]], plot: &Plot, style: &PlotStyle, out: &mut YardParts, rng: &mut SmallRng) {
    if area.len() < 3 {
        return;
    }
    let (spacing, clear) = (style.yard_tree_spacing_m, style.inside_tree_clear_m);
    let (min, max) = area.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(lo, hi), p| {
        ([lo[0].min(p[0]), lo[1].min(p[1])], [hi[0].max(p[0]), hi[1].max(p[1])])
    });
    // clear of the shed or rear house too
    let shed = plot.outbuilding.map(|(_, c, w, d)| (plot.local(c), w / 2.0 + clear, d / 2.0 + clear));
    let free = |p: [f32; 2]| {
        let off_shed = shed.is_none_or(|(c, hw, hd)| (p[0] - c[0]).abs() > hw || (p[1] - c[1]).abs() > hd);
        off_shed && [[0.0, 0.0], [clear, 0.0], [-clear, 0.0], [0.0, clear], [0.0, -clear]].iter().all(|d| poly::contains(area, [p[0] + d[0], p[1] + d[1]]))
    };
    // places evenly across the lawn, at least one column even on a narrow plot
    let (cols, rows) = (((max[0] - min[0]) / spacing).floor().max(1.0), ((max[1] - min[1]) / spacing).floor().max(1.0));
    let (sx, sz) = ((max[0] - min[0]) / cols, (max[1] - min[1]) / rows);
    for r in 0..rows as usize {
        for c in 0..cols as usize {
            let jitter = |r: u32, step: f32| (r as f32 / 1000.0 - 0.5) * step * 0.5;
            let p = [min[0] + sx * (c as f32 + 0.5) + jitter(rng.permille(), sx), min[1] + sz * (r as f32 + 0.5) + jitter(rng.permille(), sz)];
            if rng.permille() < u32::from(style.yard_tree_percent) * 10 && free(p) && out.free(p, clear) {
                out.trees.push((p, rng.permille() as usize));
            }
        }
    }
}

/// Garage beside the house where the plot leaves room (driveway to the
/// street, a car on it), otherwise behind it; no garage if neither fits.
fn garage(kit: &Kit, plot: &Plot, style: &PlotStyle, house: ([f32; 2], [f32; 2]), lane: Option<(f32, f32)>, out: &mut YardParts) {
    let (h0, h1) = house;
    let (hw, hd) = (plot.width / 2.0, plot.depth / 2.0);
    let [gw, gd, gh] = style.garage_m;
    let (room_pos, room_neg) = (hw - h1[0], h0[0] + hw);
    let side = if room_pos >= room_neg { 1.0 } else { -1.0 };
    let room = room_pos.max(room_neg);
    let colors = &style.end_wall_colors;
    let facade = kit.palette.index(&colors[plot.id as usize % colors.len().max(1)]).unwrap_or(0);
    let (centre, beside) = if room >= gw + 0.4 && plot.access == Access::Drive {
        let x = if side > 0.0 { h1[0] + 0.2 + gw / 2.0 } else { h0[0] - 0.2 - gw / 2.0 };
        ([x, h1[1] - gd / 2.0], true)
    } else if h0[1] + hd >= gd + 1.2 {
        // behind the house at the end of the drive or the gateway
        let x = lane.map_or((h0[0] + h1[0]) / 2.0, |(a, b)| ((a + b) / 2.0).clamp(-hw + gw / 2.0 + 0.2, hw - gw / 2.0 - 0.2));
        ([x, h0[1] - 0.6 - gd / 2.0], false)
    } else {
        return;
    };
    let (x0, x1, z0, z1) = (centre[0] - gw / 2.0, centre[0] + gw / 2.0, centre[1] - gd / 2.0, centre[1] + gd / 2.0);
    out.mesh.extend(&procgen::town::gap_filler(kit, &[[x0, z0], [x1, z0], [x1, z1], [x0, z1]], gh, facade));
    // the door on the front, slightly darker
    let door = kit.darker(facade, 2);
    let inset = 0.3;
    let c = [centre[0], gh / 2.0, centre[1]];
    out.mesh.convex_quad(
        [[x0 + inset, 0.02, z1 + 0.02], [x1 - inset, 0.02, z1 + 0.02], [x1 - inset, gh * 0.8, z1 + 0.02], [x0 + inset, gh * 0.8, z1 + 0.02]],
        c,
        door,
    );
    if beside {
        let y = kit.num("garden.lawn_height") + 0.01;
        let pad = [[x0, z1], [x1, z1], [x1, hd], [x0, hd]];
        if hd - z1 > 0.3 {
            poly::fill(&mut out.mesh, &pad, y, kit.color("road.sidewalk"));
        }
        if hd - z1 >= 5.0 {
            out.cars.push(([centre[0], z1 + 2.6], 0.0));
        }
    }
}

/// The way in from the street to the yard, in the plot frame: a drive
/// `drive_m` wide on the free side of a detached house from the front edge
/// to behind the house, or for a row house a gateway in the middle of the
/// front with a paved lane through to the back. Returns the lane's x range.
fn way_in(kit: &Kit, plot: &Plot, style: &PlotStyle, house: ([f32; 2], [f32; 2]), gate: Option<(f32, f32)>, out: &mut YardParts) -> Option<(f32, f32)> {
    let (h0, h1) = house;
    let (hw, hd) = (plot.width / 2.0, plot.depth / 2.0);
    let w = style.drive_m;
    let y = kit.num("garden.lawn_height") + 0.015;
    let paving = kit.color("road.sidewalk");
    // the lane reaches a little past the back of the house
    let back = (h0[1] - style.drive_past_m).max(-hd + 0.2);
    let lane = match plot.access {
        Access::None => return None,
        Access::Drive => {
            let (room_pos, room_neg) = (hw - h1[0], h0[0] + hw);
            let (a, b) = if room_pos >= room_neg { (h1[0] + 0.1, (h1[0] + 0.1 + w).min(hw - 0.1)) } else { ((h0[0] - 0.1 - w).max(-hw + 0.1), h0[0] - 0.1) };
            if b - a < w * 0.8 {
                return None;
            }
            (a, b)
        }
        Access::Passage => {
            if let Some((x, gw)) = gate {
                let mid = (h0[0] + h1[0]) / 2.0 + x;
                (mid - gw / 2.0, mid + gw / 2.0)
            } else {
                let mid = (h0[0] + h1[0]) / 2.0;
                let (a, b) = (mid - w / 2.0, mid + w / 2.0);
                // the gateway: a dark opening in the facade under a lintel
                let (top, z) = (style.passage_height_m, h1[1] + 0.03);
                let c = [mid, top / 2.0, z - 1.0];
                out.mesh.convex_quad([[a, 0.02, z], [b, 0.02, z], [b, top, z], [a, top, z]], c, kit.color("street.gateway"));
                out.mesh.convex_quad([[a - 0.25, top, z], [b + 0.25, top, z], [b + 0.25, top + 0.3, z], [a - 0.25, top + 0.3, z]], c, kit.color("street.lintel"));
                (a, b)
            }
        }
    };
    let (a, b) = lane;
    // up to the plot's edge, which a diagonal street cuts slant
    let outline = plot.outline_local();
    let front = poly::reach_z(&outline, [a + 0.05, back], hd).min(poly::reach_z(&outline, [b - 0.05, back], hd));
    poly::fill(&mut out.mesh, &[[a, back], [b, back], [b, front], [a, front]], y, paving);
    out.mesh.extend_placed(&procgen::town::paving_joints(kit, b - a, front - back, y + kit.num("road.paint_lift")), &Place::at([(a + b) / 2.0, 0.0, (front + back) / 2.0]));
    Some(lane)
}

/// The outline edges a yard is fenced along: all but the street front
/// (first to second corner, or both ends on the front line) and a cut
/// corner on it (one end on the
/// front line, running at a slant), from the front start round the back.
fn yard_edges(p: &Plot) -> Vec<((f64, f64), (f64, f64))> {
    let o = &p.outline;
    let front = p.depth / 2.0 - 0.3;
    let on_front = |c: (f64, f64)| p.local(c)[1] >= front;
    (1..o.len())
        .rev()
        .map(|i| (o[(i + 1) % o.len()], o[i]))
        .filter(|&(a, b)| {
            let (la, lb) = (p.local(a), p.local(b));
            let slant = (la[0] - lb[0]).abs() > 0.3 && (la[1] - lb[1]).abs() > 0.3;
            !(on_front(a) && on_front(b)) && !((on_front(a) || on_front(b)) && slant)
        })
        .collect()
}

/// An edge between two points rounded to 20 cm, the same from both ends.
type EdgeKey = ((i64, i64), (i64, i64));

/// Fences and hedges along the sides and backs of all yards (every outline
/// edge but the street front and a cut corner on it), once per shared edge, cut where a house stands on it, and a low front fence with
/// a gap for the path in front gardens. Paved and parking yards are hedged,
/// green yards hedged by `hedge_percent`. Returns each fence mesh with the
/// plot whose frame it is in.
pub fn fences(kit: &Kit, seed: u64, plots: &[&Plot], hedge_percent: u8) -> Vec<(usize, procgen::Mesh)> {
    let key = |p: (f64, f64)| ((p.0 * 5.0).round() as i64, (p.1 * 5.0).round() as i64);
    let edge_key = |a: (f64, f64), b: (f64, f64)| {
        let (ka, kb) = (key(a), key(b));
        if ka < kb { (ka, kb) } else { (kb, ka) }
    };
    // houses that touch an edge: of every plot that has it
    let mut owners: HashMap<EdgeKey, Vec<usize>> = HashMap::default();
    for (i, p) in plots.iter().enumerate() {
        for (a, b) in yard_edges(p) {
            owners.entry(edge_key(a, b)).or_default().push(i);
        }
    }
    let mut done: HashSet<EdgeKey> = HashSet::default();
    let mut out = Vec::new();
    for (i, p) in plots.iter().enumerate() {
        // a hall's plot is paved to its edges, without hedge or fence
        if p.hall_yard.is_some() {
            continue;
        }
        let mut m = procgen::Mesh::new();
        let hedged = !p.yard.green() || (p.id.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) % 100 < u64::from(hedge_percent);
        // sealed courtyards are walled, as in a town centre
        let kind = if p.yard == Yard::Paved { Boundary::BrickWall } else if hedged { Boundary::Hedge } else { Boundary::Picket };
        for (n, (a, b)) in yard_edges(p).into_iter().enumerate() {
            let k = edge_key(a, b);
            if !done.insert(k) {
                continue;
            }
            // cut out every house of the plots sharing this edge
            let mut parts = vec![[p.local(a), p.local(b)]];
            for &j in owners.get(&k).into_iter().flatten() {
                let q = plots[j];
                let Some((h0, h1)) = q.house_local() else { continue };
                let grow = 0.25;
                let (h0, h1) = ([h0[0] - grow, h0[1] - grow], [h1[0] + grow, h1[1] + grow]);
                parts = parts
                    .into_iter()
                    .flat_map(|[s, e]| {
                        let (s, e) = (q.local(p.face(s)), q.local(p.face(e)));
                        poly::outside_rect(s, e, h0, h1)
                            .into_iter()
                            .map(|[s, e]| [p.local(q.face(s)), p.local(q.face(e))])
                            .collect::<Vec<_>>()
                    })
                    .collect();
            }
            for (part, pts) in parts.iter().enumerate() {
                if (pts[1][0] - pts[0][0]).hypot(pts[1][1] - pts[0][1]) > 0.5 {
                    m.extend(&procgen::linear::boundary(kit, seed, kind, pts, 0, p.id * 32 + n as u64 * 4 + part as u64));
                }
            }
        }
        // front fence with a gap for the path, where there is a front garden
        if let Some((h0, h1)) = p.house_local().filter(|_| p.yard.green()) {
            let (hw, hd) = (p.width / 2.0, p.depth / 2.0);
            if hd - h1[1] > 1.5 {
                let gap = 0.9;
                let door = (h0[0] + h1[0]) / 2.0;
                for (n, pts) in [[[-hw, hd], [door - gap, hd]], [[door + gap, hd], [hw, hd]]].iter().enumerate() {
                    if (pts[1][0] - pts[0][0]).abs() > 0.5 {
                        m.extend(&procgen::linear::boundary(kit, seed, Boundary::Picket, pts, 0, p.id * 32 + 28 + n as u64));
                    }
                }
            }
        }
        if !m.is_empty() {
            out.push((i, m));
        }
    }
    out
}

/// House footprint in face metres for the wedge walls: four corners
/// (front left, front right, back right, back left seen from the street
/// are not needed: any order around the house), base height, model height.
#[derive(Clone, Copy, Debug)]
pub struct Footprint {
    pub corners: [(f64, f64); 4],
    pub centre: (f64, f64),
    pub base: f32,
    pub height: f32,
}

/// The wall that fills the wedge between two neighbouring row houses of a
/// curved row: the hull of the two facing side walls, if the gap is open
/// at all and no wider than `max_gap` metres. Points in face metres.
pub fn wedge(a: &Footprint, b: &Footprint, max_gap: f64) -> Option<Vec<(f64, f64)>> {
    let near = |f: &Footprint, to: (f64, f64)| {
        let mut c = f.corners;
        c.sort_by(|p, q| (p.0 - to.0).hypot(p.1 - to.1).total_cmp(&(q.0 - to.0).hypot(q.1 - to.1)));
        [c[0], c[1]]
    };
    let (sa, sb) = (near(a, b.centre), near(b, a.centre));
    let gap = sa.iter().map(|p| sb.iter().map(|q| (p.0 - q.0).hypot(p.1 - q.1)).fold(f64::MAX, f64::min)).fold(0.0, f64::max);
    if !(0.05..=max_gap).contains(&gap) {
        return None;
    }
    let o = sa[0];
    let pts: Vec<[f32; 2]> = sa.iter().chain(&sb).map(|p| [(p.0 - o.0) as f32, (p.1 - o.1) as f32]).collect();
    let h = poly::hull(&pts);
    (h.len() >= 3).then(|| h.iter().map(|p| (o.0 + f64::from(p[0]), o.1 + f64::from(p[1]))).collect())
}

/// Tiny deterministic generator for display choices (cars, their turn).
struct SmallRng(u64);

impl SmallRng {
    fn permille(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % 1000) as u32
    }
}

/// Draped meshes per terrain chunk: places each piece by its anchor (face
/// metres) in the scene and lifts every vertex onto the terrain.
#[derive(Default)]
pub struct Drape {
    pub chunks: HashMap<(usize, usize), procgen::Mesh>,
}

impl Drape {
    pub fn put(&mut self, grid: &HeightGrid, frame: &WorldFrame, chunk_cells: usize, anchor: (f64, f64), mesh: &procgen::Mesh, yaw: f32) {
        let Some((i, j)) = grid.cell_of(anchor.0, anchor.1) else {
            return;
        };
        let c = frame.to_scene(anchor.0, anchor.1, 0.0);
        self.chunks
            .entry((i / chunk_cells, j / chunk_cells))
            .or_default()
            .extend_placed(mesh, &Place::at([c.x, 0.0, c.z]).yaw(yaw));
    }

    pub fn finish(self, kit: &Kit, grid: &HeightGrid, frame: &WorldFrame, lift: f32) -> HashMap<(usize, usize), super::streets::Parts> {
        self.chunks
            .into_iter()
            .map(|(chunk, mesh)| {
                // faces get cut along the terrain's triangles first, so
                // that they bend with the ground like the street surfaces
                let mut mesh = conform(&mesh, |x, z| grid.cell_units(frame.to_face(Vec3::new(x, 0.0, z))));
                mesh.deform(|p| {
                    let (fx, fy) = frame.to_face(Vec3::new(p[0], 0.0, p[2]));
                    [p[0], p[1] + grid.height_at(fx, fy) + lift, p[2]]
                });
                (chunk, super::streets::to_bevy_parts(&mesh, kit))
            })
            .collect()
    }
}

/// The mesh with every face lying on the ground (normal mostly up) cut along
/// the edges of the terrain's triangles: `cell` turns scene x, z into grid
/// units, whose integer lines and diagonals (u - v integer) are those edges.
/// Draped afterwards, each piece lies parallel to the terrain triangle under
/// it, so surfaces stacked a few millimetres apart (asphalt, paint, paving)
/// never cut through each other or let the ground show (Keith's report
/// 09.12.2026: torn zebra crossings, grass on the carriageway).
pub fn conform(mesh: &procgen::Mesh, cell: impl Fn(f32, f32) -> (f64, f64)) -> procgen::Mesh {
    // a corner: scene position, grid coordinates (u, v) and its place on
    // the face's pattern
    type C = (V3, [f64; 2], [f32; 2]);
    fn cut(poly: &[C], f: &dyn Fn(&C) -> f64) -> (Vec<C>, Vec<C>) {
        let (mut lo, mut hi) = (Vec::new(), Vec::new());
        for k in 0..poly.len() {
            let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
            let (fa, fb) = (f(&a), f(&b));
            if fa <= 0.0 { lo.push(a) }
            if fa >= 0.0 { hi.push(a) }
            if (fa < 0.0 && fb > 0.0) || (fa > 0.0 && fb < 0.0) {
                let t = fa / (fa - fb);
                let p = std::array::from_fn(|i| a.0[i] + (b.0[i] - a.0[i]) * t as f32);
                let uv = std::array::from_fn(|i| a.2[i] + (b.2[i] - a.2[i]) * t as f32);
                let c = (p, [a.1[0] + (b.1[0] - a.1[0]) * t, a.1[1] + (b.1[1] - a.1[1]) * t], uv);
                lo.push(c);
                hi.push(c);
            }
        }
        (lo, hi)
    }
    let mut out = procgen::Mesh::new();
    out.sockets = mesh.sockets.clone();
    let tris = mesh.positions.as_chunks::<3>().0.iter().zip(mesh.normals.as_chunks::<3>().0).zip(mesh.colors.as_chunks::<3>().0);
    let marks = mesh.patterns.as_chunks::<3>().0.iter().zip(mesh.uvs.as_chunks::<3>().0);
    for (((t, n), c), (pattern, uv)) in tris.zip(marks) {
        if n[0][1] < 0.5 {
            out.positions.extend(t);
            out.normals.extend(n);
            out.colors.extend(c);
            out.patterns.extend(pattern);
            out.uvs.extend(uv);
            continue;
        }
        let mut pieces: Vec<Vec<C>> = vec![t.iter().zip(uv).map(|(p, uv)| { let (u, v) = cell(p[0], p[2]); (*p, [u, v], *uv) }).collect()];
        // cut by the grid lines u = i, v = j and the diagonals u - v = k
        fn u(q: &[f64; 2]) -> f64 { q[0] }
        fn v(q: &[f64; 2]) -> f64 { q[1] }
        fn diagonal(q: &[f64; 2]) -> f64 { q[0] - q[1] }
        for line in [u, v, diagonal] {
            let mut next = Vec::new();
            for poly in pieces {
                let vals: Vec<f64> = poly.iter().map(|c| line(&c.1)).collect();
                let (min, max) = vals.iter().fold((f64::MAX, f64::MIN), |(a, b), &x| (a.min(x), b.max(x)));
                let mut rest = poly;
                for k in (min.floor() as i64 + 1)..=(max.ceil() as i64 - 1) {
                    let (lo, hi) = cut(&rest, &|c: &C| line(&c.1) - k as f64);
                    if lo.len() >= 3 { next.push(lo) }
                    rest = hi;
                }
                if rest.len() >= 3 { next.push(rest) }
            }
            pieces = next;
        }
        // convex pieces: a fan keeps the winding of the face
        for poly in pieces {
            for k in 1..poly.len() - 1 {
                out.positions.extend([poly[0].0, poly[k].0, poly[k + 1].0]);
                out.normals.extend([n[0]; 3]);
                out.colors.extend([c[0]; 3]);
                out.patterns.extend([pattern[0]; 3]);
                out.uvs.extend([poly[0].2, poly[k].2, poly[k + 1].2]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn conformed_faces_keep_their_area_and_each_lie_in_one_terrain_triangle() {
        let mut m = procgen::Mesh::new();
        poly::fill(&mut m, &[[0.3, 0.2], [20.6, 0.0], [20.0, 10.4], [0.0, 10.0]], 0.1, 3);
        let cell = |x: f32, z: f32| (f64::from(x) / 4.0, f64::from(z) / 4.0);
        let r = conform(&m, cell);
        let area = |m: &procgen::Mesh| -> f32 {
            m.positions.as_chunks::<3>().0.iter().map(|t| ((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])).abs() / 2.0).sum()
        };
        assert!((area(&r) - area(&m)).abs() < 1e-2);
        for t in r.positions.as_chunks::<3>().0 {
            let (cu, cv) = cell((t[0][0] + t[1][0] + t[2][0]) / 3.0, (t[0][2] + t[1][2] + t[2][2]) / 3.0);
            let (i, j) = (cu.floor(), cv.floor());
            let upper = cu - i >= cv - j;
            for p in t {
                let (u, v) = cell(p[0], p[2]);
                assert!(u >= i - 1e-4 && u <= i + 1.0 + 1e-4 && v >= j - 1e-4 && v <= j + 1.0 + 1e-4, "{p:?} leaves its cell");
                assert!(if upper { u - i >= v - j - 1e-4 } else { u - i <= v - j + 1e-4 }, "{p:?} crosses the diagonal");
            }
        }
        assert!(r.normals.iter().all(|n| n[1] > 0.99) && r.colors.iter().all(|&c| c == 3));
    }

    fn plot(front_deg: f64) -> Plot {
        Plot::list(&json!({"plots": [{
            "id": 7, "x_dm": 1000, "y_dm": 2000, "front_deg": front_deg, "width_dm": 140, "depth_dm": 300,
            "outline": [[1070, 2150], [930, 2150], [930, 1850], [1070, 1850]], "yard": "garage",
            "attached": false, "open_left": true, "building": 3, "right": 8,
            "house": {"x_dm": 1030, "y_dm": 2030, "width_dm": 70, "depth_dm": 100},
        }]}))
        .remove(0)
    }

    fn kit() -> Kit {
        Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
    }

    fn style() -> PlotStyle {
        crate::world::style::WorldStyle::builtin().unwrap()
            .plots
    }

    #[test]
    fn plots_read_metres_and_the_front_points_along_the_bearing() {
        let p = plot(90.0);
        assert_eq!(p.centre, (100.0, 200.0));
        assert_eq!((p.width, p.depth), (14.0, 30.0));
        assert!(p.open_left && !p.open_right && p.building == Some(3));
        let (dx, dy) = p.front();
        assert!((dx - 1.0).abs() < 1e-6 && dy.abs() < 1e-6, "90 degrees is east");
        // a point 5 m in front of the centre lies at +Z in the plot frame
        let l = p.local((105.0, 200.0));
        assert!(l[0].abs() < 1e-4 && (l[1] - 5.0).abs() < 1e-4, "{l:?}");
        // the house 5 m south of a north-facing plot's centre lies at -Z
        let l = plot(0.0).local((100.0, 195.0));
        assert!(l[0].abs() < 1e-4 && (l[1] + 5.0).abs() < 1e-4, "{l:?}");
        // face and local are inverse, the outline reads in metres
        let p = plot(37.0);
        let back = p.face(p.local((93.0, 215.0)));
        assert!((back.0 - 93.0).abs() < 1e-4 && (back.1 - 215.0).abs() < 1e-4);
        assert_eq!(p.outline[1], (93.0, 215.0));
        assert_eq!((p.yard, p.right, p.left), (Yard::Garage, Some(8), None));
    }

    #[test]
    fn yards_follow_the_kind_the_game_chose() {
        let (kit, style) = (kit(), style());
        let mut p = plot(0.0);
        for kind in [Yard::Garden, Yard::Garage, Yard::Parking, Yard::Paved] {
            p.yard = kind;
            let y = yard(&kit, 1, &p, &style);
            assert!(y.mesh.triangle_count() > 10, "{kind:?}");
        }
        // without a way in from the street there is no garage and no parking
        // (no washing line either, so that nothing stands high)
        let bare = PlotStyle { washing_line_percent: 0, ..style.clone() };
        p.yard = Yard::Garage;
        p.access = Access::None;
        let g = yard(&kit, 1, &p, &bare).mesh.bounds().unwrap();
        assert!(g.max[1] < 0.5, "no garage without a drive");
        p.yard = Yard::Parking;
        assert!(yard(&kit, 5, &p, &style).cars.is_empty(), "no parking without a drive");
        // the house stands 3 m left of the centre: drive and garage take the free side
        p.yard = Yard::Garage;
        p.access = Access::Drive;
        let g = yard(&kit, 1, &p, &style).mesh.bounds().unwrap();
        assert!((g.max[1] - style.garage_m[2]).abs() < 1e-3, "garage as high as styled");
        assert!(g.max[2] >= p.depth / 2.0 - 1e-3, "the drive reaches the street");
        // a gateway: an opening in the facade as high as styled
        p.access = Access::Passage;
        let g = yard(&kit, 1, &p, &style).mesh.bounds().unwrap();
        assert!(g.max[1] >= style.passage_height_m, "gateway in the facade");
        p.access = Access::Drive;
        // parking: a row of five bays in front of the house and one behind it
        p.yard = Yard::Parking;
        let cars = yard(&kit, 5, &p, &style).cars;
        // a row in front; behind the house the drive takes part of the width
        assert!(cars.len() > 5 && cars.len() <= 10, "{}", cars.len());
        assert!(cars.iter().all(|(c, _)| c[0].abs() < 7.0 && c[1].abs() < 15.0), "cars stand on the plot");
    }

    #[test]
    fn long_back_gardens_get_bins_a_washing_line_and_beds_inside_the_plot() {
        let (kit, style) = (kit(), style());
        let all = PlotStyle { washing_line_percent: 100, beds_percent: 100, log_pile_percent: 100, ..style.clone() };
        for kind in [Yard::Garden] {
            // a town plot: the front rectangle 16 m deep, the garden behind it to 40 m
            let mut p = Plot { width: 10.0, depth: 16.0, yard: kind, front_deg: 30.0, ..Default::default() };
            p.house = Some((p.face([0.0, 2.0]), 8.0, 10.0));
            p.outline = [[-5.0, 8.0], [5.0, 8.0], [5.0, -32.0], [-5.0, -32.0]].iter().map(|&c| p.face(c)).collect();
            let y = yard_with(&kit, 1, &p, &all, None);
            let t = &y.taken;
            assert!(t.len() >= 4, "{kind:?}: bins, line, beds and logs, got {t:?}");
            for r in t {
                assert!(r[0] >= -5.0 && r[2] <= 5.0 && r[1] >= -32.0 && r[3] <= -3.0, "{kind:?}: {r:?} inside the garden behind the house");
            }
            assert!(t.iter().any(|r| r[1] < -8.0), "{kind:?}: things reach the back part beyond the front rectangle");
            for (i, a) in t.iter().enumerate() {
                for b in &t[i + 1..] {
                    assert!(a[2] < b[0] || a[0] > b[2] || a[3] < b[1] || a[1] > b[3], "{kind:?}: {a:?} overlaps {b:?}");
                }
            }
            assert!(y.models.iter().any(|m| m.0 == all.bin_model) && y.models.iter().any(|m| m.0 == all.logs_model), "{kind:?}");
        }
    }

    #[test]
    fn paved_yards_are_sealed_courtyards_to_the_back_edge_with_bins_and_bikes() {
        let (kit, style) = (kit(), style());
        let all = PlotStyle { courtyard_tree_percent: 100, ..style.clone() };
        let mut p = Plot { width: 10.0, depth: 16.0, yard: Yard::Paved, front_deg: 30.0, ..Default::default() };
        p.house = Some((p.face([0.0, 2.0]), 8.0, 10.0));
        p.outline = [[-5.0, 8.0], [5.0, 8.0], [5.0, -32.0], [-5.0, -32.0]].iter().map(|&c| p.face(c)).collect();
        let y = yard_with(&kit, 1, &p, &all, None);
        let b = y.mesh.bounds().unwrap();
        assert!(b.min[2] <= -31.9, "paved to the back edge: {b:?}");
        assert!(y.models.iter().any(|m| m.0 == all.bin_model), "bins at the back door");
        assert!(y.models.iter().all(|m| m.0 != all.logs_model), "no log pile in a courtyard");
        assert!(y.trees.is_empty() && y.props.is_empty(), "no lawn trees or garden props");
        assert!(y.taken.len() >= 3, "bins, bike rack and the tree pit: {:?}", y.taken);
        for r in &y.taken {
            assert!(r[0] >= -5.0 && r[2] <= 5.0 && r[1] >= -32.0, "{r:?} inside the plot");
        }
    }

    #[test]
    fn business_stalls_are_drawn_behind_in_front_or_beside_the_hall_never_more_than_wanted() {
        use procgen::industry::Side;
        let (kit, style) = (kit(), style());
        // a business with a drive: a car park behind the house
        let mut p = Plot { width: 24.0, depth: 24.0, yard: Yard::Parking, access: Access::Drive, front_deg: 10.0, stalls: 14, ..Default::default() };
        p.house = Some((p.face([3.0, 4.0]), 14.0, 10.0));
        p.outline = [[-12.0, 12.0], [12.0, 12.0], [12.0, -30.0], [-12.0, -30.0]].iter().map(|&c| p.face(c)).collect();
        let y = yard_with(&kit, 1, &p, &style, Some((-9.0, -5.0)));
        assert!(y.car_parks == 1 && (8..=14).contains(&y.stalls), "{} stalls in {} lots", y.stalls, y.car_parks);
        // a shop without a yard for cars: its stalls in front of the house
        let mut g = Plot { width: 18.0, depth: 20.0, yard: Yard::Garden, stalls: 2, ..Default::default() };
        g.house = Some((g.face([0.0, -1.0]), 16.0, 10.0));
        g.outline = [[-9.0, 10.0], [9.0, 10.0], [9.0, -10.0], [-9.0, -10.0]].iter().map(|&c| g.face(c)).collect();
        assert_eq!(yard_with(&kit, 1, &g, &style, None).stalls, 2, "front bays, no more than wanted");
        // a hall without stalls gets no car park, a narrow one bays beside the hall
        let mut h = Plot { width: 18.0, depth: 24.0, hall_yard: Some(Side::Back), ..Default::default() };
        h.house = Some((h.face([0.0, 2.0]), 12.0, 16.0));
        h.outline = [[-9.0, 12.0], [9.0, 12.0], [9.0, -12.0], [-9.0, -12.0]].iter().map(|&c| h.face(c)).collect();
        assert_eq!(yard_with(&kit, 1, &h, &style, None).car_parks, 0);
        h.stalls = 6;
        let y = yard_with(&kit, 1, &h, &style, None);
        assert!(y.car_parks == 0 && (1..=6).contains(&y.stalls), "{} side bays", y.stalls);
        // a deep hall plot: the car park behind the trucks' yard, with a drive to the street
        let mut h = Plot { width: 24.0, depth: 24.0, hall_yard: Some(Side::Back), stalls: 10, ..Default::default() };
        h.house = Some((h.face([0.0, 2.0]), 12.0, 16.0));
        h.outline = [[-12.0, 12.0], [12.0, 12.0], [12.0, -45.0], [-12.0, -45.0]].iter().map(|&c| h.face(c)).collect();
        let y = yard_with(&kit, 1, &h, &style, None);
        assert!(y.car_parks == 1 && y.drives == 1 && y.stalls >= 10, "{} stalls, {} drives", y.stalls, y.drives);
    }

    #[test]
    fn hall_plots_are_paved_with_a_car_park_where_there_is_room() {
        use procgen::industry::Side;
        let (kit, style) = (kit(), style());
        // supermarket: a deep forecourt becomes its car park
        let rect = |p: &mut Plot| {
            let (w, d) = (p.width / 2.0, p.depth / 2.0);
            p.outline = [[-w, d], [w, d], [w, -d], [-w, -d]].iter().map(|&c| p.face(c)).collect();
        };
        let mut p = Plot { width: 70.0, depth: 70.0, hall_yard: Some(Side::Back), ..Default::default() };
        rect(&mut p);
        let hall = ([-20.0, -20.0], [20.0, 5.0]);
        let (r, side) = hall_car_park(&p, hall, Side::Back, &style).expect("car park");
        assert_eq!(side, Side::Front);
        assert!(r[1] > hall.1[1] && r[3] <= 35.0, "between hall and street: {r:?}");
        // no room in front: beside the hall, never in the trucks' yard
        let hall = ([-10.0, -20.0], [10.0, 34.0]);
        let (_, side) = hall_car_park(&p, hall, Side::Back, &style).expect("car park");
        assert!(side == Side::Left || side == Side::Right);
        // a small workshop filling its plot gets none, but no garden either
        (p.width, p.depth) = (14.0, 40.0);
        rect(&mut p);
        assert!(hall_car_park(&p, ([-6.0, -14.0], [6.0, 18.0]), Side::Back, &style).is_none());
        p.house = Some(((0.0, 2.0), 12.0, 32.0));
        let parts = yard_with(&kit, 1, &p, &style, None);
        assert!(parts.trees.is_empty() && parts.props.is_empty(), "no garden on a hall plot");
        assert!(fences(&kit, 1, &[&p], 100).is_empty(), "no hedge round a hall plot");
    }

    #[test]
    fn neighbours_share_one_fence_and_houses_cut_it() {
        let kit = kit();
        let a = plot(0.0);
        let mut b = plot(0.0);
        b.id = 8;
        // b to the west of a, sharing a's front start - back start edge
        for (q, d) in b.outline.iter_mut().zip([(-14.0, 0.0); 4]) {
            q.0 += d.0;
        }
        b.centre.0 -= 14.0;
        b.house = Some(((b.centre.0 + 3.0, b.centre.1 + 3.0), 7.0, 10.0));
        let one = fences(&kit, 1, &[&a], 0);
        let two = fences(&kit, 1, &[&a, &b], 0);
        assert_eq!(one.len(), 1);
        assert_eq!(two.len(), 2);
        let tris = |f: &[(usize, procgen::Mesh)]| f.iter().map(|x| x.1.triangle_count()).sum::<usize>();
        assert!(tris(&two) < 2 * tris(&one), "the shared edge is fenced once");
        // paved yards are hedged towards their neighbours too
        let mut paved = plot(0.0);
        paved.yard = Yard::Paved;
        assert_eq!(fences(&kit, 1, &[&paved], 0).len(), 1);
    }

    #[test]
    fn grid_plots_with_a_cut_corner_keep_yard_and_fences_inside() {
        let (kit, style) = (kit(), style());
        let all = PlotStyle { washing_line_percent: 100, beds_percent: 100, log_pile_percent: 100, ..style.clone() };
        // a corner plot on the building grid: 14 m front, 40 m deep, front
        // to the north, the front end corner cut by 4 m (45 degrees)
        let mut p = Plot { width: 14.0, depth: 16.0, yard: Yard::Garden, front_deg: 0.0, ..Default::default() };
        p.house = Some((p.face([0.0, 1.0]), 10.0, 10.0));
        let cut = [[-7.0, 8.0], [3.0, 8.0], [7.0, 4.0], [7.0, -32.0], [-7.0, -32.0]];
        p.outline = cut.iter().map(|&c| p.face(c)).collect();
        assert_eq!(Plot::list(&json!({"plots": [{"outline": [[0, 0], [10, 0], [20, 10], [20, 20], [0, 20]]}]}))[0].outline.len(), 5, "all corners are read");
        // the street front and the cut on it get no fence, the rest does
        let edges: Vec<[[f32; 2]; 2]> = yard_edges(&p).into_iter().map(|(a, b)| [p.local(a), p.local(b)]).collect();
        assert_eq!(edges.len(), 3, "{edges:?}");
        assert!(edges.iter().all(|e| e[0][1].min(e[1][1]) < 7.0 && ((e[0][0] - e[1][0]).abs() < 1e-3 || (e[0][1] - e[1][1]).abs() < 1e-3)), "{edges:?}");
        // a cut corner at the back is fenced like any other edge
        let mut back = p.clone();
        back.outline = [[-7.0, 8.0], [7.0, 8.0], [7.0, -28.0], [3.0, -32.0], [-7.0, -32.0]].iter().map(|&c| p.face(c)).collect();
        assert_eq!(yard_edges(&back).len(), 4);
        // everything in the yard stays behind the cut, inside the plot
        let ring = p.outline_local();
        let y = yard_with(&kit, 1, &p, &all, None);
        assert!(!y.taken.is_empty());
        for r in &y.taken {
            for c in [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]] {
                assert!(poly::contains(&ring, c), "{r:?} inside the cut plot");
            }
        }
        assert!(!fences(&kit, 1, &[&p], 0).is_empty());
        // a door before the cut: its path ends at the slant edge, not on the street
        assert!((poly::reach_z(&ring, [4.0, 6.3], 8.0) - 7.0).abs() < 1e-4);
        let mut beside = p.clone();
        beside.house = Some((p.face([4.0, 1.0]), 4.0, 10.0));
        assert!(yard_with(&kit, 1, &beside, &all, None).mesh.triangle_count() > 0);
    }

    #[test]
    fn wedges_fill_small_gaps_between_turned_houses() {
        let fp = |c: (f64, f64), a: f64| {
            let (s, co) = a.to_radians().sin_cos();
            let corner = |x: f64, y: f64| (c.0 + x * co - y * s, c.1 + x * s + y * co);
            Footprint { corners: [corner(-3.0, -5.0), corner(3.0, -5.0), corner(3.0, 5.0), corner(-3.0, 5.0)], centre: c, base: 0.0, height: 10.0 }
        };
        // side by side: no gap
        assert!(wedge(&fp((0.0, 0.0), 0.0), &fp((6.0, 0.0), 0.0), 1.5).is_none());
        // the right house turned by 6 degrees about its near front corner: a wedge opens
        let w = wedge(&fp((0.0, 0.0), 0.0), &fp((6.3, 0.2), -6.0), 1.5).expect("wedge");
        assert!(w.len() >= 3);
        // far apart: not a wedge but a gap the row leaves open
        assert!(wedge(&fp((0.0, 0.0), 0.0), &fp((12.0, 0.0), 0.0), 1.5).is_none());
    }

    #[test]
    fn end_walls_follow_the_side_of_the_model() {
        let kit = kit();
        // a gable house 8 x 12: eaves 11 m front and back, ridge 15 m in the
        // middle; a chimney 2 m in from the side does not count
        let gable = [[-4.0, 0.0, -6.0], [-4.0, 11.0, -6.0], [-4.0, 15.0, 0.0], [-4.0, 11.0, 6.0], [-4.0, 0.0, 6.0], [-2.0, 17.0, 1.0]];
        let profile = side_profile(&gable, 8.0, 12.0, -1.0, 0.3, 0.5).unwrap();
        let top = profile.iter().map(|p| p[1]).fold(0.0, f32::max);
        assert!((top - 15.0).abs() < 1e-4, "{profile:?}");
        let b = end_wall(&kit, &EndWall { w: 8.0, profile, side: -1.0, thickness: 0.3, facade: 0 }).bounds().unwrap();
        assert!((b.max[0] + 4.0).abs() < 1e-4 && (b.min[0] + 4.3).abs() < 1e-4);
        assert!((b.max[1] - 15.0).abs() < 1e-4 && (b.size()[2] - 12.0).abs() < 1e-4);
        // a flat roof: the wall stays at the parapet, no gable above it
        let flat = [[4.0, 0.0, -6.0], [4.0, 12.0, -6.0], [4.0, 12.0, 6.0], [4.0, 0.0, 6.0]];
        let profile = side_profile(&flat, 8.0, 12.0, 1.0, 0.3, 0.5).unwrap();
        let b = end_wall(&kit, &EndWall { w: 8.0, profile, side: 1.0, thickness: 0.3, facade: 0 }).bounds().unwrap();
        assert!((b.max[1] - 12.0).abs() < 1e-4 && (b.min[0] - 4.0).abs() < 1e-4);
        assert!(side_profile(&flat, 8.0, 12.0, -1.0, 0.3, 0.5).is_none());
    }

    #[test]
    fn keepout_finds_discs_across_bucket_edges() {
        let mut k = Keepout::default();
        k.add((31.0, 0.0), 5.0);
        assert!(k.contains(34.0, 1.0) && k.contains(28.0, -1.0));
        assert!(!k.contains(40.0, 0.0));
        k.add_polygon(&[(100.0, 100.0), (140.0, 100.0), (140.0, 130.0)]);
        assert!(k.contains(135.0, 105.0) && !k.contains(105.0, 125.0));
    }

    #[test]
    fn a_row_house_beside_a_detached_neighbour_opens_that_side() {
        let house = Some(((0.0, 0.0), 8.0, 12.0));
        let mut list = vec![
            Plot { id: 0, attached: true, house, building: Some(0), right: Some(1), left: Some(2), ..Default::default() },
            Plot { id: 1, attached: true, house, building: Some(1), left: Some(0), right: Some(3), ..Default::default() },
            Plot { id: 2, attached: false, house, building: Some(2), ..Default::default() },
            // a low shop in the row (building 9 is no row house)
            Plot { id: 3, attached: true, house, building: Some(9), left: Some(1), ..Default::default() },
        ];
        open_beside_detached(&mut list, |b| b != 9);
        assert!(list[0].open_left && !list[0].open_right, "a detached house on the left leaves the wall open");
        assert!(!list[0].street_left, "beside a detached house is a garden, not a street");
        assert!(list[1].open_right && !list[1].open_left && !list[1].street_right, "a shop beside a row house leaves its wall open");
        assert!(list[3].open_right && list[3].street_right, "the block end without a neighbour faces a street");
        assert!(!list[2].open_left && !list[2].open_right, "detached houses keep their flags");
        // a row turning a corner: the neighbour faces another street
        let mut turned = vec![
            Plot { id: 0, attached: true, house, building: Some(0), right: Some(1), front_deg: 0.0, ..Default::default() },
            Plot { id: 1, attached: true, house, building: Some(1), left: Some(0), front_deg: 90.0, ..Default::default() },
        ];
        open_beside_detached(&mut turned, |_| true);
        assert!(turned[0].open_right && turned[0].street_right && turned[1].open_left && turned[1].street_left);
        let mut straight = turned.clone();
        straight[1].front_deg = 350.0;
        straight[0].open_right = false;
        straight[1].open_left = false;
        open_beside_detached(&mut straight, |_| true);
        assert!(!straight[0].open_right && !straight[1].open_left, "a gently curving row stays closed");
    }
}
