//! The check of a shell: a pure function, it changes nothing.

use crate::geom::{Rect, add};
use crate::shell::{Floor, Place};
use crate::{Kit, Problem, ProblemCode, Pt, PtDm, RoomId, Shell};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// A part (machine, desk, belt) with its footprint in whole metres.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartPlacement {
    pub name: String,
    pub floor: u8,
    pub rect: Rect,
}

/// A place where a person works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spot {
    pub floor: u8,
    pub at: PtDm,
}

/// Stairs or a lift: joins the places at `at` on the floors `from..=to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub at: PtDm,
    pub from: u8,
    pub to: u8,
}

/// An outdoor area on the ground: yard, parking, drive.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Yard {
    pub kind: String,
    pub rect: Rect,
    pub drivable: bool,
}

/// What the game knows beyond the shell.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckInput {
    #[serde(default)]
    pub parts: Vec<PartPlacement>,
    #[serde(default)]
    pub spots: Vec<Spot>,
    #[serde(default)]
    pub links: Vec<Link>,
    #[serde(default)]
    pub yards: Vec<Yard>,
    /// Raster points where the site meets the road.
    #[serde(default)]
    pub access: Vec<Pt>,
}

type Node = (u8, Place);

impl Shell {
    /// All problems, sorted by floor, code and id.
    pub fn check(&self, kit: &Kit, input: &CheckInput) -> Vec<Problem> {
        let mut out = Vec::new();
        self.check_rooms(kit, input, &mut out);
        self.check_gates(kit, input, &mut out);
        self.check_spots(kit, input, &mut out);
        for (f, fl) in self.floors.iter().enumerate() {
            for (i, &m) in fl.topo.masks.iter().enumerate() {
                if m.count_ones() == 1 {
                    let mut p = Problem::new(f as u8, ProblemCode::WallOpenEnd);
                    p.at = Some((fl.topo.verts[i].0 * 10, fl.topo.verts[i].1 * 10));
                    out.push(p);
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// Walls that lie (partly) outside another site, e.g. a template on a
    /// smaller plot. Changes nothing.
    pub fn fit_problems(&self, site: &[Rect]) -> Vec<Problem> {
        let mut out = Vec::new();
        for f in 0..self.floors.len() as u8 {
            for w in self.walls(f) {
                if let Ok((d, n)) = Shell::direction(w.a, w.b)
                    && !self.path_in_site(site, w.a, d, n)
                {
                    let mut p = Problem::new(f, ProblemCode::WallOutsideSite);
                    p.wall = Some((w.a, w.b));
                    out.push(p);
                }
            }
        }
        out.sort();
        out
    }

    fn check_rooms(&self, kit: &Kit, input: &CheckInput, out: &mut Vec<Problem>) {
        for (f, fl) in self.floors.iter().enumerate() {
            let mut with_door: BTreeSet<RoomId> = BTreeSet::new();
            for o in self.openings.values().filter(|o| o.floor as usize == f) {
                if !kit.opening(&o.kind).is_some_and(|k| k.walkable) {
                    continue;
                }
                if let Some(k) = o.steps().next() {
                    let (l, r) = fl.sides(k);
                    for p in [l, r] {
                        if let Place::Room(id) = p {
                            with_door.insert(id);
                        }
                    }
                }
            }
            // Stairs and lifts lead into a room like a door.
            for l in input.links.iter().filter(|l| (l.from..=l.to).contains(&(f as u8))) {
                if let Place::Room(id) = fl.place(10, (l.at.0 as i64, l.at.1 as i64)) {
                    with_door.insert(id);
                }
            }
            for r in &fl.rooms {
                if !with_door.contains(&r.id) {
                    let mut p = Problem::new(f as u8, ProblemCode::RoomWithoutDoor);
                    p.room = Some(r.id);
                    out.push(p);
                }
                let min = r.kind.as_deref().and_then(|k| kit.room(k)).map_or(0, |k| k.min_area_m2);
                if (r.area_half_m2) < min as u64 * 2 {
                    let mut p = Problem::new(f as u8, ProblemCode::RoomTooSmall);
                    p.room = Some(r.id);
                    out.push(p);
                }
            }
        }
        for (i, part) in input.parts.iter().enumerate() {
            let Some(fl) = self.floors.get(part.floor as usize) else {
                continue;
            };
            let problem = |code, room| {
                let mut p = Problem::new(part.floor, code);
                p.index = Some(i as u32);
                p.room = room;
                p
            };
            if crosses_wall(fl, part.rect) {
                out.push(problem(ProblemCode::PartAcrossWall, None));
                continue;
            }
            let r = part.rect;
            let c = (2 * r.x as i64 + r.w as i64, 2 * r.y as i64 + r.h as i64);
            let Place::Room(id) = fl.place(2, c) else {
                continue;
            };
            let Some(room) = fl.rooms.iter().find(|x| x.id == id) else {
                continue;
            };
            match room.kind.as_deref().and_then(|k| kit.room(k)) {
                None => {
                    let mut p = Problem::new(part.floor, ProblemCode::RoomWithoutKind);
                    p.room = Some(id);
                    out.push(p);
                }
                Some(k) if !k.allowed_parts.iter().any(|a| *a == part.name) => {
                    out.push(problem(ProblemCode::PartInUnsuitableRoom, Some(id)));
                }
                Some(_) => {}
            }
        }
    }

    fn check_gates(&self, kit: &Kit, input: &CheckInput, out: &mut Vec<Problem>) {
        let mut drive: BTreeSet<Pt> = BTreeSet::new();
        for y in input.yards.iter().filter(|y| y.drivable) {
            let r = clip(y.rect, &self.site);
            drive.extend(r.cells());
        }
        let access: BTreeSet<Pt> = input.access.iter().copied().collect();
        for o in self.openings.values() {
            let Some(kind) = kit.opening(&o.kind).filter(|k| k.needs_dock) else {
                continue;
            };
            let mut problem = |code| {
                let mut p = Problem::new(o.floor, code);
                p.opening = Some(o.id);
                out.push(p);
            };
            let Some(fl) = self.floors.get(o.floor as usize) else {
                continue;
            };
            let Some(k) = o.steps().next() else {
                continue;
            };
            let (left, right) = fl.sides(k);
            if o.floor != 0 || (left != Place::Outside && right != Place::Outside) {
                problem(ProblemCode::GateNotOutside);
                continue;
            }
            // The dock lies on the outside: left of an east step is north,
            // left of a north step is west.
            let depth = kind.dock_depth_m as i32;
            let w = o.width_m() as i32;
            let outside_left = left == Place::Outside;
            let dock = match (o.dir(), outside_left) {
                (0, true) => Rect::new(o.a.0, o.a.1, w, depth),
                (0, false) => Rect::new(o.a.0, o.a.1 - depth, w, depth),
                (_, true) => Rect::new(o.a.0 - depth, o.a.1, depth, w),
                (_, false) => Rect::new(o.a.0, o.a.1, depth, w),
            };
            let cells: Vec<Pt> = dock.cells().collect();
            if cells.is_empty() || !cells.iter().all(|c| drive.contains(c)) {
                problem(ProblemCode::GateWithoutDock);
                continue;
            }
            if !reaches(&drive, &cells, &access) {
                problem(ProblemCode::GateWithoutAccess);
            }
        }
    }

    fn check_spots(&self, kit: &Kit, input: &CheckInput, out: &mut Vec<Problem>) {
        if input.spots.is_empty() {
            return;
        }
        // Places joined by doors and by stairs and lifts.
        let mut edges: BTreeMap<Node, BTreeSet<Node>> = BTreeMap::new();
        let mut join = |a: Node, b: Node| {
            edges.entry(a).or_default().insert(b);
            edges.entry(b).or_default().insert(a);
        };
        for f in 0..self.floors.len() as u8 {
            for c in self.connections(kit, f) {
                if kit.opening(&self.openings[&c.opening].kind).is_some_and(|k| k.walkable) {
                    join((f, c.a), (f, c.b));
                }
            }
        }
        for l in &input.links {
            let nodes: Vec<Node> = (l.from..=l.to.min(self.floor_count().saturating_sub(1)))
                .map(|f| (f, self.place_at(f, l.at)))
                .filter(|(f, p)| matches!(p, Place::Room(_)) || (*f == 0 && *p == Place::Outside))
                .collect();
            for w in nodes.windows(2) {
                join(w[0], w[1]);
            }
        }
        let start: Node = (0, Place::Outside);
        let mut reached: BTreeSet<Node> = BTreeSet::from([start]);
        let mut queue = VecDeque::from([start]);
        while let Some(n) = queue.pop_front() {
            for &m in edges.get(&n).into_iter().flatten() {
                if reached.insert(m) {
                    queue.push_back(m);
                }
            }
        }
        for (i, s) in input.spots.iter().enumerate() {
            let mut problem = |code| {
                let mut p = Problem::new(s.floor, code);
                p.index = Some(i as u32);
                p.at = Some(s.at);
                out.push(p);
            };
            let on_site = self
                .site
                .iter()
                .any(|r| r.contains_scaled((s.at.0 as i64, s.at.1 as i64), 10));
            if !on_site {
                problem(ProblemCode::SpotOutsideSite);
                continue;
            }
            match self.place_at(s.floor, s.at) {
                Place::Wall => problem(ProblemCode::SpotOnWall),
                p if !reached.contains(&(s.floor, p)) => problem(ProblemCode::SpotUnreachable),
                _ => {}
            }
        }
    }
}

/// Does a wall run through the inside of the rectangle?
fn crosses_wall(fl: &Floor, r: Rect) -> bool {
    let (x0, y0, x1, y1) = (r.x as i64 * 2, r.y as i64 * 2, (r.x + r.w) as i64 * 2, (r.y + r.h) as i64 * 2);
    let lo = ((r.x - 1, r.y - 1), 0u8);
    fl.steps.range(lo..).take_while(|((p, _), _)| p.0 <= r.x + r.w + 1).any(|(&(p, d), _)| {
        let q = add(p, d);
        let m = (p.0 as i64 + q.0 as i64, p.1 as i64 + q.1 as i64);
        m.0 > x0 && m.0 < x1 && m.1 > y0 && m.1 < y1
    })
}

fn clip(r: Rect, site: &[Rect]) -> Rect {
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for s in site {
        x0 = x0.min(s.x);
        y0 = y0.min(s.y);
        x1 = x1.max(s.x + s.w);
        y1 = y1.max(s.y + s.h);
    }
    let (a0, b0) = (r.x.max(x0), r.y.max(y0));
    let (a1, b1) = ((r.x + r.w).min(x1), (r.y + r.h).min(y1));
    Rect::new(a0, b0, (a1 - a0).max(0), (b1 - b0).max(0))
}

/// Can a vehicle drive from the dock over drivable cells to a road access?
fn reaches(drive: &BTreeSet<Pt>, from: &[Pt], access: &BTreeSet<Pt>) -> bool {
    let touches = |c: Pt| {
        [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .any(|d| access.contains(&(c.0 + d.0, c.1 + d.1)))
    };
    let mut seen: BTreeSet<Pt> = from.iter().copied().collect();
    let mut queue: VecDeque<Pt> = from.iter().copied().collect();
    while let Some(c) = queue.pop_front() {
        if touches(c) {
            return true;
        }
        for n in [(c.0 + 1, c.1), (c.0 - 1, c.1), (c.0, c.1 + 1), (c.0, c.1 - 1)] {
            if drive.contains(&n) && seen.insert(n) {
                queue.push_back(n);
            }
        }
    }
    false
}

