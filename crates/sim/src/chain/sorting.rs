//! Track E (Spur E), section S4: sorting plan, scanner failures, manual check, chutes (uses engine/flow).
//!
//! Owned by track E. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out, not_implemented, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{ChuteAssignment, SortplanView};
use protocol::{EventId, Reject, SiteId, Tick};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `SortingState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track E. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortingState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `sortplan.set`.
pub(crate) fn cmd_sortplan_set(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _chutes: &[ChuteAssignment],
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `query.site.sortplan`.
pub(crate) fn query_site_sortplan(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<SortplanView>(args, &["site"])
}

// Events of this track: `parcel.scanned`, `parcel.missorted`, `parcel.sorted`, `sortplan.changed`.
