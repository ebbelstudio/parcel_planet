//! Blueprints of whole sites: a site read out as an `engine/blueprint`
//! text (version 2, with hull, parts and yards) and a blueprint built onto
//! a site.
//!
//! Site blueprints count in whole metres (cell size [`CELL_M`]); the anchor
//! area covers the bounding box of the site's ground. Applying follows
//! decision 89: the hull is built whole or not at all (a room that would
//! stay open refuses the whole blueprint); parts and yards that do not fit
//! are left out, listed as conflicts and not paid.

use super::model::{BuiltSite, Ids, YardItem};
use blueprint::{Area, Blueprint, Item, RectM, YardItem as BpYard};
use buildkit::{Cell, Kit, PartSize, Place, Rect, RejectCode as Rc, Shell};
use content::ContentSet;
use protocol::{GridPartId, YardId, YardKindId};
use serde::{Deserialize, Serialize};

/// Cell size of site blueprints in metres.
pub const CELL_M: i32 = 1;

/// Sub-metre scale of room seeds in shell data (1/64 m).
const SEED_SCALE: i64 = 64;

/// The site as a blueprint named `name`; positions from the south-west
/// corner of the site's ground.
pub fn site_blueprint(site: &BuiltSite, name: &str) -> Blueprint {
    let (x0, y0, x1, y1) = bounds(&site.shell.site);
    let mut b = Blueprint::parcel(name, (x1 - x0).max(1) as u32, (y1 - y0).max(1) as u32, 1);
    let shift = |p: (i32, i32)| (p.0 - x0, p.1 - y0);
    b.items = site
        .parts
        .iter()
        .map(|p| Item {
            area: 0,
            kind: p.kind.clone(),
            at_m: shift(p.cell.at),
            size_m: (u32::from(p.size.w), u32::from(p.size.d)),
            rot: p.turns,
            mirror: false,
            path: Vec::new(),
            floor: p.cell.floor,
            level: p.cell.level,
        })
        .collect();
    b.yards = site
        .yards
        .values()
        .map(|y| BpYard {
            kind: y.kind.as_str().to_string(),
            rect: RectM { x: y.rect.x - x0, y: y.rect.y - y0, w: y.rect.w, h: y.rect.h },
        })
        .collect();
    let empty = site.shell.floors.iter().all(|f| f.walls.is_empty());
    b.shell = (!empty).then(|| site.shell.transformed(0, false, (-x0, -y0)));
    b.areas = vec![Area { id: 0, parent: None, band_cols: 1, at: (0, 0), size: b.areas[0].size }];
    b.check = b.checksum();
    b
}

fn bounds(rects: &[Rect]) -> (i32, i32, i32, i32) {
    let x0 = rects.iter().map(|r| r.x).min().unwrap_or(0);
    let y0 = rects.iter().map(|r| r.y).min().unwrap_or(0);
    let x1 = rects.iter().map(|r| r.x + r.w).max().unwrap_or(0);
    let y1 = rects.iter().map(|r| r.y + r.h).max().unwrap_or(0);
    (x0, y0, x1, y1)
}

/// Why a blueprint cannot be applied at all. Nothing is built.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "error")]
pub enum ApplyError {
    /// Version, areas or parts of the blueprint are inconsistent.
    Invalid,
    /// A wall, room, opening, part or yard kind the game does not know.
    UnknownKind { kind: String },
    /// The hull does not fit (decision 89): the first wall or room that fails.
    Hull { conflict: Conflict },
    /// A rented shop: its hull is fixed, a blueprint with a hull cannot go there.
    RentedHull,
}

/// One element of a blueprint that was left out, with where it lies in
/// site metres.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "element")]
pub enum Conflict {
    Wall { floor: u8, a: (i32, i32), b: (i32, i32), reason: String },
    Room { floor: u8, at_dm: (i32, i32) },
    Opening { floor: u8, a: (i32, i32), b: (i32, i32), reason: String },
    Part { item: u32, kind: String, at: (i32, i32), reason: String },
    Yard { yard: u32, kind: String, at: (i32, i32), reason: String },
}

