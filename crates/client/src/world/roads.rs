//! Streets of the city view, from the simulation's street network
//! (`city.streets`): nodes and segments in face decimetres, each segment of
//! a class (lane, street, main) with the width the game gives it. The view
//! draws the built segments, keeps ground cover off them and lets travellers
//! walk and drive along them (shortest way through the network). Display
//! only: nothing here feeds back into the game.

use super::terrain::HeightGrid;
use procgen::roads::RoadClass;
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

/// One street between two nodes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub a: usize,
    pub b: usize,
    pub class: RoadClass,
    /// Full width from house line to house line, metres (`width_dm`).
    pub width: f64,
    pub bridge: bool,
}

/// The built streets of one city, in face metres.
#[derive(Clone, Debug, Default)]
pub struct StreetNet {
    pub nodes: Vec<(f64, f64)>,
    pub segments: Vec<Segment>,
    /// Per node: (segment, other node).
    links: Vec<Vec<(usize, usize)>>,
    /// The market square: centre and the radius left free inside the
    /// streets around it.
    pub square: Option<((f64, f64), f64)>,
}

impl StreetNet {
    /// From the answer of `city.streets`; planned segments (`built: false`) are left out.
    pub fn from_query(v: &Value) -> Self {
        let dm = |x: &Value| x.as_f64().unwrap_or(0.0) / 10.0;
        let nodes: Vec<(f64, f64)> = v["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|n| (dm(&n[0]), dm(&n[1])))
            .collect();
        let segments = v["segments"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|s| s["built"].as_bool().unwrap_or(true))
            .filter_map(|s| {
                let key = s["class"].as_str()?;
                let class = RoadClass::ALL.into_iter().find(|c| c.key() == key)?;
                let (a, b) = (s["a"].as_u64()? as usize, s["b"].as_u64()? as usize);
                (a < nodes.len() && b < nodes.len() && a != b).then(|| Segment {
                    a,
                    b,
                    class,
                    width: dm(&v["width_dm"][key]),
                    bridge: s["bridge"].as_bool().unwrap_or(false),
                })
            })
            .collect();
        let mut net = Self::new(nodes, segments);
        let sq = &v["square"];
        if let Some(r) = sq["radius_dm"].as_f64() {
            let c = (dm(&sq["x_dm"]), dm(&sq["y_dm"]));
            let free = net
                .segments
                .iter()
                .map(|s| distance_to_segment(c, net.nodes[s.a], net.nodes[s.b]) - s.width / 2.0)
                .fold(r / 10.0, f64::min);
            net.square = (free > 2.0).then_some((c, free));
        }
        net
    }

    pub fn new(nodes: Vec<(f64, f64)>, segments: Vec<Segment>) -> Self {
        let mut links = vec![Vec::new(); nodes.len()];
        for (i, s) in segments.iter().enumerate() {
            links[s.a].push((i, s.b));
            links[s.b].push((i, s.a));
        }
        Self { nodes, segments, links, square: None }
    }

    /// Node with at least one street nearest to (x, y).
    pub fn nearest(&self, x: f64, y: f64) -> Option<usize> {
        (0..self.nodes.len())
            .filter(|&n| !self.links[n].is_empty())
            .min_by(|&a, &b| {
                let d = |n: usize| (self.nodes[n].0 - x).hypot(self.nodes[n].1 - y);
                d(a).total_cmp(&d(b))
            })
    }

    /// Way from one point to another: to the nearest street node, the
    /// shortest way through the network, out to the target.
    pub fn path(&self, from: (f64, f64), to: (f64, f64)) -> Vec<(f64, f64)> {
        let mut out = vec![from];
        if let (Some(a), Some(b)) = (self.nearest(from.0, from.1), self.nearest(to.0, to.1)) {
            out.extend(self.route(a, b).into_iter().map(|n| self.nodes[n]));
        }
        out.push(to);
        out.dedup();
        out
    }

    /// Nodes of the shortest route from `a` to `b` (Dijkstra), empty if none.
    pub fn route(&self, a: usize, b: usize) -> Vec<usize> {
        #[derive(PartialEq)]
        struct Item(f64, usize);
        impl Eq for Item {}
        impl Ord for Item {
            fn cmp(&self, o: &Self) -> Ordering {
                o.0.total_cmp(&self.0).then(o.1.cmp(&self.1))
            }
        }
        impl PartialOrd for Item {
            fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
                Some(self.cmp(o))
            }
        }
        let n = self.nodes.len();
        let (mut dist, mut prev) = (vec![f64::INFINITY; n], vec![usize::MAX; n]);
        let mut heap = BinaryHeap::new();
        dist[a] = 0.0;
        heap.push(Item(0.0, a));
        while let Some(Item(d, u)) = heap.pop() {
            if u == b {
                break;
            }
            if d > dist[u] {
                continue;
            }
            for &(_, v) in &self.links[u] {
                let nd = d + (self.nodes[u].0 - self.nodes[v].0).hypot(self.nodes[u].1 - self.nodes[v].1);
                if nd < dist[v] {
                    dist[v] = nd;
                    prev[v] = u;
                    heap.push(Item(nd, v));
                }
            }
        }
        if !dist[b].is_finite() {
            return Vec::new();
        }
        let mut route = vec![b];
        while let Some(&last) = route.last() {
            if last == a {
                break;
            }
            route.push(prev[last]);
        }
        route.reverse();
        route
    }

