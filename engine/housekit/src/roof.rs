//! Roofs: saddle roofs with the ridge along or across the street (with a
//! flat strip on top if asked), stepped gables, wall dormers with a scrolled
//! or gabled top, dormers, tile rows, fire walls and chimneys; flat roofs
//! with a parapet.

use super::facade::{window, Facade, Paint};
use super::spec::{Gable, Ridge, Spec, WallDormer, WallDormerShape};
use meshkit::kit::Kit;
use meshkit::mesh::{Mesh, Place, V3};
use meshkit::town::{self, Chimney};
use std::f32::consts::PI;

/// A roof with a ridge: the cross-section `profile` (a across, height)
/// from the +a eave to the -a eave, drawn along b.
pub(crate) struct RidgeRoof {
    /// The ridge runs along X (a is Z) or along Z (a is X).
    pub along_x: bool,
    /// Inner profile on the wall line, +a first.
    pub profile: Vec<[f32; 2]>,
    /// Half length along the ridge.
    pub half_b: f32,
    /// Overhang past the +a and -a walls and past the +b and -b walls.
    pub over_a: [f32; 2],
    pub over_b: [f32; 2],
    pub thick: f32,
}

impl RidgeRoof {
    fn at(&self, a: f32, y: f32, b: f32) -> V3 {
        if self.along_x { [b, y, a] } else { [a, y, b] }
    }

