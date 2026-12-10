//! Road traffic (Keith, 08.12.2026): vehicles drive their route on the
//! right-hand lane, keep their distance and never drive through each other.
//!
//! Every cell of a lane and every junction holds at most one vehicle at a
//! time. A vehicle *occupies* an element from the moment its front enters
//! until `headway` after its front leaves, the time it needs to clear one
//! car length plus the gap at junction speed. Cells are at least that long,
//! so two vehicles are always at least one car plus the gap apart, also
//! where lanes merge and when a car pulls out of a drive (it also holds the
//! element behind its start for one headway).
//!
//! When a car sets off, its whole trip is planned at once: for each element
//! of the route the earliest free time window, waiting at the end of a
//! cell where the next one is taken (a jam). Junctions and cells too short
//! to wait in are passed without stopping; if the next element is not free
//! then, the vehicle waits further back. The trip's arrival follows from the
//! plan, so traffic costs nothing per tick.
//!
//! Inside an element the front moves at the element's speed and waits at
//! its end until it leaves: position = min(v · (t − in), length).

use crate::roads::{Elem, NONE, P, RoadNet, Route, dist};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// One element of a trip: when the car's front enters and leaves it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hop {
    pub elem: u32,
    pub in_ms: u64,
    pub out_ms: u64,
}

/// A car on the road.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    pub city: u16,
    /// Buildings of departure and destination.
    pub from: u32,
    pub to: u32,
    /// Leaves the parking space, gets off the road at the destination drive.
    pub depart_ms: u64,
    pub arrive_ms: u64,
    /// Element behind the start, held for one headway while pulling out.
    pub behind: u32,
    pub hops: Vec<Hop>,
    /// Parking stands (index in the city) the car leaves and takes, NONE
    /// at a plot front.
    pub from_stand: u32,
    pub to_stand: u32,
}

/// A time window in which an element is taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub in_ms: u64,
    pub until_ms: u64,
    pub car: u32,
}

/// Time windows per element of one city, sorted and disjoint; only taken
/// elements are listed. Derived from the trips, never saved.
#[derive(Clone, Debug, Default)]
pub struct Occupancy {
    pub slots: BTreeMap<u32, Vec<Slot>>,
    /// People crossing at junctions without lights: time windows per
    /// junction, sorted by start (they may overlap: people do not block
    /// each other). Derived from the walks, never saved.
    pub walkers: BTreeMap<u32, Vec<(u64, u64)>>,
    /// Longest crossing window ever added.
    walk_max_ms: u64,
}

impl Occupancy {
    /// If `[from, to)` collides with a car's window in element `elem`: the
    /// end of that window.
    pub fn car_conflict(&self, elem: u32, from: u64, to: u64) -> Option<u64> {
        self.conflict(elem, from, to)
    }

    /// Someone crosses at junction `j` in `[from, to)`.
    pub fn add_walker(&mut self, j: u32, from: u64, to: u64) {
        let v = self.walkers.entry(j).or_default();
        let i = v.partition_point(|x| x.0 <= from);
        v.insert(i, (from, to));
        self.walk_max_ms = self.walk_max_ms.max(to - from);
    }

    pub fn release_walker(&mut self, j: u32, from: u64, to: u64) {
        if let Some(v) = self.walkers.get_mut(&j) {
            if let Some(i) = v.iter().position(|x| *x == (from, to)) {
                v.remove(i);
            }
            if v.is_empty() {
                self.walkers.remove(&j);
            }
        }
    }

    /// If people cross at junction `j` during `[from, to)`: when the last
    /// of them is over.
    pub fn walker_conflict(&self, j: u32, from: u64, to: u64) -> Option<u64> {
        let v = self.walkers.get(&j)?;
        let i = v.partition_point(|x| x.0 + self.walk_max_ms <= from);
        v[i..]
            .iter()
            .take_while(|x| x.0 < to)
            .filter(|x| x.1 > from)
            .map(|x| x.1)
            .max()
    }

    /// If `[from, to)` collides with a window of `elem`: the end of that
    /// window.
    fn conflict(&self, elem: u32, from: u64, to: u64) -> Option<u64> {
        let s = self.slots.get(&elem)?;
        let i = s.partition_point(|x| x.until_ms <= from);
        s.get(i).filter(|x| x.in_ms < to).map(|x| x.until_ms)
    }

