//! Helpers shared by the tests of the flow crate.

#![allow(dead_code)]

use flow::{FirstExit, ItemId, Move, Network, Router, SegmentId, SegmentParams};

pub const A: SegmentId = SegmentId(0);
pub const B: SegmentId = SegmentId(1);
pub const C: SegmentId = SegmentId(2);
pub const X: SegmentId = SegmentId(9);

/// Segment parameters: capacity, travel steps, rate num/den, staff need.
pub fn p(capacity: u32, travel_steps: u32, rate_num: u32, rate_den: u32, staff_required: u32) -> SegmentParams {
    SegmentParams { capacity, travel_steps, rate_num, rate_den, staff_required }
}

/// Network from segments and connections.
pub fn net(segs: &[(SegmentId, SegmentParams)], links: &[(SegmentId, SegmentId)]) -> Network {
    let mut n = Network::new();
    for &(id, params) in segs {
        n.add_segment(id, params).unwrap();
    }
    for &(f, t) in links {
        n.connect(f, t).unwrap();
    }
    n
}

/// One step with the first-exit router; checks the invariants afterwards.
pub fn step(n: &mut Network) -> Vec<Move> {
    step_with(n, &mut FirstExit)
}

pub fn step_with<R: Router>(n: &mut Network, r: &mut R) -> Vec<Move> {
    let mut m = Vec::new();
    n.step(r, &mut m).unwrap();
    n.check().unwrap();
    m
}

/// `k` steps, one at a time.
pub fn steps(n: &mut Network, k: u64) -> Vec<Move> {
    let mut all = Vec::new();
    for _ in 0..k {
        all.extend(step(n));
    }
    all
}

pub fn items(n: &Network, s: SegmentId) -> u32 {
    n.stats(s).unwrap().items
}

pub fn ids(n: &Network, s: SegmentId) -> Vec<u64> {
    n.items_in(s).unwrap().map(|i| i.0).collect()
}

pub fn offer_many(n: &mut Network, s: SegmentId, range: std::ops::Range<u64>) {
    for i in range {
        n.offer(s, ItemId(i)).unwrap();
    }
}

/// A random network with random inputs, from a fixed seed (D-09).
pub struct RandomRun {
    pub net: Network,
    pub params: Vec<SegmentParams>,
    pub ends: Vec<SegmentId>,
    pub seed: u64,
}

impl RandomRun {
    pub fn new(seed: u64) -> Self {
        let mut rng = det::Xoshiro::stream(seed, 0x0F10);
        let count = rng.range_inclusive(2, 40) as u32;
        let mut net = Network::new();
        let mut params = Vec::new();
        for i in 0..count {
            let pr = p(
                rng.range_inclusive(1, 20) as u32,
                rng.range_inclusive(1, 4) as u32,
                rng.range_inclusive(1, 9) as u32,
                rng.range_inclusive(1, 7) as u32,
                rng.range_inclusive(0, 3) as u32,
            );
            net.add_segment(SegmentId(i), pr).unwrap();
            net.set_staff(SegmentId(i), rng.range_inclusive(0, 5) as u32).unwrap();
            params.push(pr);
        }
        for i in 0..count {
            // About a quarter of the segments are ends; the rest get one to
            // three exits anywhere, so branches, merges and loops appear.
            if rng.below(4) == 0 {
                continue;
            }
            for _ in 0..rng.range_inclusive(1, 3) {
                let to = SegmentId(rng.below(u64::from(count)) as u32);
                let _ = net.connect(SegmentId(i), to);
            }
        }
        let ends = (0..count).map(SegmentId).filter(|&s| net.is_end(s).unwrap()).collect();
        RandomRun { net, params, ends, seed }
    }

    /// Router that depends only on segment and item, never on call order.
    pub fn router(&self) -> impl FnMut(SegmentId, ItemId, &[SegmentId]) -> SegmentId + use<> {
        let seed = self.seed;
        move |s: SegmentId, i: ItemId, exits: &[SegmentId]| {
            exits[det::roll_below(seed, u64::from(s.0), i.0, 7, exits.len() as u64) as usize]
        }
    }

    /// Inputs before step `t`: offers and takes, decided by the seed and
    /// the step only. Taken items are appended to `taken`.
    pub fn inputs(&mut self, t: u64, next_item: &mut u64, taken: &mut Vec<ItemId>) {
        let count = self.params.len() as u64;
        for k in 0..3 {
            if det::roll_below(self.seed, t, k, 1, 2) == 0 {
                let s = SegmentId(det::roll_below(self.seed, t, k, 2, count) as u32);
                if self.net.offer(s, ItemId(*next_item)).is_ok() {
                    *next_item += 1;
                }
            }
        }
        for (k, &e) in self.ends.iter().enumerate() {
            if det::roll_below(self.seed, t, k as u64, 3, 3) == 0 {
                self.net.take(e, 2, taken).unwrap();
            }
        }
    }
}
