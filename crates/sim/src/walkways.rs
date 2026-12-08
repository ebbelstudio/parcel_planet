//! Sidewalks, corners and crossings of a city (Keith, 08.12.2026): people
//! on foot walk on the sidewalk, cross streets only at the crossings of
//! junctions and wait at red lights.
//!
//! The walk net follows the drawn streets (client `world/streets.rs`):
//!
//! - Every way has a sidewalk on both sides, along the middle of the drawn
//!   sidewalk: `(half carriageway + half street width) / 2` from the centre
//!   line (the drawn widths, squeezed to the street width).
//! - At a junction of three or more arms people cross every arm, a zebra
//!   crossing on streets and main roads, unmarked on lanes, `crossing_dm`
//!   past the junction plate. The lanes of the cars end at the stop line
//!   behind it, so a crossing lies inside the junction a car passes.
//! - Corners join the sidewalks of neighbouring arms around the junction
//!   plate; at a dead end the sidewalk runs round the turning circle.
//! - A plot's front meets the sidewalk on its side of the street.
//!
//! Like the road net it is derived, never saved. Whole decimetres, no
//! floating point.

use crate::roads::{
    NONE, P, RoadNet, along, bezier, crossing, cumulative, dist, lateral, left, point_at, project,
    right, slice, unit,
};
use crate::town::CityStreets;
use content::TrafficBalance;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdgeKind {
    Sidewalk,
    Corner,
    Crossing,
}

impl EdgeKind {
    pub fn name(self) -> &'static str {
        match self {
            EdgeKind::Sidewalk => "sidewalk",
            EdgeKind::Corner => "corner",
            EdgeKind::Crossing => "crossing",
        }
    }
}

/// A piece of the walk net between two nodes.
#[derive(Clone, Debug)]
pub struct WalkEdge {
    pub a: u32,
    pub b: u32,
    pub kind: EdgeKind,
    /// Way of a sidewalk or crossing (NONE for corners).
    pub way: u32,
    /// Junction of a corner or crossing (NONE for sidewalks).
    pub junction: u32,
    /// Zebra markings (crossings over streets and main roads).
    pub zebra: bool,
    pub pts: Vec<P>,
    pub cum: Vec<i64>,
}

impl WalkEdge {
    pub fn len(&self) -> i64 {
        *self.cum.last().unwrap_or(&0)
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn point(&self, s: i64) -> P {
        point_at(&self.pts, &self.cum, s)
    }

    /// The part between arc lengths `from` and `to`, in walking order.
    pub fn part(&self, from: i64, to: i64) -> Vec<P> {
        if from <= to {
            slice(&self.pts, &self.cum, from, to)
        } else {
            let mut v = slice(&self.pts, &self.cum, to, from);
            v.reverse();
            v
        }
    }
}

/// Where a plot meets the sidewalk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Front {
    pub edge: u32,
    pub s: i64,
    /// The sidewalk point and the front door of the house.
    pub at: P,
    pub door: P,
}

/// One edge of a walk, from arc length `from_s` to `to_s`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub edge: u32,
    pub from_s: i64,
    pub to_s: i64,
}

/// Reusable buffers of the walk search.
#[derive(Default)]
pub struct WalkScratch {
    stamp: u32,
    seen: Vec<u32>,
    /// Stamp of nodes already expanded.
    closed: Vec<u32>,
    g: Vec<i64>,
    /// Edge used to reach a node (NONE for a start node).
    via: Vec<u32>,
    heap: BinaryHeap<Reverse<(i64, u32)>>,
}

impl WalkScratch {
    fn reset(&mut self, n: usize) {
        if self.seen.len() < n {
            self.seen.resize(n, 0);
            self.closed.resize(n, 0);
            self.g.resize(n, 0);
            self.via.resize(n, NONE);
        }
        self.stamp = self.stamp.wrapping_add(1);
        if self.stamp == 0 {
            self.seen.fill(0);
            self.closed.fill(0);
            self.stamp = 1;
        }
        self.heap.clear();
    }

    fn g(&self, n: u32) -> i64 {
        if self.seen[n as usize] == self.stamp {
            self.g[n as usize]
        } else {
            i64::MAX
        }
    }

