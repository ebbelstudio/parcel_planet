//! Halls for trade and industry: workshops, warehouses, factories and
//! supermarkets in any width and depth, in the style of the houses of
//! [`crate::building`].
//!
//! A hall is a clad box with a plinth, panel joints, pillars and a coloured
//! band under the roof edge. The street front carries the office part, the
//! entrance and the company sign; the side to the yard carries the loading
//! docks, roller gates and pallets. Roofs are flat with a parapet, roof
//! lights and ventilation units, saw-toothed with glazed faces, or low
//! gables with light strips.
//!
//! Frame as for houses: metres, +Y up, the street front faces +Z, +X is the
//! left side seen from the hall, pivot bottom centre. The body fills the
//! footprint `w` by `d` exactly; only the loading ramp with its canopy
//! reaches `hall.ramp_reach` into the yard, and canopies over entrances
//! reach over the pavement.
//!
//! Sockets: `socket_door` (entrance), `socket_mailbox`, `socket_sign`
//! (company sign), `socket_dock_<i>` (on the ground in front of each
//! loading gate, pointing away from the wall: where a truck backs up),
//! `socket_gate_<i>` (drive-in gates) and `socket_smoke` on factory stacks.

use crate::building::{pick_other, weighted, Facade};
use crate::kit::Kit;
use crate::mesh::{rot_y, Mesh, Place, V3};
use crate::rng::Rng;
use crate::town;
use std::f32::consts::{FRAC_PI_2, PI};

/// What the hall is used for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Trade {
    /// Small trade: drive-in gates, no loading docks.
    Workshop,
    /// Storage and distribution: many loading docks.
    Warehouse,
    /// Production: stack, saw-tooth roof as a rule, few docks.
    Factory,
    /// Supermarket or discounter: glazed front, entrance portal, one dock.
    Market,
}

/// Roof form of a hall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HallRoof {
    Flat,
    Sawtooth,
    Gable,
    /// Arched roof with thick arches at both ends.
    Barrel,
}

/// A side of the hall. `Left` is +X, as for houses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Front,
    Left,
    Back,
    Right,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Front, Side::Left, Side::Back, Side::Right];

    /// Length of the wall on this side of a hall `w` by `d`.
    pub fn len(self, w: f32, d: f32) -> f32 {
        match self {
            Side::Front | Side::Back => w,
            Side::Left | Side::Right => d,
        }
    }

    /// Frame of the wall: x along the wall, +z out of the hall.
    pub fn place(self, w: f32, d: f32) -> Place {
        match self {
            Side::Front => Place::at([0.0, 0.0, d / 2.0]),
            Side::Left => Place::at([w / 2.0, 0.0, 0.0]).yaw(FRAC_PI_2),
            Side::Back => Place::at([0.0, 0.0, -d / 2.0]).yaw(PI),
            Side::Right => Place::at([-w / 2.0, 0.0, 0.0]).yaw(-FRAC_PI_2),
        }
    }
}

/// What the town gives: footprint, use and the side of the yard.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hall {
    pub w: f32,
    pub d: f32,
    pub trade: Trade,
    /// Side with the loading docks and gates.
    pub yard: Side,
    /// Room before the docks to turn and back up, in metres: no docks
    /// where no lorry turns (`hall.dock_apron`). Unbounded unless set.
    pub apron: f32,
    pub key: u64,
}

impl Hall {
    /// A hall with its yard on the right (-X).
    pub fn new(w: f32, d: f32, trade: Trade, key: u64) -> Self {
        Self { w, d, trade, yard: Side::Right, apron: f32::INFINITY, key }
    }

    pub fn apron(mut self, metres: f32) -> Self {
        self.apron = metres;
        self
    }

    pub fn yard(mut self, side: Side) -> Self {
        self.yard = side;
        self
    }
}

/// Office part on the street front.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Office {
    pub w: f32,
    pub storeys: u8,
    /// At the -x end of the front (the right corner seen from the hall).
    pub low: bool,
}

/// Everything rolled for one hall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HallDesign {
    pub hall: Hall,
    /// 0 small, 1 medium, 2 large, from the floor area.
    pub size: u8,
    pub h: f32,
    pub roof: HallRoof,
    pub brick: bool,
    pub wall: u8,
    pub accent: u8,
    pub roof_color: u8,
    pub office: Option<Office>,
    /// Loading gates at truck-bed height.
    pub docks: u8,
    /// Docks on an outside ramp with a canopy instead of flush dock shelters.
    pub ramp: bool,
    /// Drive-in gates at ground level.
    pub big_gates: u8,
    pub stacks: u8,
    pub clerestory: bool,
    pub stripe: bool,
    pub skylights: bool,
    /// Solar rows on a flat roof or on one slope of a gable.
    pub solar: bool,
    /// Round extraction fans on the roof.
    pub fans: u8,
}

impl HallDesign {
    /// Side with the docks: the yard, but never the glazed front of a market.
    pub fn dock_side(&self) -> Side {
        if self.hall.trade == Trade::Market && self.hall.yard == Side::Front {
            Side::Back
        } else {
            self.hall.yard
        }
    }

