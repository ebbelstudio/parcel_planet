//! Deterministic building blocks shared by every generator and simulation.
//!
//! Engine crate: no game knowledge and no dependency on game crates
//! (guard: `crates/guards/tests/workspace.rs`). Integer arithmetic only, so
//! the same seed gives the same numbers on every platform. Changing any
//! sequence here changes every world, town and replay built on it, so the
//! reference values in the tests must never change.

#![deny(clippy::float_arithmetic)]

pub mod hash;
pub mod rng;
pub mod trig;

pub use hash::{fnv1a, mix, roll, roll_below, splitmix64};
pub use rng::{SplitStream, Xoshiro};