    fn done(&self, n: u32) -> bool {
        self.closed[n as usize] == self.stamp
    }

    fn close(&mut self, n: u32) {
        self.closed[n as usize] = self.stamp;
    }

    fn set(&mut self, n: u32, g: i64, via: u32) {
        self.seen[n as usize] = self.stamp;
        self.g[n as usize] = g;
        self.via[n as usize] = via;
    }
}

#[derive(Clone, Debug, Default)]
pub struct WalkNet {
    pub nodes: Vec<P>,
    pub edges: Vec<WalkEdge>,
    /// Edges per node.
    pub adj: Vec<Vec<u32>>,
    /// Per way: the sidewalk edge on the right and on the left.
    pub side_edge: Vec<[u32; 2]>,
    /// Per plot: where it meets the sidewalk (None without a built road).
    pub fronts: Vec<Option<Front>>,
}

impl WalkNet {
    fn node(&mut self, p: P) -> u32 {
        self.nodes.push(p);
        self.adj.push(Vec::new());
        self.nodes.len() as u32 - 1
    }

    fn edge(
        &mut self,
        a: u32,
        b: u32,
        kind: EdgeKind,
        way: u32,
        junction: u32,
        pts: Vec<P>,
    ) -> u32 {
        let mut pts = pts;
        pts.dedup();
        if pts.len() < 2 {
            let p = pts.first().copied().unwrap_or(self.nodes[a as usize]);
            pts = vec![p, p];
        }
        let cum = cumulative(&pts);
        let e = self.edges.len() as u32;
        self.edges.push(WalkEdge {
            a,
            b,
            kind,
            way,
            junction,
            zebra: false,
            pts,
            cum,
        });
        self.adj[a as usize].push(e);
        if b != a {
            self.adj[b as usize].push(e);
        }
        e
    }

