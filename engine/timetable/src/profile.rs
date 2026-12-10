//! Routing profiles: for one destination, every node's best next step as a
//! function of the time one is ready there, over a whole period.
//!
//! A node's candidates are its boarding slots (link and departure). The value
//! of a slot is the best continuation from the link's end node, ready at the
//! arrival plus that node's transfer time. Values only improve, so a work
//! list converges to the unique optimum; the result does not depend on the
//! order of the work list.

use crate::{ClassSlots, Compiled, Error, Objective, Time};
use std::collections::VecDeque;
use std::sync::atomic::Ordering;

const NONE: u32 = u32::MAX;

/// A candidate next step in absolute time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cand {
    pub arr: Time,
    pub dep: Time,
    pub cost: u64,
    pub hops: u32,
    pub link: u32,
}

impl Cand {
    fn key(&self, obj: Objective) -> (u64, u64, u64, u64, u64) {
        let hops = u64::from(self.hops);
        let link = u64::from(self.link);
        match obj {
            Objective::Earliest => (self.arr, hops, link, self.dep, self.cost),
            Objective::Cheapest => (self.cost, self.arr, hops, link, self.dep),
        }
    }

    fn shifted(mut self, by: Time) -> Option<Cand> {
        self.arr = self.arr.checked_add(by)?;
        self.dep = self.dep.checked_add(by)?;
        Some(self)
    }
}

/// Value of a slot: the journey that starts with it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Val {
    arr: Time,
    cost: u64,
    hops: u32,
}

/// The compact profile of one destination: per node the winning step for
/// each stretch of the period, as (latest ready offset, step) sorted by
/// offset. Empty for the destination itself and for nodes that cannot reach
/// it.
#[derive(Debug)]
pub struct Profile {
    items: Vec<Vec<(Time, Cand)>>,
}

impl Profile {
    /// Best step from node `u` for someone ready at absolute time `r`.
    pub(crate) fn eval(&self, u: usize, r: Time, period: Time) -> Result<Option<Cand>, Error> {
        let items = &self.items[u];
        let Some(first) = items.first() else {
            return Ok(None);
        };
        let q = r / period;
        let rr = r % period;
        let i = items.partition_point(|&(d, _)| d < rr);
        let (c, k) = if i < items.len() {
            (items[i].1, q)
        } else {
            (first.1, q.checked_add(1).ok_or(Error::TimeOverflow)?)
        };
        let by = k.checked_mul(period).ok_or(Error::TimeOverflow)?;
        c.shifted(by).map(Some).ok_or(Error::TimeOverflow)
    }

    pub(crate) fn checksum(&self) -> u64 {
        let mut h = det::hash::mix(self.items.len() as u64);
        for (u, list) in self.items.iter().enumerate() {
            if list.is_empty() {
                continue;
            }
            h = crate::fold(h, u as u64);
            for (d, c) in list {
                for v in [
                    *d,
                    c.arr,
                    c.dep,
                    c.cost,
                    u64::from(c.hops),
                    u64::from(c.link),
                ] {
                    h = crate::fold(h, v);
                }
            }
        }
        h
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        let item = std::mem::size_of::<(Time, Cand)>();
        self.items
            .iter()
            .map(|l| 24 + l.len() * item)
            .sum::<usize>()
            + 64
    }
}

struct Work<'a> {
    c: &'a Compiled,
    slots: &'a ClassSlots,
    period: Time,
    obj: Objective,
    /// Per slot (global position): its value under the current profile.
    vals: Vec<Option<Val>>,
    /// Per slot: best slot of its node among those up to it / from it on.
    pre: Vec<u32>,
    suf: Vec<u32>,
}