/// Where and how a blueprint goes: anchor corner in site metres, quarter
/// turns counter-clockwise about the anchor, mirrored east–west first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pose {
    pub at: (i32, i32),
    pub turns: u8,
    pub mirror: bool,
}

/// What applying built.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Applied {
    pub parts: u32,
    pub yards: u32,
    pub skipped: Vec<Conflict>,
}

/// Builds `bp`, turned and mirrored about its anchor, with the anchor's
/// south-west corner at `at` (site metres) onto `site`. The site changes
/// only on success; on error it is as before.
pub fn apply(
    content: &ContentSet,
    kit: &Kit,
    site: &mut BuiltSite,
    ids: &mut Ids,
    bp: &Blueprint,
    pose: Pose,
) -> Result<Applied, ApplyError> {
    let Pose { at, turns, mirror } = pose;
    if !bp.problems(CELL_M).is_empty() {
        return Err(ApplyError::Invalid);
    }
    known_kinds(content, kit, bp)?;
    let bp = bp.turned(turns, mirror, CELL_M).ok_or(ApplyError::Invalid)?;
    let mut work = site.clone();
    let mut shell = work.shell(kit);
    if let Some(hull) = &bp.shell {
        if shell.locked() {
            return Err(ApplyError::RentedHull);
        }
        build_hull(kit, &mut shell, hull, at)?;
        work.store(&shell, ids);
    }
    let mut out = Applied::default();
    for (i, it) in bp.items.iter().enumerate() {
        let Ok(id) = GridPartId::new(it.kind.as_str()) else { continue };
        let Some(def) = content.grid_parts.get(&id) else { continue };
        let size = PartSize {
            w: it.size_m.0.min(u32::from(u16::MAX)) as u16,
            d: it.size_m.1.min(u32::from(u16::MAX)) as u16,
            levels: def.levels.clamp(1, u32::from(u8::MAX)) as u8,
        };
        let cell = Cell { floor: it.floor, level: it.level, at: (it.at_m.0 + at.0, it.at_m.1 + at.1) };
        match work.parts.place(&shell, kit, &it.kind, cell, it.rot % 4, size) {
            Ok(_) => out.parts += 1,
            Err(e) => out.skipped.push(Conflict::Part {
                item: i as u32,
                kind: it.kind.clone(),
                at: cell.at,
                reason: e.as_str().into(),
            }),
        }
    }
    for (i, y) in bp.yards.iter().enumerate() {
        let r = Rect::new(y.rect.x + at.0, y.rect.y + at.1, y.rect.w, y.rect.h);
        let kind = YardKindId::new(y.kind.as_str()).map_err(|_| ApplyError::UnknownKind { kind: y.kind.clone() })?;
        match yard_fits(content, &shell, &work, &kind, r) {
            Ok(()) => {
                work.yards.insert(YardId(ids.yard), YardItem { kind, rect: r });
                ids.yard += 1;
                out.yards += 1;
            }
            Err(reason) => out.skipped.push(Conflict::Yard {
                yard: i as u32,
                kind: y.kind.clone(),
                at: (r.x, r.y),
                reason: reason.into(),
            }),
        }
    }
    *site = work;
    Ok(out)
}

