//! Planar street graph of a town: lines cut where they cross, junctions
//! merged, dead ends removed, and the faces between the streets found.

use super::RoadClass;
use super::geom::{Grid, P, area2, crossing, dist2, length, simplify};
use super::net::Line;
use std::collections::BTreeMap;

pub struct Edge {
    pub a: u32,
    pub b: u32,
    /// From node a to node b, both included.
    pub shape: Vec<P>,
    pub class: RoadClass,
    pub market: bool,
}

pub struct Graph {
    pub nodes: Vec<P>,
    pub edges: Vec<Edge>,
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

pub fn build(lines: &[Line], centre: P, half: i64, merge: i64) -> Graph {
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

    // Dead ends go, except main roads leading out of town.
    loop {
        let mut degree = vec![0u32; nodes.len()];
        for e in &edges {
            degree[e.a as usize] += 1;
            degree[e.b as usize] += 1;
        }
        let before = edges.len();
        edges.retain(|e| {
            let dead = degree[e.a as usize] == 1 || degree[e.b as usize] == 1;
            !dead || (e.class == RoadClass::Main && length(&e.shape) >= MAIN_STUB_DM)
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
    Graph { nodes: kept, edges }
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
}
