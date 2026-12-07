//! Rivers and bridges.
//!
//! The terrain carves the river bed (simulation world generator and world
//! view); this module draws the river as a ribbon with sloped banks, a light
//! shallow edge and a darker deep middle, and the bridges that carry roads
//! and tracks over it. Bridge type follows the span: beam bridge with piers
//! for short spans, stone arch for middle spans, steel truss for long ones.

use crate::kit::Kit;
use crate::mesh::{Mesh, PathPoint, Place, V3, add, sample_path, scale};
use crate::rng::Rng;
use crate::roads::{RoadClass, RoadState, straight};

/// Extrudes a sloped cross-section: `profile` is (offset right, height,
/// colour of the face from this point to the next), left to right.
fn extrude_slopes(mesh: &mut Mesh, path: &[PathPoint], profile: &[(f32, f32, u8)]) {
    for w in path.windows(2) {
        let (a, b) = (w[0], w[1]);
        let at = |p: &PathPoint, x: f32, y: f32| add(add(p.pos, scale(p.right, x)), [0.0, y, 0.0]);
        for pair in profile.windows(2) {
            let ((x0, y0, c), (x1, y1, _)) = (pair[0], pair[1]);
            mesh.quad(
                at(&a, x0, y0),
                at(&a, x1, y1),
                at(&b, x1, y1),
                at(&b, x0, y0),
                c,
            );
        }
    }
}