impl Work<'_> {
    #[inline]
    fn cand(&self, i: u32) -> Option<Cand> {
        let s = self.slots.all[i as usize];
        let v = self.vals[i as usize]?;
        Some(Cand {
            arr: v.arr,
            dep: s.dep,
            cost: v.cost,
            hops: v.hops,
            link: s.link,
        })
    }

    #[inline]
    fn better(&self, a: &Cand, b: &Cand) -> bool {
        a.key(self.obj) < b.key(self.obj)
    }

    /// Rebuilds the best-of arrays of node `u`.
    fn rebuild(&mut self, u: usize) {
        let range = self.slots.range(u);
        let mut best: Option<(u32, Cand)> = None;
        for i in range.clone() {
            if let Some(c) = self.cand(i as u32)
                && best.as_ref().is_none_or(|(_, b)| self.better(&c, b))
            {
                best = Some((i as u32, c));
            }
            self.pre[i] = best.map_or(NONE, |(j, _)| j);
        }
        let mut best: Option<(u32, Cand)> = None;
        for i in range.rev() {
            if let Some(c) = self.cand(i as u32)
                && best.as_ref().is_none_or(|(_, b)| self.better(&c, b))
            {
                best = Some((i as u32, c));
            }
            self.suf[i] = best.map_or(NONE, |(j, _)| j);
        }
    }

    /// Best step at node `u` for ready time `r` under the current values.
    fn eval(&self, u: usize, r: Time) -> Option<Cand> {
        let range = self.slots.range(u);
        let list = &self.slots.all[range.clone()];
        let q = r / self.period;
        let rr = r % self.period;
        let i = range.start + list.partition_point(|s| s.deadline < rr);
        let base = q.checked_mul(self.period)?;
        let a = (i < range.end && self.suf[i] != NONE)
            .then(|| self.cand(self.suf[i]))
            .flatten()
            .and_then(|c| c.shifted(base));
        let b = (i > range.start && self.pre[i - 1] != NONE)
            .then(|| self.cand(self.pre[i - 1]))
            .flatten()
            .and_then(|c| c.shifted(base.checked_add(self.period)?));
        match (a, b) {
            (Some(a), Some(b)) => Some(if self.better(&b, &a) { b } else { a }),
            (a, b) => a.or(b),
        }
    }
}

/// Computes the profile of destination `target` for one class and objective.
pub(crate) fn compute(
    c: &Compiled,
    period: Time,
    target: usize,
    class: usize,
    obj: Objective,
) -> Profile {
    let n = c.node_ids.len();
    let slots = &c.slots[class];
    let total = slots.all.len();
    let mut w = Work {
        c,
        slots,
        period,
        obj,
        vals: vec![None; total],
        pre: vec![NONE; total],
        suf: vec![NONE; total],
    };
    let allowed = &c.allowed[class];
    // First in, first out; the order changes speed only, values converge
    // to the same optimum (a priority by remaining travel time was slower).
    let mut queue = VecDeque::from([target]);
    let mut queued = vec![false; n];
    queued[target] = true;
    let mut dirty = vec![false; n];
    let mut dirty_list = Vec::new();
    let mut evaluated = 0u64;
    while let Some(v) = queue.pop_front() {
        queued[v] = false;
        for &l in &c.inc[v] {
            let l = l as usize;
            let u = c.links[l].from as usize;
            if u == target || !allowed[l] {
                continue;
            }
            let mut changed = false;
            for &p in &slots.of_link[l] {
                evaluated += 1;
                let new = slot_value(&w, target, slots.all[p as usize].dep, l, v);
                if w.vals[p as usize] != new {
                    w.vals[p as usize] = new;
                    changed = true;
                }
            }
            if changed && !dirty[u] {
                dirty[u] = true;
                dirty_list.push(u);
            }
        }
        for u in dirty_list.drain(..) {
            dirty[u] = false;
            w.rebuild(u);
            if !queued[u] {
                queued[u] = true;
                queue.push_back(u);
            }
        }
    }
    c.work.fetch_add(evaluated, Ordering::Relaxed);

    let mut items = vec![Vec::new(); n];
    for (u, out) in items.iter_mut().enumerate() {
        if u == target {
            continue;
        }
        let mut list: Vec<(Time, Cand)> = Vec::new();
        for s in &slots.all[slots.range(u)] {
            let Some(cand) = w.eval(u, s.deadline) else {
                continue;
            };
            // The winner holds from the previous deadline up to this one;
            // runs of the same winner collapse into their last deadline.
            match list.last_mut() {
                Some(last) if last.1 == cand => last.0 = s.deadline,
                _ => list.push((s.deadline, cand)),
            }
        }
        *out = list;
    }
    Profile { items }
}

fn slot_value(w: &Work, target: usize, dep: Time, l: usize, v: usize) -> Option<Val> {
    let link = &w.c.links[l];
    let arr = dep.checked_add(link.duration)?;
    if v == target {
        return Some(Val {
            arr,
            cost: link.cost,
            hops: 1,
        });
    }
    let ready = arr.checked_add(w.c.transfer[v])?;
    let next = w.eval(v, ready)?;
    Some(Val {
        arr: next.arr,
        cost: link.cost.saturating_add(next.cost),
        hops: next.hops.saturating_add(1),
    })
}
