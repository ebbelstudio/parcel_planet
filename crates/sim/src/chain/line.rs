//! Track G (Spur G), section S5: lines with timetable and cut-off, line trucks (uses engine/timetable).
//!
//! Owned by track G. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out, not_implemented};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::chain::{Departure, TransportMode};
use protocol::{CitizenId, EventId, LineId, Reject, SiteId, Tick, VehicleId};
use serde::{Deserialize, Serialize};

/// Save format of this track's state. Raise it by one whenever
/// `LineState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track G. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `line.set`. Takes the fields of the command one by one like every
/// other command of the chain.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_line_set(
    _g: &mut Game,
    _cx: &mut Cx,
    _line: Option<LineId>,
    _from: SiteId,
    _to: SiteId,
    _mode: TransportMode,
    _departures: &[Departure],
    _cutoff_minutes: u16,
    _vehicle: Option<VehicleId>,
    _driver: Option<CitizenId>,
) -> Result<(), Reject> {
    Err(not_implemented())
}

// Events of this track: `line.departed`, `line.arrived`, `line.changed`.
