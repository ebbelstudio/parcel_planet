//! Track C: times and risks of delivery (`balance/delivery.ron`). Values
//! are placeholders until track C tunes them.

use crate::ContentSet;
use crate::load::Ctx;
use protocol::ids::ParcelTierId;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/delivery.ron";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryBalance {
    /// Time at a counter for one shipment.
    pub serve_seconds_per_parcel: u32,
    /// Time to carry one shipment 10 m on foot.
    pub carry_seconds_per_10m: u32,
    /// Time at a door until it opens or the driver gives up.
    pub door_wait_seconds: u32,
    /// Chance a day that a shipment left on the doorstep is stolen.
    pub doorstep_theft_permille_per_day: u32,
    /// Chance that rain spoils a shipment left outside.
    pub rain_damage_permille: u32,
    /// What citizens expect from door to door, by parcel tier.
    pub expected_minutes: Vec<TierMinutes>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierMinutes {
    pub tier: ParcelTierId,
    pub minutes: u32,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> DeliveryBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let d = &c.chain.delivery;
    for (field, v) in [
        ("doorstep_theft_permille_per_day", d.doorstep_theft_permille_per_day),
        ("rain_damage_permille", d.rain_damage_permille),
    ] {
        if v > 1000 {
            ctx.file_error(FILE, field, "a permille is at most 1000");
        }
    }
    for t in &d.expected_minutes {
        if !c.parcel_tiers.contains_key(&t.tier) {
            ctx.file_error(FILE, "expected_minutes", format!("unknown parcel tier {}", t.tier));
        }
    }
}
