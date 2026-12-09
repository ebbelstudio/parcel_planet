//! Modular house kit: a house is a list of module placements on a fixed
//! grid (`kit.grid` wide, `kit.storey_h` per storey, `kit.shop_h` for a
//! ground floor with a trade in it). The modules themselves come from Meshy
//! (templates `bld_kit_*` in `assets/pipeline/models/`); until a module is
//! delivered, [`placeholder`] stands in with the same size, pivot and colour
//! roles, so plans, tests and pictures do not wait for the models.
//!
//! Module frame: x along the wall from -width/2 to +width/2, y up from the
//! floor of its storey, the wall surface at z = 0, +z out of the house.
//! Side edges are flat, so neighbours join without a gap.
//!
//! Sockets of an assembled house: `socket_door` and `socket_mailbox` at the
//! house door, `socket_sign` above a shop, kiosk or workshop. Door leaves are
//! parts of their own ([`assemble_parts`]), so the view can swing them open.

use crate::building::{weighted, DoorLeaf, Facade, House};
use crate::kit::Kit;
use crate::mesh::{Mesh, Place, V3};
use crate::rng::Rng;
use std::f32::consts::{FRAC_PI_2, PI};

/// What the ground floor of a house holds (`ground_use` of `city.plots`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GroundUse {
    Home,
    Shop,
    Kiosk,
    Workshop,
}

/// The modules of the kit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Module {
    /// Blank wall, one storey high. Built by code.
    Wall,
    /// Fascia between a home module and the ceiling of a tall ground floor.
    /// Built by code.
    Band,
    WindowPlain,
    WindowShutters,
    Oriel,
    DoorA,
    DoorB,
    ShopWindow,
    ShopDoor,
    KioskWindow,
    /// Two grid cells wide.
    WorkshopGate,
    /// Hangs in front of a window module.
    BalconyIron,
    /// Strip under the eaves.
    Cornice,
    /// Sits on the roof slope.
    Dormer,
}

impl Module {
    pub const ALL: [Module; 14] = [
        Module::Wall,
        Module::Band,
        Module::WindowPlain,
        Module::WindowShutters,
        Module::Oriel,
        Module::DoorA,
        Module::DoorB,
        Module::ShopWindow,
        Module::ShopDoor,
        Module::KioskWindow,
        Module::WorkshopGate,
        Module::BalconyIron,
        Module::Cornice,
        Module::Dormer,
    ];

    /// Template id in `assets/pipeline/models/`; `None` for parts built by code.
    pub fn template(self) -> Option<&'static str> {
        Some(match self {
            Module::Wall | Module::Band => return None,
            Module::WindowPlain => "bld_kit_window_plain",
            Module::WindowShutters => "bld_kit_window_shutters",
            Module::Oriel => "bld_kit_oriel",
            Module::DoorA => "bld_kit_door_a",
            Module::DoorB => "bld_kit_door_b",
            Module::ShopWindow => "bld_kit_shop_window",
            Module::ShopDoor => "bld_kit_shop_door",
            Module::KioskWindow => "bld_kit_kiosk_window",
            Module::WorkshopGate => "bld_kit_workshop_gate",
            Module::BalconyIron => "bld_kit_balcony_iron",
            Module::Cornice => "bld_kit_cornice",
            Module::Dormer => "bld_kit_dormer",
        })
    }

    /// Width in grid cells.
    pub fn cells(self) -> usize {
        if self == Module::WorkshopGate {
            2
        } else {
            1
        }
    }

    /// Height in metres.
    pub fn height(self, kit: &Kit) -> f32 {
        let (storey, shop) = (kit.num("kit.storey_h"), kit.num("kit.shop_h"));
        match self {
            Module::ShopWindow | Module::ShopDoor | Module::KioskWindow | Module::WorkshopGate => shop,
            Module::Band => shop - storey,
            Module::BalconyIron => kit.num("kit.balcony_h"),
            Module::Cornice => kit.num("kit.cornice_h"),
            Module::Dormer => kit.num("kit.dormer_h"),
            _ => storey,
        }
    }

    /// Wall modules fill their grid cell; the others are laid over them.
    pub fn is_wall(self) -> bool {
        !matches!(self, Module::BalconyIron | Module::Cornice | Module::Dormer)
    }

    /// Triangle budget of the finished module (Keith, 08.12.2026: 1,500 per
    /// wall module, rounded shapes tear below that; overlays and dormers 1,200, they tear at 400). The
    /// placeholders stay far below it and serve as the distant level of detail.
    pub fn budget(self) -> usize {
        if self.is_wall() {
            1500
        } else {
            1200
        }
    }
}