    fn insert(&mut self, elem: u32, slot: Slot) {
        let s = self.slots.entry(elem).or_default();
        let i = s.partition_point(|x| x.in_ms < slot.in_ms);
        s.insert(i, slot);
    }

    fn remove(&mut self, elem: u32, in_ms: u64, car: u32) {
        if let Some(s) = self.slots.get_mut(&elem) {
            if let Some(i) = s.iter().position(|x| x.in_ms == in_ms && x.car == car) {
                s.remove(i);
            }
            if s.is_empty() {
                self.slots.remove(&elem);
            }
        }
    }

    /// Take the windows of a trip.
    pub fn add(&mut self, net: &RoadNet, trip: &Trip, car: u32, headway: u64) {
        if let Some(first) = trip.hops.first()
            && trip.behind != NONE
        {
            self.insert(
                trip.behind,
                Slot {
                    in_ms: first.in_ms,
                    until_ms: first.in_ms + headway,
                    car,
                },
            );
        }
        for (i, h) in trip.hops.iter().enumerate() {
            let (key, _) = net.hop_key(hop_elem(net, trip, i));
            self.insert(
                key,
                Slot {
                    in_ms: h.in_ms,
                    until_ms: net.taken_until(hop_elem(net, trip, i), h.in_ms, h.out_ms, headway),
                    car,
                },
            );
        }
    }

    /// Take the windows of a vehicle that covers `cover` cells behind its
    /// front (`plan_long`): a cell is taken until the front leaves the
    /// element `cover` hops further on.
    pub fn add_long(&mut self, net: &RoadNet, trip: &Trip, car: u32, headway: u64, cover: usize) {
        if let Some(first) = trip.hops.first()
            && trip.behind != NONE
        {
            self.insert(
                trip.behind,
                Slot {
                    in_ms: first.in_ms,
                    until_ms: first.in_ms + headway,
                    car,
                },
            );
        }
        let last = trip.hops.len().saturating_sub(1);
        for (i, h) in trip.hops.iter().enumerate() {
            let (key, entry) = net.hop_key(hop_elem(net, trip, i));
            let out = trip.hops[(i + cover).min(last)].out_ms;
            let mut until_ms = if entry {
                net.taken_until(hop_elem(net, trip, i), h.in_ms, h.out_ms, headway)
            } else {
                out + headway
            };
            // Where the vehicle comes by the same place again while its
            // tail has only just left it (a bus that turns round at the end
            // of a short street and comes back through the junction),
            // the first window ends where the next begins: it is one
            // vehicle.
            if !entry {
                let again = (i + 1..=last)
                    .take_while(|&j| trip.hops[j].in_ms < until_ms)
                    .find(|&j| net.hop_key(hop_elem(net, trip, j)).0 == key);
                if let Some(j) = again {
                    until_ms = trip.hops[j].in_ms;
                }
            }
            self.insert(key, Slot { in_ms: h.in_ms, until_ms, car });
        }
    }

    /// Take or free a window of something that is not an element (a bus
    /// bay: `key` beyond all elements).
    pub fn add_window(&mut self, key: u32, from: u64, to: u64, car: u32) {
        self.insert(key, Slot { in_ms: from, until_ms: to, car });
    }

    pub fn release_window(&mut self, key: u32, from: u64, car: u32) {
        self.remove(key, from, car);
    }

    /// If `[from, to)` collides with a window of `key`: its end.
    pub fn window_conflict(&self, key: u32, from: u64, to: u64) -> Option<u64> {
        self.conflict(key, from, to)
    }

    /// Free the windows of a trip.
    pub fn release(&mut self, net: &RoadNet, trip: &Trip, car: u32) {
        if let Some(first) = trip.hops.first()
            && trip.behind != NONE
        {
            self.remove(trip.behind, first.in_ms, car);
        }
        for (i, h) in trip.hops.iter().enumerate() {
            let (key, _) = net.hop_key(hop_elem(net, trip, i));
            self.remove(key, h.in_ms, car);
        }
    }

