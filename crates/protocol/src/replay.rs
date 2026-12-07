//! Game settings and replays.
//!
//! Replay = settings (with seed) + content checksum + all commands. Playing it
//! back must produce the same state checksum at every recorded checkpoint.

use crate::command::CommandEnvelope;
use crate::ids::SetupId;
use crate::units::Tick;
use serde::{Deserialize, Serialize};

/// Everything needed to create a game besides the content data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameSettings {
    /// Seed of the deterministic random generator.
    pub seed: u64,
    /// Setup preset from `content/setups/` (start capital, world wealth, size).
    pub setup: SetupId,
    /// Optional override of the number of citizens (tests, load test).
    #[serde(default)]
    pub citizens: Option<u32>,
    /// Optional override of the number of cities.
    #[serde(default)]
    pub cities: Option<u16>,
    /// Number of competing firms (players and AI), at least 1.
    #[serde(default = "default_firms")]
    pub firms: u32,
}

fn default_firms() -> u32 {
    1
}

/// Random seeds stay below this so that people can read and type them.
pub const MAX_RANDOM_SEED: u64 = 999_999_999_999;

impl GameSettings {
    /// A fresh seed for a new random world (1 ..= `MAX_RANDOM_SEED`).
    ///
    /// Taken from the operating system's hash keys and the clock, outside
    /// the simulation: the chosen seed is stored in the settings, so the
    /// world can always be rebuilt from it.
    pub fn random_seed() -> u64 {
        use std::hash::{BuildHasher, Hasher};
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        if let Ok(t) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            h.write_u128(t.as_nanos());
        }
        h.finish() % MAX_RANDOM_SEED + 1
    }

    pub fn new(seed: u64, setup: SetupId) -> Self {
        Self {
            seed,
            setup,
            citizens: None,
            cities: None,
            firms: 1,
        }
    }
}

/// State checksum after a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayCheckpoint {
    pub tick: Tick,
    pub checksum: u64,
}

/// Format version of replay files.
pub const REPLAY_FORMAT_VERSION: u16 = 1;

/// A recorded game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replay {
    pub format_version: u16,
    pub settings: GameSettings,
    /// Checksum of the content and balance data the game ran with.
    pub content_checksum: u64,
    /// All commands in execution order.
    pub commands: Vec<CommandEnvelope>,
    /// State checksums after selected ticks.
    pub checkpoints: Vec<ReplayCheckpoint>,
    /// Last simulated tick.
    pub end_tick: Tick,
}

impl Replay {
    pub fn new(settings: GameSettings, content_checksum: u64) -> Self {
        Self {
            format_version: REPLAY_FORMAT_VERSION,
            settings,
            content_checksum,
            commands: Vec::new(),
            checkpoints: Vec::new(),
            end_tick: Tick::ZERO,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_seeds_are_typable_and_vary() {
        let seeds: std::collections::BTreeSet<u64> =
            (0..50).map(|_| GameSettings::random_seed()).collect();
        assert!(seeds.len() > 45);
        assert!(seeds.iter().all(|s| (1..=MAX_RANDOM_SEED).contains(s)));
    }
}
