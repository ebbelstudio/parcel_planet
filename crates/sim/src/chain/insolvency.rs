//! Track O (Spur O), section S8: insolvency of firms: state aid, liquidation,
//! auction of what is left (Entscheidungen 66 and 97).
//!
//! Owned by track O. Only this file, its data and its texts change when
//! the track fills its bodies; names and fields are the contract of track 0
//! (`protocol::chain::OWNERS`, `docs/katalog.md`). Every command of a firm
//! in `InsolvencyState::liquidated` is refused centrally in `chain::apply`
//! and in `Game::try_apply` with `command.firm_liquidated`.

use super::Out;
use crate::game::Game;
use crate::invariants::InvariantViolation;
use protocol::{EventId, FirmId, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Save format of this track's state. Raise it by one whenever
/// `InsolvencyState` changes shape; the save format of the game follows.
pub const FORMAT: u16 = 0;

/// State of the insolvency part of track O. Part of the save game and the
/// checksum.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InsolvencyState {
    /// Firms that were wound up; they can no longer act.
    pub liquidated: BTreeSet<FirmId>,
}

/// True when the firm was wound up.
pub(crate) fn is_liquidated(g: &Game, firm: FirmId) -> bool {
    g.state.chain.insolvency.liquidated.contains(&firm)
}

/// Every tick.
pub(crate) fn step(_g: &mut Game, _tick: Tick, _out: &mut Out) {}

/// At the start of each day, after `day.started` (`day_event`): balances
/// below zero, state aid, liquidation, auctions.
pub(crate) fn start_day(_g: &mut Game, _tick: Tick, _day_event: EventId, _out: &mut Out) {}

/// Self-checks of this part (codes in `crate::invariants::RULES`).
pub(crate) fn check(_g: &Game, _out: &mut Vec<InvariantViolation>) {}
