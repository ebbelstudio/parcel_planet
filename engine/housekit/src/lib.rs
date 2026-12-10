//! House library: houses, houses with a shop on the ground floor and shops,
//! detached or wall to wall in a row, built from parametric parts.
//!
//! A house is data, a [`Spec`]: footprint, storeys, colours, the window grid
//! and features of the front and the rear, and the roof. Templates are RON
//! files under `assets/pipeline/houses/` (the reference houses `haus_02`,
//! `haus_03`, `haus_04`); [`Design::roll`] fills in a spec for any lot from
//! the seed, in the manner of the templates. [`build`] turns a design into a
//! mesh, [`build_parts`] keeps the door leaves apart, [`Design::simplified`]
//! is the same house for the far view.
//!
//! Frame as for all models: metres, +Y up, the front faces +Z, +X is to the
//! left seen from the house, pivot bottom centre of the footprint. A side
//! that is not open is a blank party wall exactly on x = ±w/2 with nothing
//! sticking out, so houses of any width stand wall to wall.
//!
//! Sockets: `socket_door`, `socket_mailbox`, with a shop `socket_sign`,
//! `socket_partner_1` and `socket_partner_2`.
//!
//! # Data the crate reads
//!
//! housekit knows no game: every size, share and colour comes from the
//! [`meshkit::Kit`] the caller passes in (numbers and colour roles, colours
//! as palette roles). A missing value panics with its name
//! (`procgen.ron: number 'house.reveal' missing`). A game provides:
//!
//! - numbers and colour roles named `house.*`:
//!   `house.accent`, `house.awning_arm`, `house.awning_drop`,
//!   `house.awning_reach`, `house.awning_scallop`, `house.awning_valance`,
//!   `house.balcony_reach`, `house.baluster`, `house.bay_max`,
//!   `house.bay_min`, `house.bloom_step`, `house.brick`, `house.cafe_reveal`,
//!   `house.cafe_table_step`, `house.chamfer`, `house.course_step`,
//!   `house.dark`, `house.door`, `house.door_h`, `house.door_handle`,
//!   `house.door_reveal`, `house.dormer_h`, `house.dormer_inset`,
//!   `house.dormer_w`, `house.emblem`, `house.fire_wall_rise`,
//!   `house.flowers`, `house.frames_brick`, `house.frames_plain`,
//!   `house.frames_plaster`, `house.gable_max_w`, `house.glass`,
//!   `house.glazing_bar`, `house.glint`, `house.goods`, `house.ground`,
//!   `house.ground_h`, `house.leaf`, `house.lesene_depth`,
//!   `house.loaf_scale`, `house.loaf_spacing`, `house.loaf_step`,
//!   `house.oriel_corbel_step`, `house.oriel_pilaster`, `house.p_awning`,
//!   `house.p_fire_parapet`, `house.p_rear_balcony`, `house.p_sign`,
//!   `house.party_wall`, `house.pattern_brick`, `house.pattern_glass`,
//!   `house.pattern_roof_tiles`, `house.pattern_slate`, `house.pitch_max`,
//!   `house.pitch_min`, `house.plain`, `house.plaster`, `house.plinth_h`,
//!   `house.rail`, `house.rail_bar`, `house.rail_h`, `house.reveal`,
//!   `house.roof`, `house.roof_overhang`, `house.roof_thickness`,
//!   `house.room_back`, `house.room_ceiling`, `house.room_floor`,
//!   `house.shed`, `house.shed_h`, `house.shelf`, `house.shelf_tilt`,
//!   `house.shop_door_rim`, `house.shop_h`, `house.shop_riser`,
//!   `house.shop_room`, `house.sign_board`, `house.sill_h`,
//!   `house.sill_reach`, `house.slate`, `house.step`, `house.stone`,
//!   `house.stone_grey`, `house.storey_h`, `house.trim`, `house.window_h`,
//!   `house.window_w`, `house.wood`;
//! - shares per wealth `house.p_<name>.<poor|mid|rich>` for <name> in
//!   balcony, brick, courses, dormer, flower_boxes, lesenes, oriel, plain,
//!   plaster, wall_dormer;
//! - baked shading `house.ao_<reveal|soffit|under|under_reach|foot|foot_h|corner|corner_reach|canopy>`;
//! - `house.pattern_<brick|roof_tiles|slate|glass>`: the [`meshkit::pattern::Pattern`]
//!   id for that surface, and its `pattern.<key>.*` values (optional: no key, no pattern);
//! - `roof.coping`, `roof.parapet_height`, `roof.parapet_thickness`;
//! - what meshkit's own parts read (chimneys from [`meshkit::town`], the
//!   building grid for [`Lot::on_grid`]).
//!
//! House descriptions ([`Spec`]) are RON files the game keeps where it
//! likes; [`templates`] reads a folder of them.

// Geometry builders take positions, sizes and colours as plain arguments;
// bundling them into structs would only hide what a call draws.
#![allow(clippy::too_many_arguments)]

pub mod spec;

