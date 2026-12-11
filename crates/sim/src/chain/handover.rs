//! Track I (Spur I), section S7: handover of shipments between firms, agreements, liability.
//!
//! Owned by track I. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out, not_implemented, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::FirmAgreementsView;
use protocol::{Cents, EventId, FirmId, Reject, Tick};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `HandoverState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track I. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandoverState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `handover.agree`.
pub(crate) fn cmd_handover_agree(
    _g: &mut Game,
    _cx: &mut Cx,
    _partner: FirmId,
    _rate: Cents,
    _penalty_lost: Cents,
    _penalty_late: Cents,
    _notice_days: u16,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `query.firm.agreements`.
pub(crate) fn query_firm_agreements(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<FirmAgreementsView>(args, &["firm"])
}

// Events of this track: `handover.done`, `handover.agreed`.
