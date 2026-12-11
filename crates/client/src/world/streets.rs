//! Street surfaces from the procedural street kit (`procgen::roads`) along
//! the city's street network (`roads::StreetNet`). Segments that run through
//! plain bends (a node with two arms of the same street) are joined into one
//! chain and drawn as one band with mitred corners, so carriageway, markings
//! and sidewalks keep their width round every bend; sharp bends get an arc.
//! The bands are narrowed to the width the game gives the street class and
//! stop where they meet a junction. A junction plate covers every node where
//! streets meet at any angle: asphalt between the arms with curb corners
//! rounded to `curb_radius`, sidewalk between neighbouring arms. Stop lines
//! mark where side streets meet a junction, lamps line the bigger streets.
//! Pieces are draped over the terrain and merged into one mesh per terrain
//! chunk, drawn with vertex colours and one shared material.

use super::frame::WorldFrame;
use super::furniture;
use super::roads::StreetNet;
use super::terrain::HeightGrid;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use procgen::mesh::{Place, V3};
use procgen::pattern::Pattern;
use procgen::roads::{RoadClass, RoadState, Section};
use procgen::Kit;

/// How the streets of a city are drawn.
#[derive(Clone, Copy)]
pub struct Layout {
    pub seed: u64,
    /// Terrain cells per chunk side.
    pub chunk_cells: usize,
    /// Height above the terrain, metres.
    pub lift: f32,
    /// Curb radius at junction corners, metres.
    pub curb_radius: f32,
    /// Centre-line radius for sharp bends inside a street, metres.
    pub bend_radius: f32,
    /// Turning circle at a blind end: radius past the carriageway edge, metres.
    pub turning_extra: f32,
}

/// Street class from its key (`lane`, `street`, `main`, `avenue`).
pub fn class_of(key: &str) -> Option<RoadClass> {
    RoadClass::ALL.into_iter().find(|c| c.key() == key)
}

/// Distance of the first lamp from the end of a street band, metres:
/// behind the zebra crossing (`town.crosswalk_depth` after half a metre).
const LAMP_START_M: f32 = 5.0;

/// A street band leaves a junction straight along its arm for this long
/// before it follows its curve, so that its end meets the plate square.
const CLIP_LEAD_M: f32 = 0.6;

/// One arm of a junction in the scene plane: unit direction away from the
/// node, half carriageway and half full width (both as drawn).
#[derive(Clone, Copy, Debug)]
struct Arm {
    dir: Vec2,
    /// From the centre line to the curb (carriageway and parking strip).
    half_road: f32,
    half_width: f32,
    /// Half the carriageway cars drive on.
    half_drive: f32,
}

/// Least distance (m) of a lamp post from the carriageway edge.
const LAMP_BEHIND_CURB_M: f32 = 0.35;

/// Cross-section of a street the game makes `width` metres wide.
fn section(kit: &Kit, class: RoadClass, width: f64) -> Section {
    Section::fit(kit, class, width as f32)
}

/// How far the street bands stay back from a node so that neighbouring arms
/// do not overlap and the rounded curb corners fit: per pair of neighbouring
/// arms the larger of the house-line corner and the far end of the curb arc.
fn trim(arms: &[Arm], curb_radius: f32) -> f32 {
    if arms.len() < 2 {
        return 0.0;
    }
    let mut t: f32 = 0.0;
    for i in 0..arms.len() {
        let (a, b) = (arms[i], arms[(i + 1) % arms.len()]);
        let angle = angle_between(a.dir, b.dir);
        if angle < std::f32::consts::PI - 1e-3 {
            t = t.max(a.half_width.max(b.half_width) / (angle / 2.0).tan().max(0.05));
        }
        if let Some(c) = Corner::of(a, b, curb_radius) {
            t = t.max(c.reach_a).max(c.reach_b);
        }
    }
    let widest = arms.iter().map(|a| a.half_width).fold(0.0, f32::max);
    t.min(3.0 * widest)
}

fn left(d: Vec2) -> Vec2 {
    Vec2::new(-d.y, d.x)
}

/// The rounded curb corner between arm `a` and the next arm `b` (counter-
/// clockwise): the carriageway edges facing each other meet in a sharp
/// corner, which an arc of the curb radius replaces. None where the arms
/// open wider than a straight line (no corner to round).
struct Corner {
    /// Arc points from the edge of `a` to the edge of `b`.
    arc: Vec<Vec2>,
    /// Distance from the node along each arm where the arc ends.
    reach_a: f32,
    reach_b: f32,
    /// Centre of the arc.
    centre: Vec2,
}

impl Corner {
    fn of(a: Arm, b: Arm, radius: f32) -> Option<Corner> {
        let angle = angle_between(a.dir, b.dir);
        if angle >= std::f32::consts::PI - 0.05 || radius <= 0.0 {
            return None;
        }
        let (na, nb) = (left(a.dir), -left(b.dir));
        // edge of a: na·hra + a·s, edge of b: nb·hrb + b·u; they meet where
        // a·s − b·u = nb·hrb − na·hra
        let rhs = nb * b.half_road - na * a.half_road;
        let det = -a.dir.perp_dot(b.dir);
        if det.abs() < 1e-4 {
            return None;
        }
        let s = rhs.perp_dot(-b.dir) / det;
        let u = a.dir.perp_dot(rhs) / det;
        let tan = (angle / 2.0).tan();
        // a sharp fork gets a smaller radius rather than a very long plate
        let r = radius.min(2.0 * a.half_width.max(b.half_width) * tan);
        let d = r / tan;
        let ta = na * a.half_road + a.dir * (s + d);
        let centre = ta + na * r;
        let (v0, v1) = (ta - centre, nb * b.half_road + b.dir * (u + d) - centre);
        let sweep = v0.angle_to(v1);
        let steps = (sweep.abs() / 10f32.to_radians()).ceil().max(1.0) as usize;
        let arc = (0..=steps).map(|k| centre + Vec2::from_angle(sweep * k as f32 / steps as f32).rotate(v0)).collect();
        Some(Corner { arc, reach_a: s + d, reach_b: u + d, centre })
    }

    /// The far side of a bend round this corner: the arc pushed out by the
    /// street's width from `a`'s edge to `b`'s, plus `extra` (half the
    /// widths beyond the carriageway at each end, for the sidewalk), so
    /// that the street keeps its width in the bend. Points from `b`'s side
    /// to `a`'s.
    fn outside(&self, a: Arm, b: Arm, extra: (f32, f32)) -> Vec<Vec2> {
        let last = self.arc.len().saturating_sub(1).max(1) as f32;
        self.arc
            .iter()
            .enumerate()
            .rev()
            .map(|(k, p)| {
                let t = k as f32 / last;
                let across = (2.0 * a.half_road + extra.0) * (1.0 - t) + (2.0 * b.half_road + extra.1) * t;
                let out = *p - self.centre;
                self.centre + out.normalize_or_zero() * (out.length() + across)
            })
            .collect()
    }
}

/// Counter-clockwise angle (scene x towards z) from `a` to `b`, 0..2π.
fn angle_between(a: Vec2, b: Vec2) -> f32 {
    (b.y.atan2(b.x) - a.y.atan2(a.x)).rem_euclid(std::f32::consts::TAU)
}

