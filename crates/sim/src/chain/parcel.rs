//! Track A (Spur A), section S1: shipment, occasion, `parcel.trace`, self-checks of the shipment.
//!
//! Owned by track A. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

use super::{Out, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{ChainStatsView, CitizenParcelsView, ParcelListView, ParcelTraceView};
use protocol::{EventId, Tick};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `ParcelState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track A. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParcelState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `query.parcel.trace`.
pub(crate) fn query_parcel_trace(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<ParcelTraceView>(args, &["parcel"])
}

/// `query.parcel.list`.
pub(crate) fn query_parcel_list(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<ParcelListView>(args, &[])
}

/// `query.citizen.parcels`.
pub(crate) fn query_citizen_parcels(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<CitizenParcelsView>(args, &["citizen"])
}

/// `query.chain.stats`.
pub(crate) fn query_chain_stats(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<ChainStatsView>(args, &[])
}

// Events of this track: `parcel.created`, `parcel.lost`.