/// The plot a kit house is assembled for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KitLot {
    /// Grid cells along the street (at least two).
    pub cols: u16,
    /// Grid cells from the street to the yard (at least two).
    pub rows: u16,
    pub storeys: u8,
    pub ground: GroundUse,
    /// No neighbour on the +X side.
    pub open_left: bool,
    /// No neighbour on the -X side.
    pub open_right: bool,
    /// Stable key of the house (building or plot id).
    pub key: u64,
    /// How the cells of the plot are stretched on the planet.
    pub stretch: Stretch,
}

/// The footprint of a house is a rectangle of grid cells, and a cell of the
/// planet grid is always `kit.grid` from north to south but between 5 %
/// narrower and 5 % wider from east to west. The house is planned on the
/// nominal cells and stretched as a whole, so that it fills its cells
/// exactly and meets its neighbours and the street without a gap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretch {
    /// Factor along the street (X of the house).
    pub along: f32,
    /// Factor from street to yard (Z of the house).
    pub across: f32,
}

impl Default for Stretch {
    fn default() -> Self {
        Self { along: 1.0, across: 1.0 }
    }
}

impl Stretch {
    /// The stretch in a grid row whose cells are `row_factor_ppm` millionths
    /// of the nominal cell wide (`PlanetGrid::row_factor_ppm`), for a house
    /// whose street runs east-west (`true`) or north-south.
    pub fn of_row(row_factor_ppm: u32, street_east_west: bool) -> Self {
        let f = row_factor_ppm as f32 / 1e6;
        if street_east_west { Self { along: f, across: 1.0 } } else { Self { along: 1.0, across: f } }
    }

    pub fn apply(self, p: V3) -> V3 {
        [p[0] * self.along, p[1], p[2] * self.across]
    }

    /// Scale of a module or mesh that stands in the house frame turned by a
    /// multiple of a right angle, in its own frame.
    pub fn scale(self, yaw: f32) -> V3 {
        if yaw.sin().abs() > 0.5 { [self.across, 1.0, self.along] } else { [self.along, 1.0, self.across] }
    }

    fn is_none(self) -> bool {
        self == Self::default()
    }
}

impl KitLot {
    /// A house inside a row on `cols` by `rows` grid cells.
    pub fn new(cols: u16, rows: u16, storeys: u8, ground: GroundUse, key: u64) -> Self {
        Self { cols: cols.max(2), rows: rows.max(2), storeys: storeys.max(1), ground, open_left: false, open_right: false, key, stretch: Stretch::default() }
    }

    /// The lot for a plot measured in metres, on the whole cells it covers.
    pub fn from_metres(kit: &Kit, w: f32, d: f32, storeys: u8, ground: GroundUse, key: u64) -> Self {
        Self::new(kit.cells(w), kit.cells(d), storeys, ground, key)
    }

    pub fn stretched(mut self, stretch: Stretch) -> Self {
        self.stretch = stretch;
        self
    }

    /// Nominal width along the street.
    pub fn w(&self, kit: &Kit) -> f32 {
        kit.span(self.cols)
    }

    /// Nominal depth.
    pub fn d(&self, kit: &Kit) -> f32 {
        kit.span(self.rows)
    }

    /// Width and depth on the planet, with the stretch of the grid row.
    pub fn size(&self, kit: &Kit) -> [f32; 2] {
        [self.w(kit) * self.stretch.along, self.d(kit) * self.stretch.across]
    }

    pub fn open(mut self, left: bool, right: bool) -> Self {
        (self.open_left, self.open_right) = (left, right);
        self
    }
}

/// Colour roles of one house; every module is tinted with them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tint {
    pub wall: u8,
    pub trim: u8,
    pub glass: u8,
    pub frame: u8,
    pub door: u8,
    pub accent: u8,
    pub roof: u8,
    pub metal: u8,
}

/// One module at its place in the house frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub module: Module,
    /// Pivot of the module: bottom centre on the wall surface.
    pub at: V3,
    pub yaw: f32,
}

/// A planned house: what stands where.
#[derive(Clone, Debug, PartialEq)]
pub struct KitHouse {
    pub lot: KitLot,
    /// Grid cells along the street.
    pub cells: usize,
    pub tint: Tint,
    /// Height of the ground floor.
    pub ground_h: f32,
    /// Top of the walls.
    pub wall_h: f32,
    /// Height of the roof above the walls.
    pub roof_h: f32,
    pub placements: Vec<Placement>,
    /// Cell of the house door and of the trade (shop door, kiosk, gate).
    pub door_cell: usize,
    pub trade_cell: Option<usize>,
}