    pub fn roll(kit: &Kit, seed: u64, hall: &Hall) -> HallDesign {
        let mut rng = Rng::for_object(seed, "hall", &[hall.key]);
        let area = hall.w * hall.d;
        let size: u8 = if area < kit.num("hall.small_area") {
            0
        } else if area < kit.num("hall.large_area") {
            1
        } else {
            2
        };
        let h = match hall.trade {
            Trade::Market => kit.num("hall.market_h") * rng.range(0.92, 1.15),
            _ => kit.num(["hall.h_small", "hall.h_mid", "hall.h_large"][usize::from(size)]) * rng.range(0.95, 1.25),
        };
        let mut weights = match hall.trade {
            Trade::Workshop => [2.0, 0.6, 3.0, 2.0],
            Trade::Warehouse => [4.0, 0.3, 2.0, 2.0],
            Trade::Factory => [1.5, 4.0, 1.5, 1.0],
            Trade::Market => [4.0, 0.0, 1.2, 0.8],
        };
        if size == 2 {
            weights[2] *= 0.5;
            weights[3] *= 0.3;
        }
        let roof = [HallRoof::Flat, HallRoof::Sawtooth, HallRoof::Gable, HallRoof::Barrel][weighted(&mut rng, &weights)];
        let brick = match hall.trade {
            Trade::Factory => rng.chance(kit.num("hall.p_brick")),
            Trade::Workshop => rng.chance(kit.num("hall.p_brick") * 0.5),
            _ => false,
        };
        let wall = *rng.pick(kit.colors(if brick { "hall.brick" } else { "hall.wall" }));
        let accent = pick_other(&mut rng, kit.colors("hall.accent"), &[wall]);
        let roof_color = pick_other(&mut rng, kit.colors("hall.roof"), &[wall]);
        let storey = kit.num("hall.office_storey");
        let office = match hall.trade {
            Trade::Market => None,
            _ if hall.w < 10.0 || h < storey + 0.3 => None,
            Trade::Workshop if size == 0 && !rng.chance(0.35) => None,
            _ if !rng.chance(0.85) => None,
            _ => Some(Office {
                w: (hall.w * kit.num("hall.office_share")).clamp(5.0, 16.0),
                storeys: (((h - 0.3) / storey).floor() as u8).clamp(1, 3),
                low: rng.chance(0.5),
            }),
        };
        let front_yard = hall.yard == Side::Front && hall.trade != Trade::Market;
        let mut room = if hall.yard == Side::Front { hall.w } else { hall.yard.len(hall.w, hall.d) } - 2.0;
        if front_yard {
            room -= office.map_or(2.0, |o| o.w + 1.0);
        }
        let pitch = kit.num("hall.dock_pitch");
        let fit = (room / pitch).floor().max(0.0) as u8;
        let mut extra = Rng::for_object(seed, "hall_extra", &[hall.key]);
        // (docks only where a lorry can turn before them)
        let fit = if hall.apron >= kit.num("estate.apron_lorry") { fit } else { 0 };
        let docks = match hall.trade {
            Trade::Workshop => 0,
            Trade::Warehouse => fit.min([2, 5, 12][usize::from(size)]),
            Trade::Factory => (fit / 2).clamp(fit.min(1), [1, 3, 5][usize::from(size)]),
            Trade::Market => fit.min(1),
        };
        let left = room - f32::from(docks) * pitch - 1.5;
        let gate = kit.num("hall.big_gate_w") + 2.2;
        let big_gates = match hall.trade {
            Trade::Market => 0,
            Trade::Workshop => 1 + u8::from(left > 2.0 * gate && rng.chance(0.5)),
            _ => u8::from(left > gate || docks == 0),
        };
        HallDesign {
            hall: *hall,
            size,
            h,
            roof,
            brick,
            wall,
            accent,
            roof_color,
            office,
            docks,
            ramp: hall.trade != Trade::Market && size < 2 && rng.chance(kit.num("hall.p_ramp")),
            big_gates,
            stacks: if hall.trade == Trade::Factory { 1 + u8::from(size == 2 && rng.chance(0.5)) } else { 0 },
            clerestory: matches!(hall.trade, Trade::Workshop | Trade::Factory) || rng.chance(0.25),
            stripe: !brick && rng.chance(0.5),
            skylights: rng.chance(0.8),
            // (own stream, so the rolls above stay as they were)
            solar: matches!(roof, HallRoof::Flat | HallRoof::Gable) && extra.chance(kit.num("hall.p_solar")),
            fans: match hall.trade {
                Trade::Market => 0,
                Trade::Factory => 2 + extra.below(3) as u8,
                _ => extra.below(2 + usize::from(size)) as u8,
            },
        }
    }
}

/// A hall for this footprint: [`HallDesign::roll`], then [`build`].
pub fn hall(kit: &Kit, seed: u64, hall: &Hall) -> Mesh {
    build(kit, seed, &HallDesign::roll(kit, seed, hall))
}

/// Colour roles shared by all parts of one hall.
struct Paint {
    plinth: u8,
    ramp: u8,
    gate: u8,
    slat: u8,
    dark: u8,
    glass: u8,
    office: u8,
    sign: u8,
    steel: u8,
    joint: u8,
    band: u8,
}

/// What a wall collects besides its mesh.
#[derive(Default)]
struct Extras {
    /// Sockets in the frame of the wall.
    sockets: Vec<(String, V3)>,
    /// Stretches of wall where joints and pillars would cross a part.
    blocked: Vec<(f32, f32)>,
}

impl Extras {
    fn free(&self, x: f32, margin: f32) -> bool {
        self.blocked.iter().all(|&(a, b)| x < a - margin || x > b + margin)
    }
}

pub fn build(kit: &Kit, seed: u64, d: &HallDesign) -> Mesh {
    let mut rng = Rng::for_object(seed, "hall_parts", &[d.hall.key]);
    let c = Paint {
        plinth: kit.color("hall.plinth"),
        ramp: kit.color("hall.ramp"),
        gate: kit.color("hall.gate"),
        slat: kit.darker(kit.color("hall.gate"), 1),
        dark: kit.color("hall.dark"),
        glass: kit.color("hall.glass"),
        office: kit.color("hall.office"),
        sign: kit.color("hall.sign"),
        steel: kit.color("hall.steel"),
        joint: kit.darker(d.wall, 1),
        band: d.accent,
    };
    let (w, dd, h) = (d.hall.w, d.hall.d, d.h);
    let mut m = Mesh::new();
    // the body has chamfered corners, a chunky plinth and a thick rim under
    // the roof, like the Meshy buildings: no box with sharp edges
    let bv = corner(kit, d);
    let (plinth, band, rim) = (kit.num("hall.plinth_h"), kit.num("hall.band_h"), kit.num("hall.rim"));
    prism(&mut m, w, dd, bv, 0.0, 0.0, h, d.wall, true);
    ring(&mut m, w, dd, bv, rim * 0.7, 0.0, plinth, c.plinth, false);
    let rim_top = if d.roof == HallRoof::Flat { h + kit.num("roof.parapet_height") } else { h };
    ring(&mut m, w, dd, bv, rim, h - band, rim_top, if d.brick { c.joint } else { c.band }, true);
    roof(kit, &mut m, d, &c, &mut rng);
    fans(kit, &mut m, d);
    for side in Side::ALL {
        let len = side.len(w, dd) - 2.0 * bv;
        let mut f = Facade::new();
        let mut ex = Extras::default();
        let mut range = (-len / 2.0 + 1.0, len / 2.0 - 1.0);
        if side == Side::Front {
            range = front(kit, &mut f, d, &c, len, side == d.dock_side(), &mut ex, &mut rng);
        }
        if side == d.dock_side() {
            yard(kit, seed, &mut f, d, &c, range, side.len(w, dd) / 2.0, side != Side::Front, &mut ex, &mut rng);
        } else if side != Side::Front {
            plain_side(&mut f, d, &c, range, &mut ex, &mut rng);
        }
        cladding(kit, &mut f, d, &c, len, &ex);
        let place = side.place(w, dd);
        f.place(&mut m, place.yaw, place.at);
        for (name, p) in ex.sockets {
            m.socket(&name, place.apply(p), rot_y([0.0, 0.0, 1.0], place.yaw));
        }
    }
    stacks(kit, &mut m, d, &mut rng);
    m
}

