//! Deterministic simulation of Parcel Planet.
//!
//! - Fixed time step (`balance/time.ron`), integer arithmetic only.
//! - Own random generator; citizen decisions use stateless rolls, so the
//!   order of processing never changes the result.
//! - Changes only through commands (`Game::apply`), consequences as events.
//! - Citizens in column storage, driven by an event queue (calendar wheel).
//!
//! No dependency on Bevy, graphics or network.
#![deny(clippy::float_arithmetic)]

pub mod buses;
pub mod cars;
pub mod citizens;
pub mod clock;
pub mod customs;
pub mod estate;
mod game;
pub mod invariants;
pub mod land;
pub mod license;
pub mod localtime;
mod query;
mod query_globe;
mod query_blueprint;
mod query_grid;
mod query_lots;
mod query_roads;
mod query_walks;
mod queue;
pub mod rng;
pub mod roads;
pub mod score;
pub mod terrain;
pub mod town;
pub mod traffic;
pub mod trig;
pub mod walkways;
pub mod pedestrians;
pub mod parking;
pub mod weather;
pub mod world;

pub use game::{Firm, Game, GameError, Ledger, SAVE_FORMAT_VERSION, State, VehicleRecord};
pub use invariants::{InvariantViolation, RULES};
pub use query::QueryError;
