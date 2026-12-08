//! Deterministic random numbers, from the engine crate `det`.

pub use det::{roll, roll_below, splitmix64};

/// Xoshiro256** generator for sequential use (world generation).
pub type Rng = det::Xoshiro;
