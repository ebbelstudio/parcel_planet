//! Planar street graph of a town: lines cut where they cross, junctions
//! merged, dead ends removed, and the faces between the streets found.

use super::geom::{
    BlockSide, CellBlock, CellRect, Grid, P, area2, cross, crossing, dist2, length, simplify,
};
use super::net::Line;
use super::{RoadClass, RoadUse};
use crate::rng::Rng;
use crate::trig::angle_of;
use std::collections::BTreeMap;

pub struct Edge {
    pub a: u32,
    pub b: u32,
    /// From node a to node b, both included.
    pub shape: Vec<P>,
    pub class: RoadClass,
    pub market: bool,
    /// A footpath: the way on from the end of a cul-de-sac.
    pub path: bool,
    /// Half the width of the land the street takes where that is more
    /// than its class asks for; 0 otherwise.
    pub wide: i64,
}

/// What the land of blocks is cut back for besides the streets.
#[derive(Default)]
pub struct Shaping {
    /// A part of a block is at least this wide and deep; smaller scraps
    /// of land between streets stay green.
    pub part_min: i64,
    /// Half the side of the square a lane that ends blind turns in. The
    /// lane is as wide all the way: verges for parking and trees.
    pub court: i64,
    /// Legs of the corner cut off a block that touches a square, and
    /// the corners of the squares.
    pub chamfer: i64,
    pub chamfer_at: Vec<P>,
}

pub struct Graph {
    pub nodes: Vec<P>,
    pub edges: Vec<Edge>,
    /// Blocks that are small squares of the town, by the corners of
    /// their streets: (south-west, north-east).
    pub squares: Vec<(P, P)>,
}

/// How a net of plain blocks is loosened up (`Graph::loosen`).
pub struct Loosen {
    /// Of a hundred streets between two blocks outside the core: so
    /// many become a cul-de-sac with a footpath, so many are left out.
    pub court_percent: u64,
    pub merge_percent: u64,
    /// Of a hundred such streets that end in a crossing, in the core as
    /// well: so many are left out.
    pub cross_percent: u64,
    /// Of a hundred such streets in the old town, at the water and on a
    /// slope: so many are left out.
    pub grown_percent: u64,
    /// Half the side of the square at the end of a cul-de-sac.
    pub court: i64,
    /// Least length of a cul-de-sac and of the footpath behind it.
    pub lane_min: i64,
    pub path_min: i64,
    /// Only blocks no deeper and no longer than this change; a block
    /// made of two is no deeper either.
    pub deep_max: i64,
    pub long_max: i64,
    /// Small squares in the core: how many, and their sides.
    pub squares: usize,
    pub square_side: (i64, i64),
}

/// A face of the graph: its boundary as (edge, reversed), walked with the
/// face on the left.
pub struct Face {
    pub edges: Vec<(u32, bool)>,
    /// Twice the signed area: negative for the face around the town.
    pub area2: i64,
}

/// Main roads shorter than this that lead nowhere are removed as well.
const MAIN_STUB_DM: i64 = 300;

fn find(parent: &mut [u32], mut i: u32) -> u32 {
    while parent[i as usize] != i {
        parent[i as usize] = parent[parent[i as usize] as usize];
        i = parent[i as usize];
    }
    i
}

