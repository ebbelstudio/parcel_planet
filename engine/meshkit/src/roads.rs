//! Road kit: four road classes, every piece in three states.
//!
//! Classes from the design: residential lane, street, main road, avenue (the
//! big main road with a green median). Pieces: straight, 90-degree curve,
//! junction (dead end, corner, T, cross from the same code), width transition.
//! States: construction (gravel bed, cones, barriers), finished, worn (faded
//! markings, patches, potholes, cracks, weeds on the sidewalk).
//!
//! Pieces lie on the ground at y = 0 and run along +Z. Lengths and widths are
//! data (`road.*` in `procgen.ron`). Where roads go is not decided here: the
//! world view (and later the simulation's road network) places the pieces.

use crate::kit::Kit;
use crate::mesh::{add, dot, extrude, lerp, norm, sample_path, scale, sub, Band, Mesh, PathPoint, Place, V3};
use crate::pattern::Pattern;
use crate::rng::Rng;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RoadClass {
    Lane,
    Street,
    Main,
    Avenue,
}

impl RoadClass {
    pub const ALL: [RoadClass; 4] = [RoadClass::Lane, RoadClass::Street, RoadClass::Main, RoadClass::Avenue];

    pub fn key(self) -> &'static str {
        match self {
            RoadClass::Lane => "lane",
            RoadClass::Street => "street",
            RoadClass::Main => "main",
            RoadClass::Avenue => "avenue",
        }
    }

    pub fn carriageway(self, kit: &Kit) -> f32 {
        kit.num(&format!("road.{}.carriageway", self.key()))
    }

    /// Parking strip on each side between carriageway and curb (0: none).
    pub fn parking(self, kit: &Kit) -> f32 {
        kit.num(&format!("road.{}.parking", self.key()))
    }

    pub fn sidewalk(self, kit: &Kit) -> f32 {
        kit.num(&format!("road.{}.sidewalk", self.key()))
    }

    fn median(self, kit: &Kit) -> f32 {
        if self == RoadClass::Avenue { kit.num("road.avenue.median") } else { 0.0 }
    }

    /// Full width from house line to house line.
    pub fn total_width(self, kit: &Kit) -> f32 {
        self.carriageway(kit) + 2.0 * (self.parking(kit) + self.sidewalk(kit))
    }
}

/// Cross-section of a street in metres: carriageway (curb to curb) and
/// each sidewalk (curb included).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub carriageway: f32,
    /// Parking strip on each side, at road level between carriageway and
    /// curb (0: none).
    pub parking: f32,
    pub sidewalk: f32,
}

impl Section {
    /// The kit's section of `class`.
    pub fn of(kit: &Kit, class: RoadClass) -> Self {
        Self { carriageway: class.carriageway(kit), parking: class.parking(kit), sidewalk: class.sidewalk(kit) }
    }

    /// The section of a `class` street `width` metres wide from house line
    /// to house line. The lanes keep their fixed width (Keith, 08.12.2026:
    /// fixed lane widths per road type, every vehicle fits): the carriageway
    /// is the kit's, and only where even that leaves no narrow walk does it
    /// drop to `road.min_carriageway` (two lanes of the narrowest width). A
    /// street clearly narrower than its class loses its parking strips; the
    /// sidewalks take the rest, down to a narrow walk behind the curb
    /// (`road.min_sidewalk`).
    pub fn fit(kit: &Kit, class: RoadClass, width: f32) -> Self {
        let kit_section = Self::of(kit, class);
        let total = class.total_width(kit);
        if (width - total).abs() < 1e-3 {
            return kit_section;
        }
        let min_sw = kit.num("road.min_sidewalk");
        let carriageway = if width >= kit_section.carriageway + 2.0 * min_sw {
            kit_section.carriageway
        } else {
            kit.num("road.min_carriageway")
        };
        let keep = width / total >= kit.num("road.parking_keep_share")
            && width >= carriageway + 2.0 * (kit_section.parking + min_sw);
        let parking = if keep { kit_section.parking } else { 0.0 };
        let sidewalk = ((width - carriageway) / 2.0 - parking).max(min_sw);
        Self { carriageway, parking, sidewalk }
    }

    /// From the centre line to the curb: half the carriageway and a
    /// parking strip.
    pub fn curb(self) -> f32 {
        self.carriageway / 2.0 + self.parking
    }

