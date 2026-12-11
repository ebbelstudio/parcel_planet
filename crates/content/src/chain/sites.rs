//! Track B: values of sites, counters and staff (`balance/sites.ron`).

use crate::ContentSet;
use crate::load::Ctx;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/sites.ron";

/// Values of `balance/sites.ron`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitesBalance {
    /// Opening hours of a kiosk or shop that rents out a counter.
    pub operator_hours: Vec<protocol::chain::Shift>,
    /// Hours a rented shop or own site starts with.
    pub default_hours: Vec<protocol::chain::Shift>,
    /// Store cells behind a rented counter.
    pub kiosk_store_cells: u32,
    pub counter_commission_cents: i64,
    pub pickup_commission_cents: i64,
    pub shop_rent_cents_per_m2_day: i64,
    pub counter_wage_cents_per_day: i64,
    pub service_seconds_by_tier: Vec<TierSeconds>,
    pub service_seconds_by_add_on: Vec<AddOnSeconds>,
    pub queue_patience_minutes: u32,
    pub queue_left_loyalty: u32,
    pub pickup_days: u32,
    /// Store cells per parcel tier; letters by `letters_per_cell`.
    pub store_cells_by_tier: Vec<TierCells>,
    pub letters_per_cell: u32,
    /// Compartments of one locker module per tier.
    pub locker_compartments: Vec<TierCount>,
    /// Letters a mailbox holds.
    pub mailbox_letters: u32,
    /// What a site needs for each role (table "Rollen aus dem Inhalt").
    pub roles: RoleNeeds,
}

/// Thresholds of the table "Rollen aus dem Inhalt" (K-55).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoleNeeds {
    /// Sorting: destinations of the sorter at least.
    pub sorting_min_targets: u16,
    /// Letters: compartments of the letter line at least.
    pub letters_min_targets: u16,
    /// Delivery: delivery vehicles at the site at least.
    pub delivery_min_vehicles: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierSeconds {
    pub tier: protocol::ParcelTierId,
    pub seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AddOnSeconds {
    pub add_on: protocol::AddOnId,
    pub seconds: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierCells {
    pub tier: protocol::ParcelTierId,
    pub cells: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TierCount {
    pub tier: protocol::ParcelTierId,
    pub count: u32,
}

impl SitesBalance {
    /// Problems with the values (negative money, zero patience, bad hours).
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for (name, v) in [
            ("counter_commission_cents", self.counter_commission_cents),
            ("pickup_commission_cents", self.pickup_commission_cents),
            ("shop_rent_cents_per_m2_day", self.shop_rent_cents_per_m2_day),
            ("counter_wage_cents_per_day", self.counter_wage_cents_per_day),
        ] {
            if v < 0 {
                out.push(format!("{name} must not be negative"));
            }
        }
        if self.queue_patience_minutes == 0 {
            out.push("queue_patience_minutes must be at least 1".into());
        }
        if self.kiosk_store_cells == 0 {
            out.push("kiosk_store_cells must be at least 1".into());
        }
        if self.letters_per_cell == 0 || self.mailbox_letters == 0 {
            out.push("letters_per_cell and mailbox_letters must be at least 1".into());
        }
        if self.store_cells_by_tier.iter().any(|t| t.cells == 0) {
            out.push("store_cells_by_tier must be at least 1".into());
        }
        if self.pickup_days == 0 {
            out.push("pickup_days must be at least 1".into());
        }
        for (name, hours) in [
            ("operator_hours", &self.operator_hours),
            ("default_hours", &self.default_hours),
        ] {
            if hours.is_empty() || !hours_valid(hours) {
                out.push(format!("{name} must be valid hours"));
            }
        }
        out
    }
}

/// Hours are valid when every window starts within the day, lasts 1 to
/// 1440 minutes and names at least one weekday.
pub fn hours_valid(hours: &[protocol::chain::Shift]) -> bool {
    hours
        .iter()
        .all(|h| h.start_minute < 1440 && h.minutes > 0 && h.minutes <= 1440 && h.weekdays != 0)
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> SitesBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    for problem in c.chain.sites.problems() {
        ctx.file_error(FILE, "sites", problem);
    }
}