impl KitHouse {
    /// Centre of grid cell `i` along the wall; cells run from -X to +X on
    /// the front.
    pub fn cell_x(&self, kit: &Kit, i: usize, cells: usize) -> f32 {
        let g = kit.num("kit.grid");
        (i as f32 + cells as f32 / 2.0 - self.cells as f32 / 2.0) * g
    }

    fn put(&mut self, module: Module, at: V3, yaw: f32) {
        self.placements.push(Placement { module, at, yaw });
    }
}

/// Plans the house for `lot`: same seed and key, same house.
pub fn plan(kit: &Kit, seed: u64, lot: &KitLot) -> KitHouse {
    let mut rng = Rng::for_object(seed, "modkit", &[lot.key]);
    let storey = kit.num("kit.storey_h");
    let cells = usize::from(lot.cols);
    let depth = lot.d(kit);
    let trade = lot.ground != GroundUse::Home;
    let ground_h = if trade { kit.num("kit.shop_h") } else { storey };
    let wall_h = ground_h + storey * f32::from(lot.storeys - 1);
    let pitch = kit.num("kit.roof_pitch_deg").to_radians().tan();
    let roof_h = (depth / 2.0 * pitch).min(kit.num("house.roof_max_h"));

    let brick = rng.chance(kit.num("house.brick_share"));
    let wall = *rng.pick(kit.colors(if brick { "house.brick" } else { "house.plaster" }));
    let other = |rng: &mut Rng, set: &str, not: &[u8]| crate::building::pick_other(rng, kit.colors(set), not);
    let trim = other(&mut rng, "house.trim", &[wall]);
    let accent = other(&mut rng, "house.shutter", &[wall, trim]);
    let tint = Tint {
        wall,
        trim,
        glass: kit.color("house.glass"),
        frame: kit.color("house.frame"),
        door: other(&mut rng, "house.door", &[wall]),
        accent,
        roof: other(&mut rng, "house.roof", &[wall]),
        metal: *rng.pick(kit.colors("house.rail")),
    };
    let mut h = KitHouse { lot: *lot, cells, tint, ground_h, wall_h, roof_h, placements: Vec::new(), door_cell: 0, trade_cell: None };
    let (front, back) = (depth / 2.0, -depth / 2.0);

    // One window type per house, with a chance of the other on single storeys.
    let shutters = rng.chance(kit.num("kit.p_shutters"));
    let window = |alt: bool| if shutters != alt { Module::WindowShutters } else { Module::WindowPlain };
    let door = if rng.chance(0.5) { Module::DoorA } else { Module::DoorB };

    // ---- ground floor, front
    let mut ground: Vec<Option<Module>> = vec![None; cells];
    // the trade takes the cells from one end, the house door the other end
    let trade_left = rng.chance(0.5);
    let from_end = |i: usize, n: usize, left: bool| if left { cells - n - i } else { i };
    h.door_cell = match lot.ground {
        GroundUse::Home => rng.below(cells),
        GroundUse::Shop => {
            // shop door in the middle of the shop windows; flats get their
            // own door from four cells on
            let own_door = cells >= 4 && lot.storeys > 1;
            let shop_cells = if own_door { cells - 1 } else { cells };
            let shop_door = from_end(shop_cells / 2, 1, trade_left);
            for i in 0..shop_cells {
                ground[from_end(i, 1, trade_left)] = Some(Module::ShopWindow);
            }
            ground[shop_door] = Some(Module::ShopDoor);
            h.trade_cell = Some(shop_door);
            if own_door {
                from_end(0, 1, !trade_left)
            } else {
                shop_door
            }
        }
        GroundUse::Kiosk => {
            let k = from_end(0, 1, trade_left);
            ground[k] = Some(Module::KioskWindow);
            h.trade_cell = Some(k);
            from_end(0, 1, !trade_left)
        }
        GroundUse::Workshop => {
            let k = from_end(0, 2, trade_left);
            ground[k] = Some(Module::WorkshopGate);
            h.trade_cell = Some(k);
            from_end(0, 1, !trade_left)
        }
    };
    if ground[h.door_cell].is_none() {
        ground[h.door_cell] = Some(door);
    }
    let mut i = 0;
    while i < cells {
        let module = ground[i].unwrap_or(window(false));
        let n = module.cells();
        let x = h.cell_x(kit, i, n);
        h.put(module, [x, 0.0, front], 0.0);
        // home modules under a tall ground floor carry a fascia
        if trade && module.height(kit) < ground_h {
            h.put(Module::Band, [x, storey, front], 0.0);
        }
        i += n;
    }

    // ---- upper storeys, front
    let oriel = (lot.storeys > 1 && cells >= 3 && rng.chance(kit.num("kit.p_oriel"))).then(|| 1 + rng.below(cells - 2));
    let balcony = match weighted(&mut rng, &[1.0 - kit.num("kit.p_balcony"), kit.num("kit.p_balcony") * 0.6, kit.num("kit.p_balcony") * 0.4]) {
        // one column of balconies, or one balcony on the first upper storey
        1 => Some((rng.below(cells), true)),
        2 => Some((rng.below(cells), false)),
        _ => None,
    };
    for s in 1..lot.storeys {
        let y = ground_h + storey * f32::from(s - 1);
        let alt = lot.storeys > 2 && s == lot.storeys - 1 && rng.chance(0.3);
        for i in 0..cells {
            let x = h.cell_x(kit, i, 1);
            if oriel == Some(i) {
                h.put(Module::Oriel, [x, y, front], 0.0);
                continue;
            }
            h.put(window(alt), [x, y, front], 0.0);
            if matches!(balcony, Some((c, column)) if c == i && (column || s == 1)) {
                h.put(Module::BalconyIron, [x, y, front], 0.0);
            }
        }
    }

    // ---- back: plain windows, a blank cell now and then
    for s in 0..lot.storeys {
        let y = if s == 0 { 0.0 } else { ground_h + storey * f32::from(s - 1) };
        for i in 0..cells {
            // seen from behind, cell i lies mirrored
            let x = -h.cell_x(kit, i, 1);
            let module = if rng.chance(0.2) { Module::Wall } else { Module::WindowPlain };
            h.put(module, [x, y, back], PI);
            if s == 0 && trade {
                h.put(Module::Band, [x, storey, back], PI);
            }
        }
    }

    // ---- under the eaves and on the roof
    let cornice_y = wall_h - Module::Cornice.height(kit);
    for i in 0..cells {
        let x = h.cell_x(kit, i, 1);
        h.put(Module::Cornice, [x, cornice_y, front], 0.0);
        h.put(Module::Cornice, [-x, cornice_y, back], PI);
    }
    // a dormer needs the slope to rise higher than itself behind its front
    let inset = kit.num("kit.dormer_inset");
    if roof_h >= inset * pitch + Module::Dormer.height(kit) * 0.75 && rng.chance(kit.num("kit.p_dormer")) {
        let every_other = cells >= 4;
        for i in 0..cells {
            if oriel == Some(i) || (every_other && i % 2 == cells % 2) {
                continue;
            }
            h.put(Module::Dormer, [h.cell_x(kit, i, 1), wall_h + inset * pitch, front - inset], 0.0);
        }
    }
    h
}

