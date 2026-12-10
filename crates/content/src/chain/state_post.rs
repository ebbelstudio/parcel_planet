//! Track O: the state post of each state, its start network and timetable
//! (`balance/state_post.ron`). Start values from the spec, section
//! "Staatspost".

use crate::ContentSet;
use crate::load::Ctx;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/state_post.ron";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatePostBalance {
    pub start_capital_cents: i64,
    /// Citizens per counter in rented shops (about 1500).
    pub citizens_per_counter: u32,
    /// Citizens per street mailbox.
    pub citizens_per_mailbox: u32,
    /// The state pays only when the cash falls below this.
    pub aid_below_cents: i64,
    pub start_network: StartNetwork,
    pub timetable: Timetable,
}

/// From how many citizens a town gets which site at the start.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartNetwork {
    /// A site with sorting at the edge of town (8000).
    pub sorting_from_citizens: u32,
    /// A post office at the market (4000).
    pub post_office_from_citizens: u32,
    /// Below the sorting size: a small site for delivery.
    pub delivery_site_below_citizens: u32,
}

/// The six rows of the timetable of the spec.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Timetable {
    /// Emptying of counters and mailboxes, once a day (local minute).
    pub collect_minute: u16,
    /// Pick-up at ramps, once a day.
    pub ramp_pickup_minute: u16,
    /// One night shift of sorting.
    pub sorting_shift_start_minute: u16,
    pub sorting_shift_minutes: u16,
    /// One line truck per connection a day.
    pub line_departure_minute: u16,
    /// One tour per district a day; weekdays as a bit set, Monday = bit 0.
    pub delivery_start_minute: u16,
    pub delivery_weekdays: u8,
    /// Price tier of its services (`content/parcels/price_tiers`).
    pub price_tier: String,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> StatePostBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let s = &c.chain.state_post;
    let t = &s.timetable;
    for (field, m) in [
        ("collect_minute", t.collect_minute),
        ("ramp_pickup_minute", t.ramp_pickup_minute),
        ("sorting_shift_start_minute", t.sorting_shift_start_minute),
        ("line_departure_minute", t.line_departure_minute),
        ("delivery_start_minute", t.delivery_start_minute),
    ] {
        if m >= 24 * 60 {
            ctx.file_error(FILE, field, "a minute of the day is below 1440");
        }
    }
    if t.delivery_weekdays == 0 || t.delivery_weekdays >= 1 << 7 {
        ctx.file_error(FILE, "delivery_weekdays", "seven bits, at least one set");
    }
    if !c.price_tiers.keys().any(|k| k.as_str() == t.price_tier) {
        ctx.file_error(FILE, "price_tier", format!("unknown price tier {}", t.price_tier));
    }
    let n = &s.start_network;
    if !(n.sorting_from_citizens >= n.post_office_from_citizens
        && n.post_office_from_citizens >= s.citizens_per_counter
        && s.citizens_per_counter > 0
        && s.citizens_per_mailbox > 0)
    {
        ctx.file_error(
            FILE,
            "start_network",
            "needs sorting >= post office >= citizens per counter > 0",
        );
    }
    if s.start_capital_cents <= 0 || s.aid_below_cents < 0 {
        ctx.file_error(FILE, "start_capital_cents", "capital > 0, aid threshold >= 0");
    }
}
