//! Parts on the building grid: machines, desks, shelves and belts on 1 m
//! cells, stacked in levels inside a floor.
//!
//! A part has a footprint (width × depth in cells, before turning) and a
//! height in levels. It stands at a cell (its south-west corner after
//! turning) on one floor and one level. Two parts never share a cell on the
//! same floor and level. The game gives sizes; this crate only keeps the
//! board. Whether a part suits its room is a finding of [`Shell::check`]
//! (via [`Parts::placements`]), not a refusal, so the player can build in
//! any order.

use crate::geom::Rect;
use crate::{CheckInput, Kit, PartPlacement, Pt, Shell};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Part identity on one board, never given out twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PartId(pub u32);

/// What a part needs, given by the game's catalog.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartSize {
    /// Footprint in cells before turning: width (east), depth (north).
    pub w: u16,
    pub d: u16,
    /// Height in levels, at least 1.
    pub levels: u8,
}

/// Where a part stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Cell {
    pub floor: u8,
    pub level: u8,
    pub at: Pt,
}

/// One placed part.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub id: PartId,
    pub kind: String,
    pub cell: Cell,
    /// Quarter turns counter-clockwise, 0..=3.
    pub turns: u8,
    pub size: PartSize,
}

impl Part {
    /// Footprint after turning, in whole metres.
    pub fn rect(&self) -> Rect {
        footprint(self.cell.at, self.size, self.turns)
    }

    /// The cells of its footprint.
    pub fn rect_cells(&self) -> impl Iterator<Item = Pt> {
        let r = self.rect();
        (r.y..r.y + r.h).flat_map(move |y| (r.x..r.x + r.w).map(move |x| (x, y)))
    }

    /// The levels this part fills.
    pub fn level_span(&self) -> std::ops::Range<u8> {
        self.cell.level..self.cell.level.saturating_add(self.size.levels.max(1))
    }
}

fn footprint(at: Pt, size: PartSize, turns: u8) -> Rect {
    let (w, d) = if turns.is_multiple_of(2) { (size.w, size.d) } else { (size.d, size.w) };
    Rect::new(at.0, at.1, w as i32, d as i32)
}

/// Why a change of parts was refused. A refused change changes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PartReject {
    /// Some cell lies outside the site.
    Outside,
    /// The floor does not exist.
    NoFloor,
    /// The part reaches above the levels of its floor.
    Level,
    /// Another part fills a cell on the same floor and level.
    Overlap,
    /// No part with this id.
    NotFound,
    /// Width, depth or height of zero.
    BadSize,
    /// Turns beyond 3.
    BadTurn,
}

impl PartReject {
    pub fn as_str(self) -> &'static str {
        match self {
            PartReject::Outside => "outside",
            PartReject::NoFloor => "no_floor",
            PartReject::Level => "level",
            PartReject::Overlap => "overlap",
            PartReject::NotFound => "not_found",
            PartReject::BadSize => "bad_size",
            PartReject::BadTurn => "bad_turn",
        }
    }
}

/// The board of one shell. Stored as [`PartsData`]; the cell index is rebuilt on load.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "PartsData", try_from = "PartsData")]
pub struct Parts {
    parts: BTreeMap<PartId, Part>,
    next: u32,
    /// Who fills a cell: (floor, level, cell) → part.
    cells: BTreeMap<(u8, u8, Pt), PartId>,
}

/// Parts for exchange (save games, blueprints).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartsData {
    #[serde(default)]
    pub parts: Vec<Part>,
    /// Next id; at least one above the highest part.
    #[serde(default)]
    pub next: u32,
}

impl From<Parts> for PartsData {
    fn from(b: Parts) -> Self {
        PartsData { parts: b.parts.into_values().collect(), next: b.next }
    }
}

impl TryFrom<PartsData> for Parts {
    type Error = &'static str;
    fn try_from(d: PartsData) -> Result<Self, Self::Error> {
        let mut b = Parts::from_parts(d.parts).map_err(|e| e.as_str())?;
        b.next = b.next.max(d.next);
        Ok(b)
    }
}

type R<T> = Result<T, PartReject>;

impl Parts {
    pub fn new() -> Self {
        Parts::default()
    }

    /// Board from stored parts; ids stay. Fails on overlapping parts.
    pub fn from_parts(parts: Vec<Part>) -> R<Parts> {
        let mut b = Parts::new();
        for p in parts {
            if b.parts.contains_key(&p.id) || b.blocked(&p, None) {
                return Err(PartReject::Overlap);
            }
            b.next = b.next.max(p.id.0 + 1);
            b.fill(&p);
            b.parts.insert(p.id, p);
        }
        Ok(b)
    }

    pub fn iter(&self) -> impl Iterator<Item = &Part> {
        self.parts.values()
    }

    pub fn get(&self, id: PartId) -> Option<&Part> {
        self.parts.get(&id)
    }

