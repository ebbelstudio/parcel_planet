//! Shared data types of Parcel Planet.
//!
//! Everything that crosses a boundary between the simulation and the outside
//! world lives here: typed ids, commands, events with their cause, rejections,
//! query names and replays. All types serialize to JSON (tests, Claude) and to
//! compact binary via postcard (network, save games).
//!
//! Spec: `docs/specs/kommandos-und-events.md`.
#![deny(clippy::float_arithmetic)]

pub mod catalog;
pub mod command;
pub mod event;
pub mod hash;
pub mod ids;
pub mod reject;
pub mod replay;
pub mod units;

pub use command::{
    COMMAND_VERSION, Command, CommandEnvelope, CommandOutcome, LotFrame, LotRect, ServiceRef,
};
pub use event::{
    Account, Cause, CitizenActivity, Event, EventEnvelope, EventId, LicenseIssue, MoneyReason,
    TravelMode,
};
pub use ids::*;
pub use reject::{ArgValue, Reject, RejectCode};
pub use replay::{GameSettings, Replay, ReplayCheckpoint};
pub use units::{Cents, Tick};

/// Error codes of the game (`E-SIM-…`, `E-CLIENT-…`, …). Every program adds them to the
/// engine catalog at start: `telemetry::Catalog::add_codes(protocol::ERROR_CODES)`.
pub const ERROR_CODES: &str = include_str!("../error-codes.ron");

/// Encode any protocol value into the compact binary format.
pub fn to_binary<T: serde::Serialize>(value: &T) -> Result<Vec<u8>, postcard::Error> {
    postcard::to_stdvec(value)
}

/// Decode a value from the compact binary format.
pub fn from_binary<'a, T: serde::Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, postcard::Error> {
    postcard::from_bytes(bytes)
}