pub fn build(
    lines: &[Line],
    centre: P,
    half: i64,
    merge: i64,
    (sharp_deg, apart): (i64, i64),
    keep_dead_end: impl Fn(&[P]) -> bool,
) -> Graph {
    // Where every line is cut: (segment, distance² from its start, point).
    let mut cuts: Vec<Vec<(usize, i64, P)>> = lines
        .iter()
        .map(|l| {
            let n = l.pts.len();
            vec![
                (0, 0, l.pts[0]),
                (n - 2, dist2(l.pts[n - 2], l.pts[n - 1]), l.pts[n - 1]),
            ]
        })
        .collect();
    let mut segs: Vec<(u32, u32)> = Vec::new();
    let mut grid = Grid::new(centre.0, centre.1, half, 300);
    for (li, l) in lines.iter().enumerate() {
        for (i, w) in l.pts.windows(2).enumerate() {
            grid.insert(segs.len() as u32, w[0], w[1]);
            segs.push((li as u32, i as u32));
        }
    }
    let mut near = Vec::new();
    for (s, &(la, ia)) in segs.iter().enumerate() {
        let (pa, qa) = (
            lines[la as usize].pts[ia as usize],
            lines[la as usize].pts[ia as usize + 1],
        );
        grid.query(pa, qa, &mut near);
        for &o in near.iter().filter(|&&o| o as usize > s) {
            let (lb, ib) = segs[o as usize];
            if la == lb {
                continue;
            }
            let (pb, qb) = (
                lines[lb as usize].pts[ib as usize],
                lines[lb as usize].pts[ib as usize + 1],
            );
            if let Some(x) = crossing(pa, qa, pb, qb) {
                cuts[la as usize].push((ia as usize, dist2(pa, x), x));
                cuts[lb as usize].push((ib as usize, dist2(pb, x), x));
                continue;
            }
            // A street that ends exactly on another makes a junction there.
            for e in [pa, qa].into_iter().filter(|&e| touches(e, pb, qb)) {
                cuts[lb as usize].push((ib as usize, dist2(pb, e), e));
            }
            for e in [pb, qb].into_iter().filter(|&e| touches(e, pa, qa)) {
                cuts[la as usize].push((ia as usize, dist2(pa, e), e));
            }
        }
    }

    let mut ids: BTreeMap<P, u32> = BTreeMap::new();
    let mut nodes: Vec<P> = Vec::new();
    let mut node = |p: P| {
        *ids.entry(p).or_insert_with(|| {
            nodes.push(p);
            (nodes.len() - 1) as u32
        })
    };
    let mut edges: Vec<Edge> = Vec::new();
    for (li, l) in lines.iter().enumerate() {
        let c = &mut cuts[li];
        c.sort();
        for w in c.windows(2) {
            let ((sa, _, pa), (sb, _, pb)) = (w[0], w[1]);
            let mut shape = vec![pa];
            shape.extend_from_slice(&l.pts[sa + 1..=sb]);
            shape.push(pb);
            shape.dedup();
            if shape.len() < 2 {
                continue;
            }
            let (a, b) = (node(pa), node(pb));
            edges.push(Edge {
                a,
                b,
                shape,
                class: l.class,
                market: l.market,
                path: false,
                wide: 0,
            });
        }
    }

    // Junctions close together become one, at the place of the first.
    let mut parent: Vec<u32> = (0..nodes.len() as u32).collect();
    let mut node_grid = Grid::new(centre.0, centre.1, half, 300);
    for (i, &p) in nodes.iter().enumerate() {
        node_grid.insert(i as u32, p, p);
    }
    for (i, &p) in nodes.iter().enumerate() {
        node_grid.query(
            (p.0 - merge, p.1 - merge),
            (p.0 + merge, p.1 + merge),
            &mut near,
        );
        for &o in near.iter().filter(|&&o| o as usize > i) {
            if dist2(nodes[o as usize], p) < merge * merge {
                let (ra, rb) = (find(&mut parent, i as u32), find(&mut parent, o));
                let (lo, hi) = (ra.min(rb), ra.max(rb));
                parent[hi as usize] = lo;
            }
        }
    }
    for e in &mut edges {
        e.a = find(&mut parent, e.a);
        e.b = find(&mut parent, e.b);
        let (pa, pb) = (nodes[e.a as usize], nodes[e.b as usize]);
        let n = e.shape.len();
        let mut shape = vec![pa];
        shape.extend(
            e.shape[1..n - 1]
                .iter()
                .copied()
                .filter(|&q| dist2(q, pa) > merge * merge * 2 && dist2(q, pb) > merge * merge * 2),
        );
        shape.push(pb);
        e.shape = shape;
    }
    edges.retain(|e| e.a != e.b);
    // The same stretch twice (two lines running into one junction).
    let mut seen: BTreeMap<(u32, u32), Vec<P>> = BTreeMap::new();
    edges.retain(|e| {
        let key = (e.a.min(e.b), e.a.max(e.b));
        let mid = e.shape[e.shape.len() / 2];
        let twins = seen.entry(key).or_default();
        if e.shape.len() <= 3 && twins.iter().any(|&m| dist2(m, mid) < merge * merge * 4) {
            return false;
        }
        twins.push(mid);
        true
    });

    // No odd junctions (Keith, 08.12.2026). Of two streets that leave a
    // junction closer in direction than `sharp_deg` the lesser goes, of
    // equals the shorter: the wedge between them becomes part of the
    // block. Of two junctions closer than `apart` on one street, one
    // loses its lesser side street. Main roads and the market stay.
    // Short stretches between two junctions that have to stay.
    let mut settled: Vec<(P, P)> = Vec::new();
    loop {
        if sharp_deg <= 0 && apart <= 0 {
            break;
        }
        let mut out: Vec<Vec<(i64, usize)>> = vec![Vec::new(); nodes.len()];
        for (i, e) in edges.iter().enumerate() {
            out[e.a as usize].push((heading(e.shape.iter()), i));
            out[e.b as usize].push((heading(e.shape.iter().rev()), i));
        }
        let rank = |i: usize| {
            let e = &edges[i];
            (
                e.market || e.class == RoadClass::Main,
                e.class,
                length(&e.shape),
                i,
            )
        };
        let mut gone: Option<usize> = None;
        let mut take = |i: usize| {
            if !rank(i).0 && gone.is_none_or(|g| i < g) {
                gone = Some(i);
            }
        };
        for o in &mut out {
            o.sort();
            let k = o.len();
            for j in 0..if k == 2 { 1 } else { k } {
                let (a, b) = (o[j], o[(j + 1) % k]);
                if k >= 2 && a.1 != b.1 && (b.0 - a.0).rem_euclid(360) < sharp_deg {
                    take(if rank(a.1) <= rank(b.1) { a.1 } else { b.1 });
                }
            }
        }
        // Two junctions close together on one street become one, at the
        // place of the one with the greater streets: the streets of the
        // other bend over to it.
        let close = edges.iter().position(|e| {
            out[e.a as usize].len() >= 3
                && out[e.b as usize].len() >= 3
                && !e.market
                && length(&e.shape) < apart
                && !settled.contains(&(nodes[e.a as usize], nodes[e.b as usize]))
        });
        if let Some(i) = close.filter(|_| gone.is_none()) {
            let (a, b) = (edges[i].a, edges[i].b);
            let weight = |n: u32| out[n as usize].iter().map(|h| rank(h.1)).max();
            let (keep, drop) = if weight(b) > weight(a) {
                (b, a)
            } else {
                (a, b)
            };
            let (at, old) = (nodes[keep as usize], nodes[drop as usize]);
            // The streets of the other junction, each with its new course:
            // points near the old end go, so the street runs over to the
            // junction in one piece.
            let moved: Vec<(usize, Vec<P>)> = edges
                .iter()
                .enumerate()
                .filter(|&(k, e)| k != i && (e.a == drop || e.b == drop))
                .map(|(k, e)| {
                    let n = e.shape.len();
                    let mid = e.shape[1..n - 1]
                        .iter()
                        .copied()
                        .filter(|&q| dist2(q, old) > apart * apart * 2);
                    let mut shape = vec![if e.a == drop { at } else { e.shape[0] }];
                    shape.extend(mid);
                    shape.push(if e.b == drop { at } else { e.shape[n - 1] });
                    (k, shape)
                })
                .collect();
            // Only if no street then crosses another.
            let clear = moved.iter().all(|(k, shape)| {
                edges.iter().enumerate().all(|(j, e)| {
                    let other = moved.iter().find(|m| m.0 == j).map_or(&e.shape, |m| &m.1);
                    j == *k
                        || j == i
                        || shape.windows(2).all(|w| {
                            other.windows(2).all(|v| {
                                crossing(w[0], w[1], v[0], v[1])
                                    .is_none_or(|x| dist2(x, at) < 4 || x == v[0] || x == v[1])
                            })
                        })
                })
            });
            if clear {
                for (k, shape) in moved {
                    let e = &mut edges[k];
                    if e.a == drop {
                        e.a = keep;
                    }
                    if e.b == drop {
                        e.b = keep;
                    }
                    e.shape = shape;
                }
                edges.remove(i);
                edges.retain(|e| e.a != e.b);
                continue;
            }
            // Otherwise one of the two loses its lesser side street.
            if let Some(side) = out[a as usize]
                .iter()
                .chain(&out[b as usize])
                .map(|h| h.1)
                .filter(|&s| s != i && !rank(s).0)
                .min_by_key(|&s| rank(s))
            {
                edges.remove(side);
                continue;
            }
            // Two main roads: they stay as they are.
            settled.push((nodes[a as usize], nodes[b as usize]));
            continue;
        }
        let Some(gone) = gone else {
            break;
        };
        edges.remove(gone);
    }

    // Dead ends go, except main roads leading out of town and the
    // streets the caller wants as culs-de-sac.
    loop {
        let mut degree = vec![0u32; nodes.len()];
        for e in &edges {
            degree[e.a as usize] += 1;
            degree[e.b as usize] += 1;
        }
        let before = edges.len();
        edges.retain(|e| {
            let dead = degree[e.a as usize] == 1 || degree[e.b as usize] == 1;
            !dead
                || (e.class == RoadClass::Main && length(&e.shape) >= MAIN_STUB_DM)
                || keep_dead_end(&e.shape)
        });
        if edges.len() == before {
            break;
        }
    }

    // One net: only what hangs together with the junction nearest the
    // middle stays. Parts beyond water without a bridge would never see a
    // postman.
    let mut part: Vec<u32> = (0..nodes.len() as u32).collect();
    for e in &edges {
        let (ra, rb) = (find(&mut part, e.a), find(&mut part, e.b));
        part[ra.max(rb) as usize] = ra.min(rb);
    }
    if let Some(root) = edges
        .iter()
        .flat_map(|e| [e.a, e.b])
        .min_by_key(|&n| (dist2(nodes[n as usize], centre), n))
    {
        let root = find(&mut part, root);
        edges.retain(|e| find(&mut part, e.a) == root);
    }

    // Keep only nodes in use; straighten what is straight.
    let mut remap = vec![u32::MAX; nodes.len()];
    let mut kept: Vec<P> = Vec::new();
    for e in &mut edges {
        for end in [&mut e.a, &mut e.b] {
            if remap[*end as usize] == u32::MAX {
                remap[*end as usize] = kept.len() as u32;
                kept.push(nodes[*end as usize]);
            }
            *end = remap[*end as usize];
        }
        e.shape = simplify(&e.shape, 6);
    }
    Graph {
        nodes: kept,
        edges,
        squares: Vec::new(),
    }
}