    /// Height of the roof skin above `a`.
    pub fn y(&self, a: f32) -> f32 {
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

    pub fn top(&self) -> f32 {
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

    /// Verge board in `color` along the roof's end at +b (`sgn` 1) or -b.
    pub fn verge(&self, m: &mut Mesh, sgn: f32, color: u8) {
        let b = if sgn > 0.0 { self.half_b + self.over_b[0] } else { -self.half_b - self.over_b[1] } - sgn * 0.1;
        for s in self.outer().windows(2) {
            let (a0, a1) = (self.at(s[0][0], s[0][1] + self.thick * 0.6, b), self.at(s[1][0], s[1][1] + self.thick * 0.6, b));
            m.beam_wh(a0, a1, 0.24, 0.34, color);
        }
    }

    /// Skin, eave boards and verges in `color`, the ridge cap in `ridge`,
    /// tile rows in `tiles` if given; the wall below each end of the ridge
    /// in `ends` (+b, -b), none where the colour is `None`.
    pub fn build(&self, m: &mut Mesh, color: u8, ridge: u8, tiles: Option<u8>, ends: [Option<u8>; 2]) {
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
            if let Some(tc) = tiles {
                // courses of tiles: a small step every 0.45 m down the slope
                let len = (s[1][0] - s[0][0]).hypot(s[1][1] - s[0][1]);
                let n = (len / 0.45).floor() as usize;
                for k in 1..n {
                    let u = k as f32 / n as f32;
                    let (a, y) = (s[0][0] + (s[1][0] - s[0][0]) * u, s[0][1] + (s[1][1] - s[0][1]) * u + t);
                    let (a2, y2) = (s[0][0] + (s[1][0] - s[0][0]) * (u + 0.04), s[0][1] + (s[1][1] - s[0][1]) * (u + 0.04) + t);
                    let up = 0.035;
                    m.convex_quad([self.at(a, y, b0), self.at(a, y, b1), self.at(a2, y2 + up, b1), self.at(a2, y2 + up, b0)], center, tc);
                }
            }
        }
        for e in [outer[0], outer[outer.len() - 1]] {
            m.convex_quad([self.at(e[0], e[1], b0), self.at(e[0], e[1], b1), self.at(e[0], e[1] + t, b1), self.at(e[0], e[1] + t, b0)], center, color);
        }
        // ridge cap
        let peak = self.top();
        let tops: Vec<&[f32; 2]> = outer.iter().filter(|q| q[1] + t >= peak - 1e-3).collect();
        if let (Some(f), Some(l)) = (tops.first(), tops.last()) {
            let (a0, a1) = (f[0].max(l[0]) + 0.14, f[0].min(l[0]) - 0.14);
            let (c0, c1) = (self.at(a1, peak - 0.05, b0 - 0.02), self.at(a0, peak + 0.08, b1 + 0.02));
            m.cuboid([c0[0].min(c1[0]), c0[1], c0[2].min(c1[2])], [c0[0].max(c1[0]), c1[1], c0[2].max(c1[2])], ridge, false);
        }
        for (b, col) in [(self.half_b, ends[0]), (-self.half_b, ends[1])] {
            let Some(col) = col else { continue };
            let p = &self.profile;
            for i in 1..p.len() - 1 {
                m.convex_tri(self.at(p[0][0], p[0][1], b), self.at(p[i][0], p[i][1], b), self.at(p[i + 1][0], p[i + 1][1], b), center, col);
            }
        }
    }

    /// Wall rising `rise` above the skin along the end at `side` (+1 or -1
    /// along b), inside the footprint, with a coping.
    pub fn parapet(&self, m: &mut Mesh, side: f32, wall: u8, coping: u8, rise: f32) {
        let w = 0.25;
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

/// The ridge roof of a spec (none for a flat roof).
pub(crate) fn ridge_roof(kit: &Kit, s: &Spec) -> Option<RidgeRoof> {
    let (hw, hd, h) = (s.w / 2.0, s.d / 2.0, s.eaves());
    let r = &s.roof;
    let thick = kit.num("house.roof_thickness");
    let over = r.overhang;
    let open = |o: bool| if o { over } else { 0.0 };
    let profile = |half: f32| {
        let top = (r.top / 2.0).min(half * 0.8);
        let rise = (half - top) * r.pitch;
        if top > 0.01 {
            vec![[half, h], [top, h + rise], [-top, h + rise], [-half, h]]
        } else {
            vec![[half, h], [0.0, h + rise], [-half, h]]
        }
    };
    match r.ridge {
        Ridge::Flat => None,
        Ridge::Along => Some(RidgeRoof { along_x: true, profile: profile(hd), half_b: hw, over_a: [over, over], over_b: [open(s.sides.open_left), open(s.sides.open_right)], thick }),
        Ridge::Across => {
            // a stepped gable stands in front of the roof's end
            let front = if matches!(r.gable, Gable::Stepped { .. }) { -0.38 } else { over };
            Some(RidgeRoof { along_x: false, profile: profile(hw), half_b: hd, over_a: [open(s.sides.open_left), open(s.sides.open_right)], over_b: [front, over], thick })
        }
    }
}

/// The whole roof of a spec on walls `eaves` high.
pub(crate) fn roof(kit: &Kit, seed: u64, key: u64, m: &mut Mesh, s: &Spec, c: &Paint, simple: bool) {
    let (hw, hd, h) = (s.w / 2.0, s.d / 2.0, s.eaves());
    let r = &s.roof;
    let Some(rr) = ridge_roof(kit, s) else {
        // flat roof behind a parapet
        m.quad([-hw, h, -hd], [-hw, h, hd], [hw, h, hd], [hw, h, -hd], c.roof);
        let (p, t) = (kit.num("roof.parapet_height"), kit.num("roof.parapet_thickness"));
        for (min, max) in [([-hw, h, hd - t], [hw, h + p, hd]), ([-hw, h, -hd], [hw, h + p, -hd + t]), ([-hw, h, -hd], [-hw + t, h + p, hd]), ([hw - t, h, -hd], [hw, h + p, hd])] {
            m.cuboid(min, max, c.trim, false);
        }
        if !simple {
            m.extend_placed(&town::flat_roof(kit, seed, s.w, s.d, c.wall, key), &Place::at([0.0, h, 0.0]));
        }
        return;
    };
    let tiles = (r.tiles && !simple).then(|| kit.darker(c.roof, 1));
    let side_end = |open: bool| Some(if open { c.wall } else { c.party });
    let ends = match r.ridge {
        Ridge::Along => [side_end(s.sides.open_left), side_end(s.sides.open_right)],
        // the gable ends belong to the front and the rear wall; a stepped
        // gable stands in front of its own
        _ => [(!matches!(r.gable, Gable::Stepped { .. })).then_some(c.wall), Some(c.wall)],
    };
    rr.build(m, c.roof, kit.darker(c.roof, 1), tiles, ends);
    if r.ridge == Ridge::Across && !simple {
        // stone verges on the gable ends; a stepped gable has its own copings
        rr.verge(m, -1.0, c.stone);
        if !matches!(r.gable, Gable::Stepped { .. }) {
            rr.verge(m, 1.0, c.stone);
        }
    }
    if r.fire_walls {
        match r.ridge {
            Ridge::Along => {
                for (open, sgn) in [(s.sides.open_left, 1.0), (s.sides.open_right, -1.0)] {
                    if !open {
                        rr.parapet(m, sgn, c.party, c.coping, kit.num("house.fire_wall_rise"));
                    }
                }
            }
            _ => {
                // copings along the eaves on the party walls
                for (open, sgn) in [(s.sides.open_left, 1.0_f32), (s.sides.open_right, -1.0)] {
                    if !open {
                        let x0 = sgn * hw;
                        let x1 = sgn * (hw - 0.3);
                        m.cuboid([x0.min(x1), h, -hd], [x0.max(x1), h + 0.45, hd], c.stone, false);
                    }
                }
            }
        }
    }
    if let Gable::Stepped { steps } = r.gable
        && r.ridge == Ridge::Across {
            let mut f = Facade::new();
            f.courses = c.courses.map(|col| (col, kit.num("house.course_step")));
            stepped_gable(&mut f, c, hw, h, rr.top() - h, steps, simple);
            f.place(m, 0.0, [0.0, 0.0, hd]);
        }
    if simple {
        return;
    }
    for wd in &r.wall_dormers {
        if r.ridge == Ridge::Along {
            wall_dormer(m, c, s, &rr, wd);
        }
    }
    for d in &r.dormers {
        if r.ridge != Ridge::Along {
            continue;
        }
        let inset = kit.num("house.dormer_inset");
        let za = hd - inset;
        let base = rr.y(za);
        let len = (0..60).map(|i| i as f32 * 0.15).find(|l| rr.y(za - l) >= base + d.h).unwrap_or(za).max(0.4);
        let mesh = dormer(c, d.w, d.h, len);
        let (x, yaw, z) = if d.rear { (-d.x, PI, -za) } else { (d.x, 0.0, za) };
        m.extend_placed(&mesh, &Place::at([x, base, z]).yaw(yaw));
    }
    let kind = if c.wall == kit.palette.index("brick").unwrap_or(u8::MAX) || c.wall == kit.palette.index("brick_dark").unwrap_or(u8::MAX) { Chimney::Brick } else { Chimney::Plaster };
    for (i, &[x, z]) in r.chimneys.iter().enumerate() {
        let a = if r.ridge == Ridge::Along { z } else { x };
        let base = rr.y(a.abs()) - 0.5;
        let ch = town::chimney(kit, seed, kind, rr.top() + 0.7 - base, key.wrapping_add(i as u64));
        m.extend_placed(&ch, &Place::at([x, base, z]));
    }
}

/// Stepped gable on the front wall: a wall `rise` high above the eaves in
/// `steps` steps per side, each capped in stone, standing a little proud of
/// the roof.
fn stepped_gable(f: &mut Facade, c: &Paint, hw: f32, h: f32, rise: f32, steps: u8, simple: bool) {
    let n = usize::from(steps.max(1));
    let sw = hw / (n as f32 + 0.55);
    let lift = 0.5;
    for k in 0..n {
        let top = h + rise * ((k as f32 + 1.0) * sw / hw) + lift;
        for sgn in [-1.0_f32, 1.0] {
            let (xa, xb) = (sgn * (hw - k as f32 * sw), sgn * (hw - (k as f32 + 1.0) * sw));
            let (x0, x1) = (xa.min(xb), xa.max(xb));
            f.block(x0, h - 0.1, x1, top, -0.35, 0.0, c.wall, false);
            f.back(x0, h - 0.1, x1, top, -0.35, c.wall);
            if !simple {
                f.course_lines(x0, h - 0.1, x1, top, 0.0);
                f.block(x0 - 0.06, top, x1 + 0.06, top + 0.14, -0.4, 0.08, c.trim, true);
            }
        }
    }
    let cw = hw - n as f32 * sw;
    let top = h + rise + lift + 0.5;
    f.block(-cw, h - 0.1, cw, top, -0.35, 0.0, c.wall, false);
    f.back(-cw, h - 0.1, cw, top, -0.35, c.wall);
    if !simple {
        f.course_lines(-cw, h - 0.1, cw, top, 0.0);
        f.block(-cw - 0.06, top, cw + 0.06, top + 0.14, -0.4, 0.08, c.trim, true);
    }
}

/// Wall dormer: the front wall carried up through the eaves with a little
/// roof behind and a scrolled or gabled front.
fn wall_dormer(m: &mut Mesh, c: &Paint, s: &Spec, rr: &RidgeRoof, wd: &WallDormer) {
    let (hd, h) = (s.d / 2.0, s.eaves());
    let hw = wd.w / 2.0;
    let x = wd.x;
    let pitch = s.roof.pitch.max(0.3);
    // straight part above the eaves, then the top
    let straight = wd.h * if wd.shape == WallDormerShape::Curved { 0.3 } else { 0.42 };
    let y1 = h + straight;
    let rise2 = hw * 0.75;
    let back = hd - (straight + rise2) / pitch - 0.3;
    let back1 = hd - straight / pitch;
    let center = [x, h, hd - 1.0];
    // cheeks down to the main roof and the little saddle roof
    for sgn in [-1.0_f32, 1.0] {
        let xs = x + sgn * hw;
        m.convex_tri([xs, h, hd], [xs, y1, hd], [xs, y1, back1], center, c.wall);
        m.convex_quad([[xs + sgn * 0.12, y1 - 0.08, hd + 0.05], [x, y1 + rise2, hd + 0.05], [x, y1 + rise2, back], [xs + sgn * 0.12, y1 - 0.08, back.max(back1 - 0.5)]], [x, y1, back], c.roof);
    }
    let _ = rr;
    // the front: strips between heights, half width by height
    let half = |y: f32| -> f32 {
        let u = (y - h) / wd.h;
        match wd.shape {
            WallDormerShape::Gabled => {
                if y <= y1 { hw } else { hw * (1.0 - (y - y1) / rise2).max(0.0) }
            }
            WallDormerShape::Curved => {
                let neck = hw * 0.6;
                if u <= 0.3 {
                    hw
                } else if u <= 0.55 {
                    // scroll from the shoulder to the neck
                    let t = (u - 0.3) / 0.25;
                    let e = 0.5 - 0.5 * (t * PI).cos();
                    hw + (neck - hw) * e
                } else if u <= 0.82 {
                    neck
                } else {
                    // a flat round top
                    let t = ((u - 0.82) / 0.18).min(1.0);
                    neck * (1.0 - t * t).max(0.0).sqrt()
                }
            }
        }
    };
    let top = match wd.shape {
        WallDormerShape::Gabled => y1 + rise2,
        WallDormerShape::Curved => h + wd.h,
    };
    let n = 16;
    let z = hd + 0.02;
    let mut f = Facade::new();
    let mut ys: Vec<f32> = (0..=n).map(|i| y1 + (top - y1) * i as f32 / n as f32).collect();
    ys.insert(0, h - 0.3);
    for pair in ys.windows(2) {
        let (ya, yb) = (pair[0], pair[1]);
        let (a, b) = (half(ya), half(yb));
        f.m.quad([x - a, ya, z], [x + a, ya, z], [x + b, yb, z], [x - b, yb, z], c.wall);
        // the edge, back to the roof
        f.m.quad([x + a, ya, z], [x + a, ya, z - 0.35], [x + b, yb, z - 0.35], [x + b, yb, z], c.trim);
        f.m.quad([x - a, ya, z - 0.35], [x - a, ya, z], [x - b, yb, z], [x - b, yb, z - 0.35], c.trim);
    }
    if wd.shape == WallDormerShape::Curved {
        // ledges at the shoulder and under the round top, a finial
        let yn = h + wd.h * 0.82;
        f.block(x - hw - 0.08, y1 - 0.12, x + hw + 0.08, y1, z - 0.35, z + 0.14, c.trim, true);
        f.block(x - hw * 0.6 - 0.08, yn - 0.1, x + hw * 0.6 + 0.08, yn, z - 0.35, z + 0.12, c.trim, true);
        f.block(x - 0.12, top - 0.05, x + 0.12, top + 0.25, z - 0.2, z + 0.06, c.trim, false);
    }
    m.extend(&f.m);
    // the window sits on the dormer front, not on the house front
    let mut wf = Facade::new();
    window(&mut wf, c, x, h + wd.window.sill.max(0.35), &wd.window, false);
    wf.place(m, 0.0, [0.0, 0.0, z]);
}

/// Gabled dormer in its own frame: the front at z = 0 facing +z, base at
/// y = 0, running `len` back into the roof.
fn dormer(c: &Paint, w: f32, h: f32, len: f32) -> Mesh {
    let mut f = Facade::new();
    let hw = w / 2.0;
    f.panel(-hw, -0.3, hw, h, 0.0, c.trim);
    f.m.quad([-hw, -0.3, -len], [-hw, -0.3, 0.0], [-hw, h, 0.0], [-hw, h, -len], c.trim);
    f.m.quad([hw, -0.3, 0.0], [hw, -0.3, -len], [hw, h, -len], [hw, h, 0.0], c.trim);
    f.panel(-hw + 0.16, 0.1, hw - 0.16, h - 0.14, 0.02, c.glass);
    f.panel(-0.03, 0.1, 0.03, h - 0.14, 0.04, c.frame);
    f.panel(-hw + 0.16, h * 0.6, hw - 0.16, h * 0.6 + 0.05, 0.04, c.frame);
    let o = 0.12;
    let top = h + w * 0.38;
    f.poly(&[[-hw, h], [hw, h], [0.0, top]], 0.0, c.trim);
    f.m.quad([-hw - o, h - 0.05, o], [0.0, top + 0.05, o], [0.0, top + 0.05, -len], [-hw - o, h - 0.05, -len], c.roof);
    f.m.quad([0.0, top + 0.05, o], [hw + o, h - 0.05, o], [hw + o, h - 0.05, -len], [0.0, top + 0.05, -len], c.roof);
    f.m
}
