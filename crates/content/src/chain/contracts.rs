//! Track I: trust and contracts between firms (`balance/contracts.ron`,
//! Entscheidungen 61 to 75).

use crate::ContentSet;
use crate::load::Ctx;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/contracts.ron";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContractsBalance {
    /// Trust gained per fulfilled contract day.
    pub trust_per_fulfilled: i32,
    /// Trust lost per broken contract day (a positive number).
    pub trust_per_breached: i32,
    /// Open contracts a firm may hold at trust 0.
    pub start_open_limit: u16,
    /// Higher levels, ascending by `trust_from`.
    pub levels: Vec<TrustLevel>,
    /// Days a shipment may be overdue before it counts as lost.
    pub days_until_lost: u16,
    /// Days an offer stays open before `contract.expired`.
    pub offer_expiry_days: u16,
    /// Broken days in a row after which the client's contract ends.
    pub breached_days_until_cancel: u16,
}

/// From `trust_from` on, a firm may hold `open_limit` open contracts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrustLevel {
    pub trust_from: i32,
    pub open_limit: u16,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> ContractsBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let b = &c.chain.contracts;
    if b.trust_per_fulfilled <= 0 || b.trust_per_breached <= 0 {
        ctx.file_error(
            FILE,
            "trust_per_fulfilled",
            "trust steps are greater than 0",
        );
    }
    if b.start_open_limit == 0 {
        ctx.file_error(FILE, "start_open_limit", "at least one open contract");
    }
    let rising = b
        .levels
        .windows(2)
        .all(|w| w[0].trust_from < w[1].trust_from && w[0].open_limit < w[1].open_limit);
    if !rising
        || b.levels
            .first()
            .is_some_and(|l| l.trust_from <= 0 || l.open_limit <= b.start_open_limit)
    {
        ctx.file_error(FILE, "levels", "trust and limit rise from level to level");
    }
    if b.days_until_lost == 0 || b.offer_expiry_days == 0 || b.breached_days_until_cancel == 0 {
        ctx.file_error(FILE, "days_until_lost", "day counts are greater than 0");
    }
}