// ------------------------------------------------------------ placeholders

/// Chunky frame around an opening: jambs, head and the faces to the glass.
fn frame(f: &mut Facade, x0: f32, y0: f32, x1: f32, y1: f32, t: f32, depth: f32, color: u8) {
    f.relief(x0 - t, y0, x0, y1, depth, color);
    f.relief(x1, y0, x1 + t, y1, depth, color);
    f.relief(x0 - t, y1, x1 + t, y1 + t, depth, color);
}

/// Sign fascia across the top of a tall ground-floor module.
fn fascia(f: &mut Facade, kit: &Kit, w: f32, top: f32, t: &Tint) {
    let h = kit.num("kit.shop_h") - kit.num("kit.storey_h");
    f.relief(-w / 2.0, top - h + 0.15, w / 2.0, top - 0.15, 0.1, t.trim);
}

/// The stand-in for `module`: same cell size, pivot and colour roles as the
/// Meshy module it waits for, soft and chunky like the Meshy houses.
pub fn placeholder(kit: &Kit, module: Module, t: &Tint) -> Mesh {
    let g = kit.num("kit.grid");
    let w = g * module.cells() as f32;
    let hw = w / 2.0;
    let h = module.height(kit);
    let storey = kit.num("kit.storey_h");
    let mut f = Facade::new();
    if module.is_wall() {
        f.panel(-hw, 0.0, hw, h, 0.0, t.wall);
    }
    let window = |f: &mut Facade, y0: f32, y1: f32| {
        f.panel(-0.55, y0, 0.55, y1, 0.03, t.glass);
        frame(f, -0.55, y0, 0.55, y1, 0.14, 0.1, t.trim);
        f.relief(-0.78, y0 - 0.16, 0.78, y0, 0.18, t.trim);
        f.panel(-0.035, y0, 0.035, y1, 0.06, t.frame);
    };
    match module {
        Module::Wall => {}
        Module::Band => f.relief(-hw, 0.15, hw, h - 0.15, 0.1, t.trim),
        Module::WindowPlain => window(&mut f, 0.9, 2.5),
        Module::WindowShutters => {
            window(&mut f, 0.9, 2.5);
            for (a, b) in [(-0.98, -0.71), (0.71, 0.98)] {
                f.relief(a, 0.9, b, 2.5, 0.06, t.accent);
            }
        }
        Module::Oriel => {
            // a bay on a corbel: front and two splayed sides, each glazed
            let (y0, y1, out, half, inner) = (0.45, h - 0.2, 0.6, 0.5, 0.85);
            let pts = [[-inner, 0.0], [-half, out], [half, out], [inner, 0.0]];
            for i in 0..3 {
                let (a, b) = (pts[i], pts[i + 1]);
                f.m.quad([a[0], y0, a[1]], [b[0], y0, b[1]], [b[0], y1, b[1]], [a[0], y1, a[1]], t.wall);
                // glass a little in front of its wall
                let (dx, dz) = (b[0] - a[0], b[1] - a[1]);
                let l = (dx * dx + dz * dz).sqrt();
                let n = [-dz / l, dx / l];
                let (ga, gb) = ([a[0] + (b[0] - a[0]) * 0.18, a[1] + (b[1] - a[1]) * 0.18], [a[0] + (b[0] - a[0]) * 0.82, a[1] + (b[1] - a[1]) * 0.82]);
                let o = [n[0] * 0.03, n[1] * 0.03];
                f.m.quad([ga[0] + o[0], y0 + 0.55, ga[1] + o[1]], [gb[0] + o[0], y0 + 0.55, gb[1] + o[1]], [gb[0] + o[0], y1 - 0.3, gb[1] + o[1]], [ga[0] + o[0], y1 - 0.3, ga[1] + o[1]], t.glass);
            }
            // lid and corbel
            f.m.quad([pts[0][0], y1, 0.0], [pts[1][0], y1, out], [pts[2][0], y1, out], [pts[3][0], y1, 0.0], t.trim);
            f.m.quad([pts[0][0], y0, 0.0], [pts[3][0], y0, 0.0], [pts[2][0], y0, out], [pts[1][0], y0, out], t.trim);
            f.block(-0.3, 0.1, 0.3, y0, 0.0, 0.35, t.trim, true);
        }
        Module::DoorA | Module::DoorB => {
            let top = if module == Module::DoorA { 2.2 } else { 2.05 };
            f.block(-0.7, 0.0, 0.7, 0.16, 0.0, 0.4, t.trim, false);
            f.panel(-0.5, 0.16, 0.5, top, 0.01, kit.color("house.dark"));
            if module == Module::DoorA {
                // flat canopy on the frame
                frame(&mut f, -0.5, 0.16, 0.5, top, 0.14, 0.1, t.trim);
                f.block(-0.85, top + 0.14, 0.85, top + 0.3, 0.0, 0.55, t.accent, true);
            } else {
                // fanlight under a heavy head
                f.panel(-0.5, top, 0.5, top + 0.45, 0.03, t.glass);
                frame(&mut f, -0.5, 0.16, 0.5, top + 0.45, 0.16, 0.12, t.trim);
                f.relief(-0.8, top + 0.61, 0.8, top + 0.77, 0.2, t.trim);
            }
        }
        Module::ShopWindow => {
            f.relief(-hw, 0.0, hw, 0.5, 0.08, t.trim);
            f.panel(-0.86, 0.5, 0.86, storey - 0.25, 0.03, t.glass);
            frame(&mut f, -0.86, 0.5, 0.86, storey - 0.25, 0.14, 0.1, t.frame);
            // awning over the whole cell, so neighbours join into one
            let (ya, yb, out) = (storey + 0.1, storey - 0.4, 1.1);
            f.m.quad([-hw, yb, out], [hw, yb, out], [hw, ya, 0.0], [-hw, ya, 0.0], t.accent);
            f.m.quad([-hw, yb - 0.2, out], [hw, yb - 0.2, out], [hw, yb, out], [-hw, yb, out], t.accent);
            f.m.quad([-hw, yb, out], [-hw, ya, 0.0], [hw, ya, 0.0], [hw, yb, out], t.accent);
            fascia(&mut f, kit, w, h, t);
        }
        Module::ShopDoor => {
            f.block(-0.75, 0.0, 0.75, 0.12, 0.0, 0.35, t.trim, false);
            f.panel(-0.55, 0.12, 0.55, 2.2, 0.01, kit.color("house.dark"));
            f.panel(-0.55, 2.3, 0.55, storey - 0.25, 0.03, t.glass);
            frame(&mut f, -0.55, 0.12, 0.55, storey - 0.25, 0.16, 0.12, t.frame);
            f.relief(-0.71, 2.2, 0.71, 2.3, 0.12, t.frame);
            fascia(&mut f, kit, w, h, t);
        }
        Module::KioskWindow => {
            // counter with a hatch under a roller box
            f.relief(-hw, 0.0, hw, 1.0, 0.1, t.trim);
            f.block(-0.9, 1.0, 0.9, 1.12, 0.0, 0.4, t.frame, true);
            f.panel(-0.75, 1.12, 0.75, 2.3, 0.03, t.glass);
            frame(&mut f, -0.75, 1.12, 0.75, 2.3, 0.12, 0.1, t.frame);
            f.block(-0.9, 2.42, 0.9, 2.75, 0.0, 0.3, t.accent, true);
            fascia(&mut f, kit, w, h, t);
        }
        Module::WorkshopGate => {
            let (gw, gh) = (1.6, 3.0);
            f.panel(-gw, 0.0, gw, gh, 0.03, t.door);
            for i in 0..4 {
                let y = 0.35 + 0.7 * i as f32;
                f.relief(-gw, y, gw, y + 0.12, 0.07, t.door);
            }
            frame(&mut f, -gw, 0.0, gw, gh, 0.2, 0.14, t.trim);
            f.panel(-gw, gh - 0.75, gw, gh - 0.1, 0.05, t.glass);
            fascia(&mut f, kit, w, h, t);
        }
        Module::BalconyIron => {
            // hangs in front of a window: slab at sill height, bars and rail
            let (y, out, half) = (0.55, 0.85, 0.92);
            f.block(-half, y - 0.14, half, y, 0.0, out, t.trim, true);
            for bx in [-0.6_f32, 0.6] {
                f.m.quad([bx - 0.07, y - 0.55, 0.0], [bx + 0.07, y - 0.55, 0.0], [bx + 0.07, y - 0.14, out * 0.8], [bx - 0.07, y - 0.14, out * 0.8], t.trim);
            }
            let top = y + h - 0.6;
            f.block(-half, top - 0.07, half, top, out - 0.07, out, t.metal, true);
            for i in 0..7 {
                let x = -half + 0.04 + (2.0 * half - 0.08) * i as f32 / 6.0;
                f.panel(x - 0.03, y, x + 0.03, top - 0.07, out, t.metal);
            }
            for side in [-half, half] {
                f.block(side.min(side + 0.05 * -side.signum()), top - 0.07, side.max(side + 0.05 * -side.signum()), top, 0.0, out, t.metal, false);
            }
        }
        Module::Cornice => {
            f.relief(-hw, 0.0, hw, h * 0.55, 0.12, t.trim);
            f.block(-hw, h * 0.55, hw, h, 0.0, 0.24, t.trim, true);
        }
        Module::Dormer => {
            // front on the slope, body running back into the roof
            let (dw, len) = (0.65, h / kit.num("kit.roof_pitch_deg").to_radians().tan());
            let (eave, ridge) = (h * 0.68, h);
            f.panel(-dw, 0.0, dw, eave, 0.0, t.wall);
            f.m.tri([-dw, eave, 0.0], [dw, eave, 0.0], [0.0, ridge, 0.0], t.wall);
            f.panel(-0.36, 0.14, 0.36, eave - 0.06, 0.03, t.glass);
            frame(&mut f, -0.36, 0.14, 0.36, eave - 0.06, 0.1, 0.07, t.trim);
            // cheeks, cut by the slope behind them
            f.m.tri([-dw, 0.0, 0.0], [-dw, eave, 0.0], [-dw, eave, -len * 0.68], t.wall);
            f.m.tri([dw, 0.0, 0.0], [dw, eave, -len * 0.68], [dw, eave, 0.0], t.wall);
            // little gable roof with an overhang to the front
            let (o, e) = (0.14, dw + 0.12);
            f.m.quad([-e, eave - 0.08, o], [0.0, ridge + 0.04, o], [0.0, ridge + 0.04, -len], [-e, eave - 0.08, -len * 0.62], t.roof);
            f.m.quad([0.0, ridge + 0.04, o], [e, eave - 0.08, o], [e, eave - 0.08, -len * 0.62], [0.0, ridge + 0.04, -len], t.roof);
        }
    }
    f.m
}

