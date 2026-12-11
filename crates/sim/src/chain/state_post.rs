//! Track O (Spur O), section S8: the state post as AI firm: profile, start network, timetable, state aid, liquidation.
//!
//! Owned by track O. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::{CountryId, FirmId};
use protocol::{EventId, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `StatePostState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track O. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatePostState {
    /// The state post of each country.
    pub state_posts: BTreeMap<CountryId, FirmId>,
}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// Once at world generation: state posts and their start networks.
pub(crate) fn world_generated(_g: &mut Game, _out: &mut Out) {}