// ---------------------------------------------------------------- body

/// Size of the chamfer at the four corners of the body.
fn corner(kit: &Kit, d: &HallDesign) -> f32 {
    kit.num("hall.corner").min(d.hall.w.min(d.hall.d) * 0.08)
}

/// Outline of a box `w` by `d` with chamfered corners, pushed `out` metres
/// outwards, going round from the front left corner.
fn outline(w: f32, d: f32, bv: f32, out: f32) -> [[f32; 2]; 8] {
    let (hw, hd) = (w / 2.0 + out, d / 2.0 + out);
    let b = (bv + out * 0.41).max(0.02);
    [[hw - b, hd], [hw, hd - b], [hw, -hd + b], [hw - b, -hd], [-hw + b, -hd], [-hw, -hd + b], [-hw, hd - b], [-hw + b, hd]]
}

/// Upright prism over the chamfered outline, with a top face on request.
#[allow(clippy::too_many_arguments)]
fn prism(m: &mut Mesh, w: f32, d: f32, bv: f32, out: f32, y0: f32, y1: f32, color: u8, top: bool) {
    let o = outline(w, d, bv, out);
    let center = [0.0, (y0 + y1) / 2.0, 0.0];
    for i in 0..8 {
        let (a, b) = (o[i], o[(i + 1) % 8]);
        m.convex_quad([[a[0], y0, a[1]], [b[0], y0, b[1]], [b[0], y1, b[1]], [a[0], y1, a[1]]], center, color);
    }
    if top {
        for i in 1..7 {
            m.convex_tri([o[0][0], y1, o[0][1]], [o[i][0], y1, o[i][1]], [o[i + 1][0], y1, o[i + 1][1]], center, color);
        }
    }
}

/// Band standing `out` metres out of the body from `y0` to `y1`: the outer
/// faces, a sloped shoulder on top and, for a rim that rises above a flat
/// roof (`inner`), the faces towards the roof.
#[allow(clippy::too_many_arguments)]
fn ring(m: &mut Mesh, w: f32, d: f32, bv: f32, out: f32, y0: f32, y1: f32, color: u8, inner: bool) {
    let (o, i) = (outline(w, d, bv, out), outline(w, d, bv, if inner { -out } else { 0.0 }));
    let slope = (out * 0.6).min((y1 - y0) * 0.4);
    let low = [0.0, y0 - 10.0, 0.0];
    for k in 0..8 {
        let (a, b, ia, ib) = (o[k], o[(k + 1) % 8], i[k], i[(k + 1) % 8]);
        m.convex_quad([[a[0], y0, a[1]], [b[0], y0, b[1]], [b[0], y1 - slope, b[1]], [a[0], y1 - slope, a[1]]], [0.0, (y0 + y1) / 2.0, 0.0], color);
        // shoulder up to the wall, or the flat top of a rim
        let top = y1;
        let mid = [(a[0] + ia[0]) / 2.0, (a[1] + ia[1]) / 2.0];
        let midb = [(b[0] + ib[0]) / 2.0, (b[1] + ib[1]) / 2.0];
        if inner {
            m.convex_quad([[a[0], y1 - slope, a[1]], [b[0], y1 - slope, b[1]], [midb[0], top, midb[1]], [mid[0], top, mid[1]]], low, color);
            m.convex_quad([[mid[0], top, mid[1]], [midb[0], top, midb[1]], [ib[0], top, ib[1]], [ia[0], top, ia[1]]], low, color);
            let far = [(ia[0] + ib[0]) * 4.0, y1, (ia[1] + ib[1]) * 4.0];
            m.convex_quad([[ia[0], y1 - 1.0, ia[1]], [ib[0], y1 - 1.0, ib[1]], [ib[0], y1, ib[1]], [ia[0], y1, ia[1]]], far, color);
        } else {
            m.convex_quad([[a[0], y1 - slope, a[1]], [b[0], y1 - slope, b[1]], [ib[0], top, ib[1]], [ia[0], top, ia[1]]], low, color);
        }
    }
}

// ---------------------------------------------------------------- walls

/// Ribs of the sheet cladding, pillars and the coloured stripe. Plinth and
/// rim run round the whole body and are built with it.
fn cladding(kit: &Kit, f: &mut Facade, d: &HallDesign, c: &Paint, len: f32, ex: &Extras) {
    let hl = len / 2.0;
    let (plinth, top) = (kit.num("hall.plinth_h"), d.h - kit.num("hall.band_h"));
    if d.stripe {
        f.panel(-hl, d.h * 0.5, hl, d.h * 0.5 + 0.45, 0.011, c.band);
    }
    if !d.brick {
        let step = kit.num("hall.rib").max(len / 16.0);
        let n = (len / step).floor() as usize;
        for i in 1..n {
            let x = -hl + len * i as f32 / n as f32;
            if ex.free(x, 0.15) {
                // a rib: front and both flanks, top and bottom are hidden
                let (a, b, z) = (x - 0.07, x + 0.07, 0.05);
                f.panel(a, plinth, b, top, z, c.joint);
                f.m.quad([a - 0.04, plinth, 0.0], [a, plinth, z], [a, top, z], [a - 0.04, top, 0.0], c.joint);
                f.m.quad([b, plinth, z], [b + 0.04, plinth, 0.0], [b + 0.04, top, 0.0], [b, top, z], c.joint);
            }
        }
    }
    let n = ((len / kit.num("hall.pillar")).round() as usize).max(1);
    for i in 1..n {
        let x = -hl + len * i as f32 / n as f32;
        if ex.free(x, 0.4) {
            f.relief(x - 0.25, plinth, x + 0.25, top, if d.brick { 0.2 } else { 0.14 }, c.joint);
        }
    }
}

/// A band of windows with a sill and mullions, standing `z` out of the wall.
fn window_band(f: &mut Facade, c: &Paint, x0: f32, x1: f32, y0: f32, y1: f32, z: f32) {
    f.panel(x0, y0, x1, y1, z + 0.03, c.glass);
    // a thick frame all round, fat mullions
    f.block(x0 - 0.16, y0 - 0.16, x1 + 0.16, y0, z, z + 0.14, c.office, true);
    f.block(x0 - 0.16, y1, x1 + 0.16, y1 + 0.14, z, z + 0.12, c.office, true);
    f.relief(x0 - 0.16, y0, x0, y1, z + 0.12, c.office);
    f.relief(x1, y0, x1 + 0.16, y1, z + 0.12, c.office);
    let n = (((x1 - x0) / 1.6).round() as usize).clamp(1, 20);
    for i in 1..n {
        let x = x0 + (x1 - x0) * i as f32 / n as f32;
        f.panel(x - 0.06, y0, x + 0.06, y1, z + 0.045, c.office);
    }
}

