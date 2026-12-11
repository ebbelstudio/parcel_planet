//! Track B (Spur B), section S2: posts and shifts staffed by citizens.
//!
//! Owned by track B. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out, not_implemented};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::chain::Shift;
use protocol::{EventId, PostId, Reject, SiteId, Tick};
use serde::{Deserialize, Serialize};

/// Save format of this track's state. Raise it by one whenever
/// `StaffState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track B. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaffState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `staff.hire`.
pub(crate) fn cmd_staff_hire(
    _g: &mut Game,
    _cx: &mut Cx,
    _site: SiteId,
    _post: PostId,
    _shift: Shift,
) -> Result<(), Reject> {
    Err(not_implemented())
}

// Events of this track: `staff.hired`.
