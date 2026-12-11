//! Track E: kinds of containers of the firms (`content/units/`): letter
//! crate, roll cage, container. Never goods of customers.

use crate::ContentSet;
use crate::load::Ctx;
use protocol::ids::UnitKindId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DIR: &str = "content/units";
pub const KIND: &str = "unit";

pub type Units = BTreeMap<UnitKindId, UnitKind>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitKind {
    pub id: UnitKindId,
    pub name_key: String,
    /// Short description for the player (tooltip).
    #[serde(default)]
    pub desc_key: Option<String>,
    /// Inside length, width and height.
    pub inner_cm: (u16, u16, u16),
    /// Weight when empty.
    pub empty_g: u32,
    /// Floor space it takes where it stands, length and width.
    pub footprint_cm: (u16, u16),
    /// Holds letters only (letter crate).
    #[serde(default)]
    pub letters_only: bool,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> Units {
    let entries = ctx.read_entries::<UnitKind>(DIR);
    ctx.index(KIND, entries, |u| u.id.clone())
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    for u in c.chain.units.values() {
        let (l, w, h) = u.inner_cm;
        if l == 0 || w == 0 || h == 0 {
            ctx.entry_error(KIND, u.id.as_str(), "inner_cm", "every side must be greater than 0");
        }
        if u.footprint_cm.0 < l || u.footprint_cm.1 < w {
            ctx.entry_error(KIND, u.id.as_str(), "footprint_cm", "smaller than the inside");
        }
    }
}