    /// The street between two neighbouring nodes.
    pub fn link(&self, a: usize, b: usize) -> Option<&Segment> {
        self.links.get(a)?.iter().find(|l| l.1 == b).map(|l| &self.segments[l.0])
    }

    /// Farthest a street reaches from (cx, cy), metres.
    pub fn reach(&self, cx: f64, cy: f64) -> f64 {
        self.segments
            .iter()
            .flat_map(|s| [s.a, s.b])
            .map(|n| (self.nodes[n].0 - cx).abs().max((self.nodes[n].1 - cy).abs()))
            .fold(0.0, f64::max)
    }
}

/// Terrain cells covered by street surface.
#[derive(Clone, Debug, Default)]
pub struct RoadCells {
    nx: usize,
    cells: Vec<bool>,
}

impl RoadCells {
    /// Every cell whose centre lies within half a street width (plus half a
    /// cell) of a street's centre line.
    pub fn build(grid: &HeightGrid, net: &StreetNet) -> Self {
        let (nx, ny) = (grid.cells_x(), grid.cells_y());
        let mut cells = vec![false; nx * ny];
        let step = grid.step as f64;
        for s in &net.segments {
            let (p, q) = (net.nodes[s.a], net.nodes[s.b]);
            let r = s.width / 2.0 + step / 2.0;
            let cell = |x: f64, o: i64, n: usize| (((x - o as f64) / step).floor().max(0.0) as usize).min(n);
            let (i0, i1) = (cell(p.0.min(q.0) - r, grid.x0, nx), cell(p.0.max(q.0) + r, grid.x0, nx) + 1);
            let (j0, j1) = (cell(p.1.min(q.1) - r, grid.y0, ny), cell(p.1.max(q.1) + r, grid.y0, ny) + 1);
            for j in j0..j1.min(ny) {
                for i in i0..i1.min(nx) {
                    let c = (grid.x0 as f64 + (i as f64 + 0.5) * step, grid.y0 as f64 + (j as f64 + 0.5) * step);
                    if distance_to_segment(c, p, q) <= r {
                        cells[j * nx + i] = true;
                    }
                }
            }
        }
        if let Some((c, r)) = net.square {
            for j in 0..ny {
                for i in 0..nx {
                    let p = (grid.x0 as f64 + (i as f64 + 0.5) * step, grid.y0 as f64 + (j as f64 + 0.5) * step);
                    if (p.0 - c.0).hypot(p.1 - c.1) < r {
                        cells[j * nx + i] = true;
                    }
                }
            }
        }
        Self { nx, cells }
    }

    pub fn contains(&self, i: usize, j: usize) -> bool {
        self.cells.get(j * self.nx + i).copied().unwrap_or(false)
    }

    pub fn contains_point(&self, grid: &HeightGrid, x: f64, y: f64) -> bool {
        grid.cell_of(x, y).is_some_and(|(i, j)| self.contains(i, j))
    }
}

type Point = (f64, f64);

/// The street space of every built street (house line to house line:
/// carriageway, parking and sidewalks) for quick point tests, in buckets of
/// `StreetSpace::CELL` metres.
#[derive(Clone, Debug, Default)]
pub struct StreetSpace {
    buckets: std::collections::HashMap<(i64, i64), Vec<usize>>,
    /// Centre line ends and half width.
    lines: Vec<(Point, Point, f64)>,
}

impl StreetSpace {
    const CELL: f64 = 32.0;

    pub fn new(net: &StreetNet) -> Self {
        let mut space = Self::default();
        let k = |v: f64| (v / Self::CELL).floor() as i64;
        for s in &net.segments {
            let (p, q, half) = (net.nodes[s.a], net.nodes[s.b], s.width / 2.0);
            let n = space.lines.len();
            space.lines.push((p, q, half));
            for i in k(p.0.min(q.0) - half)..=k(p.0.max(q.0) + half) {
                for j in k(p.1.min(q.1) - half)..=k(p.1.max(q.1) + half) {
                    space.buckets.entry((i, j)).or_default().push(n);
                }
            }
        }
        space
    }

    /// Whether (x, y) lies in a street's space, or closer than `margin` to it.
    pub fn contains(&self, x: f64, y: f64, margin: f64) -> bool {
        let k = |v: f64| (v / Self::CELL).floor() as i64;
        let (i0, i1, j0, j1) = (k(x - margin), k(x + margin), k(y - margin), k(y + margin));
        (i0..=i1).any(|i| {
            (j0..=j1).any(|j| {
                self.buckets
                    .get(&(i, j))
                    .into_iter()
                    .flatten()
                    .any(|&n| {
                        let (p, q, half) = self.lines[n];
                        distance_to_segment((x, y), p, q) < half + margin
                    })
            })
        })
    }
}

