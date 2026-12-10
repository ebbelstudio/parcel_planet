//! Track C (Spur C), section S3: pickup and delivery tours: stop list, cargo space, driver, carrying.
//!
//! Owned by track C. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`).

pub mod cargo;
pub mod district;
pub mod timing;

use super::{Cx, Out, not_implemented, stub};
use crate::game::Game;
use crate::invariants::InvariantViolation;
use crate::query::QueryError;
use protocol::chain::{TourInfoView, TourStop};
use protocol::{EventId, Reject, Tick, TourId};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Save format of this track's state. Raise it by one whenever
/// `TourState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of track C. Part of the save game and the checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TourState {}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`).
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this track (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}

/// `route.set`.
pub(crate) fn cmd_route_set(
    _g: &mut Game,
    _cx: &mut Cx,
    _tour: TourId,
    _stops: &[TourStop],
) -> Result<(), Reject> {
    Err(not_implemented())
}

/// `query.tour.info`.
pub(crate) fn query_tour_info(_g: &Game, args: &Value) -> Result<Value, QueryError> {
    stub::<TourInfoView>(args, &["tour"])
}

// Events of this track: `parcel.collected`, `tour.started`, `tour.stop_done`, `tour.ended`, `route.changed`.

/// Content of the repository, loaded once for the unit tests of the track.
#[cfg(test)]
pub(crate) fn test_content() -> std::sync::Arc<content::ContentSet> {
    static C: std::sync::OnceLock<std::sync::Arc<content::ContentSet>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        std::sync::Arc::new(content::ContentSet::load_repo_default().expect("repository content loads").content)
    })
    .clone()
}
