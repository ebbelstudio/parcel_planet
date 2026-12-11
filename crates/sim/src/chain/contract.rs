//! Track I (Spur I), section S7: contracts of the state post and other firms for legs of the chain.
//!
//! Owned by track I. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Cx, Out, Penalties, not_implemented, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{ContractLeg, ContractListView, ContractUnit, TimeWindow};
use protocol::{Cents, ContractId, EventId, Reject, Tick};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `ContractState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track I. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `contract.offer`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_contract_offer(
    _g: &mut Game,
    _cx: &mut Cx,
    _leg: ContractLeg,
    _window: TimeWindow,
    _unit: ContractUnit,
    _parcels: u32,
    _payment: Cents,
    _penalties: Penalties,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `contract.accept`.
pub(crate) fn cmd_contract_accept(
    _g: &mut Game,
    _cx: &mut Cx,
    _contract: ContractId,
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `query.contract.list`.
pub(crate) fn query_contract_list(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<ContractListView>(args, &[])
}

// Events of this track: `contract.offered`, `contract.accepted`.