    pub fn len(&self) -> usize {
        self.parts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// The part on a cell, if any.
    pub fn at(&self, floor: u8, level: u8, at: Pt) -> Option<PartId> {
        self.cells.get(&(floor, level, at)).copied()
    }

    /// Next id that [`Parts::place`] gives out.
    pub fn next_id(&self) -> PartId {
        PartId(self.next)
    }

    /// Would this part fit? Same rules as [`Parts::place`], changes nothing.
    pub fn fits(&self, shell: &Shell, kit: &Kit, kind: &str, cell: Cell, turns: u8, size: PartSize) -> R<()> {
        let p = Part { id: PartId(u32::MAX), kind: kind.to_string(), cell, turns, size };
        self.allowed(shell, kit, &p, None)
    }

    pub fn place(&mut self, shell: &Shell, kit: &Kit, kind: &str, cell: Cell, turns: u8, size: PartSize) -> R<PartId> {
        let id = PartId(self.next);
        let p = Part { id, kind: kind.to_string(), cell, turns, size };
        self.allowed(shell, kit, &p, None)?;
        self.next += 1;
        self.fill(&p);
        self.parts.insert(id, p);
        Ok(id)
    }

    pub fn remove(&mut self, id: PartId) -> R<Part> {
        let p = self.parts.remove(&id).ok_or(PartReject::NotFound)?;
        self.clear(&p);
        Ok(p)
    }

    /// Turns a part a quarter counter-clockwise about its anchor cell.
    pub fn rotate(&mut self, shell: &Shell, kit: &Kit, id: PartId) -> R<()> {
        let mut p = self.parts.get(&id).ok_or(PartReject::NotFound)?.clone();
        p.turns = (p.turns + 1) % 4;
        self.replace(shell, kit, p)
    }

    pub fn move_to(&mut self, shell: &Shell, kit: &Kit, id: PartId, cell: Cell) -> R<()> {
        let mut p = self.parts.get(&id).ok_or(PartReject::NotFound)?.clone();
        p.cell = cell;
        self.replace(shell, kit, p)
    }

    /// Parts as the check of the shell takes them (one entry per level).
    pub fn placements(&self) -> Vec<PartPlacement> {
        self.parts
            .values()
            .map(|p| PartPlacement { name: p.kind.clone(), floor: p.cell.floor, rect: p.rect() })
            .collect()
    }

    /// Fills `input.parts` with this board.
    pub fn add_to(&self, input: &mut CheckInput) {
        input.parts.extend(self.placements());
    }

    /// Turns and shifts every part: quarter turns counter-clockwise about
    /// the origin, mirrored on the x axis first if asked, then moved.
    /// For blueprints; ids stay.
    pub fn transformed(&self, turns: u8, mirror: bool, shift: Pt) -> Parts {
        let parts = self
            .parts
            .values()
            .map(|p| {
                let r = p.rect();
                // Corners of the footprint, transformed; the new anchor is the south-west one.
                let corners = [(r.x, r.y), (r.x + r.w, r.y + r.h)];
                let t: Vec<Pt> = corners.iter().map(|&c| turn_pt(mirror_pt(c, mirror), turns)).collect();
                let at = (t[0].0.min(t[1].0) + shift.0, t[0].1.min(t[1].1) + shift.1);
                // A mirror flips the sense of rotation; the footprint stays the same shape.
                let base = if mirror { (4 - p.turns % 4) % 4 } else { p.turns };
                Part { cell: Cell { at, ..p.cell }, turns: (base + turns) % 4, ..p.clone() }
            })
            .collect();
        Parts::from_parts(parts).expect("a rigid motion keeps parts apart")
    }

    fn replace(&mut self, shell: &Shell, kit: &Kit, p: Part) -> R<()> {
        self.allowed(shell, kit, &p, Some(p.id))?;
        let old = self.parts.insert(p.id, p.clone()).expect("checked above");
        self.clear(&old);
        self.fill(&p);
        Ok(())
    }

    fn allowed(&self, shell: &Shell, kit: &Kit, p: &Part, ignore: Option<PartId>) -> R<()> {
        if p.size.w == 0 || p.size.d == 0 || p.size.levels == 0 {
            return Err(PartReject::BadSize);
        }
        if p.turns > 3 {
            return Err(PartReject::BadTurn);
        }
        let height = shell.floor_height_dm(p.cell.floor).ok_or(PartReject::NoFloor)?;
        let levels = kit.levels(height).len();
        if p.cell.level as usize + p.size.levels as usize > levels {
            return Err(PartReject::Level);
        }
        let site = shell.site();
        if !p.rect().cells().all(|c| site.iter().any(|s| s.cells_contain(c))) {
            return Err(PartReject::Outside);
        }
        if self.blocked(p, ignore) {
            return Err(PartReject::Overlap);
        }
        Ok(())
    }

    fn blocked(&self, p: &Part, ignore: Option<PartId>) -> bool {
        let r = p.rect();
        p.level_span().any(|l| {
            r.cells().any(|c| {
                self.cells.get(&(p.cell.floor, l, c)).is_some_and(|&o| Some(o) != ignore)
            })
        })
    }

    fn fill(&mut self, p: &Part) {
        let r = p.rect();
        for l in p.level_span() {
            for c in r.cells() {
                self.cells.insert((p.cell.floor, l, c), p.id);
            }
        }
    }

    fn clear(&mut self, p: &Part) {
        let r = p.rect();
        for l in p.level_span() {
            for c in r.cells() {
                self.cells.remove(&(p.cell.floor, l, c));
            }
        }
    }
}

fn mirror_pt(p: Pt, mirror: bool) -> Pt {
    if mirror { (-p.0, p.1) } else { p }
}

fn turn_pt(p: Pt, turns: u8) -> Pt {
    match turns % 4 {
        0 => p,
        1 => (-p.1, p.0),
        2 => (-p.0, -p.1),
        _ => (p.1, -p.0),
    }
}
