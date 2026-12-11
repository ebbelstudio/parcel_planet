//! Test worlds and test states of the shipment chain. Only with the feature
//! `testkit` (tests), never through commands or the test interface.
//!
//! A test world is a setup from `content/setups/chain.ron` with its fixed
//! seed. Each track adds the functions that set up its own state (for example
//! `with_site`, `with_parcels`) in its own file under `#[cfg(feature =
//! "testkit")]`; this file holds what all tracks share. What the worlds are
//! promised to contain is checked in `crates/sim/tests/chain_worlds.rs`.

use crate::game::{Game, GameError};
use content::ContentSet;
use protocol::{
    Account, COMMAND_VERSION, Cause, Cents, CityId, Command, CommandEnvelope, CommandOutcome,
    Event, FirmId, GameSettings, LotId, MoneyReason, Reject, SetupId,
};
use serde_json::json;
use std::sync::Arc;

/// Seed of `chain_city`: one town with 300 citizens (tracks A, B, C, K).
pub const CITY_SEED: u64 = 3;
/// Seed of `chain_two_cities`: two towns in one state (tracks G, O).
pub const TWO_CITIES_SEED: u64 = 1;
/// Seed of `chain_two_states`: two states with two towns each and ports
/// (tracks H, I).
pub const TWO_STATES_SEED: u64 = 1;
/// Seed of `chain_island`: a mainland state and an island state with no
/// land border, a port and an airport each (tracks H, S).
pub const ISLAND_SEED: u64 = 2;
/// Seed of `chain_three_states`: three states, the road between two of
/// them runs through the third (tracks H, S).
pub const THREE_STATES_SEED: u64 = 5;

/// An empty 48 × 32 m lot at the edge of the town of `chain_city`
/// (track K), as a drag `[x0, y0, x1, y1]` in metres for `lot.preview`.
pub const CITY_FREE_LOT: [i64; 4] = [-128, -128, -80, -96];

/// The three test worlds of the chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum World {
    City,
    TwoCities,
    TwoStates,
    Island,
    ThreeStates,
}

impl World {
    pub const ALL: [World; 5] = [
        World::City,
        World::TwoCities,
        World::TwoStates,
        World::Island,
        World::ThreeStates,
    ];

    pub fn setup(self) -> &'static str {
        match self {
            World::City => "chain_city",
            World::TwoCities => "chain_two_cities",
            World::TwoStates => "chain_two_states",
            World::Island => "chain_island",
            World::ThreeStates => "chain_three_states",
        }
    }

    pub fn seed(self) -> u64 {
        match self {
            World::City => CITY_SEED,
            World::TwoCities => TWO_CITIES_SEED,
            World::TwoStates => TWO_STATES_SEED,
            World::Island => ISLAND_SEED,
            World::ThreeStates => THREE_STATES_SEED,
        }
    }

    /// Settings of the world with its fixed seed and `firms` firms.
    pub fn settings(self, firms: u32) -> GameSettings {
        self.settings_with_seed(self.seed(), firms)
    }

    /// Settings of the world with another seed (seed search only).
    pub fn settings_with_seed(self, seed: u64, firms: u32) -> GameSettings {
        let mut s = GameSettings::new(seed, SetupId::new(self.setup()).expect("setup id"));
        s.firms = firms;
        s
    }

    /// A new game of the world.
    pub fn game(self, firms: u32, content: Arc<ContentSet>) -> Result<Game, GameError> {
        Ok(Game::new(self.settings(firms), content)?.0)
    }
}

/// An empty lot for `firm` in `city`, bought through `lot.preview` and
/// `lot.buy` like a player would (track K builds on it).
pub fn with_lot(
    game: &mut Game,
    firm: FirmId,
    city: CityId,
    drag: [i64; 4],
) -> Result<LotId, Reject> {
    let preview = game
        .query(
            "lot.preview",
            &json!({"firm": firm, "city": city, "drags": [drag]}),
        )
        .expect("lot.preview answers");
    let command: Command =
        serde_json::from_value(preview["command"].clone()).expect("preview names a command");
    let env = CommandEnvelope {
        version: COMMAND_VERSION,
        tick: game.tick(),
        firm,
        seq: 0,
        command,
    };
    match game.apply(&env) {
        CommandOutcome::Accepted { events } => Ok(events
            .iter()
            .find_map(|e| match e.event {
                Event::LotBought { lot, .. } => Some(lot),
                _ => None,
            })
            .expect("lot.buy reports lot.bought")),
        CommandOutcome::Rejected { reject } => Err(reject),
    }
}

/// Book money as a track would (`Game::book`); returns the events.
pub fn book(
    game: &mut Game,
    from: Account,
    to: Account,
    amount: Cents,
    reason: MoneyReason,
) -> Vec<Event> {
    let mut out = Vec::new();
    game.book(from, to, amount, reason, Cause::WorldGen, &mut out);
    out.into_iter().map(|(_, e)| e).collect()
}

/// Found a firm while the game runs (`Game::found_firm`); returns its id
/// and the events.
pub fn found_firm(
    game: &mut Game,
    name: &str,
    home_city: CityId,
    capital: Cents,
) -> (FirmId, Vec<Event>) {
    let (id, out) = game.found_firm(name.to_string(), home_city, capital, Cause::WorldGen);
    (id, out.into_iter().map(|(_, e)| e).collect())
}

/// Mark a firm as wound up (track O decides when; tests only).
pub fn liquidate(game: &mut Game, firm: FirmId) {
    game.state.chain.insolvency.liquidated.insert(firm);
}
