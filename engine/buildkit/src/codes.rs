//! Reject and problem codes. Each code is snake_case; its text key is
//! `build-reject-<code>` or `build-problem-<code>` with dashes.

use crate::{OpeningId, Pt, PtDm, RoomId};
use serde::{Deserialize, Serialize};

macro_rules! codes {
    ($(#[$m:meta])* $name:ident, $prefix:literal, { $($(#[$vm:meta])* $v:ident = $s:literal,)* }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($(#[$vm])* $v,)* }

        impl $name {
            /// Every code, in declaration order.
            pub const ALL: &'static [$name] = &[$($name::$v,)*];

            /// The code as written in data and logs.
            pub fn as_str(self) -> &'static str {
                match self { $($name::$v => $s,)* }
            }

            /// Text key in the language files.
            pub fn text_key(self) -> String {
                format!(concat!($prefix, "{}"), self.as_str().replace('_', "-"))
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

codes!(
    /// Why an action on a shell was refused. A refused action changes nothing.
    RejectCode, "build-reject-", {
    WallBadAngle = "wall_bad_angle",
    WallZeroLength = "wall_zero_length",
    /// A point given in decimetres is not on the 1 m raster.
    WallOffGrid = "wall_off_grid",
    WallOutsideSite = "wall_outside_site",
    /// The wall lies entirely on existing walls.
    WallDuplicate = "wall_duplicate",
    /// Two diagonals would cross between raster points.
    WallCrossingOffGrid = "wall_crossing_off_grid",
    WallUnknownKind = "wall_unknown_kind",
    WallNotFound = "wall_not_found",
    /// An upper wall reaches beyond the rooms of the floor below.
    WallUnsupported = "wall_unsupported",
    /// Removing it would open the rooms that carry the floor above.
    WallSupportsFloorAbove = "wall_supports_floor_above",
    /// The wall would meet another wall inside an opening.
    WallThroughOpening = "wall_through_opening",
    FloorLimit = "floor_limit",
    FloorHeightOutOfRange = "floor_height_out_of_range",
    FloorHeightOffStep = "floor_height_off_step",
    FloorNotFound = "floor_not_found",
    FloorNotEmpty = "floor_not_empty",
    FloorIsGround = "floor_is_ground",
    FloorNotTop = "floor_not_top",
    /// All floors together would be higher than the rules allow.
    ShellTooTall = "shell_too_tall",
    /// A rented shell: walls, openings and floors are fixed.
    ShellLocked = "shell_locked",
    RoomUnknownKind = "room_unknown_kind",
    RoomNotFound = "room_not_found",
    OpeningDoesNotFit = "opening_does_not_fit",
    OpeningOverlap = "opening_overlap",
    OpeningAcrossNode = "opening_across_node",
    OpeningUnknownKind = "opening_unknown_kind",
    OpeningNotFound = "opening_not_found",
    OpeningOnDiagonal = "opening_on_diagonal",
    /// A door or gate in an outside wall above the ground floor.
    OpeningAboveGround = "opening_above_ground",
    /// Shell data of another format version.
    DataVersion = "data_version",
    /// Shell data names a room or opening id twice.
    DataDuplicateId = "data_duplicate_id",
});

codes!(
    /// What [`crate::Shell::check`] finds.
    ProblemCode, "build-problem-", {
    RoomWithoutDoor = "room_without_door",
    /// A room with parts in it but no kind.
    RoomWithoutKind = "room_without_kind",
    RoomTooSmall = "room_too_small",
    SpotUnreachable = "spot_unreachable",
    SpotOutsideSite = "spot_outside_site",
    SpotOnWall = "spot_on_wall",
    GateWithoutDock = "gate_without_dock",
    GateWithoutAccess = "gate_without_access",
    GateNotOutside = "gate_not_outside",
    PartInUnsuitableRoom = "part_in_unsuitable_room",
    PartAcrossWall = "part_across_wall",
    WallOpenEnd = "wall_open_end",
    WallOutsideSite = "wall_outside_site",
});

/// How bad a problem is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Error,
    /// Worth a look, not wrong (an open wall end).
    Hint,
}

/// One finding of the check. No text: the game turns the code into words.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Problem {
    pub floor: u8,
    pub problem: ProblemCode,
    pub level: Level,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<RoomId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening: Option<OpeningId>,
    /// Index into the check input (part, spot).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall: Option<(Pt, Pt)>,
    /// A point in decimetres.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<PtDm>,
}

impl Problem {
    pub(crate) fn new(floor: u8, problem: ProblemCode) -> Self {
        let level = match problem {
            ProblemCode::WallOpenEnd => Level::Hint,
            _ => Level::Error,
        };
        Problem {
            floor,
            problem,
            level,
            room: None,
            opening: None,
            index: None,
            wall: None,
            at: None,
        }
    }
}