/// The leaf of a door module in the leaf frame of [`DoorLeaf`] and its hinge
/// in the module frame; `None` for modules without a door.
pub fn door_leaf(module: Module, t: &Tint) -> Option<(Mesh, V3)> {
    // hinge x, bottom, width, height, leaf colour, inset (bottom, top, colour)
    let (x, y, w, h, color, inset) = match module {
        Module::DoorA => (-0.5, 0.16, 1.0, 2.04, t.door, (1.14, 1.84, t.glass)),
        Module::DoorB => (-0.5, 0.16, 1.0, 1.89, t.door, (1.14, 1.69, t.frame)),
        Module::ShopDoor => (-0.55, 0.12, 1.1, 2.08, t.glass, (0.0, 0.38, t.door)),
        _ => return None,
    };
    let mut m = Mesh::new();
    m.cuboid([0.0, 0.0, -0.02], [w, h, 0.03], color, false);
    let edge = if inset.0 == 0.0 { 0.0 } else { 0.18 };
    m.quad([edge, inset.0, 0.045], [w - edge, inset.0, 0.045], [w - edge, inset.1, 0.045], [edge, inset.1, 0.045], inset.2);
    Some((m, [x, y, 0.02]))
}

/// Everything of the house that is not a module: side walls up to the roof
/// line and the roof (40 degrees to street and yard, flat on top where the
/// house is deep).
pub fn shell(kit: &Kit, h: &KitHouse) -> Mesh {
    let mut m = Mesh::new();
    let g = kit.num("kit.grid");
    let hw = h.cells as f32 * g / 2.0;
    let hd = h.lot.d(kit) / 2.0;
    let pitch = kit.num("kit.roof_pitch_deg").to_radians().tan();
    let run = h.roof_h / pitch;
    let top = h.wall_h + h.roof_h;
    let over = kit.num("house.roof_overhang");
    let party = kit.colors("house.party_wall")[(h.lot.key % 4) as usize];
    // side walls with their gable; a party wall where a neighbour stands
    for (x, open) in [(hw, h.lot.open_left), (-hw, h.lot.open_right)] {
        let c = if open { h.tint.wall } else { party };
        let s = x.signum();
        let p = |z: f32, y: f32| [x, y, z * s];
        m.quad(p(hd, 0.0), p(-hd, 0.0), p(-hd, h.wall_h), p(hd, h.wall_h), c);
        m.quad(p(hd, h.wall_h), p(-hd, h.wall_h), p(-hd + run, top), p(hd - run, top), c);
    }
    // slopes with an overhang at the eaves, a thick edge and the deck
    let (ex, ey, ez) = (hw, h.wall_h - over * pitch, hd + over);
    let t = kit.num("house.roof_thickness");
    for s in [1.0_f32, -1.0] {
        let p = |x: f32, y: f32, z: f32| [x * s, y, z * s];
        m.quad(p(-ex, ey + t, ez), p(ex, ey + t, ez), p(ex, top + t, hd - run), p(-ex, top + t, hd - run), h.tint.roof);
        m.quad(p(-ex, ey, ez), p(ex, ey, ez), p(ex, ey + t, ez), p(-ex, ey + t, ez), h.tint.roof);
        m.quad(p(-ex, ey, ez), p(-ex, h.wall_h, hd), p(ex, h.wall_h, hd), p(ex, ey, ez), h.tint.trim);
        // verge: the roof edge above the side wall
        for x in [ex, -ex] {
            let q = [p(x, ey, ez), p(x, ey + t, ez), p(x, top + t, hd - run), p(x, top, hd - run)];
            if x * s > 0.0 {
                m.quad(q[0], q[3], q[2], q[1], h.tint.roof);
            } else {
                m.quad(q[0], q[1], q[2], q[3], h.tint.roof);
            }
        }
    }
    if hd - run > 0.01 {
        m.quad([-ex, top + t, hd - run], [ex, top + t, hd - run], [ex, top + t, run - hd], [-ex, top + t, run - hd], h.tint.roof);
    }
    m
}