mod facade;
mod roll;
mod roof;

pub use facade::Facade;
pub use spec::{Feature, Gable, Ridge, Spec};

use meshkit::kit::Kit;
use meshkit::mesh::{Mesh, Place, V3};
use meshkit::rng::Rng;
use facade::{band, door, downpipe, flower_box, shop, sign, window, Paint};
use spec::{Ground, Window};
use std::f32::consts::{FRAC_PI_2, PI};

/// What a building is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Use {
    Home,
    /// Flats above a shop.
    HomeShop,
    Shop,
}

/// The plot a house is generated for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lot {
    /// Width along the street.
    pub w: f32,
    pub d: f32,
    /// Fixed number of storeys, or rolled from use and wealth.
    pub storeys: Option<u8>,
    pub usage: Use,
    /// 0 poor, 1 middle, 2 rich.
    pub wealth: u8,
    /// No neighbour on the +X side.
    pub open_left: bool,
    /// No neighbour on the -X side.
    pub open_right: bool,
    /// The open +X side faces a street too (corner house): it is dressed
    /// like the front.
    pub street_left: bool,
    /// The open -X side faces a street too.
    pub street_right: bool,
    /// A gateway through the ground floor to the yard.
    pub passage: bool,
    /// Stable key of the house (building or plot id).
    pub key: u64,
}

impl Lot {
    pub fn new(w: f32, d: f32, usage: Use, wealth: u8, key: u64) -> Self {
        Self { w, d, storeys: None, usage, wealth: wealth.min(2), open_left: true, open_right: true, street_left: false, street_right: false, passage: false, key }
    }

    /// The lot on the whole grid cells its width and depth cover (planet
    /// grid, `kit.grid`): footprints are rectangles of cells.
    pub fn on_grid(mut self, kit: &Kit) -> Self {
        (self.w, self.d) = (kit.span(kit.cells(self.w).max(2)), kit.span(kit.cells(self.d).max(2)));
        self
    }

    /// A house inside a row: both sides are party walls.
    pub fn attached(mut self) -> Self {
        self.open_left = false;
        self.open_right = false;
        self
    }

    /// The end of a row at a street corner: party wall on one side, a
    /// second front on the other (`left`: the +X side).
    pub fn corner(mut self, left: bool) -> Self {
        (self.open_left, self.open_right) = (left, !left);
        (self.street_left, self.street_right) = (left, !left);
        self
    }

    pub fn storeys(mut self, n: u8) -> Self {
        self.storeys = Some(n);
        self
    }

    fn detached(&self) -> bool {
        self.open_left && self.open_right
    }
}

/// One house: the lot it stands on and its description.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub lot: Lot,
    pub spec: Spec,
    /// The house for the far view ([`Design::simplified`]).
    pub simple: bool,
}

impl Design {
    /// The house for `lot`, everything else rolled from the seed.
    pub fn roll(kit: &Kit, seed: u64, lot: &Lot) -> Design {
        Design { lot: *lot, spec: roll::roll(kit, seed, lot), simple: false }
    }

    /// A template as it is: lot from its footprint, the key for chimneys.
    pub fn of_spec(spec: Spec, usage: Use, key: u64) -> Design {
        let s = spec.sides;
        let lot = Lot { open_left: s.open_left, open_right: s.open_right, street_left: s.street_left, street_right: s.street_right, storeys: Some(spec.storeys), ..Lot::new(spec.w, spec.d, usage, 1, key) };
        Design { lot, spec, simple: false }
    }

    /// The same house for the far view: same body, roof, colours and
    /// window rhythm, without frames, sills, balconies, flower boxes,
    /// bands and dormers. A fraction of the triangles of the full house.
    pub fn simplified(&self) -> Design {
        Design { simple: true, ..self.clone() }
    }

    /// Height of the walls up to the eaves.
    pub fn wall_height(&self) -> f32 {
        self.spec.eaves()
    }

    /// Centre (x) and clear width of the gateway through the ground floor,
    /// if the house has one; the yard lane runs through it.
    pub fn passage_opening(&self) -> Option<(f32, f32)> {
        roll::passage(&self.spec)
    }
}

/// A door leaf as a part of its own, so the view can swing it open.
#[derive(Clone, Debug)]
pub struct DoorLeaf {
    /// The leaf in its own frame: the hinge axis is the Y axis through the
    /// origin, the closed leaf runs along +X and faces +Z, bottom at y = 0.
    pub mesh: Mesh,
    /// Where the hinge stands in the house frame, and the yaw of the
    /// closed leaf there.
    pub hinge: V3,
    pub yaw: f32,
    /// Yaw to add for the fully open leaf (it swings into the house).
    pub open_yaw: f32,
    /// The door at `socket_door`.
    pub main: bool,
}

impl DoorLeaf {
    /// Placement of the leaf, `open` from 0 (closed) to 1.
    pub fn place(&self, open: f32) -> Place {
        Place::at(self.hinge).yaw(self.yaw + self.open_yaw * open.clamp(0.0, 1.0))
    }
}