/// Adds a triangle facing up whatever the winding.
pub fn up_tri(m: &mut procgen::Mesh, a: V3, b: V3, c: V3, color: u8) {
    let cross_y = (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]);
    if cross_y >= 0.0 {
        m.tri(a, b, c, color);
    } else {
        m.tri(a, c, b, color);
    }
}

/// Junction plate at the origin: asphalt between the carriageway ends of all
/// arms with rounded curb corners, sidewalk between neighbouring arms up to
/// where their house lines meet. Arms sorted by angle. Also gives the
/// outline of its asphalt.
fn junction_plate(kit: &Kit, arms: &[Arm], t: f32, curb_radius: f32) -> (procgen::Mesh, Vec<[f32; 2]>) {
    let mut m = procgen::Mesh::new();
    let road_y = kit.num("road.surface_height");
    let walk_y = kit.num("road.curb_height");
    let (asphalt, walk) = (kit.color("road.asphalt"), kit.color("road.sidewalk"));
    let pt = |p: Vec2| [p.x, p.y];
    // the sidewalk carries its slabs, and behind the kerb of a rounded
    // corner the strip of small stones goes round with the kerb
    let paint_y = walk_y + kit.num("road.paint_lift");
    let (kerb_w, strip_w, strip_min) = (kit.num("road.curb_width"), kit.num("paving.strip_width"), kit.num("paving.strip_min_sidewalk"));
    let strip_color = kit.color("paving.strip");
    let slabs = |m: &mut procgen::Mesh, poly: &[[f32; 2]]| {
        let start = m.positions.len();
        super::poly::fill(m, poly, walk_y, walk);
        m.set_pattern(start, Pattern::Slabs, procgen::pattern::uv);
    };
    let mut road: Vec<[f32; 2]> = Vec::new();
    for i in 0..arms.len() {
        let (a, b) = (arms[i], arms[(i + 1) % arms.len()]);
        let (ca, cb) = (a.dir * t, b.dir * t);
        let (na, nb) = (left(a.dir), -left(b.dir));
        let (ra, rb) = (ca + na * a.half_road, cb + nb * b.half_road);
        let (wa, wb) = (ca + na * a.half_width, cb + nb * b.half_width);
        road.push(pt(ca - na * a.half_road));
        road.push(pt(ra));
        if arms.len() < 2 {
            continue;
        }
        let corner = Corner::of(a, b, curb_radius);
        // where the house lines meet (a straight line when the arms open wide)
        let house = (angle_between(a.dir, b.dir) < std::f32::consts::PI - 0.05).then(|| meet(wa, a.dir, wb, b.dir)).flatten();
        // the outside of a bend (two arms, the corner on the other side):
        // asphalt and sidewalk follow the inner curb at the street's width
        let bend = (arms.len() == 2 && corner.is_none()).then(|| Corner::of(b, a, curb_radius)).flatten();
        if let Some(inner) = &bend {
            let road_out = inner.outside(b, a, (0.0, 0.0));
            let wide = (b.half_width - b.half_road, a.half_width - a.half_road);
            let walk_out = inner.outside(b, a, wide);
            road.extend(road_out.iter().copied().map(pt));
            let mut walk_poly: Vec<[f32; 2]> = vec![pt(ra), pt(wa)];
            walk_poly.extend(walk_out.iter().copied().map(pt));
            walk_poly.push(pt(wb));
            walk_poly.push(pt(rb));
            walk_poly.extend(road_out.iter().rev().copied().map(pt));
            slabs(&mut m, &walk_poly);
            continue;
        }
        let mut walk_poly = vec![pt(ra), pt(wa)];
        walk_poly.extend(house.map(pt));
        walk_poly.push(pt(wb));
        walk_poly.push(pt(rb));
        if let Some(c) = &corner {
            road.extend(c.arc.iter().copied().map(pt));
            walk_poly.extend(c.arc.iter().rev().copied().map(pt));
        }
        slabs(&mut m, &walk_poly);
        let wide = |arm: Arm| arm.half_width - arm.half_road >= strip_min;
        if let Some(c) = corner.as_ref().filter(|_| wide(a) && wide(b)) {
            // the kerb line from arm a round the arc to arm b, each point
            // with the direction into the sidewalk
            let mut line = vec![(ra, na)];
            line.extend(c.arc.iter().map(|&p| (p, (c.centre - p).normalize_or_zero())));
            line.push((rb, nb));
            let at = |(p, n): (Vec2, Vec2), off: f32| [p.x + n.x * off, paint_y, p.y + n.y * off];
            // the rows follow the kerb: u is the length along it
            let mut u = 0.0;
            for w in line.windows(2) {
                let len = w[0].0.distance(w[1].0);
                if len < 1e-4 {
                    continue;
                }
                let (p0, p1, p2, p3) = (at(w[0], kerb_w), at(w[0], kerb_w + strip_w), at(w[1], kerb_w + strip_w), at(w[1], kerb_w));
                let (uv0, uv1, uv2, uv3) = ([u, 0.0], [u, strip_w], [u + len, strip_w], [u + len, 0.0]);
                // facing up whatever way the corner turns
                let up = (p1[2] - p0[2]) * (p2[0] - p0[0]) - (p1[0] - p0[0]) * (p2[2] - p0[2]) >= 0.0;
                if up {
                    m.tri_patterned([p0, p1, p2], strip_color, Pattern::CobbleRowsLarge, [uv0, uv1, uv2]);
                    m.tri_patterned([p0, p2, p3], strip_color, Pattern::CobbleRowsLarge, [uv0, uv2, uv3]);
                } else {
                    m.tri_patterned([p0, p2, p1], strip_color, Pattern::CobbleRowsLarge, [uv0, uv2, uv1]);
                    m.tri_patterned([p0, p3, p2], strip_color, Pattern::CobbleRowsLarge, [uv0, uv3, uv2]);
                }
                u += len;
            }
        }
    }
    super::poly::fill(&mut m, &road, road_y, asphalt);
    (m, road)
}

/// Turning circle at the blind end of a street (at the origin, the street
/// leaving along `arm.dir`): asphalt of `radius`, the sidewalk running round
/// it except where the street comes in. Also gives the asphalt outline.
fn turning_circle(kit: &Kit, arm: &Arm, radius: f32) -> (procgen::Mesh, Vec<[f32; 2]>) {
    const STEPS: usize = 32;
    let mut m = procgen::Mesh::new();
    let at = |r: f32, a: f32| [r * a.cos(), r * a.sin()];
    let road: Vec<[f32; 2]> = (0..STEPS).map(|k| at(radius, std::f32::consts::TAU * k as f32 / STEPS as f32)).collect();
    super::poly::fill(&mut m, &road, kit.num("road.surface_height"), kit.color("road.asphalt"));
    // the sidewalk ring leaves a gap as wide as the carriageway for the street
    let walk = arm.half_width - arm.half_road;
    if walk > 0.05 {
        let toward = arm.dir.y.atan2(arm.dir.x);
        let gap = (arm.half_road / radius).clamp(0.0, 1.0).asin();
        let (from, to) = (toward + gap, toward + std::f32::consts::TAU - gap);
        let n = STEPS;
        let arc = |r: f32| (0..=n).map(move |k| at(r, from + (to - from) * k as f32 / n as f32));
        let mut ring: Vec<[f32; 2]> = arc(radius + walk).collect();
        ring.extend(arc(radius).collect::<Vec<_>>().into_iter().rev());
        super::poly::fill(&mut m, &ring, kit.num("road.curb_height"), kit.color("road.sidewalk"));
    }
    (m, road)
}

