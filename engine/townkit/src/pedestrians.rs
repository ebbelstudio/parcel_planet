//! Citizens on foot (Keith, 08.12.2026): they step out of the house, walk
//! on the sidewalk, cross only at the crossings of junctions, wait for a
//! gap or for the pedestrian green, and get into and out of their cars.
//!
//! A walk is planned at once when the citizen sets off, as a list of legs
//! with start and end in game milliseconds, so that the view only plays
//! them back: stepping out of a door, paths between door, sidewalk and
//! car, pieces of sidewalk, waiting, crossing, boarding, driving (the car's
//! own trip, `traffic`), alighting and stepping in.
//!
//! People do not get in each other's way. At a crossing without lights
//! they take a gap between the cars passing the junction, and cars
//! planned later wait for them; at traffic lights they cross only in the
//! pedestrian green, which follows the green of every arm.

use crate::roads::{P, RoadNet, dist};
use crate::traffic::Occupancy;
use crate::walkways::{EdgeKind, Step};
use serde::{Deserialize, Serialize};

/// What a citizen does during one leg.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LegKind {
    /// Steps out of a building through a door.
    Exit { building: u32, door: u8 },
    /// Steps into a building.
    Enter { building: u32, door: u8 },
    /// Straight between door, sidewalk and car.
    Path { from: P, to: P },
    /// Along a sidewalk or corner of the walk net.
    Walk { edge: u32, from_s: i64, to_s: i64 },
    /// Waits at the kerb for a gap or for green.
    Wait { at: P, junction: u32, signal: bool },
    /// Crosses a street.
    Cross { edge: u32, from_s: i64, to_s: i64, junction: u32 },
    /// Gets into the car on the driver's side.
    Board { car: u32 },
    /// Drives (the car's trip shows the way).
    Drive { car: u32 },
    /// Gets out of the car.
    Alight { car: u32 },
    /// Waits at a bus stop (on the sidewalk by the bay `stand`) until the
    /// bus comes and gets on.
    AtStop { at: P, stand: u32 },
    /// Rides the bus (its run shows the way) and gets off.
    Ride { bus: u32 },
}

impl LegKind {
    pub fn name(&self) -> &'static str {
        match self {
            LegKind::Exit { .. } => "exit",
            LegKind::Enter { .. } => "enter",
            LegKind::Path { .. } => "path",
            LegKind::Walk { .. } => "walk",
            LegKind::Wait { .. } => "wait",
            LegKind::Cross { .. } => "cross",
            LegKind::Board { .. } => "board",
            LegKind::Drive { .. } => "drive",
            LegKind::Alight { .. } => "alight",
            LegKind::AtStop { .. } => "stop",
            LegKind::Ride { .. } => "ride",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leg {
    pub kind: LegKind,
    pub in_ms: u64,
    pub out_ms: u64,
}

/// A citizen on the way from one building to another.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Walk {
    pub city: u16,
    pub from: u32,
    pub to: u32,
    pub depart_ms: u64,
    pub arrive_ms: u64,
    /// Carries a shopping bag (on the way back from a shop).
    pub bag: bool,
    pub legs: Vec<Leg>,
}

impl Walk {
    /// Crossings of this walk: junction and time window.
    pub fn crossings(&self) -> impl Iterator<Item = (u32, u64, u64)> + '_ {
        self.legs.iter().filter_map(|l| match l.kind {
            LegKind::Cross { junction, .. } => Some((junction, l.in_ms, l.out_ms)),
            _ => None,
        })
    }
}

/// Writes the legs of a walk one after the other.
pub struct Planner<'a> {
    pub net: &'a RoadNet,
    pub occ: &'a mut Occupancy,
    pub walk_kmh: u32,
    pub t: u64,
    pub legs: Vec<Leg>,
}

impl Planner<'_> {
    pub fn push(&mut self, kind: LegKind, d: u64) {
        let in_ms = self.t;
        self.t += d;
        self.legs.push(Leg {
            kind,
            in_ms,
            out_ms: self.t,
        });
    }

    pub fn path(&mut self, from: P, to: P) {
        if from != to {
            let d = self.net.street_ms(dist(from, to), self.walk_kmh);
            self.push(LegKind::Path { from, to }, d);
        }
    }

    /// Walk the steps of a route through the walk net.
    pub fn steps(&mut self, steps: &[Step]) {
        for s in steps {
            let e = &self.net.walk.edges[s.edge as usize];
            let d = self.net.street_ms((s.to_s - s.from_s).abs(), self.walk_kmh);
            if e.kind != EdgeKind::Crossing {
                self.push(
                    LegKind::Walk {
                        edge: s.edge,
                        from_s: s.from_s,
                        to_s: s.to_s,
                    },
                    d,
                );
                continue;
            }
            let j = e.junction;
            let signal = self.net.junctions[j as usize].signal;
            let start = cross_start(self.net, self.occ, j, self.t, d);
            if start > self.t {
                let at = e.point(s.from_s);
                self.push(
                    LegKind::Wait {
                        at,
                        junction: j,
                        signal,
                    },
                    start - self.t,
                );
            }
            if !signal {
                self.occ.add_walker(j, self.t, self.t + d);
            }
            self.push(
                LegKind::Cross {
                    edge: s.edge,
                    from_s: s.from_s,
                    to_s: s.to_s,
                    junction: j,
                },
                d,
            );
        }
    }
}

/// Earliest time at or after `t` to cross at junction `j` taking `d` ms:
/// in the pedestrian green at lights, else in a gap between the cars.
pub fn cross_start(net: &RoadNet, occ: &Occupancy, j: u32, t: u64, d: u64) -> u64 {
    if net.junctions[j as usize].signal {
        return net.signal_walk(j, t, d);
    }
    let elem = net.cells() as u32 + j;
    let mut t = t;
    while let Some(u) = occ.car_conflict(elem, t, t + d) {
        t = u.max(t + 1);
    }
    t
}

/// Is a crossing window allowed: in the pedestrian green, or clear of the
/// cars in the junction?
pub fn crossing_ok(net: &RoadNet, occ: &Occupancy, j: u32, in_ms: u64, out_ms: u64) -> bool {
    if net.junctions[j as usize].signal {
        return net.signal_walk(j, in_ms, out_ms - in_ms) == in_ms;
    }
    occ.car_conflict(net.cells() as u32 + j, in_ms, out_ms)
        .is_none()
}