/// A house as the view needs it for moving parts: the body and one leaf
/// per door.
#[derive(Clone, Debug)]
pub struct House {
    pub body: Mesh,
    pub doors: Vec<DoorLeaf>,
}

impl House {
    /// Everything in one mesh, doors closed.
    pub fn merged(&self) -> Mesh {
        let mut m = self.body.clone();
        for leaf in &self.doors {
            m.extend_placed(&leaf.mesh, &leaf.place(0.0));
        }
        m
    }
}

/// One house for `lot`, everything else rolled from the seed.
pub fn house(kit: &Kit, seed: u64, lot: &Lot) -> Mesh {
    build(kit, seed, &Design::roll(kit, seed, lot))
}

/// As [`house`], with the door leaves as separate parts.
pub fn house_parts(kit: &Kit, seed: u64, lot: &Lot) -> House {
    build_parts(kit, seed, &Design::roll(kit, seed, lot))
}

/// Houses wall to wall along X, centred, the first lot at the -X end. The
/// open sides are set from the position in the row.
pub fn row(kit: &Kit, seed: u64, lots: &[Lot]) -> Mesh {
    let total: f32 = lots.iter().map(|l| l.w).sum();
    let mut x = -total / 2.0;
    let mut m = Mesh::new();
    for (i, lot) in lots.iter().enumerate() {
        let lot = Lot { open_right: i == 0, open_left: i + 1 == lots.len(), ..*lot };
        m.extend_placed(&house(kit, seed, &lot), &Place::at([x + lot.w / 2.0, 0.0, 0.0]));
        x += lot.w;
    }
    m
}

/// The house descriptions in the folder `dir` (`*.ron`), by id (file name
/// without `.ron`), sorted. Panics with the file name on a file that does
/// not parse.
pub fn templates(dir: &std::path::Path) -> Vec<(String, Spec)> {
    let mut files: Vec<_> = std::fs::read_dir(dir).map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "ron")).collect()).unwrap_or_default();
    files.sort();
    files.into_iter().map(|p| (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), Spec::load(&p).unwrap_or_else(|e| panic!("{e}")))).collect()
}

/// An index into `weights`, drawn with those weights.
#[inline]
pub fn weighted(rng: &mut Rng, weights: &[f32]) -> usize {
    let total: f32 = weights.iter().sum();
    let mut x = rng.unit() * total;
    for (i, w) in weights.iter().enumerate() {
        if x < *w {
            return i;
        }
        x -= w;
    }
    weights.len() - 1
}

/// A colour of `set` other than `not`, if the set has one.
#[inline]
pub fn pick_other(rng: &mut Rng, set: &[u8], not: &[u8]) -> u8 {
    let start = rng.below(set.len());
    (0..set.len()).map(|i| set[(start + i) % set.len()]).find(|c| !not.contains(c)).unwrap_or(set[start])
}

// ---------------------------------------------------------------- the house

/// Builds the mesh of a design.
pub fn build(kit: &Kit, seed: u64, d: &Design) -> Mesh {
    build_parts(kit, seed, d).merged()
}

/// Which wall a face is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Front,
    Rear,
    /// A second front on an open side to a street.
    Street,
}