/// Where the line through `p` along `d` meets the line through `q` along
/// `e` (None when they are about parallel).
fn meet(p: Vec2, d: Vec2, q: Vec2, e: Vec2) -> Option<Vec2> {
    let den = d.perp_dot(e);
    (den.abs() > 1e-4).then(|| p + d * ((q - p).perp_dot(e) / den))
}

/// Street meshes per terrain chunk.
pub fn build(
    kit: &Kit,
    layout: &Layout,
    net: &StreetNet,
    grid: &HeightGrid,
    frame: &WorldFrame,
    furnish: &super::style::FurnitureStyle,
    stands: &[[f32; 2]],
) -> Streets {
    let Layout { seed, chunk_cells, lift, curb_radius, bend_radius, turning_extra } = *layout;
    let scene = |n: usize| {
        let p = frame.to_scene(net.nodes[n].0, net.nodes[n].1, 0.0);
        Vec2::new(p.x, p.z)
    };
    // Arms of every node.
    let mut arms: Vec<Vec<(usize, Arm)>> = vec![Vec::new(); net.nodes.len()];
    for (si, s) in net.segments.iter().enumerate() {
        let sec = section(kit, s.class, s.width);
        let (half_road, half_drive) = (sec.curb(), sec.carriageway / 2.0);
        let half_width = s.width as f32 / 2.0;
        let d = (scene(s.b) - scene(s.a)).normalize_or_zero();
        arms[s.a].push((si, Arm { dir: d, half_road, half_width, half_drive }));
        arms[s.b].push((si, Arm { dir: -d, half_road, half_width, half_drive }));
    }
    for a in &mut arms {
        a.sort_by(|x, y| x.1.dir.y.atan2(x.1.dir.x).total_cmp(&y.1.dir.y.atan2(y.1.dir.x)));
    }
    // A node with two arms of the same street is a bend inside a chain, no
    // junction.
    let same = |x: usize, y: usize| {
        let (p, q) = (&net.segments[x], &net.segments[y]);
        p.class == q.class && (p.width - q.width).abs() < 0.05
    };
    let bend: Vec<bool> = arms.iter().map(|a| a.len() == 2 && same(a[0].0, a[1].0)).collect();
    let chain_list = chains(net, &arms, &bend);
    // Streets come in as polylines that curve right up to a junction. Each
    // arm points where its street crosses the circle the junction plate
    // takes (not along its first short segment), and each street band ends
    // on that circle, so plate and band meet edge to edge without a gap.
    let mut outward: HashMap<(usize, usize), Vec<Vec2>> = HashMap::default();
    for chain in &chain_list {
        let line: Vec<Vec2> = chain.nodes.iter().map(|&n| scene(n)).collect();
        outward.insert((chain.nodes[0], chain.segments[0]), line.clone());
        outward.insert((*chain.nodes.last().unwrap(), *chain.segments.last().unwrap()), line.into_iter().rev().collect());
    }
    let mut trims = vec![0.0f32; net.nodes.len()];
    // a blind end: the band stops where its curbs meet the turning circle,
    // whose centre lies `turning_extra` back along the street
    for (node, list) in arms.iter().enumerate() {
        if let [(_, a)] = list.as_slice() {
            // the circle sits back along the street, so that it reaches past
            // the end no further than the street itself would
            let r = a.half_road + turning_extra;
            trims[node] = turning_extra + (r * r - a.half_road * a.half_road).sqrt();
        }
    }
    for (node, list) in arms.iter_mut().enumerate() {
        if bend[node] || list.len() < 2 {
            continue;
        }
        let mut t = 0.0;
        for round in 0..3 {
            t = trim(&list.iter().map(|x| x.1).collect::<Vec<_>>(), curb_radius);
            for (si, arm) in list.iter_mut() {
                if let Some(d) = outward.get(&(node, *si)).and_then(|l| super::poly::heading_at(l, t.max(0.5))) {
                    arm.dir = d;
                }
            }
            if round < 2 {
                list.sort_by(|x, y| x.1.dir.y.atan2(x.1.dir.x).total_cmp(&y.1.dir.y.atan2(y.1.dir.x)));
            }
        }
        trims[node] = t;
    }

    let chunk_of = |p: Vec2| {
        let (fx, fy) = frame.to_face(Vec3::new(p.x, 0.0, p.y));
        grid.cell_of(fx, fy).map(|(i, j)| (i / chunk_cells, j / chunk_cells))
    };
    let mut chunks: HashMap<(usize, usize), procgen::Mesh> = HashMap::default();
    let mut glow: HashMap<(usize, usize), procgen::Mesh> = HashMap::default();
    let mut lights: HashMap<(usize, usize), Vec<Vec3>> = HashMap::default();
    let light_color = kit.color("lamp.light");
    // lenses of the traffic light just placed (red, amber, green), scene
    let lenses: std::cell::RefCell<Vec<(String, Vec3)>> = Default::default();
    let mut put = |centre: Vec2, mesh: &procgen::Mesh, place: Place| {
        let Some(chunk) = chunk_of(centre) else {
            return;
        };
        let at = chunks.entry(chunk).or_default();
        let first = at.sockets.len();
        at.extend_placed(mesh, &place);
        lenses.borrow_mut().extend(
            at.sockets[first..].iter().filter(|s| s.name.starts_with("socket_light_")).map(|s| (s.name.clone(), Vec3::from_array(s.pos))),
        );
        // every lamp head gets a glowing disc (lit at night) and a pool of
        // light on the ground below it
        for socket in at.sockets.drain(first..).filter(|s| s.name == "socket_light") {
            let p = socket.pos;
            glow.entry(chunk).or_default().cylinder([p[0], p[1] - 0.03, p[2]], 0.27, 0.27, 0.03, 8, light_color, true);
            // y is the height above the ground: just above sidewalks and
            // squares (curb height), so they show there too
            let y = lift + kit.num("road.curb_height") + 0.05;
            lights.entry(chunk).or_default().push(Vec3::new(p[0], y, p[2]));
        }
    };
    let marking_y = kit.num("road.surface_height") + kit.num("road.paint_lift");
    let walk_y = kit.num("road.curb_height");
    let ground = |p: Vec2| {
        let (fx, fy) = frame.to_face(Vec3::new(p.x, 0.0, p.y));
        Vec3::new(p.x, grid.height_at(fx, fy) + lift + walk_y, p.y)
    };
    let mut props: Vec<(String, Transform)> = Vec::new();
    let mut adverts: Vec<(furniture::Item, Vec3)> = Vec::new();
    // lamps wait until every carriageway is known, so that none stands on one
    let mut lamps: Vec<Lamp> = Vec::new();
    let mut signal_heads: Vec<SignalHead> = Vec::new();
    let mut stubs: Vec<[f32; 3]> = Vec::new();
    // the street bays of the game (scene x, z) each painted on one street
    let mut stand_used = vec![false; stands.len()];
    // with their bounds (min x, min z, max x, max z)
    let mut roads: Vec<([f32; 4], Vec<[f32; 2]>, f32)> = Vec::new();
    let mut plates: Vec<([f32; 4], Vec<[f32; 2]>)> = Vec::new();
    let mut road_widths: Vec<f32> = Vec::new();
    let mut sharp: Vec<[f32; 3]> = Vec::new();
    for chain in chain_list {
        let s = &net.segments[chain.segments[0]];
        let line: Vec<[f32; 2]> = chain.nodes.iter().map(|&n| scene(n).to_array()).collect();
        let total = super::poly::length(&line);
        if total < 0.1 {
            continue;
        }
        let (mut ta, mut tb) = (trims[chain.nodes[0]], trims[*chain.nodes.last().unwrap()]);
        // ends on the junction circles, leaving straight along the arm
        let clipped = super::poly::clip_circles(&line, ta, tb, CLIP_LEAD_M);
        let cut = if clipped.len() >= 2 {
            clipped
        } else {
            if ta + tb > total - 0.5 {
                let f = (total - 0.5).max(0.0) / (ta + tb);
                ta *= f;
                tb *= f;
            }
            super::poly::cut(&line, ta, tb)
        };
        let pts = super::poly::fillet(&cut, bend_radius, 10.0, 6.0);
        if pts.len() < 2 {
            continue;
        }
        let centre = Vec2::from(pts[pts.len() / 2]);
        // a street between two junctions too short for the crossing and the
        // stop line at both ends: the junctions run into each other
        let both_junctions = [chain.nodes[0], *chain.nodes.last().unwrap()].iter().all(|&n| arms[n].len() >= 3);
        let drawn = super::poly::length(&pts);
        if both_junctions && drawn < 2.0 * (kit.num("town.crosswalk_depth") + 1.0) {
            stubs.push([centre.x, centre.y, drawn]);
        }
        let sec = section(kit, s.class, s.width);
        let road_at = roads.len();
        let key = chain.segments[0] as u64;
        // the game's bays in this street's parking strip, painted where they are
        let marks: Vec<procgen::roads::BayMark> = if sec.parking > 0.0 {
            let (lo, hi) = (sec.carriageway / 2.0, sec.carriageway / 2.0 + sec.parking);
            let length = kit.num("road.bay_length") - kit.num("road.marking_width");
            let mut marks = Vec::new();
            for (p, used) in stands.iter().zip(stand_used.iter_mut()).filter(|(_, u)| !**u) {
                let (dist, across) = super::poly::station(&pts, *p);
                if across.abs() > lo && across.abs() < hi {
                    *used = true;
                    marks.push(procgen::roads::BayMark { dist, side: across.signum(), length });
                }
            }
            marks
        } else {
            Vec::new()
        };
        let mesh = procgen::roads::along_section_bays(kit, seed, s.class, sec, RoadState::Finished, &pts, key, &marks);
        put(centre, &mesh, Place::default());
        roads.push((bounds(&pts), pts.clone(), sec.curb()));
        road_widths.push(s.width as f32 / 2.0);
        // lamps on one side of lanes and streets, on both sides of main roads
        // lamps start clear of the zebra crossings
        let lit = super::poly::cut(&pts, LAMP_START_M, LAMP_START_M);
        let lit_len = super::poly::length(&lit);
        let mut lamp_at: Vec<f32> = Vec::new();
        if lit_len > 2.0 {
            // behind the curb, also on a narrow sidewalk
            let offset = (s.width as f32 / 2.0 - 0.6).max(sec.curb() + LAMP_BEHIND_CURB_M);
            let mut sides = vec![lit.clone()];
            if !matches!(s.class, RoadClass::Lane | RoadClass::Street) {
                sides.push(lit.iter().rev().copied().collect());
            }
            let spacing = kit.num("lamp.spacing");
            for k in 0..=(lit_len / spacing).floor() as usize {
                let d = (k as f32 * spacing).min(lit_len);
                lamp_at.push(LAMP_START_M + d);
                if sides.len() > 1 {
                    lamp_at.push(LAMP_START_M + lit_len - d);
                }
            }
            for (n, side) in sides.iter().enumerate() {
                let key = (key * 2 + n as u64).wrapping_mul(1000);
                for (i, (at, yaw)) in procgen::linear::lamp_spots(kit, side, offset).into_iter().enumerate() {
                    lamps.push(Lamp { road: road_at, offset, at, yaw, key: key.wrapping_add(i as u64), lantern: s.class == RoadClass::Lane });
                }
            }
        }
        let side = furniture::Side {
            line: &pts,
            half_road: sec.curb(),
            half_width: s.width as f32 / 2.0,
            main: matches!(s.class, RoadClass::Main | RoadClass::Avenue),
            lamps: &lamp_at,
            key,
        };
        for item in furniture::along(furnish, seed, &side) {
            let at = ground(item.at);
            match &item.piece {
                furniture::Piece::Model(id) => {
                    props.push((id.clone(), Transform::from_translation(at).with_rotation(Quat::from_rotation_y(item.yaw))));
                }
                furniture::Piece::Rack => {
                    let rack = procgen::town::bike_rack(kit, 4);
                    put(item.at, &rack, Place::at([item.at.x, walk_y, item.at.y]).yaw(item.yaw));
                }
                furniture::Piece::Column | furniture::Piece::Billboard => adverts.push((item, at)),
                furniture::Piece::Cabinet(green) => {
                    let cabinet = procgen::town::utility_box(kit, *green);
                    put(item.at, &cabinet, Place::at([item.at.x, walk_y, item.at.y]).yaw(item.yaw));
                }
            }
        }
    }
    for (node, list) in arms.iter().enumerate() {
        if let [(_, a)] = list.as_slice() {
            let c = scene(node) + a.dir * turning_extra;
            let (circle, road) = turning_circle(kit, a, a.half_road + turning_extra);
            put(c, &circle, Place::at([c.x, 0.0, c.y]));
            let road: Vec<[f32; 2]> = road.iter().map(|p| [p[0] + c.x, p[1] + c.y]).collect();
            plates.push((bounds(&road), road));
            continue;
        }
        if list.len() < 2 || bend[node] {
            continue;
        }
        let c = scene(node);
        let a: Vec<Arm> = list.iter().map(|x| x.1).collect();
        let t = trims[node];
        // the smallest angle between neighbouring arms, for the stats
        let sharpest = (0..a.len()).map(|i| angle_between(a[i].dir, a[(i + 1) % a.len()].dir)).fold(f32::MAX, f32::min);
        if sharpest < SHARP_JUNCTION_RAD {
            sharp.push([c.x, c.y, sharpest.to_degrees()]);
        }
        let (plate, road) = junction_plate(kit, &a, t, curb_radius);
        put(c, &plate, Place::at([c.x, 0.0, c.y]));
        let road: Vec<[f32; 2]> = road.iter().map(|p| [p[0] + c.x, p[1] + c.y]).collect();
        plates.push((bounds(&road), road));
        if a.len() < 3 {
            continue;
        }
        // zebra crossings over every street that meets a junction of three or
        // more, stop lines behind them on the smaller streets, traffic lights
        // where a main road takes part
        let biggest = a.iter().map(|x| x.half_width).fold(0.0, f32::max);
        let signals = list.iter().any(|x| matches!(net.segments[x.0].class, RoadClass::Main | RoadClass::Avenue));
        let depth = kit.num("town.crosswalk_depth");
        for (si, arm) in list {
            let class = net.segments[*si].class;
            let travel = -arm.dir;
            let yaw = travel.x.atan2(travel.y);
            // right of the incoming traffic (+X is left)
            let right = Vec2::new(-yaw.cos(), yaw.sin());
            let mut back = t + 0.5;
            // people cross here on every arm (the game's walkers); lanes get
            // no zebra, but their cars stop at the same line
            if class != RoadClass::Lane {
                let p = c + arm.dir * (back + depth / 2.0);
                let zebra = procgen::town::crosswalk(kit, arm.half_road * 2.0 - 0.4, marking_y);
                put(c, &zebra, Place::at([p.x, 0.0, p.y]).yaw(yaw));
            }
            back += depth + 0.5;
            if arm.half_width < biggest || signals {
                let p = c + arm.dir * back + right * (arm.half_drive / 2.0);
                let line = procgen::town::stop_line(kit, arm.half_drive * 0.9, marking_y);
                put(c, &line, Place::at([p.x, 0.0, p.y]).yaw(yaw));
            }
            if signals {
                // on the sidewalk at the stop line, the head facing the traffic
                let p = c + arm.dir * back + right * (arm.half_road + kit.num("signal.setback"));
                let light = procgen::town::traffic_light_dark(kit);
                lenses.borrow_mut().clear();
                put(c, &light, Place::at([p.x, kit.num("road.curb_height"), p.y]).yaw(arm.dir.x.atan2(arm.dir.y)));
                let found = lenses.borrow();
                // the street mesh is draped over the ground later; the lamps follow it
                let lens = |n: &str| {
                    found.iter().find(|l| l.0 == n).map(|l| {
                        let (fx, fy) = frame.to_face(l.1);
                        l.1 + Vec3::Y * (grid.height_at(fx, fy) + lift)
                    })
                };
                if let (Some(red), Some(amber), Some(green)) = (lens("socket_light_red"), lens("socket_light_amber"), lens("socket_light_green")) {
                    signal_heads.push(SignalHead { junction: c, arm: arm.dir, lamps: [red, amber, green] });
                }
            }
        }
    }
    // a lamp of one street can come to stand on another street or on a
    // junction near its own end (in bends, at squares): those stay away
    let overlaps = overlapping_streets(&roads, &road_widths, &plates);
    let mut lamps_dropped = Vec::new();
    for l in &lamps {
        let p = [l.at[0], l.at[2]];
        let near = |b: &[f32; 4], m: f32| p[0] >= b[0] - m && p[0] <= b[2] + m && p[1] >= b[1] - m && p[1] <= b[3] + m;
        let on_road = plates.iter().any(|(b, road)| near(b, 0.0) && super::poly::contains(road, p))
            || roads.iter().enumerate().any(|(i, (b, line, half))| {
                if !near(b, l.offset.max(*half) + LAMP_CLEAR_M) {
                    return false;
                }
                let d = super::poly::distance_to(line, p);
                // on its own street a lamp comes closer than its set-back only
                // where the line bends tighter than that
                if i == l.road { d < l.offset - LAMP_CLEAR_M } else { d < half + LAMP_CLEAR_M }
            });
        if on_road {
            lamps_dropped.push(p);
            continue;
        }
        // lanterns on posts in the lanes of the old town, masts elsewhere
        let lamp = if l.lantern { procgen::street::post_lantern(kit) } else { procgen::linear::lamp(kit, seed, l.key) };
        put(Vec2::new(p[0], p[1]), &lamp, Place::at(l.at).yaw(l.yaw));
    }
    let drape = |map: HashMap<(usize, usize), procgen::Mesh>| -> HashMap<(usize, usize), procgen::Mesh> {
        map.into_iter()
            .map(|(chunk, mesh)| {
                // cut faces along the terrain's triangles, so the surface
                // follows it exactly and the terrain never shows through
                let mut mesh = super::plots::conform(&mesh, |x, z| grid.cell_units(frame.to_face(Vec3::new(x, 0.0, z))));
                mesh.deform(|p| {
                    let (fx, fy) = frame.to_face(Vec3::new(p[0], 0.0, p[2]));
                    [p[0], p[1] + grid.height_at(fx, fy) + lift, p[2]]
                });
                (chunk, mesh)
            })
            .collect()
    };
    let surface = drape(chunks).into_iter().map(|(chunk, mesh)| (chunk, to_bevy_parts(&mesh, kit))).collect();
    let glow = drape(glow).into_iter().map(|(chunk, mesh)| (chunk, to_bevy(&mesh, kit))).collect();
    let dead_ends = arms.iter().enumerate().filter(|(_, a)| a.len() == 1).map(|(n, _)| scene(n).to_array()).collect();
    Streets { surface, glow, lights, props, adverts, lamps_dropped, dead_ends, overlaps, sharp, stubs, signal_heads, unpainted_stands: stand_used.iter().filter(|u| !**u).count(), asphalt: Asphalt { roads, plates, half_widths: road_widths } }
}