/// Distance from point `c` to the segment p-q.
pub fn distance_to_segment(c: (f64, f64), p: (f64, f64), q: (f64, f64)) -> f64 {
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    let l2 = dx * dx + dy * dy;
    let t = if l2 > 0.0 { (((c.0 - p.0) * dx + (c.1 - p.1) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
    (c.0 - p.0 - dx * t).hypot(c.1 - p.1 - dy * t)
}

/// Point at `fraction` (0..=1) of a polyline's length, with the direction of
/// the segment it lies on.
pub fn along(path: &[(f64, f64)], fraction: f64) -> ((f64, f64), (f64, f64)) {
    let len: f64 = path
        .windows(2)
        .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
        .sum();
    let Some(&first) = path.first() else {
        return ((0.0, 0.0), (0.0, 1.0));
    };
    if path.len() < 2 || len <= 0.0 {
        return (first, (0.0, 1.0));
    }
    let mut rest = fraction.clamp(0.0, 1.0) * len;
    for w in path.windows(2) {
        let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
        let seg = dx.hypot(dy);
        if seg <= 0.0 {
            continue;
        }
        if rest <= seg {
            let t = rest / seg;
            return ((w[0].0 + dx * t, w[0].1 + dy * t), (dx / seg, dy / seg));
        }
        rest -= seg;
    }
    let n = path.len();
    let (a, b) = (path[n - 2], path[n - 1]);
    let seg = (b.0 - a.0).hypot(b.1 - a.1).max(1e-9);
    (b, ((b.0 - a.0) / seg, (b.1 - a.1) / seg))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> StreetNet {
        StreetNet::from_query(&json!({
            "width_dm": {"lane": 60, "street": 90, "main": 140},
            "square": {"x_dm": 150, "y_dm": 150, "radius_dm": 220},
            "nodes": [[0, 0], [300, 0], [300, 300], [0, 300], [600, 0]],
            "segments": [
                {"a": 0, "b": 1, "class": "main", "bridge": false, "built": true},
                {"a": 1, "b": 2, "class": "street", "bridge": false, "built": true},
                {"a": 2, "b": 3, "class": "lane", "bridge": false, "built": true},
                {"a": 3, "b": 0, "class": "street", "bridge": false, "built": true},
                {"a": 1, "b": 4, "class": "street", "bridge": false, "built": false},
            ],
        }))
    }

    #[test]
    fn network_reads_metres_widths_and_skips_planned_streets() {
        let net = sample();
        assert_eq!(net.nodes[1], (30.0, 0.0));
        assert_eq!(net.segments.len(), 4);
        assert_eq!(net.segments[0].width, 14.0);
        assert_eq!(net.segments[2].class, RoadClass::Lane);
        assert!(net.links[4].is_empty());
        assert_eq!(net.nearest(59.0, 1.0), Some(1), "node 4 has no built street");
        // the square stays inside the streets around it: 15 m to every
        // centre line, minus half the 14 m main road
        let (c, r) = net.square.unwrap();
        assert_eq!(c, (15.0, 15.0));
        assert!((r - 8.0).abs() < 1e-9, "{r}");
    }

    #[test]
    fn street_space_holds_the_whole_width_and_nothing_beside_it() {
        let net = sample();
        let space = StreetSpace::new(&net);
        // main road 0-1 along y = 0, 14 m wide: 6.9 m off is inside, 7.1 m not
        assert!(space.contains(15.0, 6.9, 0.0));
        assert!(!space.contains(15.0, 7.1, 0.0));
        assert!(space.contains(15.0, 7.1, 0.5), "a trunk's margin reaches in");
        assert!(!space.contains(15.0, 15.0, 0.5), "the middle of the block is clear");
        // the planned street 1-4 is not built
        assert!(!space.contains(45.0, 0.0, 0.0));
    }

    #[test]
    fn paths_follow_the_shortest_route_and_end_at_the_target() {
        let net = sample();
        assert_eq!(net.route(0, 2), vec![0, 1, 2]);
        let p = net.path((2.0, -5.0), (28.0, 33.0));
        assert_eq!(p, vec![(2.0, -5.0), (0.0, 0.0), (30.0, 0.0), (30.0, 30.0), (28.0, 33.0)]);
    }

    #[test]
    fn distance_to_segment_clamps_to_the_ends() {
        assert_eq!(distance_to_segment((5.0, 3.0), (0.0, 0.0), (10.0, 0.0)), 3.0);
        assert_eq!(distance_to_segment((13.0, 4.0), (0.0, 0.0), (10.0, 0.0)), 5.0);
    }

    #[test]
    fn along_walks_the_polyline() {
        let path = [(0.0, 0.0), (10.0, 0.0), (10.0, 10.0)];
        let (p, d) = along(&path, 0.25);
        assert_eq!(p, (5.0, 0.0));
        assert_eq!(d, (1.0, 0.0));
        let (p, d) = along(&path, 0.75);
        assert_eq!(p, (10.0, 5.0));
        assert_eq!(d, (0.0, 1.0));
        assert_eq!(along(&path, 2.0).0, (10.0, 10.0));
    }
}