/// Roller gate with slats; `framed` adds a frame standing out of the wall.
fn gate(f: &mut Facade, c: &Paint, x: f32, y: f32, w: f32, h: f32, framed: bool) {
    let (a, b) = (x - w / 2.0, x + w / 2.0);
    f.panel(a, y, b, y + h, 0.03, c.gate);
    let n = ((h / 0.55) as usize).clamp(2, 8);
    for i in 1..n {
        let yy = y + h * i as f32 / n as f32;
        f.panel(a, yy - 0.02, b, yy + 0.02, 0.04, c.slat);
    }
    if framed {
        f.relief(a - 0.25, y, a, y + h, 0.16, c.band);
        f.relief(b, y, b + 0.25, y + h, 0.16, c.band);
        f.block(a - 0.25, y + h, b + 0.25, y + h + 0.28, 0.0, 0.2, c.band, true);
    }
}

/// Plain door for staff with a small window, a lintel and a step.
fn staff_door(f: &mut Facade, c: &Paint, x: f32) {
    f.panel(x - 0.5, 0.0, x + 0.5, 2.1, 0.05, c.band);
    f.panel(x - 0.25, 1.3, x + 0.25, 1.8, 0.06, c.glass);
    f.relief(x - 0.6, 2.1, x + 0.6, 2.2, 0.1, c.joint);
    f.block(x - 0.7, 0.0, x + 0.7, 0.12, 0.0, 0.5, c.ramp, false);
}

/// Ventilation grille low on a wall.
fn louvre(f: &mut Facade, c: &Paint, x: f32, y: f32) {
    f.panel(x - 0.8, y, x + 0.8, y + 1.0, 0.03, c.dark);
    for i in 0..3 {
        let yy = y + 0.2 + 0.3 * i as f32;
        f.panel(x - 0.75, yy, x + 0.75, yy + 0.08, 0.04, c.steel);
    }
}

fn clerestory_span(d: &HallDesign, kit: &Kit) -> (f32, f32) {
    let y0 = (d.h * 0.4).max(2.4);
    (y0, (y0 + 1.6).min(d.h - kit.num("hall.band_h") - 0.5))
}

/// Street front: office part or a staff door, the sign, high windows.
/// Returns the stretch that is still free for gates.
#[allow(clippy::too_many_arguments)]
fn front(kit: &Kit, f: &mut Facade, d: &HallDesign, c: &Paint, len: f32, is_yard: bool, ex: &mut Extras, rng: &mut Rng) -> (f32, f32) {
    let hl = len / 2.0;
    if d.hall.trade == Trade::Market {
        market_front(f, d, c, len, ex, rng);
        ex.blocked.push((-hl, hl));
        return (0.0, 0.0);
    }
    let (mut lo, mut hi) = (-hl + 1.0, hl - 1.0);
    let band = kit.num("hall.band_h");
    if let Some(o) = d.office {
        let (x0, x1) = if o.low { (-hl, -hl + o.w) } else { (hl - o.w, hl) };
        office(kit, f, d, c, x0, x1, o.storeys, ex, rng);
        ex.blocked.push((x0, x1));
        if o.low {
            lo = x1 + 1.0;
        } else {
            hi = x0 - 1.0;
        }
    } else {
        let low = rng.chance(0.5);
        let x = if low { lo } else { hi };
        staff_door(f, c, x);
        ex.sockets.push(("socket_door".into(), [x, 0.0, 0.5]));
        ex.sockets.push(("socket_mailbox".into(), [if low { x + 1.0 } else { x - 1.0 }, 1.1, 0.05]));
        ex.blocked.push((x - 0.8, x + 0.8));
        if low {
            lo += 1.6;
        } else {
            hi -= 1.6;
        }
    }
    let free = hi - lo;
    let sign_h = kit.num("hall.sign_h");
    let sign_y = d.h - band - 0.35 - sign_h;
    let gates_h = if is_yard { kit.num("hall.dock_h") + kit.num("hall.gate_h") + 0.6 } else { 0.0 };
    let mid = (lo + hi) / 2.0;
    if free >= 4.0 && sign_y > gates_h.max(2.6) {
        let sw = (free * 0.5).clamp(3.0, 9.0);
        f.block(mid - sw / 2.0, sign_y, mid + sw / 2.0, sign_y + sign_h, 0.0, 0.14, c.sign, true);
        f.block(mid - sw / 2.0, sign_y - 0.12, mid + sw / 2.0, sign_y, 0.0, 0.17, c.band, true);
        ex.sockets.push(("socket_sign".into(), [mid, sign_y + sign_h / 2.0, 0.15]));
    } else {
        ex.sockets.push(("socket_sign".into(), [if free >= 1.0 { mid } else { 0.0 }, d.h - band / 2.0, 0.07]));
    }
    let (y0, y1) = clerestory_span(d, kit);
    let y1 = y1.min(sign_y - 0.5);
    if !is_yard && d.clerestory && free >= 3.0 && y1 - y0 >= 0.8 {
        window_band(f, c, lo + 0.3, hi - 0.3, y0, y1, 0.0);
        ex.blocked.push((lo + 0.2, hi - 0.2));
    }
    (lo, hi)
}