/// Street meshes per terrain chunk: the surfaces with lamps, the lamp heads
/// that glow at night, and the ground point below every lamp head.
#[derive(Default)]
pub struct Streets {
    pub surface: HashMap<(usize, usize), Parts>,
    pub glow: HashMap<(usize, usize), Mesh>,
    pub lights: HashMap<(usize, usize), Vec<Vec3>>,
    /// Furniture props (Meshy models) placed in the scene.
    pub props: Vec<(String, Transform)>,
    /// Advertising columns and poster boards with their ground point.
    pub adverts: Vec<(furniture::Item, Vec3)>,
    /// Lamps left out because they would stand on a carriageway (scene x, z).
    pub lamps_dropped: Vec<[f32; 2]>,
    /// Ends of blind streets (scene x, z).
    pub dead_ends: Vec<[f32; 2]>,
    /// Places where two streets run into each other away from a junction
    /// (scene x, z), one per pair.
    pub overlaps: Vec<[f32; 2]>,
    /// Junctions whose neighbouring arms meet at less than
    /// `SHARP_JUNCTION_RAD`: scene x, z and the angle in degrees.
    pub sharp: Vec<[f32; 3]>,
    pub signal_heads: Vec<SignalHead>,
    /// Streets between two junctions too short for a crossing and a stop
    /// line at each end (scene x, z and drawn length): junctions that run
    /// into each other.
    pub stubs: Vec<[f32; 3]>,
    /// Street bays of the game that lie in no street's parking strip.
    pub unpainted_stands: usize,
    pub asphalt: Asphalt,
}