/// River ribbon along `points` with water `width`. Bank tops lie at y = 0.
pub fn river(kit: &Kit, points: &[[f32; 2]], width: f32) -> Mesh {
    let mut m = Mesh::new();
    if points.len() < 2 {
        return m;
    }
    let path = sample_path(points);
    let half = width / 2.0;
    let bank = kit.num("river.bank_width");
    let drop = kit.num("river.water_drop");
    let edge = (half * kit.num("river.shallow_fraction")).min(half * 0.5);
    let (bank_c, shallow, deep) = (
        kit.color("river.bank"),
        kit.color("river.shallow"),
        kit.color("river.deep"),
    );
    let y = -drop;
    extrude_slopes(
        &mut m,
        &path,
        &[
            (-half - bank, 0.0, bank_c),
            (-half, y - 0.05, shallow),
            (-half + edge, y, deep),
            (half - edge, y, shallow),
            (half, y - 0.05, bank_c),
            (half + bank, 0.0, bank_c),
        ],
    );
    m
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeKind {
    Beam,
    Arch,
    Truss,
}

impl BridgeKind {
    /// The bridge type a span calls for (limits are data).
    pub fn for_span(kit: &Kit, span: f32) -> Self {
        if span <= kit.num("bridge.beam_max_span") {
            BridgeKind::Beam
        } else if span <= kit.num("bridge.arch_max_span") {
            BridgeKind::Arch
        } else {
            BridgeKind::Truss
        }
    }
}

/// Height of the deck above the banks at position `z` along the bridge.
fn deck_height(kit: &Kit, span: f32, z: f32) -> f32 {
    let clear = kit.num("bridge.clearance");
    let ramp = kit.num("bridge.ramp_length");
    let d = z.abs() - span / 2.0;
    if d <= 0.0 {
        clear
    } else {
        let t = (1.0 - d / ramp).clamp(0.0, 1.0);
        clear * t * t * (3.0 - 2.0 * t)
    }
}

/// A road bridge of class `class` over a gap of `span` metres along +Z,
/// centred on the origin, with ramps down to the banks at both ends.
pub fn bridge(kit: &Kit, seed: u64, class: RoadClass, span: f32, key: u64) -> Mesh {
    let mut m = Mesh::new();
    let mut rng = Rng::for_object(seed, "bridge", &[key]);
    let kind = BridgeKind::for_span(kit, span);
    let ramp = kit.num("bridge.ramp_length");
    let total = span + 2.0 * ramp;
    let mut road = straight(kit, seed, class, RoadState::Finished, total, key);
    road.deform(|p| [p[0], p[1] + deck_height(kit, span, p[2]), p[2]]);
    m.extend(&road);
    let half_w = class.total_width(kit) / 2.0;
    let deck_t = kit.num("bridge.deck_thickness");
    let deck_c = kit.color(match kind {
        BridgeKind::Arch => "bridge.stone",
        _ => "bridge.concrete",
    });
    // deck slab under the road, following the ramps
    let steps = (total / kit.num("road.segment_length")).ceil() as usize;
    for i in 0..steps {
        let (z0, z1) = (
            -total / 2.0 + total * i as f32 / steps as f32,
            -total / 2.0 + total * (i + 1) as f32 / steps as f32,
        );
        let (y0, y1) = (deck_height(kit, span, z0), deck_height(kit, span, z1));
        if y0.max(y1) < deck_t {
            continue;
        }
        let mid = |z: f32, y: f32| [0.0, y - deck_t / 2.0 + 0.01, z];
        m.beam_wh(mid(z0, y0), mid(z1, y1), half_w * 2.0 + 0.2, deck_t, deck_c);
    }
    // railings over the span and the upper half of the ramps
    let rail_c = kit.color("bridge.railing");
    let rail_h = kit.num("bridge.railing_height");
    let rail_len = span + ramp;
    let posts = (rail_len / kit.num("bridge.post_spacing")).ceil() as usize;
    for side in [-1.0, 1.0] {
        let x = side * (half_w - 0.1);
        let mut prev: Option<V3> = None;
        for i in 0..=posts {
            let z = -rail_len / 2.0 + rail_len * i as f32 / posts as f32;
            let base = [
                x,
                deck_height(kit, span, z) + kit.num("road.curb_height"),
                z,
            ];
            let top = add(base, [0.0, rail_h, 0.0]);
            m.beam(base, top, 0.08, rail_c);
            if let Some(p) = prev {
                m.beam(p, top, 0.07, rail_c);
            }
            prev = Some(top);
        }
    }
    let clear = kit.num("bridge.clearance");
    let footing = kit.num("bridge.footing_depth");
    match kind {
        BridgeKind::Beam => {
            let n = (span / kit.num("bridge.pier_spacing")).ceil() as usize;
            for i in 1..n {
                let z = -span / 2.0 + span * i as f32 / n as f32;
                m.cuboid(
                    [-half_w * 0.7, -footing, z - 0.5],
                    [half_w * 0.7, clear - deck_t, z + 0.5],
                    deck_c,
                    false,
                );
            }
            for z in [-span / 2.0, span / 2.0] {
                m.cuboid(
                    [-half_w - 0.2, -footing, z - 1.0],
                    [half_w + 0.2, clear - deck_t, z + 1.0],
                    deck_c,
                    false,
                );
            }
        }
        BridgeKind::Arch => {
            let n = kit.num("bridge.arch_segments") as usize;
            let rise = clear - deck_t - 0.3;
            let pt = |t: f32| {
                let z = -span / 2.0 + span * t;
                [
                    0.0,
                    -footing + (rise + footing) * (std::f32::consts::PI * t).sin(),
                    z,
                ]
            };
            let ring = kit.num("bridge.arch_ring");
            let stone = kit.colors("bridge.arch_stones");
            for i in 0..n {
                let (a, b) = (pt(i as f32 / n as f32), pt((i + 1) as f32 / n as f32));
                let c = stone[rng.below(stone.len())];
                m.beam_wh(
                    add(a, [0.0, ring / 2.0, 0.0]),
                    add(b, [0.0, ring / 2.0, 0.0]),
                    half_w * 2.0,
                    ring,
                    c,
                );
                // spandrel wall between arch and deck on both faces
                let ya = (clear - deck_t).max(a[1] + ring);
                for side in [-1.0f32, 1.0] {
                    let x = side * half_w;
                    let (p0, p1) = ([x, a[1] + ring, a[2]], [x, b[1] + ring, b[2]]);
                    let (p2, p3) = ([x, ya, b[2]], [x, ya, a[2]]);
                    if side > 0.0 {
                        m.quad(p0, p1, p2, p3, deck_c);
                    } else {
                        m.quad(p1, p0, p3, p2, deck_c);
                    }
                }
            }
        }
        BridgeKind::Truss => {
            let steel = kit.color("bridge.steel");
            let h = kit.num("bridge.truss_height");
            let panels = ((span / kit.num("bridge.truss_panel")).ceil() as usize).max(3);
            for side in [-1.0f32, 1.0] {
                let x = side * (half_w + 0.15);
                let at = |i: usize, top: bool| {
                    let z = -span / 2.0 + span * i as f32 / panels as f32;
                    [x, clear + if top { h } else { 0.0 }, z]
                };
                let n = panels.max(3);
                for i in 0..n {
                    m.beam(at(i, false), at(i + 1, false), 0.3, steel);
                }
                // sloped end posts, top chord, verticals, diagonals falling to the middle
                m.beam(at(0, false), at(1, true), 0.3, steel);
                m.beam(at(n, false), at(n - 1, true), 0.3, steel);
                for i in 1..n - 1 {
                    m.beam(at(i, true), at(i + 1, true), 0.3, steel);
                }
                for i in 1..n {
                    m.beam(at(i, false), at(i, true), 0.2, steel);
                }
                for i in 1..n - 1 {
                    if 2 * i < n {
                        m.beam(at(i, true), at(i + 1, false), 0.18, steel);
                    } else {
                        m.beam(at(i, false), at(i + 1, true), 0.18, steel);
                    }
                }
            }
            // portal bracing between the two trusses
            for i in 1..panels {
                let z = -span / 2.0 + span * i as f32 / panels as f32;
                m.beam(
                    [-half_w - 0.15, clear + h, z],
                    [half_w + 0.15, clear + h, z],
                    0.18,
                    steel,
                );
            }
            for z in [-span / 2.0, span / 2.0] {
                m.cuboid(
                    [-half_w - 0.4, -footing, z - 1.2],
                    [half_w + 0.4, clear - deck_t, z + 1.2],
                    kit.color("bridge.concrete"),
                    false,
                );
            }
        }
    }
    m
}

/// A rail bridge: the same structure with track on the deck instead of road.
pub fn rail_bridge(kit: &Kit, seed: u64, span: f32, key: u64) -> Mesh {
    let ramp = kit.num("bridge.ramp_length");
    let total = span + 2.0 * ramp;
    let mut m = bridge(kit, seed, RoadClass::Lane, span, key);
    // drop the lane's surface details: keep structure, lay track on top
    let mut track = crate::linear::track(
        kit,
        seed,
        &[[0.0, -total / 2.0], [0.0, total / 2.0]],
        0,
        key,
    );
    track.deform(|p| {
        [
            p[0],
            p[1] + deck_height(kit, span, p[2]) + kit.num("road.surface_height"),
            p[2],
        ]
    });
    m.extend_placed(&track, &Place::default());
    m
}
