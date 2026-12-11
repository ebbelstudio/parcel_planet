//! Track K: blueprints of whole sites (`content/blueprints/`): the sites of
//! the state post in three sizes, post shop, post office, terminal, foreign
//! post office. Track K adds walls, rooms and parts once track J's
//! `engine/buildkit` stands; until then a blueprint names its size and roles.

use crate::ContentSet;
use crate::load::Ctx;
use protocol::chain::SiteRole;
use protocol::ids::BlueprintId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const DIR: &str = "content/blueprints";
pub const KIND: &str = "blueprint";

pub type Blueprints = BTreeMap<BlueprintId, Blueprint>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blueprint {
    pub id: BlueprintId,
    pub name_key: String,
    /// Ground it needs, east and north.
    pub footprint_m: (u16, u16),
    pub floors: u8,
    /// Roles the finished site has.
    pub roles: Vec<SiteRole>,
}

pub(crate) fn load(ctx: &mut Ctx<'_>) -> Blueprints {
    let entries = ctx.read_entries::<Blueprint>(DIR);
    ctx.index(KIND, entries, |b| b.id.clone())
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    for b in c.chain.blueprints.values() {
        if b.footprint_m.0 == 0 || b.footprint_m.1 == 0 || b.floors == 0 {
            ctx.entry_error(KIND, b.id.as_str(), "footprint_m", "size and floors must be > 0");
        }
        if b.roles.is_empty() {
            ctx.entry_error(KIND, b.id.as_str(), "roles", "a site has at least one role");
        }
    }
}

/// Values of free building for track K (walls, floors, yards, templates).
/// Track K adds its fields and the file it reads.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildContent {}

impl BuildContent {
    /// Text keys the build values refer to.
    pub fn text_keys(&self) -> Vec<String> {
        Vec::new()
    }
}

pub(crate) fn load_build(_ctx: &mut Ctx<'_>) -> BuildContent {
    BuildContent::default()
}
