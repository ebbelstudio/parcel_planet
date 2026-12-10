//! A site as track K keeps it: the shell as data, the global ids of its
//! walls, rooms and openings, and the lookups between them.

use buildkit::{Kit, Parts, Rect, Shell, ShellData};
use protocol::{CityId, FirmId, FloorNo, LotId, OpeningId, RoomId, WallId, YardId, YardKindId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A wall piece from node to node on one floor, in site metres.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct WallKey {
    pub floor: u8,
    pub a: (i32, i32),
    pub b: (i32, i32),
}

/// Counters of the global ids track K hands out. Never reset, so an id is
/// never given twice (not even after `build.cancel`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ids {
    pub site: u32,
    pub wall: u32,
    pub room: u32,
    pub opening: u32,
    #[serde(default)]
    pub yard: u32,
    #[serde(default)]
    pub template: u32,
}

/// An outdoor element on the ground of a site: an area (yard, parking,
/// drive) or a line along the long side of its rectangle (fence, barrier).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct YardItem {
    pub kind: YardKindId,
    /// Site metres.
    pub rect: Rect,
}

/// One site of a firm built on its own lot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuiltSite {
    pub firm: FirmId,
    pub city: CityId,
    pub lot: Option<LotId>,
    /// City metres of the site's grid origin (south-west corner of the lot).
    pub origin: (i32, i32),
    pub shell: ShellData,
    pub walls: BTreeMap<WallId, WallKey>,
    /// Global room id → room id inside the shell.
    pub rooms: BTreeMap<RoomId, u32>,
    /// Global opening id → opening id inside the shell.
    pub openings: BTreeMap<OpeningId, u32>,
    /// Parts on the building grid; `PartNo` is the board's part id.
    #[serde(default)]
    pub parts: Parts,
    #[serde(default)]
    pub yards: BTreeMap<YardId, YardItem>,
}

impl BuiltSite {
    /// The shell with its rooms found again. The stored data was written by
    /// the shell itself, so it always reads back.
    pub fn shell(&self, kit: &Kit) -> Shell {
        Shell::from_data(kit, &self.shell).expect("stored shell data reads back")
    }

    /// Parts whose room a changed shell opens up (decision 86: such a
    /// wall cannot go while parts stand in the room).
    pub fn parts_left_open(&self, before: &Shell, after: &Shell) -> bool {
        self.parts.iter().any(|p| {
            let r = p.rect();
            let c = (r.x * 10 + r.w * 5, r.y * 10 + r.h * 5);
            matches!(before.place_at(p.cell.floor, c), buildkit::Place::Room(_))
                && !matches!(after.place_at(p.cell.floor, c), buildkit::Place::Room(_))
        })
    }

    /// Do all parts still fit under their floors' heights?
    pub fn parts_fit(&self, shell: &Shell, kit: &Kit) -> bool {
        self.parts.iter().all(|p| {
            shell
                .floor_height_dm(p.cell.floor)
                .is_some_and(|h| p.level_span().end as usize <= kit.levels(h).len())
        })
    }

    pub fn wall(&self, id: WallId) -> Option<WallKey> {
        self.walls.get(&id).copied()
    }

    pub fn room_local(&self, id: RoomId) -> Option<buildkit::RoomId> {
        self.rooms.get(&id).map(|&l| buildkit::RoomId(l))
    }

    pub fn room_global(&self, local: buildkit::RoomId) -> Option<RoomId> {
        self.rooms.iter().find(|(_, l)| **l == local.0).map(|(g, _)| *g)
    }

    pub fn wall_global(&self, key: &WallKey) -> Option<WallId> {
        self.walls.iter().find(|(_, k)| *k == key).map(|(g, _)| *g)
    }

    pub fn opening_global(&self, local: buildkit::OpeningId) -> Option<OpeningId> {
        self.openings.iter().find(|(_, l)| **l == local.0).map(|(g, _)| *g)
    }

    /// Stores a changed shell and gives its walls, rooms and openings global
    /// ids: what is still there keeps its id, what is new gets the next one.
    /// Returns the walls that are new.
    pub fn store(&mut self, shell: &Shell, ids: &mut Ids) -> Vec<(WallId, WallKey)> {
        let data = shell.to_data();
        let mut keys = Vec::new();
        for (f, fd) in data.floors.iter().enumerate() {
            for w in &fd.walls {
                keys.push(WallKey {
                    floor: f as u8,
                    a: w.a,
                    b: w.b,
                });
            }
        }
        self.walls.retain(|_, k| keys.contains(k));
        let mut new = Vec::new();
        for k in keys {
            if self.wall_global(&k).is_none() {
                let id = WallId(ids.wall);
                ids.wall += 1;
                self.walls.insert(id, k);
                new.push((id, k));
            }
        }
        let locals: Vec<u32> = data.rooms.iter().map(|r| r.id.0).collect();
        self.rooms.retain(|_, l| locals.contains(l));
        for l in locals {
            if self.room_global(buildkit::RoomId(l)).is_none() {
                self.rooms.insert(RoomId(ids.room), l);
                ids.room += 1;
            }
        }
        let locals: Vec<u32> = data.openings.iter().map(|o| o.id.0).collect();
        self.openings.retain(|_, l| locals.contains(l));
        for l in locals {
            if self.opening_global(buildkit::OpeningId(l)).is_none() {
                self.openings.insert(OpeningId(ids.opening), l);
                ids.opening += 1;
            }
        }
        self.shell = data;
        new
    }

    pub fn floor_count(&self) -> u8 {
        self.shell.floors.len() as u8
    }

    pub fn floor_ok(&self, floor: FloorNo) -> bool {
        floor.0 < self.floor_count()
    }
}
