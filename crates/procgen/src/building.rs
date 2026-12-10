//! Building kit: houses, houses with a shop on the ground floor and shops,
//! detached or wall to wall in a row, in the look of the Meshy models
//! (chunky low-poly, flat palette colours, brick and coloured plaster).
//!
//! A house is described by its [`Lot`] (width along the street, depth,
//! use, wealth, which sides are open) and rolled into a [`Design`] from the
//! world seed and the lot's key: storeys, roof form, colours, window style,
//! balconies, bay window, dormers, ornaments. [`build`] turns the design
//! into a mesh.
//!
//! Frame as for all models: metres, +Y up, the front faces +Z, +X is to the
//! left seen from the house, pivot bottom centre of the footprint. A side
//! that is not open is a blank party wall exactly on x = ±w/2 with nothing
//! sticking out, so houses of any width stand wall to wall.
//!
//! Doors that open: [`house_parts`] gives the body and every door leaf as
//! a part of its own (node `door_leaf`), hinged at its side.
//!
//! Sockets: `socket_door`, `socket_mailbox`, with a shop `socket_sign`,
//! `socket_partner_1` and `socket_partner_2`, per chimney `socket_smoke`.

use crate::kit::Kit;
use crate::mesh::{Mesh, Place, V3};
use crate::rng::Rng;
use crate::town::{self, Chimney};
use std::f32::consts::{FRAC_PI_2, PI};

/// What a building is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Use {
    Home,
    /// Flats above a shop.
    HomeShop,
    Shop,
}

/// Roof forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Roof {
    /// Ridge along the street, eaves to the street.
    Eaves,
    /// Gable to the street.
    Gable,
    /// Gable to the street with stepped gable walls.
    Stepped,
    /// Steep lower slopes with dormers, shallow top.
    Mansard,
    /// Hipped on all four sides; detached houses only.
    Hip,
    /// Flat with a parapet.
    Flat,
}

/// Wall material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wall {
    Plaster,
    Brick,
}

/// How windows are dressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowStyle {
    Plain,
    /// Flat cornice above the window.
    Lintel,
    /// Small triangular gable above the window.
    Pediment,
    /// Segmental arch head.
    Arch,
}

/// Balcony arrangement on the front.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Balconies {
    None,
    /// One balcony per upper storey in one column of windows.
    Column,
    /// One balcony on the first upper storey.
    Single,
    /// One wide balcony across the first upper storey.
    Wide,
    /// Railings in front of tall windows on the first upper storey.
    French,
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

    /// A house inside a row: both sides are party walls.
    /// The lot on the whole grid cells its width and depth cover (planet
    /// grid, `kit.grid`): footprints are rectangles of cells.
    pub fn on_grid(mut self, kit: &Kit) -> Self {
        (self.w, self.d) = (kit.span(kit.cells(self.w).max(2)), kit.span(kit.cells(self.d).max(2)));
        self
    }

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

/// Every choice that makes one house, rolled from seed and lot.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub lot: Lot,
    pub storeys: u8,
    pub roof: Roof,
    pub wall: Wall,
    /// Palette colours.
    pub facade: u8,
    pub party_wall: u8,
    pub trim: u8,
    pub roof_color: u8,
    pub shutter: u8,
    pub door: u8,
    pub accent: u8,
    pub rail: u8,
    /// Height of the ground floor and of every upper storey.
    pub ground_h: f32,
    pub storey_h: f32,
    /// Rise per metre of the main slopes.
    pub pitch: f32,
    /// Window columns on the front, and which one holds the door.
    pub bays: usize,
    pub door_bay: usize,
    pub passage_bay: Option<usize>,
    pub windows: WindowStyle,
    pub shutters: bool,
    pub flower_boxes: bool,
    pub muntins: bool,
    /// Bands between the storeys.
    pub courses: bool,
    /// Tooth frieze under the eaves cornice.
    pub dentils: bool,
    /// Corner blocks at the ends of the front.
    pub quoins: bool,
    /// Flat strips at the ends of the front.
    pub pilasters: bool,
    /// Panels under the windows.
    pub aprons: bool,
    pub balconies: Balconies,
    pub balcony_bay: usize,
    pub solid_balcony: bool,
    /// Bay window: column and how many upper storeys it spans.
    pub oriel: Option<(usize, u8)>,
    pub dormers: usize,
    pub chimneys: usize,
    pub awning: bool,
    pub door_canopy: bool,
    /// Party walls rise above the roof.
    pub fire_parapet: bool,
    pub skylights: usize,
    /// Balconies on the side to the yard, and their window column.
    pub rear_balconies: Balconies,
    pub rear_bay: usize,
    /// The house for the far view: windows are flat panes ([`Design::simplified`]).
    pub simple: bool,
}

fn wealth_key(w: u8) -> &'static str {
    ["poor", "mid", "rich"][usize::from(w.min(2))]
}

