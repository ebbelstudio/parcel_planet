//! A shell as data: written to RON or JSON, read back with every check,
//! turned, mirrored and moved for blueprints.

use crate::geom::{Rect, SEED_SCALE, add};
use crate::shell::Shell;
use crate::{Kit, OpeningId, Pt, RejectCode, RoomId};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Format version of [`ShellData`].
pub const VERSION: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallData {
    pub a: Pt,
    pub b: Pt,
    pub kind: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorData {
    pub height_dm: u16,
    pub walls: Vec<WallData>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpeningData {
    pub id: OpeningId,
    pub kind: String,
    pub floor: u8,
    pub a: Pt,
    pub b: Pt,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomData {
    pub id: RoomId,
    pub floor: u8,
    #[serde(default)]
    pub kind: Option<String>,
    /// A point inside the room, in 1/64 m.
    pub seed: (i64, i64),
}

/// Everything that makes a shell; rooms are found again from the walls.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShellData {
    pub version: u32,
    pub site: Vec<Rect>,
    #[serde(default)]
    pub locked: bool,
    pub max_floors: u8,
    pub floors: Vec<FloorData>,
    #[serde(default)]
    pub openings: Vec<OpeningData>,
    #[serde(default)]
    pub rooms: Vec<RoomData>,
    pub next_room: u32,
    pub next_opening: u32,
}

impl ShellData {
    /// Turned by quarter turns counter-clockwise about the origin after an
    /// optional east–west mirror, then moved by `offset` metres.
    pub fn transformed(&self, quarter_turns: u8, mirror: bool, offset: Pt) -> ShellData {
        let t = |p: (i64, i64), scale: i64| -> (i64, i64) {
            let mut q = if mirror { (-p.0, p.1) } else { p };
            for _ in 0..quarter_turns % 4 {
                q = (-q.1, q.0);
            }
            (q.0 + offset.0 as i64 * scale, q.1 + offset.1 as i64 * scale)
        };
        let tp = |p: Pt| -> Pt {
            let q = t((p.0 as i64, p.1 as i64), 1);
            (q.0 as i32, q.1 as i32)
        };
        let mut d = self.clone();
        for r in &mut d.site {
            let (a, b) = (tp((r.x, r.y)), tp((r.x + r.w, r.y + r.h)));
            *r = Rect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs());
        }
        for f in &mut d.floors {
            for w in &mut f.walls {
                (w.a, w.b) = (tp(w.a), tp(w.b));
            }
        }
        for o in &mut d.openings {
            let (a, b) = (tp(o.a), tp(o.b));
            (o.a, o.b) = if (a.0, a.1) <= (b.0, b.1) { (a, b) } else { (b, a) };
        }
        for r in &mut d.rooms {
            r.seed = t(r.seed, SEED_SCALE);
        }
        d
    }
}

impl Shell {
    pub fn to_data(&self) -> ShellData {
        ShellData {
            version: VERSION,
            site: self.site.clone(),
            locked: self.locked,
            max_floors: self.max_floors,
            floors: (0..self.floors.len())
                .map(|f| FloorData {
                    height_dm: self.floors[f].height_dm,
                    walls: self
                        .walls(f as u8)
                        .into_iter()
                        .map(|w| WallData {
                            a: w.a,
                            b: w.b,
                            kind: w.kind,
                        })
                        .collect(),
                })
                .collect(),
            openings: self
                .openings
                .values()
                .map(|o| OpeningData {
                    id: o.id,
                    kind: o.kind.clone(),
                    floor: o.floor,
                    a: o.a,
                    b: o.b,
                })
                .collect(),
            rooms: self
                .rooms()
                .map(|r| RoomData {
                    id: r.id,
                    floor: r.floor,
                    kind: r.kind.clone(),
                    seed: r.seed,
                })
                .collect(),
            next_room: self.next_room,
            next_opening: self.next_opening,
        }
    }

    /// Compact RON text; the same shell always gives the same text.
    pub fn to_ron(&self) -> String {
        ron::to_string(&self.to_data()).unwrap_or_default()
    }

    /// Hash of [`Shell::to_ron`] (FNV-1a from `engine/det`).
    pub fn hash(&self) -> u64 {
        det::hash::fnv1a(&self.to_ron())
    }

    pub fn from_ron(kit: &Kit, text: &str) -> Result<Shell, Vec<RejectCode>> {
        let data: ShellData = ron::from_str(text).map_err(|_| vec![RejectCode::DataVersion])?;
        Shell::from_data(kit, &data)
    }

    /// Builds a shell from data with every check of the actions; lists all
    /// codes found.
    pub fn from_data(kit: &Kit, data: &ShellData) -> Result<Shell, Vec<RejectCode>> {
        let mut errors: BTreeSet<RejectCode> = BTreeSet::new();
        if data.version != VERSION {
            return Err(vec![RejectCode::DataVersion]);
        }
        let mut s = Shell::new(kit, data.site.clone());
        s.floors.clear();
        s.max_floors = data.max_floors.min(kit.rules.max_floors);
        if data.floors.is_empty() || data.floors.len() > s.max_floors as usize {
            errors.insert(RejectCode::FloorLimit);
        }
        s.next_room = data.next_room;
        let mut total = 0u32;
        for (f, fd) in data.floors.iter().enumerate().take(s.max_floors as usize) {
            if let Err(e) = Shell::valid_height(kit, fd.height_dm) {
                errors.insert(e);
            }
            total += fd.height_dm as u32;
            s.push_floor(fd.height_dm);
            for w in &fd.walls {
                let (d, n) = match Shell::direction(w.a, w.b) {
                    Ok(v) => v,
                    Err(e) => {
                        errors.insert(e);
                        continue;
                    }
                };
                if !kit.has_wall_kind(&w.kind) {
                    errors.insert(RejectCode::WallUnknownKind);
                    continue;
                }
                if !s.path_in_site(&data.site, w.a, d, n) {
                    errors.insert(RejectCode::WallOutsideSite);
                    continue;
                }
                s.insert_steps_raw(f, w.a, d, n, &w.kind);
            }
            let fl = &s.floors[f];
            for &(p, sd) in fl.steps.keys() {
                let other = match sd {
                    1 => Some(((p.0 + 1, p.1), 3)),
                    3 => Some(((p.0 - 1, p.1), 1)),
                    _ => None,
                };
                if other.is_some_and(|k| fl.steps.contains_key(&k)) {
                    errors.insert(RejectCode::WallCrossingOffGrid);
                }
            }
            s.recompute(f);
            if f > 0 {
                let below = &s.floors[f - 1];
                let up = &s.floors[f];
                for &(p, sd) in up.steps.keys() {
                    let q = add(p, sd);
                    let m = (p.0 as i64 + q.0 as i64, p.1 as i64 + q.1 as i64);
                    let ok = if below.steps.contains_key(&(p, sd)) {
                        let (l, r) = below.sides((p, sd));
                        matches!(l, crate::Place::Room(_)) || matches!(r, crate::Place::Room(_))
                    } else {
                        matches!(below.place(2, m), crate::Place::Room(_))
                    };
                    if !ok {
                        errors.insert(RejectCode::WallUnsupported);
                        break;
                    }
                }
            }
        }
        let max = kit.rules.max_total_height_m as u32 * 10;
        if max > 0 && total > max {
            errors.insert(RejectCode::ShellTooTall);
        }
        // Openings keep their ids.
        let mut next_opening = data.next_opening;
        for od in &data.openings {
            if s.openings.contains_key(&od.id) {
                errors.insert(RejectCode::DataDuplicateId);
                continue;
            }
            let width = ((od.b.0 - od.a.0) + (od.b.1 - od.a.1)).unsigned_abs();
            if kit.opening(&od.kind).is_some_and(|k| k.width_m as u32 != width) {
                errors.insert(RejectCode::OpeningDoesNotFit);
                continue;
            }
            match s.opening_at(kit, od.floor, (od.a, od.b), 0, &od.kind, od.id) {
                Ok(o) => {
                    next_opening = next_opening.max(od.id.0 + 1);
                    s.openings.insert(od.id, o);
                }
                Err(e) => {
                    errors.insert(e);
                }
            }
        }
        s.next_opening = next_opening;
        // Rooms keep their ids and kinds.
        let mut seen: BTreeSet<RoomId> = BTreeSet::new();
        let mut assigned: BTreeSet<(u8, usize)> = BTreeSet::new();
        for rd in &data.rooms {
            if !seen.insert(rd.id) {
                errors.insert(RejectCode::DataDuplicateId);
                continue;
            }
            if let Some(k) = &rd.kind
                && kit.room(k).is_none()
            {
                errors.insert(RejectCode::RoomUnknownKind);
                continue;
            }
            let Some(fl) = s.floors.get_mut(rd.floor as usize) else {
                errors.insert(RejectCode::FloorNotFound);
                continue;
            };
            let place = fl.place(SEED_SCALE, rd.seed);
            let found = fl.rooms.iter().position(|r| crate::Place::Room(r.id) == place);
            match found {
                Some(i) if assigned.insert((rd.floor, i)) => {
                    let r = &mut fl.rooms[i];
                    r.id = rd.id;
                    r.kind = rd.kind.clone();
                }
                _ => {
                    errors.insert(RejectCode::RoomNotFound);
                }
            }
        }
        // Rooms without data get ids after all kept ones.
        let mut next_room = data
            .rooms
            .iter()
            .map(|r| r.id.0 + 1)
            .fold(data.next_room, u32::max);
        for (f, fl) in s.floors.iter_mut().enumerate() {
            for (i, r) in fl.rooms.iter_mut().enumerate() {
                if !assigned.contains(&(f as u8, i)) {
                    r.id = RoomId(next_room);
                    next_room += 1;
                }
            }
        }
        s.next_room = next_room;
        s.locked = data.locked;
        if errors.is_empty() {
            Ok(s)
        } else {
            Err(errors.into_iter().collect())
        }
    }
}
