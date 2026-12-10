//! Data of free building (Spur J): room kinds (`content/rooms/`), wall and
//! opening kinds (`content/walls/walls.ron`) and the limits of building
//! (`content/walls/rules.ron`). `engine/buildkit` gets them as a [`Kit`].

use crate::types::GridRole;
use crate::ContentSet;
use protocol::ids::GridPartId;
use buildkit::{Kit, OpeningKind, ProblemCode, RejectCode, RoomKind, Rules};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What a room kind does beyond its parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RoomMark {
    /// Cooled: goods that need cold may wait here.
    Cooling,
    /// Locked: valuables wait here.
    Secure,
}

/// A kind of room the player gives to a closed wall loop.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RoomKindDef {
    pub id: String,
    pub name_key: String,
    /// Look of floor and walls inside, an id the client knows.
    pub style: String,
    /// Building cost per m² of floor, in hundredths of a coin.
    pub cost_cents_per_m2: i64,
    /// Grid parts of these roles may stand in the room.
    #[serde(default)]
    pub allowed_roles: Vec<GridRole>,
    /// Further single parts that may stand in the room.
    #[serde(default)]
    pub allowed_parts: Vec<GridPartId>,
    /// Smaller rooms are a problem in the check; 0 = any size.
    #[serde(default)]
    pub min_area_m2: u32,
    #[serde(default)]
    pub marks: Vec<RoomMark>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallKindDef {
    pub id: String,
    pub name_key: String,
    /// Cost per m² of wall face: real length (a diagonal step is 1.414 m)
    /// times floor height, so tall walls cost more.
    pub cost_cents_per_m2: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpeningKindDef {
    pub id: String,
    pub name_key: String,
    pub width_m: u8,
    /// Cost per metre of width.
    pub cost_cents_per_m: i64,
    pub walkable: bool,
    pub drivable: bool,
    #[serde(default)]
    pub needs_dock: bool,
    /// Depth of the drivable dock in front of a gate.
    #[serde(default)]
    pub dock_depth_m: u8,
    /// One sees through it (window, shop window).
    #[serde(default)]
    pub see_through: bool,
}

/// `content/walls/walls.ron`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WallCatalog {
    pub walls: Vec<WallKindDef>,
    pub openings: Vec<OpeningKindDef>,
}

/// `content/walls/rules.ron`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildRules {
    /// Raster of wall points in metres; the logic knows only 1.
    pub raster_m: u8,
    pub max_floors: u8,
    pub min_floor_height_m: u8,
    pub max_floor_height_m: u8,
    pub floor_height_step_m: u8,
    pub default_floor_height_m: u8,
    pub level_height_dm: u16,
    /// 0 = no limit.
    #[serde(default)]
    pub max_total_height_m: u16,
}

/// All building data.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct BuildData {
    pub rooms: BTreeMap<String, RoomKindDef>,
    pub walls: BTreeMap<String, WallKindDef>,
    pub openings: BTreeMap<String, OpeningKindDef>,
    pub rules: BuildRules,
}

impl BuildData {
    pub fn text_keys(&self) -> BTreeSet<String> {
        let mut keys: BTreeSet<String> = self.rooms.values().map(|r| r.name_key.clone()).collect();
        keys.extend(self.walls.values().map(|w| w.name_key.clone()));
        keys.extend(self.openings.values().map(|o| o.name_key.clone()));
        keys.extend(code_keys());
        keys
    }
}

/// Text keys of every reject and problem code of `engine/buildkit`.
pub fn code_keys() -> BTreeSet<String> {
    RejectCode::ALL
        .iter()
        .map(|c| c.text_key())
        .chain(ProblemCode::ALL.iter().map(|c| c.text_key()))
        .collect()
}

impl ContentSet {
    /// Rules and catalogs for `engine/buildkit`. Allowed roles become the
    /// ids of all grid parts with that role.
    pub fn build_kit(&self) -> Kit {
        let b = &self.building;
        let r = &b.rules;
        Kit {
            rules: Rules {
                max_floors: r.max_floors,
                min_floor_height_m: r.min_floor_height_m,
                max_floor_height_m: r.max_floor_height_m,
                floor_height_step_m: r.floor_height_step_m,
                default_floor_height_m: r.default_floor_height_m,
                level_height_dm: r.level_height_dm,
                max_total_height_m: r.max_total_height_m,
            },
            wall_kinds: b.walls.keys().cloned().collect(),
            openings: b
                .openings
                .values()
                .map(|o| OpeningKind {
                    id: o.id.clone(),
                    width_m: o.width_m,
                    walkable: o.walkable,
                    drivable: o.drivable,
                    needs_dock: o.needs_dock,
                    dock_depth_m: o.dock_depth_m,
                })
                .collect(),
            rooms: b
                .rooms
                .values()
                .map(|k| {
                    let mut parts: BTreeSet<String> = self
                        .grid_parts
                        .values()
                        .filter(|p| k.allowed_roles.contains(&p.role))
                        .map(|p| p.id.to_string())
                        .collect();
                    parts.extend(k.allowed_parts.iter().map(|p| p.to_string()));
                    RoomKind {
                        id: k.id.clone(),
                        allowed_parts: parts.into_iter().collect(),
                        min_area_m2: k.min_area_m2,
                    }
                })
                .collect(),
        }
    }
}
