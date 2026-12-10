//! "Fit out a branch by itself" (`site.auto_fit`): counters and shelves in
//! one room, as many as its area asks for (`balance/build.ron`), with a
//! free waiting area by the door.
//!
//! Deterministic and simple: shelves stand at the back of the room (far
//! from the door), counters in front of them, each counter keeps the cell
//! towards the door free for customers, and the cells nearest the door
//! (share `waiting_permille` of the room) stay empty as waiting area.

use super::model::BuiltSite;
use buildkit::{Cell, Kit, PartId, PartSize, Place, Shell};
use content::ContentSet;
use content::chain::blueprints::AutoFit;
use protocol::GridPartId;
use std::collections::BTreeSet;

/// Why a room cannot be fitted out. Nothing is placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FitError {
    /// No room with this id on the site, or the site has none.
    NoRoom,
    /// The room's kind does not allow counters.
    RoomKind,
    /// No door into the room.
    NoDoor,
    /// Parts already stand in the room (decision 91).
    NotEmpty,
    /// Not even one counter with its access fits.
    TooSmall,
    /// The counter or shelf part is missing in the data.
    NoParts,
}

impl FitError {
    pub fn as_str(self) -> &'static str {
        match self {
            FitError::NoRoom => "no_room",
            FitError::RoomKind => "room_kind",
            FitError::NoDoor => "no_door",
            FitError::NotEmpty => "not_empty",
            FitError::TooSmall => "too_small",
            FitError::NoParts => "no_parts",
        }
    }
}

/// How many counters and shelves a room of this area gets: one per begun
/// `m2_per_counter` and `m2_per_shelf`, at least one of each.
pub fn counts(cfg: &AutoFit, area_m2: u32) -> (u32, u32) {
    let per = |m2: u32| area_m2.div_ceil(m2.max(1)).max(1);
    (per(cfg.m2_per_counter), per(cfg.m2_per_shelf))
}

/// The room to fit out: the given one, or the largest room of the ground
/// floor (the shop of a rented site).
pub fn pick_room(shell: &Shell, room: Option<buildkit::RoomId>) -> Option<buildkit::RoomId> {
    match room {
        Some(r) => shell.room(r).map(|r| r.id),
        None => shell.rooms_on(0).iter().max_by_key(|r| (r.area_half_m2, std::cmp::Reverse(r.id))).map(|r| r.id),
    }
}

/// Places counters and shelves in `room` of `site`. On error the site is
/// unchanged. Returns the parts placed.
pub fn fit(content: &ContentSet, kit: &Kit, site: &mut BuiltSite, room: buildkit::RoomId) -> Result<Vec<PartId>, FitError> {
    let cfg = &content.chain.build.balance.auto_fit;
    let part = |id: &str| {
        let gid = GridPartId::new(id).ok()?;
        let def = content.grid_parts.get(&gid)?;
        Some(PartSize {
            w: def.size_cells.0.min(u32::from(u16::MAX)) as u16,
            d: def.size_cells.1.min(u32::from(u16::MAX)) as u16,
            levels: def.levels.clamp(1, u32::from(u8::MAX)) as u8,
        })
    };
    let (Some(counter), Some(shelf)) = (part(&cfg.counter_part), part(&cfg.shelf_part)) else {
        return Err(FitError::NoParts);
    };
    let shell = site.shell(kit);
    let r = shell.room(room).ok_or(FitError::NoRoom)?.clone();
    let allowed = r.kind.as_deref().and_then(|k| kit.room(k)).is_some_and(|k| k.allowed_parts.contains(&cfg.counter_part));
    // A rented shop has no kind: its room is the counter room by contract (K-76).
    if !allowed && !(shell.locked() && r.kind.is_none()) {
        return Err(FitError::RoomKind);
    }
    let cells: Vec<(i32, i32)> = room_cells(&shell, &r);
    let in_room: BTreeSet<(i32, i32)> = cells.iter().copied().collect();
    if site.parts.iter().any(|p| p.cell.floor == r.floor && p.rect_cells().any(|c| in_room.contains(&c))) {
        return Err(FitError::NotEmpty);
    }
    let door = door_of(kit, &shell, &r).ok_or(FitError::NoDoor)?;
    // Cells by distance to the door: far ones for parts, near ones for waiting.
    let dist = |c: &(i32, i32)| {
        let (dx, dy) = (2 * c.0 + 1 - door.0, 2 * c.1 + 1 - door.1);
        i64::from(dx) * i64::from(dx) + i64::from(dy) * i64::from(dy)
    };
    let mut by_door = cells.clone();
    by_door.sort_by_key(|c| (dist(c), c.1, c.0));
    let waiting = (by_door.len() as u64 * u64::from(cfg.waiting_permille)).div_ceil(1000) as usize;
    let mut reserved: BTreeSet<(i32, i32)> = by_door.iter().take(waiting.max(1)).copied().collect();
    let mut far = by_door.clone();
    far.reverse();

    let area_m2 = (r.area_half_m2 / 2) as u32;
    let (n_counters, n_shelves) = counts(cfg, area_m2);
    let mut work = site.clone();
    let mut placed = Vec::new();
    let try_place = |work: &mut BuiltSite, reserved: &mut BTreeSet<(i32, i32)>, kind: &str, size: PartSize, access: bool| {
        for &at in &far {
            for turns in 0..2u8 {
                let fp = footprint(at, size, turns);
                if !fp.iter().all(|c| in_room.contains(c) && !reserved.contains(c)) {
                    continue;
                }
                // The cell before the part, towards the door, must stay free.
                let front: Vec<(i32, i32)> = if access { front_cells(&fp, door) } else { Vec::new() };
                if access && !front.iter().all(|c| in_room.contains(c) && !reserved.contains(c)) {
                    continue;
                }
                let cell = Cell { floor: r.floor, level: 0, at };
                if let Ok(id) = work.parts.place(&shell, kit, kind, cell, turns, size) {
                    reserved.extend(front);
                    return Some(id);
                }
            }
        }
        None
    };
    // Counters first, so a small shop gets its counter before its shelves.
    for _ in 0..n_counters {
        match try_place(&mut work, &mut reserved, &cfg.counter_part, counter, true) {
            Some(id) => placed.push(id),
            None => break,
        }
    }
    if placed.is_empty() {
        return Err(FitError::TooSmall);
    }
    for _ in 0..n_shelves {
        match try_place(&mut work, &mut reserved, &cfg.shelf_part, shelf, true) {
            Some(id) => placed.push(id),
            None => break,
        }
    }
    *site = work;
    Ok(placed)
}