/// What applying would leave out, without building: the conflicts of the
/// hull (each wall and room) and of every part and yard.
pub fn conflicts(
    content: &ContentSet,
    kit: &Kit,
    site: &BuiltSite,
    bp: &Blueprint,
    pose: Pose,
) -> Result<Vec<Conflict>, ApplyError> {
    let Pose { at, turns, mirror } = pose;
    let mut ids = Ids::default();
    let mut s = site.clone();
    match apply(content, kit, &mut s, &mut ids, bp, pose) {
        Ok(a) => Ok(a.skipped),
        Err(ApplyError::Hull { .. }) => {
            // List every element of the hull, then the parts and yards
            // against the site without the hull.
            let bp = bp.turned(turns, mirror, CELL_M).ok_or(ApplyError::Invalid)?;
            let mut out = hull_conflicts(kit, &site.shell(kit), bp.shell.as_ref(), at);
            let mut no_hull = bp.clone();
            no_hull.shell = None;
            no_hull.check = no_hull.checksum();
            let mut s = site.clone();
            if let Ok(a) = apply(content, kit, &mut s, &mut Ids::default(), &no_hull, Pose { at, ..Pose::default() }) {
                out.extend(a.skipped);
            }
            Ok(out)
        }
        Err(e) => Err(e),
    }
}

fn known_kinds(content: &ContentSet, kit: &Kit, bp: &Blueprint) -> Result<(), ApplyError> {
    let unknown = |k: &str| Err(ApplyError::UnknownKind { kind: k.to_string() });
    if let Some(s) = &bp.shell {
        for w in s.floors.iter().flat_map(|f| &f.walls) {
            if !kit.has_wall_kind(&w.kind) {
                return unknown(&w.kind);
            }
        }
        for r in &s.rooms {
            if let Some(k) = &r.kind
                && kit.room(k).is_none()
            {
                return unknown(k);
            }
        }
        for o in &s.openings {
            if kit.opening(&o.kind).is_none() {
                return unknown(&o.kind);
            }
        }
    }
    for it in &bp.items {
        let known = GridPartId::new(it.kind.as_str()).ok().is_some_and(|id| content.grid_parts.contains_key(&id));
        if !known {
            return unknown(&it.kind);
        }
    }
    for y in &bp.yards {
        let known = YardKindId::new(y.kind.as_str()).ok().is_some_and(|id| content.chain.build.yards.contains_key(&id));
        if !known {
            return unknown(&y.kind);
        }
    }
    Ok(())
}

/// Walls (same height floors), room kinds and openings of the hull, moved by `at`.
fn build_hull(kit: &Kit, shell: &mut Shell, hull: &buildkit::ShellData, at: (i32, i32)) -> Result<(), ApplyError> {
    let mv = |p: (i32, i32)| (p.0 + at.0, p.1 + at.1);
    for (f, fd) in hull.floors.iter().enumerate() {
        let f = f as u8;
        if f >= shell.floor_count() {
            shell.add_floor(kit).map_err(|e| hull_error(f, (0, 0), (0, 0), e))?;
        }
        let empty = shell.walls(f).is_empty();
        if shell.floor_height_dm(f) != Some(fd.height_dm) {
            if !empty {
                return Err(hull_error(f, (0, 0), (0, 0), Rc::FloorHeightOutOfRange));
            }
            shell.set_floor_height(kit, f, fd.height_dm).map_err(|e| hull_error(f, (0, 0), (0, 0), e))?;
        }
        for w in &fd.walls {
            match shell.add_wall(kit, f, mv(w.a), mv(w.b), &w.kind) {
                Ok(_) | Err(Rc::WallDuplicate) => {}
                Err(e) => return Err(hull_error(f, mv(w.a), mv(w.b), e)),
            }
        }
    }
    for r in &hull.rooms {
        let dm = seed_dm(r.seed, at);
        let seed = (r.seed.0 + i64::from(at.0) * SEED_SCALE, r.seed.1 + i64::from(at.1) * SEED_SCALE);
        let Place::Room(id) = shell.place_at_seed(r.floor, seed) else {
            return Err(ApplyError::Hull { conflict: Conflict::Room { floor: r.floor, at_dm: dm } });
        };
        if r.kind.is_some() {
            shell
                .set_room_kind(kit, id, r.kind.as_deref())
                .map_err(|_| ApplyError::Hull { conflict: Conflict::Room { floor: r.floor, at_dm: dm } })?;
        }
    }
    for o in &hull.openings {
        let (a, b) = (mv(o.a), mv(o.b));
        let exists = shell.openings().any(|x| x.floor == o.floor && x.a == a && x.b == b && x.kind == o.kind);
        if exists {
            continue;
        }
        shell.add_opening(kit, o.floor, (a, b), 0, &o.kind).map_err(|e| ApplyError::Hull {
            conflict: Conflict::Opening { floor: o.floor, a, b, reason: e.as_str().into() },
        })?;
    }
    Ok(())
}

