//! Data of the shipment chain (`docs/specs/sendungskette.md`, section
//! "Daten"). One module per track: a track adds fields and checks in its own
//! file and never touches `lib.rs` or `load.rs`, which bring this module in
//! with one line each (`ContentSet::chain`, `ChainContent::text_keys`,
//! `chain::load`, `chain::validate`).
//!
//! | Module | Track | Files |
//! | --- | --- | --- |
//! | `demand` | A | `balance/demand.ron` |
//! | `sites` | B | `balance/sites.ron` |
//! | `delivery` | C | `balance/delivery.ron` |
//! | `units` | E | `content/units/` |
//! | `lines` | G | `balance/lines.ron` |
//! | `shipping` | H | `balance/shipping.ron` |
//! | `contracts` | I | `balance/contracts.ron` |
//! | `blueprints` | K | `content/blueprints/`, build values (`BuildContent`) |
//! | `state_post` | O | `balance/state_post.ron` |
//!
//! Rooms and walls (`content/rooms/`, `content/walls/`) belong to track J
//! and come with its own schema module.

pub mod blueprints;
pub mod contracts;
pub mod delivery;
pub mod demand;
pub mod lines;
pub mod shipping;
pub mod sites;
pub mod state_post;
pub mod units;

use crate::ContentSet;
use crate::load::Ctx;
use serde::Serialize;
use std::collections::BTreeSet;

/// All data of the chain.
#[derive(Clone, Debug, Default, Serialize)]
pub struct ChainContent {
    pub demand: demand::DemandBalance,
    pub delivery: delivery::DeliveryBalance,
    pub units: units::Units,
    pub shipping: shipping::ShippingBalance,
    pub blueprints: blueprints::Blueprints,
    pub state_post: state_post::StatePostBalance,
    pub sites: sites::SitesBalance,
    pub contracts: contracts::ContractsBalance,
    pub lines: lines::LinesBalance,
    pub build: blueprints::BuildContent,
}

impl ChainContent {
    /// Text keys the chain data refers to.
    pub fn text_keys(&self) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        keys.extend(demand::TEXT_KEYS.iter().map(|k| (*k).to_string()));
        keys.extend(self.units.values().map(|u| u.name_key.clone()));
        keys.extend(self.units.values().filter_map(|u| u.desc_key.clone()));
        keys.extend(self.blueprints.values().map(|b| b.name_key.clone()));
        keys.extend(self.build.text_keys());
        keys
    }
}

/// Read every file of the chain. Errors go to `ctx`; what failed to read
/// stays at its default so that all errors are reported in one run.
pub(crate) fn load(ctx: &mut Ctx<'_>) -> ChainContent {
    ChainContent {
        demand: demand::load(ctx),
        delivery: delivery::load(ctx),
        units: units::load(ctx),
        shipping: shipping::load(ctx),
        blueprints: blueprints::load(ctx),
        state_post: state_post::load(ctx),
        sites: sites::load(ctx),
        contracts: contracts::load(ctx),
        lines: lines::load(ctx),
        build: blueprints::load_build(ctx),
    }
}

/// Check values and references across the chain data.
pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    demand::validate(ctx, c);
    delivery::validate(ctx, c);
    units::validate(ctx, c);
    shipping::validate(ctx, c);
    blueprints::validate(ctx, c);
    state_post::validate(ctx, c);
    sites::validate(ctx, c);
    contracts::validate(ctx, c);
    lines::validate(ctx, c);
}
