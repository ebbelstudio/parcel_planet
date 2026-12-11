//! Track K (Spur K), section B1: free building in the game: walls, rooms, floors, openings, yards, parts, templates (uses engine/buildkit).
//!
//! Owned by track K. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

mod autofit;
pub mod contents;
mod cost;
mod model;
pub mod plan;
pub mod standard;
#[cfg(test)]
mod tests;

pub use model::{BuiltSite, Ids, WallKey, YardItem};

use super::{Cx, Out, not_implemented};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use buildkit::{Kit, Rect, RejectCode as Rc, Shell};
use protocol::chain::{
    BlueprintSiteView, BuildFinding, BuildOn, BuildPlanView, BuildPreviewView, FindingRow, GridPoint,
    PaintScope, PartCell, PlanOpening, PlanPart, PlanRoom, PlanWall, PlanYard, SiteCheckView,
    TemplateListView, TemplateRow,
};
use protocol::{
    Account, BlueprintId, Cents, Event, EventId, FirmId, FloorNo, GridPartId, LotId, LotRect,
    MoneyReason, OpeningId, OpeningKindId, PartNo, Reject, RejectCode, RoomId, RoomKindId, SiteId, Tick,
    TemplateId, WallId, WallKindId, YardId, YardKindId,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `BuildState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 1;

/// State of track K. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildState {
    pub sites: BTreeMap<SiteId, BuiltSite>,
    /// The site standing on a lot.
    pub by_lot: BTreeMap<LotId, SiteId>,
    /// Open build sessions: the site as it was before the session, `None`
    /// if the session created the site.
    pub drafts: BTreeMap<SiteId, Option<BuiltSite>>,
    pub ids: Ids,
    /// Templates saved by firms: blueprint texts with hull, parts and yards.
    #[serde(default)]
    pub templates: BTreeMap<TemplateId, Template>,
}

/// A site saved as a template of a firm.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Template {
    pub firm: FirmId,
    pub name: String,
    /// `engine/blueprint` text (version 2) with its checksum.
    pub text: String,
}

impl BuildState {
    /// Site holding a wall.
    fn site_of_wall(&self, wall: WallId) -> Option<SiteId> {
        self.sites.iter().find(|(_, s)| s.walls.contains_key(&wall)).map(|(id, _)| *id)
    }

    fn site_of_room(&self, room: RoomId) -> Option<SiteId> {
        self.sites.iter().find(|(_, s)| s.rooms.contains_key(&room)).map(|(id, _)| *id)
    }
}

/// Every tick. Buildings without operation compute nothing.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

// ----- reading -------------------------------------------------------------

/// Cost of the open draft of a site; zero without a session.
pub fn draft_cost(g: &Game, site: SiteId) -> Cents {
    let st = &g.state.chain.build;
    match (st.sites.get(&site), st.drafts.get(&site)) {
        (Some(now), Some(base)) => cost::draft_cost(g.content(), base.as_ref(), now),
        _ => Cents::ZERO,
    }
}

/// A site of track K, if it exists.
pub fn site(g: &Game, site: SiteId) -> Option<&BuiltSite> {
    g.state.chain.build.sites.get(&site)
}

// ----- the frame of every building command ---------------------------------

/// A site taken out for one command; written back only on success, so a
/// refused command changes nothing.
struct Work {
    id: SiteId,
    site: BuiltSite,
    /// The site is new: the command creates it.
    created: bool,
    /// A rented shop built on for the first time: its fixed hull is the
    /// state before the session (nothing of it is paid).
    shop: Option<BuiltSite>,
    kit: Kit,
}

impl Work {
    fn shell(&self) -> Shell {
        self.site.shell(&self.kit)
    }
}

/// The lot's rectangles in site metres and the site's origin in city metres.
fn lot_frame(rects: &[LotRect]) -> ((i32, i32), Vec<Rect>) {
    let x0 = rects.iter().map(|r| r.x_m).min().unwrap_or(0);
    let y0 = rects.iter().map(|r| r.y_m).min().unwrap_or(0);
    let local = rects
        .iter()
        .map(|r| Rect::new(r.x_m - x0, r.y_m - y0, r.w_m as i32, r.h_m as i32))
        .collect();
    ((x0, y0), local)
}

/// Opens the site a command builds on: an own site, or an own lot that
/// becomes a site with its first accepted action.
fn open(g: &Game, firm: FirmId, on: BuildOn) -> Result<Work, Reject> {
    let kit = g.content().build_kit();
    let st = &g.state.chain.build;
    match on {
        BuildOn::Site(id) => open_site(g, firm, id),
        BuildOn::Lot(lot) => {
            if let Some(&id) = st.by_lot.get(&lot) {
                return open_site(g, firm, id);
            }
            let Some(l) = g.state.lots.iter().find(|l| l.id == lot) else {
                return Err(Reject::new(RejectCode::UnknownLot).arg("lot", i64::from(lot.0)));
            };
            if l.owner != firm {
                return Err(Reject::new(RejectCode::NotOwner).arg("lot", i64::from(lot.0)));
            }
            let (origin, rects) = lot_frame(&l.rects);
            let shell = Shell::new(&kit, rects);
            // The register of track B gives the id when the command is kept (`commit`).
            let id = SiteId(g.state.chain.site.next_site);
            Ok(Work {
                id,
                site: BuiltSite {
                    firm,
                    city: l.city,
                    lot: Some(lot),
                    origin,
                    shell: shell.to_data(),
                    walls: BTreeMap::new(),
                    rooms: BTreeMap::new(),
                    openings: BTreeMap::new(),
                    parts: buildkit::Parts::new(),
                    yards: BTreeMap::new(),
                },
                created: true,
                shop: None,
                kit,
            })
        }
    }
}

fn open_site(g: &Game, firm: FirmId, id: SiteId) -> Result<Work, Reject> {
    let Some(s) = g.state.chain.build.sites.get(&id) else {
        return open_rented(g, firm, id);
    };
    if s.firm != firm {
        return Err(Reject::new(RejectCode::NotOwner).arg("site", i64::from(id.0)));
    }
    Ok(Work {
        id,
        site: s.clone(),
        created: false,
        shop: None,
        kit: g.content().build_kit(),
    })
}

/// A site of the register of track B that track K has not built on yet: a
/// rented shop gets its fixed hull (four walls, one door, ground floor only,
/// locked); a rented counter has nothing to build.
fn open_rented(g: &Game, firm: FirmId, id: SiteId) -> Result<Work, Reject> {
    use super::site::Ground;
    let Some(s) = super::site::site(g, id) else {
        return Err(Reject::new(RejectCode::UnknownSite).arg("site", i64::from(id.0)));
    };
    if s.firm != firm {
        return Err(Reject::new(RejectCode::NotOwner).arg("site", i64::from(id.0)));
    }
    let building = match s.ground {
        Ground::RentedShop { building, .. } => building,
        Ground::RentedCounter { .. } => {
            return Err(Reject::new(RejectCode::BuildWallRentedHull).arg("site", i64::from(id.0)));
        }
        // An own lot that track K does not know is an error of the register.
        Ground::OwnLot { .. } => {
            return Err(Reject::new(RejectCode::UnknownSite).arg("site", i64::from(id.0)));
        }
    };
    let kit = g.content().build_kit();
    let b = g.state.buildings.get(building.index()).expect("rented building exists");
    let ty = g.content().buildings.values().nth(usize::from(b.type_index)).expect("type index");
    let (w, d) = (ty.footprint_m.0 as i32, ty.footprint_m.1 as i32);
    let hull = &g.content().chain.build.balance.rented_shop;
    let mut shell = Shell::new(&kit, vec![Rect::new(0, 0, w, d)]);
    for (a, c) in [((0, 0), (w, 0)), ((w, 0), (w, d)), ((w, d), (0, d)), ((0, d), (0, 0))] {
        shell.add_wall(&kit, 0, a, c, &hull.wall_kind).expect("shop walls fit their footprint");
    }
    let door_w = i32::from(kit.opening(&hull.door_kind).map_or(1, |k| k.width_m));
    let at = ((w - door_w) / 2).max(0) as u32;
    shell.add_opening(&kit, 0, ((0, 0), (w, 0)), at, &hull.door_kind).expect("shop door fits the front");
    shell.set_locked(true);
    let mut site = BuiltSite {
        firm,
        city: s.city,
        lot: None,
        origin: (0, 0),
        shell: shell.to_data(),
        walls: BTreeMap::new(),
        rooms: BTreeMap::new(),
        openings: BTreeMap::new(),
        parts: buildkit::Parts::new(),
        yards: BTreeMap::new(),
    };
    let mut ids = g.state.chain.build.ids.clone();
    site.store(&shell, &mut ids);
    // The ids are taken for real in `commit`, which stores the same site.
    Ok(Work { id, site: site.clone(), created: false, shop: Some(site), kit })
}

/// Writes a changed site back and opens its draft if there is none.
fn commit(g: &mut Game, mut w: Work) {
    if w.created {
        let lot = w.site.lot.expect("a new site stands on a lot");
        let id = super::site::open_on_lot(g, w.site.firm, lot).expect("the firm owns the lot");
        debug_assert_eq!(id, w.id, "site id given by the register");
        let st = &mut g.state.chain.build;
        st.by_lot.insert(lot, w.id);
        st.drafts.insert(w.id, None);
    }
    let st = &mut g.state.chain.build;
    if let Some(shop) = w.shop.take() {
        // The hull's ids were given from a copy of the counters: take them for real.
        let next = |m: Option<u32>| m.map_or(0, |v| v + 1);
        st.ids.wall = st.ids.wall.max(next(shop.walls.keys().map(|k| k.0).max()));
        st.ids.room = st.ids.room.max(next(shop.rooms.keys().map(|k| k.0).max()));
        st.ids.opening = st.ids.opening.max(next(shop.openings.keys().map(|k| k.0).max()));
        // The empty shop is the base of the session: its hull is not paid.
        st.drafts.insert(w.id, Some(shop));
    } else if !w.created && !st.drafts.contains_key(&w.id) {
        let before = st.sites.get(&w.id).cloned();
        st.drafts.insert(w.id, before);
    }
    st.sites.insert(w.id, w.site);
}

/// The site of a build session, for `build.confirm` and `build.cancel`.
fn session_site(g: &Game, firm: FirmId, on: BuildOn) -> Result<SiteId, Reject> {
    let st = &g.state.chain.build;
    let id = match on {
        BuildOn::Site(id) => id,
        BuildOn::Lot(lot) => match st.by_lot.get(&lot) {
            Some(&id) => id,
            None if g.state.lots.iter().any(|l| l.id == lot) => {
                return Err(Reject::new(RejectCode::BuildConfirmNoDraft));
            }
            None => {
                return Err(Reject::new(RejectCode::UnknownLot).arg("lot", i64::from(lot.0)));
            }
        },
    };
    let s = st
        .sites
        .get(&id)
        .ok_or_else(|| Reject::new(RejectCode::UnknownSite).arg("site", i64::from(id.0)))?;
    if s.firm != firm {
        return Err(Reject::new(RejectCode::NotOwner).arg("site", i64::from(id.0)));
    }
    if !st.drafts.contains_key(&id) {
        return Err(Reject::new(RejectCode::BuildConfirmNoDraft));
    }
    Ok(id)
}

/// A refusal of `engine/buildkit` as a refusal of the command.
fn refuse(code: Rc, map: &[(Rc, RejectCode)], fallback: RejectCode) -> Reject {
    let rc = map.iter().find(|(k, _)| *k == code).map_or(fallback, |(_, r)| *r);
    Reject::new(rc).arg("reason", code.as_str())
}

fn pt(p: GridPoint) -> (i32, i32) {
    (p.x_m, p.y_m)
}

// ----- commands ------------------------------------------------------------

/// `build.wall`.
pub(crate) fn cmd_build_wall(
    g: &mut Game,
    cx: &mut Cx,
    on: BuildOn,
    floor: FloorNo,
    from: GridPoint,
    to: GridPoint,
    kind: &WallKindId,
) -> Result<(), Reject> {
    let mut w = open(g, cx.firm, on)?;
    let mut shell = w.shell();
    shell
        .add_wall(&w.kit, floor.0, pt(from), pt(to), kind.as_str())
        .map_err(|e| {
            refuse(
                e,
                &[
                    (Rc::WallBadAngle, RejectCode::BuildWallBadAngle),
                    (Rc::WallZeroLength, RejectCode::BuildWallZeroLength),
                    (Rc::WallOutsideSite, RejectCode::BuildWallNotOwnGround),
                    (Rc::WallUnknownKind, RejectCode::BuildWallUnknownKind),
                    (Rc::ShellLocked, RejectCode::BuildWallRentedHull),
                    (Rc::WallDuplicate, RejectCode::BuildWallOverlap),
                    (Rc::WallCrossingOffGrid, RejectCode::BuildWallOverlap),
                    (Rc::WallThroughOpening, RejectCode::BuildWallOverlap),
                    (Rc::WallUnsupported, RejectCode::BuildWallUnsupported),
                    (Rc::FloorNotFound, RejectCode::BuildWallUnsupported),
                ],
                RejectCode::BuildWallBadAngle,
            )
        })?;
    let before: Vec<u32> = w.site.rooms.values().copied().collect();
    let new = w.site.store(&shell, &mut g.state.chain.build.ids);
    for (wall, key) in new {
        let length_m = (key.b.0 - key.a.0).abs().max((key.b.1 - key.a.1).abs()) as u32;
        cx.emit(Event::BuildWallBuilt {
            site: w.id,
            wall,
            floor: FloorNo(key.floor),
            length_m,
        });
    }
    emit_rooms(cx, &w, &shell, &before);
    commit(g, w);
    Ok(())
}

/// One `build.room_changed` per room that is new or changed shape.
fn emit_rooms(cx: &mut Cx, w: &Work, shell: &Shell, before: &[u32]) {
    for r in shell.rooms() {
        if before.contains(&r.id.0) {
            continue;
        }
        if let Some(room) = w.site.room_global(r.id) {
            cx.emit(Event::BuildRoomChanged {
                site: w.id,
                room,
                kind: r.kind.as_deref().and_then(|k| RoomKindId::new(k).ok()),
                area_m2: (r.area_half_m2 / 2) as u32,
            });
        }
    }
}

/// `build.remove_wall`: removes the whole wall piece.
pub(crate) fn cmd_build_remove_wall(g: &mut Game, cx: &mut Cx, wall: WallId) -> Result<(), Reject> {
    let Some(id) = g.state.chain.build.site_of_wall(wall) else {
        return Err(Reject::new(RejectCode::UnknownWall).arg("wall", i64::from(wall.0)));
    };
    let mut w = open_site(g, cx.firm, id)?;
    let key = w.site.wall(wall).expect("wall of the site");
    let before = w.shell();
    let mut shell = before.clone();
    shell.remove_wall(key.floor, key.a, key.b).map_err(|e| {
        refuse(
            e,
            &[
                (Rc::ShellLocked, RejectCode::BuildRemoveWallRentedHull),
                (Rc::WallSupportsFloorAbove, RejectCode::BuildRemoveWallSupportsFloorAbove),
            ],
            RejectCode::UnknownWall,
        )
    })?;
    if w.site.parts_left_open(&before, &shell) {
        return Err(Reject::new(RejectCode::BuildRemoveWallRoomInUse).arg("wall", i64::from(wall.0)));
    }
    w.site.store(&shell, &mut g.state.chain.build.ids);
    cx.emit(Event::BuildWallRemoved { site: id, wall });
    commit(g, w);
    Ok(())
}

/// `build.room_kind`.
pub(crate) fn cmd_build_room_kind(
    g: &mut Game,
    cx: &mut Cx,
    room: RoomId,
    kind: &RoomKindId,
) -> Result<(), Reject> {
    let Some(id) = g.state.chain.build.site_of_room(room) else {
        return Err(Reject::new(RejectCode::UnknownRoom).arg("room", i64::from(room.0)));
    };
    let mut w = open_site(g, cx.firm, id)?;
    let local = w.site.room_local(room).expect("room of the site");
    let mut shell = w.shell();
    shell
        .set_room_kind(&w.kit, local, Some(kind.as_str()))
        .map_err(|e| {
            refuse(
                e,
                &[(Rc::RoomUnknownKind, RejectCode::BuildRoomKindUnknownKind)],
                RejectCode::BuildRoomKindUnknownKind,
            )
        })?;
    w.site.store(&shell, &mut g.state.chain.build.ids);
    let area = shell.room(local).map_or(0, |r| r.area_half_m2 / 2) as u32;
    cx.emit(Event::BuildRoomChanged {
        site: id,
        room,
        kind: Some(kind.clone()),
        area_m2: area,
    });
    commit(g, w);
    Ok(())
}

/// `build.opening`: `at_m` metres from the first point of the wall piece.
pub(crate) fn cmd_build_opening(
    g: &mut Game,
    cx: &mut Cx,
    wall: WallId,
    at_m: u16,
    kind: &OpeningKindId,
) -> Result<(), Reject> {
    let Some(id) = g.state.chain.build.site_of_wall(wall) else {
        return Err(Reject::new(RejectCode::UnknownWall).arg("wall", i64::from(wall.0)));
    };
    let mut w = open_site(g, cx.firm, id)?;
    let key = w.site.wall(wall).expect("wall of the site");
    let mut shell = w.shell();
    let local = shell
        .add_opening(&w.kit, key.floor, (key.a, key.b), u32::from(at_m), kind.as_str())
        .map_err(|e| {
            refuse(
                e,
                &[
                    (Rc::OpeningUnknownKind, RejectCode::BuildOpeningUnknownKind),
                    (Rc::ShellLocked, RejectCode::BuildOpeningRentedHull),
                    (Rc::OpeningDoesNotFit, RejectCode::BuildOpeningOutsideWall),
                    (Rc::OpeningAcrossNode, RejectCode::BuildOpeningOutsideWall),
                    (Rc::OpeningOverlap, RejectCode::BuildOpeningOverlap),
                    (Rc::OpeningOnDiagonal, RejectCode::BuildOpeningOnDiagonal),
                    (Rc::OpeningAboveGround, RejectCode::BuildOpeningNotGroundFloor),
                ],
                RejectCode::BuildOpeningOutsideWall,
            )
        })?;
    w.site.store(&shell, &mut g.state.chain.build.ids);
    let opening = w.site.opening_global(local).expect("opening stored");
    // the wall keeps its id: an opening does not split it
    cx.emit(Event::BuildOpeningBuilt {
        site: id,
        wall,
        opening,
        kind: kind.clone(),
    });
    commit(g, w);
    Ok(())
}

/// `build.floor`: a new floor on top, at the default height.
pub(crate) fn cmd_build_floor(g: &mut Game, cx: &mut Cx, site: SiteId) -> Result<(), Reject> {
    let mut w = open_site(g, cx.firm, site)?;
    let mut shell = w.shell();
    let floor = shell.add_floor(&w.kit).map_err(|e| {
        refuse(
            e,
            &[
                (Rc::FloorLimit, RejectCode::BuildFloorTooManyFloors),
                (Rc::ShellLocked, RejectCode::BuildFloorRentedHull),
                (Rc::ShellTooTall, RejectCode::BuildFloorTooManyFloors),
            ],
            RejectCode::BuildFloorTooManyFloors,
        )
    })?;
    w.site.store(&shell, &mut g.state.chain.build.ids);
    cx.emit(Event::BuildFloorAdded {
        site,
        floor: FloorNo(floor),
    });
    commit(g, w);
    Ok(())
}

/// `build.yard`.
pub(crate) fn cmd_build_yard(
    g: &mut Game,
    cx: &mut Cx,
    on: BuildOn,
    rect: LotRect,
    kind: &YardKindId,
) -> Result<(), Reject> {
    if !g.content().chain.build.yards.contains_key(kind) {
        return Err(Reject::new(RejectCode::BuildYardUnknownKind).arg("kind", kind.as_str()));
    }
    let r = Rect::new(rect.x_m, rect.y_m, rect.w_m as i32, rect.h_m as i32);
    let mut w = open(g, cx.firm, on)?;
    let shell = w.shell();
    plan::yard_fits(g.content(), &shell, &w.site, kind, r).map_err(|reason| {
        let code = match reason {
            "occupied" => RejectCode::BuildYardOccupied,
            "rented_hull" => RejectCode::BuildYardRentedHull,
            "unknown_kind" => RejectCode::BuildYardUnknownKind,
            _ => RejectCode::BuildYardNotOwnGround,
        };
        Reject::new(code).arg("reason", reason)
    })?;
    let st = &mut g.state.chain.build;
    let yard = YardId(st.ids.yard);
    st.ids.yard += 1;
    w.site.yards.insert(yard, YardItem { kind: kind.clone(), rect: r });
    cx.emit(Event::BuildYardBuilt { site: w.id, yard, kind: kind.clone() });
    commit(g, w);
    Ok(())
}

/// `build.floor_height`.
pub(crate) fn cmd_build_floor_height(
    g: &mut Game,
    cx: &mut Cx,
    site: SiteId,
    floor: FloorNo,
    height_m: u8,
) -> Result<(), Reject> {
    let mut w = open_site(g, cx.firm, site)?;
    if !w.site.floor_ok(floor) {
        return Err(Reject::new(RejectCode::BuildFloorHeightOutOfRange).arg("floor", i64::from(floor.0)));
    }
    let mut shell = w.shell();
    shell
        .set_floor_height(&w.kit, floor.0, u16::from(height_m) * 10)
        .map_err(|e| {
            refuse(e, &[(Rc::ShellLocked, RejectCode::BuildFloorHeightRentedHull)], RejectCode::BuildFloorHeightOutOfRange)
        })?;
    if !w.site.parts_fit(&shell, &w.kit) {
        return Err(Reject::new(RejectCode::BuildFloorHeightPartsTooHigh).arg("floor", i64::from(floor.0)));
    }
    w.site.store(&shell, &mut g.state.chain.build.ids);
    cx.emit(Event::BuildFloorHeightChanged {
        site,
        floor,
        height_m,
    });
    commit(g, w);
    Ok(())
}

/// `site.auto_fit`: counters, shelves and a waiting area in one room (the
/// shop of a rented site, or the given room). Paid at `build.confirm`;
/// refused when the money would not reach.
pub(crate) fn cmd_site_auto_fit(
    g: &mut Game,
    cx: &mut Cx,
    site: SiteId,
    room: Option<RoomId>,
) -> Result<(), Reject> {
    let mut w = open_site(g, cx.firm, site)?;
    let content = g.content();
    let sorts = w.site.parts.iter().any(|p| {
        GridPartId::new(p.kind.as_str())
            .ok()
            .and_then(|id| content.grid_parts.get(&id))
            .is_some_and(|d| matches!(d.role, content::GridRole::Scanner | content::GridRole::ChuteSorter))
    });
    if sorts {
        return Err(Reject::new(RejectCode::SiteAutoFitHasSorting).arg("site", i64::from(site.0)));
    }
    let refuse_fit = |e: autofit::FitError| {
        use autofit::FitError as F;
        let code = match e {
            F::NoRoom => RejectCode::UnknownRoom,
            F::RoomKind => RejectCode::SiteAutoFitRoomKind,
            F::NoDoor => RejectCode::SiteAutoFitNoDoor,
            F::NotEmpty => RejectCode::SiteAutoFitNotEmpty,
            F::TooSmall | F::NoParts => RejectCode::SiteAutoFitTooSmall,
        };
        Reject::new(code).arg("site", i64::from(site.0))
    };
    let local = match room {
        Some(r) => Some(w.site.room_local(r).ok_or_else(|| Reject::new(RejectCode::UnknownRoom).arg("room", i64::from(r.0)))?),
        None => None,
    };
    let shell = w.shell();
    let target = autofit::pick_room(&shell, local).ok_or_else(|| refuse_fit(autofit::FitError::NoRoom))?;
    let placed = autofit::fit(content, &w.kit, &mut w.site, target).map_err(refuse_fit)?;
    // The whole session must stay payable (K-82).
    let base = g.state.chain.build.drafts.get(&site).cloned().unwrap_or_else(|| g.state.chain.build.sites.get(&site).cloned());
    let cost = cost::draft_cost(content, base.as_ref(), &w.site);
    let balance = g.state.ledger.balance(&Account::Firm(cx.firm));
    if cost > balance {
        return Err(Reject::new(RejectCode::SiteAutoFitInsufficientFunds).arg("cost", cost.0).arg("balance", balance.0));
    }
    let n = placed.len() as u32;
    for id in placed {
        let kind = w.site.parts.get(id).and_then(|p| GridPartId::new(p.kind.as_str()).ok()).expect("placed part of the catalog");
        cx.emit(Event::GridPartPlaced { site, part: PartNo(id.0), kind });
    }
    cx.emit(Event::SiteFitted { site, parts: n });
    commit(g, w);
    Ok(())
}

/// A part of the catalog with its size on the board.
fn grid_part(g: &Game, part: &GridPartId) -> Result<buildkit::PartSize, Reject> {
    let Some(def) = g.content().grid_parts.get(part) else {
        return Err(Reject::new(RejectCode::GridPlaceUnknownPart).arg("part", part.as_str()));
    };
    Ok(buildkit::PartSize {
        w: def.size_cells.0.min(u32::from(u16::MAX)) as u16,
        d: def.size_cells.1.min(u32::from(u16::MAX)) as u16,
        levels: def.levels.clamp(1, u32::from(u8::MAX)) as u8,
    })
}

fn cell(at: PartCell) -> buildkit::Cell {
    buildkit::Cell { floor: at.floor.0, level: at.level, at: (at.x_m, at.y_m) }
}

/// A refusal of the board as a refusal of the command.
fn refuse_part(e: buildkit::PartReject, part: PartNo) -> Reject {
    use buildkit::PartReject as P;
    let code = match e {
        P::NotFound => RejectCode::UnknownPart,
        P::Outside | P::NoFloor => RejectCode::GridPlaceOutside,
        P::Level => RejectCode::GridPlaceLevel,
        P::Overlap | P::BadSize | P::BadTurn => RejectCode::GridPlaceBlocked,
    };
    Reject::new(code).arg("reason", e.as_str()).arg("part", i64::from(part.0))
}

fn part_of(w: &Work, part: PartNo) -> Result<buildkit::PartId, Reject> {
    let id = buildkit::PartId(part.0);
    if w.site.parts.get(id).is_none() {
        return Err(refuse_part(buildkit::PartReject::NotFound, part));
    }
    Ok(id)
}

/// `grid.place`: a part on the site's board. Paid at `build.confirm`.
pub(crate) fn cmd_grid_place(
    g: &mut Game,
    cx: &mut Cx,
    site: SiteId,
    part: &GridPartId,
    at: PartCell,
    quarter_turns: u8,
) -> Result<(), Reject> {
    let size = grid_part(g, part)?;
    let mut w = open_site(g, cx.firm, site)?;
    let shell = w.shell();
    let next = PartNo(w.site.parts.next_id().0);
    let id = w
        .site
        .parts
        .place(&shell, &w.kit, part.as_str(), cell(at), quarter_turns, size)
        .map_err(|e| refuse_part(e, next))?;
    cx.emit(Event::GridPartPlaced { site, part: PartNo(id.0), kind: part.clone() });
    commit(g, w);
    Ok(())
}

/// `grid.remove`. A part bought before the session gives back a share of its price.
pub(crate) fn cmd_grid_remove(g: &mut Game, cx: &mut Cx, site: SiteId, part: PartNo) -> Result<(), Reject> {
    let mut w = open_site(g, cx.firm, site)?;
    let id = part_of(&w, part)?;
    w.site.parts.remove(id).map_err(|e| refuse_part(e, part))?;
    cx.emit(Event::GridPartRemoved { site, part });
    commit(g, w);
    Ok(())
}

/// `grid.rotate`: a quarter turn counter-clockwise about the anchor cell.
pub(crate) fn cmd_grid_rotate(g: &mut Game, cx: &mut Cx, site: SiteId, part: PartNo) -> Result<(), Reject> {
    let mut w = open_site(g, cx.firm, site)?;
    let id = part_of(&w, part)?;
    let shell = w.shell();
    w.site.parts.rotate(&shell, &w.kit, id).map_err(|e| refuse_part(e, part))?;
    cx.emit(Event::GridPartRotated { site, part });
    commit(g, w);
    Ok(())
}

/// `grid.move`.
pub(crate) fn cmd_grid_move(
    g: &mut Game,
    cx: &mut Cx,
    site: SiteId,
    part: PartNo,
    to: PartCell,
) -> Result<(), Reject> {
    let mut w = open_site(g, cx.firm, site)?;
    let id = part_of(&w, part)?;
    let shell = w.shell();
    w.site.parts.move_to(&shell, &w.kit, id, cell(to)).map_err(|e| refuse_part(e, part))?;
    cx.emit(Event::GridPartMoved { site, part });
    commit(g, w);
    Ok(())
}

/// `grid.draw_line`: parts one after another along a straight line (belts).
/// All or nothing: one blocked cell refuses the whole line.
pub(crate) fn cmd_grid_draw_line(
    g: &mut Game,
    cx: &mut Cx,
    site: SiteId,
    part: &GridPartId,
    from: PartCell,
    to: PartCell,
) -> Result<(), Reject> {
    let size = grid_part(g, part)?;
    if from.floor != to.floor || from.level != to.level || (from.x_m != to.x_m && from.y_m != to.y_m) {
        // No own code for a bent line: the line is blocked.
        return Err(Reject::new(RejectCode::GridPlaceBlocked).arg("reason", "not_straight"));
    }
    let mut w = open_site(g, cx.firm, site)?;
    let shell = w.shell();
    let (dx, dy) = ((to.x_m - from.x_m).signum(), (to.y_m - from.y_m).signum());
    let n = (to.x_m - from.x_m).abs().max((to.y_m - from.y_m).abs());
    // A belt runs along the line: turned a quarter when the line runs north-south,
    // so its length (width before turning) lies along the line.
    let turns = u8::from(dx == 0 && dy != 0);
    let step = i32::from(size.w.max(1));
    let mut placed = Vec::new();
    let mut k = 0;
    while k <= n {
        let at = PartCell { x_m: from.x_m + dx * k, y_m: from.y_m + dy * k, ..from };
        let next = PartNo(w.site.parts.next_id().0);
        let id = w
            .site
            .parts
            .place(&shell, &w.kit, part.as_str(), cell(at), turns, size)
            .map_err(|e| refuse_part(e, next))?;
        placed.push(id);
        k += step;
    }
    for id in &placed {
        cx.emit(Event::GridPartPlaced { site, part: PartNo(id.0), kind: part.clone() });
    }
    cx.emit(Event::GridLineDrawn { site, parts: placed.len() as u32 });
    commit(g, w);
    Ok(())
}

/// `grid.apply_blueprint`: a blueprint of `content/blueprints/` onto a site
/// (decision 89: the hull whole or not at all, parts and yards as far as
/// they fit). Paid at `build.confirm` like single commands.
pub(crate) fn cmd_grid_apply_blueprint(
    g: &mut Game,
    cx: &mut Cx,
    site: SiteId,
    blueprint: &BlueprintId,
    at: PartCell,
    quarter_turns: u8,
) -> Result<(), Reject> {
    let Some(bp) = g.content().chain.blueprints.get(blueprint).and_then(|b| b.plan.clone()) else {
        return Err(Reject::new(RejectCode::GridApplyBlueprintUnknownBlueprint).arg("blueprint", blueprint.as_str()));
    };
    let (_, applied) = apply_plan(g, cx, BuildOn::Site(site), &bp, (at.x_m, at.y_m), quarter_turns, false)?;
    cx.emit(Event::GridBlueprintApplied { site, blueprint: blueprint.clone(), parts: applied.parts });
    Ok(())
}

/// Builds a blueprint onto an own site inside its build session.
fn apply_plan(
    g: &mut Game,
    cx: &mut Cx,
    on: BuildOn,
    bp: &blueprint::Blueprint,
    at: (i32, i32),
    turns: u8,
    mirror: bool,
) -> Result<(SiteId, plan::Applied), Reject> {
    let mut w = open(g, cx.firm, on)?;
    let site = w.id;
    let mut ids = g.state.chain.build.ids.clone();
    let applied =
        plan::apply(g.content(), &w.kit, &mut w.site, &mut ids, bp, plan::Pose { at, turns, mirror }).map_err(|e| apply_refusal(&e))?;
    g.state.chain.build.ids = ids;
    commit(g, w);
    Ok((site, applied))
}

/// `template.apply`: an own template onto a site or lot, into the draft.
pub(crate) fn cmd_template_apply(
    g: &mut Game,
    cx: &mut Cx,
    on: BuildOn,
    template: TemplateId,
    at: PartCell,
    quarter_turns: u8,
    mirror: bool,
) -> Result<(), Reject> {
    let (_, applied) = apply_template(g, cx, on, template, (at.x_m, at.y_m), quarter_turns, mirror)?;
    cx.emit(Event::TemplateApplied { on, template, parts: applied.parts });
    Ok(())
}

/// `template.delete`: only the firm's own templates.
pub(crate) fn cmd_template_delete(g: &mut Game, cx: &mut Cx, template: TemplateId) -> Result<(), Reject> {
    let st = &mut g.state.chain.build;
    if !st.templates.get(&template).is_some_and(|t| t.firm == cx.firm) {
        return Err(unknown_template(template));
    }
    st.templates.remove(&template);
    cx.emit(Event::TemplateDeleted { template });
    Ok(())
}

fn unknown_template(template: TemplateId) -> Reject {
    Reject::new(RejectCode::CommandUnknownTemplate).arg("template", i64::from(template.0))
}

fn apply_template(
    g: &mut Game,
    cx: &mut Cx,
    on: BuildOn,
    template: TemplateId,
    at: (i32, i32),
    turns: u8,
    mirror: bool,
) -> Result<(SiteId, plan::Applied), Reject> {
    let Some(t) = g.state.chain.build.templates.get(&template).filter(|t| t.firm == cx.firm) else {
        return Err(unknown_template(template));
    };
    let bp = blueprint::Blueprint::from_text(&t.text, plan::CELL_M).map_err(|e| {
        let code = match e {
            blueprint::TextError::Checksum { .. } => RejectCode::GridApplyBlueprintChecksum,
            _ => RejectCode::GridApplyBlueprintVersion,
        };
        Reject::new(code).arg("template", i64::from(template.0))
    })?;
    apply_plan(g, cx, on, &bp, at, turns, mirror)
}

/// Templates a firm sees: its own, by id.
pub fn templates_of(g: &Game, firm: FirmId) -> Vec<(TemplateId, &Template)> {
    g.state.chain.build.templates.iter().filter(|(_, t)| t.firm == firm).map(|(id, t)| (*id, t)).collect()
}

/// A site of the firm as blueprint text.
pub fn site_blueprint_text(g: &Game, firm: FirmId, site: SiteId) -> Option<String> {
    let s = g.state.chain.build.sites.get(&site).filter(|s| s.firm == firm)?;
    Some(plan::site_blueprint(s, &format!("site-{}", site.0)).to_text())
}

/// A blueprint that cannot be applied as a refusal of the command.
fn apply_refusal(e: &plan::ApplyError) -> Reject {
    match e {
        plan::ApplyError::Invalid => Reject::new(RejectCode::GridApplyBlueprintVersion),
        plan::ApplyError::UnknownKind { kind } => {
            Reject::new(RejectCode::GridApplyBlueprintUnknownKind).arg("kind", kind.as_str())
        }
        plan::ApplyError::Hull { conflict } => Reject::new(RejectCode::GridApplyBlueprintConflict)
            .arg("conflict", serde_json::to_string(conflict).expect("conflicts serialize")),
        plan::ApplyError::RentedHull => Reject::new(RejectCode::BuildWallRentedHull),
    }
}

/// `site.set_paint`.
pub(crate) fn cmd_site_set_paint(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _scope: PaintScope,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `site.save_template`.
pub(crate) fn cmd_site_save_template(
    g: &mut Game,
    cx: &mut Cx,
    site: SiteId,
    name: &str,
) -> Result<(), Reject> {
    let w = open_site(g, cx.firm, site)?;
    let name = name.trim();
    if name.is_empty() || (w.site.parts.is_empty() && w.site.walls.is_empty() && w.site.yards.is_empty()) {
        return Err(Reject::new(RejectCode::SiteSaveTemplateEmpty).arg("site", i64::from(site.0)));
    }
    let text = plan::site_blueprint(&w.site, name).to_text();
    let st = &mut g.state.chain.build;
    let template = TemplateId(st.ids.template);
    st.ids.template += 1;
    // Saving costs nothing (K-68). The copy as a file for every game
    // (decision 90) is written by the server, which sees this event.
    st.templates.insert(template, Template { firm: cx.firm, name: name.to_string(), text });
    cx.emit(Event::SiteTemplateSaved { site, template });
    Ok(())
}

/// `build.confirm`: pay for the draft and keep it. The money goes to the
/// craftsmen outside the economy (`Upkeep`, decision 83).
pub(crate) fn cmd_build_confirm(g: &mut Game, cx: &mut Cx, on: BuildOn) -> Result<(), Reject> {
    let id = session_site(g, cx.firm, on)?;
    let cost = draft_cost(g, id);
    let from = Account::Firm(cx.firm);
    if cost > Cents::ZERO && g.state.ledger.balance(&from) < cost {
        return Err(Reject::new(RejectCode::BuildConfirmInsufficientFunds)
            .arg("cost", cost.0)
            .arg("balance", g.state.ledger.balance(&from).0));
    }
    if cost != Cents::ZERO {
        book(g, cx, from, Account::Upkeep, cost);
    }
    g.state.chain.build.drafts.remove(&id);
    cx.emit(Event::BuildConfirmed {
        firm: cx.firm,
        on,
        cost,
    });
    report_contents(g, cx, id);
    Ok(())
}

/// Tells the register of track B what stands in the site now; it derives
/// the roles and posts from it. Only built states count, never a draft.
fn report_contents(g: &mut Game, cx: &mut Cx, id: SiteId) {
    let Some(site) = g.state.chain.build.sites.get(&id) else { return };
    let kit = g.content().build_kit();
    let c = contents::tally(g.content(), &kit, site).into_contents();
    let cause = cx.cause.clone();
    super::site::set_contents(g, id, c, &cause, &mut cx.out);
}

/// Moves money through the shared booking of the game. A negative amount flows back.
fn book(g: &mut Game, cx: &mut Cx, from: Account, to: Account, amount: Cents) {
    let (from, to, amount) = if amount < Cents::ZERO { (to, from, Cents(-amount.0)) } else { (from, to, amount) };
    g.book(from, to, amount, MoneyReason::Construction, cx.cause.clone(), &mut cx.out);
}

/// `build.cancel`: throw the draft away; the site is as before the session.
pub(crate) fn cmd_build_cancel(g: &mut Game, cx: &mut Cx, on: BuildOn) -> Result<(), Reject> {
    let id = session_site(g, cx.firm, on)?;
    let st = &mut g.state.chain.build;
    match st.drafts.remove(&id).flatten() {
        Some(before) => {
            st.sites.insert(id, before);
        }
        None => {
            if let Some(s) = st.sites.remove(&id)
                && let Some(lot) = s.lot
            {
                st.by_lot.remove(&lot);
            }
            // The first session on a lot made the site: it goes again (K-37).
            super::site::discard_unbuilt(g, id);
        }
    }
    cx.emit(Event::BuildCancelled { firm: cx.firm, on });
    Ok(())
}

/// `build.remove_opening`: the wall closes again where the opening was.
pub(crate) fn cmd_build_remove_opening(g: &mut Game, cx: &mut Cx, site: SiteId, opening: OpeningId) -> Result<(), Reject> {
    let mut w = open_site(g, cx.firm, site)?;
    let Some(&local) = w.site.openings.get(&opening) else {
        return Err(Reject::new(RejectCode::CommandUnknownOpening).arg("opening", i64::from(opening.0)));
    };
    let mut shell = w.shell();
    shell
        .remove_opening(buildkit::OpeningId(local))
        .map_err(|e| refuse(e, &[(Rc::ShellLocked, RejectCode::BuildOpeningRentedHull)], RejectCode::CommandUnknownOpening))?;
    w.site.store(&shell, &mut g.state.chain.build.ids);
    cx.emit(Event::BuildOpeningRemoved { site, opening });
    commit(g, w);
    Ok(())
}

/// `build.remove_yard`.
pub(crate) fn cmd_build_remove_yard(g: &mut Game, cx: &mut Cx, site: SiteId, yard: YardId) -> Result<(), Reject> {
    let mut w = open_site(g, cx.firm, site)?;
    if w.site.yards.remove(&yard).is_none() {
        return Err(Reject::new(RejectCode::CommandUnknownYard).arg("yard", i64::from(yard.0)));
    }
    cx.emit(Event::BuildYardRemoved { site, yard });
    commit(g, w);
    Ok(())
}

/// `build.remove_floor`: the top floor, when no wall and no part is left on it.
pub(crate) fn cmd_build_remove_floor(g: &mut Game, cx: &mut Cx, site: SiteId) -> Result<(), Reject> {
    let mut w = open_site(g, cx.firm, site)?;
    let top = w.site.floor_count().saturating_sub(1);
    // No own codes for this command yet: the reason says what stands in the way.
    let refuse_floor = |reason: &str| Reject::new(RejectCode::BuildFloorNoSupport).arg("reason", reason).arg("floor", i64::from(top));
    if w.site.parts.iter().any(|p| p.cell.floor == top) {
        return Err(refuse_floor("parts_on_floor"));
    }
    let mut shell = w.shell();
    shell.remove_floor(top).map_err(|e| match e {
        Rc::ShellLocked => Reject::new(RejectCode::BuildFloorRentedHull).arg("site", i64::from(site.0)),
        other => refuse_floor(other.as_str()),
    })?;
    w.site.store(&shell, &mut g.state.chain.build.ids);
    cx.emit(Event::BuildFloorRemoved { site, floor: FloorNo(top) });
    commit(g, w);
    Ok(())
}

#[derive(Deserialize)]
struct PlanArgs {
    firm: FirmId,
    on: BuildOn,
}

/// `query.build.plan`: the shell and the draft of a site or lot with the
/// ids of all its elements; `draft` marks what the open session added.
pub(crate) fn query_build_plan(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let a: PlanArgs = serde_json::from_value(args.clone())
        .map_err(|e| QueryError::InvalidArgument { name: "args".into(), message: e.to_string() })?;
    let st = &g.state.chain.build;
    let id = match a.on {
        BuildOn::Site(id) => Some(id),
        BuildOn::Lot(lot) => st.by_lot.get(&lot).copied(),
    };
    let lot = match a.on {
        BuildOn::Lot(lot) => Some(lot),
        BuildOn::Site(id) => st.sites.get(&id).and_then(|s| s.lot),
    };
    let mut view = BuildPlanView { implemented: true, on: Some(a.on), site: id, lot, ..BuildPlanView::default() };
    let Some((id, site)) = id.and_then(|id| st.sites.get(&id).map(|s| (id, s))).filter(|(_, s)| s.firm == a.firm) else {
        return Ok(serde_json::to_value(view).expect("views serialize"));
    };
    let content = g.content();
    let kit = content.build_kit();
    let shell = site.shell(&kit);
    // What stood before the session; `None` inside: the session made the site.
    let base: Option<&BuiltSite> = match st.drafts.get(&id) {
        Some(b) => b.as_ref(),
        None => Some(site),
    };
    view.shell_fixed = shell.locked();
    view.shell = Some(site.shell.clone());
    view.walls = site
        .walls
        .iter()
        .map(|(&wall, k)| PlanWall {
            wall,
            floor: FloorNo(k.floor),
            from: GridPoint { x_m: k.a.0, y_m: k.a.1 },
            to: GridPoint { x_m: k.b.0, y_m: k.b.1 },
            draft: !base.is_some_and(|b| b.walls.get(&wall) == Some(k)),
        })
        .collect();
    view.rooms = shell
        .rooms()
        .filter_map(|r| {
            Some(PlanRoom {
                room: site.room_global(r.id)?,
                local: r.id.0,
                kind: r.kind.as_deref().and_then(|k| RoomKindId::new(k).ok()),
                area_m2: (r.area_half_m2 / 2) as u32,
            })
        })
        .collect();
    view.openings = shell
        .openings()
        .filter_map(|o| {
            let (wall, key) = site.walls.iter().find(|(_, k)| k.floor == o.floor && on_segment(k.a, k.b, o.a) && on_segment(k.a, k.b, o.b))?;
            let d = |p: (i32, i32)| (p.0 - key.a.0).abs().max((p.1 - key.a.1).abs());
            Some(PlanOpening {
                opening: site.opening_global(o.id)?,
                wall: *wall,
                at_m: d(o.a).min(d(o.b)).clamp(0, i32::from(u16::MAX)) as u16,
                kind: OpeningKindId::new(o.kind.as_str()).ok()?,
                local: o.id.0,
            })
        })
        .collect();
    view.yards = site
        .yards
        .iter()
        .map(|(&yard, y)| PlanYard {
            yard,
            kind: y.kind.clone(),
            rect: LotRect { x_m: y.rect.x, y_m: y.rect.y, w_m: y.rect.w as u32, h_m: y.rect.h as u32 },
            // TODO(spur K): access points of the lot to the street (estate)
            connected: false,
            draft: !base.is_some_and(|b| b.yards.get(&yard) == Some(y)),
        })
        .collect();
    view.parts = site
        .parts
        .iter()
        .filter_map(|p| {
            Some(PlanPart {
                part: PartNo(p.id.0),
                kind: GridPartId::new(p.kind.as_str()).ok()?,
                at: PartCell { x_m: p.cell.at.0, y_m: p.cell.at.1, floor: FloorNo(p.cell.floor), level: p.cell.level },
                quarter_turns: p.turns,
                draft: !base.is_some_and(|b| b.parts.get(p.id) == Some(p)),
            })
        })
        .collect();
    // Roles of what stands now, draft included, with the fleet's vehicles.
    let mut c = contents::tally(content, &kit, site).into_contents();
    c.delivery_vehicles = super::site::site(g, id).map_or(0, |s| s.contents.delivery_vehicles);
    view.roles = super::site::roles_of(g, &c);
    if st.drafts.contains_key(&id) {
        view.draft_cost = cost::draft_cost(content, base, site);
    }
    Ok(serde_json::to_value(view).expect("views serialize"))
}

/// Whether `p` lies on the straight segment from `a` to `b` (grid points).
fn on_segment(a: (i32, i32), b: (i32, i32), p: (i32, i32)) -> bool {
    let cross = i64::from(b.0 - a.0) * i64::from(p.1 - a.1) - i64::from(b.1 - a.1) * i64::from(p.0 - a.0);
    cross == 0 && p.0 >= a.0.min(b.0) && p.0 <= a.0.max(b.0) && p.1 >= a.1.min(b.1) && p.1 <= a.1.max(b.1)
}

/// `query.template.list`: the firm's own templates.
pub(crate) fn query_template_list(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let firm = FirmId(crate::query::arg_u64(args, "firm")? as u32);
    let templates = templates_of(g, firm)
        .into_iter()
        .map(|(template, t)| TemplateRow {
            template,
            name: t.name.clone(),
            parts: blueprint::Blueprint::from_text(&t.text, plan::CELL_M).map_or(0, |b| b.items.len() as u32),
        })
        .collect();
    let view = TemplateListView { implemented: true, firm: Some(firm), templates };
    Ok(serde_json::to_value(view).expect("views serialize"))
}

/// `query.blueprint.site`: an own site as blueprint text.
pub(crate) fn query_blueprint_site(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let firm = FirmId(crate::query::arg_u64(args, "firm")? as u32);
    let site = SiteId(crate::query::arg_u64(args, "site")? as u32);
    let text = site_blueprint_text(g, firm, site);
    let view = BlueprintSiteView { implemented: true, site: text.as_ref().map(|_| site), blueprint: text };
    Ok(serde_json::to_value(view).expect("views serialize"))
}

/// Findings of the building check of a site, in the codes of the chain.
pub fn findings(g: &Game, site: &BuiltSite) -> Vec<FindingRow> {
    use buildkit::ProblemCode as P;
    let kit = g.content().build_kit();
    let shell = site.shell(&kit);
    let mut input = buildkit::CheckInput::default();
    site.parts.add_to(&mut input);
    for y in site.yards.values() {
        if let Some(d) = g.content().chain.build.yards.get(&y.kind) {
            input.yards.push(buildkit::Yard { kind: y.kind.as_str().to_string(), rect: y.rect, drivable: d.drivable });
        }
    }
    // TODO(spur K): road access points of the lot (estate), until then gates report no access.
    shell
        .check(&kit, &input)
        .into_iter()
        .filter_map(|p| {
            let finding = match p.problem {
                P::RoomWithoutDoor => BuildFinding::RoomNoDoor,
                P::SpotUnreachable => BuildFinding::PostNoPath,
                P::GateWithoutDock | P::GateWithoutAccess => BuildFinding::DockNoAccess,
                P::PartInUnsuitableRoom => BuildFinding::PartWrongRoom,
                _ => return None,
            };
            Some(FindingRow {
                finding,
                text_key: finding.text_key(),
                room: p.room.and_then(|r| site.room_global(r)),
                wall: p.wall.and_then(|(a, b)| {
                    site.wall_global(&WallKey {
                        floor: p.floor,
                        a,
                        b,
                    })
                }),
                floor: Some(FloorNo(p.floor)),
                // decimetres to whole metres, rounded down
                at: p.at.map(|(x, y)| GridPoint { x_m: x.div_euclid(10), y_m: y.div_euclid(10) }),
                // the index counts the parts in the order `add_to` gave them
                part: (p.problem == P::PartInUnsuitableRoom)
                    .then(|| p.index.and_then(|i| site.parts.iter().nth(i as usize)).map(|x| PartNo(x.id.0)))
                    .flatten(),
            })
        })
        .collect()
}

/// `query.site.check`.
pub(crate) fn query_site_check(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let id = SiteId(crate::query::arg_u64(args, "site")? as u32);
    // A site track K has not built (yet) has nothing to find.
    let Some(site) = site(g, id) else {
        let view = SiteCheckView { implemented: true, site: None, findings: Vec::new() };
        return Ok(serde_json::to_value(view).expect("views serialize"));
    };
    let view = SiteCheckView {
        implemented: true,
        site: Some(id),
        findings: findings(g, site),
    };
    Ok(serde_json::to_value(view).expect("views serialize"))
}

/// Arguments of `query.build.preview`.
#[derive(Deserialize)]
struct PreviewArgs {
    firm: FirmId,
    on: BuildOn,
    floor: FloorNo,
    from: GridPoint,
    to: GridPoint,
    kind: WallKindId,
}

/// `query.build.preview`: what `build.wall` with these arguments would do,
/// without doing it. The cost is what the wall adds to the open session.
pub(crate) fn query_build_preview(g: &Game, args: &Value) -> Result<Value, QueryError> {
    let a: PreviewArgs = serde_json::from_value(args.clone()).map_err(|e| QueryError::InvalidArgument {
        name: "args".into(),
        message: e.to_string(),
    })?;
    // A wall that `build.wall` would refuse builds nothing: an empty preview.
    let nothing = || {
        let view = BuildPreviewView { implemented: true, ..BuildPreviewView::default() };
        Ok(serde_json::to_value(view).expect("views serialize"))
    };
    let Ok(w) = open(g, a.firm, a.on) else { return nothing() };
    let mut shell = w.shell();
    let before: Vec<u32> = shell.rooms().map(|r| r.id.0).collect();
    if shell.add_wall(&w.kit, a.floor.0, pt(a.from), pt(a.to), a.kind.as_str()).is_err() {
        return nothing();
    }
    let room_area_m2 = shell
        .rooms()
        .filter(|r| !before.contains(&r.id.0))
        .map(|r| (r.area_half_m2 / 2) as u32)
        .max()
        .unwrap_or(0);
    let length_m = (a.to.x_m - a.from.x_m).abs().max((a.to.y_m - a.from.y_m).abs()) as u32;
    let mut after = w.site.clone();
    after.store(&shell, &mut g.state.chain.build.ids.clone());
    let st = &g.state.chain.build;
    // The session's base: the site before the session, the site as it is if
    // there is no session yet, nothing for a new site.
    let base = if w.created { None } else { st.drafts.get(&w.id).cloned().unwrap_or_else(|| Some(w.site.clone())) };
    let now = if w.created { Cents::ZERO } else { cost::draft_cost(g.content(), base.as_ref(), &w.site) };
    let then = cost::draft_cost(g.content(), base.as_ref(), &after);
    let view = BuildPreviewView {
        implemented: true,
        length_m,
        room_area_m2,
        cost: Cents(then.0 - now.0),
        findings: findings(g, &after).into_iter().map(|f| f.finding).collect(),
    };
    Ok(serde_json::to_value(view).expect("views serialize"))
}