/// Office part: a lighter front standing out of the hall wall, a band of
/// windows per storey and the entrance under a canopy.
#[allow(clippy::too_many_arguments)]
fn office(kit: &Kit, f: &mut Facade, d: &HallDesign, c: &Paint, x0: f32, x1: f32, storeys: u8, ex: &mut Extras, rng: &mut Rng) {
    let sh = kit.num("hall.office_storey");
    let top = (f32::from(storeys) * sh + 0.3).min(d.h);
    let z = 0.3;
    f.block(x0, 0.0, x1, top, 0.0, z, c.office, false);
    f.block(x0 - 0.08, top - 0.3, x1 + 0.08, top + 0.06, 0.0, z + 0.12, c.band, true);
    f.block(x0 - 0.05, 0.0, x1 + 0.05, kit.num("hall.plinth_h"), 0.0, z + 0.08, c.plinth, false);
    let door_low = rng.chance(0.5);
    let dx = if door_low { x0 + 1.7 } else { x1 - 1.7 };
    for s in 0..storeys {
        let y0 = f32::from(s) * sh + 1.0;
        let (mut a, mut b) = (x0 + 0.6, x1 - 0.6);
        if s == 0 {
            if door_low {
                a = dx + 1.6;
            } else {
                b = dx - 1.6;
            }
        }
        if b - a >= 1.2 {
            window_band(f, c, a, b, y0, y0 + 1.4, z);
        }
    }
    // entrance: glazed double door, canopy, step
    f.panel(dx - 0.85, 0.0, dx + 0.85, 2.35, z + 0.03, c.dark);
    for s in [-1.0_f32, 1.0] {
        f.panel(dx + s * 0.42 - 0.36, 0.12, dx + s * 0.42 + 0.36, 2.25, z + 0.04, c.glass);
    }
    f.block(dx - 1.3, 2.5, dx + 1.3, 2.78, z, z + 1.1, c.band, true);
    f.block(dx - 1.1, 0.0, dx + 1.1, 0.12, 0.0, z + 0.6, c.ramp, false);
    ex.sockets.push(("socket_door".into(), [dx, 0.0, z + 0.6]));
    ex.sockets.push(("socket_mailbox".into(), [if door_low { dx + 1.2 } else { dx - 1.2 }, 1.1, z + 0.03]));
}

/// Front of a supermarket: glazed shop front, entrance portal with sliding
/// doors, a canopy over the pavement, a fascia in the house colour.
fn market_front(f: &mut Facade, d: &HallDesign, c: &Paint, len: f32, ex: &mut Extras, rng: &mut Rng) {
    let hl = len / 2.0;
    let fascia = (d.h - 1.4).max(3.0);
    let canopy = (fascia - 0.35).min(3.2);
    let px = rng.range(-0.25, 0.25) * len;
    let pw = 2.4_f32.min(hl - 0.5);
    f.relief(-hl, fascia, hl, d.h, 0.14, c.band);
    // portal with sliding doors
    let ph = (fascia + 0.5).min(d.h);
    f.block(px - pw, 0.0, px + pw, ph, 0.0, 0.8, c.band, false);
    let dw = (pw - 0.5).min(1.6);
    f.panel(px - dw, 0.0, px + dw, 2.6, 0.81, c.dark);
    for s in [-1.0_f32, 1.0] {
        f.panel(px + s * dw / 2.0 - dw / 2.0 + 0.08, 0.1, px + s * dw / 2.0 + dw / 2.0 - 0.08, 2.5, 0.82, c.glass);
    }
    // shop windows left and right of the portal
    let glass_top = (canopy - 0.3).min(3.0);
    for (a, b) in [(-hl + 1.2, px - pw - 0.6), (px + pw + 0.6, hl - 1.2)] {
        if b - a >= 2.0 {
            window_band(f, c, a, b, 0.6, glass_top, 0.0);
        }
    }
    f.block(-hl + 0.6, canopy, hl - 0.6, canopy + 0.3, 0.0, 1.6, c.office, true);
    // sign above the portal
    let sw = (len * 0.4).clamp(2.0, 7.0).min(2.0 * hl);
    let sx = px.clamp(-hl + sw / 2.0, hl - sw / 2.0);
    f.block(sx - sw / 2.0, fascia + 0.15, sx + sw / 2.0, d.h - 0.15, 0.14, 0.24, c.sign, true);
    ex.sockets.push(("socket_sign".into(), [sx, (fascia + d.h) / 2.0, 0.25]));
    ex.sockets.push(("socket_door".into(), [px, 0.0, 0.9]));
    ex.sockets.push(("socket_mailbox".into(), [(px + pw + 0.3).min(hl - 0.2), 1.1, 0.05]));
}

/// The side to the yard: loading docks on a ramp or with dock shelters,
/// drive-in gates, pallets, a staff door. Docks and gates start on a line
/// of the building grid (`hall.cell` from the wall's corner, `half` is
/// half the wall), so that the turning yard in front of them is whole
/// cells too.
#[allow(clippy::too_many_arguments)]
fn yard(kit: &Kit, seed: u64, f: &mut Facade, d: &HallDesign, c: &Paint, range: (f32, f32), half: f32, staff: bool, ex: &mut Extras, rng: &mut Rng) {
    let (lo, hi) = range;
    let cell = kit.num("hall.cell");
    // (on the next line where what follows still fits, else where it is)
    let on_cell = |x: f32, need: f32| Some(-half + ((x + half) / cell - 1e-3).ceil() * cell).filter(|&s| s + need <= hi + 1e-3).unwrap_or(x);
    let band = kit.num("hall.band_h");
    let (dock_h, reach, pitch) = (kit.num("hall.dock_h"), kit.num("hall.ramp_reach"), kit.num("hall.dock_pitch"));
    let gw = kit.num("hall.gate_w");
    let gh = kit.num("hall.gate_h").min(d.h - band - dock_h - 0.5);
    let want = usize::from(d.docks).min(((hi - lo) / pitch).floor().max(0.0) as usize);
    let mut x = if want > 0 { on_cell(lo, want as f32 * pitch) } else { lo };
    let n = usize::from(d.docks).min(((hi - x) / pitch).floor().max(0.0) as usize);
    let mut pallet_key = 0;
    let mut pallet = |f: &mut Facade, at: V3, rng: &mut Rng| {
        pallet_key += 1;
        let p = self::pallet(kit, seed, d.hall.key.wrapping_mul(64).wrapping_add(pallet_key));
        f.m.extend_placed(&p, &Place::at(at).yaw(rng.range(-0.12, 0.12)));
    };
    if n > 0 && gh >= 1.6 {
        let end = x + n as f32 * pitch;
        if d.ramp {
            f.block(x, 0.0, end, dock_h, 0.0, reach, c.ramp, false);
            f.block(x, dock_h - 0.28, end, dock_h - 0.06, reach, reach + 0.06, c.dark, true);
            for i in 0..2 {
                let s = end + 0.32 * i as f32;
                f.block(s, 0.0, s + 0.32, dock_h * (2 - i) as f32 / 3.0, 0.0, 1.1, c.ramp, false);
            }
            let cy = dock_h + gh + 0.4;
            if cy + 0.32 <= d.h {
                f.block(x - 0.2, cy, end + 0.2, cy + 0.3, 0.0, reach + 0.36, c.band, true);
            }
        }
        for i in 0..n {
            let gx = x + pitch * (i as f32 + 0.5);
            gate(f, c, gx, dock_h, gw, gh, d.ramp);
            if d.ramp {
                if rng.chance(0.65) {
                    pallet(f, [x + pitch * i as f32 + if i == 0 { 0.75 } else { 0.0 }, dock_h, 0.6], rng);
                }
                if rng.chance(0.3) {
                    pallet(f, [gx + rng.range(-0.4, 0.4), dock_h, reach - 0.7], rng);
                }
            } else {
                // dock shelter, bumpers and the leveller plate
                let (a, b) = (gx - gw / 2.0, gx + gw / 2.0);
                f.relief(a - 0.35, dock_h - 0.1, a, dock_h + gh + 0.35, 0.45, c.dark);
                f.relief(b, dock_h - 0.1, b + 0.35, dock_h + gh + 0.35, 0.45, c.dark);
                f.block(a, dock_h + gh, b, dock_h + gh + 0.35, 0.0, 0.45, c.dark, true);
                for s in [-1.0_f32, 1.0] {
                    let bx = gx + s * (gw / 2.0 - 0.35);
                    f.relief(bx - 0.12, dock_h - 0.55, bx + 0.12, dock_h - 0.1, 0.22, c.dark);
                }
                f.block(gx - 1.0, dock_h - 0.08, gx + 1.0, dock_h, 0.0, 0.5, c.steel, true);
            }
            ex.sockets.push((format!("socket_dock_{i}"), [gx, 0.0, if d.ramp { reach } else { 0.5 }]));
        }
        ex.blocked.push((x - 0.4, end + 0.8));
        x = end + 1.5;
    }
    x = on_cell(x, kit.num("hall.big_gate_w"));
    let bw = kit.num("hall.big_gate_w").min(hi - x - 0.4);
    let bh = kit.num("hall.big_gate_h").min(d.h - band - 0.4);
    // (a dock that found no room on the wall becomes a drive-in gate)
    let gates = if n == 0 && d.docks > 0 { d.big_gates.max(1) } else { d.big_gates };
    for g in 0..gates {
        if bw < 2.0 || x + bw > hi + 1e-3 {
            break;
        }
        gate(f, c, x + bw / 2.0, 0.0, bw, bh, true);
        ex.sockets.push((format!("socket_gate_{g}"), [x + bw / 2.0, 0.0, 0.3]));
        ex.blocked.push((x - 0.3, x + bw + 0.3));
        x += bw + 0.6;
        if x + 1.6 <= hi && rng.chance(0.7) {
            pallet(f, [x + 0.7, 0.0, 0.65], rng);
            ex.blocked.push((x, x + 1.4));
            x += 1.6;
        }
    }
    if staff && x + 1.6 <= hi {
        staff_door(f, c, hi - 0.3);
        ex.blocked.push((hi - 1.1, hi + 0.5));
    }
    if x + 4.5 <= hi {
        louvre(f, c, (x + hi) / 2.0, kit.num("hall.plinth_h") + 0.6);
        ex.blocked.push(((x + hi) / 2.0 - 0.9, (x + hi) / 2.0 + 0.9));
    }
}

