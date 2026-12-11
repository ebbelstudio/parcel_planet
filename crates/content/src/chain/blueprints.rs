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
    /// The building itself: hull, parts and yards as an `engine/blueprint`
    /// (version 2, cells of 1 m, anchor at the south-west corner of the lot),
    /// read from `content/blueprints/plans/<id>.ron` when that file exists.
    #[serde(default, skip)]
    pub plan: Option<blueprint::Blueprint>,
}

/// Folder of the plans, one blueprint text per standard blueprint.
pub const PLANS_DIR: &str = "content/blueprints/plans";

/// Cells of a plan: 1 m, as the building grid of a site.
pub const PLAN_CELL_M: i32 = 1;

pub(crate) fn load(ctx: &mut Ctx<'_>) -> Blueprints {
    let entries = ctx.read_entries::<Blueprint>(DIR);
    let mut all = ctx.index(KIND, entries, |b| b.id.clone());
    for b in all.values_mut() {
        let file = format!("{PLANS_DIR}/{}.ron", b.id.as_str());
        let Some(text) = ctx.read_optional_text(&file) else { continue };
        match blueprint::Blueprint::from_text(&text, PLAN_CELL_M) {
            Ok(plan) => b.plan = Some(plan),
            Err(e) => ctx.entry_error(KIND, b.id.as_str(), "plan", format!("{file}: {e:?}")),
        }
    }
    all
}

pub(crate) fn validate(ctx: &mut Ctx<'_>, c: &ContentSet) {
    for b in c.chain.blueprints.values() {
        if b.footprint_m.0 == 0 || b.footprint_m.1 == 0 || b.floors == 0 {
            ctx.entry_error(KIND, b.id.as_str(), "footprint_m", "size and floors must be > 0");
        }
        if let Some(plan) = &b.plan {
            if plan.check != plan.checksum() {
                ctx.entry_error(KIND, b.id.as_str(), "plan", "checksum does not match");
            }
            if !plan.problems(1).is_empty() {
                ctx.entry_error(KIND, b.id.as_str(), "plan", "blueprint has problems");
            }
        }
        if b.roles.is_empty() {
            ctx.entry_error(KIND, b.id.as_str(), "roles", "a site has at least one role");
        }
    }
    validate_build(ctx, c);
}

// ----- building in the game: yard kinds and values (`balance/build.ron`) -----

pub const YARDS_DIR: &str = "content/yards";
pub const YARD_KIND: &str = "yard_kind";
pub const BUILD_FILE: &str = "balance/build.ron";

/// Everything track K needs besides rooms, walls and parts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct BuildContent {
    pub yards: BTreeMap<protocol::ids::YardKindId, YardKindDef>,
    pub balance: BuildBalance,
}

impl BuildContent {
    pub fn text_keys(&self) -> std::collections::BTreeSet<String> {
        self.yards.values().map(|y| y.name_key.clone()).collect()
    }
}

/// How a yard element lies on the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YardShape {
    /// A rectangle; costs per m².
    Area,
    /// A line along the long side of its rectangle (fence, barrier); costs
    /// per metre.
    Line,
}

/// What a yard element is good for; the roles of a site read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YardUse {
    /// Open ground, docks in front of gates.
    Yard,
    Parking,
    /// The drive from the street onto the lot.
    Access,
    Fence,
    Barrier,
    Gatehouse,
    ContainerSpot,
    RailSiding,
}

/// A kind of outdoor area (`content/yards/`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YardKindDef {
    pub id: protocol::ids::YardKindId,
    pub name_key: String,
    pub shape: YardShape,
    pub purpose: YardUse,
    /// Vehicles drive on it.
    pub drivable: bool,
    /// Area kinds: cost per m² in hundredths.
    #[serde(default)]
    pub cost_cents_per_m2: i64,
    /// Line kinds: cost per metre in hundredths.
    #[serde(default)]
    pub cost_cents_per_m: i64,
}

/// "Fit out a branch by itself": how much of what per floor area.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutoFit {
    pub counter_part: String,
    pub shelf_part: String,
    /// One counter per started this many m² of the room.
    pub m2_per_counter: u32,
    /// One shelf per started this many m².
    pub m2_per_shelf: u32,
    /// Share of the floor kept free for waiting customers, permille.
    pub waiting_permille: u32,
}

/// `balance/build.ron`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildBalance {
    /// What tearing down a part built in an earlier session gives back,
    /// permille of its price (decision 85). Walls and rooms give nothing.
    pub part_refund_permille: u32,
    pub auto_fit: AutoFit,
    pub rented_shop: RentedShopHull,
}

/// The fixed hull of a rented empty shop: its outline from the building's
/// footprint, walls of this kind and one door of this kind in the front.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RentedShopHull {
    pub wall_kind: String,
    pub door_kind: String,
}

pub(crate) fn load_build(ctx: &mut Ctx<'_>) -> BuildContent {
    let entries = ctx.read_entries::<YardKindDef>(YARDS_DIR);
    let yards = ctx.index(YARD_KIND, entries, |y| y.id.clone());
    let balance = ctx
        .read_single::<BuildBalance>(BUILD_FILE)
        .map(|(v, _)| v)
        .unwrap_or_default();
    BuildContent { yards, balance }
}

fn validate_build(ctx: &mut Ctx<'_>, c: &ContentSet) {
    let b = &c.chain.build;
    for y in b.yards.values() {
        let (cost, field) = match y.shape {
            YardShape::Area => (y.cost_cents_per_m2, "cost_cents_per_m2"),
            YardShape::Line => (y.cost_cents_per_m, "cost_cents_per_m"),
        };
        if cost <= 0 {
            ctx.entry_error(YARD_KIND, y.id.as_str(), field, "cost must be > 0");
        }
    }
    let hull = &b.balance.rented_shop;
    if !c.building.walls.contains_key(&hull.wall_kind) {
        ctx.entry_error("build", BUILD_FILE, "rented_shop.wall_kind", "unknown wall kind");
    }
    if !c.building.openings.contains_key(&hull.door_kind) {
        ctx.entry_error("build", BUILD_FILE, "rented_shop.door_kind", "unknown opening kind");
    }
    if b.balance.part_refund_permille > 1000 {
        ctx.entry_error("build", BUILD_FILE, "part_refund_permille", "at most 1000");
    }
}
