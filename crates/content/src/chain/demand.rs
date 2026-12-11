//! Track A: why and how many shipments citizens, businesses and
//! authorities send, contacts, and how a sender chooses the service
//! (`balance/demand.ron`).

use crate::ContentSet;
use crate::load::Ctx;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/demand.ron";

/// Text keys of this track (`locales/*/chain_a.ftl`): occasions, states,
/// labels, conditions of the goods, and why an occasion lapsed. Queries
/// return names; the client shows them with these keys.
pub const TEXT_KEYS: &[&str] = &[
    "chain-a-occasion-order",
    "chain-a-occasion-return",
    "chain-a-occasion-gift",
    "chain-a-occasion-private_mail",
    "chain-a-occasion-invoice",
    "chain-a-occasion-notice",
    "chain-a-occasion-restock",
    "chain-a-state-created",
    "chain-a-state-accepted",
    "chain-a-state-in_transit",
    "chain-a-state-at_customs",
    "chain-a-state-out_for_delivery",
    "chain-a-state-delivered",
    "chain-a-state-returned",
    "chain-a-state-lost",
    "chain-a-state-seized",
    "chain-a-label-printed",
    "chain-a-label-handwritten",
    "chain-a-label-damaged",
    "chain-a-condition-intact",
    "chain-a-condition-damaged",
    "chain-a-condition-spoiled",
    "chain-a-lapsed-no_route",
    "chain-a-lapsed-no_money",
];