pub(crate) fn weighted(rng: &mut Rng, weights: &[f32]) -> usize {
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
pub(crate) fn pick_other(rng: &mut Rng, set: &[u8], not: &[u8]) -> u8 {
    let start = rng.below(set.len());
    (0..set.len()).map(|i| set[(start + i) % set.len()]).find(|c| !not.contains(c)).unwrap_or(set[start])
}

impl Design {
    pub fn roll(kit: &Kit, seed: u64, lot: &Lot) -> Design {
        let mut rng = Rng::for_object(seed, "house", &[lot.key]);
        let wk = wealth_key(lot.wealth);
        let p = |name: &str| kit.num(&format!("house.p_{name}.{wk}"));
        let detached = lot.detached();

        let storeys = lot.storeys.unwrap_or_else(|| match lot.usage {
            Use::Shop => 1 + weighted(&mut rng, &[3.0, 2.0]) as u8,
            Use::HomeShop => 2 + weighted(&mut rng, &[1.5, 3.0, 2.5, 0.6]) as u8,
            Use::Home if detached => 1 + weighted(&mut rng, [&[2.0, 3.0, 0.4], &[1.0, 4.0, 1.0], &[0.3, 4.0, 2.0]][usize::from(lot.wealth.min(2))]) as u8,
            Use::Home => 2 + weighted(&mut rng, &[2.0, 4.0, 3.0, 0.6]) as u8,
        });
        let storeys = storeys.clamp(1, 6);

        let wall = if rng.chance(kit.num("house.brick_share")) { Wall::Brick } else { Wall::Plaster };
        let facade = match wall {
            Wall::Brick => *rng.pick(kit.colors("house.brick")),
            Wall::Plaster => *rng.pick(kit.colors("house.plaster")),
        };
        let trim = pick_other(&mut rng, kit.colors("house.trim"), &[facade]);
        let roof_color = pick_other(&mut rng, kit.colors("house.roof"), &[facade]);
        let shutter = pick_other(&mut rng, kit.colors("house.shutter"), &[facade, trim]);
        let door = pick_other(&mut rng, kit.colors("house.door"), &[facade]);
        let accent = pick_other(&mut rng, kit.colors("house.accent"), &[facade]);
        let rail = *rng.pick(kit.colors("house.rail"));
        let party_wall = if rng.chance(0.5) { facade } else { pick_other(&mut rng, kit.colors("house.party_wall"), &[]) };

        // Roof weights: eaves, gable, stepped, mansard, hip, flat.
        let brick = wall == Wall::Brick;
        // Detached family homes have a pitched roof with gables as a rule
        // (Keith, 08.12.2026): flat roofs there are rare.
        let mut rw = match (detached, lot.usage) {
            (true, Use::Home) => [4.5, 4.0, 0.2, 0.3, 1.2, 0.15],
            (true, _) => [3.0, 3.0, 0.3, 0.8, 2.0, 0.8],
            (false, _) => [5.0, 1.6, 0.4, 1.6, 0.0, 0.7],
        };
        if brick {
            rw[2] *= 3.0;
        }
        if lot.wealth == 0 {
            rw[3] = 0.0;
        }
        if lot.usage == Use::Shop && storeys == 1 {
            rw[5] += 4.0;
            rw[3] = 0.0;
        }
        // A gable to the street needs a narrow front.
        if lot.w > kit.num("house.gable_max_w") {
            rw[1] = 0.0;
            rw[2] = 0.0;
        }
        if storeys >= 5 {
            rw[1] = 0.0;
            rw[2] = 0.0;
        }
        let roof = [Roof::Eaves, Roof::Gable, Roof::Stepped, Roof::Mansard, Roof::Hip, Roof::Flat][weighted(&mut rng, &rw)];

        let shop = lot.usage != Use::Home;
        let ground_h = if shop { kit.num("house.shop_h") } else { kit.num("house.ground_h") };
        let storey_h = kit.num("house.storey_h") * rng.range(0.95, 1.08);
        let pitch = rng.range(kit.num("house.pitch_min"), kit.num("house.pitch_max"));

        let bay_w = rng.range(kit.num("house.bay_min"), kit.num("house.bay_max"));
        let bays = (((lot.w - 0.8) / bay_w).floor() as usize).max(1);
        let door_bay = match bays {
            1 => 0,
            _ if rng.chance(0.65) => (bays - 1) * rng.below(2),
            _ => rng.below(bays),
        };
        let passage_bay = (lot.passage && bays >= 2).then(|| if door_bay == 0 { bays - 1 } else { 0 });

        let windows = match (wall, lot.wealth) {
            (Wall::Brick, 0) => [WindowStyle::Plain, WindowStyle::Lintel][weighted(&mut rng, &[2.0, 3.0])],
            (Wall::Brick, _) => [WindowStyle::Lintel, WindowStyle::Arch, WindowStyle::Plain][weighted(&mut rng, &[3.0, 3.0, 1.0])],
            (Wall::Plaster, 0) => [WindowStyle::Plain, WindowStyle::Lintel][weighted(&mut rng, &[4.0, 1.0])],
            (Wall::Plaster, 1) => [WindowStyle::Plain, WindowStyle::Lintel, WindowStyle::Arch, WindowStyle::Pediment][weighted(&mut rng, &[3.0, 3.0, 1.5, 1.0])],
            (Wall::Plaster, _) => [WindowStyle::Lintel, WindowStyle::Arch, WindowStyle::Pediment][weighted(&mut rng, &[2.0, 2.0, 3.0])],
        };

        let upper = storeys.saturating_sub(1);
        let balconies = if upper == 0 {
            Balconies::None
        } else {
            let pb = p("balcony");
            let mut bw = [1.0 - pb, pb * 0.3, pb * 0.3, pb * 0.15, pb * 0.25];
            if bays < 2 {
                bw[3] = 0.0;
            }
            [Balconies::None, Balconies::Column, Balconies::Single, Balconies::Wide, Balconies::French][weighted(&mut rng, &bw)]
        };
        let balcony_bay = if bays % 2 == 1 && rng.chance(0.6) { bays / 2 } else { rng.below(bays) };
        let oriel = (upper >= 1 && bays >= 2 && rng.chance(p("oriel")))
            .then(|| {
                let free: Vec<usize> = (0..bays).filter(|&b| balconies == Balconies::None || balconies == Balconies::French || b != balcony_bay).collect();
                (!free.is_empty() && balconies != Balconies::Wide).then(|| (*rng.pick(&free), 1 + rng.below(usize::from(upper)) as u8))
            })
            .flatten();

        let dormers = match roof {
            Roof::Mansard => bays,
            Roof::Eaves if rng.chance(p("dormer")) => 1 + rng.below(bays.min(3)),
            _ => 0,
        };
        let chimneys = match roof {
            Roof::Flat => 0,
            _ => weighted(&mut rng, &[1.0, 3.0, 1.5]),
        };
        let quoins = rng.chance(p("quoins"));
        let mut design = Design {
            lot: *lot,
            storeys,
            roof,
            wall,
            facade,
            party_wall,
            trim,
            roof_color,
            shutter,
            door,
            accent,
            rail,
            ground_h,
            storey_h,
            pitch,
            bays,
            door_bay,
            passage_bay,
            windows,
            shutters: rng.chance(p("shutters")) && lot.w / bays as f32 > 2.3,
            flower_boxes: rng.chance(p("flower_boxes")),
            muntins: rng.chance(0.7),
            courses: rng.chance(p("courses")),
            dentils: rng.chance(p("dentils")),
            quoins,
            pilasters: !quoins && rng.chance(p("pilasters")),
            aprons: rng.chance(p("aprons")),
            balconies,
            balcony_bay,
            solid_balcony: rng.chance(0.3),
            oriel,
            dormers,
            chimneys,
            awning: shop && rng.chance(kit.num("house.p_awning")),
            door_canopy: rng.chance(p("canopy")),
            fire_parapet: rng.chance(kit.num("house.p_fire_parapet")),
            skylights: weighted(&mut rng, &[3.0, 2.0, 1.0]),
            rear_balconies: Balconies::None,
            rear_bay: 0,
            simple: false,
        };
        if upper > 0 {
            let pr = kit.num("house.p_rear_balcony");
            let wide = if bays >= 2 { pr * 0.25 } else { 0.0 };
            design.rear_balconies = [Balconies::None, Balconies::Column, Balconies::Single, Balconies::Wide][weighted(&mut rng, &[1.0 - pr, pr * 0.5, pr * 0.25, wide])];
            design.rear_bay = rng.below(bays);
        }
        design
    }

    /// Height of the walls up to the eaves.
    /// The same house for the far view: same body, roof, colours and
    /// window rhythm, without the dressing nobody sees from afar (frames,
    /// sills, shutters, flower boxes, balconies, friezes, skylights). A
    /// fraction of the triangles of the full house.
    pub fn simplified(&self) -> Design {
        Design {
            simple: true,
            windows: WindowStyle::Plain,
            shutters: false,
            flower_boxes: false,
            muntins: false,
            courses: false,
            dentils: false,
            quoins: false,
            pilasters: false,
            aprons: false,
            balconies: Balconies::None,
            rear_balconies: Balconies::None,
            awning: false,
            door_canopy: false,
            skylights: 0,
            ..self.clone()
        }
    }

    pub fn wall_height(&self) -> f32 {
        self.ground_h + f32::from(self.storeys - 1) * self.storey_h + 0.3
    }

    /// Centre (x) and clear width of the gateway through the ground floor,
    /// if the house has one; the yard lane runs through it.
    pub fn passage_opening(&self) -> Option<(f32, f32)> {
        let (x, bw) = self.bay(self.passage_bay?);
        Some((x, 2.0 * passage_half_width(bw)))
    }

    /// Floor level of storey `s` (0 is the ground floor).
    fn floor(&self, s: u8) -> f32 {
        if s == 0 { 0.0 } else { self.ground_h + f32::from(s - 1) * self.storey_h }
    }

    /// Centre and width of window column `i` on the front.
    fn bay(&self, i: usize) -> (f32, f32) {
        let margin = 0.4;
        let step = (self.lot.w - 2.0 * margin) / self.bays as f32;
        (-self.lot.w / 2.0 + margin + (i as f32 + 0.5) * step, step)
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

/// A house as the view needs it for moving parts: the body (node
/// `body`) and one `door_leaf` per door.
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

// ---------------------------------------------------------------- facade frame

/// Parts of one wall in its own frame: x along the wall, y up, the wall
/// surface at z = 0 and +z pointing out of the house.
pub(crate) struct Facade {
    pub(crate) m: Mesh,
    /// Door leaves: mesh in the leaf frame, hinge on the wall, main door.
    leaves: Vec<(Mesh, V3, bool)>,
}

impl Facade {
    pub(crate) fn new() -> Self {
        Self { m: Mesh::new(), leaves: Vec::new() }
    }

    /// A door leaf `w` by `h` hinged at (`x`, `y`): a thin slab in `color`
    /// with inset panels (`insets`: bottom and top, colour) on its face.
    fn leaf(&mut self, x: f32, y: f32, w: f32, h: f32, color: u8, insets: &[(f32, f32, u8)], main: bool) {
        let mut m = Mesh::new();
        m.cuboid([0.0, 0.0, -0.02], [w, h, 0.03], color, false);
        for &(a, b, col) in insets {
            m.quad([0.14, a, 0.045], [w - 0.14, a, 0.045], [w - 0.14, b, 0.045], [0.14, b, 0.045], col);
        }
        self.leaves.push((m, [x, y, 0.0], main));
    }

    /// Flat panel at depth `z`.
    pub(crate) fn panel(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, z: f32, color: u8) {
        self.m.quad([x0, y0, z], [x1, y0, z], [x1, y1, z], [x0, y1, z], color);
    }

    /// Box standing out of the wall from `z0` to `z1`: front, top and both
    /// sides, the underside only on request.
    pub(crate) fn block(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, z0: f32, z1: f32, color: u8, bottom: bool) {
        self.panel(x0, y0, x1, y1, z1, color);
        self.m.quad([x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0], color);
        self.m.quad([x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0], color);
        self.m.quad([x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1], color);
        if bottom {
            self.m.quad([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1], color);
        }
    }

    /// Box standing `depth` out of the wall.
    pub(crate) fn relief(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, depth: f32, color: u8) {
        self.block(x0, y0, x1, y1, 0.0, depth, color, false);
    }

    /// Flat polygon (convex, counter-clockwise seen from outside) at depth `z`.
    fn poly(&mut self, pts: &[[f32; 2]], z: f32, color: u8) {
        for i in 1..pts.len().saturating_sub(1) {
            self.m.tri([pts[0][0], pts[0][1], z], [pts[i][0], pts[i][1], z], [pts[i + 1][0], pts[i + 1][1], z], color);
        }
    }

    pub(crate) fn place(self, into: &mut Mesh, yaw: f32, at: V3) {
        self.place_with_doors(into, yaw, at, &mut Vec::new());
    }

    /// As `place`; door leaves go to `doors` instead of into the mesh.
    fn place_with_doors(self, into: &mut Mesh, yaw: f32, at: V3, doors: &mut Vec<DoorLeaf>) {
        let wall = Place::at(at).yaw(yaw);
        into.extend_placed(&self.m, &wall);
        for (mesh, hinge, main) in self.leaves {
            doors.push(DoorLeaf { mesh, hinge: wall.apply(hinge), yaw, open_yaw: FRAC_PI_2 * 0.95, main });
        }
    }
}

/// Colour roles shared by all parts of one house.
struct Paint {
    glass: u8,
    frame: u8,
    plinth: u8,
    wood: u8,
    leaf: u8,
    step: u8,
    dark: u8,
    coping: u8,
    metal: u8,
}

impl Paint {
    fn new(kit: &Kit) -> Self {
        Self {
            glass: kit.color("house.glass"),
            frame: kit.color("house.frame"),
            plinth: kit.color("house.plinth"),
            wood: kit.color("house.wood"),
            leaf: kit.color("house.leaf"),
            step: kit.color("house.step"),
            dark: kit.color("house.dark"),
            coping: kit.color("roof.coping"),
            metal: kit.color("house.gutter"),
        }
    }
}

struct WindowOpts {
    style: WindowStyle,
    shutters: bool,
    flower_box: Option<u8>,
    muntins: bool,
    /// Full dressing (front) or glass and sill only.
    dressed: bool,
}

/// A window with its bottom edge at `y0`.
fn window(f: &mut Facade, d: &Design, c: &Paint, x: f32, y0: f32, ww: f32, wh: f32, o: &WindowOpts) {
    let (x0, x1, y1) = (x - ww / 2.0, x + ww / 2.0, y0 + wh);
    if d.simple {
        f.panel(x0, y0, x1, y1, 0.03, c.glass);
        return;
    }
    if !o.dressed {
        f.panel(x0, y0, x1, y1, 0.03, c.glass);
        f.relief(x0 - 0.06, y0 - 0.1, x1 + 0.06, y0, 0.08, d.trim);
        return;
    }
    let fr = 0.1;
    let depth = 0.08;
    // Brick fronts keep the brick around the window: a light frame only.
    let surround = if d.wall == Wall::Brick { c.frame } else { d.trim };
    f.panel(x0, y0, x1, y1, 0.02, c.glass);
    // jambs: front and the face towards the glass
    for (xa, xb) in [(x0 - fr, x0), (x1, x1 + fr)] {
        f.panel(xa, y0, xb, y1, depth, surround);
    }
    f.m.quad([x0, y0, depth], [x0, y0, 0.02], [x0, y1, 0.02], [x0, y1, depth], surround);
    f.m.quad([x1, y0, 0.02], [x1, y0, depth], [x1, y1, depth], [x1, y1, 0.02], surround);
    f.relief(x0 - fr - 0.06, y0 - 0.12, x1 + fr + 0.06, y0, 0.14, d.trim);
    match o.style {
        WindowStyle::Plain => f.relief(x0 - fr, y1, x1 + fr, y1 + fr, depth, surround),
        WindowStyle::Lintel => {
            f.relief(x0 - fr, y1, x1 + fr, y1 + 0.16, depth, d.trim);
            f.relief(x0 - fr - 0.08, y1 + 0.16, x1 + fr + 0.08, y1 + 0.26, 0.14, d.trim);
        }
        WindowStyle::Pediment => {
            f.relief(x0 - fr - 0.06, y1, x1 + fr + 0.06, y1 + 0.12, 0.12, d.trim);
            let (a, b, top) = (x0 - fr - 0.06, x1 + fr + 0.06, y1 + 0.12 + ww * 0.28);
            f.poly(&[[a, y1 + 0.12], [b, y1 + 0.12], [x, top]], 0.12, d.trim);
            f.m.quad([a, y1 + 0.12, 0.12], [x, top, 0.12], [x, top, 0.0], [a, y1 + 0.12, 0.0], d.trim);
            f.m.quad([x, top, 0.12], [b, y1 + 0.12, 0.12], [b, y1 + 0.12, 0.0], [x, top, 0.0], d.trim);
        }
        WindowStyle::Arch => {
            let rise = ww * 0.22;
            let (ia, ib) = (x0 + ww * 0.25, x1 - ww * 0.25);
            f.poly(&[[x0, y1], [x1, y1], [ib, y1 + rise], [ia, y1 + rise]], 0.02, c.glass);
            let (oa, ob, oy) = (x0 - fr, x1 + fr, y1 + rise + fr);
            // the arch as three flat stones around the glass
            f.poly(&[[oa, y1], [x0, y1], [ia, y1 + rise], [ia - fr * 0.4, oy]], depth, surround);
            f.poly(&[[x1, y1], [ob, y1], [ib + fr * 0.4, oy], [ib, y1 + rise]], depth, surround);
            f.poly(&[[ia, y1 + rise], [ib, y1 + rise], [ib + fr * 0.4, oy], [ia - fr * 0.4, oy]], depth, surround);
            f.m.quad([ia - fr * 0.4, oy, depth], [ib + fr * 0.4, oy, depth], [ib + fr * 0.4, oy, 0.0], [ia - fr * 0.4, oy, 0.0], surround);
            f.m.quad([oa, y1, depth], [ia - fr * 0.4, oy, depth], [ia - fr * 0.4, oy, 0.0], [oa, y1, 0.0], surround);
            f.m.quad([ib + fr * 0.4, oy, depth], [ob, y1, depth], [ob, y1, 0.0], [ib + fr * 0.4, oy, 0.0], surround);
            // keystone
            f.relief(x - 0.09, y1 + rise - 0.02, x + 0.09, oy + 0.06, 0.12, d.trim);
        }
    }
    if o.muntins {
        f.panel(x - 0.03, y0, x + 0.03, y1, 0.06, c.frame);
        f.panel(x0, y0 + wh * 0.62, x1, y0 + wh * 0.62 + 0.06, 0.06, c.frame);
    }
    if o.shutters {
        let sw = ww * 0.48;
        // folded back against the wall: the face and the top edge
        for (xa, xb) in [(x0 - fr - sw, x0 - fr - 0.02), (x1 + fr + 0.02, x1 + fr + sw)] {
            f.panel(xa, y0, xb, y1, 0.05, d.shutter);
            f.m.quad([xa, y1, 0.05], [xb, y1, 0.05], [xb, y1, 0.0], [xa, y1, 0.0], d.shutter);
        }
    }
    if let Some(flower) = o.flower_box {
        f.block(x0 - 0.05, y0 - 0.02, x1 + 0.05, y0 + 0.2, 0.14, 0.4, c.wood, false);
        f.block(x0, y0 + 0.2, x1, y0 + 0.32, 0.17, 0.37, c.leaf, false);
        let n = (ww / 0.4).round().max(2.0) as usize;
        for i in 0..n {
            let fx = x0 + ww * (i as f32 + 0.5) / n as f32;
            // a blossom: its top and the side to the street
            f.panel(fx - 0.07, y0 + 0.32, fx + 0.07, y0 + 0.4, 0.34, flower);
            f.m.quad([fx - 0.07, y0 + 0.4, 0.34], [fx + 0.07, y0 + 0.4, 0.34], [fx + 0.07, y0 + 0.4, 0.2], [fx - 0.07, y0 + 0.4, 0.2], flower);
        }
    }
}

/// Balcony: slab on two brackets with a railing; floor at `y`.
fn balcony(f: &mut Facade, d: &Design, x0: f32, x1: f32, y: f32, reach: f32) {
    f.block(x0, y - 0.16, x1, y, 0.0, reach, d.trim, true);
    for bx in [x0 + 0.25, x1 - 0.25] {
        let (a, b) = (bx - 0.08, bx + 0.08);
        let (top, low, out) = (y - 0.16, y - 0.6, reach * 0.8);
        f.m.quad([a, low, 0.0], [b, low, 0.0], [b, top, out], [a, top, out], d.trim);
        f.m.tri([a, low, 0.0], [a, top, out], [a, top, 0.0], d.trim);
        f.m.tri([b, low, 0.0], [b, top, 0.0], [b, top, out], d.trim);
    }
    let h = 1.0;
    let (ri, ro) = (reach - 0.07, reach);
    if d.solid_balcony {
        // a walled balcony in the trim colour, so it stands out from the wall
        f.block(x0, y, x1, y + h - 0.08, ri, ro, d.trim, false);
        f.block(x0, y, x0 + 0.07, y + h - 0.08, 0.0, ri, d.trim, false);
        f.block(x1 - 0.07, y, x1, y + h - 0.08, 0.0, ri, d.trim, false);
        f.block(x0 - 0.03, y + h - 0.08, x1 + 0.03, y + h, ri - 0.03, ro + 0.03, d.accent, false);
        return;
    }
    // top rail on three sides
    f.block(x0, y + h - 0.06, x1, y + h, ri, ro, d.rail, true);
    f.block(x0, y + h - 0.06, x0 + 0.06, y + h, 0.0, ri, d.rail, true);
    f.block(x1 - 0.06, y + h - 0.06, x1, y + h, 0.0, ri, d.rail, true);
    // bars: flat, seen from both sides
    let n = ((x1 - x0) / 0.3).round().max(2.0) as usize;
    for i in 0..=n {
        let bx = x0 + 0.03 + (x1 - x0 - 0.06) * i as f32 / n as f32;
        let (a, b, z) = (bx - 0.025, bx + 0.025, reach - 0.035);
        f.m.quad([a, y, z], [b, y, z], [b, y + h, z], [a, y + h, z], d.rail);
        f.m.quad([b, y, z], [a, y, z], [a, y + h, z], [b, y + h, z], d.rail);
    }
    for sx in [x0 + 0.03, x1 - 0.03] {
        for k in 1..=2 {
            let z = ri * k as f32 / 3.0;
            f.m.quad([sx, y, z - 0.025], [sx, y, z + 0.025], [sx, y + h, z + 0.025], [sx, y + h, z - 0.025], d.rail);
            f.m.quad([sx, y, z + 0.025], [sx, y, z - 0.025], [sx, y + h, z - 0.025], [sx, y + h, z + 0.025], d.rail);
        }
    }
}

/// Railing right in front of a tall window.
fn french_railing(f: &mut Facade, d: &Design, x0: f32, x1: f32, y: f32) {
    let z = 0.16;
    f.block(x0, y + 0.94, x1, y + 1.0, 0.0, z, d.rail, false);
    f.block(x0, y + 0.08, x1, y + 0.13, 0.0, z, d.rail, false);
    let n = ((x1 - x0) / 0.22).round().max(2.0) as usize;
    for i in 0..=n {
        let bx = x0 + 0.02 + (x1 - x0 - 0.04) * i as f32 / n as f32;
        f.panel(bx - 0.02, y + 0.13, bx + 0.02, y + 0.94, z - 0.02, d.rail);
    }
}

/// Bay window with slanted sides over `span` storeys from floor level `y0`.
fn oriel(f: &mut Facade, d: &Design, c: &Paint, x: f32, bw: f32, y0: f32, span: u8) {
    let (hw, fw, out) = (bw * 0.46, bw * 0.3, 0.6);
    let y1 = y0 + f32::from(span) * d.storey_h - 0.1;
    let (y0, a, b, fa, fb) = (y0 - 0.1, x - hw, x + hw, x - fw, x + fw);
    // corbel
    f.poly(&[[fa + 0.1, y0 - 0.5], [fb - 0.1, y0 - 0.5], [fb, y0], [fa, y0]], out * 0.6, d.trim);
    f.m.quad([a + 0.1, y0 - 0.5, 0.0], [fa + 0.1, y0 - 0.5, out * 0.6], [fa, y0, out], [a, y0, 0.0], d.trim);
    f.m.quad([fb - 0.1, y0 - 0.5, out * 0.6], [b - 0.1, y0 - 0.5, 0.0], [b, y0, 0.0], [fb, y0, out], d.trim);
    f.m.quad([fa + 0.1, y0 - 0.5, out * 0.6], [fb - 0.1, y0 - 0.5, out * 0.6], [fb, y0, out], [fa, y0, out], d.trim);
    // body
    f.panel(fa, y0, fb, y1, out, d.facade);
    f.m.quad([a, y0, 0.0], [fa, y0, out], [fa, y1, out], [a, y1, 0.0], d.facade);
    f.m.quad([fb, y0, out], [b, y0, 0.0], [b, y1, 0.0], [fb, y1, out], d.facade);
    // roof
    let top = y1 + 0.45;
    f.m.quad([fa, y1, out], [fb, y1, out], [fb - 0.1, top, 0.0], [fa + 0.1, top, 0.0], d.roof_color);
    f.m.tri([a, y1, 0.0], [fa, y1, out], [fa + 0.1, top, 0.0], d.roof_color);
    f.m.tri([fb, y1, out], [b, y1, 0.0], [fb - 0.1, top, 0.0], d.roof_color);
    f.block(a - 0.04, y1 - 0.08, b + 0.04, y1, 0.0, 0.04, d.trim, false);
    f.block(fa - 0.04, y1 - 0.08, fb + 0.04, y1, 0.0, out + 0.04, d.trim, false);
    for s in 0..span {
        let fy = y0 + 0.1 + f32::from(s) * d.storey_h;
        let (wy0, wy1) = (fy + 0.8, fy + d.storey_h - 0.55);
        f.panel(fa + 0.12, wy0, fb - 0.12, wy1, out + 0.02, c.glass);
        f.block(fa, wy0 - 0.1, fb, wy0, out, out + 0.06, d.trim, false);
        f.panel(x - 0.03, wy0, x + 0.03, wy1, out + 0.04, c.frame);
        // slanted side lights
        for (p, q) in [([a, 0.0], [fa, out]), ([fb, out], [b, 0.0])] {
            let at = |t: f32, y: f32| -> V3 {
                let n = [(q[1] - p[1]), -(q[0] - p[0])];
                let l = n[0].hypot(n[1]);
                [p[0] + (q[0] - p[0]) * t + n[0] / l * 0.02, y, p[1] + (q[1] - p[1]) * t + n[1] / l * 0.02]
            };
            f.m.quad(at(0.2, wy0), at(0.8, wy0), at(0.8, wy1), at(0.2, wy1), c.glass);
        }
    }
}

/// House door with surround; returns the height of its head.
fn door(f: &mut Facade, d: &Design, c: &Paint, x: f32, rich: bool) -> f32 {
    let (dw, dh) = (1.1, 2.15);
    let lift: f32 = if d.lot.wealth == 0 { 0.16 } else { 0.32 };
    let (x0, x1, y0) = (x - dw / 2.0, x + dw / 2.0, lift);
    // steps
    let steps = (lift / 0.16).round() as usize;
    for s in 0..steps {
        let out = 0.3 * (steps - s) as f32;
        f.block(x0 - 0.2, 0.0, x1 + 0.2, 0.16 * (s + 1) as f32, 0.0, out + 0.06, c.step, false);
    }
    // the opening, the leaf with two panels and a light above it
    f.panel(x0, y0, x1, y0 + dh, 0.005, c.dark);
    f.leaf(x0, y0, dw, dh, d.door, &[(0.2, 0.95, c.dark), (1.15, dh - 0.2, c.dark)], true);
    f.panel(x0, y0 + dh + 0.06, x1, y0 + dh + 0.5, 0.03, c.glass);
    f.relief(x0, y0 + dh, x1, y0 + dh + 0.06, 0.08, d.trim);
    let head = y0 + dh + 0.5;
    for (xa, xb) in [(x0 - 0.16, x0), (x1, x1 + 0.16)] {
        f.relief(xa, y0, xb, head, if rich { 0.14 } else { 0.08 }, d.trim);
    }
    f.relief(x0 - 0.22, head, x1 + 0.22, head + 0.16, 0.16, d.trim);
    if d.door_canopy {
        if rich {
            let (a, b, top) = (x0 - 0.22, x1 + 0.22, head + 0.16 + dw * 0.32);
            f.poly(&[[a, head + 0.16], [b, head + 0.16], [x, top]], 0.16, d.trim);
            f.m.quad([a, head + 0.16, 0.16], [x, top, 0.16], [x, top, 0.0], [a, head + 0.16, 0.0], d.trim);
            f.m.quad([x, top, 0.16], [b, head + 0.16, 0.16], [b, head + 0.16, 0.0], [x, top, 0.0], d.trim);
        } else {
            // small roof on brackets
            let (a, b, y) = (x0 - 0.3, x1 + 0.3, head + 0.2);
            f.m.quad([a, y, 0.7], [b, y, 0.7], [b, y + 0.3, 0.0], [a, y + 0.3, 0.0], d.roof_color);
            f.m.tri([a, y, 0.7], [a, y + 0.3, 0.0], [a, y, 0.0], d.roof_color);
            f.m.tri([b, y, 0.7], [b, y, 0.0], [b, y + 0.3, 0.0], d.roof_color);
            f.block(a, y - 0.06, b, y, 0.0, 0.7, c.wood, true);
        }
    }
    head
}

/// Gateway to the yard.
fn passage_half_width(bay_w: f32) -> f32 {
    (bay_w * 0.45).min(1.6)
}

fn passage(f: &mut Facade, d: &Design, c: &Paint, x: f32, bw: f32) {
    let hw = passage_half_width(bw);
    let (x0, x1, h) = (x - hw, x + hw, 2.6);
    f.poly(&[[x0, 0.0], [x1, 0.0], [x1, h], [x1 - hw * 0.35, h + 0.4], [x0 + hw * 0.35, h + 0.4], [x0, h]], 0.02, c.dark);
    for (xa, xb) in [(x0 - 0.2, x0), (x1, x1 + 0.2)] {
        f.relief(xa, 0.0, xb, h, 0.1, d.trim);
    }
    f.relief(x0 + hw * 0.35 - 0.1, h + 0.4, x1 - hw * 0.35 + 0.1, h + 0.6, 0.1, d.trim);
    f.m.quad([x0 - 0.2, h, 0.1], [x0, h, 0.1], [x0 + hw * 0.35, h + 0.4, 0.1], [x0 + hw * 0.35 - 0.1, h + 0.6, 0.1], d.trim);
    f.m.quad([x1, h, 0.1], [x1 + 0.2, h, 0.1], [x1 - hw * 0.35 + 0.1, h + 0.6, 0.1], [x1 - hw * 0.35, h + 0.4, 0.1], d.trim);
    f.relief(x - 0.12, h + 0.36, x + 0.12, h + 0.7, 0.14, d.trim);
}

/// Shop front across the bays `from..to` of the ground floor.
fn shop_front(f: &mut Facade, kit: &Kit, d: &Design, c: &Paint, x0: f32, x1: f32, door_x: f32, main_door: bool, rng: &mut Rng) {
    let g = d.ground_h;
    let (fascia0, fascia1) = (g - 0.85, g - 0.2);
    // sign band with a cornice above it
    f.relief(x0, fascia0, x1, fascia1, 0.14, d.accent);
    f.relief(x0 - 0.05, fascia1, x1 + 0.05, g, 0.22, d.trim);
    f.m.socket("socket_sign", [(x0 + x1) / 2.0, (fascia0 + fascia1) / 2.0, 0.14], [0.0, 0.0, 1.0]);
    // pilasters
    let pw = 0.32;
    for (i, xa) in [x0, x1 - pw].into_iter().enumerate() {
        f.relief(xa, 0.0, xa + pw, fascia0, 0.12, d.trim);
        f.relief(xa - 0.03, 0.0, xa + pw + 0.03, 0.35, 0.16, c.plinth);
        f.m.socket(&format!("socket_partner_{}", i + 1), [xa + pw / 2.0, 1.9, 0.12], [0.0, 0.0, 1.0]);
    }
    let (a, b) = (x0 + pw, x1 - pw);
    let dw = 1.1_f32.min((b - a) * 0.5);
    let dx = door_x.clamp(a + dw / 2.0, b - dw / 2.0);
    let head = fascia0 - 0.12;
    // door: glass in a coloured frame, a step in front
    f.block(dx - dw / 2.0 - 0.1, 0.0, dx + dw / 2.0 + 0.1, 0.1, 0.0, 0.35, c.step, false);
    f.panel(dx - dw / 2.0, 0.1, dx + dw / 2.0, head, 0.005, c.dark);
    f.leaf(dx - dw / 2.0, 0.1, dw, head - 0.1, d.door, &[(0.25, 2.0, c.glass), (2.12, head - 0.2, c.glass)], main_door);
    // display windows on both sides of the door
    let riser = kit.num("house.shop_riser");
    for (wa, wb) in [(a, dx - dw / 2.0), (dx + dw / 2.0, b)] {
        if wb - wa < 0.5 {
            if wb > wa {
                f.relief(wa, 0.0, wb, head, 0.08, d.trim);
            }
            continue;
        }
        f.relief(wa, 0.0, wb, riser, 0.1, d.door);
        f.panel(wa + 0.08, riser, wb - 0.08, head, 0.03, c.glass);
        f.relief(wa, riser, wa + 0.08, head, 0.08, c.frame);
        f.relief(wb - 0.08, riser, wb, head, 0.08, c.frame);
        let n = ((wb - wa) / 1.6).round().max(1.0) as usize;
        for i in 1..n {
            let mx = wa + (wb - wa) * i as f32 / n as f32;
            f.relief(mx - 0.04, riser, mx + 0.04, head, 0.08, c.frame);
        }
    }
    f.relief(a, head, b, fascia0, 0.08, c.frame);
    if d.awning {
        let (reach, drop) = (kit.num("house.awning_reach") * rng.range(0.85, 1.15), kit.num("house.awning_drop"));
        let (ya, yb, za) = (fascia0 + 0.05, fascia0 + 0.05 - drop, 0.14);
        let striped = rng.chance(0.7);
        let n = ((b - a) / 0.5).round().max(2.0) as usize;
        for i in 0..n {
            let (sa, sb) = (a + (b - a) * i as f32 / n as f32, a + (b - a) * (i + 1) as f32 / n as f32);
            let col = if striped && i % 2 == 1 { c.frame } else { d.accent };
            f.m.quad([sa, yb, reach], [sb, yb, reach], [sb, ya, za], [sa, ya, za], col);
            f.m.quad([sa, yb - 0.18, reach], [sb, yb - 0.18, reach], [sb, yb, reach], [sa, yb, reach], col);
        }
        f.m.tri([a, yb, reach], [a, ya, za], [a, yb, za], d.accent);
        f.m.tri([b, yb, reach], [b, yb, za], [b, ya, za], d.accent);
    }
}

// ---------------------------------------------------------------- roofs

/// A roof with a ridge: the cross-section `profile` (a across, height)
/// from the +a eave to the -a eave, drawn along b.
struct RidgeRoof {
    /// The ridge runs along X (a is Z) or along Z (a is X).
    along_x: bool,
    /// Inner profile on the wall line, +a first.
    profile: Vec<[f32; 2]>,
    /// Half length along the ridge.
    half_b: f32,
    /// Overhang past the +a and -a walls and past the +b and -b walls.
    over_a: [f32; 2],
    over_b: [f32; 2],
    thick: f32,
}

impl RidgeRoof {
    fn at(&self, a: f32, y: f32, b: f32) -> V3 {
        if self.along_x { [b, y, a] } else { [a, y, b] }
    }

    /// Height of the roof skin above `a`.
    fn y(&self, a: f32) -> f32 {
        let p = &self.profile;
        let a = a.clamp(p[p.len() - 1][0], p[0][0]);
        for s in p.windows(2) {
            if a <= s[0][0] && a >= s[1][0] {
                let t = if (s[0][0] - s[1][0]).abs() < 1e-6 { 0.0 } else { (s[0][0] - a) / (s[0][0] - s[1][0]) };
                return s[0][1] + (s[1][1] - s[0][1]) * t + self.thick;
            }
        }
        p[0][1] + self.thick
    }

    fn top(&self) -> f32 {
        self.profile.iter().map(|p| p[1]).fold(f32::MIN, f32::max) + self.thick
    }

    /// The profile pushed out to the eaves.
    fn outer(&self) -> Vec<[f32; 2]> {
        let mut p = self.profile.clone();
        let n = p.len();
        let slope0 = (p[1][1] - p[0][1]) / (p[0][0] - p[1][0]).max(1e-3);
        p[0] = [p[0][0] + self.over_a[0], p[0][1] - self.over_a[0] * slope0];
        let slope1 = (p[n - 2][1] - p[n - 1][1]) / (p[n - 2][0] - p[n - 1][0]).max(1e-3);
        p[n - 1] = [p[n - 1][0] - self.over_a[1], p[n - 1][1] - self.over_a[1] * slope1];
        p
    }

    /// Skin, eave boards and verges in `color`; the wall below each end of
    /// the ridge in `ends` (+b, -b).
    fn build(&self, m: &mut Mesh, color: u8, ridge: u8, ends: [u8; 2]) {
        let outer = self.outer();
        let (b0, b1) = (-self.half_b - self.over_b[1], self.half_b + self.over_b[0]);
        let base = self.profile[0][1];
        let center = [0.0, base - 1.0, 0.0];
        let t = self.thick;
        for s in outer.windows(2) {
            let q = [self.at(s[0][0], s[0][1] + t, b0), self.at(s[0][0], s[0][1] + t, b1), self.at(s[1][0], s[1][1] + t, b1), self.at(s[1][0], s[1][1] + t, b0)];
            m.convex_quad(q, center, color);
            for b in [b0, b1] {
                m.convex_quad([self.at(s[0][0], s[0][1], b), self.at(s[1][0], s[1][1], b), self.at(s[1][0], s[1][1] + t, b), self.at(s[0][0], s[0][1] + t, b)], center, color);
            }
        }
        for e in [outer[0], outer[outer.len() - 1]] {
            m.convex_quad([self.at(e[0], e[1], b0), self.at(e[0], e[1], b1), self.at(e[0], e[1] + t, b1), self.at(e[0], e[1] + t, b0)], center, color);
        }
        // ridge cap
        let peak = self.top();
        for q in outer.iter().filter(|q| q[1] + t >= peak - 1e-3) {
            let (c0, c1) = (self.at(q[0] - 0.14, peak - 0.06, b0 - 0.02), self.at(q[0] + 0.14, peak + 0.09, b1 + 0.02));
            let (lo, hi) = ([c0[0].min(c1[0]), c0[1], c0[2].min(c1[2])], [c0[0].max(c1[0]), c1[1], c0[2].max(c1[2])]);
            m.cuboid(lo, hi, ridge, false);
        }
        for (b, col) in [(self.half_b, ends[0]), (-self.half_b, ends[1])] {
            let p = &self.profile;
            for i in 1..p.len() - 1 {
                m.convex_tri(self.at(p[0][0], p[0][1], b), self.at(p[i][0], p[i][1], b), self.at(p[i + 1][0], p[i + 1][1], b), center, col);
            }
        }
    }

    /// Party wall rising above the skin along the end at `side` (+1 or -1
    /// along b), inside the footprint.
    fn parapet(&self, m: &mut Mesh, side: f32, wall: u8, coping: u8) {
        let (w, rise) = (0.25, 0.3);
        let (bo, bi) = (side * self.half_b, side * (self.half_b - w));
        let t = self.thick;
        for s in self.profile.windows(2) {
            let mid = self.at((s[0][0] + s[1][0]) / 2.0, (s[0][1] + s[1][1]) / 2.0, (bo + bi) / 2.0);
            let (y0, y1) = (s[0][1], s[1][1]);
            let (ha, hb) = (y0 + t + rise, y1 + t + rise);
            m.convex_quad([self.at(s[0][0], ha, bo), self.at(s[1][0], hb, bo), self.at(s[1][0], hb, bi), self.at(s[0][0], ha, bi)], [mid[0], mid[1] - 1.0, mid[2]], coping);
            for b in [bo, bi] {
                m.convex_quad([self.at(s[0][0], y0, b), self.at(s[1][0], y1, b), self.at(s[1][0], hb, b), self.at(s[0][0], ha, b)], mid, wall);
            }
        }
        for e in [self.profile[0], self.profile[self.profile.len() - 1]] {
            let mid = self.at(0.0, e[1], (bo + bi) / 2.0);
            m.convex_quad([self.at(e[0], e[1], bo), self.at(e[0], e[1], bi), self.at(e[0], e[1] + t + rise, bi), self.at(e[0], e[1] + t + rise, bo)], mid, wall);
        }
    }
}

/// Dormer in its own frame: the front at z = 0 facing +z, base at y = 0,
/// running `len` back into the roof.
fn dormer(d: &Design, c: &Paint, w: f32, h: f32, len: f32, gabled: bool) -> Mesh {
    let mut f = Facade::new();
    let hw = w / 2.0;
    let cheek = if d.roof == Roof::Mansard { d.roof_color } else { d.facade };
    f.panel(-hw, -0.3, hw, h, 0.0, d.trim);
    f.m.quad([-hw, -0.3, -len], [-hw, -0.3, 0.0], [-hw, h, 0.0], [-hw, h, -len], cheek);
    f.m.quad([hw, -0.3, 0.0], [hw, -0.3, -len], [hw, h, -len], [hw, h, 0.0], cheek);
    f.panel(-hw + 0.14, 0.12, hw - 0.14, h - 0.12, 0.03, c.glass);
    f.panel(-0.03, 0.12, 0.03, h - 0.12, 0.05, c.frame);
    let o = 0.12;
    if gabled {
        let top = h + w * 0.35;
        f.poly(&[[-hw, h], [hw, h], [0.0, top]], 0.0, d.trim);
        f.m.quad([-hw - o, h - 0.05, o], [0.0, top + 0.05, o], [0.0, top + 0.05, -len], [-hw - o, h - 0.05, -len], d.roof_color);
        f.m.quad([0.0, top + 0.05, o], [hw + o, h - 0.05, o], [hw + o, h - 0.05, -len], [0.0, top + 0.05, -len], d.roof_color);
    } else {
        f.block(-hw - o, h, hw + o, h + 0.1, -len, o, d.roof_color, false);
    }
    f.m
}

fn chimney_kind(d: &Design) -> Chimney {
    if d.wall == Wall::Brick { Chimney::Brick } else { Chimney::Plaster }
}

// ---------------------------------------------------------------- the house

/// Builds the mesh of a rolled design. `seed` only feeds small details
/// (flower colours, chimney shapes).
pub fn build(kit: &Kit, seed: u64, d: &Design) -> Mesh {
    build_parts(kit, seed, d).merged()
}

/// As [`build`], with the door leaves as separate parts.
pub fn build_parts(kit: &Kit, seed: u64, d: &Design) -> House {
    let mut m = Mesh::new();
    let mut doors = Vec::new();
    let c = Paint::new(kit);
    let mut rng = Rng::for_object(seed, "house_detail", &[d.lot.key]);
    let (w, dp) = (d.lot.w, d.lot.d);
    let (hw, hd) = (w / 2.0, dp / 2.0);
    let h = d.wall_height();
    let side = |open: bool| if open { d.facade } else { d.party_wall };
    let (left, right) = (side(d.lot.open_left), side(d.lot.open_right));

    // walls
    m.quad([-hw, 0.0, hd], [hw, 0.0, hd], [hw, h, hd], [-hw, h, hd], d.facade);
    m.quad([hw, 0.0, -hd], [-hw, 0.0, -hd], [-hw, h, -hd], [hw, h, -hd], d.facade);
    m.quad([hw, 0.0, hd], [hw, 0.0, -hd], [hw, h, -hd], [hw, h, hd], left);
    m.quad([-hw, 0.0, -hd], [-hw, 0.0, hd], [-hw, h, hd], [-hw, h, -hd], right);

    let ridge_along_x = matches!(d.roof, Roof::Eaves | Roof::Mansard);
    let flat_eaves = matches!(d.roof, Roof::Hip | Roof::Flat);
    let main = Face { w, bays: d.bays, door_bay: Some(d.door_bay), passage_bay: d.passage_bay, under_eaves: ridge_along_x || flat_eaves, primary: true, garden: false, yaw: 0.0, at: [0.0, 0.0, hd] };
    street_face(kit, &mut m, &mut doors, d, &c, &main, h, &mut rng);
    // the side to the yard: back door opposite the front door
    let rear = Face { w, bays: d.bays, door_bay: Some(d.bays - 1 - d.door_bay), passage_bay: d.passage_bay.map(|p| d.bays - 1 - p), under_eaves: main.under_eaves, primary: false, garden: true, yaw: PI, at: [0.0, 0.0, -hd] };
    street_face(kit, &mut m, &mut doors, d, &c, &rear, h, &mut rng);
    // the same rhythm of windows on a second front
    let side_bays = (((dp - 0.8) / main.bay(0).1).round() as usize).max(1);
    for (open, street, yaw, x) in [(d.lot.open_left, d.lot.street_left, FRAC_PI_2, hw), (d.lot.open_right, d.lot.street_right, -FRAC_PI_2, -hw)] {
        if open && street {
            let face = Face { w: dp, bays: side_bays, door_bay: None, passage_bay: None, under_eaves: !ridge_along_x || flat_eaves, primary: false, garden: false, yaw, at: [x, 0.0, 0.0] };
            street_face(kit, &mut m, &mut doors, d, &c, &face, h, &mut rng);
        } else if open {
            side_wall(&mut m, d, &c, h, yaw, x);
        }
    }
    roof(kit, seed, &mut m, d, &c, h, &mut rng);
    m.socket("socket_mailbox", [-hw + 0.45, 0.0, hd + 0.35], [0.0, 0.0, 1.0]);
    // Nothing sticks out past a party wall.
    let (lo, hi) = (if d.lot.open_right { f32::MIN } else { -hw }, if d.lot.open_left { f32::MAX } else { hw });
    for p in &mut m.positions {
        p[0] = p[0].clamp(lo, hi);
    }
    House { body: m, doors }
}

/// One street side of a house: its width, window columns and where it stands.
struct Face {
    w: f32,
    bays: usize,
    door_bay: Option<usize>,
    passage_bay: Option<usize>,
    /// The roof's eaves run along this wall (a cornice sits below them).
    under_eaves: bool,
    /// The main front, with the door, the sign and the bay window.
    primary: bool,
    /// The side to the yard: no shop, its own balconies, a back door.
    garden: bool,
    yaw: f32,
    at: V3,
}

impl Face {
    fn bay(&self, i: usize) -> (f32, f32) {
        let margin = 0.4;
        let step = (self.w - 2.0 * margin) / self.bays as f32;
        (-self.w / 2.0 + margin + (i as f32 + 0.5) * step, step)
    }
}

/// A wall on a street: the front, or the second front of a corner house.
fn street_face(kit: &Kit, m: &mut Mesh, doors: &mut Vec<DoorLeaf>, d: &Design, c: &Paint, face: &Face, h: f32, rng: &mut Rng) {
    let mut f = Facade::new();
    let hw = face.w / 2.0;
    let shop = d.lot.usage != Use::Home && !face.garden;
    // The garden side keeps to its own balconies and plainer windows.
    let balconies = if face.garden { d.rear_balconies } else { d.balconies };
    let balcony_bay = if face.garden { d.rear_bay } else { d.balcony_bay } % face.bays;
    let style = match (face.garden, d.windows) {
        (true, _) => WindowStyle::Plain,
        (false, w) => w,
    };
    let muntins = d.muntins && !face.garden;
    let rich = d.lot.wealth == 2 && !face.garden;
    let plinth = kit.num("house.plinth_h");
    let (ww, wh) = (kit.num("house.window_w"), kit.num("house.window_h"));
    let flower = d.flower_boxes.then(|| *rng.pick(kit.colors("house.flowers")));

    // ground floor
    let (door_x, door_w) = face.door_bay.map_or((0.0, 0.0), |b| face.bay(b));
    if d.simple {
        // far view: one pane for a shop, else a door panel and panes
        if shop {
            f.panel(-hw + 0.4, 0.5, hw - 0.4, d.ground_h - 0.9, 0.03, c.glass);
            f.panel(-hw, d.ground_h - 0.7, hw, d.ground_h - 0.15, 0.04, d.accent);
        } else {
            f.panel(-hw, 0.0, hw, plinth, 0.03, c.plinth);
            for b in 0..face.bays {
                let (x, bw) = face.bay(b);
                if face.door_bay == Some(b) {
                    f.panel(x - 0.5, 0.0, x + 0.5, 2.1, 0.03, d.door);
                } else if face.passage_bay == Some(b) {
                    passage(&mut f, d, c, x, bw);
                } else {
                    window(&mut f, d, c, x, plinth + 0.65, ww.min(bw - 0.5), wh, &plain_window());
                }
            }
        }
        f.m.socket("socket_door", [door_x, 0.0, 0.0], [0.0, 0.0, 1.0]);
    } else if shop {
        // flats above get their own door at the end of the front
        let own_door = d.lot.usage == Use::HomeShop && face.bays >= 2 && face.door_bay.is_some();
        let (sx0, sx1) = if !own_door {
            (-hw, hw)
        } else if face.door_bay == Some(0) {
            (-hw + door_w + 0.4, hw)
        } else {
            (-hw, hw - door_w - 0.4)
        };
        let shop_door = if own_door { (sx0 + sx1) / 2.0 + rng.range(-0.3, 0.3) * (sx1 - sx0) } else { door_x };
        shop_front(&mut f, kit, d, c, sx0, sx1, shop_door, !own_door, rng);
        if own_door {
            let x = if face.door_bay == Some(0) { -hw + (door_w + 0.4) / 2.0 } else { hw - (door_w + 0.4) / 2.0 };
            door(&mut f, d, c, x, false);
            f.m.socket("socket_door", [x, 0.0, 0.0], [0.0, 0.0, 1.0]);
        } else {
            f.m.socket("socket_door", [shop_door.clamp(sx0 + 0.9, sx1 - 0.9), 0.0, 0.0], [0.0, 0.0, 1.0]);
        }
    } else {
        f.relief(-hw, 0.0, hw, plinth, 0.06, c.plinth);
        for b in 0..face.bays {
            let (x, bw) = face.bay(b);
            if face.door_bay == Some(b) {
                door(&mut f, d, c, x, rich);
                f.m.socket("socket_door", [x, 0.0, 0.0], [0.0, 0.0, 1.0]);
            } else if face.passage_bay == Some(b) {
                passage(&mut f, d, c, x, bw);
            } else {
                let o = WindowOpts { style, shutters: d.shutters && !face.garden, flower_box: flower, muntins, dressed: true };
                window(&mut f, d, c, x, plinth + 0.65, ww.min(bw - 0.5), wh, &o);
            }
        }
    }

    // upper storeys
    let wide = balconies == Balconies::Wide;
    for s in 1..d.storeys {
        let fy = d.floor(s);
        let top_floor = s + 1 == d.storeys;
        for b in 0..face.bays {
            let (x, bw) = face.bay(b);
            let in_oriel = !d.simple && face.primary && d.oriel.is_some_and(|(ob, span)| ob == b && s <= span);
            if in_oriel {
                continue;
            }
            let has_balcony = match balconies {
                Balconies::Column => b == balcony_bay,
                Balconies::Single => b == balcony_bay && s == 1,
                Balconies::Wide => s == 1,
                _ => false,
            };
            let french = balconies == Balconies::French && s == 1;
            let w_here = ww.min(bw - 0.5);
            let o = WindowOpts {
                style: if top_floor && style == WindowStyle::Pediment { WindowStyle::Lintel } else { style },
                shutters: d.shutters && !has_balcony && !face.garden,
                flower_box: if has_balcony || french { None } else { flower.filter(|_| rng.chance(if face.garden { 0.35 } else { 0.7 })) },
                muntins,
                dressed: true,
            };
            if has_balcony || french {
                // a glazed door down to the floor
                window(&mut f, d, c, x, fy + 0.12, w_here, d.storey_h - 0.75, &o);
                if french {
                    french_railing(&mut f, d, x - w_here / 2.0 - 0.1, x + w_here / 2.0 + 0.1, fy + 0.12);
                } else if !wide {
                    let half = (bw * 0.5 - 0.08).max(w_here / 2.0 + 0.25);
                    balcony(&mut f, d, x - half, x + half, fy + 0.1, kit.num("house.balcony_reach"));
                }
            } else {
                let sill = fy + kit.num("house.sill_h");
                if d.aprons && !face.garden {
                    f.relief(x - w_here / 2.0, fy + 0.22, x + w_here / 2.0, sill - 0.16, 0.04, d.trim);
                }
                window(&mut f, d, c, x, sill, w_here, wh.min(d.storey_h - kit.num("house.sill_h") - 0.55), &o);
            }
        }
        if wide && s == 1 {
            let (xa, _) = face.bay(0);
            let (xb, bw) = face.bay(face.bays - 1);
            balcony(&mut f, d, xa - bw * 0.4, xb + bw * 0.4, fy + 0.1, kit.num("house.balcony_reach"));
        }
        if d.courses || (shop && s == 1) {
            if !(shop && s == 1) {
                f.relief(-hw, fy - 0.08, hw, fy + 0.08, 0.07, d.trim);
            }
        } else if d.wall == Wall::Brick && !d.simple {
            // a soldier course in the darker brick
            f.relief(-hw, fy - 0.06, hw, fy + 0.06, 0.03, kit.darker(d.facade, 1));
        }
    }
    if let Some((b, span)) = d.oriel.filter(|_| face.primary && !d.simple) {
        let (x, bw) = face.bay(b);
        oriel(&mut f, d, c, x, bw, d.floor(1), span.min(d.storeys - 1));
    }

    // cornice under the eaves
    let gable_front = !face.under_eaves;
    if d.simple {
        f.panel(-hw, h - 0.24, hw, h, 0.03, d.trim);
    } else if !gable_front {
        f.relief(-hw, h - 0.24, hw, h, 0.12, d.trim);
        if d.dentils && !face.garden {
            let n = (face.w / 0.45).floor().max(2.0) as usize;
            for i in 0..n {
                let x = -hw + face.w * (i as f32 + 0.5) / n as f32;
                f.panel(x - 0.09, h - 0.4, x + 0.09, h - 0.24, 0.09, d.trim);
                f.m.quad([x - 0.09, h - 0.4, 0.0], [x - 0.09, h - 0.4, 0.09], [x - 0.09, h - 0.24, 0.09], [x - 0.09, h - 0.24, 0.0], d.trim);
                f.m.quad([x + 0.09, h - 0.4, 0.09], [x + 0.09, h - 0.4, 0.0], [x + 0.09, h - 0.24, 0.0], [x + 0.09, h - 0.24, 0.09], d.trim);
            }
        }
    } else if d.courses {
        f.relief(-hw, h - 0.08, hw, h + 0.08, 0.07, d.trim);
    }

    // the ends of the front
    let from = if shop { d.ground_h } else { plinth };
    if d.quoins && !face.garden {
        let (bh, gap) = (0.5, 0.22);
        let n = ((h - 0.3 - from) / (bh + gap)).floor() as usize;
        for i in 0..n {
            let y = from + 0.1 + i as f32 * (bh + gap);
            let bw = if i % 2 == 0 { 0.5 } else { 0.32 };
            for sgn in [-1.0_f32, 1.0] {
                let (xa, xb) = if sgn < 0.0 { (-hw, -hw + bw) } else { (hw - bw, hw) };
                f.panel(xa, y, xb, y + bh, 0.05, d.trim);
                f.m.quad([xa, y + bh, 0.05], [xb, y + bh, 0.05], [xb, y + bh, 0.0], [xa, y + bh, 0.0], d.trim);
                let xi = if sgn < 0.0 { xb } else { xa };
                let q = [[xi, y, 0.0], [xi, y, 0.05], [xi, y + bh, 0.05], [xi, y + bh, 0.0]];
                if sgn < 0.0 { f.m.quad(q[1], q[0], q[3], q[2], d.trim) } else { f.m.quad(q[0], q[1], q[2], q[3], d.trim) }
            }
        }
    } else if d.pilasters && !face.garden {
        for (xa, xb) in [(-hw, -hw + 0.3), (hw - 0.3, hw)] {
            f.relief(xa, from, xb, h - 0.24, 0.05, d.trim);
        }
    }
    // downpipe from the eaves
    if !d.simple && (face.primary || face.garden) && !gable_front && d.roof != Roof::Flat && face.w > 5.0 {
        let x = if face.door_bay == Some(0) { hw - 0.12 } else { -hw + 0.12 };
        f.block(x - 0.05, 0.0, x + 0.05, h - 0.1, 0.0, 0.16, c.metal, false);
    }
    if !face.primary {
        // door, sign and partner sockets belong to the main front
        f.m.sockets.clear();
        f.leaves.iter_mut().for_each(|l| l.2 = false);
    }
    f.place_with_doors(m, face.yaw, face.at, doors);
}

fn plain_window() -> WindowOpts {
    WindowOpts { style: WindowStyle::Plain, shutters: false, flower_box: None, muntins: false, dressed: false }
}

fn side_wall(m: &mut Mesh, d: &Design, c: &Paint, h: f32, yaw: f32, x: f32) {
    let mut f = Facade::new();
    let n = (d.lot.d / 4.0).floor().max(1.0) as usize;
    for s in 0..d.storeys {
        let fy = d.floor(s);
        for i in 0..n {
            let px = -d.lot.d / 2.0 + d.lot.d * (i as f32 + 0.5) / n as f32;
            window(&mut f, d, c, px, fy + 1.0, 1.1, 1.3, &plain_window());
        }
        if s > 0 && d.courses {
            f.relief(-d.lot.d / 2.0, fy - 0.08, d.lot.d / 2.0, fy + 0.08, 0.07, d.trim);
        }
    }
    if d.roof == Roof::Hip || d.roof == Roof::Flat {
        f.relief(-d.lot.d / 2.0, h - 0.24, d.lot.d / 2.0, h, 0.12, d.trim);
    }
    f.place(m, yaw, [x, 0.0, 0.0]);
}

fn roof(kit: &Kit, seed: u64, m: &mut Mesh, d: &Design, c: &Paint, h: f32, rng: &mut Rng) {
    let (w, dp) = (d.lot.w, d.lot.d);
    let (hw, hd) = (w / 2.0, dp / 2.0);
    let over = kit.num("house.roof_overhang");
    let thick = kit.num("house.roof_thickness");
    let max_h = kit.num("house.roof_max_h");
    let open = |o: bool| if o { over } else { 0.0 };
    match d.roof {
        Roof::Flat => {
            m.quad([-hw, h, -hd], [-hw, h, hd], [hw, h, hd], [hw, h, -hd], kit.color("house.flat_roof"));
            if !d.simple {
                m.extend_placed(&town::flat_roof(kit, seed, w, dp, d.facade, d.lot.key), &Place::at([0.0, h, 0.0]));
            }
        }
        Roof::Hip => {
            let (a, b) = (hw + over, hd + over);
            let run = a.min(b);
            let rise = (run * d.pitch).min(max_h);
            let (rx, rz) = ((a - run).max(0.0), (b - run).max(0.0));
            let (y0, y1) = (h, h + rise);
            let center = [0.0, h - 1.0, 0.0];
            let col = d.roof_color;
            m.convex_quad([[-a, y0, b], [a, y0, b], [rx, y1, rz], [-rx, y1, rz]], center, col);
            m.convex_quad([[a, y0, -b], [-a, y0, -b], [-rx, y1, -rz], [rx, y1, -rz]], center, col);
            m.convex_quad([[a, y0, b], [a, y0, -b], [rx, y1, -rz], [rx, y1, rz]], center, col);
            m.convex_quad([[-a, y0, -b], [-a, y0, b], [-rx, y1, rz], [-rx, y1, -rz]], center, col);
            // eave boards
            for (p, q) in [([-a, b], [a, b]), ([a, b], [a, -b]), ([a, -b], [-a, -b]), ([-a, -b], [-a, b])] {
                m.convex_quad([[p[0], y0 - thick, p[1]], [q[0], y0 - thick, q[1]], [q[0], y0, q[1]], [p[0], y0, p[1]]], center, col);
            }
            if d.chimneys > 0 && !d.simple {
                let ch = town::chimney(kit, seed, chimney_kind(d), 1.3, d.lot.key);
                m.extend_placed(&ch, &Place::at([rx * rng.range(-0.6, 0.6), y1 - 0.6, rz * rng.range(-0.6, 0.6)]));
            }
        }
        Roof::Eaves | Roof::Mansard => {
            let profile = if d.roof == Roof::Mansard {
                let (inset, lift) = (kit.num("house.mansard_inset"), kit.num("house.mansard_h"));
                let top = ((hd - inset) * 0.35).min(1.6);
                vec![[hd, h], [hd - inset, h + lift], [0.0, h + lift + top], [-hd + inset, h + lift], [-hd, h]]
            } else {
                vec![[hd, h], [0.0, h + (hd * d.pitch).min(max_h)], [-hd, h]]
            };
            let r = RidgeRoof { along_x: true, profile, half_b: hw, over_a: [over, over], over_b: [open(d.lot.open_left), open(d.lot.open_right)], thick };
            let ends = [if d.lot.open_left { d.facade } else { d.party_wall }, if d.lot.open_right { d.facade } else { d.party_wall }];
            r.build(m, d.roof_color, kit.darker(d.roof_color, 1), ends);
            if d.fire_parapet {
                for (open, sgn) in [(d.lot.open_left, 1.0), (d.lot.open_right, -1.0)] {
                    if !open {
                        r.parapet(m, sgn, d.party_wall, c.coping);
                    }
                }
            }
            // dormers above the window columns, front and sometimes back
            let (dw, dh) = (kit.num("house.dormer_w"), kit.num("house.dormer_h"));
            let gabled = rng.chance(0.6);
            let inset = if d.roof == Roof::Mansard { 0.25 } else { kit.num("house.dormer_inset") };
            let za = hd - inset;
            let base = r.y(za);
            let len = (0..40).map(|i| i as f32 * 0.15).find(|l| r.y(za - l) >= base + dh).unwrap_or(za).max(0.4);
            if base + dh < r.top() + 0.3 && !d.simple {
                let mesh = dormer(d, c, dw.min(w / d.bays as f32 - 0.5), dh, len, gabled);
                let picks: Vec<usize> = if d.dormers >= d.bays {
                    (0..d.bays).collect()
                } else {
                    let start = (d.bays - d.dormers) / 2;
                    (start..start + d.dormers).collect()
                };
                for b in picks {
                    let (x, _) = d.bay(b);
                    m.extend_placed(&mesh, &Place::at([x, base, za]));
                    if d.roof == Roof::Mansard {
                        m.extend_placed(&mesh, &Place::at([-x, base, -za]).yaw(PI));
                    }
                }
            }
            // skylights on the back slope
            if d.roof == Roof::Eaves {
                for i in 0..d.skylights {
                    let x = -hw + w * (i as f32 + 1.0) / (d.skylights as f32 + 1.0);
                    let (z0, z1) = (-hd * 0.62, -hd * 0.38);
                    let (y0, y1) = (r.y(-z0) + 0.05, r.y(-z1) + 0.05);
                    m.quad([x - 0.4, y0, z0], [x - 0.4, y1, z1], [x + 0.4, y1, z1], [x + 0.4, y0, z0], c.glass);
                }
            }
            for i in 0..if d.simple { 0 } else { d.chimneys } {
                let sgn = if i == 0 { 1.0 } else { -1.0 };
                let x = sgn * (hw - rng.range(0.6, 1.2)).max(0.0);
                let z = rng.range(0.5, 1.0) * if rng.chance(0.5) { 1.0 } else { -1.0 };
                let base = r.y(z.abs()) - 0.5;
                let ch = town::chimney(kit, seed, chimney_kind(d), r.top() + rng.range(0.4, 0.8) - base, d.lot.key.wrapping_add(i as u64));
                m.extend_placed(&ch, &Place::at([x, base, z]));
            }
        }
        Roof::Gable | Roof::Stepped => {
            let rise = (hw * d.pitch.max(0.8)).min(max_h + 1.0);
            let stepped = d.roof == Roof::Stepped;
            let ob = if stepped { 0.0 } else { over };
            let r = RidgeRoof { along_x: false, profile: vec![[hw, h], [0.0, h + rise], [-hw, h]], half_b: hd, over_a: [open(d.lot.open_left), open(d.lot.open_right)], over_b: [ob, ob], thick };
            r.build(m, d.roof_color, kit.darker(d.roof_color, 1), [d.facade, d.facade]);
            // the gable: a window, and steps if the roof calls for them
            for (yaw, z) in [(0.0, hd), (PI, -hd)] {
                let mut f = Facade::new();
                let wy = h + rise * 0.18;
                if rise > 2.2 {
                    let o = WindowOpts { style: if d.windows == WindowStyle::Arch { WindowStyle::Arch } else { WindowStyle::Plain }, shutters: false, flower_box: None, muntins: d.muntins, dressed: yaw == 0.0 };
                    window(&mut f, d, c, 0.0, wy, 0.9, (rise * 0.3).min(1.3), &o);
                }
                if yaw == 0.0 && rise > 3.2 {
                    let y = h + rise * 0.72;
                    f.poly(&[[0.0, y - 0.22], [0.22, y], [0.0, y + 0.22], [-0.22, y]], 0.04, d.trim);
                }
                if stepped {
                    let n = 4;
                    let sw = hw / (n as f32 + 0.6);
                    for k in 0..n {
                        let top = h + rise * ((k as f32 + 1.0) * sw / hw) + 0.45;
                        for sgn in [-1.0_f32, 1.0] {
                            let (xa, xb) = (sgn * (hw - k as f32 * sw), sgn * (hw - (k as f32 + 1.0) * sw));
                            let (x0, x1) = (xa.min(xb), xa.max(xb));
                            f.block(x0, h - 0.1, x1, top, -0.3, 0.0, d.facade, false);
                            f.block(x0 - 0.03, top, x1 + 0.03, top + 0.1, -0.33, 0.05, d.trim, false);
                        }
                    }
                    let cw = hw - n as f32 * sw;
                    f.block(-cw, h, cw, h + rise + 0.75, -0.3, 0.0, d.facade, false);
                    f.block(-cw - 0.03, h + rise + 0.75, cw + 0.03, h + rise + 0.85, -0.33, 0.05, d.trim, false);
                }
                f.place(m, yaw, [0.0, 0.0, z]);
            }
            for i in 0..if d.simple { 0 } else { d.chimneys } {
                let sgn = if i == 0 { 1.0 } else { -1.0 };
                let x = sgn * rng.range(0.6, 1.1).min(hw * 0.6);
                let z = rng.range(-hd * 0.6, hd * 0.6);
                let base = r.y(x.abs()) - 0.5;
                let ch = town::chimney(kit, seed, chimney_kind(d), r.top() + rng.range(0.4, 0.8) - base, d.lot.key.wrapping_add(i as u64));
                m.extend_placed(&ch, &Place::at([x, base, z]));
            }
        }
    }
}

// ---------------------------------------------------------------- outbuildings

/// Shed in a yard: `w` wide along its front (+Z), `d` deep, a lean-to or a
/// small gabled roof, a plank door and a window. Rear houses are ordinary
/// houses ([`house`] with a small [`Lot`]).
pub fn shed(kit: &Kit, seed: u64, w: f32, d: f32, key: u64) -> Mesh {
    let mut rng = Rng::for_object(seed, "shed", &[key]);
    let c = Paint::new(kit);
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
    f.panel(dx - 0.45, 0.0, dx + 0.45, 1.95, 0.03, c.wood);
    for i in 1..3 {
        let x = dx - 0.45 + 0.3 * i as f32;
        f.panel(x - 0.015, 0.05, x + 0.015, 1.9, 0.045, trim);
    }
    f.relief(dx - 0.52, 1.95, dx + 0.52, 2.05, 0.06, trim);
    if w > 2.6 {
        let wx = if dx > 0.0 { dx - 1.2 } else { dx + 1.2 };
        f.panel(wx - 0.3, 1.1, wx + 0.3, 1.7, 0.03, c.glass);
        f.relief(wx - 0.36, 1.02, wx + 0.36, 1.1, 0.07, trim);
    }
    f.place(&mut m, 0.0, [0.0, 0.0, hd]);
    m
}
