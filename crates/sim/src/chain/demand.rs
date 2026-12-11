//! Track A (Spur A), section S1: why shipments are sent: orders, contacts, gifts, choice of the service.
//!
//! Owned by track A. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::CitizenId;
use protocol::{EventId, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Save format of this track's state. Raise it by one whenever
/// `DemandState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track A. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemandState {
    /// Contacts of each citizen (three to six), filled at world generation.
    pub contacts: BTreeMap<CitizenId, Vec<CitizenId>>,
}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// Once at world generation, after the citizens exist: contacts.
pub(crate) fn world_generated(_g: &mut Game, _out: &mut Out) {}