/// As [`build`], with the door leaves as separate parts.
pub fn build_parts(kit: &Kit, seed: u64, d: &Design) -> House {
    let s = &d.spec;
    let simple = d.simple;
    let c = Paint::new(kit, &s.colors);
    let mut m = Mesh::new();
    let mut doors = Vec::new();
    let (w, dp) = (s.w, s.d);
    let (hw, hd) = (w / 2.0, dp / 2.0);
    let h = s.eaves();
    let g = s.ground_h;

    // the body: walls, the ground floor of the sides and the back in its
    // own colour
    let side = |open: bool| if open { c.wall } else { c.party };
    let low = |col: u8, open: bool| if open || c.ground != c.wall { c.ground } else { col };
    let walls: [([f32; 2], [f32; 2], u8, u8); 4] = [
        ([-hw, hd], [hw, hd], c.wall, if s.shop() { c.wall } else { c.ground }),
        ([hw, -hd], [-hw, -hd], c.wall, c.ground),
        ([hw, hd], [hw, -hd], side(s.sides.open_left), low(side(s.sides.open_left), s.sides.open_left)),
        ([-hw, -hd], [-hw, hd], side(s.sides.open_right), low(side(s.sides.open_right), s.sides.open_right)),
    ];
    // the walls with a dressed face are drawn by the face, with openings
    // for the windows
    let faced = [true, true, s.sides.open_left && s.sides.street_left, s.sides.open_right && s.sides.street_right];
    let paint = |k: usize| (walls[k].2, walls[k].3);
    for (k, (a, b, up, down)) in walls.into_iter().enumerate() {
        if faced[k] && !simple {
            continue;
        }
        let split = if down != up { g } else { 0.0 };
        if split > 0.0 {
            m.quad([a[0], 0.0, a[1]], [b[0], 0.0, b[1]], [b[0], split, b[1]], [a[0], split, a[1]], down);
        }
        m.quad([a[0], split, a[1]], [b[0], split, b[1]], [b[0], h, b[1]], [a[0], h, a[1]], up);
    }

    let rr = roof::ridge_roof(kit, s);
    // height of the gable above the eaves at face x (front and rear of a
    // ridge across the street)
    let gable_rise = rr.as_ref().filter(|_| s.roof.ridge == Ridge::Across).map(|r| r.top() - h);
    face(kit, &mut m, &mut doors, s, &c, &s.front, Side::Front, w, 0.0, [0.0, 0.0, hd], gable_rise, paint(0), simple, seed ^ d.lot.key);
    face(kit, &mut m, &mut doors, s, &c, &s.rear, Side::Rear, w, PI, [0.0, 0.0, -hd], gable_rise, paint(1), simple, seed ^ d.lot.key ^ 1);
    for (k, open, street, yaw, x) in [(2, s.sides.open_left, s.sides.street_left, FRAC_PI_2, hw), (3, s.sides.open_right, s.sides.street_right, -FRAC_PI_2, -hw)] {
        if open && street {
            let f = roll::street_side(s);
            face(kit, &mut m, &mut doors, s, &c, &f, Side::Street, dp, yaw, [x, 0.0, 0.0], None, paint(k), simple, seed ^ d.lot.key ^ 2);
        } else if open {
            end_wall(&mut m, s, &c, yaw, x, simple);
        }
    }
    roof::roof(kit, seed, d.lot.key, &mut m, s, &c, simple);
    if !simple {
        assign_patterns(kit, &mut m, &c);
    }
    m.socket("socket_mailbox", [-hw + 0.45, 0.0, hd + 0.35], [0.0, 0.0, 1.0]);
    // nothing sticks out past a party wall
    let (lo, hi) = (if s.sides.open_right { f32::MIN } else { -hw }, if s.sides.open_left { f32::MAX } else { hw });
    for p in &mut m.positions {
        p[0] = p[0].clamp(lo, hi);
    }
    House { body: m, doors }
}

/// The one place where wall and roof faces get their patterns: brick walls
/// in the wall colour (not the darker strips and arches), sloped roof faces
/// in the roof colour, slate or tiles. Patterns the module does not have yet
/// are left out (`facade::pattern_of`).
fn assign_patterns(kit: &Kit, m: &mut Mesh, c: &Paint) {
    let wall = if kit.colors("house.brick").contains(&c.wall) { facade::pattern_of(kit, "house.pattern_brick") } else { None };
    let roof = facade::pattern_of(kit, if c.roof == kit.color("house.slate") { "house.pattern_slate" } else { "house.pattern_roof_tiles" });
    if wall.is_none() && roof.is_none() {
        return;
    }
    for t in (0..m.positions.len()).step_by(3) {
        let (n, col) = (m.normals[t], m.colors[t]);
        let p = if col == c.wall && n[1].abs() < 0.1 && m.patterns[t] == 0 {
            wall
        } else if col == c.roof && n[1] > 0.1 && n[1] < 0.98 {
            roof
        } else {
            None
        };
        if let Some(p) = p {
            for i in t..t + 3 {
                m.patterns[i] = p.id();
                m.uvs[i] = meshkit::pattern::uv(m.positions[i], n);
            }
        }
    }
}

/// Depth of the bay window in front of `axis` on `storey`, if there is one.
fn oriel_at(face: &spec::Face, storey: u8, axis: usize) -> Option<f32> {
    face.features.iter().find_map(|f| match f {
        Feature::Oriel { axes, from, to, depth, .. } if (axes.0..=axes.1).contains(&axis) && (*from..=*to).contains(&storey) => Some(*depth),
        _ => None,
    })
}

/// The window of a face at `storey` (1 and up) and `axis`, if any.
fn window_at<'a>(s: &Spec, face: &'a spec::Face, storey: u8, axis: usize) -> Option<&'a Window> {
    if let Some(o) = face.windows.iter().find(|o| o.storey == storey && o.axes.contains(&axis)) {
        return o.window.as_ref();
    }
    if storey + 1 == s.storeys
        && let Some(t) = &face.top {
            return Some(t);
        }
    face.window.as_ref()
}

/// Corners of the box around the windows of axes `a..=b`.
fn span(xs: &[f32], s: &Spec, face: &spec::Face, storey: u8, a: usize, b: usize, pad: f32) -> (f32, f32) {
    let ww = |i: usize| window_at(s, face, storey, i).or(face.window.as_ref()).map_or(1.2, |w| w.w);
    (xs[a] - ww(a) / 2.0 - pad, xs[b] + ww(b) / 2.0 + pad)
}

