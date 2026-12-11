//! Free building after Software Inc.: the logic of a building shell.
//!
//! A [`Shell`] stands on a site (a union of rectangles in whole metres) and
//! has one or more floors. On each floor the player draws walls from point
//! to point; points lie on a 1 m raster and walls run in one of eight
//! directions (0, 45 and 90 degrees to the raster). Every closed wall loop
//! is a room; rooms get a kind from a catalog. Walls carry openings (doors,
//! windows, gates) at whole metres. [`Shell::check`] lists what is wrong:
//! rooms without a door, places staff cannot reach, gates without a dock or
//! access, parts in rooms that do not allow them.
//!
//! Everything is integer and deterministic: areas in half square metres
//! (every room on the raster is a multiple of 0.5 m²), lengths in
//! millimetres (a diagonal step counts [`DIAGONAL_STEP_MM`]), heights in
//! decimetres. Walls have no thickness in the logic; areas reach the wall
//! axis.
//!
//! The crate knows no game. Wall, room and opening kinds are plain names
//! that come in with the [`Kit`]; all limits (floors, heights, levels) are
//! [`Rules`] given by the game. Exchange is [`ShellData`] (RON or JSON),
//! which Spur K stores in blueprints.
//!
//! Spec: `docs/specs/sendungskette.md`, section "Freies Bauen".

#![deny(clippy::float_arithmetic)]

mod check;
mod codes;
mod data;
mod geom;
mod parts;
mod shell;
mod topo;

pub use check::{CheckInput, Link, PartPlacement, Spot, Yard};
pub use codes::{Level, Problem, ProblemCode, RejectCode};
pub use data::{FloorData, OpeningData, RoomData, ShellData, VERSION, WallData};
pub use geom::{DIAGONAL_STEP_MM, Rect, snap_end};
pub use parts::{Cell, Part, PartId, PartReject, PartSize, Parts, PartsData};
pub use shell::{
    Change, Connection, Opening, OpeningTally, Place, Quantities, Room, RoomTally, Shell, Wall,
    WallTally,
};

use serde::{Deserialize, Serialize};

/// A point in whole metres: east, north from the site's origin.
pub type Pt = (i32, i32);

/// A point in decimetres, for pointers, staff spots and parts.
pub type PtDm = (i32, i32);

/// Room identity. Kept while a room changes shape; never given out twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RoomId(pub u32);

/// Opening identity, never given out twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OpeningId(pub u32);

/// Limits of building. All of them come from the game's data.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    /// Most floors of one shell, ground floor included.
    pub max_floors: u8,
    pub min_floor_height_m: u8,
    pub max_floor_height_m: u8,
    /// Heights go in these steps from the minimum.
    pub floor_height_step_m: u8,
    /// Height of a new floor.
    pub default_floor_height_m: u8,
    /// Height of one level of parts (belts) inside a floor.
    pub level_height_dm: u16,
    /// Most height of all floors together; 0 = no limit.
    #[serde(default)]
    pub max_total_height_m: u16,
}

/// A kind of opening.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningKind {
    pub id: String,
    /// Width in whole metres along the wall.
    pub width_m: u8,
    /// People walk through it.
    pub walkable: bool,
    /// Vehicles drive through it.
    pub drivable: bool,
    /// Needs a drivable dock outside (loading gate).
    pub needs_dock: bool,
    /// Depth of that dock in front of the wall.
    #[serde(default)]
    pub dock_depth_m: u8,
}

/// A kind of room.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomKind {
    pub id: String,
    /// Names of parts that may stand in such a room.
    pub allowed_parts: Vec<String>,
    /// Smallest area that is no problem, in m²; 0 = any.
    #[serde(default)]
    pub min_area_m2: u32,
}

/// Everything the game gives to build: rules and catalogs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kit {
    pub rules: Rules,
    pub wall_kinds: Vec<String>,
    pub openings: Vec<OpeningKind>,
    pub rooms: Vec<RoomKind>,
}

impl Kit {
    pub fn opening(&self, id: &str) -> Option<&OpeningKind> {
        self.openings.iter().find(|o| o.id == id)
    }

    pub fn room(&self, id: &str) -> Option<&RoomKind> {
        self.rooms.iter().find(|r| r.id == id)
    }

    pub fn has_wall_kind(&self, id: &str) -> bool {
        self.wall_kinds.iter().any(|w| w == id)
    }

    /// Levels of parts in a floor of this height: elevations in dm above
    /// the floor's base (height divided by the level height, whole).
    pub fn levels(&self, height_dm: u16) -> Vec<u16> {
        let step = self.rules.level_height_dm.max(1);
        (0..height_dm / step).map(|k| k * step).collect()
    }
}