/// A traffic light as drawn: the junction centre and the arm it stands on
/// (scene x, z, unit direction away from the junction) and its three lamps
/// (red, amber, green) in the scene.
#[derive(Clone, Debug)]
pub struct SignalHead {
    pub junction: Vec2,
    pub arm: Vec2,
    pub lamps: [Vec3; 3],
}

/// A street's carriageway: bounds, centre line and half width.
type RoadBand = ([f32; 4], Vec<[f32; 2]>, f32);
/// A junction plate or turning circle: bounds and outline.
type Plate = ([f32; 4], Vec<[f32; 2]>);

/// Where the view draws asphalt: the carriageway of every street (centre
/// line and half width) and every junction plate and turning circle, with
/// their bounds (min x, min z, max x, max z), in the scene.
#[derive(Default)]
pub struct Asphalt {
    roads: Vec<RoadBand>,
    plates: Vec<Plate>,
    /// Half the whole width (sidewalks included) of each road.
    half_widths: Vec<f32>,
}

/// How far (m) beyond a street band a point of a surface may lie on the
/// wrong side and still be brought back across it (a corner the street cuts).
const ACROSS_REACH_M: f32 = 6.0;
/// Step (m) by which a surface point is walked off a junction plate.
const PLATE_STEP_M: f32 = 0.5;