    /// Windows that overlap or are out of order: must be none.
    pub fn collisions(&self) -> Vec<(u32, Slot, Slot)> {
        let mut out = Vec::new();
        for (&e, s) in &self.slots {
            for w in s.windows(2) {
                if w[1].in_ms < w[0].until_ms {
                    out.push((e, w[0], w[1]));
                }
            }
        }
        out
    }

    pub fn memory_bytes(&self) -> usize {
        self.slots
            .values()
            .map(|s| 48 + s.capacity() * std::mem::size_of::<Slot>())
            .sum::<usize>()
            + self
                .walkers
                .values()
                .map(|v| 48 + v.capacity() * 16)
                .sum::<usize>()
    }
}

/// Most steps of one plan; a plan that needs more (traffic lights out of
/// step on a chain of junctions without room to wait between) is given up
/// and the trip takes the plain travel time.
const MAX_PLAN_STEPS: u64 = 20_000;

/// Plan the hops of a route entered at `start_ms`: for every element the
/// earliest free window. Returns the element behind the start and the hops,
/// None if no plan is found.
pub fn plan(
    net: &RoadNet,
    occ: &Occupancy,
    route: &Route,
    start_ms: u64,
    headway: u64,
) -> Option<(u32, Vec<Hop>)> {
    plan_long(net, occ, route, start_ms, headway, 0)
}

/// `plan` for a vehicle longer than a cell (a bus): its tail still takes
/// the `cover` cells behind its front, so each cell stays taken until the
/// front has left the `cover` cells after it (`Occupancy::add_long`).
/// None where a vehicle behind would run into the tail.
pub fn plan_long(
    net: &RoadNet,
    occ: &Occupancy,
    route: &Route,
    start_ms: u64,
    headway: u64,
    cover: usize,
) -> Option<(u32, Vec<Hop>)> {
    let els = net.elems(route);
    let idx: Vec<u32> = els.iter().map(|e| net.elem_index(e.0)).collect();
    let keys: Vec<(u32, bool)> = els.iter().map(|e| net.hop_key(e.0)).collect();
    let behind = net.behind(route.dirs[0], route.from_bound);
    let n = els.len();
    let mut hops: Vec<Hop> = Vec::with_capacity(n);
    let mut out_min = vec![0u64; n];
    let mut k = 0;
    let mut guard = 0u64;
    while k < n {
        hops.truncate(k);
        let (_, free, hold) = els[k];
        let base = if k == 0 { start_ms } else { hops[k - 1].out_ms };
        let mut t = base;
        let end = loop {
            guard += 1;
            if guard > MAX_PLAN_STEPS {
                return None;
            }
            let end = if hold {
                (t + free).max(out_min[k])
            } else {
                if t + free < out_min[k] {
                    t = out_min[k] - free;
                }
                t + free
            };
            let (key, _) = keys[k];
            let until = net.taken_until(els[k].0, t, end, headway);
            let mut clash = occ.conflict(key, t, until);
            // the same element earlier in this trip (a loop)
            for h in hops.iter().zip(&keys).filter(|(_, x)| **x == keys[k]).map(|x| x.0) {
                let h_until = net.taken_until(els[k].0, h.in_ms, h.out_ms, headway);
                if h.in_ms < until && t < h_until {
                    clash = Some(clash.map_or(h_until, |c| c.max(h_until)));
                }
            }
            if k == 0 && clash.is_none() && behind != NONE {
                clash = occ.conflict(behind, t, t + headway);
                // pulling out next to a crossing: wait for the people on it
                let cells = net.cells() as u32;
                if clash.is_none() && behind >= cells {
                    clash = occ.walker_conflict(behind - cells, t, t + headway);
                }
            }
            if clash.is_none()
                && let Elem::Junction { j, from, .. } = els[k].0
            {
                // red light, or people on the crossings
                let arm = net.dirs[from as usize].to_arm;
                let green = net.signal_car(j, arm, t, end + headway - t);
                if green > t {
                    clash = Some(green);
                } else if !net.junctions[j as usize].signal {
                    clash = occ.walker_conflict(j, t, end + headway);
                }
            }
            match clash {
                Some(u) => t = u.max(t + 1),
                None => break end,
            }
        };
        if k > 0 && t > base {
            // the vehicle waits in the element before
            out_min[k - 1] = out_min[k - 1].max(t);
            k -= 1;
            continue;
        }
        // the tail of a long vehicle: the elements behind stay taken until
        // the front leaves this one; where a car or people come into such
        // a window, the vehicle waits before that element until they are
        // gone
        let cells = net.cells() as u32;
        let tail = (1..=cover.min(k)).find_map(|back| {
            let m = k - back;
            let (key, entry) = keys[m];
            if entry {
                return None;
            }
            let from = hops[m].in_ms;
            let walkers = (key >= cells && !net.junctions[(key - cells) as usize].signal)
                .then(|| occ.walker_conflict(key - cells, from, end + headway))
                .flatten();
            occ.conflict(key, from, end + headway).max(walkers).map(|u| (m, u))
        });
        if let Some((m, u)) = tail {
            if m == 0 {
                return None;
            }
            out_min[m - 1] = out_min[m - 1].max(u);
            k = m - 1;
            continue;
        }
        hops.push(Hop {
            elem: idx[k],
            in_ms: t,
            out_ms: end,
        });
        k += 1;
    }
    Some((behind, hops))
}

