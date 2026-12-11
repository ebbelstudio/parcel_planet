//! Track H (Spur H), section S6, S7: customs (`crate::customs`) and the foreign post office.
//!
//! Owned by track H. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::{EventId, Tick};
use serde::{Deserialize, Serialize};

/// Save format of this track's state. Raise it by one whenever
/// `BorderState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track H. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BorderState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

// Events of this track: `customs.arrived`, `customs.cleared`, `customs.seized`.