/// The planned house as one mesh, with placeholders for the modules and
/// the doors closed.
pub fn assemble(kit: &Kit, h: &KitHouse) -> Mesh {
    assemble_parts(kit, h).merged()
}

/// The planned house with every door leaf as a part of its own; the leaf at
/// `socket_door` is marked `main`.
pub fn assemble_parts(kit: &Kit, h: &KitHouse) -> House {
    let mut m = shell(kit, h);
    let mut doors = Vec::new();
    let st = h.lot.stretch;
    let front = h.lot.d(kit) / 2.0;
    let door_x = h.cell_x(kit, h.door_cell, 1);
    let mut cache: Vec<(Module, Mesh)> = Vec::new();
    for p in &h.placements {
        if !cache.iter().any(|(k, _)| *k == p.module) {
            cache.push((p.module, placeholder(kit, p.module, &h.tint)));
        }
        let mesh = &cache.iter().find(|(k, _)| *k == p.module).expect("just cached").1;
        let place = Place::at(p.at).yaw(p.yaw);
        m.extend_placed(mesh, &place);
        if let Some((mut leaf, hinge)) = door_leaf(p.module, &h.tint) {
            let main = p.at[1] == 0.0 && (p.at[2] - front).abs() < 1e-4 && (p.at[0] - door_x).abs() < 1e-4;
            if !st.is_none() {
                let s = st.scale(p.yaw);
                leaf.deform(|q| [q[0] * s[0], q[1], q[2] * s[2]]);
            }
            doors.push(DoorLeaf { mesh: leaf, hinge: st.apply(place.apply(hinge)), yaw: p.yaw, open_yaw: FRAC_PI_2 * 0.95, main });
        }
    }
    m.socket("socket_door", [door_x, 0.0, front], [0.0, 0.0, 1.0]);
    m.socket("socket_mailbox", [door_x + 0.8, 1.2, front], [0.0, 0.0, 1.0]);
    if let Some(c) = h.trade_cell {
        let cells = if h.lot.ground == GroundUse::Workshop { 2 } else { 1 };
        m.socket("socket_sign", [h.cell_x(kit, c, cells), h.ground_h - 0.5, front + 0.1], [0.0, 0.0, 1.0]);
    }
    if !st.is_none() {
        m.deform(|p| st.apply(p));
    }
    House { body: m, doors }
}

