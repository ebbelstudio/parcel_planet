//! Town and traffic kit (engine crate, no game knowledge).
//!
//! Lays out towns (street net, blocks, plots, street names) on any ground
//! a game supplies through [`town::SiteGround`], and runs road traffic on
//! them: road graph with lanes and junctions, walkways, parking, cars,
//! buses and pedestrians. Deterministic and in integers only (decimetres,
//! fixed-point time), so a game simulation can run it in lockstep.
//! Parameters come from the game's data ([`params`]).
#![deny(clippy::float_arithmetic)]

pub mod buses;
pub mod params;
pub mod parking;
pub mod pedestrians;
pub mod roads;
pub mod town;
pub mod traffic;
pub mod walkways;

/// Deterministic random numbers, from the engine crate `det`.
pub mod rng {
    pub use det::{roll, roll_below, splitmix64};

    /// Xoshiro256** generator for sequential use (world generation).
    pub type Rng = det::Xoshiro;
}

/// Integer compass directions, from the engine crate `det`.
pub mod trig {
    pub use det::trig::*;
}