/// How far building land keeps from the axis of a diagonal street along
/// a row: in whole cells, so that the street is no narrower across than
/// its class.
pub fn slant_gap(half: i64, cell: i64) -> i64 {
    (1..)
        .map(|k| k * cell)
        .find(|g| g * g >= 2 * half * half)
        .unwrap_or(2 * half)
}

/// Whether a point lies on a stretch between its two ends.
fn touches(e: P, a: P, b: P) -> bool {
    cross(a, b, e) == 0
        && e != a
        && e != b
        && (a.0.min(b.0)..=a.0.max(b.0)).contains(&e.0)
        && (a.1.min(b.1)..=a.1.max(b.1)).contains(&e.1)
}

/// Direction in which a street leaves its end: towards the point 15 m
/// along it, so the rounding of a merged junction does not count.
fn heading<'a>(mut shape: impl Iterator<Item = &'a P>) -> i64 {
    let from = *shape.next().expect("an edge has two points");
    let mut to = from;
    for &q in shape {
        to = q;
        if dist2(from, q) >= 150 * 150 {
            break;
        }
    }
    angle_of(to.0 - from.0, to.1 - from.1).rem_euclid(360)
}

/// Order of directions counter-clockwise from east.
fn angle_cmp(a: P, b: P) -> std::cmp::Ordering {
    let half = |v: P| u8::from(!(v.1 > 0 || (v.1 == 0 && v.0 > 0)));
    half(a)
        .cmp(&half(b))
        .then_with(|| (b.0 * a.1 - b.1 * a.0).cmp(&0))
}

impl Graph {
    /// Shape of an edge in walking direction.
    pub fn shape(&self, (e, rev): (u32, bool)) -> Vec<P> {
        let s = &self.edges[e as usize].shape;
        if rev {
            s.iter().rev().copied().collect()
        } else {
            s.clone()
        }
    }

