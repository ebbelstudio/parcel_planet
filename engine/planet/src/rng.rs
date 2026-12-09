//! Small deterministic random numbers, from the engine crate `det`.

pub use det::splitmix64;

/// One random stream per generator step, so that a change in one step does
/// not shift the numbers of the others.
pub type Rng = det::SplitStream;
