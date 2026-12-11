//! The shell: floors with walls, rooms and openings, and every action on it.

use crate::geom::{self, Rect, SEED_SCALE, StepKey, add, step_key, step_len_mm, wall_dir};
use crate::topo::{self, Topo};
use crate::{Kit, OpeningId, Pt, PtDm, RejectCode, RoomId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// A room: a closed wall loop on one floor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub id: RoomId,
    pub floor: u8,
    pub kind: Option<String>,
    /// Corners counter-clockwise, starting at the lowest, then westmost.
    pub outline: Vec<Pt>,
    /// Outlines of free-standing wall groups inside (other rooms), clockwise.
    pub holes: Vec<Vec<Pt>>,
    /// Area to the wall axis, without the holes, in half square metres.
    pub area_half_m2: u64,
    /// Length of outline and holes in millimetres.
    pub perimeter_mm: u64,
    /// A point inside, in 1/64 m; keeps the room's identity in data.
    pub seed: (i64, i64),
}

/// A straight wall from node to node, of one kind.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Wall {
    pub floor: u8,
    pub a: Pt,
    pub b: Pt,
    pub kind: String,
    pub length_mm: u64,
}

/// An opening in a straight wall, from `a` to `b` (west to east or south
/// to north).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    pub id: OpeningId,
    pub kind: String,
    pub floor: u8,
    pub a: Pt,
    pub b: Pt,
}

impl Opening {
    pub(crate) fn dir(&self) -> u8 {
        if self.a.1 == self.b.1 { 0 } else { 2 }
    }

    pub(crate) fn width_m(&self) -> u32 {
        ((self.b.0 - self.a.0) + (self.b.1 - self.a.1)).unsigned_abs()
    }

    pub(crate) fn steps(&self) -> impl Iterator<Item = StepKey> + '_ {
        let d = self.dir();
        let mut p = self.a;
        (0..self.width_m()).map(move |_| {
            let k = (p, d);
            p = add(p, d);
            k
        })
    }

    /// Raster points strictly inside the opening.
    pub(crate) fn inner_points(&self) -> impl Iterator<Item = Pt> + '_ {
        let d = self.dir();
        let mut p = self.a;
        (1..self.width_m()).map(move |_| {
            p = add(p, d);
            p
        })
    }
}

/// Where a point lies on a floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Outside,
    Room(RoomId),
    /// Exactly on a wall.
    Wall,
}

/// Two places joined by a door or gate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Connection {
    pub a: Place,
    pub b: Place,
    pub opening: OpeningId,
}