/// Keith, 10.12.2026: every citizen has three to six contacts.
pub const CONTACTS_MIN: u8 = 3;
pub const CONTACTS_MAX: u8 = 6;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandBalance {
    /// Fewest and most contacts a citizen has (3 to 6).
    pub contacts_min: u8,
    pub contacts_max: u8,
    /// Where contacts live, in permille: own town, own country, abroad.
    /// Sums to 1000.
    pub contact_scope_permille: [u32; 3],
    /// Occasions a day per 1000 citizens, by wealth level (poor, middle,
    /// wealthy). The citizen is the sender (gift, private mail) or the
    /// recipient (order, invoice, notice). At most 1000.
    pub gift_per_1000: [u32; 3],
    pub private_mail_per_1000: [u32; 3],
    pub order_per_1000: [u32; 3],
    pub invoice_per_1000: [u32; 3],
    pub notice_per_1000: [u32; 3],
    /// Share of delivered orders that come back, in permille.
    pub return_permille: u32,
    /// Size of parcels by occasion (`content/parcels/tiers`), in permille;
    /// each list sums to 1000. Letters are always `letter`.
    pub gift_tiers_permille: Vec<(String, u32)>,
    pub order_tiers_permille: Vec<(String, u32)>,
    /// Chance of each add-on by occasion, in permille. Letters only take
    /// `express`.
    pub gift_add_ons_permille: Vec<(String, u32)>,
    pub order_add_ons_permille: Vec<(String, u32)>,
    pub letter_add_ons_permille: Vec<(String, u32)>,
    /// Occasions arise in this window of local time: first minute after
    /// midnight and length in minutes.
    pub window_start_minute: u32,
    pub window_minutes: u32,
    /// Weights of the choice of the service, in permille; sum to 1000.
    /// Businesses and authorities use only price and reputation
    /// (Keith, 10.12.2026, question 3).
    pub weight_price: u32,
    pub weight_reputation: u32,
    pub weight_loyalty: u32,
    pub weight_detour: u32,
    /// Power on the score before the roll: higher means the best service
    /// wins more often.
    pub choice_sharpness: u32,
    /// A detour of this many metres halves the detour score.
    pub detour_half_m: u32,
    /// Reputation of a firm and loyalty of a citizen at the start, permille.
    pub reputation_start_permille: u32,
    pub loyalty_start_permille: u32,
    /// Days a finished shipment stays in the state with its trace
    /// (Keith, 10.12.2026, question 10: 30).
    pub keep_days: u32,
    /// Most rows `parcel.list` returns.
    pub list_limit: u32,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> DemandBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let d = &c.chain.demand;
    if d.contacts_min < CONTACTS_MIN || d.contacts_max > CONTACTS_MAX || d.contacts_min > d.contacts_max
    {
        ctx.file_error(
            FILE,
            "contacts_min",
            format!("contacts must lie in {CONTACTS_MIN}..={CONTACTS_MAX} with min <= max"),
        );
    }
    if d.contact_scope_permille.iter().sum::<u32>() != 1000 {
        ctx.file_error(FILE, "contact_scope_permille", "must sum to 1000");
    }
    for (field, rates) in [
        ("gift_per_1000", &d.gift_per_1000),
        ("private_mail_per_1000", &d.private_mail_per_1000),
        ("order_per_1000", &d.order_per_1000),
        ("invoice_per_1000", &d.invoice_per_1000),
        ("notice_per_1000", &d.notice_per_1000),
    ] {
        if rates.iter().any(|&r| r > 1000) {
            ctx.file_error(FILE, field, "at most 1000 per 1000 citizens a day");
        }
    }
    if d.order_per_1000[0] > d.order_per_1000[1] || d.order_per_1000[1] > d.order_per_1000[2] {
        ctx.file_error(FILE, "order_per_1000", "must not fall from poor to wealthy");
    }
    if d.return_permille > 1000 {
        ctx.file_error(FILE, "return_permille", "at most 1000");
    }
    for (field, list) in [
        ("gift_tiers_permille", &d.gift_tiers_permille),
        ("order_tiers_permille", &d.order_tiers_permille),
    ] {
        if list.iter().map(|(_, p)| p).sum::<u32>() != 1000 {
            ctx.file_error(FILE, field, "must sum to 1000");
        }
        for (tier, _) in list {
            if !c.parcel_tiers.keys().any(|t| t.as_str() == tier) || tier == "letter" {
                ctx.file_error(FILE, field, format!("unknown parcel tier {tier}"));
            }
        }
    }
    for (field, list) in [
        ("gift_add_ons_permille", &d.gift_add_ons_permille),
        ("order_add_ons_permille", &d.order_add_ons_permille),
        ("letter_add_ons_permille", &d.letter_add_ons_permille),
    ] {
        for (a, p) in list {
            if !c.add_ons.keys().any(|t| t.as_str() == a) {
                ctx.file_error(FILE, field, format!("unknown add-on {a}"));
            }
            if *p > 1000 {
                ctx.file_error(FILE, field, "at most 1000");
            }
        }
    }
    if d.letter_add_ons_permille.iter().any(|(a, _)| a != "express") {
        ctx.file_error(FILE, "letter_add_ons_permille", "letters only take express");
    }
    if d.window_minutes == 0 || d.window_start_minute + d.window_minutes > 24 * 60 {
        ctx.file_error(FILE, "window_minutes", "window must lie inside one day");
    }
    if d.weight_price + d.weight_reputation + d.weight_loyalty + d.weight_detour != 1000 {
        ctx.file_error(FILE, "weight_price", "choice weights must sum to 1000");
    }
    if d.choice_sharpness == 0 || d.choice_sharpness > 4 {
        ctx.file_error(FILE, "choice_sharpness", "must lie in 1..=4");
    }
    if d.detour_half_m == 0 {
        ctx.file_error(FILE, "detour_half_m", "must be above 0");
    }
    if d.reputation_start_permille > 1000 || d.loyalty_start_permille > 1000 {
        ctx.file_error(FILE, "reputation_start_permille", "at most 1000");
    }
    if d.keep_days == 0 {
        ctx.file_error(FILE, "keep_days", "must be above 0");
    }
    if d.list_limit == 0 {
        ctx.file_error(FILE, "list_limit", "must be above 0");
    }
}
