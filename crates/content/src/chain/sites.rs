//! Track B: values of sites, counters and staff (`balance/sites.ron`).
//! Track B adds its fields here and in the file.

use crate::ContentSet;
use crate::load::Ctx;
use serde::{Deserialize, Serialize};

pub const FILE: &str = "balance/sites.ron";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitesBalance {}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> SitesBalance {
    ctx.read_single(FILE).map(|(v, _)| v).unwrap_or_default()
}

pub(crate) fn validate(_ctx: &mut Ctx<'_>, _c: &ContentSet) {}
