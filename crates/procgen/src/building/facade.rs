//! Parametric facade parts: windows with frame, sill and head, doors with a
//! leaf of their own, shop fronts, bands, bay windows, balconies, flower
//! boxes, awnings, hanging signs, downpipes, lesenes and wall anchors.
//!
//! Every part draws into a [`Facade`]: one wall in its own frame, x along
//! the wall seen from outside, y up, the wall surface at z = 0 and +z out of
//! the house.

use super::spec::{Bars, Head, Railing, Shop, ShopStyle, Window};
use crate::kit::Kit;
use crate::mesh::{Mesh, Place, V3};
use std::f32::consts::FRAC_PI_2;

/// Parts of one wall in its own frame.
pub(crate) struct Facade {
    pub(crate) m: Mesh,
    /// Door leaves: mesh in the leaf frame, hinge on the wall, main door.
    pub(crate) leaves: Vec<(Mesh, V3, bool)>,
    /// Windows sit in openings of the wall (`x0, y0, x1, y1`) that
    /// [`Facade::wall`] leaves out; without, they lie on a wall drawn
    /// elsewhere.
    pub(crate) recess: bool,
    pub(crate) holes: Vec<[f32; 4]>,
    /// Mortar courses on the wall: colour and spacing.
    pub(crate) courses: Option<(u8, f32)>,
    /// Courses start at this height (above a stone ground floor).
    pub(crate) course_from: f32,
}


impl Facade {
    pub(crate) fn new() -> Self {
        Self { m: Mesh::new(), leaves: Vec::new(), recess: false, holes: Vec::new(), courses: None, course_from: 0.0 }
    }

    /// A facade whose windows sit in openings of its own wall.
    pub(crate) fn recessed() -> Self {
        Self { recess: true, ..Self::new() }
    }

    /// The wall surface from (`x0`, `y0`) to (`x1`, `y1`) at depth 0,
    /// leaving out the openings inside it: horizontal bands between the
    /// tops and bottoms of the openings, each split round the openings that
    /// cross it.
    pub(crate) fn wall(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: u8) {
        self.wall_at(x0, y0, x1, y1, 0.0, color);
    }

    /// As [`Facade::wall`], at depth `z` (a cladding in front of the wall).
    pub(crate) fn wall_at(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, z: f32, color: u8) {
        let eps = 1e-4;
        let holes: Vec<[f32; 4]> = self.holes.iter().copied().filter(|h| h[0] > x0 - eps && h[2] < x1 + eps && h[1] > y0 - eps && h[3] < y1 + eps).collect();
        let mut ys: Vec<f32> = vec![y0, y1];
        ys.extend(holes.iter().flat_map(|h| [h[1], h[3]]));
        ys.sort_by(f32::total_cmp);
        ys.dedup_by(|a, b| (*a - *b).abs() < eps);
        for band in ys.windows(2) {
            let (ya, yb) = (band[0], band[1]);
            if yb - ya < eps {
                continue;
            }
            let mut cut: Vec<[f32; 2]> = holes.iter().filter(|h| h[1] <= ya + eps && h[3] >= yb - eps).map(|h| [h[0], h[2]]).collect();
            cut.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut x = x0;
            for c in cut.iter().chain(std::iter::once(&[x1, x1])) {
                if c[0] - x > eps {
                    self.panel(x, ya, c[0], yb, z, color);
                    self.course_lines(x, ya, c[0], yb, z);
                }
                x = x.max(c[1]);
            }
        }
    }

    /// An opening `depth` deep: left out of the wall, its four sides drawn
    /// in `side` (the sill in `sill`). Without recess (far view) nothing.
    pub(crate) fn opening(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, depth: f32, side: u8, sill: u8) {
        if !self.recess {
            return;
        }
        self.holes.push([x0, y0, x1, y1]);
        let r = depth;
        self.m.quad([x0, y0, 0.0], [x0, y0, -r], [x0, y1, -r], [x0, y1, 0.0], side);
        self.m.quad([x1, y0, -r], [x1, y0, 0.0], [x1, y1, 0.0], [x1, y1, -r], side);
        self.m.quad([x0, y1, 0.0], [x0, y1, -r], [x1, y1, -r], [x1, y1, 0.0], side);
        if y0 > 1e-3 {
            self.m.quad([x0, y0, -r], [x0, y0, 0.0], [x1, y0, 0.0], [x1, y0, -r], sill);
        }
    }

    /// Everything of `inner` set `depth` back into the wall (glass, frames
    /// and leaves behind an opening).
    pub(crate) fn set_back(&mut self, inner: Facade, depth: f32) {
        self.m.extend_placed(&inner.m, &Place::at([0.0, 0.0, -depth]));
        for (mesh, hinge, main) in inner.leaves {
            self.leaves.push((mesh, [hinge[0], hinge[1], hinge[2] - depth], main));
        }
    }

    /// Mortar courses over a stretch of wall, if the facade has them: thin
    /// dark lines at every multiple of the spacing, a hair in front.
    pub(crate) fn course_lines(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, z: f32) {
        let Some((col, step)) = self.courses else { return };
        let y0 = y0.max(self.course_from);
        let t = 0.022;
        let mut k = (y0 / step).ceil() as i32;
        while (k as f32) * step + t <= y1 {
            let y = k as f32 * step;
            if y > y0 + 1e-3 {
                self.panel(x0, y, x1, y + t, z + 0.004, col);
            }
            k += 1;
        }
    }

    /// A door leaf `w` by `h` hinged at (`x`, `y`): a thin slab in `color`
    /// with inset panels (`insets`: bottom and top, colour) on its face.
    pub(crate) fn leaf(&mut self, x: f32, y: f32, w: f32, h: f32, color: u8, insets: &[(f32, f32, u8)], main: bool) {
        self.leaf_with(x, y, w, h, color, insets, main, 0.12, None);
    }

