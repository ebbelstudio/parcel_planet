//! Track K (Spur K), section B1: free building in the game: walls, rooms, floors, openings, yards, parts, templates (uses engine/buildkit).
//!
//! Owned by track K. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out, not_implemented, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{BuildOn, BuildPreviewView, GridPoint, PaintScope, PartCell, SiteCheckView};
use protocol::{
    BlueprintId, EventId, FloorNo, GridPartId, LotRect, OpeningKindId, PartNo, Reject, RoomId,
    RoomKindId, SiteId, Tick, WallId, WallKindId, YardKindId,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `BuildState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track K. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `build.wall`.
pub(crate) fn cmd_build_wall(
    _g: &mut Game,
    _cx: &mut Cx,
    _on: BuildOn,
    _floor: FloorNo,
    _from: GridPoint,
    _to: GridPoint,
    _kind: &WallKindId,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `build.remove_wall`.
pub(crate) fn cmd_build_remove_wall(
    _g: &mut Game,
    _cx: &mut Cx,
    _wall: WallId,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `build.room_kind`.
pub(crate) fn cmd_build_room_kind(
    _g: &mut Game,
    _cx: &mut Cx,
    _room: RoomId,
    _kind: &RoomKindId,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `build.opening`.
pub(crate) fn cmd_build_opening(
    _g: &mut Game,
    _cx: &mut Cx,
    _wall: WallId,
    _at_m: u16,
    _kind: &OpeningKindId,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `build.floor`.
pub(crate) fn cmd_build_floor(_g: &mut Game, _cx: &mut Cx, _site: SiteId) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `build.yard`.
pub(crate) fn cmd_build_yard(
    _g: &mut Game,
    _cx: &mut Cx,
    _on: BuildOn,
    _rect: LotRect,
    _kind: &YardKindId,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `build.floor_height`.
pub(crate) fn cmd_build_floor_height(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _floor: FloorNo,
    _height_m: u8,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `site.auto_fit`.
pub(crate) fn cmd_site_auto_fit(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _room: Option<RoomId>,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `grid.place`.
pub(crate) fn cmd_grid_place(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _part: &GridPartId,
    _at: PartCell,
    _quarter_turns: u8,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `grid.remove`.
pub(crate) fn cmd_grid_remove(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _part: PartNo,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `grid.rotate`.
pub(crate) fn cmd_grid_rotate(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _part: PartNo,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `grid.move`.
pub(crate) fn cmd_grid_move(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _part: PartNo,
    _to: PartCell,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `grid.draw_line`.
pub(crate) fn cmd_grid_draw_line(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _part: &GridPartId,
    _from: PartCell,
    _to: PartCell,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `grid.apply_blueprint`.
pub(crate) fn cmd_grid_apply_blueprint(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _blueprint: &BlueprintId,
    _at: PartCell,
    _quarter_turns: u8,
) -> Result<(), Reject> {
    Err(not_implemented())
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
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _name: &str,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `build.confirm`: pay for the draft and build it.
pub(crate) fn cmd_build_confirm(_g: &mut Game, _cx: &mut Cx, _on: BuildOn) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `build.cancel`: throw the draft away.
pub(crate) fn cmd_build_cancel(_g: &mut Game, _cx: &mut Cx, _on: BuildOn) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `query.site.check`.
pub(crate) fn query_site_check(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<SiteCheckView>(args, &["site"])
}

/// `query.build.preview`.
pub(crate) fn query_build_preview(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<BuildPreviewView>(args, &["floor"])
}

// Events of this track: `build.wall_built`, `build.wall_removed`, `build.room_changed`, `build.opening_built`, `build.floor_added`, `build.yard_built`, `build.floor_height_changed`, `site.fitted`, `grid.part_placed`, `grid.part_removed`, `grid.part_rotated`, `grid.part_moved`, `grid.line_drawn`, `grid.blueprint_applied`, `site.painted`, `site.template_saved`.