/// Where a car is on its trip: on a hop (index) or on a drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Located {
    pub hop: Option<usize>,
    pub at: P,
    /// Unit direction × 1024 of travel.
    pub heading: P,
    /// Arc length of the front within the hop.
    pub along_dm: i64,
}

/// The element a hop of a trip stands for, with the lanes of junctions
/// taken from the neighbouring cells.
pub fn hop_elem(net: &RoadNet, trip: &Trip, i: usize) -> Elem {
    let e = trip.hops[i].elem;
    let cells = net.cells() as u32;
    if e < cells {
        let dir = net.cell_dir[e as usize];
        Elem::Cell {
            dir,
            k: e - net.dirs[dir as usize].first_cell,
        }
    } else {
        let from = net.cell_dir[trip.hops[i - 1].elem as usize];
        let to = net.cell_dir[trip.hops[i + 1].elem as usize];
        Elem::Junction {
            j: e - cells,
            from,
            to,
        }
    }
}

/// Speed of a hop.
pub fn hop_kmh(net: &RoadNet, e: Elem) -> u32 {
    match e {
        Elem::Cell { dir, .. } => net.dirs[dir as usize].speed_kmh,
        Elem::Junction { j, from, to } => {
            let jn = &net.junctions[j as usize];
            let (i, o) = (net.dirs[from as usize].to_slot, net.dirs[to as usize].from_slot);
            jn.leg_kmh[i as usize * jn.outs.len() + o as usize]
        }
    }
}

/// Position of a car on the road at `t` (None before it is on the road or
/// after it left it).
pub fn locate(net: &RoadNet, trip: &Trip, t: u64) -> Option<Located> {
    let i = trip
        .hops
        .iter()
        .position(|h| h.in_ms <= t && t < h.out_ms)?;
    let h = trip.hops[i];
    let e = hop_elem(net, trip, i);
    let pts = net.elem_points(e);
    let mut cum = vec![0i64];
    for w in pts.windows(2) {
        cum.push(cum.last().copied().unwrap_or(0) + dist(w[0], w[1]));
    }
    let len = *cum.last().unwrap_or(&0);
    // time runs on real lengths, the points lie in grid decimetres
    let ratio = i64::from(net.elem_ratio_ppm(e, &pts)).max(1);
    let s = (net.street_dm(t - h.in_ms, hop_kmh(net, e)) * crate::roads::PPM / ratio).min(len);
    let k = cum
        .partition_point(|&c| c <= s)
        .clamp(1, pts.len().max(2) - 1);
    let (a, b) = (pts[k - 1], pts[(k).min(pts.len() - 1)]);
    let l = (cum[k] - cum[k - 1]).max(1);
    let at = (
        a.0 + (b.0 - a.0) * (s - cum[k - 1]) / l,
        a.1 + (b.1 - a.1) * (s - cum[k - 1]) / l,
    );
    let d = dist(a, b).max(1);
    Some(Located {
        hop: Some(i),
        at,
        heading: ((b.0 - a.0) * 1024 / d, (b.1 - a.1) * 1024 / d),
        along_dm: s,
    })
}