    /// Build the walk net of a road net.
    pub fn build(net: &RoadNet, st: &CityStreets, t: &TrafficBalance) -> WalkNet {
        let mut w = WalkNet::default();
        let (cross, stop) = (i64::from(t.crossing_dm), i64::from(t.stop_line_dm).max(1));
        // per way and side (0 right, 1 left): node and sidewalk arc at the
        // first and at the last end
        let mut ends: Vec<[[(u32, i64); 2]; 2]> = Vec::with_capacity(net.ways.len());
        for (wi, way) in net.ways.iter().enumerate() {
            let d = &net.dirs[way.dirs[0] as usize];
            let cum = cumulative(&way.centre);
            let len = cum.last().copied().unwrap_or(0);
            let at_cross = |j: u32| {
                if net.junctions[j as usize].crossings {
                    stop.min(len * 2 / 5) * cross / stop
                } else {
                    0
                }
            };
            let arcs = [at_cross(d.from_j), len - at_cross(d.to_j)];
            let off = (way.kerb_dm + way.half_width_dm) / 2;
            let mut per_side = [[(NONE, 0i64); 2]; 2];
            for (k, side) in per_side.iter_mut().enumerate() {
                let sw = &way.sidewalk[k];
                let scum = cumulative(sw);
                let slen = scum.last().copied().unwrap_or(0);
                for (e, &c) in arcs.iter().enumerate() {
                    let arc = if c <= 0 {
                        0
                    } else if c >= len {
                        slen
                    } else {
                        let pc = point_at(&way.centre, &cum, c);
                        let tan = unit(
                            point_at(&way.centre, &cum, c - 10),
                            point_at(&way.centre, &cum, c + 10),
                        );
                        let n = if k == 0 { right(tan) } else { left(tan) };
                        project(sw, &scum, along(pc, n, off)).0
                    };
                    let node = w.node(point_at(sw, &scum, arc));
                    side[e] = (node, arc);
                }
                let (a, b) = (side[0], side[1]);
                let pts = slice(sw, &scum, a.1, b.1.max(a.1));
                w.edge(a.0, b.0, EdgeKind::Sidewalk, wi as u32, NONE, pts);
            }
            w.side_edge
                .push([w.edges.len() as u32 - 2, w.edges.len() as u32 - 1]);
            for (e, j) in [d.from_j, d.to_j].into_iter().enumerate() {
                if net.junctions[j as usize].crossings {
                    let (a, b) = (per_side[0][e].0, per_side[1][e].0);
                    let pts = vec![w.nodes[a as usize], w.nodes[b as usize]];
                    let x = w.edge(a, b, EdgeKind::Crossing, wi as u32, j, pts);
                    w.edges[x as usize].zebra = way.class != crate::town::RoadClass::Lane;
                }
            }
            ends.push(per_side);
        }
        // corners
        let extra = i64::from(t.turning_extra_dm);
        for (ji, j) in net.junctions.iter().enumerate() {
            let n = j.arms.len();
            // the sidewalk of an arm from its node to the junction end, and
            // the node
            let towards = |arm: &crate::roads::Arm, side: usize| -> (u32, Vec<P>) {
                let sw = &net.ways[arm.way as usize].sidewalk[side];
                let scum = cumulative(sw);
                let slen = scum.last().copied().unwrap_or(0);
                let (node, arc) = ends[arm.way as usize][side][usize::from(!arm.at_start)];
                let pts = if arm.at_start {
                    let mut v = slice(sw, &scum, 0, arc);
                    v.reverse();
                    v
                } else {
                    slice(sw, &scum, arc, slen)
                };
                (node, pts)
            };
            // outward-left and outward-right side of an arm
            let left_side = |a: &crate::roads::Arm| usize::from(a.at_start);
            let right_side = |a: &crate::roads::Arm| usize::from(!a.at_start);
            if n == 1 {
                let a = &j.arms[0];
                let way = &net.ways[a.way as usize];
                let (na, pa) = towards(a, left_side(a));
                let (nb, mut pb) = towards(a, right_side(a));
                pb.reverse();
                let mut pts = pa;
                if let Some((c, _)) = j.turn {
                    let (hr, hw) = (way.kerb_dm, way.half_width_dm);
                    let r = hr + extra + (hw - hr) / 2;
                    let off = (hr + hw) / 2;
                    let phi0 = if off < r {
                        crate::trig::angle_of(off, (r * r - off * off).isqrt())
                    } else {
                        60
                    };
                    let (u, v) = (a.out, left(a.out));
                    let mut phi = phi0 + 1;
                    while phi < 360 - phi0 {
                        let (sn, cs) = crate::trig::dir(phi);
                        pts.push((
                            c.0 + (u.0 * cs + v.0 * sn) * r / (1024 * crate::roads::S),
                            c.1 + (u.1 * cs + v.1 * sn) * r / (1024 * crate::roads::S),
                        ));
                        phi += 15;
                    }
                }
                pts.extend(pb);
                w.edge(na, nb, EdgeKind::Corner, NONE, ji as u32, pts);
                continue;
            }
            for i in 0..n {
                let (a, b) = (&j.arms[i], &j.arms[(i + 1) % n]);
                let (na, pa) = towards(a, left_side(a));
                let (nb, mut pb) = towards(b, right_side(b));
                pb.reverse();
                let (p, q) = (
                    *pa.last().expect("sidewalk"),
                    *pb.first().expect("sidewalk"),
                );
                let inward = (-a.out.0, -a.out.1);
                let ctrl = match crossing(p, inward, q, b.out) {
                    Some((x, s, u))
                        if s > 0 && u < 0 && dist(x, j.at) <= 3 * j.trim_dm.max(10) + 100 =>
                    {
                        x
                    }
                    _ => ((p.0 + q.0) / 2, (p.1 + q.1) / 2),
                };
                let mut pts = pa;
                pts.extend(bezier(p, ctrl, q, 6));
                pts.extend(pb);
                w.edge(na, nb, EdgeKind::Corner, NONE, ji as u32, pts);
            }
        }
        // plot fronts
        w.fronts = st
            .plots
            .iter()
            .enumerate()
            .map(|(pi, plot)| {
                let acc = (*net.access.get(pi)?)?;
                let way_i = net.dirs[acc.at[0].0 as usize].way;
                let way = &net.ways[way_i as usize];
                let side = usize::from(lateral(&way.centre, acc.front).1 != 1);
                let e0 = w.side_edge[way_i as usize][side];
                let edge = &w.edges[e0 as usize];
                let mut cands = vec![e0];
                for n in [edge.a, edge.b] {
                    cands.extend(
                        w.adj[n as usize]
                            .iter()
                            .copied()
                            .filter(|&x| w.edges[x as usize].kind == EdgeKind::Corner),
                    );
                }
                let (e, s) = cands
                    .into_iter()
                    .map(|e| {
                        let ed = &w.edges[e as usize];
                        let (s, d) = project(&ed.pts, &ed.cum, acc.front);
                        (d, e, s)
                    })
                    .min()
                    .map(|(_, e, s)| (e, s))?;
                let door = plot.house.map_or(acc.front, |h| {
                    let (sn, cs) = crate::trig::dir(i64::from(plot.front_deg));
                    let half = i64::from(h.depth_dm) / 2;
                    (
                        i64::from(h.x_dm) + sn * half / 1024,
                        i64::from(h.y_dm) + cs * half / 1024,
                    )
                });
                Some(Front {
                    edge: e,
                    s,
                    at: w.edges[e as usize].point(s),
                    door,
                })
            })
            .collect();
        w
    }

