//! Track A: how many shipments citizens, businesses and authorities send
//! (`balance/demand.ron`). Values are placeholders until track A tunes them.

use crate::ContentSet;
use crate::load::Ctx;
use protocol::chain::Occasion;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/demand.ron";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandBalance {
    /// Shipments a day per 1000 citizens, by occasion.
    pub citizens_per_1000_per_day: Vec<OccasionRate>,
    /// Shipments a day per 1000 businesses, by occasion.
    pub businesses_per_1000_per_day: Vec<OccasionRate>,
    /// Shipments a day per 1000 authorities, by occasion.
    pub authorities_per_1000_per_day: Vec<OccasionRate>,
    /// Factor on all rates by wealth level, in permille; index is the level.
    pub wealth_factor_permille: Vec<u32>,
}

/// Rate of one occasion (`protocol::chain::Occasion::KINDS`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OccasionRate {
    pub occasion: String,
    pub per_day: u32,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> DemandBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let d = &c.chain.demand;
    for (field, rates) in [
        ("citizens_per_1000_per_day", &d.citizens_per_1000_per_day),
        ("businesses_per_1000_per_day", &d.businesses_per_1000_per_day),
        ("authorities_per_1000_per_day", &d.authorities_per_1000_per_day),
    ] {
        for r in rates {
            if !Occasion::KINDS.contains(&r.occasion.as_str()) {
                ctx.file_error(
                    FILE,
                    field,
                    format!(
                        "unknown occasion {}; known: {}",
                        r.occasion,
                        Occasion::KINDS.join(", ")
                    ),
                );
            }
        }
    }
    if d.wealth_factor_permille.is_empty() {
        ctx.file_error(FILE, "wealth_factor_permille", "needs one factor per wealth level");
    }
}