impl Asphalt {
    /// `p` moved out of every street band to `margin` (m) short of the
    /// band's edge, on the side of `inside`. Outlines of the town's blocks
    /// run along the street centre lines and are inset by about the band's
    /// half-width afterwards; where a street bends round a corner of such an
    /// outline, the corner lies across the curve and is brought back to it,
    /// so that the inset surface follows the curb and never reaches into
    /// the street.
    pub fn push_out(&self, p: [f32; 2], inside: [f32; 2], margin: f32) -> [f32; 2] {
        let cross = |d: [f32; 2], c: [f32; 2], q: [f32; 2]| d[0] * (q[1] - c[1]) - d[1] * (q[0] - c[0]);
        let mut p = p;
        for _ in 0..2 {
            for ((b, line, _), &band) in self.roads.iter().zip(&self.half_widths) {
                let hw = (band - margin).max(0.0);
                let r = band + ACROSS_REACH_M;
                if p[0] < b[0] - r || p[0] > b[2] + r || p[1] < b[1] - r || p[1] > b[3] + r {
                    continue;
                }
                let Some((c, d)) = super::poly::closest_on(line, p) else { continue };
                let away = (p[0] - c[0]).hypot(p[1] - c[1]);
                let side = cross(d, c, inside);
                // beside the band on the right side, or far across it
                let across = cross(d, c, p) * side < 0.0;
                if (away >= hw && !across) || (across && away > band + ACROSS_REACH_M) {
                    continue;
                }
                // left normal, turned to the side of `inside`
                let s = if side >= 0.0 { 1.0 } else { -1.0 };
                p = [c[0] - d[1] * hw * s, c[1] + d[0] * hw * s];
            }
        }
        // out of junction plates, towards `inside`
        let to_inside = Vec2::from(inside) - Vec2::from(p);
        let step = to_inside.normalize_or_zero() * PLATE_STEP_M;
        let on_plate = |q: [f32; 2]| self.plates.iter().any(|(b, poly)| q[0] >= b[0] && q[0] <= b[2] && q[1] >= b[1] && q[1] <= b[3] && super::poly::contains(poly, q));
        let mut n = 0;
        while on_plate(p) && n < (to_inside.length() / PLATE_STEP_M) as usize {
            p = (Vec2::from(p) + step).to_array();
            n += 1;
        }
        p
    }

    /// How far (m) `p` lies outside the drawn asphalt; 0 on it.
    pub fn off(&self, p: [f32; 2]) -> f32 {
        let near = |b: &[f32; 4], m: f32| p[0] >= b[0] - m && p[0] <= b[2] + m && p[1] >= b[1] - m && p[1] <= b[3] + m;
        if self.plates.iter().any(|(b, poly)| near(b, 0.0) && super::poly::contains(poly, p)) {
            return 0.0;
        }
        let mut best = f32::INFINITY;
        for (b, line, half) in &self.roads {
            if near(b, half + best.min(50.0)) {
                best = best.min((super::poly::distance_to(line, p) - half).max(0.0));
            }
        }
        for (b, poly) in &self.plates {
            if near(b, best.min(50.0)) {
                let mut ring = poly.clone();
                ring.extend(poly.first().copied());
                best = best.min(super::poly::distance_to(&ring, p));
            }
        }
        best
    }
}

/// A lamp waiting for its place: the road it belongs to (an index into the
/// roads of `build`) and its set-back from that road's line, foot point,
/// yaw and key.
struct Lamp {
    road: usize,
    offset: f32,
    at: [f32; 3],
    yaw: f32,
    key: u64,
    lantern: bool,
}

/// Where two streets lie in each other away from any junction plate: a
/// point of one whose distance to the other's centre line is less than both
/// half widths together. One place per pair of streets.
fn overlapping_streets(roads: &[RoadBand], half_widths: &[f32], plates: &[Plate]) -> Vec<[f32; 2]> {
    const CLEAR_OF_PLATES_M: f32 = 2.0;
    let near_plate = |p: [f32; 2]| {
        plates.iter().any(|(b, poly)| {
            p[0] >= b[0] - CLEAR_OF_PLATES_M && p[0] <= b[2] + CLEAR_OF_PLATES_M && p[1] >= b[1] - CLEAR_OF_PLATES_M && p[1] <= b[3] + CLEAR_OF_PLATES_M && {
                let mut ring = poly.clone();
                ring.extend(poly.first().copied());
                super::poly::contains(poly, p) || super::poly::distance_to(&ring, p) < CLEAR_OF_PLATES_M
            }
        })
    };
    let mut out = Vec::new();
    for i in 0..roads.len() {
        let (bi, line, _) = &roads[i];
        for j in i + 1..roads.len() {
            let (bj, other, _) = &roads[j];
            let reach = half_widths[i] + half_widths[j];
            if bi[0] > bj[2] + reach || bj[0] > bi[2] + reach || bi[1] > bj[3] + reach || bj[1] > bi[3] + reach {
                continue;
            }
            let hit = line.windows(2).flat_map(|w| (0..4).map(move |k| {
                let t = k as f32 / 4.0;
                [w[0][0] + (w[1][0] - w[0][0]) * t, w[0][1] + (w[1][1] - w[0][1]) * t]
            }))
            .find(|&p| super::poly::distance_to(other, p) < reach - 0.3 && !near_plate(p));
            out.extend(hit);
        }
    }
    out
}

/// Bounds of a polyline: min x, min z, max x, max z.
fn bounds(pts: &[[f32; 2]]) -> [f32; 4] {
    pts.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])])
}

/// Arms closer than this (radians, 30°) make a sharp junction.
const SHARP_JUNCTION_RAD: f32 = 0.52;

/// Clearance (m) between a lamp and the edge of another carriageway.
const LAMP_CLEAR_M: f32 = 0.3;

/// Pools of lamp light on the ground: a disc of `radius` under every lamp,
/// bright in the middle and fading out to its rim (vertex alpha), for an
/// additive material.
/// Discs of light around `points`, whose y is the height above the ground;
/// every vertex follows `ground` (scene x, z to ground height), so a pool
/// stays on top of a sloping street or a raised square instead of sinking
/// into it.
pub fn light_pools(points: &[Vec3], radius: f32, ground: impl Fn(f32, f32) -> f32) -> Mesh {
    const SIDES: usize = 12;
    const RINGS: usize = 3;
    let (mut pos, mut col) = (Vec::new(), Vec::new());
    for p in points {
        let at = |r: usize, k: usize| {
            let a = std::f32::consts::TAU * k as f32 / SIDES as f32;
            let d = radius * r as f32 / RINGS as f32;
            let (x, z) = (p.x + d * a.cos(), p.z + d * a.sin());
            ([x, ground(x, z) + p.y, z], [1.0, 1.0, 1.0, 1.0 - r as f32 / RINGS as f32])
        };
        for r in 0..RINGS {
            for k in 0..SIDES {
                // wound to face up
                let [a, b, c, d] = [at(r, k), at(r, k + 1), at(r + 1, k + 1), at(r + 1, k)];
                for v in [a, c, d, a, b, c] {
                    pos.push(v.0);
                    col.push(v.1);
                }
            }
        }
    }
    let n = pos.len();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0f32, 1.0, 0.0]; n])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
}