/// Unit cells whose centre lies in the room.
fn room_cells(shell: &Shell, r: &buildkit::Room) -> Vec<(i32, i32)> {
    let xs = r.outline.iter().map(|p| p.0);
    let ys = r.outline.iter().map(|p| p.1);
    let (x0, x1) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(0));
    let (y0, y1) = (ys.clone().min().unwrap_or(0), ys.max().unwrap_or(0));
    let mut out = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            if shell.place_at(r.floor, (x * 10 + 5, y * 10 + 5)) == Place::Room(r.id) {
                out.push((x, y));
            }
        }
    }
    out
}

/// Middle of a walkable opening of the room, in half metres.
fn door_of(kit: &Kit, shell: &Shell, r: &buildkit::Room) -> Option<(i32, i32)> {
    let doors: BTreeSet<_> = shell
        .connections(kit, r.floor)
        .into_iter()
        .filter(|c| c.a == Place::Room(r.id) || c.b == Place::Room(r.id))
        .map(|c| c.opening)
        .collect();
    let o = shell.openings().filter(|o| doors.contains(&o.id)).min_by_key(|o| o.id)?;
    Some((o.a.0 + o.b.0, o.a.1 + o.b.1))
}

fn footprint(at: (i32, i32), size: PartSize, turns: u8) -> Vec<(i32, i32)> {
    let (w, d) = if turns.is_multiple_of(2) { (size.w, size.d) } else { (size.d, size.w) };
    (at.1..at.1 + i32::from(d)).flat_map(|y| (at.0..at.0 + i32::from(w)).map(move |x| (x, y))).collect()
}

/// The row of cells along the side of the footprint that faces the door.
fn front_cells(fp: &[(i32, i32)], door: (i32, i32)) -> Vec<(i32, i32)> {
    let x0 = fp.iter().map(|c| c.0).min().unwrap_or(0);
    let x1 = fp.iter().map(|c| c.0).max().unwrap_or(0);
    let y0 = fp.iter().map(|c| c.1).min().unwrap_or(0);
    let y1 = fp.iter().map(|c| c.1).max().unwrap_or(0);
    // Centre in half metres; step towards the door on the axis where it is farther.
    let (cx, cy) = (x0 + x1 + 1, y0 + y1 + 1);
    let (dx, dy) = (door.0 - cx, door.1 - cy);
    if dx.abs() >= dy.abs() {
        let x = if dx > 0 { x1 + 1 } else { x0 - 1 };
        (y0..=y1).map(|y| (x, y)).collect()
    } else {
        let y = if dy > 0 { y1 + 1 } else { y0 - 1 };
        (x0..=x1).map(|x| (x, y)).collect()
    }
}