    pub fn total(self) -> f32 {
        self.carriageway + 2.0 * (self.parking + self.sidewalk)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RoadState {
    Construction,
    Finished,
    /// Decay level 1 (patches, faded paint) or 2 (potholes, cracks, weeds).
    Worn(u8),
}

impl RoadState {
    fn wear(self) -> u8 {
        match self {
            RoadState::Worn(l) => l.clamp(1, 2),
            _ => 0,
        }
    }
}

/// Junction arms: +Z, -X, -Z, +X (clockwise seen from above, starting ahead).
pub type Arms = [bool; 4];

/// Cross-section from left (negative) to right (positive offsets).
fn profile(kit: &Kit, class: RoadClass, sec: Section, state: RoadState) -> Vec<Band> {
    let cw = sec.carriageway / 2.0;
    let sw = sec.sidewalk;
    let kc = sec.curb();
    let curb_w = kit.num("road.curb_width");
    let (surface, curb_h) = (kit.num("road.surface_height"), kit.num("road.curb_height"));
    let construction = state == RoadState::Construction;
    let (road_c, walk_c, curb_c) = if construction {
        (kit.color("road.gravel"), kit.color("road.subgrade"), kit.color("road.subgrade"))
    } else {
        let wear = state.wear();
        (
            kit.darker(kit.color("road.asphalt"), 0),
            // one palette step is enough: two would turn concrete slate-blue
            kit.darker(kit.color("road.sidewalk"), wear.min(1)),
            kit.darker(kit.color("road.curb"), wear.min(1)),
        )
    };
    let walk_h = if construction { surface } else { curb_h };
    let park_c = if construction { road_c } else { kit.darker(kit.color("road.parking"), state.wear().min(1)) };
    let mut bands = vec![
        Band { x0: -kc - sw, x1: -kc - curb_w, y: walk_h, color: walk_c },
        Band { x0: -kc - curb_w, x1: -kc, y: walk_h, color: curb_c },
    ];
    if sec.parking > 0.0 {
        bands.push(Band { x0: -kc, x1: -cw, y: surface, color: park_c });
    }
    let m = class.median(kit) / 2.0;
    if m > 0.0 {
        bands.push(Band { x0: -cw, x1: -m, y: surface, color: road_c });
        bands.push(Band { x0: -m, x1: -m + curb_w, y: walk_h, color: curb_c });
        let green = if construction { kit.color("road.subgrade") } else { kit.color("road.median") };
        bands.push(Band { x0: -m + curb_w, x1: m - curb_w, y: walk_h, color: green });
        bands.push(Band { x0: m - curb_w, x1: m, y: walk_h, color: curb_c });
        bands.push(Band { x0: m, x1: cw, y: surface, color: road_c });
    } else {
        bands.push(Band { x0: -cw, x1: cw, y: surface, color: road_c });
    }
    if sec.parking > 0.0 {
        bands.push(Band { x0: cw, x1: kc, y: surface, color: park_c });
    }
    bands.push(Band { x0: kc, x1: kc + curb_w, y: walk_h, color: curb_c });
    bands.push(Band { x0: kc + curb_w, x1: kc + sw, y: walk_h, color: walk_c });
    bands
}

/// A thin strip on the road surface along the path, at offset `x`, dashed by
/// arc length when `dash` is given. `keep` decides per dash (faded paint).
fn paint(mesh: &mut Mesh, path: &[PathPoint], x: f32, w: f32, y: f32, color: u8, dash: Option<(f32, f32)>, keep: &mut dyn FnMut() -> bool) {
    let at = |p: &PathPoint, t: f32, nx: PathPoint, off: f32| {
        let pos = lerp(p.pos, nx.pos, t);
        // not normalised: the mitre stretch (and a sideways squeeze) apply to paint too
        let right = lerp(p.right, nx.right, t);
        add(add(pos, scale(right, x + off)), [0.0, y, 0.0])
    };
    for seg in path.windows(2) {
        let (a, b) = (seg[0], seg[1]);
        let l = b.dist - a.dist;
        if l < 1e-5 {
            continue;
        }
        let mut pieces = Vec::new();
        match dash {
            None => pieces.push((0.0, 1.0)),
            Some((on, off)) => {
                let period = on + off;
                let mut d = (a.dist / period).floor() * period;
                while d < b.dist {
                    let (s, e) = (d.max(a.dist), (d + on).min(b.dist));
                    if e > s {
                        pieces.push(((s - a.dist) / l, (e - a.dist) / l));
                    }
                    d += period;
                }
            }
        }
        for (t0, t1) in pieces {
            if !keep() {
                continue;
            }
            mesh.quad(at(&a, t0, b, -w / 2.0), at(&a, t0, b, w / 2.0), at(&a, t1, b, w / 2.0), at(&a, t1, b, -w / 2.0), color);
        }
    }
}

/// The pieces of a centre line along `path` as (from, to, solid) in path
/// distance: a dashed guide line as a rule, a single solid line where
/// turning across or overtaking is not allowed, that is within
/// `road.solid_approach` of either end (the junctions) and around bends that
/// turn more than `road.no_pass_turn_deg` within `road.no_pass_window`.
pub fn centre_line_pieces(kit: &Kit, path: &[PathPoint]) -> Vec<(f32, f32, bool)> {
    let len = path.last().map_or(0.0, |p| p.dist);
    let approach = kit.num("road.solid_approach");
    let window = kit.num("road.no_pass_window");
    let limit = kit.num("road.no_pass_turn_deg").to_radians();
    let mut solid: Vec<(f32, f32)> = vec![(0.0, approach.min(len)), ((len - approach).max(0.0), len)];
    // turn at each inner point, then the turn summed over a window around it
    let turns: Vec<(f32, f32)> = path
        .windows(3)
        .map(|t| {
            let (a, b) = (norm(sub(t[1].pos, t[0].pos)), norm(sub(t[2].pos, t[1].pos)));
            (t[1].dist, dot(a, b).clamp(-1.0, 1.0).acos())
        })
        .collect();
    for &(d, _) in &turns {
        let sum: f32 = turns.iter().filter(|(e, _)| (e - d).abs() <= window / 2.0).map(|t| t.1).sum();
        if sum > limit {
            solid.push(((d - window / 2.0).max(0.0), (d + window / 2.0).min(len)));
        }
    }
    solid.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f32, f32)> = Vec::new();
    for (a, b) in solid {
        match merged.last_mut() {
            Some(m) if a <= m.1 => m.1 = m.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    // dashed stretches hold whole dashes only, on the dash rhythm of the
    // whole line (dashes start at multiples of dash + gap); the rest of a
    // cut dash goes to the solid piece beside it
    let (on, off) = (kit.num("road.dash_length"), kit.num("road.dash_gap"));
    let period = on + off;
    let mut solid = vec![];
    let mut at = 0.0;
    for (a, b) in merged.iter().copied().chain(std::iter::once((len, len))) {
        if a > at {
            // the dashed stretch at..a: from the first dash starting in it
            // to the end of the last dash ending in it
            let first = (at / period).ceil() * period;
            let last = ((a - on) / period).floor() * period + on;
            if last > first {
                solid.push((at, first));
                solid.push((last, a));
            } else {
                solid.push((at, a));
            }
        }
        solid.push((a, b));
        at = at.max(b);
    }
    solid.retain(|(a, b)| b > a);
    solid.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut merged: Vec<(f32, f32)> = Vec::new();
    for (a, b) in solid {
        match merged.last_mut() {
            Some(m) if a <= m.1 + 1e-4 => m.1 = m.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    let mut pieces = Vec::new();
    let mut at = 0.0;
    for (a, b) in merged {
        if a > at {
            pieces.push((at, a, false));
        }
        if b > a {
            pieces.push((a.max(at), b, true));
        }
        at = at.max(b);
    }
    if at < len {
        pieces.push((at, len, false));
    }
    pieces
}

/// The part of `path` between two path distances, cut on its segments.
fn sub_path(path: &[PathPoint], from: f32, to: f32) -> Vec<PathPoint> {
    let point = |d: f32| {
        let i = path.partition_point(|p| p.dist <= d).clamp(1, path.len() - 1);
        let (a, b) = (path[i - 1], path[i]);
        let t = if b.dist > a.dist { ((d - a.dist) / (b.dist - a.dist)).clamp(0.0, 1.0) } else { 0.0 };
        PathPoint { pos: lerp(a.pos, b.pos, t), right: lerp(a.right, b.right, t), dist: d }
    };
    let mut out = vec![point(from)];
    out.extend(path.iter().filter(|p| p.dist > from && p.dist < to).copied());
    out.push(point(to));
    out
}

/// Path distances from the start of the first to the end of the last bay
/// on a side, with their end lines.
fn bay_span(bays: &[BayMark], side: f32) -> Option<(f32, f32)> {
    let w = bays.iter().filter(|b| b.side == side);
    let a = w.clone().map(|b| b.dist - b.length / 2.0).reduce(f32::min)?;
    let b = w.map(|b| b.dist + b.length / 2.0).reduce(f32::max)?;
    Some((a - 0.15, b + 0.15))
}

/// Paints the centre line: all solid, or dashed with solid pieces where
/// `centre_line_pieces` forbids crossing it.
#[allow(clippy::too_many_arguments)]
fn centre_line(kit: &Kit, mesh: &mut Mesh, path: &[PathPoint], w: f32, y: f32, color: u8, all_solid: bool, keep: &mut dyn FnMut() -> bool) {
    if path.len() < 2 {
        return;
    }
    if all_solid {
        return paint(mesh, path, 0.0, w, y, color, None, keep);
    }
    let dash = Some((kit.num("road.dash_length"), kit.num("road.dash_gap")));
    for (a, b, solid) in centre_line_pieces(kit, path) {
        paint(mesh, &sub_path(path, a, b), 0.0, w, y, color, if solid { None } else { dash }, keep);
    }
}

#[allow(clippy::too_many_arguments)]
fn markings(kit: &Kit, mesh: &mut Mesh, path: &[PathPoint], class: RoadClass, sec: Section, rng: &mut Rng, wear: u8, bays: Option<&[BayMark]>) {
    let y = kit.num("road.surface_height") + kit.num("road.paint_lift");
    let w = kit.num("road.marking_width");
    let dash = Some((kit.num("road.dash_length"), kit.num("road.dash_gap")));
    let color = kit.color("road.marking");
    let fade = kit.num("road.wear_fade") * f32::from(wear);
    let mut keep = || !rng.chance(fade);
    let cw = sec.carriageway / 2.0;
    match class {
        RoadClass::Lane => {}
        RoadClass::Street => centre_line(kit, mesh, path, w, y, color, false, &mut keep),
        RoadClass::Main => {
            // two lanes each way only where the carriageway is wide enough;
            // there the centre line is solid all along
            let four = sec.carriageway >= kit.num("road.two_lane_carriageway");
            centre_line(kit, mesh, path, w, y, color, four, &mut keep);
            if four {
                paint(mesh, path, -cw / 2.0, w, y, color, dash, &mut keep);
                paint(mesh, path, cw / 2.0, w, y, color, dash, &mut keep);
            }
        }
        RoadClass::Avenue => {
            let m = class.median(kit) / 2.0;
            let mid = m + (cw - m) / 2.0;
            paint(mesh, path, -mid, w, y, color, dash, &mut keep);
            paint(mesh, path, mid, w, y, color, dash, &mut keep);
        }
    }
    // parking strips: an edge line along the carriageway and short lines
    // between the bays
    if sec.parking > 0.0 {
        let bay = kit.num("road.bay_length");
        for side in [-1.0f32, 1.0] {
            let edge = match bays {
                None => path.to_vec(),
                Some(bays) => match bay_span(bays, side) {
                    Some((a, b)) => sub_path(path, a.max(0.0), b.min(path.last().map_or(0.0, |p| p.dist))),
                    None => Vec::new(),
                },
            };
            if edge.len() >= 2 {
                paint(mesh, &edge, side * (cw + w / 2.0), w, y, color, None, &mut keep);
            }
            match bays {
                // every bay_length along the strip
                None => paint(mesh, path, side * (cw + sec.parking / 2.0), sec.parking - w, y, color, Some((w, bay - w)), &mut keep),
                // a line at both ends of each given bay on this side
                Some(bays) => {
                    let len = path.last().map_or(0.0, |p| p.dist);
                    let mut lines: Vec<f32> = bays.iter().filter(|b| b.side == side).flat_map(|b| [b.dist - b.length / 2.0 - w, b.dist + b.length / 2.0]).collect();
                    lines.sort_by(f32::total_cmp);
                    lines.dedup_by(|a, b| (*a - *b).abs() < w);
                    for d in lines.into_iter().filter(|d| *d >= 0.0 && d + w <= len) {
                        paint(mesh, &sub_path(path, d, d + w), side * (cw + sec.parking / 2.0), sec.parking - w, y, color, None, &mut keep);
                    }
                }
            }
        }
    }
}

/// A parking bay between two of the short lines `markings` paints across
/// a parking strip: its middle on the ground (x, z), the unit direction of
/// the traffic on its side, and its length between the lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkingBay {
    pub at: [f32; 2],
    pub dir: [f32; 2],
    pub length: f32,
}

/// The parking bays of a street drawn by `along_section` along `points`
/// with section `sec`, on both sides; empty where the street has no
/// parking strip. A bay lies exactly between two painted lines, so a car
/// put on its middle along `dir` stands inside the marking, also in bends.
pub fn parking_bays(kit: &Kit, sec: Section, points: &[[f32; 2]]) -> Vec<ParkingBay> {
    if sec.parking <= 0.0 {
        return Vec::new();
    }
    let path = sample_path(points);
    let Some(total) = path.last().map(|p| p.dist) else {
        return Vec::new();
    };
    let (bay, w) = (kit.num("road.bay_length"), kit.num("road.marking_width"));
    // the point at distance `d` along the centre line, `x` to its right
    // (with the same mitre stretch as the paint)
    let at = |d: f32, x: f32| -> V3 {
        let i = path.partition_point(|p| p.dist <= d).clamp(1, path.len() - 1);
        let (a, b) = (path[i - 1], path[i]);
        let t = ((d - a.dist) / (b.dist - a.dist).max(1e-5)).clamp(0.0, 1.0);
        add(lerp(a.pos, b.pos, t), scale(lerp(a.right, b.right, t), x))
    };
    let mut out = Vec::new();
    for side in [1.0f32, -1.0] {
        let x = side * (sec.carriageway / 2.0 + sec.parking / 2.0);
        let mut k = 0.0;
        while (k + 1.0) * bay <= total {
            let (s, e) = (at(k * bay + w, x), at((k + 1.0) * bay, x));
            let d = sub(e, s);
            let l = (d[0] * d[0] + d[2] * d[2]).sqrt();
            if l > 1e-3 {
                // traffic keeps right: on the left side it runs against the line
                let dir = [side * d[0] / l, side * d[2] / l];
                out.push(ParkingBay { at: [(s[0] + e[0]) / 2.0, (s[2] + e[2]) / 2.0], dir, length: l });
            }
            k += 1.0;
        }
    }
    out
}

/// Irregular flat patch (pothole, repair patch) on the surface.
fn blotch(mesh: &mut Mesh, c: V3, r: f32, rng: &mut Rng, color: u8) {
    let n = 6;
    let pts: Vec<V3> = (0..n)
        .map(|i| {
            let a = std::f32::consts::TAU * (i as f32 + rng.range(-0.25, 0.25)) / n as f32;
            let rr = r * rng.range(0.6, 1.0);
            [c[0] + rr * a.cos(), c[1], c[2] + rr * a.sin()]
        })
        .collect();
    for i in 0..n {
        // fan wound to face up
        mesh.tri(c, pts[(i + 1) % n], pts[i], color);
    }
}

/// Patches, potholes, cracks and weeds for a worn road.
fn wear_details(kit: &Kit, mesh: &mut Mesh, path: &[PathPoint], sec: Section, rng: &mut Rng, wear: u8) {
    if wear == 0 {
        return;
    }
    let len = path.last().map_or(0.0, |p| p.dist);
    let cw = sec.carriageway / 2.0;
    let y = kit.num("road.surface_height") + kit.num("road.paint_lift") * 0.5;
    let area = len * cw * 2.0;
    let per_100 = kit.num(&format!("road.wear{wear}.defects_per_100m2"));
    let count = (area / 100.0 * per_100).round() as usize;
    // keep defects a few metres inside the piece, so cracks never leave it
    let sample = |rng: &mut Rng| {
        let d = rng.range(len.min(1.0), (len - 3.0).max(len.min(1.0)));
        let i = path.partition_point(|p| p.dist <= d).clamp(1, path.len() - 1);
        let (a, b) = (path[i - 1], path[i]);
        let t = if b.dist > a.dist { (d - a.dist) / (b.dist - a.dist) } else { 0.0 };
        (lerp(a.pos, b.pos, t), norm(lerp(a.right, b.right, t)), norm(sub(b.pos, a.pos)))
    };
    for _ in 0..count {
        let (p, right, fwd) = sample(rng);
        let x = rng.range(-cw * 0.85, cw * 0.85);
        let c = add(add(p, scale(right, x)), [0.0, y, 0.0]);
        let kind = rng.unit();
        if kind < 0.4 {
            blotch(mesh, c, rng.range(0.6, 1.4), rng, kit.color("road.patch"));
        } else if kind < 0.4 + 0.3 * f32::from(wear - 1) + 0.15 {
            blotch(mesh, c, rng.range(0.25, 0.6), rng, kit.color("road.pothole"));
        } else {
            // crack: a short zig-zag of thin dark strips
            let mut q = c;
            for _ in 0..3 {
                let step = add(scale(fwd, rng.range(0.4, 0.9)), scale(right, rng.range(-0.4, 0.4)));
                let next = add(q, step);
                let side = scale(norm(crate::mesh::cross([0.0, 1.0, 0.0], step)), 0.03);
                mesh.quad(sub(q, side), add(q, side), add(next, side), sub(next, side), kit.color("road.pothole"));
                q = next;
            }
        }
    }
    if wear >= 2 {
        // weeds in the sidewalk joints
        let sw = sec.sidewalk;
        let walk_y = kit.num("road.curb_height");
        for _ in 0..(len / kit.num("road.weed_spacing")) as usize {
            let (p, right, _) = sample(rng);
            let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
            let x = side * (sec.curb() + rng.range(0.3, sw - 0.1));
            let c = add(add(p, scale(right, x)), [0.0, walk_y, 0.0]);
            crate::nature::tuft(mesh, c, rng.range(0.2, 0.35), rng, kit.color("nature.weed"));
        }
    }
}

fn construction_props(kit: &Kit, mesh: &mut Mesh, path: &[PathPoint], sec: Section, rng: &mut Rng) {
    let cw = sec.carriageway / 2.0;
    let y = kit.num("road.surface_height");
    let spacing = kit.num("road.cone_spacing");
    let len = path.last().map_or(0.0, |p| p.dist);
    // cones along both edges of the carriageway
    let mut d = spacing / 2.0;
    while d < len {
        let i = path.partition_point(|p| p.dist <= d).clamp(1, path.len() - 1);
        let (a, b) = (path[i - 1], path[i]);
        let t = if b.dist > a.dist { (d - a.dist) / (b.dist - a.dist) } else { 0.0 };
        let p = lerp(a.pos, b.pos, t);
        let right = norm(lerp(a.right, b.right, t));
        for side in [-1.0, 1.0] {
            cone(kit, mesh, add(add(p, scale(right, side * (cw - 0.4))), [0.0, y, 0.0]));
        }
        d += spacing;
    }
    // a barrier across each end
    for (p, inward) in [(path[0], 1.0), (path[path.len() - 1], -1.0)] {
        let fwd = if inward > 0.0 { norm(sub(path[1].pos, path[0].pos)) } else { norm(sub(path[path.len() - 2].pos, p.pos)) };
        let base = add(add(p.pos, scale(fwd, 0.6)), [0.0, y, 0.0]);
        barrier(kit, mesh, base, p.right, cw * 1.2);
    }
    // a heap of gravel on a random spot
    let p = path[rng.below(path.len())];
    let c = add(add(p.pos, scale(p.right, rng.range(-cw * 0.5, cw * 0.5))), [0.0, y, 0.0]);
    let r = kit.num("road.heap_radius");
    mesh.blob(add(c, [0.0, 0.0, 0.0]), [r, r * 0.5, r], rng, 0.2, kit.color("road.gravel"));
}

/// Traffic cone standing at `p`.
pub fn cone(kit: &Kit, mesh: &mut Mesh, p: V3) {
    let h = kit.num("road.cone_height");
    mesh.cuboid(add(p, [-0.18, 0.0, -0.18]), add(p, [0.18, 0.04, 0.18]), kit.color("site.cone"), false);
    mesh.cylinder(add(p, [0.0, 0.04, 0.0]), 0.14, 0.0, h, 6, kit.color("site.cone"), false);
    mesh.cylinder(add(p, [0.0, 0.04 + h * 0.45, 0.0]), 0.088, 0.072, h * 0.15, 6, kit.color("site.stripe"), false);
}

/// Striped barrier of width `w` centred at `p`, its board along `right`.
pub fn barrier(kit: &Kit, mesh: &mut Mesh, p: V3, right: V3, w: f32) {
    let h = kit.num("road.barrier_height");
    let right = norm(right);
    for s in [-0.5, 0.5] {
        let foot = add(p, scale(right, s * w * 0.9));
        mesh.beam(foot, add(foot, [0.0, h, 0.0]), 0.08, kit.color("site.frame"));
    }
    let n = 6;
    for i in 0..n {
        let a = add(add(p, scale(right, w * (i as f32 / n as f32 - 0.5))), [0.0, h * 0.8, 0.0]);
        let b = add(add(p, scale(right, w * ((i + 1) as f32 / n as f32 - 0.5))), [0.0, h * 0.8, 0.0]);
        let color = if i % 2 == 0 { kit.color("site.cone") } else { kit.color("site.stripe") };
        mesh.beam_wh(a, b, 0.05, 0.22, color);
    }
}

/// The paving of both sidewalks as patterns on a thin layer above them:
/// large slabs, and behind the kerb of a wide sidewalk a strip of small
/// stones.
fn sidewalk_paving(kit: &Kit, mesh: &mut Mesh, path: &[PathPoint], sec: Section) {
    let kc = sec.curb();
    let (mut x0, x1) = (kc + kit.num("road.curb_width"), kc + sec.sidewalk);
    let y = kit.num("road.curb_height") + kit.num("road.paint_lift");
    if sec.sidewalk >= kit.num("paving.strip_min_sidewalk") {
        let w = kit.num("paving.strip_width");
        for side in [-1.0f32, 1.0] {
            paint_patterned(mesh, path, side * x0, side * (x0 + w), y, kit.color("paving.strip"), Pattern::CobbleRowsLarge);
        }
        x0 += w;
    }
    for side in [-1.0f32, 1.0] {
        paint_patterned(mesh, path, side * x0, side * x1, y, kit.color("road.sidewalk"), Pattern::Slabs);
    }
}

/// A band between the offsets `xa` and `xb` along the path at height `y`
/// that carries `pattern`, laid along the path: across the band the pattern
/// starts at `xa`, along it at the start of the path. The rows of a cobble
/// pattern run along the path.
fn paint_patterned(mesh: &mut Mesh, path: &[PathPoint], xa: f32, xb: f32, y: f32, color: u8, pattern: Pattern) {
    let (lo, hi) = (xa.min(xb), xa.max(xb));
    let at = |p: &PathPoint, x: f32| add(add(p.pos, scale(p.right, x)), [0.0, y, 0.0]);
    // the rows of cobbles run along the street, slabs lie across it
    let along = pattern != Pattern::Slabs;
    let uv = |p: &PathPoint, x: f32| if along { [p.dist, (x - xa).abs()] } else { [(x - xa).abs(), p.dist] };
    for seg in path.windows(2) {
        let (a, b) = (&seg[0], &seg[1]);
        if b.dist - a.dist < 1e-5 {
            continue;
        }
        mesh.tri_patterned([at(a, lo), at(a, hi), at(b, hi)], color, pattern, [uv(a, lo), uv(a, hi), uv(b, hi)]);
        mesh.tri_patterned([at(a, lo), at(b, hi), at(b, lo)], color, pattern, [uv(a, lo), uv(b, hi), uv(b, lo)]);
    }
}

/// Street drainage: a gully grate in the gutter on both sides every
/// `road.drain_spacing`, and a round manhole cover in the middle of the
/// right-hand lane every `road.manhole_spacing`.
fn drains(kit: &Kit, mesh: &mut Mesh, path: &[PathPoint], sec: Section) {
    let len = path.last().map_or(0.0, |p| p.dist);
    let cw = sec.carriageway / 2.0;
    let y = kit.num("road.surface_height") + kit.num("road.paint_lift");
    let (gl, gw) = (kit.num("road.grate_length"), kit.num("road.grate_width"));
    let grate = kit.color("road.grate");
    let frame = kit.color("road.grate_frame");
    let at = |d: f32| {
        let i = path.partition_point(|p| p.dist <= d).clamp(1, path.len() - 1);
        let (a, b) = (path[i - 1], path[i]);
        let t = if b.dist > a.dist { (d - a.dist) / (b.dist - a.dist) } else { 0.0 };
        (lerp(a.pos, b.pos, t), norm(lerp(a.right, b.right, t)), norm(sub(b.pos, a.pos)))
    };
    let spacing = kit.num("road.drain_spacing");
    let mut d = spacing / 2.0;
    while d < len - gl {
        let (p, right, fwd) = at(d);
        for side in [-1.0f32, 1.0] {
            let c = add(add(p, scale(right, side * (sec.curb() - gw / 2.0 - 0.05))), [0.0, y, 0.0]);
            let (u, v) = (scale(fwd, gl / 2.0), scale(right, gw / 2.0));
            let corner = |su: f32, sv: f32, k: f32| add(add(c, scale(u, su * k)), scale(v, sv * k));
            // frame, then the darker grate a little inside and above it
            mesh.quad(corner(-1.0, -1.0, 1.0), corner(-1.0, 1.0, 1.0), corner(1.0, 1.0, 1.0), corner(1.0, -1.0, 1.0), frame);
            let lift = |q: V3| add(q, [0.0, 0.003, 0.0]);
            mesh.quad(lift(corner(-1.0, -1.0, 0.8)), lift(corner(-1.0, 1.0, 0.8)), lift(corner(1.0, 1.0, 0.8)), lift(corner(1.0, -1.0, 0.8)), grate);
        }
        d += spacing;
    }
    let spacing = kit.num("road.manhole_spacing");
    let r = kit.num("road.manhole_radius");
    let mut d = spacing / 2.0 + spacing / 4.0;
    while d < len - r {
        let (p, right, _) = at(d);
        let c = add(add(p, scale(right, cw / 2.0)), [0.0, y - 0.004, 0.0]);
        mesh.cylinder(c, r, r, 0.008, 12, kit.color("road.manhole"), true);
        d += spacing;
    }
}

#[allow(clippy::too_many_arguments)]
fn build_along(kit: &Kit, seed: u64, class: RoadClass, sec: Section, state: RoadState, path: &[PathPoint], width_at: &dyn Fn(f32) -> f32, keys: &[u64], bays: Option<&[BayMark]>) -> Mesh {
    let mut mesh = Mesh::new();
    let mut rng = Rng::for_object(seed, "road", keys);
    extrude(&mut mesh, path, &profile(kit, class, sec, state), width_at);
    match state {
        RoadState::Construction => construction_props(kit, &mut mesh, path, sec, &mut rng),
        _ => {
            markings(kit, &mut mesh, path, class, sec, &mut rng, state.wear(), bays);
            // the lanes of the old town are cobbled
            if class == RoadClass::Lane && kit.num("road.lane.cobbled") > 0.0 {
                let half = sec.carriageway / 2.0;
                let y = kit.num("road.surface_height") + kit.num("road.paint_lift") / 2.0;
                paint_patterned(&mut mesh, path, -half, half, y, kit.color("paving.cobble"), Pattern::CobbleArcs);
            }
            // parking strips are cobbled, the rows along the kerb
            if sec.parking > 0.0 && kit.num("road.parking_cobbled") > 0.0 {
                let (cw, kc) = (sec.carriageway / 2.0, sec.curb());
                let y = kit.num("road.surface_height") + kit.num("road.paint_lift") / 2.0;
                for side in [-1.0f32, 1.0] {
                    paint_patterned(&mut mesh, path, side * kc, side * cw, y, kit.color("paving.cobble"), Pattern::CobbleRowsLarge);
                }
            }
            // a dark gutter along the foot of both kerbs
            let (gutter, kc) = (kit.num("road.gutter_width"), sec.curb());
            if gutter > 0.0 {
                let y = kit.num("road.surface_height") + kit.num("road.paint_lift");
                for side in [-1.0f32, 1.0] {
                    paint(&mut mesh, path, side * (kc - gutter / 2.0), gutter, y, kit.color("road.gutter"), None, &mut || true);
                }
            }
            drains(kit, &mut mesh, path, sec);
            if (width_at(0.0) - width_at(1.0)).abs() < 1e-4 {
                sidewalk_paving(kit, &mut mesh, path, sec);
            }
            wear_details(kit, &mut mesh, path, sec, &mut rng, state.wear());
        }
    }
    mesh
}

/// Straight piece of length `len`, centred on the origin, along +Z.
/// `key` makes worn details differ between pieces (e.g. a cell hash).
pub fn straight(kit: &Kit, seed: u64, class: RoadClass, state: RoadState, len: f32, key: u64) -> Mesh {
    let steps = (len / kit.num("road.segment_length")).ceil().max(1.0) as usize;
    let pts: Vec<[f32; 2]> = (0..=steps).map(|i| [0.0, -len / 2.0 + len * i as f32 / steps as f32]).collect();
    build_along(kit, seed, class, Section::of(kit, class), state, &sample_path(&pts), &|_| 1.0, &[0, key], None)
}

/// Road along a ground polyline, corners mitred so that every band keeps its
/// width through bends, the cross-section scaled sideways by `squeeze` (a
/// street narrower or wider than the kit's class).
pub fn along(kit: &Kit, seed: u64, class: RoadClass, state: RoadState, points: &[[f32; 2]], squeeze: f32, key: u64) -> Mesh {
    if points.len() < 2 {
        return Mesh::new();
    }
    let mut path = sample_path(points);
    for p in &mut path {
        p.right = scale(p.right, squeeze);
    }
    build_along(kit, seed, class, Section::of(kit, class), state, &path, &|_| 1.0, &[3, key], None)
}

/// Road along a ground polyline like [`along`], with its own cross-section
/// (see [`Section::fit`]) instead of a sideways squeeze.
pub fn along_section(kit: &Kit, seed: u64, class: RoadClass, sec: Section, state: RoadState, points: &[[f32; 2]], key: u64) -> Mesh {
    if points.len() < 2 {
        return Mesh::new();
    }
    build_along(kit, seed, class, sec, state, &sample_path(points), &|_| 1.0, &[3, key], None)
}

/// A parking bay to paint in the parking strip: its middle at `dist` along
/// the centre line, on the `side` (1.0 right of the direction of the points,
/// -1.0 left) and its `length` between the two lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BayMark {
    pub dist: f32,
    pub side: f32,
    pub length: f32,
}

/// Like [`along_section`], with the lines of the parking strip only at the
/// ends of the given bays (where the cars of the game stand), not every
/// `road.bay_length`.
#[allow(clippy::too_many_arguments)]
pub fn along_section_bays(kit: &Kit, seed: u64, class: RoadClass, sec: Section, state: RoadState, points: &[[f32; 2]], key: u64, bays: &[BayMark]) -> Mesh {
    if points.len() < 2 {
        return Mesh::new();
    }
    build_along(kit, seed, class, sec, state, &sample_path(points), &|_| 1.0, &[3, key], Some(bays))
}

/// Quarter curve turning towards +X with centre-line radius `radius`. Starts
/// at the origin heading +Z, ends at (radius, 0, radius) heading +X.
pub fn curve(kit: &Kit, seed: u64, class: RoadClass, state: RoadState, radius: f32, key: u64) -> Mesh {
    let n = kit.num("road.curve_segments") as usize;
    let pts: Vec<[f32; 2]> = (0..=n)
        .map(|i| {
            let a = std::f32::consts::FRAC_PI_2 * i as f32 / n as f32;
            [radius - radius * a.cos(), radius * a.sin()]
        })
        .collect();
    build_along(kit, seed, class, Section::of(kit, class), state, &sample_path(&pts), &|_| 1.0, &[1, key], None)
}

/// Width transition from `from` (at -len/2) to the wider or narrower `to`
/// (at +len/2), drawn with the profile of the wider class.
pub fn transition(kit: &Kit, seed: u64, from: RoadClass, to: RoadClass, state: RoadState, len: f32, key: u64) -> Mesh {
    let (wf, wt) = (from.total_width(kit), to.total_width(kit));
    let wide = if wt >= wf { to } else { from };
    let wmax = wf.max(wt);
    let steps = (len / kit.num("road.segment_length")).ceil().max(2.0) as usize;
    let pts: Vec<[f32; 2]> = (0..=steps).map(|i| [0.0, -len / 2.0 + len * i as f32 / steps as f32]).collect();
    let smooth = move |d: f32| {
        let t = (d / len).clamp(0.0, 1.0);
        let s = t * t * (3.0 - 2.0 * t);
        (wf + (wt - wf) * s) / wmax
    };
    build_along(kit, seed, wide, Section::of(kit, wide), state, &sample_path(&pts), &smooth, &[2, key], None)
}

/// Square junction piece of side `total_width`, centred on the origin. One
/// arm is a dead end, two opposite arms a straight, two adjacent a corner,
/// three a T and four a crossing.
pub fn junction(kit: &Kit, seed: u64, class: RoadClass, state: RoadState, arms: Arms, key: u64) -> Mesh {
    let mut mesh = Mesh::new();
    let mut rng = Rng::for_object(seed, "road", &[3, key]);
    let half = class.total_width(kit) / 2.0;
    let cw = class.carriageway(kit) / 2.0;
    let bands = profile(kit, class, Section::of(kit, class), state);
    let walk = bands[0];
    let road = bands.iter().find(|b| b.y < walk.y || state == RoadState::Construction).copied().unwrap_or(walk);
    let road_c = if state == RoadState::Construction { kit.color("road.gravel") } else { kit.color("road.asphalt") };
    let edges = [-half, -cw, cw, half];
    // cells: (ix, iz) in 0..3; arms +Z -> (1,2), -X -> (0,1), -Z -> (1,0), +X -> (2,1)
    for ix in 0..3 {
        for iz in 0..3 {
            let is_road = match (ix, iz) {
                (1, 1) => true,
                (1, 2) => arms[0],
                (0, 1) => arms[1],
                (1, 0) => arms[2],
                (2, 1) => arms[3],
                _ => false,
            };
            let (y, c) = if is_road { (road.y, road_c) } else { (walk.y, walk.color) };
            mesh.cuboid([edges[ix], 0.0, edges[iz]], [edges[ix + 1], y, edges[iz + 1]], c, false);
        }
    }
    if state != RoadState::Construction {
        // zebra crossing on every arm
        let y = kit.num("road.surface_height") + kit.num("road.paint_lift");
        let stripe = kit.num("road.zebra_stripe");
        let color = kit.color("road.marking");
        let n = ((2.0 * cw) / (2.0 * stripe)).floor() as i32;
        let inner = cw + 0.3;
        let depth = (half - cw - 0.6).max(1.0);
        let wear = state.wear();
        let fade = kit.num("road.wear_fade") * f32::from(wear);
        for (arm, yaw) in [(0, 0.0f32), (1, -std::f32::consts::FRAC_PI_2), (2, std::f32::consts::PI), (3, std::f32::consts::FRAC_PI_2)] {
            if !arms[arm] {
                continue;
            }
            let at = Place::at([0.0, 0.0, 0.0]).yaw(yaw);
            for i in 0..n {
                if rng.chance(fade) {
                    continue;
                }
                let x0 = -cw + stripe * 0.5 + 2.0 * stripe * i as f32;
                let (a, b) = ([x0, y, inner], [x0 + stripe, y, inner + depth]);
                mesh.quad(at.apply([a[0], y, a[2]]), at.apply([a[0], y, b[2]]), at.apply([b[0], y, b[2]]), at.apply([b[0], y, a[2]]), color);
            }
        }
    } else {
        for (arm, p) in [(0usize, [0.0, 0.0, cw]), (1, [-cw, 0.0, 0.0]), (2, [0.0, 0.0, -cw]), (3, [cw, 0.0, 0.0])] {
            if arms[arm] {
                cone(kit, &mut mesh, add(p, [0.0, road.y, 0.0]));
            }
        }
    }
    if state.wear() > 0 {
        let path = sample_path(&[[0.0, -half], [0.0, half]]);
        wear_details(kit, &mut mesh, &path, Section::of(kit, class), &mut rng, state.wear());
    }
    mesh
}
