//! Event queue for citizens: a calendar wheel with one bucket per tick.
//!
//! Scheduling and popping are O(1). Entries due at the same tick are handled
//! in citizen id order, so the queue itself carries no state that matters for
//! determinism and can be rebuilt from the citizens after loading.

use std::collections::BTreeMap;

pub struct Queue {
    wheel: Vec<Vec<u32>>,
    /// Entries further away than the wheel covers.
    overflow: BTreeMap<u64, Vec<u32>>,
    len: usize,
}

impl Queue {
    /// `horizon` = number of ticks the wheel covers directly.
    pub fn new(horizon: u64) -> Self {
        Self {
            wheel: vec![Vec::new(); horizon as usize],
            overflow: BTreeMap::new(),
            len: 0,
        }
    }

    fn horizon(&self) -> u64 {
        self.wheel.len() as u64
    }

    /// Schedule `item` at `tick` (must be after `now`).
    pub fn push(&mut self, now: u64, tick: u64, item: u32) {
        debug_assert!(tick > now, "events must be scheduled in the future");
        if tick - now < self.horizon() {
            let h = self.horizon();
            self.wheel[(tick % h) as usize].push(item);
        } else {
            self.overflow.entry(tick).or_default().push(item);
        }
        self.len += 1;
    }

    /// Take all items due at `tick`, sorted by id. `out` is reused.
    pub fn pop_due(&mut self, tick: u64, out: &mut Vec<u32>) {
        out.clear();
        let h = self.horizon();
        let bucket = &mut self.wheel[(tick % h) as usize];
        out.append(bucket);
        if let Some(mut far) = self.overflow.remove(&tick) {
            out.append(&mut far);
        }
        self.len -= out.len();
        out.sort_unstable();
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn memory_bytes(&self) -> usize {
        self.wheel.capacity() * std::mem::size_of::<Vec<u32>>()
            + self.wheel.iter().map(|b| b.capacity() * 4).sum::<usize>()
            + self
                .overflow
                .values()
                .map(|v| v.capacity() * 4 + 48)
                .sum::<usize>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_and_far_events_come_back_sorted() {
        let mut q = Queue::new(10);
        q.push(0, 5, 3);
        q.push(0, 5, 1);
        q.push(0, 25, 7);
        q.push(0, 15, 9);
        let mut out = Vec::new();
        q.pop_due(5, &mut out);
        assert_eq!(out, vec![1, 3]);
        q.pop_due(15, &mut out);
        assert_eq!(out, vec![9]);
        q.pop_due(25, &mut out);
        assert_eq!(out, vec![7]);
        assert_eq!(q.len(), 0);
    }
}