/// Plans and assembles in one go.
pub fn house(kit: &Kit, seed: u64, lot: &KitLot) -> Mesh {
    assemble(kit, &plan(kit, seed, lot))
}

/// A row of kit houses wall to wall along X, centred on the origin.
pub fn row(kit: &Kit, seed: u64, lots: &[KitLot]) -> Mesh {
    let total: f32 = lots.iter().map(|l| l.size(kit)[0]).sum();
    let mut m = Mesh::new();
    // +X is left seen from the houses, so the row runs from +X to -X
    let mut x = total / 2.0;
    for (i, lot) in lots.iter().enumerate() {
        let lot = lot.open(i == 0, i + 1 == lots.len());
        let w = lot.size(kit)[0];
        m.extend_placed(&house(kit, seed, &lot), &Place::at([x - w / 2.0, 0.0, 0.0]));
        x -= w;
    }
    m
}

/// What the view (or a preview tool) needs to build the house from the
/// delivered modules: per module its template id, pivot, yaw and scale (the
/// stretch of the grid row), the colour of every role (linear RGB), and
/// [`code_parts`] for everything else.
pub fn plan_json(kit: &Kit, h: &KitHouse) -> serde_json::Value {
    let t = &h.tint;
    let roles = [("wall", t.wall), ("trim", t.trim), ("glass", t.glass), ("frame", t.frame), ("door", t.door), ("accent", t.accent), ("roof", t.roof), ("metal", t.metal)];
    let tint: serde_json::Map<String, serde_json::Value> = roles.into_iter().map(|(name, c)| (name.to_string(), serde_json::json!(kit.palette.linear(c)[..3]))).collect();
    let placements: Vec<serde_json::Value> = h.placements.iter().filter_map(|p| p.module.template().map(|id| serde_json::json!({"module": id, "at": h.lot.stretch.apply(p.at), "yaw": p.yaw, "scale": h.lot.stretch.scale(p.yaw)}))).collect();
    serde_json::json!({"key": h.lot.key, "tint": tint, "placements": placements})
}

/// The parts of the house that stay code when the modules are delivered:
/// the shell and the blank wall and fascia cells.
pub fn code_parts(kit: &Kit, h: &KitHouse) -> Mesh {
    let mut m = shell(kit, h);
    for p in h.placements.iter().filter(|p| p.module.template().is_none()) {
        m.extend_placed(&placeholder(kit, p.module, &h.tint), &Place::at(p.at).yaw(p.yaw));
    }
    if !h.lot.stretch.is_none() {
        m.deform(|p| h.lot.stretch.apply(p));
    }
    m
}