/// Segments joined through bends, with the nodes they pass in order.
struct Chain {
    segments: Vec<usize>,
    nodes: Vec<usize>,
}

/// Splits the network into chains: each runs from a junction or dead end
/// through bend nodes to the next junction or dead end (a closed ring of
/// bends starts anywhere). Every segment lies in exactly one chain.
fn chains(net: &StreetNet, arms: &[Vec<(usize, Arm)>], bend: &[bool]) -> Vec<Chain> {
    let mut used = vec![false; net.segments.len()];
    let mut out = Vec::new();
    let other = |si: usize, n: usize| {
        let s = &net.segments[si];
        if s.a == n { s.b } else { s.a }
    };
    // walks on from `node` arriving over `seg` while the node is a bend
    let walk = |mut node: usize, mut seg: usize, used: &mut [bool], segs: &mut Vec<usize>, nodes: &mut Vec<usize>| {
        while bend[node] {
            let next = arms[node].iter().map(|x| x.0).find(|&x| x != seg).unwrap_or(seg);
            if used[next] {
                break;
            }
            used[next] = true;
            node = other(next, node);
            seg = next;
            segs.push(seg);
            nodes.push(node);
        }
    };
    for si in 0..net.segments.len() {
        if used[si] {
            continue;
        }
        used[si] = true;
        let s = &net.segments[si];
        let (mut fwd_s, mut fwd_n) = (vec![si], vec![s.a, s.b]);
        walk(s.b, si, &mut used, &mut fwd_s, &mut fwd_n);
        let (mut back_s, mut back_n) = (Vec::new(), Vec::new());
        walk(s.a, si, &mut used, &mut back_s, &mut back_n);
        back_s.reverse();
        back_n.reverse();
        back_s.extend(fwd_s);
        back_n.extend(fwd_n);
        out.push(Chain { segments: back_s, nodes: back_n });
    }
    out
}

/// Engine mesh with vertex colours (see the `procgen` crate docs).
pub fn to_bevy(mesh: &procgen::Mesh, kit: &Kit) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, mesh.positions.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, mesh.normals.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, mesh.linear_colors(&kit.palette))
}

/// A mesh split by pattern: the plain faces under id 0, then one mesh per
/// pattern (`procgen::pattern::Pattern::id`) with texture coordinates, to
/// be drawn with that pattern's material (`pattern_materials`).
pub type Parts = Vec<(u8, Mesh)>;

/// Converts a procgen mesh into its parts, patterns included.
pub fn to_bevy_parts(mesh: &procgen::Mesh, kit: &Kit) -> Parts {
    if !mesh.has_patterns() {
        return vec![(0, to_bevy(mesh, kit))];
    }
    let mut ids: Vec<u8> = mesh.patterns.iter().step_by(3).copied().collect();
    ids.sort_unstable();
    ids.dedup();
    ids.into_iter()
        .map(|id| {
            let pick: Vec<usize> = (0..mesh.positions.len()).filter(|&i| mesh.patterns[i] == id).collect();
            let mut part = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pick.iter().map(|&i| mesh.positions[i]).collect::<Vec<_>>())
                .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, pick.iter().map(|&i| mesh.normals[i]).collect::<Vec<_>>())
                .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, {
                    let all = mesh.linear_colors(&kit.palette);
                    pick.iter().map(|&i| all[i]).collect::<Vec<_>>()
                });
            if let Some(pattern) = Pattern::from_id(id) {
                let size = kit.num(&format!("pattern.{}.tile_m", pattern.key()));
                part.insert_attribute(Mesh::ATTRIBUTE_UV_0, pick.iter().map(|&i| [mesh.uvs[i][0] / size, mesh.uvs[i][1] / size]).collect::<Vec<_>>());
                // normal maps need tangents; a face without area gets none
                let _ = part.generate_tangents();
            }
            (id, part)
        })
        .collect()
}

