//! Track E (Spur E), section S4: containers: letter trays, roll cages, containers, letter line.
//!
//! Owned by track E. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out, not_implemented, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::UnitInfoView;
use protocol::{EventId, Reject, SiteId, Tick, UnitKindId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `UnitsState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track E. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitsState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `unit.buy`.
pub(crate) fn cmd_unit_buy(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _kind: &UnitKindId,
    _count: u16,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `query.unit.info`.
pub(crate) fn query_unit_info(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<UnitInfoView>(args, &["unit"])
}

// Events of this track: `unit.closed`, `unit.loaded`, `unit.unloaded`, `unit.bought`.