/// One wall to a street or the yard.
/// `paint`: wall colour above and below the ground floor's ceiling.
fn face(kit: &Kit, m: &mut Mesh, doors: &mut Vec<DoorLeaf>, s: &Spec, c: &Paint, face: &spec::Face, side: Side, w: f32, yaw: f32, at: V3, gable_rise: Option<f32>, paint: (u8, u8), simple: bool, salt: u64) {
    let mut f = if simple { Facade::new() } else { Facade::recessed() };
    // windows in a bay sit in the bay's own front
    let mut bay = Facade::recessed();
    if !simple && side != Side::Rear
        && let Some(col) = c.courses {
            f.courses = Some((col, kit.num("house.course_step")));
        }
    let hw = w / 2.0;
    let xs = face.axis_xs(w);
    let h = s.eaves();
    let g = s.ground_h;
    if matches!(face.ground, spec::Ground::Shop(_)) {
        // a shop front is stone over the whole ground floor
        f.course_from = g;
    }

    // ground floor
    match &face.ground {
        Ground::Shop(shop_spec) => shop(&mut f, kit, c, shop_spec, g, w, simple),
        Ground::Windows { door: door_axis, window: win } => {
            if !simple {
                f.relief(-hw, 0.0, hw, s.plinth, 0.06, c.stone);
            }
            let win = win.as_ref().or(face.window.as_ref());
            for (i, &x) in xs.iter().enumerate() {
                if *door_axis == Some(i) {
                    door(&mut f, c, x, 1.05, kit.num("house.door_h"), 0.32, true, simple);
                    f.m.socket("socket_door", [x, 0.0, 0.0], [0.0, 0.0, 1.0]);
                } else if passage_axis(face, &xs) == Some(i) {
                    // the gateway is drawn with the features
                } else if let Some(wi) = win {
                    window(&mut f, c, x, s.plinth + 0.55, wi, simple);
                }
            }
        }
        Ground::Plain { door: dx } => {
            if !simple {
                f.relief(-hw, 0.0, hw, s.plinth.min(0.3), 0.05, c.stone);
            }
            if let Some(x) = dx {
                door(&mut f, c, *x, 1.0, kit.num("house.door_h"), 0.16, true, simple);
                f.m.socket("socket_door", [*x, 0.0, 0.0], [0.0, 0.0, 1.0]);
            }
        }
    }

    // upper storeys
    for st in 1..s.storeys {
        let fy = s.floor(st);
        for (i, &x) in xs.iter().enumerate() {
            let Some(wi) = window_at(s, face, st, i) else { continue };
            let z = if simple { None } else { oriel_at(face, st, i) };
            if z.is_some() {
                window(&mut bay, c, x, fy + wi.sill, wi, false);
            } else {
                window(&mut f, c, x, fy + wi.sill, wi, simple);
            }
        }
    }
    // windows in the gable
    if let Some(rise) = gable_rise {
        // the gable is the roof's end wall, so these lie on it
        f.recess = false;
        for gw in &face.gable {
            if gw.y + gw.window.h < rise {
                window(&mut f, c, gw.x, h + gw.y, &gw.window, simple);
            }
        }
        f.recess = !simple;
    }

    for feat in &face.features {
        match *feat {
            Feature::Band { storey, h: bh, depth, .. } => {
                let y = if storey >= s.storeys { h } else { s.floor(storey) + 0.06 };
                if simple {
                    f.panel(-hw, y - bh, hw, y, 0.02, c.trim);
                } else {
                    band(&mut f, -hw, hw, y, bh, depth, c.trim);
                }
            }
            Feature::Cornice { h: ch, depth } => {
                if gable_rise.is_some() {
                    continue;
                }
                if simple {
                    f.panel(-hw, h - ch, hw, h, 0.02, c.trim);
                } else {
                    f.bevel_block(-hw, h - ch, hw, h - ch * 0.35, 0.0, depth * 0.6, c.chamfer, c.trim, true);
                    f.bevel_block(-hw, h - ch * 0.35, hw, h, 0.0, depth, c.chamfer, c.trim, true);
                }
            }
            _ if simple => {}
            Feature::Oriel { axes, from, to, depth, balcony, boxes } => {
                let (x0, x1) = span(&xs, s, face, from, axes.0, axes.1, 0.55);
                let (y0, y1) = (s.floor(from) - 0.2, s.floor(to + 1) - 0.12);
                // the box: a front with its windows in openings, sides, a
                // corbel below and a slab on top
                let mut front = std::mem::replace(&mut bay, Facade::recessed());
                front.wall(x0, y0, x1, y1, c.wall);
                front.ambient_occlusion(0, &c.ao, c.reveal);
                f.m.extend_placed(&front.m, &Place::at([0.0, 0.0, depth]));
                f.m.quad([x0, y0, 0.0], [x0, y0, depth], [x0, y1, depth], [x0, y1, 0.0], c.wall);
                f.m.quad([x1, y0, depth], [x1, y0, 0.0], [x1, y1, 0.0], [x1, y1, depth], c.wall);
                f.block(x0 - 0.1, y0 - 0.3, x1 + 0.1, y0, 0.0, depth + 0.1, c.trim, true);
                // a stepped corbel: a narrower step under the first
                let step = kit.num("house.oriel_corbel_step");
                f.block(x0 + step, y0 - 0.3 - step, x1 - step, y0 - 0.3, 0.0, depth + 0.1 - step, c.trim, false);
                f.block(x0 - 0.1, y1, x1 + 0.1, y1 + 0.2, 0.0, depth + 0.1, c.trim, true);
                // flat pilasters on the front corners
                let pw = kit.num("house.oriel_pilaster");
                for (a, b) in [(x0, x0 + pw), (x1 - pw, x1)] {
                    f.block(a, y0, b, y1, depth, depth + 0.04, c.trim, false);
                }
                for st in from + 1..=to {
                    let y = s.floor(st);
                    f.block(x0, y - 0.1, x1, y + 0.04, depth, depth + 0.05, c.trim, false);
                }
                // narrow lights in the sides
                for st in from..=to {
                    let fy = s.floor(st) + 1.0;
                    let lw = Window { w: (depth * 0.5).max(0.3), h: s.storey_h - 1.6, sill: 0.0, head: spec::Head::Plain, bars: spec::Bars::High, frame: 0.06, ledge: false, surround: 0.0 };
                    for (sx, syaw) in [(x0, -FRAC_PI_2), (x1, FRAC_PI_2)] {
                        let mut sub = Facade::new();
                        window(&mut sub, c, 0.0, fy, &lw, false);
                        f.m.extend_placed(&sub.m, &Place::at([sx, 0.0, depth / 2.0]).yaw(syaw));
                    }
                }
                if let Some(kind) = balcony {
                    facade::railing(&mut f, c, kind, x0 - 0.05, x1 + 0.05, y1 + 0.2, 0.0, depth + 0.1);
                    // flower boxes standing on the handrail
                    let n = boxes as usize;
                    if n > 0 && !c.flowers.is_empty() {
                        let cell = (x1 - x0) / n as f32;
                        for k in 0..n {
                            let mut sub = Facade::new();
                            let bx = x0 + cell * (k as f32 + 0.5);
                            // standing on the handrail: the box's middle over the rail
                            facade::flower_box(&mut sub, c, bx, y1 + 0.2 + c.rail_h + 0.06, cell * 0.7, &c.flowers, k + salt as usize);
                            f.m.extend_placed(&sub.m, &Place::at([0.0, 0.0, depth + 0.065 - 0.22]));
                        }
                    }
                }
            }
            Feature::Balcony { axes, storey, reach, railing, posts, slab } => {
                let (x0, x1) = span(&xs, s, face, storey, axes.0, axes.1, 0.45);
                let y = s.floor(storey);
                let slab = slab.unwrap_or(0.18);
                facade::balcony(&mut f, c, railing, x0, x1, y, reach, slab);
                if posts && storey + 1 < s.storeys {
                    // posts up to the slab of the balcony above
                    let top = s.floor(storey + 1) - 0.18;
                    for px in [x0 + 0.04, x1 - 0.2] {
                        f.block(px, y, px + 0.16, top, reach - 0.2, reach - 0.04, c.stone, false);
                    }
                }
            }
            Feature::FlowerBoxes { ref storeys, ref axes } => {
                let mut k = (salt % 7) as usize;
                for &st in storeys {
                    for (i, &x) in xs.iter().enumerate() {
                        if !axes.is_empty() && !axes.contains(&i) {
                            continue;
                        }
                        let Some(wi) = window_at(s, face, st, i) else { continue };
                        let mut sub = Facade::new();
                        // standing on the sill, in front of the lowest part of the pane
                        flower_box(&mut sub, c, x, s.floor(st) + wi.sill + 0.06, wi.w, &c.flowers, k);
                        f.m.extend_placed(&sub.m, &Place::at([0.0, 0.0, oriel_at(face, st, i).unwrap_or(0.0)]));
                        k += 1;
                    }
                }
            }
            Feature::Awning { from, to, reach, drop } => {
                let ya = g - 0.3;
                let (yb, z0) = (ya - drop, 0.1);
                f.m.quad([from, yb, reach], [to, yb, reach], [to, ya, z0], [from, ya, z0], c.accent);
                // the underside, seen from the street (darkened as a soffit)
                f.m.quad([from, ya, z0], [to, ya, z0], [to, yb, reach], [from, yb, reach], c.accent);
                // the valance: a straight band with scallops below, seen
                // from both sides
                let vh = kit.num("house.awning_valance");
                f.m.quad([from, yb - vh, reach], [to, yb - vh, reach], [to, yb, reach], [from, yb, reach], c.accent);
                f.m.quad([to, yb - vh, reach], [from, yb - vh, reach], [from, yb, reach], [to, yb, reach], c.accent);
                // scallops only where a width is set (0 = a straight edge)
                let sc = kit.num("house.awning_scallop");
                let n = if sc > 0.0 { ((to - from) / sc).round().max(2.0) as usize } else { 0 };
                for i in 0..n {
                    let (xa, xb) = (from + (to - from) * i as f32 / n as f32, from + (to - from) * (i as f32 + 1.0) / n as f32);
                    let (xm, yl) = ((xa + xb) / 2.0, yb - vh - vh * 0.5);
                    f.m.quad([xa, yb - vh, reach], [xm - 0.08, yl, reach], [xm + 0.08, yl, reach], [xb, yb - vh, reach], c.accent);
                }
                f.m.tri([from, yb, reach], [from, ya, z0], [from, yb, z0], c.accent);
                f.m.tri([to, yb, reach], [to, yb, z0], [to, ya, z0], c.accent);
                f.block(from, ya - 0.06, to, ya + 0.02, 0.0, 0.1, c.rail, false);
                // thin folding arms from the wall to the front bar
                let t = kit.num("house.awning_arm") / 2.0;
                for ax in [from + 0.3, to - 0.3] {
                    let (p0, p1) = ([ax, ya - 0.5, 0.05], [ax, yb - 0.04, reach - 0.05]);
                    f.m.quad([ax - t, p0[1], p0[2]], [ax + t, p0[1], p0[2]], [ax + t, p1[1], p1[2]], [ax - t, p1[1], p1[2]], c.rail);
                    f.m.quad([ax + t, p0[1], p0[2]], [ax - t, p0[1], p0[2]], [ax - t, p1[1], p1[2]], [ax + t, p1[1], p1[2]], c.rail);
                }
            }
            Feature::Sign { x, y, w: sw, h: sh, t, emblem } => sign(&mut f, c, x, y, sw, sh, t.unwrap_or(0.1), emblem),
            Feature::Cross { x, y, size } => {
                // two bars standing out of the wall, seen from both sides
                let (t, bar, z0) = (0.16, size / 3.0, 0.25);
                f.block(x - 0.04, y + size + 0.02, x + 0.04, y + size + 0.1, 0.0, z0 + size, c.rail, true);
                f.block(x - t / 2.0, y, x + t / 2.0, y + size, z0 + bar, z0 + 2.0 * bar, c.accent, true);
                f.block(x - t / 2.0, y + bar, x + t / 2.0, y + 2.0 * bar, z0, z0 + bar, c.accent, true);
                f.block(x - t / 2.0, y + bar, x + t / 2.0, y + 2.0 * bar, z0 + 2.0 * bar, z0 + size, c.accent, true);
            }
            Feature::GlassCross { x, y, size } => {
                // flat on the shop window: a light rim, the cross on it
                let (bar, z) = (size / 3.0, 0.03);
                let r = 0.06;
                for (zz, grow, col) in [(z, r, c.trim), (z + 0.012, 0.0, c.accent)] {
                    f.panel(x - bar / 2.0 - grow, y - grow, x + bar / 2.0 + grow, y + size + grow, zz, col);
                    f.panel(x - size / 2.0 - grow, y + bar - grow, x + size / 2.0 + grow, y + 2.0 * bar + grow, zz + 0.002, col);
                }
            }
            Feature::Downpipe { x } => downpipe(&mut f, c, x, h - 0.05),
            Feature::Lesenes { ref xs, from, arches } => {
                let top = h - 0.3;
                let deep = kit.num("house.lesene_depth");
                for &x in xs {
                    f.relief(x - 0.2, s.floor(from), x + 0.2, top, deep, c.wall);
                    f.course_lines(x - 0.2, s.floor(from), x + 0.2, top, deep);
                }
                if arches {
                    for pair in xs.windows(2) {
                        let (a, b) = (pair[0] + 0.2, pair[1] - 0.2);
                        for st in from..s.storeys {
                            let y = s.floor(st + 1) - 0.62;
                            facade::arch(&mut f, (a + b) / 2.0, (b - a) / 2.0, y, 0.32, 0.22, 0.08, c.detail);
                        }
                    }
                }
            }
            Feature::Anchors { ref xs, ref storeys } => {
                for &st in storeys {
                    for &x in xs {
                        let y = s.floor(st) + s.storey_h * 0.45;
                        f.relief(x - 0.035, y, x + 0.035, y + 0.4, 0.04, c.dark);
                    }
                }
            }
            Feature::Passage { x, w: pw } => roll::passage_gate(&mut f, c, x, pw),
        }
    }

    if f.recess {
        let (up, mut down) = paint;
        // a shop front in a stone surround: the ground floor wall is stone
        if let Ground::Shop(sh) = &face.ground
            && sh.surround {
                down = c.stone;
            }
        let g = if down != up { s.ground_h } else { 0.0 };
        if g > 0.0 {
            f.wall(-hw, 0.0, hw, g, down);
        }
        f.wall(-hw, g, hw, h, up);
    }
    if side != Side::Front {
        // door, sign and partner sockets belong to the main front
        f.m.sockets.clear();
        f.leaves.iter_mut().for_each(|l| l.2 = false);
    }
    if !simple {
        f.ambient_occlusion(0, &c.ao, c.reveal);
    }
    f.place_with_doors(m, yaw, at, doors);
}

