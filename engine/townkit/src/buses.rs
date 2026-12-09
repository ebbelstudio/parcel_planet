//! Bus lines (Keith, 09.12.2026: buses are shared, not one per passenger).
//!
//! A line runs from bus bay to bus bay of a city. Every
//! `bus_interval_minutes` within the service hours a bus leaves its first
//! stop and drives the line to the end: like a car it takes cells and
//! junctions (`traffic::plan_long`, it covers `bus_cells` cells), waits at
//! red lights, and stands `bus_dwell_ms` in each bay. Lines follow from the
//! road net, the runs are saved with the game.

use crate::parking::StandKind;
use crate::roads::{NONE, RoadNet, Route, Scratch, dist};
use crate::traffic::{self, Occupancy, Trip};
use crate::params::TrafficBalance;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Vehicle ids of buses in the occupancy start here (cars count from 0).
pub const BUS_ID_BASE: u32 = 0x4000_0000;

/// A line: its stops (bus bays, index in the city's stands) and the
/// route from each stop to the next.
#[derive(Clone, Debug)]
pub struct Line {
    pub stops: Vec<u32>,
    pub routes: Vec<Route>,
}

/// One bus on its way along a line.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BusRun {
    pub city: u16,
    pub line: u16,
    /// From each stop to the next; a leg starts when the bus has stood
    /// its dwell time at the stop.
    pub legs: Vec<Trip>,
}

impl BusRun {
    /// When the bus leaves the road after its last stop.
    pub fn end_ms(&self) -> u64 {
        self.legs.last().map_or(0, |l| l.arrive_ms)
    }
}

/// All buses on the road, by vehicle id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Buses {
    pub runs: BTreeMap<u32, BusRun>,
    pub next_id: u32,
}

/// The lines of a city: chains of bus bays, each next stop the nearest bay
/// not yet served within the spacing, reached by road.
pub fn lines(net: &RoadNet, t: &TrafficBalance, sc: &mut Scratch) -> Vec<Line> {
    let bays: Vec<u32> = (0..net.stands.list.len() as u32)
        .filter(|&i| net.stands.list[i as usize].kind == StandKind::BusBay)
        .collect();
    let (near, far) = (i64::from(t.bus_stop_spacing_dm.0), i64::from(t.bus_stop_spacing_dm.1));
    let mut served = vec![false; bays.len()];
    let mut out = Vec::new();
    while out.len() < t.bus_lines_max as usize {
        // start at the free bay farthest from the centre
        let Some(first) = (0..bays.len())
            .filter(|&k| !served[k])
            .max_by_key(|&k| (dist(net.stands.list[bays[k] as usize].at, (0, 0)), std::cmp::Reverse(k)))
        else {
            break;
        };
        served[first] = true;
        let mut line = Line {
            stops: vec![bays[first]],
            routes: Vec::new(),
        };
        let mut here = first;
        loop {
            let at = net.stands.list[bays[here] as usize].at;
            let mut next: Option<(usize, Route)> = None;
            let mut cands: Vec<usize> = (0..bays.len())
                .filter(|&k| !served[k])
                .filter(|&k| {
                    let d = dist(at, net.stands.list[bays[k] as usize].at);
                    d >= near && d <= far
                })
                .collect();
            cands.sort_by_key(|&k| (dist(at, net.stands.list[bays[k] as usize].at), k));
            for k in cands {
                let (a, b) = (net.stands.list[bays[here] as usize].access, net.stands.list[bays[k] as usize].access);
                // no detour: at most twice the straight distance
                if let Some(r) = net.route_between(sc, a, b)
                    && r.len_dm <= 2 * dist(at, net.stands.list[bays[k] as usize].at) + far / 4
                {
                    next = Some((k, r));
                    break;
                }
            }
            let Some((k, r)) = next else { break };
            if line.stops.len() >= t.bus_line_stops_max as usize {
                break;
            }
            served[k] = true;
            line.stops.push(bays[k]);
            line.routes.push(r);
            here = k;
        }
        if !line.routes.is_empty() {
            out.push(line);
        }
    }
    out
}

