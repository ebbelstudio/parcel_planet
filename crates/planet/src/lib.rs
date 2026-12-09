//! Planet generator: the coarse grid of the world.
//!
//! The planet is a cube sphere with an equi-angular grid on each face. One
//! pass over that grid builds plates, heights, climate, rivers, biomes,
//! countries, cities and roads from the world seed. Integer arithmetic only,
//! so every platform builds the same planet.

// The index of a neighbour is its direction, so loops over it stay explicit.
#![allow(clippy::needless_range_loop)]

pub mod borders;
pub mod chart;
pub mod cube;
pub mod fine;
pub mod generate;
pub mod globe;
pub mod network;
pub mod noise;
pub mod rng;
pub mod site;

pub use cube::{Grid, NONE, UNIT, V3};
pub use generate::{Biome, City, Params, World, generate};