/// One material per pattern: the pattern's tile with all its mip levels as
/// a repeating texture that multiplies the faces' vertex colours.
pub fn pattern_materials(kit: &Kit, images: &mut Assets<Image>, materials: &mut Assets<StandardMaterial>, roughness: f32) -> HashMap<u8, Handle<StandardMaterial>> {
    Pattern::ALL
        .into_iter()
        .map(|pattern| {
            let tile = procgen::pattern::tile(kit, pattern);
            let mips = tile.mips();
            let mut texture = |format: TextureFormat, data: Vec<u8>| {
                let mut image = Image::new_uninit(
                    Extent3d { width: tile.px as u32, height: tile.px as u32, depth_or_array_layers: 1 },
                    TextureDimension::D2,
                    format,
                    RenderAssetUsages::RENDER_WORLD,
                );
                // Bevy makes no mip levels itself; without them the tile flickers
                image.texture_descriptor.mip_level_count = mips.len() as u32;
                image.data = Some(data);
                image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
                    address_mode_u: ImageAddressMode::Repeat,
                    address_mode_v: ImageAddressMode::Repeat,
                    mag_filter: ImageFilterMode::Linear,
                    min_filter: ImageFilterMode::Linear,
                    mipmap_filter: ImageFilterMode::Linear,
                    anisotropy_clamp: 16,
                    ..default()
                });
                images.add(image)
            };
            let colour = texture(TextureFormat::Rgba8UnormSrgb, mips.iter().flat_map(|m| m.srgb_bytes()).flat_map(|v| [v, v, v, 255]).collect());
            // the relief flattens from level to level, so it fades with distance
            let normal = (!tile.height.is_empty()).then(|| {
                texture(TextureFormat::Rgba8Unorm, mips.iter().filter_map(|m| m.normal_bytes()).flat_map(|n| n.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect::<Vec<_>>()).collect())
            });
            let material = StandardMaterial { base_color: LinearRgba::gray(tile.gain).into(), base_color_texture: Some(colour), normal_map_texture: normal, perceptual_roughness: roughness, ..default() };
            (pattern.id(), materials.add(material))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_pools_follow_the_ground() {
        // a slope rising 0.1 m per metre: every vertex sits 0.2 m above it
        let mesh = light_pools(&[Vec3::new(0.0, 0.2, 0.0)], 7.0, |x, _| x * 0.1);
        let Some(bevy::mesh::VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no positions") };
        assert!(!pos.is_empty());
        for p in pos {
            assert!((p[1] - (p[0] * 0.1 + 0.2)).abs() < 1e-4, "{p:?} off the ground");
        }
    }

    fn arm(deg: f32, hw: f32) -> Arm {
        let a = deg.to_radians();
        Arm { dir: Vec2::new(a.cos(), a.sin()), half_road: hw / 2.0, half_width: hw, half_drive: hw / 2.0 }
    }

    #[test]
    fn corners_a_street_bends_round_are_brought_back_inside_the_curve() {
        // a quarter circle of radius 20 m round the origin, 8 m wide
        let line: Vec<[f32; 2]> = (0..=18).map(|k| (k as f32 * 5.0).to_radians()).map(|a| [20.0 * a.cos(), 20.0 * a.sin()]).collect();
        let asphalt = Asphalt { roads: vec![([0.0, 0.0, 20.0, 20.0], line, 2.0)], plates: Vec::new(), half_widths: vec![4.0] };
        let inside = [5.0, 5.0];
        // the corner of a block whose outline runs along the centre lines
        // lies across the curve and comes back onto it
        let p = asphalt.push_out([19.0, 19.0], inside, 4.0);
        assert!((p[0].hypot(p[1]) - 20.0).abs() < 0.1 && (p[0] - p[1]).abs() < 0.5, "{p:?}");
        // with no inset afterwards it stops at the band's inner edge
        let p = asphalt.push_out([19.0, 19.0], inside, 0.0);
        assert!((p[0].hypot(p[1]) - 16.0).abs() < 0.1, "{p:?}");
        // points inside the curve stay where they are
        assert_eq!(asphalt.push_out([5.0, 5.0], inside, 4.0), [5.0, 5.0]);
        assert_eq!(asphalt.push_out([10.0, 2.0], inside, 0.0), [10.0, 2.0]);
    }

    #[test]
    fn straight_through_needs_no_trim_and_crossings_trim_by_half_width() {
        assert!(trim(&[arm(0.0, 5.0), arm(180.0, 5.0)], 5.0) < 1e-3);
        let cross = [arm(0.0, 5.0), arm(90.0, 4.0), arm(180.0, 5.0), arm(270.0, 4.0)];
        assert!((trim(&cross, 0.0) - 5.0).abs() < 1e-3);
        // a curb radius of 5 m: the edges meet 2 m and 2.5 m out, the arc
        // ends 5 m further along each
        assert!((trim(&cross, 5.0) - 7.5).abs() < 1e-3);
        // a sharp fork needs more room, but never more than three half widths
        let t = trim(&[arm(0.0, 5.0), arm(20.0, 5.0), arm(180.0, 5.0)], 5.0);
        assert!(t > 5.0 && t <= 15.0 + 1e-3);
    }

    #[test]
    fn curb_corners_are_arcs_from_edge_to_edge() {
        let c = Corner::of(arm(0.0, 5.0), arm(90.0, 4.0), 5.0).unwrap();
        let (first, last) = (c.arc[0], *c.arc.last().unwrap());
        assert!(first.distance(Vec2::new(7.0, 2.5)) < 1e-3, "{first}");
        assert!(last.distance(Vec2::new(2.0, 7.5)) < 1e-3, "{last}");
        assert!(c.arc.iter().all(|p| (p.distance(Vec2::new(7.0, 7.5)) - 5.0).abs() < 1e-3));
        assert!(Corner::of(arm(0.0, 5.0), arm(180.0, 5.0), 5.0).is_none());
    }

    #[test]
    fn bends_between_two_kinds_of_street_keep_their_width_on_the_outside() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        // a right-angled bend, 8 m carriageway on both arms
        let arms = [arm(0.0, 8.0), arm(90.0, 8.0)];
        let (m, road) = junction_plate(&kit, &arms, trim(&arms, 5.0), 5.0);
        assert!(m.normals.iter().all(|n| n[1] > 0.99));
        // the inner curb arc has its centre at (9, 9), radius 5; every
        // outer point lies one carriageway (8 m) further out, so the
        // asphalt is as wide in the bend as on the straight
        let centre = Vec2::new(9.0, 9.0);
        let outer: Vec<f32> = road.iter().map(|p| Vec2::from(*p).distance(centre)).filter(|d| *d > 10.0 && *d < 16.0).collect();
        assert!(!outer.is_empty());
        assert!(outer.iter().all(|d| (d - 13.0).abs() < 1e-3), "{outer:?}");
        // no corner cut across: the outer corner (-4, -4) lies on the asphalt
        assert!(super::super::poly::contains(&road, [-3.0, -3.0]) || road.iter().any(|p| Vec2::from(*p).distance(centre) > 12.9));
        let narrowest = (1..20)
            .map(|k| {
                let a = std::f32::consts::PI + std::f32::consts::FRAC_PI_2 * k as f32 / 20.0;
                let dir = Vec2::new(a.cos(), a.sin());
                // from the inner curb outwards along the radius to the outer edge
                let inner = centre + dir * 5.0;
                let mut d = 0.0;
                while super::super::poly::contains(&road, (inner + dir * (d + 0.05)).to_array()) && d < 20.0 {
                    d += 0.05;
                }
                d
            })
            .fold(f32::MAX, f32::min);
        assert!(narrowest > 7.8, "narrowest {narrowest}");
    }

    #[test]
    fn junction_plates_face_up() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        for r in [0.0, 5.0] {
            let arms = [arm(0.0, 5.0), arm(100.0, 4.0), arm(230.0, 6.0)];
            let (m, road) = junction_plate(&kit, &arms, trim(&arms, r), r);
            assert!(!m.is_empty() && road.len() >= 6);
            assert!(m.normals.iter().all(|n| n[1] > 0.99));
        }
    }

    #[test]
    fn turning_circles_leave_the_way_in_open() {
        let kit = Kit::load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap();
        let a = arm(0.0, 5.0);
        let radius = a.half_road + 2.5;
        let (m, road) = turning_circle(&kit, &a, radius);
        assert!(m.normals.iter().all(|n| n[1] > 0.99), "faces up");
        assert!(road.iter().all(|p| (Vec2::from(*p).length() - radius).abs() < 1e-3));
        // no sidewalk where the street comes in (along +x, within its carriageway)
        let walk_y = kit.num("road.curb_height");
        let blocked = m.positions.iter().filter(|p| (p[1] - walk_y).abs() < 1e-4).any(|p| p[0] > 0.0 && p[2].abs() < a.half_road - 0.05);
        assert!(!blocked);
        assert!(m.positions.iter().any(|p| (p[1] - walk_y).abs() < 1e-4 && p[0] < -radius), "sidewalk round the far side");
    }

    #[test]
    fn bends_join_segments_into_chains_and_junctions_split_them() {
        use super::super::roads::Segment;
        let seg = |a, b, class| Segment { a, b, class, width: 9.0, bridge: false };
        // 0-1-2-3 bends into a junction at 3, which also has 3-4 and a lane 3-5;
        // 5-6 changes class at 5
        let nodes = vec![(0.0, 0.0), (10.0, 0.0), (20.0, 5.0), (30.0, 5.0), (40.0, 5.0), (30.0, 15.0), (30.0, 25.0)];
        let (st, ln) = (RoadClass::Street, RoadClass::Lane);
        let net = StreetNet::new(nodes, vec![seg(1, 2, st), seg(0, 1, st), seg(2, 3, st), seg(3, 4, st), seg(3, 5, ln), seg(5, 6, st)]);
        let mut arms: Vec<Vec<(usize, Arm)>> = vec![Vec::new(); net.nodes.len()];
        for (si, s) in net.segments.iter().enumerate() {
            arms[s.a].push((si, arm(0.0, 4.5)));
            arms[s.b].push((si, arm(180.0, 4.5)));
        }
        let bend: Vec<bool> = arms
            .iter()
            .map(|a| a.len() == 2 && net.segments[a[0].0].class == net.segments[a[1].0].class)
            .collect();
        let mut got: Vec<Vec<usize>> = chains(&net, &arms, &bend).into_iter().map(|c| c.nodes).collect();
        got.sort();
        assert_eq!(got, vec![vec![0, 1, 2, 3], vec![3, 4], vec![3, 5], vec![5, 6]]);
    }
}