    pub fn faces(&self) -> Vec<Face> {
        // Outgoing half-edges per node, counter-clockwise.
        let mut out: Vec<Vec<(P, u32, bool)>> = vec![Vec::new(); self.nodes.len()];
        for (i, e) in self.edges.iter().enumerate() {
            let n = e.shape.len();
            let d0 = (e.shape[1].0 - e.shape[0].0, e.shape[1].1 - e.shape[0].1);
            let d1 = (
                e.shape[n - 2].0 - e.shape[n - 1].0,
                e.shape[n - 2].1 - e.shape[n - 1].1,
            );
            out[e.a as usize].push((d0, i as u32, false));
            out[e.b as usize].push((d1, i as u32, true));
        }
        for o in &mut out {
            o.sort_by(|a, b| angle_cmp(a.0, b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        }
        let mut used = vec![[false; 2]; self.edges.len()];
        let mut faces = Vec::new();
        for start in 0..self.edges.len() as u32 {
            for rev in [false, true] {
                if used[start as usize][usize::from(rev)] {
                    continue;
                }
                let mut cur = (start, rev);
                let mut boundary = Vec::new();
                let mut poly: Vec<P> = Vec::new();
                while !used[cur.0 as usize][usize::from(cur.1)] {
                    used[cur.0 as usize][usize::from(cur.1)] = true;
                    boundary.push(cur);
                    let shape = self.shape(cur);
                    poly.extend_from_slice(&shape[..shape.len() - 1]);
                    let e = &self.edges[cur.0 as usize];
                    let at = if cur.1 { e.a } else { e.b };
                    let o = &out[at as usize];
                    // The way back out of this node, then the next
                    // direction clockwise from it.
                    let k = o
                        .iter()
                        .position(|h| h.1 == cur.0 && h.2 != cur.1)
                        .expect("half-edge is listed at its node");
                    let next = o[(k + o.len() - 1) % o.len()];
                    cur = (next.1, next.2);
                }
                faces.push(Face {
                    edges: boundary,
                    area2: area2(&poly),
                });
            }
        }
        faces
    }

    /// The building land of every face that is a rectangle of the grid:
    /// what lies between the edges of its streets, with the class of the
    /// street on each side. `half` is half the width of a lane, a street
    /// and a main road, `cell` the size of a grid cell. None for the face
    /// around the town and for faces of any other shape.
    #[allow(dead_code)] // the town reads `cell_parts`; kept for the tests of the net
    pub fn cell_blocks(&self, faces: &[Face], half: [i64; 3], cell: i64) -> Vec<Option<CellBlock>> {
        faces
            .iter()
            .map(|f| self.cell_block(f, half, cell))
            .collect()
    }

    /// The building land of every block as rectangles of cells that do
    /// not overlap: one for a plain block or a block beside a diagonal,
    /// several for a block with a bend or a cul-de-sac in it, none for
    /// land that is no such block. A side names its street only where
    /// the street runs along all of it; where two parts of a block meet
    /// there is none.
    pub fn cell_parts(
        &self,
        faces: &[Face],
        half: [i64; 3],
        cell: i64,
        shaping: &Shaping,
    ) -> Vec<Vec<CellBlock>> {
        // How wide the streets are that end at every junction, along the
        // rows and along the columns, and how many streets end there.
        let mut ends: BTreeMap<P, (i64, i64, u32)> = BTreeMap::new();
        for e in &self.edges {
            let n = e.shape.len();
            for (at, next) in [(e.shape[0], e.shape[1]), (e.shape[n - 1], e.shape[n - 2])] {
                let h = half[e.class.index()].max(e.wide);
                let end = ends.entry(at).or_default();
                if at.1 == next.1 {
                    end.0 = end.0.max(h);
                } else if at.0 == next.0 {
                    end.1 = end.1.max(h);
                }
                end.2 += 1;
            }
        }
        faces
            .iter()
            .map(|f| {
                if f.area2 <= 0 {
                    return Vec::new();
                }
                match self.cell_block(f, half, cell) {
                    Some(mut b) => {
                        self.chamfer(f, &mut b, cell, shaping);
                        vec![b]
                    }
                    None => self.rectangles(f, half, cell, shaping, &ends),
                }
            })
            .collect()
    }

    /// Half the width of the land a street takes.
    fn half_of(&self, e: u32, half: [i64; 3]) -> i64 {
        let e = &self.edges[e as usize];
        half[e.class.index()].max(e.wide)
    }

    /// Loosens a net of plain blocks up (Keith, 09.12.2026: towns are
    /// not built in blocks only). Outside the core a street between two
    /// blocks becomes a cul-de-sac with a square to turn in and a
    /// footpath on to the street behind, or is left out, so the two
    /// blocks are one in the shape of an L or a T. In the core a few
    /// small blocks are squares. Main roads and the market stay.
    pub fn loosen(
        &mut self,
        rng: &mut Rng,
        half: [i64; 3],
        cell: i64,
        l: &Loosen,
        core: impl Fn(P) -> bool,
        mut grown: impl FnMut(P) -> bool,
    ) {
        let faces = self.faces();
        let blocks = self.cell_blocks(&faces, half, cell);
        let plain =
            |i: usize| blocks[i].filter(|b| b.cut == [0; 4] && b.sides.iter().all(Option::is_some));
        let mut beside = vec![[None; 2]; self.edges.len()];
        for (i, f) in faces.iter().enumerate() {
            for &(e, rev) in &f.edges {
                beside[e as usize][usize::from(rev)] = Some(i);
            }
        }
        let mut arms = vec![0u32; self.nodes.len()];
        for e in &self.edges {
            arms[e.a as usize] += 1;
            arms[e.b as usize] += 1;
        }
        let mut used = vec![false; faces.len()];

        // Squares: small blocks of the core away from the market.
        let mut open: Vec<usize> = (0..faces.len())
            .filter(|&i| {
                let Some(b) = plain(i) else {
                    return false;
                };
                let r = b.rect;
                let (w, h) = (i64::from(r.w_dm), i64::from(r.h_dm));
                let mid = (i64::from(r.x_dm) + w / 2, i64::from(r.y_dm) + h / 2);
                let fits = |v: i64| l.square_side.0 <= v && v <= l.square_side.1;
                fits(w)
                    && fits(h)
                    && core(mid)
                    && faces[i].edges.iter().all(|&(e, _)| {
                        let e = &self.edges[e as usize];
                        !e.market && e.class != RoadClass::Main
                    })
            })
            .collect();
        while self.squares.len() < l.squares && !open.is_empty() {
            let i = open.swap_remove(rng.below(open.len() as u64) as usize);
            let pts = faces[i]
                .edges
                .iter()
                .flat_map(|&(e, _)| self.edges[e as usize].shape.iter().copied());
            let (xs, ys) = (pts.clone().map(|q| q.0), pts.map(|q| q.1));
            let lo = (xs.clone().min().unwrap_or(0), ys.clone().min().unwrap_or(0));
            let hi = (xs.max().unwrap_or(0), ys.max().unwrap_or(0));
            // Squares keep apart: no two in one neighbourhood.
            let apart = 8 * l.square_side.1;
            if self
                .squares
                .iter()
                .any(|s| (s.0.0 - lo.0).abs() + (s.0.1 - lo.1).abs() < apart)
            {
                continue;
            }
            self.squares.push((lo, hi));
            used[i] = true;
        }

        let mut dead = vec![false; self.edges.len()];
        let rolls: Vec<(u64, u64)> = (0..dead.len())
            .map(|_| (rng.below(100), rng.below(1 << 16)))
            .collect();
        // Crossings first: their streets are left out most often.
        for (e, first) in (0..dead.len())
            .map(|e| (e, true))
            .chain((0..dead.len()).map(|e| (e, false)))
        {
            let (roll, at) = rolls[e];
            let edge = &self.edges[e];
            if dead[e] {
                continue;
            }
            if edge.market || edge.path || edge.class == RoadClass::Main || edge.shape.len() != 2 {
                continue;
            }
            let (pa, pb) = (edge.shape[0], edge.shape[1]);
            let along = pa.1 == pb.1;
            if !along && pa.0 != pb.0 {
                continue;
            }
            let [Some(f0), Some(f1)] = beside[e] else {
                continue;
            };
            if f0 == f1 || used[f0] || used[f1] {
                continue;
            }
            let (Some(b0), Some(b1)) = (plain(f0), plain(f1)) else {
                continue;
            };
            let size = |b: &CellBlock| (i64::from(b.rect.w_dm), i64::from(b.rect.h_dm));
            let calm = [b0, b1].iter().all(|b| {
                let (w, h) = size(b);
                w.min(h) <= l.deep_max && w.max(h) <= l.long_max
            });
            let mid = ((pa.0 + pb.0) / 2, (pa.1 + pb.1) / 2);
            let (a, b) = (edge.a as usize, edge.b as usize);
            // At a crossing a street is left out more often, in the
            // core as well: towns meet in T-junctions.
            let crossing = arms[a] >= 4 || arms[b] >= 4;
            if !calm || arms[a] < 3 || arms[b] < 3 || crossing != first {
                continue;
            }
            // The old town and the quarters at the water and on a slope
            // have grown: blocks of many shapes, no culs-de-sac.
            let old = core(mid) || grown(mid);
            let merge = if old {
                l.grown_percent
            } else {
                l.merge_percent
            };
            let merge = if crossing {
                merge.max(l.cross_percent)
            } else {
                merge
            };
            let roll = if old { roll + l.court_percent } else { roll };
            let len = (pb.0 - pa.0).abs() + (pb.1 - pa.1).abs();
            if roll < l.court_percent {
                // A street is too wide for a cul-de-sac, and a lane in
                // its place would lie off the cell lines.
                let spare = len - l.lane_min - l.path_min;
                if spare < 0 || edge.class != RoadClass::Lane {
                    continue;
                }
                let lane = l.lane_min + (at % (spare / cell + 1) as u64) as i64 * cell;
                // From either end.
                let rev = at & (1 << 15) != 0;
                let (from, to) = if rev { (pb, pa) } else { (pa, pb) };
                let d = ((to.0 - from.0).signum(), (to.1 - from.1).signum());
                let end = (from.0 + d.0 * lane, from.1 + d.1 * lane);
                let hc = half[edge.class.index()];
                let wide = hc + (l.court - hc).max(0) / cell * cell;
                let node = self.nodes.len() as u32;
                self.nodes.push(end);
                arms.push(2);
                let edge = &mut self.edges[e];
                let far = if rev { edge.a } else { edge.b };
                if rev {
                    edge.a = node;
                    edge.shape = vec![end, from];
                } else {
                    edge.b = node;
                    edge.shape = vec![from, end];
                }
                edge.wide = wide;
                self.edges.push(Edge {
                    a: node,
                    b: far,
                    shape: vec![end, to],
                    class: RoadClass::Lane,
                    market: false,
                    path: true,
                    wide,
                });
            } else if roll < l.court_percent + merge {
                // Two blocks side by side over their whole length make
                // one rectangle: only if that is no deeper than a block.
                let (r0, r1) = (b0.rect, b1.rect);
                let same = if along {
                    (r0.x_dm, r0.w_dm) == (r1.x_dm, r1.w_dm)
                } else {
                    (r0.y_dm, r0.h_dm) == (r1.y_dm, r1.h_dm)
                };
                let (s0, s1) = (size(&b0), size(&b1));
                let across = if along { s0.1 + s1.1 } else { s0.0 + s1.0 };
                if same && across + 2 * half[edge.class.index()] > l.deep_max {
                    continue;
                }
                dead[e] = true;
                arms[a] -= 1;
                arms[b] -= 1;
            } else {
                continue;
            }
            used[f0] = true;
            used[f1] = true;
        }
        let mut keep = dead.iter().map(|d| !d).chain(std::iter::repeat(true));
        self.edges.retain(|_| keep.next().unwrap_or(true));
    }

    /// What the land of the blocks is cut back for, once loosened.
    pub fn shaping(&self, part_min: i64, court: i64, chamfer: i64) -> Shaping {
        let market = self
            .edges
            .iter()
            .filter(|e| e.market)
            .flat_map(|e| [self.nodes[e.a as usize], self.nodes[e.b as usize]]);
        let squares = self
            .squares
            .iter()
            .flat_map(|&(lo, hi)| [lo, (hi.0, lo.1), hi, (lo.0, hi.1)]);
        Shaping {
            part_min,
            court,
            chamfer,
            chamfer_at: market.chain(squares).collect(),
        }
    }

    /// Stretches of the boundary of a face with the edge they belong to.
    fn runs(&self, f: &Face) -> Vec<(P, P, u32)> {
        let mut runs = Vec::new();
        for &h in &f.edges {
            for w in self.shape(h).windows(2) {
                runs.push((w[0], w[1], h.0));
            }
        }
        runs
    }

    /// A block that touches a square with one corner has that corner cut
    /// off, so the square opens up: no street runs along the cut.
    fn chamfer(&self, f: &Face, b: &mut CellBlock, cell: i64, shaping: &Shaping) {
        let leg = shaping.chamfer / cell * cell;
        let (w, h) = (i64::from(b.rect.w_dm), i64::from(b.rect.h_dm));
        if leg <= 0 || b.cut != [0; 4] || 3 * leg > w.min(h) {
            return;
        }
        let runs = self.runs(f);
        let (xs, ys) = (runs.iter().map(|r| r.0.0), runs.iter().map(|r| r.0.1));
        let (Some(x0), Some(x1)) = (xs.clone().min(), xs.max()) else {
            return;
        };
        let (Some(y0), Some(y1)) = (ys.clone().min(), ys.max()) else {
            return;
        };
        let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
        let mut at = (0..4).filter(|&k| shaping.chamfer_at.contains(&corners[k]));
        if let (Some(k), None) = (at.next(), at.next()) {
            b.cut[k] = leg as u16;
        }
    }

    /// The land of a face whose streets run along rows and columns only,
    /// as rectangles of cells.
    fn rectangles(
        &self,
        f: &Face,
        half: [i64; 3],
        cell: i64,
        shaping: &Shaping,
        ends: &BTreeMap<P, (i64, i64, u32)>,
    ) -> Vec<CellBlock> {
        let runs = self.runs(f);
        if runs.iter().any(|&(a, b, _)| a.0 != b.0 && a.1 != b.1) {
            return Vec::new();
        }
        // Street land: a strip along every stretch, as wide as its
        // street and reaching over the streets it meets at its ends; a
        // lane that ends blind has a square to turn in.
        let mut strips: Vec<(P, P, u32)> = Vec::new();
        let blind = |p: P| ends.get(&p).is_some_and(|end| end.2 == 1);
        for &(a, b, e) in &runs {
            let edge = &self.edges[e as usize];
            let court = edge.class == RoadClass::Lane
                && shaping.court > 0
                && (blind(self.nodes[edge.a as usize]) || blind(self.nodes[edge.b as usize]));
            let h = if court {
                shaping.court
            } else {
                self.half_of(e, half)
            };
            let along = a.1 == b.1;
            let over = |p: P| match ends.get(&p) {
                Some(end) if end.2 == 1 => {
                    if court {
                        h
                    } else {
                        0
                    }
                }
                Some(&(row, col, _)) => {
                    if along {
                        col
                    } else {
                        row
                    }
                }
                None => h,
            };
            let (lo, hi) = if (a.0, a.1) <= (b.0, b.1) {
                (a, b)
            } else {
                (b, a)
            };
            strips.push(if along {
                ((lo.0 - over(lo), lo.1 - h), (hi.0 + over(hi), hi.1 + h), e)
            } else {
                ((lo.0 - h, lo.1 - over(lo)), (hi.0 + h, hi.1 + over(hi)), e)
            });
        }
        // A raster of the lines where street land begins and ends.
        let mut xs: Vec<i64> = Vec::new();
        let mut ys: Vec<i64> = Vec::new();
        for &(a, b, _) in &runs {
            xs.push(a.0);
            ys.push(a.1);
            xs.push(b.0);
            ys.push(b.1);
        }
        let (x0, x1) = (xs.iter().copied().min(), xs.iter().copied().max());
        let (y0, y1) = (ys.iter().copied().min(), ys.iter().copied().max());
        let (Some(x0), Some(x1), Some(y0), Some(y1)) = (x0, x1, y0, y1) else {
            return Vec::new();
        };
        for &(a, b, _) in &strips {
            xs.extend([a.0.clamp(x0, x1), b.0.clamp(x0, x1)]);
            ys.extend([a.1.clamp(y0, y1), b.1.clamp(y0, y1)]);
        }
        xs.sort_unstable();
        xs.dedup();
        ys.sort_unstable();
        ys.dedup();
        let (nx, ny) = (xs.len() - 1, ys.len() - 1);
        if nx == 0 || ny == 0 || nx * ny > 4096 {
            return Vec::new();
        }
        // Every field of the raster: the street it belongs to, land of
        // the block, or neither.
        #[derive(Clone, Copy, PartialEq)]
        enum Field {
            Out,
            Land,
            Street(u32),
        }
        let field = |i: usize, j: usize| {
            let c = ((xs[i] + xs[i + 1]) / 2, (ys[j] + ys[j + 1]) / 2);
            let street = strips
                .iter()
                .filter(|&&(a, b, _)| a.0 < c.0 && c.0 < b.0 && a.1 < c.1 && c.1 < b.1)
                .map(|s| s.2)
                .max_by_key(|&e| (self.edges[e as usize].class, std::cmp::Reverse(e)));
            if let Some(e) = street {
                return Field::Street(e);
            }
            // Inside the face: an odd number of its stretches lie east.
            let east = runs
                .iter()
                .filter(|&&(a, b, _)| {
                    a.0 == b.0 && a.0 > c.0 && a.1.min(b.1) < c.1 && c.1 < a.1.max(b.1)
                })
                .count();
            if east % 2 == 1 {
                Field::Land
            } else {
                Field::Out
            }
        };
        let fields: Vec<Vec<Field>> = (0..ny)
            .map(|j| (0..nx).map(|i| field(i, j)).collect())
            .collect();
        let at = |i: i64, j: i64| {
            if i < 0 || j < 0 || i >= nx as i64 || j >= ny as i64 {
                Field::Out
            } else {
                fields[j as usize][i as usize]
            }
        };
        // Slabs of land, joined where they lie exactly one above the
        // other; laid out along the rows or along the columns, whichever
        // gives fewer parts.
        let slabs = |swap: bool| {
            let (n_out, n_in) = if swap { (nx, ny) } else { (ny, nx) };
            let land = |o: usize, i: usize| {
                let (x, y) = if swap { (o, i) } else { (i, o) };
                fields[y][x] == Field::Land
            };
            // (inner from, inner to, outer from, outer to), inclusive.
            let mut done: Vec<[usize; 4]> = Vec::new();
            let mut open: Vec<[usize; 4]> = Vec::new();
            for o in 0..n_out {
                let mut now: Vec<[usize; 4]> = Vec::new();
                let mut i = 0;
                while i < n_in {
                    if !land(o, i) {
                        i += 1;
                        continue;
                    }
                    let from = i;
                    while i < n_in && land(o, i) {
                        i += 1;
                    }
                    match open.iter().position(|r| (r[0], r[1]) == (from, i - 1)) {
                        Some(k) => {
                            let mut r = open.swap_remove(k);
                            r[3] = o;
                            now.push(r);
                        }
                        None => now.push([from, i - 1, o, o]),
                    }
                }
                done.append(&mut open);
                open = now;
            }
            done.append(&mut open);
            done.into_iter()
                .map(|r| if swap { [r[2], r[3], r[0], r[1]] } else { r })
                .collect::<Vec<_>>()
        };
        // Few scraps first, then few parts.
        let size = |r: &[usize; 4]| (xs[r[1] + 1] - xs[r[0]]).min(ys[r[3] + 1] - ys[r[2]]);
        let score = |v: &Vec<[usize; 4]>| {
            (
                v.iter().filter(|r| size(r) < shaping.part_min).count(),
                v.len(),
            )
        };
        let (rows, cols) = (slabs(false), slabs(true));
        let mut rects = if score(&cols) < score(&rows) {
            cols
        } else {
            rows
        };
        // A side is a street along all of it or along none: where a
        // street begins or ends beside a part, the part is cut in two.
        let beside = |r: &[usize; 4], k: usize| -> Vec<Field> {
            let [i0, i1, j0, j1] = r.map(|v| v as i64);
            match k {
                0 => (i0..=i1).map(|i| at(i, j0 - 1)).collect(),
                1 => (j0..=j1).map(|j| at(i1 + 1, j)).collect(),
                2 => (i0..=i1).rev().map(|i| at(i, j1 + 1)).collect(),
                _ => (j0..=j1).rev().map(|j| at(i0 - 1, j)).collect(),
            }
        };
        let street = |f: &Field| matches!(f, Field::Street(_));
        let mut k = 0;
        while k < rects.len() && rects.len() < 64 {
            let r = rects[k];
            let split = (0..4).find_map(|side| {
                let b = beside(&r, side);
                let n = (1..b.len()).find(|&n| street(&b[n]) != street(&b[n - 1]))?;
                // Fields along the side count the way one walks around.
                Some(match side {
                    0 => (true, r[0] + n),
                    1 => (false, r[2] + n),
                    2 => (true, r[1] + 1 - n),
                    _ => (false, r[3] + 1 - n),
                })
            });
            match split {
                Some((true, i)) => {
                    rects[k] = [r[0], i - 1, r[2], r[3]];
                    rects.push([i, r[1], r[2], r[3]]);
                }
                Some((false, j)) => {
                    rects[k] = [r[0], r[1], r[2], j - 1];
                    rects.push([r[0], r[1], j, r[3]]);
                }
                None => k += 1,
            }
        }
        rects
            .iter()
            .filter_map(|r| {
                let rect = (xs[r[0]], ys[r[2]], xs[r[1] + 1], ys[r[3] + 1]);
                let whole = [rect.0, rect.1, rect.2, rect.3]
                    .iter()
                    .all(|v| v.rem_euclid(cell) == 0);
                if !whole || size(r) < shaping.part_min {
                    return None;
                }
                let mut sides = [None; 4];
                for (side, slot) in sides.iter_mut().enumerate() {
                    let b = beside(r, side);
                    let Some(&Field::Street(first)) = b.first() else {
                        continue;
                    };
                    let class = b
                        .iter()
                        .filter_map(|f| match f {
                            Field::Street(e) => Some(self.edges[*e as usize].class),
                            _ => None,
                        })
                        .max()?;
                    *slot = Some(BlockSide {
                        class,
                        usage: RoadUse::Street,
                        segment: first,
                    });
                }
                Some(CellBlock {
                    rect: CellRect {
                        x_dm: rect.0 as i32,
                        y_dm: rect.1 as i32,
                        w_dm: (rect.2 - rect.0) as i32,
                        h_dm: (rect.3 - rect.1) as i32,
                    },
                    cut: [0; 4],
                    sides,
                    diagonals: [None; 4],
                })
            })
            .collect()
    }

    /// The land of a plain block or a block beside a diagonal.
    fn cell_block(&self, f: &Face, half: [i64; 3], cell: i64) -> Option<CellBlock> {
        {
            {
                if f.area2 <= 0 {
                    return None;
                }
                // Stretches of the boundary with the edge they belong to.
                let mut runs: Vec<(P, P, u32)> = Vec::new();
                for &h in &f.edges {
                    for w in self.shape(h).windows(2) {
                        runs.push((w[0], w[1], h.0));
                    }
                }
                let xs = runs.iter().map(|r| r.0.0);
                let ys = runs.iter().map(|r| r.0.1);
                let (x0, x1) = (xs.clone().min()?, xs.max()?);
                let (y0, y1) = (ys.clone().min()?, ys.max()?);
                // Walking with the face on the left: east along the
                // south side, north along the east side, and so on. A
                // diagonal cuts off a corner: (corner, class, edge, the
                // value of its line towards the corner).
                let mut sides: [Option<BlockSide>; 4] = [None; 4];
                let mut from = [i64::MAX; 4];
                let mut widths = [0i64; 4];
                let mut slants: [Option<(BlockSide, i64, i64)>; 4] = [None; 4];
                // Towards the corners south-west, south-east, north-east
                // and north-west.
                const TOWARDS: [(i64, i64); 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
                for &(a, b, e) in &runs {
                    let class = self.edges[e as usize].class;
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    if dx != 0 && dx.abs() == dy.abs() {
                        // Around the face a diagonal heads from one side
                        // of its corner to the other.
                        let k = match (dx > 0, dy > 0) {
                            (true, false) => 0,
                            (true, true) => 1,
                            (false, true) => 2,
                            (false, false) => 3,
                        };
                        let (cx, cy) = TOWARDS[k];
                        let side = BlockSide {
                            class,
                            usage: RoadUse::Street,
                            segment: e,
                        };
                        // Streets from beyond the diagonal cut it into
                        // stretches: the side names the first of them.
                        let (line, at) = (cx * a.0 + cy * a.1, dx.signum() * a.0);
                        match &mut slants[k] {
                            Some((_, l, _)) if *l != line => return None,
                            Some((first, _, from)) if at < *from => (*first, *from) = (side, at),
                            Some(_) => {}
                            none => *none = Some((side, line, at)),
                        }
                        continue;
                    }
                    let (k, at) = if a.1 == y0 && b.1 == y0 && b.0 > a.0 {
                        (0, a.0 - x0)
                    } else if a.0 == x1 && b.0 == x1 && b.1 > a.1 {
                        (1, a.1 - y0)
                    } else if a.1 == y1 && b.1 == y1 && b.0 < a.0 {
                        (2, x1 - a.0)
                    } else if a.0 == x0 && b.0 == x0 && b.1 < a.1 {
                        (3, y1 - a.1)
                    } else {
                        return None;
                    };
                    let side = sides[k].get_or_insert(BlockSide {
                        class,
                        usage: RoadUse::Street,
                        segment: e,
                    });
                    side.class = side.class.max(class);
                    widths[k] = widths[k].max(self.half_of(e, half));
                    if at < from[k] {
                        from[k] = at;
                        side.segment = e;
                    }
                }
                // The land keeps half a street from every axis; a side
                // that a diagonal took away sets no bound of its own.
                let [s, e, n, w] = [0, 1, 2, 3].map(|k| sides[k].map(|_| widths[k]));
                let mut lo = (w.map(|w| x0 + w), s.map(|s| y0 + s));
                let mut hi = (e.map(|e| x1 - e), n.map(|n| y1 - n));
                // From a diagonal it keeps as far along a row as the
                // street is wide across.
                let mut lines = [None; 4];
                for k in 0..4 {
                    let Some((side, at, _)) = slants[k] else {
                        continue;
                    };
                    let (cx, cy) = TOWARDS[k];
                    let line = at - slant_gap(half[side.class.index()], cell);
                    lines[k] = Some(line);
                    // The far sides bound how far the land reaches along
                    // the diagonal.
                    let far_y = if cy > 0 { lo.1? } else { hi.1? };
                    let far_x = if cx > 0 { lo.0? } else { hi.0? };
                    let (bx, by) = (cx * (line - cy * far_y), cy * (line - cx * far_x));
                    if cx > 0 {
                        hi.0 = Some(hi.0.map_or(bx, |v| v.min(bx)));
                    } else {
                        lo.0 = Some(lo.0.map_or(bx, |v| v.max(bx)));
                    }
                    if cy > 0 {
                        hi.1 = Some(hi.1.map_or(by, |v| v.min(by)));
                    } else {
                        lo.1 = Some(lo.1.map_or(by, |v| v.max(by)));
                    }
                }
                let rect = (lo.0?, lo.1?, hi.0?, hi.1?);
                let mut cut = [0u16; 4];
                let mut diagonals = [None; 4];
                for k in 0..4 {
                    let Some(line) = lines[k] else {
                        continue;
                    };
                    let (cx, cy) = TOWARDS[k];
                    let corner = (
                        if cx > 0 { rect.2 } else { rect.0 },
                        if cy > 0 { rect.3 } else { rect.1 },
                    );
                    let leg = cx * corner.0 + cy * corner.1 - line;
                    if leg > 0 {
                        cut[k] = u16::try_from(leg).ok()?;
                        diagonals[k] = slants[k].map(|s| s.0);
                    }
                }
                let whole = [rect.0, rect.1, rect.2, rect.3]
                    .iter()
                    .all(|v| v.rem_euclid(cell) == 0);
                (whole && rect.0 < rect.2 && rect.1 < rect.3).then(|| CellBlock {
                    rect: CellRect {
                        x_dm: rect.0 as i32,
                        y_dm: rect.1 as i32,
                        w_dm: (rect.2 - rect.0) as i32,
                        h_dm: (rect.3 - rect.1) as i32,
                    },
                    cut,
                    sides,
                    diagonals,
                })
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Streets that end exactly on another make a junction there, and
    /// the land between the edges of the streets is a rectangle of cells
    /// with the class of the street on each side.
    #[test]
    fn faces_of_a_grid_are_rectangles_of_cells() {
        let line = |a: P, b: P, class| Line {
            pts: vec![a, b],
            class,
            market: false,
        };
        // A main road in the south, streets around, a lane in the middle.
        let lines = [
            line((80, 90), (1540, 90), RoadClass::Main),
            line((80, 860), (1540, 860), RoadClass::Street),
            line((80, 90), (80, 860), RoadClass::Street),
            line((1540, 90), (1540, 860), RoadClass::Street),
            line((810, 90), (810, 860), RoadClass::Lane),
        ];
        let g = build(&lines, (800, 400), 2000, 160, (60, 320), |_| false);
        assert_eq!((g.nodes.len(), g.edges.len()), (6, 7));
        let faces = g.faces();
        let cells: Vec<CellBlock> = g
            .cell_blocks(&faces, [50, 80, 90], 20)
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(cells.len(), 2, "the face around the town is no block");
        let west = cells
            .iter()
            .find(|c| c.rect.x_dm == 160)
            .expect("west block");
        let east = cells
            .iter()
            .find(|c| c.rect.x_dm == 860)
            .expect("east block");
        for c in [west, east] {
            assert_eq!((c.rect.y_dm, c.rect.w_dm, c.rect.h_dm), (180, 600, 600));
            assert_eq!(c.cut, [0; 4]);
        }
        let classes = |c: &CellBlock| c.sides.map(|s| s.expect("a street on every side").class);
        use RoadClass::{Lane, Main, Street};
        assert_eq!(classes(west), [Main, Lane, Street, Street]);
        assert_eq!(classes(east), [Main, Street, Street, Lane]);
        // The side names the stretch of the street that runs along it.
        let south = &g.edges[west.sides[0].unwrap().segment as usize];
        assert_eq!(south.class, Main);
        assert!(south.shape.iter().all(|p| p.1 == 90 && p.0 <= 810));
    }

    /// A diagonal street cuts a corner off the blocks beside it: the
    /// land keeps as far from its axis along a row as a street is wide
    /// across, and a cut as deep as the block makes a trapezoid.
    #[test]
    fn a_diagonal_cuts_a_corner_off_a_block() {
        let line = |a: P, b: P, class| Line {
            pts: vec![a, b],
            class,
            market: false,
        };
        use RoadClass::Street;
        // Two streets along, one across in the east, the diagonal from
        // the south-west to the north: a trapezoid on either side, the
        // one in the west closed by a street.
        let lines = [
            line((0, 0), (2000, 0), Street),
            line((0, 600), (2000, 600), Street),
            line((2000, 0), (2000, 600), Street),
            line((0, 0), (0, 600), Street),
            line((200, 0), (800, 600), Street),
        ];
        let g = build(&lines, (1000, 300), 3000, 160, (40, 320), |_| false);
        let faces = g.faces();
        let cells: Vec<CellBlock> = g
            .cell_blocks(&faces, [50, 80, 90], 20)
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(slant_gap(80, 20), 120);
        let east = cells
            .iter()
            .find(|c| c.cut[3] > 0)
            .expect("eastern trapezoid");
        // South edge from 200 + 80 + 120, north edge 440 farther east.
        assert_eq!(
            (
                east.rect.x_dm,
                east.rect.y_dm,
                east.rect.w_dm,
                east.rect.h_dm
            ),
            (400, 80, 1520, 440)
        );
        assert_eq!(east.cut, [0, 0, 0, 440]);
        assert!(east.sides[3].is_none() && east.diagonals[3].is_some());
        let west = cells
            .iter()
            .find(|c| c.cut[1] > 0)
            .expect("western trapezoid");
        // West of it the land is 8 m wide along the southern street
        // and reaches 44 m farther east along the northern one.
        assert_eq!(
            (
                west.rect.x_dm,
                west.rect.y_dm,
                west.rect.w_dm,
                west.rect.h_dm
            ),
            (80, 80, 520, 440)
        );
        assert_eq!(west.cut, [0, 440, 0, 0]);
    }

    /// A part: x, y, width, depth and which sides have a street.
    type Part = (i32, i32, i32, i32, [bool; 4]);

    fn parts_of(lines: &[Line], shaping: &Shaping) -> Vec<Vec<Part>> {
        let g = build(lines, (1000, 600), 4000, 160, (40, 320), |_| true);
        let faces = g.faces();
        let mut all: Vec<_> = g
            .cell_parts(&faces, [50, 80, 90], 20, shaping)
            .into_iter()
            .filter(|p| !p.is_empty())
            .map(|parts| {
                let mut v: Vec<_> = parts
                    .iter()
                    .map(|c| {
                        let r = c.rect;
                        (r.x_dm, r.y_dm, r.w_dm, r.h_dm, c.sides.map(|s| s.is_some()))
                    })
                    .collect();
                v.sort();
                v
            })
            .collect();
        all.sort();
        all
    }

    /// A street with a bend leaves a block in the shape of an L: its
    /// land comes as rectangles whose sides are a street all along or
    /// not at all.
    #[test]
    fn a_block_around_a_bend_comes_in_rectangles() {
        let line = |pts: &[P], class| Line {
            pts: pts.to_vec(),
            class,
            market: false,
        };
        use RoadClass::Street;
        let lines = [
            line(&[(0, 0), (2000, 0)], Street),
            line(&[(0, 1200), (2000, 1200)], Street),
            line(&[(0, 0), (0, 1200)], Street),
            line(&[(2000, 0), (2000, 1200)], Street),
            // From the west to the middle, then south.
            line(&[(0, 600), (1000, 600)], Street),
            line(&[(1000, 600), (1000, 0)], Street),
        ];
        let shaping = Shaping {
            part_min: 160,
            ..Shaping::default()
        };
        let blocks = parts_of(&lines, &shaping);
        assert_eq!(
            blocks,
            vec![
                // The plain block in the bend.
                vec![(80, 80, 840, 440, [true; 4])],
                // The L around it: north of the street, north of the
                // other arm, and the arm east of the street.
                vec![
                    (80, 680, 1000, 440, [true, false, true, true]),
                    (1080, 80, 840, 600, [true, true, false, true]),
                    (1080, 680, 840, 440, [false, true, true, false]),
                ],
            ]
        );
    }

    /// A lane that ends blind in a block has a square to turn in and
    /// verges as wide; the land around it faces the lane.
    #[test]
    fn a_block_around_a_cul_de_sac_comes_in_rectangles() {
        let line = |pts: &[P], class| Line {
            pts: pts.to_vec(),
            class,
            market: false,
        };
        use RoadClass::{Lane, Street};
        let lines = [
            line(&[(0, 0), (1200, 0)], Street),
            line(&[(0, 1600), (1200, 1600)], Street),
            line(&[(0, 0), (0, 1600)], Street),
            line(&[(1200, 0), (1200, 1600)], Street),
            line(&[(610, 0), (610, 1010)], Lane),
        ];
        let shaping = Shaping {
            part_min: 160,
            court: 90,
            ..Shaping::default()
        };
        let blocks = parts_of(&lines, &shaping);
        assert_eq!(
            blocks,
            vec![vec![
                // West of the lane, beyond its end three parts, east.
                (80, 80, 440, 1020, [true, true, false, true]),
                (80, 1100, 440, 420, [false, false, true, true]),
                (520, 1100, 180, 420, [true, false, true, false]),
                (700, 80, 420, 1020, [true, true, false, true]),
                (700, 1100, 420, 420, [false, true, true, false]),
            ]]
        );
    }

    /// A block that touches a square with one corner loses that corner.
    #[test]
    fn a_block_at_the_corner_of_a_square_is_cut() {
        let line = |pts: &[P], class| Line {
            pts: pts.to_vec(),
            class,
            market: false,
        };
        use RoadClass::Street;
        let lines = [
            line(&[(0, 0), (1000, 0)], Street),
            line(&[(0, 800), (1000, 800)], Street),
            line(&[(0, 0), (0, 800)], Street),
            line(&[(1000, 0), (1000, 800)], Street),
        ];
        let g = build(&lines, (500, 400), 3000, 160, (40, 320), |_| false);
        let faces = g.faces();
        let shaping = Shaping {
            part_min: 160,
            chamfer: 60,
            chamfer_at: vec![(1000, 800)],
            ..Shaping::default()
        };
        let parts: Vec<CellBlock> = g
            .cell_parts(&faces, [50, 80, 90], 20, &shaping)
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(parts.len(), 1);
        assert_eq!(parts[0].cut, [0, 0, 60, 0]);
        assert!(parts[0].diagonals.iter().all(Option::is_none));
    }
}