/// The axis the gateway through the ground floor takes, if any.
fn passage_axis(face: &spec::Face, xs: &[f32]) -> Option<usize> {
    let p = face.features.iter().find_map(|f| match f {
        Feature::Passage { x, .. } => Some(*x),
        _ => None,
    })?;
    (0..xs.len()).min_by(|&a, &b| (xs[a] - p).abs().total_cmp(&(xs[b] - p).abs()))
}

/// An open side that is not on a street: a column of plain windows per
/// storey in the middle of the depth (gable ends of detached houses).
fn end_wall(m: &mut Mesh, s: &Spec, c: &Paint, yaw: f32, x: f32, simple: bool) {
    let mut f = Facade::new();
    let n = (s.d / 4.5).floor().max(1.0) as usize;
    let win = Window { w: 1.0, h: 1.3, sill: 0.95, head: spec::Head::Plain, bars: spec::Bars::None, frame: 0.08, ledge: true, surround: 0.0 };
    for st in 0..s.storeys {
        let fy = s.floor(st);
        for i in 0..n {
            let px = -s.d / 2.0 + s.d * (i as f32 + 0.5) / n as f32;
            window(&mut f, c, px, fy + win.sill, &win, simple);
        }
    }
    f.place(m, yaw, [x, 0.0, 0.0]);
}