/// A side without gates: high windows and ventilation grilles.
fn plain_side(f: &mut Facade, d: &HallDesign, c: &Paint, range: (f32, f32), ex: &mut Extras, rng: &mut Rng) {
    let (lo, hi) = range;
    if hi - lo < 3.0 {
        return;
    }
    if d.clerestory {
        let y0 = (d.h * 0.4).max(2.4);
        let y1 = (y0 + 1.6).min(d.h - 1.3);
        if y1 - y0 >= 0.8 {
            // one band per stretch of about 15 m, with wall between them
            let n = (((hi - lo) / 15.0).round() as usize).max(1);
            let cell = (hi - lo) / n as f32;
            for i in 0..n {
                let (a, b) = (lo + cell * i as f32 + 0.8, lo + cell * (i as f32 + 1.0) - 0.8);
                window_band(f, c, a, b, y0, y1, 0.0);
                ex.blocked.push((a - 0.1, b + 0.1));
            }
        }
    }
    let n = 1 + usize::from(hi - lo > 20.0);
    for i in 0..n {
        let x = if i == 0 { lo + rng.range(0.5, 1.5) } else { hi - rng.range(0.5, 1.5) };
        louvre(f, c, x, 0.9);
        ex.blocked.push((x - 0.9, x + 0.9));
    }
}

// ---------------------------------------------------------------- roofs

