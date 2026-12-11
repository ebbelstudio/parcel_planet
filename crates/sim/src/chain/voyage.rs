//! Track H (Spur H), section S6, S7: public shipping line, railway and airline: timetables and booked places.
//!
//! Owned by track H. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out, not_implemented, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{TransportMode, VoyageListView};
use protocol::{EventId, Reject, Tick, VoyageId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `VoyageState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track H. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoyageState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `slot.book`.
pub(crate) fn cmd_slot_book(
    _g: &mut Game,
    _cx: &mut Cx,
    _mode: TransportMode,
    _voyage: VoyageId,
    _slots: u16,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `query.voyage.list`.
pub(crate) fn query_voyage_list(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<VoyageListView>(args, &[])
}

// Events of this track: `voyage.departed`, `voyage.arrived`, `slot.booked`.
