//! Track G (Spur G), section S5: the firm network and its routing tables.
//!
//! Owned by track G. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Out, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{FirmNetworkView, RouteTableView};
use protocol::{EventId, Tick};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `NetworkState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track G. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NetworkState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `query.firm.network`.
pub(crate) fn query_firm_network(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<FirmNetworkView>(args, &["firm"])
}

/// `query.route.table`.
pub(crate) fn query_route_table(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<RouteTableView>(args, &["site"])
}