fn roof(kit: &Kit, m: &mut Mesh, d: &HallDesign, c: &Paint, rng: &mut Rng) {
    let (w, dd, h) = (d.hall.w, d.hall.d, d.h);
    let (hw, hd) = (w / 2.0, dd / 2.0);
    match d.roof {
        HallRoof::Flat => {
            // the rim of the body rises above the roof as its parapet
            prism(m, w, dd, corner(kit, d), -kit.num("hall.rim"), h, h + 0.03, d.roof_color, true);
            // ventilation units in a strip behind the front parapet
            let units = dd > 9.0;
            let strip = if units { 3.5 } else { 0.0 };
            if units {
                let n = ((w * dd / kit.num("hall.unit_area")).ceil() as usize).clamp(1, 6);
                let s = [1.0, 1.7, 2.3][usize::from(d.size)];
                let (ac, vent) = (town::ac_unit(kit), town::vent(kit, false));
                for i in 0..n {
                    let x = -hw + 2.0 + (i as f32 + rng.range(0.3, 0.7)) / n as f32 * (w - 4.0).max(0.0);
                    let piece = if rng.chance(0.65) { &ac } else { &vent };
                    m.extend_placed(piece, &Place::at([x, h + 0.1, hd - 2.4]).yaw(FRAC_PI_2 * rng.below(2) as f32).scaled([s, s, s]));
                }
            }
            // roof lights: strips along the depth on a grid
            let (ux, uz) = (w - 4.0, dd - 4.0 - strip);
            // solar rows on the back part of the roof, roof lights before them
            let mut uz = uz;
            if d.solar && ux >= 4.0 && uz >= 6.0 {
                let sd = (uz * 0.55).max(kit.num("estate.solar_row"));
                m.extend_placed(&crate::estate::solar_rows(kit, ux, sd), &Place::at([0.0, h + 0.03, -hd + 2.0 + sd / 2.0]));
                uz -= sd + 1.0;
            }
            let back = if d.solar { -hd + 2.0 + (dd - 4.0 - strip - uz) } else { -hd + 2.0 };
            if d.skylights && ux >= 3.0 && uz >= 3.0 {
                let pitch = kit.num("hall.skylight_pitch");
                let nx = ((ux / pitch).round() as usize).clamp(1, 6);
                let nz = ((uz / (pitch * 1.5)).round() as usize).clamp(1, 5);
                let (cx, cz) = (ux / nx as f32, uz / nz as f32);
                for i in 0..nx {
                    for j in 0..nz {
                        let x = -hw + 2.0 + cx * (i as f32 + 0.5);
                        let z = back + cz * (j as f32 + 0.5);
                        let (sx, sz) = ((cx * 0.25).min(0.9), cz * 0.32);
                        m.cuboid([x - sx, h, z - sz], [x + sx, h + 0.32, z + sz], c.glass, false);
                    }
                }
            }
        }
        HallRoof::Sawtooth => {
            let n = ((dd / kit.num("hall.tooth_len")).round() as usize).clamp(1, 14);
            let tl = dd / n as f32;
            let th = kit.num("hall.tooth_h").min(tl * 0.4);
            for i in 0..n {
                let (z0, z1) = (-hd + tl * i as f32, -hd + tl * (i as f32 + 1.0));
                let center = [0.0, h - 1.0, (z0 + z1) / 2.0];
                m.convex_quad([[-hw, h + th, z0], [hw, h + th, z0], [hw, h, z1], [-hw, h, z1]], center, d.roof_color);
                for x in [-hw, hw] {
                    m.convex_tri([x, h, z0], [x, h + th, z0], [x, h, z1], center, d.wall);
                }
                // the glazed face looks to the back
                let mut f = Facade::new();
                f.panel(-hw, 0.0, hw, th, 0.0, c.office);
                f.panel(-hw + 0.4, 0.25, hw - 0.4, th - 0.18, 0.02, c.glass);
                let bars = ((w / 3.0).round() as usize).clamp(1, 12);
                for b in 1..bars {
                    let x = -hw + w * b as f32 / bars as f32;
                    f.panel(x - 0.05, 0.25, x + 0.05, th - 0.18, 0.03, c.office);
                }
                f.place(m, PI, [0.0, h, z0]);
                // a chunky cap along the top of the tooth
                m.bevel_box([-hw - 0.2, h + th - 0.12, z0 - 0.22], [hw + 0.2, h + th + 0.2, z0 + 0.3], 0.08, c.band, true);
            }
        }
        HallRoof::Gable => {
            // ridge along the longer side, built with the ridge on x
            let along_x = w >= dd;
            let (l, s) = if along_x { (w, dd) } else { (dd, w) };
            let (hl, hs) = (l / 2.0, s / 2.0);
            let pitch = kit.num("hall.gable_pitch");
            let rise = hs * pitch;
            let over = 0.5;
            let center = [0.0, rise / 3.0, 0.0];
            let mut r = Mesh::new();
            for sx in [-1.0_f32, 1.0] {
                r.convex_tri([sx * hl, 0.0, -hs], [sx * hl, 0.0, hs], [sx * hl, rise, 0.0], center, d.wall);
            }
            for sz in [-1.0_f32, 1.0] {
                let (ez, ey) = (sz * (hs + over), -over * pitch);
                r.convex_quad([[-hl - over, ey, ez], [hl + over, ey, ez], [hl + over, rise, 0.0], [-hl - over, rise, 0.0]], center, d.roof_color);
                r.bevel_box([-hl - over, ey - 0.3, ez.min(ez - sz * 0.35)], [hl + over, ey + 0.04, ez.max(ez - sz * 0.35)], 0.08, c.band, true);
                if d.solar && sz > 0.0 {
                    // modules on this slope, lifted off the cladding
                    let n = (((l - 2.0) / 2.0).floor() as usize).clamp(1, 12);
                    let cell = (l - 2.0) / n as f32;
                    let at = |x: f32, u: f32| [x, rise * (1.0 - u) + 0.14, sz * hs * u];
                    let panel = kit.color("estate.solar");
                    let rows = (((hs * 0.75) / 2.0).floor() as usize).clamp(1, 5);
                    for k in 0..rows {
                        let (u0, u1) = (0.12 + 0.75 * k as f32 / rows as f32, 0.12 + 0.75 * (k as f32 + 0.95) / rows as f32);
                        for i in 0..n {
                            let (a, b) = (-hl + 1.0 + cell * i as f32 + 0.06, -hl + 1.0 + cell * (i as f32 + 1.0) - 0.06);
                            r.convex_quad([at(a, u0), at(b, u0), at(b, u1), at(a, u1)], center, panel);
                        }
                    }
                } else if d.skylights {
                    let n = ((l / 9.0).round() as usize).clamp(1, 6);
                    let cell = l / n as f32;
                    let at = |x: f32, u: f32| [x, rise * (1.0 - u) + 0.05, sz * hs * u];
                    for i in 0..n {
                        let (a, b) = (-hl + cell * (i as f32 + 0.2), -hl + cell * (i as f32 + 0.8));
                        r.convex_quad([at(a, 0.3), at(b, 0.3), at(b, 0.62), at(a, 0.62)], center, c.glass);
                    }
                }
            }
            let vents = ((l / 12.0).round() as usize).clamp(1, 5);
            for i in 0..vents {
                let x = -hl + l * (i as f32 + 0.5) / vents as f32;
                r.cuboid([x - 0.6, rise - 0.15, -0.35], [x + 0.6, rise + 0.4, 0.35], c.steel, false);
            }
            m.extend_placed(&r, &Place::at([0.0, h, 0.0]).yaw(if along_x { 0.0 } else { FRAC_PI_2 }));
        }
        HallRoof::Barrel => {
            // arch across the shorter side, thick arches at both ends
            let along_x = w >= dd;
            let (l, s) = if along_x { (w, dd) } else { (dd, w) };
            let (hl, hs) = (l / 2.0, s / 2.0);
            let rise = (hs * kit.num("hall.barrel_rise")).min(kit.num("hall.barrel_max"));
            let (over, t) = (0.4, 0.45);
            let n = 8;
            let at = |i: usize, grow: f32| {
                let a = -FRAC_PI_2 + PI * i as f32 / n as f32;
                [(hs + 0.3 + grow) * a.sin(), (rise + grow) * a.cos() - 0.05]
            };
            let center = [0.0, -1.0, 0.0];
            let mut r = Mesh::new();
            for i in 0..n {
                let (p, q) = (at(i, 0.0), at(i + 1, 0.0));
                r.convex_quad([[-hl - over, p[1], p[0]], [hl + over, p[1], p[0]], [hl + over, q[1], q[0]], [-hl - over, q[1], q[0]]], center, d.roof_color);
                let (po, qo) = (at(i, t), at(i + 1, t));
                for sx in [-1.0_f32, 1.0] {
                    let (x0, x1) = (sx * (hl + over), sx * (hl + over - 0.7));
                    // end wall under the arch, the face of the arch and its back
                    r.convex_tri([sx * hl, 0.0, 0.0], [sx * hl, p[1].max(0.0), p[0]], [sx * hl, q[1].max(0.0), q[0]], [0.0, 0.5, 0.0], d.wall);
                    r.convex_quad([[x0, p[1], p[0]], [x0, q[1], q[0]], [x0, qo[1], qo[0]], [x0, po[1], po[0]]], [0.0, p[1], p[0]], c.band);
                    r.convex_quad([[x0, po[1], po[0]], [x0, qo[1], qo[0]], [x1, qo[1], qo[0]], [x1, po[1], po[0]]], center, c.band);
                    r.convex_quad([[x1, p[1], p[0]], [x1, q[1], q[0]], [x1, qo[1], qo[0]], [x1, po[1], po[0]]], [sx * (hl + over + 5.0), p[1], p[0]], c.band);
                }
            }
            m.extend_placed(&r, &Place::at([0.0, h, 0.0]).yaw(if along_x { 0.0 } else { FRAC_PI_2 }));
        }
    }
}

