//! Direct search: a time-dependent shortest path search with the ranking of
//! the crate documentation. Used for single requests, for requests with
//! blocked departures and as the reference the routing tables must match.

use crate::{Compiled, Error, Journey, Leg, Network, Objective, Outcome, Request, Time};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap};

const NONE: u32 = u32::MAX;

#[derive(Clone, Copy)]
struct Label {
    arr: Time,
    cost: u64,
    hops: u32,
    first_link: u32,
    first_dep: Time,
    /// Link and departure that brought us here.
    via: u32,
    via_dep: Time,
}

impl Label {
    fn key(&self, obj: Objective) -> (u64, u64, u64, u64, u64) {
        let hops = u64::from(self.hops);
        let link = u64::from(self.first_link);
        match obj {
            Objective::Earliest => (self.arr, hops, link, self.first_dep, self.cost),
            Objective::Cheapest => (self.cost, self.arr, hops, link, self.first_dep),
        }
    }
}

pub(crate) fn journey(
    net: &Network,
    c: &Compiled,
    from: usize,
    to: usize,
    class: usize,
    req: &Request,
) -> Result<Outcome, Error> {
    let blocked: BTreeSet<(u32, Time)> = req
        .blocked
        .iter()
        .filter_map(|&(id, t)| {
            c.links
                .binary_search_by_key(&id, |l| l.id)
                .ok()
                .map(|i| (i as u32, t))
        })
        .collect();
    if let Some(j) = run(net, c, from, to, class, req, &blocked, true)? {
        return Ok(Outcome::Found(j));
    }
    if c.preset_blocked.iter().any(|&b| b)
        && let Some(j) = run(net, c, from, to, class, req, &blocked, false)?
    {
        for leg in &j.legs {
            let i = c
                .links
                .binary_search_by_key(&leg.link, |l| l.id)
                .unwrap_or(0);
            if c.preset_blocked[i] {
                return Ok(Outcome::BlockedByPreset {
                    from: leg.from,
                    to: leg.to,
                });
            }
        }
    }
    Ok(Outcome::Unreachable)
}

#[allow(clippy::too_many_arguments)]
fn run(
    net: &Network,
    c: &Compiled,
    from: usize,
    to: usize,
    class: usize,
    req: &Request,
    blocked: &BTreeSet<(u32, Time)>,
    presets: bool,
) -> Result<Option<Journey>, Error> {
    if from == to {
        return Ok(Some(Journey {
            legs: Vec::new(),
            arrival: req.start,
            cost: 0,
        }));
    }
    let modes = &net.classes[&c.class_ids[class]];
    let obj = req.objective;
    let n = c.node_ids.len();
    let mut best: Vec<Option<Label>> = vec![None; n];
    let mut done = vec![false; n];
    let mut heap = BinaryHeap::new();
    best[from] = Some(Label {
        arr: req.start,
        cost: 0,
        hops: 0,
        first_link: NONE,
        first_dep: 0,
        via: NONE,
        via_dep: 0,
    });
    heap.push(Reverse(((0, 0, 0, 0, 0), from)));
    let mut overflow = false;
    while let Some(Reverse((_, v))) = heap.pop() {
        if done[v] {
            continue;
        }
        done[v] = true;
        if v == to {
            break;
        }
        let Some(lab) = best[v] else { continue };
        let ready = if v == from {
            lab.arr
        } else {
            match lab.arr.checked_add(c.transfer[v]) {
                Some(r) => r,
                None => {
                    overflow = true;
                    continue;
                }
            }
        };
        for &l in &c.out[v] {
            let link = &c.links[l as usize];
            let ok = if presets {
                c.allowed[class][l as usize]
            } else {
                modes.contains(&link.mode)
            };
            let w = link.to as usize;
            if !ok || done[w] {
                continue;
            }
            let Some(dep) = board(link, net.period, ready, l, blocked) else {
                overflow = true;
                continue;
            };
            let Some(arr) = dep.checked_add(link.duration) else {
                overflow = true;
                continue;
            };
            let (first_link, first_dep) = if v == from {
                (l, dep)
            } else {
                (lab.first_link, lab.first_dep)
            };
            let cand = Label {
                arr,
                cost: lab.cost.saturating_add(link.cost),
                hops: lab.hops + 1,
                first_link,
                first_dep,
                via: l,
                via_dep: dep,
            };
            if best[w].is_none_or(|b| cand.key(obj) < b.key(obj)) {
                best[w] = Some(cand);
                heap.push(Reverse((cand.key(obj), w)));
            }
        }
    }
    let Some(end) = best[to] else {
        return if overflow {
            Err(Error::TimeOverflow)
        } else {
            Ok(None)
        };
    };
    let mut legs = Vec::new();
    let mut v = to;
    while v != from {
        let lab = best[v].unwrap_or(end);
        let link = &c.links[lab.via as usize];
        legs.push(Leg {
            link: link.id,
            from: c.node_ids[link.from as usize],
            to: c.node_ids[link.to as usize],
            departure: lab.via_dep,
            arrival: lab.arr,
        });
        v = link.from as usize;
    }
    legs.reverse();
    // Arrival times along the path: each leg's arrival as stored is the
    // arrival of the label at its end node, which is that leg's arrival.
    Ok(Some(Journey {
        legs,
        arrival: end.arr,
        cost: end.cost,
    }))
}

/// First departure of a link that someone ready at `ready` can board,
/// skipping blocked departures.
fn board(
    link: &crate::CLink,
    period: Time,
    ready: Time,
    l: u32,
    blocked: &BTreeSet<(u32, Time)>,
) -> Option<Time> {
    let mut t = ready.checked_add(link.cutoff)?;
    loop {
        let d = crate::next_at_or_after(&link.departures, period, t)?;
        if !blocked.contains(&(l, d)) {
            return Some(d);
        }
        t = d.checked_add(1)?;
    }
}