/// Departure times (clock ms) of the buses of every line in `(from, to]`.
pub fn departures(t: &TrafficBalance, day_ms: u64, from: u64, to: u64) -> Vec<u64> {
    let step = u64::from(t.bus_interval_minutes) * 60_000;
    let (h0, h1) = (u64::from(t.bus_service_hours.0), u64::from(t.bus_service_hours.1));
    let mut out = Vec::new();
    let day0 = from / day_ms * day_ms;
    let mut day = day0;
    while day <= to {
        let mut s = day + h0 * day_ms / 24;
        let end = day + h1 * day_ms / 24;
        while s < end {
            if s > from && s <= to {
                out.push(s);
            }
            s += step;
        }
        day += day_ms;
    }
    out
}

/// Occupancy key of a bus bay (beyond all elements of the road net).
pub fn bay_key(stand: u32) -> u32 {
    u32::MAX - stand
}

/// Time windows in which a run stands in its bays: from arriving until a
/// headway after leaving (the last stop: the dwell).
pub fn bay_windows(run: &BusRun, dwell: u64, headway: u64) -> Vec<(u32, u64, u64)> {
    run.legs
        .iter()
        .enumerate()
        .map(|(k, l)| {
            let leave = run.legs.get(k + 1).map_or(l.arrive_ms + dwell, |n| n.depart_ms);
            (bay_key(l.to_stand), l.arrive_ms, leave + headway)
        })
        .collect()
}

/// Take the bays of a run.
pub fn take_bays(occ: &mut Occupancy, run: &BusRun, id: u32, dwell: u64, headway: u64) {
    for (k, a, b) in bay_windows(run, dwell, headway) {
        occ.add_window(k, a, b, id);
    }
}

/// Free the windows of a run: its legs and its bays.
pub fn release(net: &RoadNet, occ: &mut Occupancy, run: &BusRun, id: u32, dwell: u64, headway: u64) {
    for leg in &run.legs {
        occ.release(net, leg, id);
    }
    for (k, a, _) in bay_windows(run, dwell, headway) {
        occ.release_window(k, a, id);
    }
}

/// Plan a bus `id` along `line` leaving its first stop at `start`: leg by
/// leg, with the dwell time at each stop, each leg taking its windows in
/// `occ`. Stops early where a leg finds no plan.
#[allow(clippy::too_many_arguments)]
pub fn plan_run(
    net: &RoadNet,
    occ: &mut Occupancy,
    id: u32,
    line: &Line,
    city: u16,
    line_ix: u16,
    start: u64,
    t: &TrafficBalance,
    headway: u64,
) -> Option<BusRun> {
    let dwell = u64::from(t.bus_dwell_ms) * net.slow;
    let cover = t.bus_cells.saturating_sub(1) as usize;
    let mut legs: Vec<Trip> = Vec::new();
    let mut at = start;
    let mut ok = true;
    for (k, r) in line.routes.iter().enumerate() {
        let Some((behind, hops)) = traffic::plan_long(net, occ, r, at, headway, cover) else {
            break;
        };
        let Some(last) = hops.last().map(|h| h.out_ms) else { break };
        let trip = Trip {
            city,
            from: NONE,
            to: NONE,
            depart_ms: at,
            arrive_ms: last + headway,
            behind,
            hops,
            from_stand: line.stops[k],
            to_stand: line.stops[k + 1],
        };
        // another bus still stands in the bay: this run is cancelled
        let bay = bay_key(trip.to_stand);
        if occ.window_conflict(bay, trip.arrive_ms, trip.arrive_ms + dwell + headway).is_some() {
            ok = false;
            break;
        }
        occ.add_long(net, &trip, id, headway, cover);
        at = trip.arrive_ms + dwell;
        legs.push(trip);
    }
    let run = BusRun {
        city,
        line: line_ix,
        legs,
    };
    if !ok || run.legs.is_empty() {
        for leg in &run.legs {
            occ.release(net, leg, id);
        }
        return None;
    }
    take_bays(occ, &run, id, dwell, headway);
    Some(run)
}