// ---------------------------------------------------------------- outbuildings

/// Shed in a yard: `w` wide along its front (+Z), `d` deep, a lean-to or a
/// small gabled roof, a plank door and a window. Rear houses are ordinary
/// houses ([`house`] with a small [`Lot`]).
pub fn shed(kit: &Kit, seed: u64, w: f32, d: f32, key: u64) -> Mesh {
    let mut rng = Rng::for_object(seed, "shed", &[key]);
    let (wood, glass) = (kit.color("house.wood"), kit.color("house.glass"));
    let wall = *rng.pick(kit.colors("house.shed"));
    let roof = pick_other(&mut rng, kit.colors("house.roof"), &[wall]);
    let trim = kit.darker(wall, 1);
    let (hw, hd) = (w / 2.0, d / 2.0);
    let h = kit.num("house.shed_h") * rng.range(0.9, 1.15);
    let mut m = Mesh::new();
    let gabled = rng.chance(0.4);
    let (over, t) = (0.15, 0.1);
    let rise = if gabled { hw * 0.6 } else { d * 0.25 };
    // walls up to the roof line
    let top = |x: f32, z: f32| if gabled { h + rise * (1.0 - x.abs() / hw) } else { h + rise * (hd - z) / d };
    let corners = [[-hw, hd], [hw, hd], [hw, -hd], [-hw, -hd]];
    let center = [0.0, h / 2.0, 0.0];
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        m.convex_quad([[a[0], 0.0, a[1]], [b[0], 0.0, b[1]], [b[0], top(b[0], b[1]), b[1]], [a[0], top(a[0], a[1]), a[1]]], center, wall);
    }
    if gabled {
        for z in [hd, -hd] {
            m.convex_tri([-hw, h, z], [hw, h, z], [0.0, h + rise, z], center, wall);
        }
        for sgn in [-1.0_f32, 1.0] {
            let (e, r) = ([sgn * (hw + over), h - over * rise / hw + t], [0.0, h + rise + t]);
            m.convex_quad([[e[0], e[1], hd + over], [r[0], r[1], hd + over], [r[0], r[1], -hd - over], [e[0], e[1], -hd - over]], center, roof);
        }
    } else {
        let (y0, y1) = (h - over * 0.25 + t, h + rise + over * 0.25 + t);
        m.cuboid([-hw - over, y0 - t, hd + over - 0.01], [hw + over, y0, hd + over], roof, false);
        m.convex_quad([[-hw - over, y0, hd + over], [hw + over, y0, hd + over], [hw + over, y1, -hd - over], [-hw - over, y1, -hd - over]], center, roof);
        for sgn in [-1.0_f32, 1.0] {
            let x = sgn * (hw + over);
            m.convex_quad([[x, y0 - t, hd + over], [x, y1 - t, -hd - over], [x, y1, -hd - over], [x, y0, hd + over]], center, roof);
        }
    }
    // door with planks and a small window on the front
    let mut f = Facade::new();
    let dx = rng.range(-0.25, 0.25) * w;
    f.panel(dx - 0.45, 0.0, dx + 0.45, 1.95, 0.03, wood);
    for i in 1..3 {
        let x = dx - 0.45 + 0.3 * i as f32;
        f.panel(x - 0.015, 0.05, x + 0.015, 1.9, 0.045, trim);
    }
    f.relief(dx - 0.52, 1.95, dx + 0.52, 2.05, 0.06, trim);
    if w > 2.6 {
        let wx = if dx > 0.0 { dx - 1.2 } else { dx + 1.2 };
        f.panel(wx - 0.3, 1.1, wx + 0.3, 1.7, 0.03, glass);
        f.relief(wx - 0.36, 1.02, wx + 0.36, 1.1, 0.07, trim);
    }
    f.place(&mut m, 0.0, [0.0, 0.0, hd]);
    m
}
