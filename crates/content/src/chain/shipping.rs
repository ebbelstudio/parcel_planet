//! Track H: the public shipping line, railway and airline with their
//! timetables and prices, and the wind that stops cranes
//! (`balance/shipping.ron`). Values are placeholders until track H tunes them.

use crate::ContentSet;
use crate::load::Ctx;
use protocol::chain::TransportMode;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/shipping.ron";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShippingBalance {
    /// One public carrier per mode other than road.
    pub carriers: Vec<PublicCarrier>,
    /// Wind from which cranes in ports and terminals stop.
    pub crane_stop_wind_kmh: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicCarrier {
    pub mode: TransportMode,
    /// Departures a week on each of its connections.
    pub departures_per_week: u16,
    /// Cut-off before a departure.
    pub cutoff_minutes: u16,
    /// Price of one slot (one container) per started 100 km.
    pub slot_cents_per_100km: i64,
    /// Handling of one container at a terminal.
    pub handling_cents: i64,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> ShippingBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let s = &c.chain.shipping;
    let mut seen = Vec::new();
    for p in &s.carriers {
        if p.mode == TransportMode::Road {
            ctx.file_error(FILE, "carriers", "there is no public carrier on the road");
        }
        if seen.contains(&p.mode) {
            ctx.file_error(FILE, "carriers", format!("{:?} appears twice", p.mode));
        }
        seen.push(p.mode);
        if p.departures_per_week == 0 || p.slot_cents_per_100km < 0 || p.handling_cents < 0 {
            ctx.file_error(FILE, "carriers", "departures must be > 0, prices >= 0");
        }
    }
    if s.crane_stop_wind_kmh == 0 {
        ctx.file_error(FILE, "crane_stop_wind_kmh", "must be greater than 0");
    }
}