    /// As [`Facade::leaf`], with the side rim of the insets `rim` wide and
    /// a bar handle (colour) on the side away from the hinge.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn leaf_with(&mut self, x: f32, y: f32, w: f32, h: f32, color: u8, insets: &[(f32, f32, u8)], main: bool, rim: f32, handle: Option<u8>) {
        let mut m = Mesh::new();
        m.cuboid([0.0, 0.0, -0.02], [w, h, 0.03], color, false);
        for &(a, b, col) in insets {
            m.quad([rim, a, 0.045], [w - rim, a, 0.045], [w - rim, b, 0.045], [rim, b, 0.045], col);
        }
        if let Some(col) = handle {
            let hx = w - rim * 0.5;
            m.cuboid([hx - 0.02, 0.85, 0.03], [hx + 0.02, 1.25, 0.08], col, false);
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

    /// As [`Facade::block`], with the top front edge chamfered by `b`: the
    /// edge that catches the sun on sills and cornices.
    pub(crate) fn bevel_block(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, z0: f32, z1: f32, b: f32, color: u8, bottom: bool) {
        let b = b.min((y1 - y0) * 0.5).min((z1 - z0) * 0.5);
        if b <= 0.0 {
            self.block(x0, y0, x1, y1, z0, z1, color, bottom);
            return;
        }
        self.panel(x0, y0, x1, y1 - b, z1, color);
        self.m.quad([x0, y1 - b, z1], [x1, y1 - b, z1], [x1, y1, z1 - b], [x0, y1, z1 - b], color);
        self.m.quad([x0, y1, z1 - b], [x1, y1, z1 - b], [x1, y1, z0], [x0, y1, z0], color);
        for (x, flip) in [(x0, false), (x1, true)] {
            // the end: a pentagon fanned from its back bottom corner
            let pts = [[x, y0, z0], [x, y0, z1], [x, y1 - b, z1], [x, y1, z1 - b], [x, y1, z0]];
            for k in 1..4 {
                if flip {
                    self.m.tri(pts[0], pts[k], pts[k + 1], color);
                } else {
                    self.m.tri(pts[0], pts[k + 1], pts[k], color);
                }
            }
        }
        if bottom {
            self.m.quad([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1], color);
        }
    }

    /// Thin ledge standing `depth` out of the wall: front and top, the
    /// underside on request; its ends are too small to see.
    pub(crate) fn ledge(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, depth: f32, bottom: bool, color: u8) {
        self.panel(x0, y0, x1, y1, depth, color);
        self.m.quad([x0, y1, depth], [x1, y1, depth], [x1, y1, 0.0], [x0, y1, 0.0], color);
        if bottom {
            self.m.quad([x0, y0, 0.0], [x1, y0, 0.0], [x1, y0, depth], [x0, y0, depth], color);
        }
    }

    /// Back face of a free-standing block (seen from behind the wall).
    pub(crate) fn back(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, z: f32, color: u8) {
        self.m.quad([x1, y0, z], [x0, y0, z], [x0, y1, z], [x1, y1, z], color);
    }

    /// Box standing `depth` out of the wall.
    pub(crate) fn relief(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, depth: f32, color: u8) {
        self.block(x0, y0, x1, y1, 0.0, depth, color, false);
    }

    /// Flat polygon (convex, counter-clockwise seen from outside) at depth `z`.
    pub(crate) fn poly(&mut self, pts: &[[f32; 2]], z: f32, color: u8) {
        for i in 1..pts.len().saturating_sub(1) {
            self.m.tri([pts[0][0], pts[0][1], z], [pts[i][0], pts[i][1], z], [pts[i + 1][0], pts[i + 1][1], z], color);
        }
    }

    pub(crate) fn place(self, into: &mut Mesh, yaw: f32, at: V3) {
        self.place_with_doors(into, yaw, at, &mut Vec::new());
    }

    /// As `place`; door leaves go to `doors` instead of into the mesh.
    pub(crate) fn place_with_doors(self, into: &mut Mesh, yaw: f32, at: V3, doors: &mut Vec<super::DoorLeaf>) {
        let wall = Place::at(at).yaw(yaw);
        into.extend_placed(&self.m, &wall);
        for (mesh, hinge, main) in self.leaves {
            doors.push(super::DoorLeaf { mesh, hinge: wall.apply(hinge), yaw, open_yaw: FRAC_PI_2 * 0.95, main });
        }
    }
}

/// Strengths of the soft shading baked into the vertices of a near facade
/// (`house.ao_*`): how much darker a corner gets, 0 = not at all.
#[derive(Clone, Debug)]
pub(crate) struct Ao {
    /// Window and door reveals, at their back.
    pub reveal: f32,
    /// Undersides of cornices, sills, slabs and corbels.
    pub soffit: f32,
    /// The wall right under something standing out, and how far down.
    pub under: f32,
    pub under_reach: f32,
    /// The foot of the wall, and how high up.
    pub foot: f32,
    pub foot_h: f32,
    /// Inner corners where a bay or pier meets the wall, and how far out.
    pub corner: f32,
    pub corner_reach: f32,
    /// Everything facing the street under a sloping canopy (an awning).
    pub canopy: f32,
}

impl Ao {
    pub(crate) fn new(kit: &Kit) -> Self {
        let n = |k: &str| kit.num(&format!("house.ao_{k}"));
        Ao {
            reveal: n("reveal"),
            soffit: n("soffit"),
            under: n("under"),
            under_reach: n("under_reach"),
            foot: n("foot"),
            foot_h: n("foot_h"),
            corner: n("corner"),
            corner_reach: n("corner_reach"),
            canopy: n("canopy"),
        }
    }
}

impl Facade {
    /// Bakes soft shading into the vertices built since `start`: reveals
    /// darker towards their back, undersides of everything standing out,
    /// the wall right under it and at its foot, and the wall beside a bay's
    /// sides. Works in the facade frame (wall at z = 0), so call it before
    /// the facade is placed or set out.
    pub(crate) fn ambient_occlusion(&mut self, start: usize, ao: &Ao, reveal: f32) {
        let m = &mut self.m;
        // what stands out: fronts more than 4 cm out of the wall (their
        // bottom edge and reach), and sides of a bay (x, y range, reach)
        let mut over: Vec<[f32; 4]> = Vec::new();
        let mut sides: Vec<[f32; 4]> = Vec::new();
        // sloping canopies facing up and out: x range, lowest y, reach
        let mut canopies: Vec<[f32; 4]> = Vec::new();
        for t in (start..m.positions.len()).step_by(3) {
            let (p, n) = (&m.positions[t..t + 3], m.normals[t]);
            let lo = |k: usize| p.iter().map(|v| v[k]).fold(f32::MAX, f32::min);
            let hi = |k: usize| p.iter().map(|v| v[k]).fold(f32::MIN, f32::max);
            if n[1] > 0.2 && n[1] < 0.95 && n[2] > 0.2 && lo(2) > 0.04 && hi(2) - lo(2) > 1.0 && hi(0) - lo(0) > 1.0 {
                canopies.push([lo(0), hi(0), lo(1), hi(2)]);
            }
            if n[2] > 0.9 && lo(2) > 0.04 {
                over.push([lo(0), hi(0), lo(1), lo(2)]);
            } else if n[0].abs() > 0.9 && lo(2) > -1e-3 && hi(2) > 0.2 && hi(1) - lo(1) > 0.5 {
                sides.push([lo(0), lo(1), hi(1), hi(2)]);
            }
        }
        let eps = 1e-3;
        m.set_shade(start, |p, n| {
            let mut s: f32 = 1.0;
            if n[2] > 0.9 && p[2].abs() < 0.01 {
                // the wall itself
                if p[1] < ao.foot_h {
                    s = s.min(1.0 - ao.foot * (1.0 - p[1] / ao.foot_h));
                }
                for c in &over {
                    let below = c[2] - p[1];
                    if p[0] > c[0] - eps && p[0] < c[1] + eps && below > -0.15 && below < ao.under_reach {
                        let reach = (c[3] / 0.3).min(1.0);
                        s = s.min(1.0 - ao.under * reach * (1.0 - below.max(0.0) / ao.under_reach));
                    }
                }
                for c in &sides {
                    let off = (p[0] - c[0]).abs();
                    if off < ao.corner_reach && p[1] > c[1] - eps && p[1] < c[2] + eps {
                        s = s.min(1.0 - ao.corner * (1.0 - off / ao.corner_reach));
                    }
                }
            } else if n[2].abs() < 0.5 && p[2] < -1e-3 && reveal > 0.0 {
                // a reveal: lighter at the wall, darker at its back
                s = 1.0 - ao.reveal * (-p[2] / reveal).min(1.0);
            } else if n[1] < -0.3 && p[2] > 0.01 {
                // undersides, flat or sloping (awnings)
                s = 1.0 - ao.soffit;
            } else if n[0].abs() > 0.9 && p[2] < 0.05 && p[2] > -1e-3 {
                // the side of something standing out, where it meets the wall
                s = 1.0 - ao.corner * 0.5;
            }
            if n[2] > 0.9 && canopies.iter().any(|c| p[0] > c[0] - eps && p[0] < c[1] + eps && p[1] < c[2] - eps && p[2] < c[3] - 0.05) {
                s *= 1.0 - ao.canopy;
            }
            s
        });
    }
}

/// The colours of one house as palette indices.
#[derive(Clone, Debug)]
pub(crate) struct Paint {
    pub wall: u8,
    pub party: u8,
    pub ground: u8,
    pub trim: u8,
    pub stone: u8,
    pub surround: u8,
    pub detail: u8,
    pub roof: u8,
    pub frame: u8,
    pub bars: u8,
    pub glass: u8,
    pub door: u8,
    pub door_frame: u8,
    /// Frame of a classic shop front: the door frame colour where a house
    /// gives one, else the door's.
    pub shop_frame: u8,
    pub hood: u8,
    pub accent: u8,
    pub fascia: Option<u8>,
    pub courses: Option<u8>,
    pub rail: u8,
    /// Shelves in a shop window.
    pub shelf: u8,
    /// Light glint across a pane.
    pub glint: u8,
    /// Width of the chamfer on sills and cornices.
    pub chamfer: f32,
    /// Pattern on the panes and its tile size, once the pattern module has one.
    pub glass_pattern: Option<(crate::pattern::Pattern, f32)>,
    pub flowers: Vec<u8>,
    /// Soft shading of the near facades.
    pub ao: Ao,
    pub dark: u8,
    pub wood: u8,
    pub leaf: u8,
    pub step: u8,
    pub coping: u8,
    pub goods: u8,
    pub emblem: u8,
    /// Board of a hanging sign, inside its rim.
    pub sign_board: u8,
    /// Width of the bars of iron railings and of balusters.
    pub bar: f32,
    pub baluster: f32,
    /// Half the width of a window's glazing bars.
    pub bar_w: f32,
    /// Height of balcony railings.
    pub rail_h: f32,
    /// Height and reach of window sills.
    pub sill: (f32, f32),
    /// Depth of a shop room behind its display window and its back wall,
    /// floor and ceiling colours.
    pub shop_room: f32,
    pub room: [u8; 3],
    /// Spacing of the blooms in a flower box.
    pub bloom_step: f32,
    /// Depth of window reveals and of door and shop openings.
    pub reveal: f32,
    pub door_reveal: f32,
    /// The sides of the openings: the wall a shade darker, as they lie in
    /// the shade of the opening.
    pub reveal_side: u8,
}

impl Paint {
    pub(crate) fn new(kit: &Kit, c: &super::spec::Colors) -> Paint {
        let id = |name: &str| kit.palette.index(name).unwrap_or_else(|| panic!("house colour '{name}' is not in the palette"));
        let wall = id(&c.wall);
        let trim = id(&c.trim);
        Paint {
            wall,
            party: c.party_wall.as_deref().map_or(wall, id),
            ground: c.ground.as_deref().map_or(wall, id),
            trim,
            stone: c.stone.as_deref().map_or(trim, id),
            surround: c.surround.as_deref().or(c.stone.as_deref()).map_or(trim, id),
            detail: c.detail.as_deref().map_or_else(|| kit.darker(wall, 1), id),
            roof: id(&c.roof),
            frame: id(&c.frame),
            bars: id(c.bars.as_ref().unwrap_or(&c.frame)),
            glass: id(&c.glass),
            door: id(&c.door),
            door_frame: id(c.door_frame.as_ref().unwrap_or(&c.frame)),
            shop_frame: id(c.door_frame.as_ref().unwrap_or(&c.door)),
            hood: c.hood.as_deref().map_or(trim, id),
            accent: id(&c.accent),
            fascia: c.fascia.as_deref().map(id),
            courses: c.courses.as_deref().map(id),
            rail: id(&c.rail),
            glint: kit.color("house.glint"),
            shelf: kit.color("house.shelf"),
            chamfer: kit.num("house.chamfer"),
            glass_pattern: pattern_of(kit, "house.pattern_glass").map(|p| (p, kit.num(&format!("pattern.{}.tile_m", p.key())))),
            flowers: if c.flowers.is_empty() { kit.colors("house.flowers").to_vec() } else { c.flowers.iter().map(|f| id(f)).collect() },
            dark: kit.color("house.dark"),
            wood: kit.color("house.wood"),
            leaf: kit.color("house.leaf"),
            step: kit.color("house.step"),
            coping: kit.color("roof.coping"),
            goods: kit.color("house.goods"),
            emblem: kit.color("house.emblem"),
            sign_board: kit.color("house.sign_board"),
            bar: kit.num("house.rail_bar"),
            baluster: kit.num("house.baluster"),
            bar_w: kit.num("house.glazing_bar") / 2.0,
            rail_h: kit.num("house.rail_h"),
            sill: (kit.num("house.sill_h"), kit.num("house.sill_reach")),
            shop_room: kit.num("house.shop_room"),
            room: [c.shop_room.as_deref().map_or_else(|| kit.color("house.room_back"), id), kit.color("house.room_floor"), kit.color("house.room_ceiling")],
            bloom_step: kit.num("house.bloom_step"),
            reveal: kit.num("house.reveal"),
            door_reveal: kit.num("house.door_reveal"),
            // the reveals take their depth from the shading (`house.ao_reveal`)
            reveal_side: wall,
            ao: Ao::new(kit),
        }
    }
}

/// A window with its bottom edge at `y0`. With `simple` only the pane.
pub(crate) fn window(f: &mut Facade, c: &Paint, x: f32, y0: f32, w: &Window, simple: bool) {
    let (x0, x1, y1) = (x - w.w / 2.0, x + w.w / 2.0, y0 + w.h);
    if simple {
        f.panel(x0, y0, x1, y1, 0.03, c.glass);
        return;
    }
    let fr = w.frame;
    // in an opening: reveals back to the glass, the frame in the opening;
    // on a wall drawn elsewhere: the glass on the wall, the frame proud
    let (back, depth) = if f.recess {
        let r = c.reveal;
        f.opening(x0, y0, x1, y1, r, c.reveal_side, c.trim);
        (-r, -r + 0.06)
    } else {
        (0.0, 0.07)
    };
    let bz = back + 0.012;
    let start = f.m.positions.len();
    f.panel(x0, y0, x1, y1, bz, c.glass);
    if let Some((p, tile)) = c.glass_pattern {
        // one tile over the whole pane, its top row at the top
        f.m.set_pattern(start, p, |q, _| [(q[0] - x0) / w.w * tile, (y1 - q[1]) / w.h * tile]);
    }
    glint(f, c, x0, y0, x1, y1, bz + 0.004);
    if fr > 0.0 {
        // the frame inside the opening: a ring of four flat sides with the
        // edges into the glass
        let col = c.frame;
        let (ix0, ix1, iy0, iy1) = if f.recess { (x0 + fr, x1 - fr, y0 + fr, y1 - fr) } else { (x0, x1, y0, y1) };
        let (ox0, ox1, oy0, oy1) = if f.recess { (x0, x1, y0, y1) } else { (x0 - fr, x1 + fr, y0 - fr * 0.5, y1 + fr) };
        f.panel(ox0, oy0, ix0, oy1, depth, col);
        f.panel(ix1, oy0, ox1, oy1, depth, col);
        f.panel(ix0, iy1, ix1, oy1, depth, col);
        f.panel(ix0, oy0, ix1, iy0, depth, col);
        // in a reveal the frame's inner edges are under 5 cm and lie in its
        // shade: not worth their triangles
        if !f.recess {
            f.m.quad([ix0, iy0, depth], [ix0, iy0, bz], [ix0, iy1, bz], [ix0, iy1, depth], col);
            f.m.quad([ix1, iy0, bz], [ix1, iy0, depth], [ix1, iy1, depth], [ix1, iy1, bz], col);
            f.m.quad([ix0, iy1, depth], [ix1, iy1, depth], [ix1, iy1, bz], [ix0, iy1, bz], col);
        }
    }
    if w.surround > 0.0 {
        let (s, z) = (w.surround, 0.035);
        let col = c.surround;
        f.panel(x0 - s, y0, x0, y1 + s, z, col);
        f.panel(x1, y0, x1 + s, y1 + s, z, col);
        f.panel(x0, y1, x1, y1 + s, z, col);
        // only the top edge catches the light; the side edges are too thin to see
        f.m.quad([x0 - s, y1 + s, z], [x1 + s, y1 + s, z], [x1 + s, y1 + s, 0.0], [x0 - s, y1 + s, 0.0], col);
    }
    let bar = back + 0.05;
    match w.bars {
        Bars::None => {}
        Bars::Cross => {
            f.panel(x - c.bar_w, y0, x + c.bar_w, y1, bar, c.bars);
            let ty = y0 + w.h * 0.62;
            f.panel(x0, ty - c.bar_w, x1, ty + c.bar_w, bar, c.bars);
        }
        Bars::High => {
            f.panel(x - c.bar_w, y0, x + c.bar_w, y1, bar, c.bars);
            let ty = y0 + w.h * 0.76;
            f.panel(x0, ty - c.bar_w, x1, ty + c.bar_w, bar, c.bars);
        }
        Bars::Tee => {
            let ty = y0 + w.h * 0.7;
            f.panel(x - c.bar_w, y0, x + c.bar_w, ty, bar, c.bars);
            f.panel(x0, ty - c.bar_w, x1, ty + c.bar_w, bar, c.bars);
        }
    }
    if w.ledge {
        // a sill standing well out of the wall
        let (o, sy) = (w.surround.max(fr * 0.5) + 0.08, if f.recess { y0 } else { y0 - fr * 0.5 });
        // no underside: the camera looks down on the street
        f.bevel_block(x0 - o, sy - c.sill.0, x1 + o, sy, 0.0, c.sill.1, c.chamfer, c.trim, false);
    }
    match w.head {
        Head::Plain => {}
        Head::Hood => {
            f.panel(x0 - fr - 0.04, y1 + fr + 0.08, x1 + fr + 0.04, y1 + fr + 0.2, 0.08, c.hood);
            f.ledge(x0 - fr - 0.1, y1 + fr + 0.2, x1 + fr + 0.1, y1 + fr + 0.3, 0.15, true, c.hood);
        }
        Head::Pediment => {
            f.block(x0 - fr - 0.08, y1 + fr + 0.06, x1 + fr + 0.08, y1 + fr + 0.16, 0.0, 0.13, c.trim, true);
            let (a, b, base) = (x0 - fr - 0.08, x1 + fr + 0.08, y1 + fr + 0.16);
            let top = base + w.w * 0.25;
            f.poly(&[[a, base], [b, base], [x, top]], 0.12, c.trim);
            f.m.quad([a, base, 0.12], [x, top, 0.12], [x, top, 0.0], [a, base, 0.0], c.trim);
            f.m.quad([x, top, 0.12], [b, base, 0.12], [b, base, 0.0], [x, top, 0.0], c.trim);
        }
        Head::Arch => arch(f, x, w.w / 2.0 + fr + 0.2, y1 + fr + 0.05, w.w * 0.22, 0.2, 0.05, c.detail),
    }
}

/// Segmental arch: centre `x`, half span `hw`, springing at `y`, rising
/// `rise`, `t` thick, standing `z` out of the wall.
pub(crate) fn arch(f: &mut Facade, x: f32, hw: f32, y: f32, rise: f32, t: f32, z: f32, color: u8) {
    let n = 6;
    let pt = |k: usize, off: f32| {
        let u = -1.0 + 2.0 * k as f32 / n as f32;
        [x + u * (hw + off * 0.3), y + rise * (1.0 - u * u) + off]
    };
    for k in 0..n {
        let (a, b, c2, d) = (pt(k, 0.0), pt(k + 1, 0.0), pt(k + 1, t), pt(k, t));
        f.m.quad([a[0], a[1], z], [b[0], b[1], z], [c2[0], c2[1], z], [d[0], d[1], z], color);
        f.m.quad([d[0], d[1], z], [c2[0], c2[1], z], [c2[0], c2[1], 0.0], [d[0], d[1], 0.0], color);
    }
}

/// Flower box under a window `ww` wide whose glass starts at `y0`.
pub(crate) fn flower_box(f: &mut Facade, c: &Paint, x: f32, y0: f32, ww: f32, flowers: &[u8], salt: usize) {
    let (x0, x1) = (x - ww / 2.0, x + ww / 2.0);
    // a flat box with a strip of leaves and many small blooms over it (the
    // blooms cover the top of the leaves)
    f.block(x0 - 0.08, y0 - 0.06, x1 + 0.08, y0 + 0.14, 0.1, 0.34, c.wood, false);
    f.panel(x0 - 0.05, y0 + 0.14, x1 + 0.05, y0 + 0.22, 0.32, c.leaf);
    // blooms in two rows, front ones lower; their size follows the spacing
    let n = (ww / c.bloom_step).round().max(3.0) as usize;
    // round, close blooms: wider than high so they read as dots, not stalks
    let half = c.bloom_step * 0.5;
    for i in 0..n {
        let fx = x0 - 0.03 + (ww + 0.06) * (i as f32 + 0.5) / n as f32;
        let col = flowers[(i * 3 + salt) % flowers.len().max(1)];
        let back = i % 2 == 1;
        let (z1, z0) = if back { (0.24, 0.14) } else { (0.36, 0.26) };
        let (bx0, bx1) = (fx - half, fx + half);
        let (by0, by1) = if back { (y0 + 0.21, y0 + 0.3) } else { (y0 + 0.17, y0 + 0.25) };
        f.panel(bx0, by0, bx1, by1, z1, col);
        f.m.quad([bx0, by1, z1], [bx1, by1, z1], [bx1, by1, z0], [bx0, by1, z0], col);
    }
}

/// House door `w` wide and `h` high with a light above, standing `lift`
/// up on steps; its leaf is a part of its own. Returns the top of the
/// surround.
pub(crate) fn door(f: &mut Facade, c: &Paint, x: f32, w: f32, h: f32, lift: f32, main: bool, simple: bool) -> f32 {
    let (x0, x1, y0) = (x - w / 2.0, x + w / 2.0, lift);
    let steps = (lift / 0.16).round() as usize;
    for s in 0..steps {
        let out = 0.3 * (steps - s) as f32;
        f.block(x0 - 0.15, 0.0, x1 + 0.15, 0.16 * (s + 1) as f32, 0.0, out + 0.05, c.step, false);
    }
    let light = 0.45;
    // leaf, transom and light in an opening, set back by the door reveal
    let mut inner = Facade::new();
    inner.panel(x0, y0, x1, y0 + h, 0.008, c.dark);
    inner.leaf(x0, y0, w, h, c.door, &[(0.25, h * 0.45, c.dark), (h * 0.55, h - 0.25, c.glass)], main);
    inner.panel(x0, y0 + h + 0.08, x1, y0 + h + light, 0.012, c.glass);
    inner.panel(x0, y0 + h, x1, y0 + h + 0.08, 0.03, c.door_frame);
    let depth = if f.recess { c.door_reveal } else { 0.0 };
    f.opening(x0, y0, x1, y0 + h + light, depth, c.reveal_side, c.step);
    f.set_back(inner, depth);
    if simple {
        return y0 + h + light;
    }
    let top = y0 + h + light;
    f.relief(x0 - 0.12, y0, x0, top, 0.08, c.door_frame);
    f.relief(x1, y0, x1 + 0.12, top, 0.08, c.door_frame);
    f.relief(x0 - 0.12, top, x1 + 0.12, top + 0.1, 0.08, c.door_frame);
    top + 0.1
}

/// Shop front of a ground floor `g` high; the face is `w` wide.
pub(crate) fn shop(f: &mut Facade, kit: &Kit, c: &Paint, s: &Shop, g: f32, w: f32, simple: bool) {
    let hw = w / 2.0;
    let (a, b) = (s.from.max(-hw), s.to.min(hw));
    let surround = if s.surround { c.stone } else { c.trim };
    if simple {
        f.panel(a + 0.3, 0.4, b - 0.3, g - 0.9, 0.03, c.room[0]);
        f.m.socket("socket_sign", [(a + b) / 2.0, g - 0.5, 0.1], [0.0, 0.0, 1.0]);
        f.m.socket("socket_door", [s.door, 0.0, 0.0], [0.0, 0.0, 1.0]);
        return;
    }
    if s.surround {
        // stone over the whole ground floor (drawn round the openings at
        // the end), piers at both ends
        f.relief(-hw, 0.0, -hw + 0.35, g, 0.12, c.stone);
        f.relief(hw - 0.35, 0.0, hw, g, 0.12, c.stone);
        f.relief(-hw, 0.0, hw, 0.3, 0.15, c.stone);
    }
    let (fascia0, fascia1) = match s.style {
        ShopStyle::Classic => (g - 1.0, g - 0.25),
        _ => (g - 0.45, g - 0.2),
    };
    let head = fascia0 - 0.08;
    let pw = 0.3;
    let (wa, wb) = (a + pw, b - pw);
    let dw = 1.0_f32.min((wb - wa) * 0.4);
    let dx = s.door.clamp(wa + dw / 2.0, wb - dw / 2.0);
    // piers at the ends of the front and the door's own frame
    f.relief(a, 0.0, wa, fascia0, 0.12, surround);
    f.relief(wb, 0.0, b, fascia0, 0.12, surround);
    f.m.socket("socket_partner_1", [a + pw / 2.0, 1.9, 0.12], [0.0, 0.0, 1.0]);
    f.m.socket("socket_partner_2", [b - pw / 2.0, 1.9, 0.12], [0.0, 0.0, 1.0]);
    if s.style == ShopStyle::Classic {
        // the sign band stands out in its own colour, framed in the surround
        let band = c.fascia.unwrap_or(surround);
        f.panel(a, fascia0 - 0.06, b, fascia1 + 0.04, 0.1, surround);
        f.block(a + 0.08, fascia0, b - 0.08, fascia1, 0.1, 0.17, band, true);
        f.block(a - 0.05, fascia1, b + 0.05, fascia1 + 0.14, 0.0, 0.24, c.trim, true);
        if s.emblem {
            // a golden loaf on the band: a flat lens with three slashes
            let ex = (a + b) / 2.0;
            let ey = (fascia0 + fascia1) / 2.0;
            let (rx, ry) = (0.55, 0.22);
            let pts: Vec<[f32; 2]> = (0..10)
                .map(|k| {
                    let t = std::f32::consts::TAU * k as f32 / 10.0;
                    [ex + rx * t.cos(), ey + ry * t.sin()]
                })
                .collect();
            f.poly(&pts, 0.2, c.emblem);
            for k in [-0.24_f32, 0.0, 0.24] {
                f.poly(&[[ex + k - 0.07, ey - 0.07], [ex + k - 0.02, ey - 0.07], [ex + k + 0.07, ey + 0.08], [ex + k + 0.02, ey + 0.08]], 0.205, c.goods);
            }
        }
    } else {
        f.relief(a, fascia0, b, g, 0.1, surround);
    }
    f.m.socket("socket_sign", [(a + b) / 2.0, (fascia0 + fascia1) / 2.0, 0.14], [0.0, 0.0, 1.0]);
    // the door: glass in a frame, a step in front
    let frame = if s.style == ShopStyle::Modern { c.rail } else { c.shop_frame };
    f.block(dx - dw / 2.0 - 0.1, 0.0, dx + dw / 2.0 + 0.1, 0.1, 0.0, 0.35, c.step, false);
    // door and display windows sit in openings, set back by the door reveal
    // a cafe's front stands further back, as an open terrace front
    let depth = if s.cafe { kit.num("house.cafe_reveal") } else { c.door_reveal };
    let outer = f;
    let mut inner = Facade::new();
    let f = &mut inner;
    outer.opening(dx - dw / 2.0 - 0.06, 0.1, dx + dw / 2.0 + 0.06, head, depth, surround, c.step);
    f.panel(dx - dw / 2.0, 0.1, dx + dw / 2.0, head, 0.008, c.dark);
    // a wide wooden rim round the glass and a light bar handle (street reference 05)
    let rim = kit.num("house.shop_door_rim");
    f.leaf_with(dx - dw / 2.0, 0.1, dw, (head - 0.1).min(2.4), frame, &[(0.2, (head - 0.3).min(2.2), c.glass)], s.house_door.is_none(), rim, Some(kit.color("house.door_handle")));
    if head - 0.1 > 2.5 {
        f.panel(dx - dw / 2.0, 2.6, dx + dw / 2.0, head, 0.012, c.glass);
        f.panel(dx - dw / 2.0, 2.5, dx + dw / 2.0, 2.6, 0.03, frame);
    }
    for x in [dx - dw / 2.0, dx + dw / 2.0] {
        f.relief(x - 0.06, 0.0, x + 0.06, head, 0.06, frame);
    }
    // display windows both sides of the door
    let riser = match s.style {
        ShopStyle::Modern => 0.15,
        _ => kit.num("house.shop_riser"),
    };
    for (pa, pb) in [(wa, dx - dw / 2.0 - 0.06), (dx + dw / 2.0 + 0.06, wb)] {
        if pb - pa < 0.4 {
            if pb > pa {
                outer.relief(pa, 0.0, pb, head, 0.1, surround);
            }
            continue;
        }
        outer.relief(pa, 0.0, pb, riser, 0.06, if s.style == ShopStyle::Modern { c.rail } else { surround });
        outer.opening(pa, riser, pb, head, depth, surround, surround);
        if s.glazed {
            // dark glass with a light top over the whole window: a shop one
            // does not see into (street reference 05, house 1)
            let start = f.m.positions.len();
            f.panel(pa, riser, pb, head, 0.012, c.glass);
            if let Some((p, tile)) = c.glass_pattern {
                f.m.set_pattern(start, p, |q, _| [(q[0] - pa) / (pb - pa) * tile, (head - q[1]) / (head - riser) * tile]);
            }
            glint(f, c, pa, riser, pb, head, 0.016);
        } else {
            // no pane: a lit shop room behind the frame, so one sees in
            shop_room(f, c, pa, riser, pb, head);
        }
        f.relief(pa, riser, pa + 0.07, head, 0.05, frame);
        f.relief(pb - 0.07, riser, pb, head, 0.05, frame);
        f.relief(pa, head - 0.07, pb, head, 0.05, frame);
        let n = match s.style {
            ShopStyle::Modern => ((pb - pa) / 1.4).round().max(1.0) as usize,
            _ => 1,
        };
        for i in 1..n {
            let mx = pa + (pb - pa) * i as f32 / n as f32;
            f.relief(mx - 0.04, riser, mx + 0.04, head, 0.05, frame);
        }
        if s.transom {
            let ty = head - 0.65;
            f.relief(pa, ty - 0.04, pb, ty + 0.04, 0.05, frame);
            let k = ((pb - pa) / 0.55).round().max(2.0) as usize;
            for i in 1..k {
                let mx = pa + (pb - pa) * i as f32 / k as f32;
                f.relief(mx - 0.025, ty, mx + 0.025, head, 0.04, frame);
            }
        }
        if s.cafe {
            cafe_room(f, kit, c, pa, riser, pb, head);
            continue;
        }
        if s.glazed {
            continue;
        }
        // goods on shelves: a bakery's display steps up from just behind
        // the window to the back on boards tilted to the street, other shops
        // have two shelves high enough to be seen from the street above
        let top = head - 0.25;
        let scale = kit.num("house.loaf_scale");
        let (shelves, step, tilt): (Vec<(f32, f32)>, f32, f32) = if s.goods {
            ((0..3).map(|k| (riser + 0.2 + 0.45 * k as f32, -0.1 - 0.3 * k as f32)).collect(), kit.num("house.loaf_step") * s.goods_spacing.unwrap_or_else(|| kit.num("house.loaf_spacing")) * 0.75, kit.num("house.shelf_tilt"))
        } else {
            (vec![(riser + 0.5, -0.3), (riser + 1.1, -0.65)], 2.0 * kit.num("house.loaf_step"), 0.0)
        };
        for (k, &(sy, front)) in shelves.iter().enumerate() {
            if sy + 0.2 > top {
                continue;
            }
            // a board 0.35 deep: its front edge and its top, the rear edge
            // `tilt` higher
            let rear = front - 0.35;
            // light boards for a bakery's bread, wood for other goods
            let board = if s.goods { c.shelf } else { c.wood };
            f.panel(pa + 0.1, sy - 0.05, pb - 0.1, sy, front, board);
            f.m.quad([pa + 0.1, sy, front], [pb - 0.1, sy, front], [pb - 0.1, sy + tilt, rear], [pa + 0.1, sy + tilt, rear], board);
            let n = ((pb - pa) / step).floor().max(1.0) as usize;
            for i in 0..n {
                let lx = pa + 0.18 + (pb - pa - 0.36) * (i as f32 + 0.5) / n as f32;
                let z = front - 0.17;
                if s.goods {
                    // bakery: round loaves, long loaves, rolls and pretzels
                    // in turn, with a hash of the place for variety
                    let kind = (i * 7 + k * 3 + (pa * 10.0) as usize) % 4;
                    let (rx, ry, rz, col) = match kind {
                        0 => (0.13, 0.12, 0.12, c.goods),
                        1 => (0.2, 0.09, 0.08, c.emblem),
                        2 => (0.07, 0.07, 0.07, c.emblem),
                        _ => (0.1, 0.04, 0.09, c.goods),
                    };
                    loaf(f, lx, sy + tilt * 0.5, z, rx * scale, ry * scale, rz * scale, col);
                } else {
                    // packets and jars in the accent and the trim colour
                    let col = if (i + k) % 2 == 0 { c.accent } else { c.trim };
                    f.block(lx - 0.08, sy, lx + 0.08, sy + 0.2, rear + 0.05, rear + 0.25, col, false);
                }
            }
        }
    }
    let f = outer;
    f.set_back(inner, depth);
    for &px in &s.piers {
        f.block(px - 0.22, 0.0, px + 0.22, fascia0, 0.0, 0.12, surround, false);
    }
    if let Some(hx) = s.house_door {
        // the house door sits in the stone of the shop front
        let mut dc = c.clone();
        dc.reveal_side = kit.darker(c.stone, 1);
        door(f, &dc, hx, 0.95, kit.num("house.door_h"), 0.0, true, false);
        f.m.socket("socket_door", [hx, 0.0, 0.0], [0.0, 0.0, 1.0]);
    } else {
        f.m.socket("socket_door", [dx, 0.0, 0.0], [0.0, 0.0, 1.0]);
    }
}

/// A faceted bun on a shelf at height `y`: a ring of four corners round
/// (x, z) with radii rx, rz, a smaller ring higher up and a top point.
fn loaf(f: &mut Facade, x: f32, y: f32, z: f32, rx: f32, ry: f32, rz: f32, color: u8) {
    const SIDES: usize = 8;
    let ring = |k: f32, h: f32| -> Vec<[f32; 3]> {
        (0..SIDES)
            .map(|i| {
                let a = std::f32::consts::TAU * (i as f32 + 0.5) / SIDES as f32;
                [x + rx * k * a.cos(), y + h, z + rz * k * a.sin()]
            })
            .collect()
    };
    let (lo, hi, top) = (ring(1.0, 0.0), ring(0.75, ry * 0.6), [x, y + ry, z]);
    // a rounded dome; the faces towards the back wall are never seen
    for i in 0..SIDES {
        let j = (i + 1) % SIDES;
        let mid = std::f32::consts::TAU * (i as f32 + 1.0) / SIDES as f32;
        if mid.sin() < -0.5 {
            continue;
        }
        f.m.quad(lo[j], lo[i], hi[i], hi[j], color);
        f.m.tri(hi[j], hi[i], top, color);
    }
}

/// A shop room behind a display opening from (x0, y0) to (x1, y1):
/// back wall, floor and sides in warm light colours, open to the front
/// (the ceiling is never seen from the street above). Drawn in the facade of the opening's inside.
/// A light stripe slanting up across a pane from lower left to upper
/// right, where the sky glints in the glass.
fn glint(f: &mut Facade, c: &Paint, x0: f32, y0: f32, x1: f32, y1: f32, z: f32) {
    let (w, h) = (x1 - x0, y1 - y0);
    if w < 0.4 || h < 0.6 {
        return;
    }
    let s = w * 0.08;
    let (a, b) = (x0 + w * 0.15, x0 + w * 0.55);
    f.m.quad([a, y0 + h * 0.1, z], [a + s, y0 + h * 0.1, z], [b + s, y0 + h * 0.75, z], [b, y0 + h * 0.75, z], c.glint);
}

/// The pattern named by the number `key` in the kit (`Pattern::id`), if the
/// pattern module has it; none until it does.
pub(crate) fn pattern_of(kit: &Kit, key: &str) -> Option<crate::pattern::Pattern> {
    kit.try_num(key).and_then(|n| crate::pattern::Pattern::from_id(n as u8))
}

/// The inside of a cafe behind a pane from `x0` to `x1`: small round tables
/// with two cups each, and a lamp hanging over every table.
fn cafe_room(f: &mut Facade, kit: &Kit, c: &Paint, x0: f32, y0: f32, x1: f32, y1: f32) {
    let step = kit.num("house.cafe_table_step");
    let n = ((x1 - x0) / step).floor().max(1.0) as usize;
    let z = -0.4;
    // a wooden floor over the room's own, so the light tables stand out
    let fy = y0 + 0.01;
    f.m.quad([x0, fy, 0.0], [x1, fy, 0.0], [x1, fy, -c.shop_room], [x0, fy, -c.shop_room], c.wood);
    for i in 0..n {
        let x = x0 + (x1 - x0) * (i as f32 + 0.5) / n as f32;
        // an eight-sided top on a post, seen from the street
        let (r, ty) = (0.3, y0 + 0.5);
        let top: Vec<[f32; 3]> = (0..8)
            .map(|k| {
                let t = std::f32::consts::TAU * (k as f32 + 0.5) / 8.0;
                [x + r * t.cos(), ty, z + r * t.sin()]
            })
            .collect();
        for k in 1..7 {
            f.m.tri(top[0], top[k + 1], top[k], c.emblem);
        }
        f.block(x - 0.03, 0.0f32.max(y0 - 0.1), x + 0.03, ty, z - 0.03, z + 0.03, c.rail, false);
        for cx in [x - 0.12, x + 0.1] {
            f.block(cx - 0.035, ty, cx + 0.035, ty + 0.08, z + 0.05, z + 0.12, c.trim, false);
        }
        // a lamp: a short cord and a small shade
        let ly = (y1 - 0.45).max(ty + 0.9);
        f.block(x - 0.01, ly, x + 0.01, y1, z - 0.01, z + 0.01, c.rail, false);
        f.block(x - 0.14, ly - 0.14, x + 0.14, ly, z - 0.1, z + 0.1, c.accent, false);
    }
}

fn shop_room(f: &mut Facade, c: &Paint, x0: f32, y0: f32, x1: f32, y1: f32) {
    let d = -c.shop_room;
    let [back, floor, ceiling] = c.room;
    f.panel(x0, y0, x1, y1, d, back);
    f.m.quad([x0, y0, d], [x1, y0, d], [x1, y0, 0.0], [x0, y0, 0.0], floor);
    f.m.quad([x0, y0, 0.0], [x0, y1, 0.0], [x0, y1, d], [x0, y0, d], ceiling);
    f.m.quad([x1, y0, d], [x1, y1, d], [x1, y1, 0.0], [x1, y0, 0.0], ceiling);
}

/// Band across the wall from `x0` to `x1`, `h` high with its top at `y`.
pub(crate) fn band(f: &mut Facade, x0: f32, x1: f32, y: f32, h: f32, depth: f32, color: u8) {
    f.block(x0, y - h, x1, y, 0.0, depth, color, true);
}

/// Railing on three sides of a floor from x0 to x1 reaching `reach`,
/// floor at `y`.
pub(crate) fn railing(f: &mut Facade, c: &Paint, kind: Railing, x0: f32, x1: f32, y: f32, z0: f32, reach: f32) {
    let h = c.rail_h;
    let (ri, ro) = (reach - 0.07, reach);
    match kind {
        Railing::Solid => {
            f.block(x0, y, x1, y + h, ri, ro, c.trim, false);
            f.block(x0, y, x0 + 0.07, y + h, z0, ri, c.trim, false);
            f.block(x1 - 0.07, y, x1, y + h, z0, ri, c.trim, false);
        }
        Railing::Iron => {
            for (a, b, za, zb) in [(x0, x1, ri, ro), (x0, x0 + 0.05, z0, ri), (x1 - 0.05, x1, z0, ri)] {
                f.block(a, y + h - 0.05, b, y + h, za, zb, c.rail, true);
                f.block(a, y + 0.06, b, y + 0.1, za, zb, c.rail, true);
            }
            let n = ((x1 - x0) / 0.14).round().max(2.0) as usize;
            for i in 0..=n {
                let bx = x0 + 0.03 + (x1 - x0 - 0.06) * i as f32 / n as f32;
                let (a, b, z) = (bx - c.bar / 2.0, bx + c.bar / 2.0, reach - 0.035);
                f.m.quad([a, y, z], [b, y, z], [b, y + h, z], [a, y + h, z], c.rail);
                f.m.quad([b, y, z], [a, y, z], [a, y + h, z], [b, y + h, z], c.rail);
            }
            // a band of scrolls in the middle of the front
            f.panel(x0 + 0.1, y + h - 0.35, x1 - 0.1, y + h - 0.3, reach - 0.03, c.rail);
            let k = ((reach - z0) / 0.14).round().max(2.0) as usize;
            for sx in [x0 + 0.025, x1 - 0.025] {
                for i in 1..k {
                    let z = z0 + (reach - z0) * i as f32 / k as f32;
                    f.m.quad([sx, y, z - c.bar / 2.0], [sx, y, z + c.bar / 2.0], [sx, y + h, z + c.bar / 2.0], [sx, y + h, z - c.bar / 2.0], c.rail);
                    f.m.quad([sx, y, z + c.bar / 2.0], [sx, y, z - c.bar / 2.0], [sx, y + h, z - c.bar / 2.0], [sx, y + h, z + c.bar / 2.0], c.rail);
                }
            }
        }
        Railing::Balusters => {
            // posts at the corners, a rail on top, balusters between
            for (a, b, za, zb) in [(x0, x1, ri - 0.04, ro), (x0, x0 + 0.1, z0, ri), (x1 - 0.1, x1, z0, ri)] {
                f.block(a, y + h - 0.1, b, y + h, za, zb, c.trim, true);
                f.block(a, y, b, y + 0.1, za, zb, c.trim, false);
            }
            for px in [x0, x1 - 0.12] {
                f.block(px, y, px + 0.12, y + h, ro - 0.12, ro + 0.02, c.trim, false);
            }
            let n = ((x1 - x0) / 0.2).round().max(3.0) as usize;
            for i in 1..n {
                let bx = x0 + (x1 - x0) * i as f32 / n as f32;
                f.block(bx - c.baluster / 2.0, y + 0.1, bx + c.baluster / 2.0, y + h - 0.1, ri - 0.02, ri + 0.03, c.trim, false);
            }
        }
    }
}

/// Balcony slab from x0 to x1 reaching `reach`, floor at `y`, `slab` thick,
/// with its railing.
pub(crate) fn balcony(f: &mut Facade, c: &Paint, kind: Railing, x0: f32, x1: f32, y: f32, reach: f32, slab: f32) {
    f.block(x0, y - slab, x1, y, 0.0, reach, c.stone, true);
    railing(f, c, kind, x0 + 0.04, x1 - 0.04, y, 0.0, reach - 0.04);
}

/// Hanging sign: a bracket from the wall and a board across it.
pub(crate) fn sign(f: &mut Facade, c: &Paint, x: f32, y: f32, w: f32, h: f32, t: f32, emblem: bool) {
    f.block(x - 0.04, y + h + 0.02, x + 0.04, y + h + 0.1, 0.0, w + 0.25, c.rail, true);
    f.block(x - t / 2.0, y, x + t / 2.0, y + h, 0.2, 0.2 + w, c.accent, true);
    if !emblem {
        return;
    }
    // a dark board inside a light wooden rim on both faces, a golden loaf
    // on it standing out: a flat eight-sided lens
    let (cz, cy, r) = (0.2 + w / 2.0, y + h / 2.0, w.min(h) / 2.0);
    let rim = 0.06;
    for side in [1.0_f32, -1.0] {
        let bx = x + side * (t / 2.0 + 0.005);
        let q = [[bx, y + rim, 0.2 + rim], [bx, y + rim, 0.2 + w - rim], [bx, y + h - rim, 0.2 + w - rim], [bx, y + h - rim, 0.2 + rim]];
        if side > 0.0 {
            f.m.quad(q[0], q[3], q[2], q[1], c.sign_board);
        } else {
            f.m.quad(q[0], q[1], q[2], q[3], c.sign_board);
        }
    }
    let n = 8;
    for side in [1.0_f32, -1.0] {
        let lx = x + side * (t / 2.0 + 0.02);
        let p = |k: usize| {
            let a = std::f32::consts::TAU * k as f32 / n as f32;
            [lx, cy + r * 0.42 * a.sin(), cz + r * 0.8 * a.cos()]
        };
        for k in 0..n {
            // wound to face out of its side (+x on the +x face)
            if side > 0.0 {
                f.m.tri([lx, cy, cz], p(k + 1), p(k), c.emblem);
            } else {
                f.m.tri([lx, cy, cz], p(k), p(k + 1), c.emblem);
            }
        }
    }
}

/// Downpipe from `top` to the ground.
pub(crate) fn downpipe(f: &mut Facade, c: &Paint, x: f32, top: f32) {
    f.block(x - 0.05, 0.0, x + 0.05, top, 0.03, 0.13, c.rail, false);
    f.block(x - 0.1, top - 0.12, x + 0.1, top, 0.0, 0.16, c.rail, true);
}