/// Round extraction fans along the middle of a flat or saw-tooth roof, on
/// the ridge of a gable or barrel roof.
fn fans(kit: &Kit, m: &mut Mesh, d: &HallDesign) {
    if d.fans == 0 || d.hall.w.min(d.hall.d) < 10.0 {
        return;
    }
    let (w, dd) = (d.hall.w, d.hall.d);
    let along_x = w >= dd;
    let l = if along_x { w } else { dd };
    let (y, shift) = match d.roof {
        HallRoof::Flat => (d.h + 0.03, dd * 0.12),
        HallRoof::Sawtooth => (d.h + kit.num("hall.tooth_h").min(dd / 3.0) * 0.5, 0.0),
        HallRoof::Gable => (d.h + (w.min(dd) / 2.0) * kit.num("hall.gable_pitch") - 0.1, 0.0),
        HallRoof::Barrel => (d.h + ((w.min(dd) / 2.0) * kit.num("hall.barrel_rise")).min(kit.num("hall.barrel_max")) - 0.1, 0.0),
    };
    // the saw-tooth roof and the solar rows want the fans off the middle
    let fan = crate::estate::roof_fan(kit);
    let n = usize::from(d.fans);
    for i in 0..n {
        let t = -l / 2.0 + l * (i as f32 + 0.5) / n as f32 + l * 0.08;
        let at = if along_x { [t, y, shift] } else { [shift, y, t] };
        m.extend_placed(&fan, &Place::at(at));
    }
}

/// Factory stacks at the back corners, rising through the roof.
fn stacks(kit: &Kit, m: &mut Mesh, d: &HallDesign, rng: &mut Rng) {
    let (hw, hd) = (d.hall.w / 2.0, d.hall.d / 2.0);
    let r = kit.num("hall.stack_r").min(hw.min(hd) * 0.3);
    let (body, band) = (kit.color("hall.stack"), kit.color("hall.stack_band"));
    for i in 0..d.stacks {
        let side = if (i == 0) == (d.hall.yard == Side::Left) { -1.0 } else { 1.0 };
        let (x, z) = (side * (hw - r - 0.8), -hd + r + 0.8);
        let height = kit.num("hall.stack_h") * rng.range(0.85, 1.3);
        let (y0, top_r) = (d.h - 0.5, r * 0.62);
        m.cylinder([x, y0, z], r, top_r, height, 8, body, true);
        m.cylinder([x, y0, z], r * 1.25, r * 1.2, 1.4, 8, band, true);
        for k in 0..2 {
            let t = 0.86 + 0.08 * k as f32;
            let rr = r + (top_r - r) * t + 0.05;
            m.cylinder([x, y0 + height * t, z], rr, rr, 0.22, 8, band, true);
        }
        let name = if i == 0 { "socket_smoke".to_string() } else { format!("socket_smoke_{}", i + 1) };
        m.socket(&name, [x, y0 + height, z], [0.0, 1.0, 0.0]);
    }
}

// ---------------------------------------------------------------- yard props

/// A pallet (1.2 by 0.8 m), empty or stacked with boxes.
pub fn pallet(kit: &Kit, seed: u64, key: u64) -> Mesh {
    let mut rng = Rng::for_object(seed, "pallet", &[key]);
    let wood = kit.color("hall.pallet");
    let mut m = Mesh::new();
    for x in [-0.6, -0.05, 0.5] {
        m.cuboid([x, 0.0, -0.4], [x + 0.1, 0.1, 0.4], wood, false);
    }
    m.cuboid([-0.6, 0.1, -0.4], [0.6, 0.14, 0.4], wood, true);
    let layers = rng.below(4);
    let mut y = 0.14;
    for _ in 0..layers {
        let h = rng.range(0.3, 0.5);
        let (ix, iz) = (rng.range(0.02, 0.12), rng.range(0.02, 0.08));
        m.cuboid([-0.6 + ix, y, -0.4 + iz], [0.6 - ix, y + h, 0.4 - iz], *rng.pick(kit.colors("hall.boxes")), false);
        y += h;
    }
    m
}

/// Shelter for shopping trolleys on a supermarket car park: posts, a
/// glazed roof, a rail and a row of trolleys. 2.6 m wide, 5 m deep.
pub fn trolley_shelter(kit: &Kit) -> Mesh {
    let (steel, glass, dark) = (kit.color("hall.steel"), kit.color("hall.glass"), kit.color("hall.dark"));
    let mut m = Mesh::new();
    let (hw, hd, h) = (1.3, 2.5, 2.3);
    for x in [-hw, hw] {
        for z in [-hd, hd] {
            m.beam([x, 0.0, z], [x, h, z], 0.08, steel);
        }
        m.beam([x, h, -hd], [x, h, hd], 0.08, steel);
        m.beam([x, 0.9, -hd], [x, 0.9, hd - 1.2], 0.05, steel);
    }
    m.cuboid([-hw - 0.15, h + 0.04, -hd - 0.15], [hw + 0.15, h + 0.1, hd + 0.15], glass, true);
    m.cuboid([-hw, 0.9, -hd - 0.02], [hw, h, -hd + 0.02], glass, true);
    for row in 0..2 {
        let x = -0.55 + 1.1 * row as f32;
        for i in 0..4 {
            let z = -hd + 0.6 + 0.55 * i as f32;
            m.cuboid([x - 0.28, 0.45, z], [x + 0.28, 0.95, z + 0.5], steel, true);
            m.cuboid([x - 0.28, 0.12, z + 0.05], [x + 0.28, 0.18, z + 0.45], dark, true);
        }
    }
    m
}
