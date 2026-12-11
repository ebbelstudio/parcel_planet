//! The house library is the engine crate `housekit`; its items keep their
//! old paths here (`procgen::building::Design`, `crate::building::Facade`).
//! The game's own part: where its house descriptions lie.

pub use housekit::*;

/// The reference houses of the game, `assets/pipeline/houses/` under
/// `root`, by id, sorted.
pub fn templates(root: &std::path::Path) -> Vec<(String, Spec)> {
    housekit::templates(&root.join("assets/pipeline/houses"))
}