/// What an action changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub rooms_added: Vec<RoomId>,
    pub rooms_removed: Vec<RoomId>,
    /// Rooms that kept their id but changed shape.
    pub rooms_changed: Vec<RoomId>,
    pub openings_removed: Vec<OpeningId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomTally {
    pub kind: Option<String>,
    pub area_half_m2: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallTally {
    pub floor: u8,
    pub kind: String,
    pub straight_m: u64,
    pub diagonal_steps: u64,
    pub length_mm: u64,
    /// Height of the floor these walls stand on.
    pub height_dm: u16,
    /// Wall face: real length times height, in cm² (1 mm × 1 dm). Wall
    /// costs follow it, so a tall hall pays for its tall walls.
    pub face_cm2: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningTally {
    pub kind: String,
    pub count: u32,
    pub width_m: u32,
}

/// Amounts for costs: area per room kind, wall length and face per floor and kind,
/// openings per kind. Spur K prices them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quantities {
    pub rooms: Vec<RoomTally>,
    pub walls: Vec<WallTally>,
    pub openings: Vec<OpeningTally>,
}

#[derive(Clone, Debug)]
pub(crate) struct Floor {
    pub height_dm: u16,
    /// Unit steps and their wall kind (index into `Shell::kinds`).
    pub steps: BTreeMap<StepKey, u16>,
    pub topo: Topo,
    /// Same order as `topo.rooms`.
    pub rooms: Vec<Room>,
}

impl Floor {
    fn new(height_dm: u16) -> Floor {
        Floor {
            height_dm,
            steps: BTreeMap::new(),
            topo: Topo::default(),
            rooms: Vec::new(),
        }
    }

    pub fn room_id(&self, local: Option<u32>) -> Place {
        match local {
            Some(i) => self.rooms.get(i as usize).map_or(Place::Outside, |r| Place::Room(r.id)),
            None => Place::Outside,
        }
    }

    /// Places on the left and the right of a stored step.
    pub fn sides(&self, (p, d): StepKey) -> (Place, Place) {
        (
            self.room_id(self.topo.left_of(p, d)),
            self.room_id(self.topo.left_of(add(p, d), d + 4)),
        )
    }

    /// A point in 1/`scale` m.
    pub fn place(&self, scale: i64, p: (i64, i64)) -> Place {
        if topo::on_wall(&self.steps, &self.topo, scale, p) {
            return Place::Wall;
        }
        for (g, r) in self.topo.rooms.iter().zip(&self.rooms) {
            if topo::room_contains(g, scale, p) {
                return Place::Room(r.id);
            }
        }
        Place::Outside
    }

    /// Does the floor's rooms area (edges included) hold the step?
    fn supports(&self, k: StepKey) -> bool {
        if self.steps.contains_key(&k) {
            let (l, r) = self.sides(k);
            return matches!(l, Place::Room(_)) || matches!(r, Place::Room(_));
        }
        let (p, d) = k;
        let q = add(p, d);
        matches!(
            self.place(2, (p.0 as i64 + q.0 as i64, p.1 as i64 + q.1 as i64)),
            Place::Room(_)
        )
    }
}

/// A building shell on a site.
#[derive(Clone, Debug)]
pub struct Shell {
    pub(crate) site: Vec<Rect>,
    pub(crate) locked: bool,
    pub(crate) max_floors: u8,
    kinds: Vec<String>,
    pub(crate) floors: Vec<Floor>,
    pub(crate) openings: BTreeMap<OpeningId, Opening>,
    pub(crate) next_room: u32,
    pub(crate) next_opening: u32,
}

type R<T> = Result<T, RejectCode>;

impl Shell {
    /// An empty shell with the ground floor at the default height.
    pub fn new(kit: &Kit, site: Vec<Rect>) -> Shell {
        Shell {
            site,
            locked: false,
            max_floors: kit.rules.max_floors,
            kinds: Vec::new(),
            floors: vec![Floor::new(kit.rules.default_floor_height_m as u16 * 10)],
            openings: BTreeMap::new(),
            next_room: 0,
            next_opening: 0,
        }
    }

    /// Fixes walls, openings and floors (a rented shop). Room kinds stay free.
    pub fn set_locked(&mut self, locked: bool) {
        self.locked = locked;
    }

    /// Lowers the floor limit of this shell (a rented shop: 1). Never above
    /// the rules, never below the floors there are.
    pub fn set_max_floors(&mut self, kit: &Kit, n: u8) {
        self.max_floors = n.min(kit.rules.max_floors).max(self.floors.len() as u8);
    }

    pub fn locked(&self) -> bool {
        self.locked
    }

    pub fn max_floors(&self) -> u8 {
        self.max_floors
    }

    pub fn site(&self) -> &[Rect] {
        &self.site
    }

    // ----- walls -----------------------------------------------------------

    /// Draws a wall. Points snap nowhere: they must be whole metres in one of
    /// eight directions. Parts on existing walls are kept; crossings make nodes.
    pub fn add_wall(&mut self, kit: &Kit, floor: u8, a: Pt, b: Pt, kind: &str) -> R<Change> {
        self.unlocked()?;
        let f = self.floor_index(floor)?;
        let (d, n) = Self::direction(a, b)?;
        if !kit.has_wall_kind(kind) {
            return Err(RejectCode::WallUnknownKind);
        }
        if !self.path_in_site(&self.site, a, d, n) {
            return Err(RejectCode::WallOutsideSite);
        }
        let path: Vec<StepKey> = path_steps(a, d, n).collect();
        let fl = &self.floors[f];
        if path.iter().all(|k| fl.steps.contains_key(k)) {
            return Err(RejectCode::WallDuplicate);
        }
        for &(p, sd) in &path {
            let crossing = match sd {
                1 => Some(((p.0 + 1, p.1), 3)),
                3 => Some(((p.0 - 1, p.1), 1)),
                _ => None,
            };
            if crossing.is_some_and(|c| fl.steps.contains_key(&c)) {
                return Err(RejectCode::WallCrossingOffGrid);
            }
        }
        if f > 0 && !path.iter().all(|&k| self.floors[f - 1].supports(k)) {
            return Err(RejectCode::WallUnsupported);
        }
        // New nodes inside an opening.
        let mut new_bits: BTreeMap<Pt, u8> = BTreeMap::new();
        for &(p, sd) in &path {
            *new_bits.entry(p).or_default() |= 1 << sd;
            *new_bits.entry(add(p, sd)).or_default() |= 1 << (sd + 4);
        }
        for o in self.openings.values().filter(|o| o.floor as usize == f) {
            let line = (1u8 << o.dir()) | (1 << (o.dir() + 4));
            for p in o.inner_points() {
                if let Some(bits) = new_bits.get(&p)
                    && (fl.topo.mask(p) | bits) != line
                {
                    return Err(RejectCode::WallThroughOpening);
                }
            }
        }
        let ki = self.kind_index(kind);
        let fl = &mut self.floors[f];
        for k in path {
            fl.steps.entry(k).or_insert(ki);
        }
        Ok(self.recompute(f))
    }

    /// Like [`Shell::add_wall`] with points in decimetres (as the planet
    /// grid gives them); points off the 1 m raster are refused.
    pub fn add_wall_dm(&mut self, kit: &Kit, floor: u8, a: PtDm, b: PtDm, kind: &str) -> R<Change> {
        let m = |p: PtDm| {
            if p.0 % 10 == 0 && p.1 % 10 == 0 {
                Ok((p.0 / 10, p.1 / 10))
            } else {
                Err(RejectCode::WallOffGrid)
            }
        };
        self.add_wall(kit, floor, m(a)?, m(b)?, kind)
    }

    /// Removes the walls from `a` to `b` (all of it must exist), with the
    /// openings in them.
    pub fn remove_wall(&mut self, floor: u8, a: Pt, b: Pt) -> R<Change> {
        self.unlocked()?;
        let f = self.floor_index(floor)?;
        let (d, n) = Self::direction(a, b).map_err(|_| RejectCode::WallNotFound)?;
        if !self.path_in_site(&self.site, a, d, n) {
            return Err(RejectCode::WallNotFound);
        }
        let path: BTreeSet<StepKey> = path_steps(a, d, n).collect();
        if !path.iter().all(|k| self.floors[f].steps.contains_key(k)) {
            return Err(RejectCode::WallNotFound);
        }
        let before = (self.floors[f].clone(), self.next_room);
        for k in &path {
            self.floors[f].steps.remove(k);
        }
        let mut change = self.recompute(f);
        if let Some(up) = self.floors.get(f + 1)
            && !up.steps.keys().all(|&k| self.floors[f].supports(k))
        {
            (self.floors[f], self.next_room) = before;
            return Err(RejectCode::WallSupportsFloorAbove);
        }
        let gone: Vec<OpeningId> = self
            .openings
            .values()
            .filter(|o| o.floor as usize == f && o.steps().any(|k| path.contains(&k)))
            .map(|o| o.id)
            .collect();
        for id in &gone {
            self.openings.remove(id);
        }
        change.openings_removed = gone;
        Ok(change)
    }

    /// The straight walls from node to node on a floor, sorted.
    pub fn walls(&self, floor: u8) -> Vec<Wall> {
        let Some(fl) = self.floors.get(floor as usize) else {
            return Vec::new();
        };
        let line_through = |p: Pt, d: u8, k: u16| {
            fl.topo.mask(p) == (1 << d) | (1 << (d + 4)) && fl.steps.get(&(p, d)) == Some(&k)
        };
        let mut seen: BTreeSet<StepKey> = BTreeSet::new();
        let mut out = Vec::new();
        for (&(p, d), &k) in &fl.steps {
            if seen.contains(&(p, d)) {
                continue;
            }
            let mut s = p;
            loop {
                let prev = add(s, d + 4);
                if fl.topo.mask(s) == (1 << d) | (1 << (d + 4)) && fl.steps.get(&(prev, d)) == Some(&k) {
                    s = prev;
                } else {
                    break;
                }
            }
            let mut e = s;
            let mut len = 0u64;
            loop {
                seen.insert((e, d));
                e = add(e, d);
                len += 1;
                if !line_through(e, d, k) {
                    break;
                }
            }
            out.push(Wall {
                floor,
                a: s,
                b: e,
                kind: self.kinds[k as usize].clone(),
                length_mm: len * step_len_mm(d),
            });
        }
        out.sort();
        out
    }

    /// The places on the left and the right of the wall from `a` to `b`
    /// (its first step); `None` if there is no such wall.
    pub fn wall_sides(&self, floor: u8, a: Pt, b: Pt) -> Option<(Place, Place)> {
        let fl = self.floors.get(floor as usize)?;
        let (d, _) = wall_dir(a, b)?;
        let k = step_key(a, d);
        fl.steps.contains_key(&k).then(|| {
            let (l, r) = fl.sides(k);
            if d < 4 { (l, r) } else { (r, l) }
        })
    }

    // ----- openings --------------------------------------------------------

    /// Sets an opening into the wall from `wall.0` to `wall.1`, `offset_m`
    /// metres from its first point.
    pub fn add_opening(
        &mut self,
        kit: &Kit,
        floor: u8,
        wall: (Pt, Pt),
        offset_m: u32,
        kind: &str,
    ) -> R<OpeningId> {
        self.unlocked()?;
        let id = OpeningId(self.next_opening);
        let o = self.opening_at(kit, floor, wall, offset_m, kind, id)?;
        self.openings.insert(id, o);
        self.next_opening += 1;
        Ok(id)
    }

    pub(crate) fn opening_at(
        &self,
        kit: &Kit,
        floor: u8,
        wall: (Pt, Pt),
        offset_m: u32,
        kind: &str,
        id: OpeningId,
    ) -> R<Opening> {
        let ok = kit.opening(kind).ok_or(RejectCode::OpeningUnknownKind)?;
        let f = self.floor_index(floor)?;
        let (d, n) = Self::direction(wall.0, wall.1).map_err(|_| RejectCode::WallNotFound)?;
        if !self.path_in_site(&self.site, wall.0, d, n) {
            return Err(RejectCode::WallNotFound);
        }
        let fl = &self.floors[f];
        if !path_steps(wall.0, d, n).all(|k| fl.steps.contains_key(&k)) {
            return Err(RejectCode::WallNotFound);
        }
        if d % 2 == 1 {
            return Err(RejectCode::OpeningOnDiagonal);
        }
        let width = ok.width_m as u32;
        if width == 0 || offset_m.saturating_add(width) > n {
            return Err(RejectCode::OpeningDoesNotFit);
        }
        let v = geom::DIRS[d as usize];
        let at = |k: u32| (wall.0.0 + v.0 * k as i32, wall.0.1 + v.1 * k as i32);
        let (p, q) = (at(offset_m), at(offset_m + width));
        let (a, b) = if (p.0, p.1) <= (q.0, q.1) { (p, q) } else { (q, p) };
        let o = Opening {
            id,
            kind: kind.to_string(),
            floor,
            a,
            b,
        };
        let line = (1u8 << o.dir()) | (1 << (o.dir() + 4));
        if o.inner_points().any(|p| fl.topo.mask(p) != line) {
            return Err(RejectCode::OpeningAcrossNode);
        }
        let mine: BTreeSet<StepKey> = o.steps().collect();
        if self
            .openings
            .values()
            .any(|x| x.floor == floor && x.steps().any(|k| mine.contains(&k)))
        {
            return Err(RejectCode::OpeningOverlap);
        }
        if f > 0
            && (ok.walkable || ok.drivable)
            && o.steps().any(|k| {
                let (l, r) = fl.sides(k);
                l == Place::Outside || r == Place::Outside
            })
        {
            return Err(RejectCode::OpeningAboveGround);
        }
        Ok(o)
    }

    pub fn remove_opening(&mut self, id: OpeningId) -> R<()> {
        self.unlocked()?;
        self.openings.remove(&id).map(|_| ()).ok_or(RejectCode::OpeningNotFound)
    }

    pub fn openings(&self) -> impl Iterator<Item = &Opening> {
        self.openings.values()
    }

    pub fn opening(&self, id: OpeningId) -> Option<&Opening> {
        self.openings.get(&id)
    }

    /// Doors and gates on a floor with the two places each joins.
    pub fn connections(&self, kit: &Kit, floor: u8) -> Vec<Connection> {
        let Some(fl) = self.floors.get(floor as usize) else {
            return Vec::new();
        };
        let mut out: Vec<Connection> = self
            .openings
            .values()
            .filter(|o| o.floor == floor)
            .filter(|o| kit.opening(&o.kind).is_some_and(|k| k.walkable || k.drivable))
            .filter_map(|o| {
                let (l, r) = fl.sides(o.steps().next()?);
                let (a, b) = if l <= r { (l, r) } else { (r, l) };
                Some(Connection { a, b, opening: o.id })
            })
            .collect();
        out.sort();
        out
    }

    // ----- rooms -----------------------------------------------------------

    pub fn rooms(&self) -> impl Iterator<Item = &Room> {
        self.floors.iter().flat_map(|f| f.rooms.iter())
    }

    pub fn rooms_on(&self, floor: u8) -> &[Room] {
        self.floors.get(floor as usize).map_or(&[], |f| &f.rooms)
    }

    pub fn room(&self, id: RoomId) -> Option<&Room> {
        self.rooms().find(|r| r.id == id)
    }

    pub fn set_room_kind(&mut self, kit: &Kit, id: RoomId, kind: Option<&str>) -> R<()> {
        if let Some(k) = kind
            && kit.room(k).is_none()
        {
            return Err(RejectCode::RoomUnknownKind);
        }
        let room = self
            .floors
            .iter_mut()
            .flat_map(|f| f.rooms.iter_mut())
            .find(|r| r.id == id)
            .ok_or(RejectCode::RoomNotFound)?;
        room.kind = kind.map(str::to_string);
        Ok(())
    }

    /// Where a point (decimetres) lies on a floor. A point exactly on a
    /// wall is [`Place::Wall`]; on a missing floor it is outside.
    pub fn place_at(&self, floor: u8, p: PtDm) -> Place {
        self.floors
            .get(floor as usize)
            .map_or(Place::Outside, |f| f.place(10, (p.0 as i64, p.1 as i64)))
    }

    /// Where a room seed (1/64 m, as in [`crate::RoomData`]) lies on a floor.
    pub fn place_at_seed(&self, floor: u8, seed: (i64, i64)) -> Place {
        self.floors
            .get(floor as usize)
            .map_or(Place::Outside, |f| f.place(crate::geom::SEED_SCALE, seed))
    }

    /// The outer outlines of the floor (for roof and facade): one polygon
    /// per free-standing group of rooms, counter-clockwise.
    pub fn outline(&self, floor: u8) -> Vec<Vec<Pt>> {
        self.floors.get(floor as usize).map_or(Vec::new(), |f| f.topo.outlines.clone())
    }

    // ----- floors ----------------------------------------------------------

    pub fn floor_count(&self) -> u8 {
        self.floors.len() as u8
    }

    pub fn floor_height_dm(&self, floor: u8) -> Option<u16> {
        self.floors.get(floor as usize).map(|f| f.height_dm)
    }

    /// Height of the floor's base above the ground floor's base.
    pub fn floor_base_dm(&self, floor: u8) -> Option<u32> {
        (floor as usize <= self.floors.len().saturating_sub(1)).then(|| {
            self.floors[..floor as usize].iter().map(|f| f.height_dm as u32).sum()
        })
    }

    pub fn total_height_dm(&self) -> u32 {
        self.floors.iter().map(|f| f.height_dm as u32).sum()
    }

    pub fn add_floor(&mut self, kit: &Kit) -> R<u8> {
        self.unlocked()?;
        if self.floors.len() >= self.max_floors as usize {
            return Err(RejectCode::FloorLimit);
        }
        let h = kit.rules.default_floor_height_m as u16 * 10;
        self.check_total(kit, self.total_height_dm() + h as u32)?;
        self.floors.push(Floor::new(h));
        Ok(self.floors.len() as u8 - 1)
    }

    /// Removes the top floor; it must be empty.
    pub fn remove_floor(&mut self, floor: u8) -> R<()> {
        self.unlocked()?;
        let f = self.floor_index(floor)?;
        if f == 0 {
            return Err(RejectCode::FloorIsGround);
        }
        if f + 1 != self.floors.len() {
            return Err(RejectCode::FloorNotTop);
        }
        if !self.floors[f].steps.is_empty() {
            return Err(RejectCode::FloorNotEmpty);
        }
        self.floors.pop();
        Ok(())
    }

    pub fn set_floor_height(&mut self, kit: &Kit, floor: u8, height_dm: u16) -> R<()> {
        self.unlocked()?;
        let f = self.floor_index(floor)?;
        Self::valid_height(kit, height_dm)?;
        let total = self.total_height_dm() - self.floors[f].height_dm as u32 + height_dm as u32;
        self.check_total(kit, total)?;
        self.floors[f].height_dm = height_dm;
        Ok(())
    }

    pub(crate) fn valid_height(kit: &Kit, height_dm: u16) -> R<()> {
        let r = &kit.rules;
        let (lo, hi) = (r.min_floor_height_m as u16 * 10, r.max_floor_height_m as u16 * 10);
        if height_dm < lo || height_dm > hi {
            return Err(RejectCode::FloorHeightOutOfRange);
        }
        if !(height_dm - lo).is_multiple_of((r.floor_height_step_m as u16 * 10).max(1)) {
            return Err(RejectCode::FloorHeightOffStep);
        }
        Ok(())
    }

    fn check_total(&self, kit: &Kit, total_dm: u32) -> R<()> {
        let max = kit.rules.max_total_height_m as u32 * 10;
        if max > 0 && total_dm > max {
            return Err(RejectCode::ShellTooTall);
        }
        Ok(())
    }

    // ----- amounts ---------------------------------------------------------

    pub fn quantities(&self) -> Quantities {
        let mut rooms: BTreeMap<Option<String>, u64> = BTreeMap::new();
        for r in self.rooms() {
            *rooms.entry(r.kind.clone()).or_default() += r.area_half_m2;
        }
        let mut walls: BTreeMap<(u8, &str), (u64, u64)> = BTreeMap::new();
        for (f, fl) in self.floors.iter().enumerate() {
            for (&(_, d), &k) in &fl.steps {
                let e = walls.entry((f as u8, self.kinds[k as usize].as_str())).or_default();
                if d % 2 == 1 { e.1 += 1 } else { e.0 += 1 }
            }
        }
        let mut openings: BTreeMap<&str, (u32, u32)> = BTreeMap::new();
        for o in self.openings.values() {
            let e = openings.entry(o.kind.as_str()).or_default();
            e.0 += 1;
            e.1 += o.width_m();
        }
        Quantities {
            rooms: rooms
                .into_iter()
                .map(|(kind, area_half_m2)| RoomTally { kind, area_half_m2 })
                .collect(),
            walls: walls
                .into_iter()
                .map(|((floor, kind), (s, dg))| {
                    let length_mm = s * 1000 + dg * geom::DIAGONAL_STEP_MM;
                    let height_dm = self.floors[floor as usize].height_dm;
                    WallTally {
                        floor,
                        kind: kind.to_string(),
                        straight_m: s,
                        diagonal_steps: dg,
                        length_mm,
                        height_dm,
                        face_cm2: length_mm * u64::from(height_dm),
                    }
                })
                .collect(),
            openings: openings
                .into_iter()
                .map(|(kind, (count, width_m))| OpeningTally {
                    kind: kind.to_string(),
                    count,
                    width_m,
                })
                .collect(),
        }
    }

    // ----- inner -----------------------------------------------------------

    fn unlocked(&self) -> R<()> {
        if self.locked { Err(RejectCode::ShellLocked) } else { Ok(()) }
    }

    pub(crate) fn floor_index(&self, floor: u8) -> R<usize> {
        if (floor as usize) < self.floors.len() {
            Ok(floor as usize)
        } else {
            Err(RejectCode::FloorNotFound)
        }
    }

    pub(crate) fn direction(a: Pt, b: Pt) -> R<(u8, u32)> {
        if a == b {
            return Err(RejectCode::WallZeroLength);
        }
        wall_dir(a, b).ok_or(RejectCode::WallBadAngle)
    }

    /// Every step of the path lies on the site (edges included).
    pub(crate) fn path_in_site(&self, site: &[Rect], a: Pt, d: u8, n: u32) -> bool {
        let v = geom::DIRS[d as usize];
        let b = (a.0 as i64 + v.0 as i64 * n as i64, a.1 as i64 + v.1 as i64 * n as i64);
        let inside = |p: (i64, i64)| site.iter().any(|r| r.contains_scaled(p, 1));
        if !inside((a.0 as i64, a.1 as i64)) || !inside(b) {
            return false;
        }
        path_steps(a, d, n).all(|(p, sd)| {
            let q = add(p, sd);
            site.iter()
                .any(|r| r.contains_scaled((p.0 as i64 + q.0 as i64, p.1 as i64 + q.1 as i64), 2))
        })
    }

    pub(crate) fn kind_index(&mut self, kind: &str) -> u16 {
        match self.kinds.iter().position(|k| k == kind) {
            Some(i) => i as u16,
            None => {
                self.kinds.push(kind.to_string());
                self.kinds.len() as u16 - 1
            }
        }
    }

    pub(crate) fn insert_steps_raw(&mut self, f: usize, a: Pt, d: u8, n: u32, kind: &str) {
        let ki = self.kind_index(kind);
        for k in path_steps(a, d, n) {
            self.floors[f].steps.entry(k).or_insert(ki);
        }
    }

    pub(crate) fn push_floor(&mut self, height_dm: u16) {
        self.floors.push(Floor::new(height_dm));
    }

    /// Finds the rooms again and keeps ids: a new room takes the id of the
    /// old room whose inner point it holds; of several, the one whose
    /// first corner comes first (lowest, then westmost).
    pub(crate) fn recompute(&mut self, f: usize) -> Change {
        let topo = Topo::build(&self.floors[f].steps);
        let old = std::mem::take(&mut self.floors[f].rooms);
        let mut used = vec![false; old.len()];
        let mut change = Change::default();
        let mut rooms = Vec::with_capacity(topo.rooms.len());
        for g in &topo.rooms {
            let pick = old
                .iter()
                .enumerate()
                .filter(|(i, o)| !used[*i] && topo::room_contains(g, SEED_SCALE, o.seed))
                .min_by_key(|(_, o)| (o.outline.first().map(|p| (p.1, p.0)), o.id))
                .map(|(i, _)| i);
            let (id, kind) = match pick {
                Some(i) => {
                    used[i] = true;
                    let o = &old[i];
                    if o.outline != g.outline || o.holes != g.holes {
                        change.rooms_changed.push(o.id);
                    }
                    (o.id, o.kind.clone())
                }
                None => {
                    let id = RoomId(self.next_room);
                    self.next_room += 1;
                    change.rooms_added.push(id);
                    (id, None)
                }
            };
            rooms.push(Room {
                id,
                floor: f as u8,
                kind,
                outline: g.outline.clone(),
                holes: g.holes.clone(),
                area_half_m2: g.area_half_m2,
                perimeter_mm: g.perimeter_mm,
                seed: g.seed,
            });
        }
        change.rooms_removed = old
            .iter()
            .zip(&used)
            .filter(|(_, u)| !**u)
            .map(|(o, _)| o.id)
            .collect();
        change.rooms_added.sort();
        change.rooms_removed.sort();
        change.rooms_changed.sort();
        let fl = &mut self.floors[f];
        fl.topo = topo;
        fl.rooms = rooms;
        change
    }
}

pub(crate) fn path_steps(a: Pt, d: u8, n: u32) -> impl Iterator<Item = StepKey> {
    let mut p = a;
    (0..n).map(move |_| {
        let k = step_key(p, d);
        p = add(p, d);
        k
    })
}