fn seed_dm(seed: (i64, i64), at: (i32, i32)) -> (i32, i32) {
    let x = seed.0 * 10 / SEED_SCALE + i64::from(at.0) * 10;
    let y = seed.1 * 10 / SEED_SCALE + i64::from(at.1) * 10;
    (x as i32, y as i32)
}

fn hull_error(floor: u8, a: (i32, i32), b: (i32, i32), e: Rc) -> ApplyError {
    ApplyError::Hull { conflict: Conflict::Wall { floor, a, b, reason: e.as_str().into() } }
}

/// Every wall of the hull that does not go on the site, one by one.
fn hull_conflicts(kit: &Kit, shell: &Shell, hull: Option<&buildkit::ShellData>, at: (i32, i32)) -> Vec<Conflict> {
    let Some(hull) = hull else { return Vec::new() };
    let mut out = Vec::new();
    let mv = |p: (i32, i32)| (p.0 + at.0, p.1 + at.1);
    for (f, fd) in hull.floors.iter().enumerate() {
        let f = f as u8;
        for w in &fd.walls {
            let mut s = shell.clone();
            while s.floor_count() <= f {
                if s.add_floor(kit).is_err() {
                    break;
                }
            }
            match s.add_wall(kit, f, mv(w.a), mv(w.b), &w.kind) {
                Ok(_) | Err(Rc::WallDuplicate) => {}
                Err(e) => out.push(Conflict::Wall { floor: f, a: mv(w.a), b: mv(w.b), reason: e.as_str().into() }),
            }
        }
    }
    out
}

/// Same rules as `build.yard`: on the ground, areas beside the building and
/// beside other areas.
pub(super) fn yard_fits(
    content: &ContentSet,
    shell: &Shell,
    site: &BuiltSite,
    kind: &YardKindId,
    r: Rect,
) -> Result<(), &'static str> {
    use content::chain::blueprints::YardShape;
    let Some(def) = content.chain.build.yards.get(kind) else { return Err("unknown_kind") };
    if r.w <= 0 || r.h <= 0 {
        return Err("empty");
    }
    if shell.locked() {
        return Err("rented_hull");
    }
    let cells = || (r.y..r.y + r.h).flat_map(move |y| (r.x..r.x + r.w).map(move |x| (x, y)));
    let on_site = |c: (i32, i32)| {
        shell.site().iter().any(|s| c.0 >= s.x && c.0 < s.x + s.w && c.1 >= s.y && c.1 < s.y + s.h)
    };
    if !cells().all(on_site) {
        return Err("outside");
    }
    if def.shape == YardShape::Area {
        let indoors = |c: (i32, i32)| !matches!(shell.place_at(0, (c.0 * 10 + 5, c.1 * 10 + 5)), Place::Outside);
        let is_area = |k: &YardKindId| content.chain.build.yards.get(k).is_some_and(|d| d.shape == YardShape::Area);
        let overlaps = site.yards.values().any(|y| is_area(&y.kind) && intersects(y.rect, r));
        if overlaps || cells().any(indoors) {
            return Err("occupied");
        }
    } else if site.yards.values().any(|y| y.rect == r && &y.kind == kind) {
        return Err("occupied");
    }
    Ok(())
}

pub(super) fn intersects(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}