    /// Shortest walk between two sidewalk points.
    pub fn route(&self, sc: &mut WalkScratch, from: Front, to: Front) -> Option<Vec<Step>> {
        let (fe, te) = (
            &self.edges[from.edge as usize],
            &self.edges[to.edge as usize],
        );
        let mut best: Option<(i64, u32)> = None;
        if from.edge == to.edge {
            best = Some(((from.s - to.s).abs(), NONE));
        }
        sc.reset(self.nodes.len());
        let goal = to.at;
        let h = |n: u32| dist(self.nodes[n as usize], goal);
        for (n, g) in [(fe.a, from.s), (fe.b, fe.len() - from.s)] {
            if g < sc.g(n) {
                sc.set(n, g, NONE);
                sc.heap.push(Reverse((g + h(n), n)));
            }
        }
        while let Some(Reverse((f, n))) = sc.heap.pop() {
            if best.is_some_and(|b| f >= b.0) {
                break;
            }
            if sc.done(n) {
                continue;
            }
            sc.close(n);
            let g = sc.g(n);
            for (end, rest) in [(te.a, to.s), (te.b, te.len() - to.s)] {
                if n == end && best.is_none_or(|b| g + rest < b.0) {
                    best = Some((g + rest, n));
                }
            }
            for &e in &self.adj[n as usize] {
                let ed = &self.edges[e as usize];
                let m = if ed.a == n { ed.b } else { ed.a };
                let c = g + ed.len();
                if c < sc.g(m) {
                    sc.set(m, c, e);
                    sc.heap.push(Reverse((c + h(m), m)));
                }
            }
        }
        let (_, last) = best?;
        if last == NONE {
            return Some(vec![Step {
                edge: from.edge,
                from_s: from.s,
                to_s: to.s,
            }]);
        }
        // back from the node before the goal to a start node
        let mut mid = Vec::new();
        let mut n = last;
        while sc.via[n as usize] != NONE {
            let e = sc.via[n as usize];
            let ed = &self.edges[e as usize];
            let (prev, from_s, to_s) = if ed.b == n {
                (ed.a, 0, ed.len())
            } else {
                (ed.b, ed.len(), 0)
            };
            mid.push(Step {
                edge: e,
                from_s,
                to_s,
            });
            n = prev;
            if mid.len() > self.edges.len() {
                return None;
            }
        }
        mid.reverse();
        let mut steps = vec![Step {
            edge: from.edge,
            from_s: from.s,
            to_s: if n == fe.a { 0 } else { fe.len() },
        }];
        steps.extend(mid);
        steps.push(Step {
            edge: to.edge,
            from_s: if last == te.a { 0 } else { te.len() },
            to_s: to.s,
        });
        steps.retain(|s| {
            s.from_s != s.to_s || self.edges[s.edge as usize].kind == EdgeKind::Crossing
        });
        Some(steps)
    }
}
