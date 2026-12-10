//! Networks of segments with queues, computed in whole steps.
//!
//! Engine crate: no game knowledge and no dependency on game crates
//! (guard: `crates/guards/tests/workspace.rs`). Integer arithmetic only, so
//! the same inputs give the same result on every platform. The crate speaks
//! only of items ([`ItemId`]), segments ([`SegmentId`]), steps and staff.
//!
//! # Rules
//!
//! These rules are the contract the callers build against.
//!
//! - **R1 Segment.** A segment has a `capacity` in items (at least 1), a
//!   travel time `travel_steps` (at least 1), a throughput of
//!   `rate_num / rate_den` items per step at full staff, a staff need
//!   `staff_required` (0 means: needs no staff) and an ordered list of exits.
//!   A segment without exits is an end segment.
//! - **R2 Steps.** The network counts steps in `now`, starting at 0.
//!   [`Network::step`] computes step `now` and then increments `now`.
//!   [`Network::advance`]`(n)` is `n` times `step`.
//! - **R3 Offer.** Between steps the caller puts items on a segment with
//!   [`Network::offer`]. A full segment refuses and nothing changes. An
//!   accepted item enters at step `now`. An item is ripe once
//!   `now >= entered + travel_steps`.
//! - **R4 FIFO.** Items leave a segment strictly in the order they entered.
//!   If the front ripe item cannot leave, every item behind it waits.
//! - **R5 Throughput.** Every step a segment earns credit
//!   `rate_num * min(staff, staff_required)` (or `rate_num` without staff
//!   need). The number of items that may leave in this step is the credit
//!   divided by `rate_den * staff_required` (or `rate_den`), rounded down.
//!   The remainder stays as credit; whole items not used in the step are
//!   dropped. Credit therefore never piles up while a segment is empty,
//!   blocked or unstaffed.
//! - **R6 Free space.** Free space is fixed at the start of a step for all
//!   segments. A place freed during a step is usable in the next step. An
//!   item changes segment at most once per step. The result does not depend
//!   on the order in which segments are computed.
//! - **R7 Exits.** A segment with several exits asks the caller's
//!   [`Router`] for the exit of each item. The crate does not know why.
//! - **R8 Merging.** When several segments want into the same segment and
//!   the free space is short, places go round robin: starting with the
//!   feeder with the smallest id, then always with the feeder after the one
//!   served last. The pointer is kept from step to step.
//! - **R9 Take.** The caller removes ripe items between steps with
//!   [`Network::take`]. Items not taken stay and back up the network.
//! - **R10 Lazy computation.** Every segment is computed only in steps in
//!   which it can act: when its front item becomes ripe, when it next has
//!   credit for an item, or in the step after its blocked target freed a
//!   place. Steps in which nothing can happen are skipped. This is exact,
//!   not an approximation: skipping gives the same state as computing every
//!   step, so a network nobody looks at gives the same times.
//!
//! Every function that changes the network keeps the item count: accepted
//! items equal items in the network plus taken items plus items returned by
//! [`Network::remove_segment`] ([`Network::check`]).

#![deny(clippy::float_arithmetic)]
#![warn(missing_docs)]

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

use serde::{Deserialize, Serialize};

/// Step value meaning "not scheduled" or "never".
const NEVER: u64 = u64::MAX;

/// Identifier of a segment, chosen by the caller. Ids index a table, so they
/// should be small and dense.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SegmentId(pub u32);

/// Identifier of an item, chosen by the caller and unique in the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ItemId(pub u64);

/// The numbers that describe a segment (R1). The caller fills them from its
/// own data; the crate holds no values of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SegmentParams {
    /// Items the segment holds at most, at least 1.
    pub capacity: u32,
    /// Steps an item needs from entering until it may leave, at least 1.
    pub travel_steps: u32,
    /// Numerator of the throughput in items per step at full staff.
    pub rate_num: u32,
    /// Denominator of the throughput, at least 1.
    pub rate_den: u32,
    /// Staff needed for full throughput; 0 means no staff is needed.
    pub staff_required: u32,
}

/// Errors of the network. They carry ids, never text: the caller turns them
/// into its own codes and messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowError {
    /// A segment was given `capacity = 0`.
    ZeroCapacity,
    /// A segment was given `travel_steps = 0`.
    ZeroTravel,
    /// A segment was given `rate_den = 0`.
    ZeroRateDenominator,
    /// The segment does not exist.
    UnknownSegment(SegmentId),
    /// A segment with this id exists already.
    DuplicateSegment(SegmentId),
    /// The connection exists already.
    DuplicateConnection {
        /// Feeding segment.
        from: SegmentId,
        /// Receiving segment.
        to: SegmentId,
    },
    /// The item is in the network already.
    DuplicateItem(ItemId),
    /// The segment has no free place.
    Full(SegmentId),
    /// The router named an exit the segment does not have. The item stayed.
    InvalidExit {
        /// Segment the item is in.
        segment: SegmentId,
        /// The item.
        item: ItemId,
        /// The exit the router named.
        exit: SegmentId,
    },
    /// [`Network::check`] found a broken invariant.
    Inconsistent(Breach),
}

/// Which invariant [`Network::check`] found broken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Breach {
    /// Accepted items differ from items held, taken and returned.
    CountMismatch,
    /// The item index does not match the queues.
    IndexMismatch,
    /// The item is listed in a segment other than the one holding it, or
    /// is held twice.
    ItemMisplaced(ItemId),
    /// The segment holds more items than its capacity.
    OverCapacity(SegmentId),
}

/// One change of segment, reported by [`Network::step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Move {
    /// The item.
    pub item: ItemId,
    /// Segment it left.
    pub from: SegmentId,
    /// Segment it entered.
    pub to: SegmentId,
    /// Step in which it changed (its entry step in `to`).
    pub step: u64,
}

/// Figures of one segment, all integers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentStats {
    /// Items held now.
    pub items: u32,
    /// Capacity.
    pub capacity: u32,
    /// Items that left through an exit so far (not counting taken items).
    pub passed: u64,
    /// Steps in which the segment had a ripe item it could not hand on
    /// because the target was full.
    pub blocked_steps: u64,
    /// Items moved in the last step, in thousandths of the effective
    /// throughput per step, at most 1000.
    pub utilization_permille: u32,
    /// Staff present.
    pub staff: u32,
    /// Staff needed for full throughput.
    pub staff_required: u32,
}

/// Where an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Location {
    /// Segment holding the item.
    pub segment: SegmentId,
    /// Step the item entered the segment.
    pub entered: u64,
    /// Place in the queue, 0 = front.
    pub place: u32,
}

/// Chooses the exit of an item in a segment with several exits (R7).
pub trait Router {
    /// Exit for `item` leaving `segment`; must be one of `exits`.
    fn route(&mut self, segment: SegmentId, item: ItemId, exits: &[SegmentId]) -> SegmentId;
}

impl<F: FnMut(SegmentId, ItemId, &[SegmentId]) -> SegmentId> Router for F {
    #[inline]
    fn route(&mut self, segment: SegmentId, item: ItemId, exits: &[SegmentId]) -> SegmentId {
        self(segment, item, exits)
    }
}

/// Router that always takes the first exit.
#[derive(Clone, Copy, Debug, Default)]
pub struct FirstExit;

impl Router for FirstExit {
    #[inline]
    fn route(&mut self, _: SegmentId, _: ItemId, exits: &[SegmentId]) -> SegmentId {
        exits[0]
    }
}

/// An item in the network. Queues hold handles into the item table, so a
/// move touches no map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct ItemRec {
    id: ItemId,
    entered: u64,
    seg: u32,
}

/// Two different segments, both mutable.
#[inline]
fn pair(segs: &mut [Option<Segment>], a: u32, b: u32) -> (&mut Segment, &mut Segment) {
    let (a, b) = (a as usize, b as usize);
    let (x, y) = if a < b {
        let (lo, hi) = segs.split_at_mut(b);
        (&mut lo[a], &mut hi[0])
    } else {
        let (lo, hi) = segs.split_at_mut(a);
        (&mut hi[0], &mut lo[b])
    };
    (x.as_mut().expect("live segment"), y.as_mut().expect("live segment"))
}

/// Step from which the item behind handle `h` may leave its segment.
#[inline]
fn ripe(items: &[ItemRec], h: u32, travel_steps: u32) -> u64 {
    items[h as usize].entered.saturating_add(u64::from(travel_steps))
}

/// How a segment ended a step (scratch, never stored).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Outcome {
    #[default]
    Free,
    Blocked(u32),
    Error,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Segment {
    params: SegmentParams,
    exits: Vec<SegmentId>,
    queue: VecDeque<u32>,
    staff: u32,
    /// Credit before step `credit_step` (R5); later credit follows lazily.
    credit: u64,
    credit_step: u64,
    /// Feeder served last when merging (R8).
    rr_last: Option<SegmentId>,
    passed: u64,
    blocked_total: u64,
    blocked_since: Option<u64>,
    blocked_on: Option<SegmentId>,
    last_move_step: u64,
    last_moved: u32,
    /// Step this segment is next computed in, or `NEVER`.
    wake_at: u64,
    /// Feeders waiting for a free place here.
    waiters: Vec<SegmentId>,
    /// Target whose waiter list holds this segment.
    listed_on: Option<SegmentId>,
    /// Number of segments that have this one as an exit.
    #[serde(skip)]
    feeders: u32,
    // Scratch of the running step.
    #[serde(skip)]
    inbox: Vec<u32>,
    #[serde(skip)]
    cursor: u32,
    #[serde(skip)]
    budget: u64,
    #[serde(skip)]
    free: u32,
    #[serde(skip)]
    start_len: u32,
    #[serde(skip)]
    touched: bool,
    #[serde(skip)]
    granted: bool,
    #[serde(skip)]
    outcome: Outcome,
}

impl Segment {
    fn new(params: SegmentParams) -> Self {
        Segment {
            params,
            exits: Vec::new(),
            queue: VecDeque::new(),
            staff: 0,
            credit: 0,
            credit_step: 0,
            rr_last: None,
            passed: 0,
            blocked_total: 0,
            blocked_since: None,
            blocked_on: None,
            last_move_step: NEVER,
            last_moved: 0,
            wake_at: NEVER,
            waiters: Vec::new(),
            listed_on: None,
            feeders: 0,
            inbox: Vec::new(),
            cursor: 0,
            budget: 0,
            free: 0,
            start_len: 0,
            touched: false,
            granted: false,
            outcome: Outcome::Free,
        }
    }

    /// Credit earned per step and credit needed per item (R5).
    #[inline]
    fn rate(&self) -> (u128, u128) {
        let p = &self.params;
        if p.staff_required == 0 {
            (u128::from(p.rate_num), u128::from(p.rate_den))
        } else {
            let staff = self.staff.min(p.staff_required);
            (
                u128::from(p.rate_num) * u128::from(staff),
                u128::from(p.rate_den) * u128::from(p.staff_required),
            )
        }
    }

    /// Credit remainder before the accrual of step `t` (t >= credit_step).
    #[inline]
    fn credit_before(&self, t: u64) -> u128 {
        let (inc, div) = self.rate();
        if div <= u128::from(u32::MAX) {
            // Common case: everything fits 64-bit arithmetic.
            let (inc, div) = (inc as u64 % div as u64, div as u64);
            let k = (t - self.credit_step) % div;
            return u128::from((self.credit + k * inc) % div);
        }
        let k = u128::from(t - self.credit_step) % div;
        (u128::from(self.credit) + k * (inc % div)) % div
    }

    /// Items that may leave in step `t`.
    #[inline]
    fn allowed(&self, t: u64) -> u64 {
        let (inc, div) = self.rate();
        if div <= u128::from(u32::MAX) && inc <= u128::from(u32::MAX) {
            let cb = self.credit_before(t) as u64;
            return (cb + inc as u64) / div as u64;
        }
        let n = (self.credit_before(t) + inc) / div;
        u64::try_from(n).unwrap_or(u64::MAX)
    }

    /// First step `>= from` in which at least one item may leave.
    fn next_allowed(&self, from: u64) -> u64 {
        let (inc, div) = self.rate();
        if inc == 0 {
            return NEVER;
        }
        if inc >= div {
            return from;
        }
        let cb = self.credit_before(from);
        if cb + inc >= div {
            return from;
        }
        let k = (div - inc - cb).div_ceil(inc);
        from.saturating_add(u64::try_from(k).unwrap_or(u64::MAX))
    }

    fn blocked_steps(&self, now: u64) -> u64 {
        self.blocked_total + self.blocked_since.map_or(0, |s| now - s)
    }
}

/// A network of segments with queues. See the crate docs for the rules.
#[derive(Clone, Debug, Default)]
pub struct Network {
    segs: Vec<Option<Segment>>,
    index: BTreeMap<ItemId, u32>,
    items: Vec<ItemRec>,
    free_handles: Vec<u32>,
    now: u64,
    accepted: u64,
    taken: u64,
    returned: u64,
    connections: u64,
    count: u32,
    work: u64,
    heap: BinaryHeap<Reverse<(u64, u32)>>,
    /// Segments due in step `due_step`, as a bit set; most segments are due
    /// in the next step, and a bit is cheaper than the heap.
    due: Vec<u64>,
    due_step: u64,
    due_count: u32,
    // Scratch of the running step.
    heap_due: Vec<u32>,
    active: Vec<u32>,
    live: Vec<u32>,
    next_live: Vec<u32>,
    round_targets: Vec<u32>,
    touched: Vec<u32>,
    grants: Vec<(u32, u32, u32)>,
    wake_buf: Vec<SegmentId>,
}

impl Network {
    /// An empty network at step 0.
    pub fn new() -> Self {
        Self::default()
    }

    /// Current step: the next [`Network::step`] computes this step.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Number of segments.
    pub fn segment_count(&self) -> u32 {
        self.count
    }

    /// Number of connections.
    pub fn connection_count(&self) -> u64 {
        self.connections
    }

    /// Items in the network.
    pub fn item_count(&self) -> u64 {
        self.index.len() as u64
    }

    /// Items ever accepted by [`Network::offer`].
    pub fn accepted(&self) -> u64 {
        self.accepted
    }

    /// Items ever removed by [`Network::take`].
    pub fn taken(&self) -> u64 {
        self.taken
    }

    /// Items ever returned by [`Network::remove_segment`].
    pub fn returned(&self) -> u64 {
        self.returned
    }

    /// Work counter: segments computed plus items moved, summed over all
    /// steps. Grows with the activity, not with the size of the network.
    pub fn work_units(&self) -> u64 {
        self.work
    }

    fn seg(&self, id: SegmentId) -> Result<&Segment, FlowError> {
        self.segs
            .get(id.0 as usize)
            .and_then(Option::as_ref)
            .ok_or(FlowError::UnknownSegment(id))
    }

    fn seg_mut(&mut self, id: SegmentId) -> Result<&mut Segment, FlowError> {
        self.segs
            .get_mut(id.0 as usize)
            .and_then(Option::as_mut)
            .ok_or(FlowError::UnknownSegment(id))
    }

    #[inline]
    fn s(&self, i: u32) -> &Segment {
        self.segs[i as usize].as_ref().expect("live segment")
    }

    #[inline]
    fn sm(&mut self, i: u32) -> &mut Segment {
        self.segs[i as usize].as_mut().expect("live segment")
    }

    /// Adds a segment with the caller's id. Nothing changes on error.
    pub fn add_segment(&mut self, id: SegmentId, params: SegmentParams) -> Result<(), FlowError> {
        if params.capacity == 0 {
            return Err(FlowError::ZeroCapacity);
        }
        if params.travel_steps == 0 {
            return Err(FlowError::ZeroTravel);
        }
        if params.rate_den == 0 {
            return Err(FlowError::ZeroRateDenominator);
        }
        let i = id.0 as usize;
        if self.segs.get(i).is_some_and(Option::is_some) {
            return Err(FlowError::DuplicateSegment(id));
        }
        if self.segs.len() <= i {
            self.segs.resize_with(i + 1, || None);
            self.due.resize(self.segs.len().div_ceil(64), 0);
        }
        let mut seg = Segment::new(params);
        seg.credit_step = self.now;
        self.segs[i] = Some(seg);
        self.count += 1;
        Ok(())
    }

    /// Appends `to` to the exits of `from`. The order of exits is the order
    /// of these calls.
    pub fn connect(&mut self, from: SegmentId, to: SegmentId) -> Result<(), FlowError> {
        self.seg(to)?;
        let seg = self.seg_mut(from)?;
        if seg.exits.contains(&to) {
            return Err(FlowError::DuplicateConnection { from, to });
        }
        seg.exits.push(to);
        self.sm(to.0).feeders += 1;
        self.connections += 1;
        let now = self.now;
        self.schedule_if_busy(from.0, now);
        Ok(())
    }

    /// Exits of a segment in order.
    pub fn exits(&self, id: SegmentId) -> Result<&[SegmentId], FlowError> {
        Ok(&self.seg(id)?.exits)
    }

    /// True for a segment without exits.
    pub fn is_end(&self, id: SegmentId) -> Result<bool, FlowError> {
        Ok(self.seg(id)?.exits.is_empty())
    }

    /// Removes a segment while the network runs. Its items are appended to
    /// `out` in queue order (front first) and leave the network; every
    /// connection to and from it goes.
    pub fn remove_segment(&mut self, id: SegmentId, out: &mut Vec<ItemId>) -> Result<(), FlowError> {
        self.seg(id)?;
        let seg = self.segs[id.0 as usize].take().expect("checked");
        self.count -= 1;
        self.connections -= seg.exits.len() as u64;
        for e in &seg.exits {
            if let Some(Some(t)) = self.segs.get_mut(e.0 as usize) {
                t.feeders -= 1;
            }
        }
        for &h in &seg.queue {
            let id = self.items[h as usize].id;
            self.index.remove(&id);
            self.free_handles.push(h);
            out.push(id);
        }
        self.returned += seg.queue.len() as u64;
        let now = self.now;
        let mut feeders = Vec::new();
        for (i, other) in self.segs.iter_mut().enumerate() {
            if let Some(o) = other
                && let Some(p) = o.exits.iter().position(|&e| e == id)
            {
                o.exits.remove(p);
                feeders.push(i as u32);
            }
        }
        self.connections -= feeders.len() as u64;
        for f in feeders {
            self.schedule_if_busy(f, now);
        }
        for w in seg.waiters {
            if self.segs.get(w.0 as usize).is_some_and(Option::is_some) {
                self.schedule(w.0, now);
            }
        }
        Ok(())
    }

    /// Puts an item on a segment (R3). Refused when the segment is full or
    /// the item is in the network already; nothing changes then.
    pub fn offer(&mut self, id: SegmentId, item: ItemId) -> Result<(), FlowError> {
        let seg = self.seg(id)?;
        if seg.queue.len() >= seg.params.capacity as usize {
            return Err(FlowError::Full(id));
        }
        if self.index.contains_key(&item) {
            return Err(FlowError::DuplicateItem(item));
        }
        let now = self.now;
        let rec = ItemRec { id: item, entered: now, seg: id.0 };
        let h = match self.free_handles.pop() {
            Some(h) => {
                self.items[h as usize] = rec;
                h
            }
            None => {
                self.items.push(rec);
                (self.items.len() - 1) as u32
            }
        };
        self.index.insert(item, h);
        let seg = self.sm(id.0);
        let was_empty = seg.queue.is_empty();
        seg.queue.push_back(h);
        let ripe = now.saturating_add(u64::from(seg.params.travel_steps));
        self.accepted += 1;
        if was_empty {
            self.schedule(id.0, ripe);
        }
        Ok(())
    }

    /// Takes up to `max` ripe items from the front of a segment (R9) and
    /// appends them to `out`. Returns how many were taken. The places are
    /// free for the next step.
    pub fn take(&mut self, id: SegmentId, max: usize, out: &mut Vec<ItemId>) -> Result<usize, FlowError> {
        let now = self.now;
        self.seg(id)?;
        let seg = self.segs[id.0 as usize].as_mut().expect("checked");
        let mut n = 0;
        while n < max {
            match seg.queue.front() {
                Some(&h) if ripe(&self.items, h, seg.params.travel_steps) <= now => {
                    let item = self.items[h as usize].id;
                    out.push(item);
                    seg.queue.pop_front();
                    self.index.remove(&item);
                    self.free_handles.push(h);
                    n += 1;
                }
                _ => break,
            }
        }
        if n > 0 {
            self.taken += n as u64;
            self.wake_waiters(id.0, now);
            self.schedule_if_busy(id.0, now);
        }
        Ok(n)
    }

    /// Sets the staff present at a segment; takes effect from the next step.
    pub fn set_staff(&mut self, id: SegmentId, staff: u32) -> Result<(), FlowError> {
        let now = self.now;
        let seg = self.seg_mut(id)?;
        seg.credit = u64::try_from(seg.credit_before(now)).expect("credit below divisor");
        seg.credit_step = now;
        seg.staff = staff;
        self.schedule_if_busy(id.0, now);
        Ok(())
    }

    /// Computes the segment again in the next step, for example after the
    /// caller's router changed its mind about a waiting item.
    pub fn wake(&mut self, id: SegmentId) -> Result<(), FlowError> {
        self.seg(id)?;
        let now = self.now;
        self.schedule(id.0, now);
        Ok(())
    }

    /// Schedules a segment that holds items; an empty segment has nothing
    /// to compute and is woken by its next item.
    fn schedule_if_busy(&mut self, i: u32, t: u64) {
        if !self.s(i).queue.is_empty() {
            self.schedule(i, t);
        }
    }

    #[inline]
    fn schedule(&mut self, i: u32, t: u64) {
        let seg = self.sm(i);
        if t < seg.wake_at {
            seg.wake_at = t;
            if t == self.due_step {
                self.due[(i / 64) as usize] |= 1 << (i % 64);
                self.due_count += 1;
            } else {
                self.heap.push(Reverse((t, i)));
            }
        }
    }

    /// Wakes the feeders waiting for a place in `i` at step `t`.
    fn wake_waiters(&mut self, i: u32, t: u64) {
        let mut buf = std::mem::take(&mut self.wake_buf);
        std::mem::swap(&mut buf, &mut self.sm(i).waiters);
        let me = SegmentId(i);
        for &w in &buf {
            if let Some(Some(ws)) = self.segs.get_mut(w.0 as usize)
                && ws.listed_on == Some(me)
            {
                ws.listed_on = None;
                self.schedule(w.0, t);
            }
        }
        buf.clear();
        self.wake_buf = buf;
    }

    /// Computes step `now` and increments `now` (R2). Every change of segment
    /// is appended to `moves`. Returns the number of moves.
    ///
    /// On [`FlowError::InvalidExit`] the step is still completed: the item
    /// stays where it is and is tried again in the next step.
    pub fn step<R: Router>(&mut self, router: &mut R, moves: &mut Vec<Move>) -> Result<u32, FlowError> {
        self.run(1, router, moves).map(|n| n as u32)
    }

    /// Computes `n` steps (R2). Stops after a step that reported an error.
    /// Returns the number of moves.
    pub fn advance<R: Router>(&mut self, n: u64, router: &mut R, moves: &mut Vec<Move>) -> Result<u64, FlowError> {
        self.run(n, router, moves)
    }

    fn run<R: Router>(&mut self, n: u64, router: &mut R, moves: &mut Vec<Move>) -> Result<u64, FlowError> {
        let end = self.now.saturating_add(n);
        let mut total = 0;
        while self.now < end {
            // Skip steps in which no segment can act (R10).
            let mut next = self.heap.peek().map_or(NEVER, |r| r.0.0);
            if self.due_count > 0 {
                next = next.min(self.due_step);
            }
            if next > self.now {
                self.now = next.min(end);
                continue;
            }
            let (moved, err) = self.compute_step(router, moves);
            total += u64::from(moved);
            self.now += 1;
            if let Some(e) = err {
                return Err(e);
            }
        }
        Ok(total)
    }

    fn compute_step<R: Router>(&mut self, router: &mut R, moves: &mut Vec<Move>) -> (u32, Option<FlowError>) {
        let now = self.now;
        let mut error = None;

        // Segments due in this step, ascending by id: heap entries and the
        // bit set merged, stale and double entries dropped.
        self.heap_due.clear();
        while let Some(&Reverse((t, i))) = self.heap.peek() {
            if t > now {
                break;
            }
            self.heap.pop();
            self.heap_due.push(i);
        }
        self.active.clear();
        let mut hk = 0;
        if self.due_step == now && self.due_count > 0 {
            for w in 0..self.due.len() {
                let mut bits = std::mem::take(&mut self.due[w]);
                while bits != 0 {
                    let i = (w * 64) as u32 + bits.trailing_zeros();
                    bits &= bits - 1;
                    while hk < self.heap_due.len() && self.heap_due[hk] < i {
                        self.active.push(self.heap_due[hk]);
                        hk += 1;
                    }
                    self.active.push(i);
                }
            }
        }
        self.active.extend_from_slice(&self.heap_due[hk..]);
        self.due_count = 0;
        self.due_step = now + 1;
        let mut kept = 0;
        for k in 0..self.active.len() {
            let i = self.active[k];
            if let Some(Some(seg)) = self.segs.get_mut(i as usize)
                && seg.wake_at == now
            {
                seg.wake_at = NEVER;
                self.active[kept] = i;
                kept += 1;
            }
        }
        self.active.truncate(kept);
        self.work += self.active.len() as u64;

        // Who may hand on items in this step.
        self.live.clear();
        for k in 0..self.active.len() {
            let i = self.active[k];
            let seg = self.segs[i as usize].as_mut().expect("live segment");
            seg.outcome = Outcome::Free;
            seg.cursor = 0;
            if seg.exits.is_empty() {
                continue;
            }
            let Some(&front) = seg.queue.front() else { continue };
            if ripe(&self.items, front, seg.params.travel_steps) > now {
                continue;
            }
            let budget = seg.allowed(now);
            if budget == 0 {
                continue;
            }
            seg.budget = budget;
            self.live.push(i);
        }

        // Rounds: each live segment requests one place for its next item;
        // every target hands out its free places round robin (R6, R8).
        self.grants.clear();
        self.touched.clear();
        while !self.live.is_empty() {
            self.round_targets.clear();
            for k in 0..self.live.len() {
                let i = self.live[k];
                let seg = self.segs[i as usize].as_ref().expect("live segment");
                let c = seg.cursor as usize;
                let h = match seg.queue.get(c) {
                    Some(&h) if (c as u64) < seg.budget && ripe(&self.items, h, seg.params.travel_steps) <= now => h,
                    _ => continue,
                };
                let target = if seg.exits.len() == 1 {
                    seg.exits[0]
                } else {
                    let item = self.items[h as usize].id;
                    let exit = router.route(SegmentId(i), item, &seg.exits);
                    if !seg.exits.contains(&exit) {
                        error.get_or_insert(FlowError::InvalidExit { segment: SegmentId(i), item, exit });
                        self.sm(i).outcome = Outcome::Error;
                        continue;
                    }
                    exit
                };
                let only_feeder = seg.exits.len() == 1 && target.0 != i;
                let travel = seg.params.travel_steps;
                let remaining = (seg.budget - c as u64).min((seg.queue.len() - c) as u64);
                let t = self.segs[target.0 as usize].as_mut().expect("live segment");
                if !t.touched {
                    t.touched = true;
                    t.start_len = t.queue.len() as u32;
                    t.free = t.params.capacity.saturating_sub(t.start_len);
                    self.touched.push(target.0);
                }
                if only_feeder && t.feeders == 1 {
                    // Nobody else can ask for this target in this step, so
                    // handing out all places at once equals going round by
                    // round (R8).
                    let (s, t) = pair(&mut self.segs, i, target.0);
                    let limit = remaining.min(u64::from(t.free) + 1) as usize;
                    let mut ready = 0;
                    while ready < limit && ripe(&self.items, s.queue[c + ready], travel) <= now {
                        ready += 1;
                    }
                    let granted = ready.min(t.free as usize);
                    for k in 0..granted {
                        self.grants.push((i, s.queue[c + k], target.0));
                    }
                    s.cursor += granted as u32;
                    t.free -= granted as u32;
                    if granted > 0 {
                        t.rr_last = Some(SegmentId(i));
                    }
                    if granted < ready {
                        s.outcome = Outcome::Blocked(target.0);
                    }
                    continue;
                }
                if t.inbox.is_empty() {
                    self.round_targets.push(target.0);
                }
                t.inbox.push(i);
            }
            for k in 0..self.round_targets.len() {
                let ti = self.round_targets[k];
                let mut inbox = std::mem::take(&mut self.sm(ti).inbox);
                let split = match self.s(ti).rr_last {
                    Some(p) => inbox.partition_point(|&x| x <= p.0),
                    None => 0,
                };
                for j in (split..inbox.len()).chain(0..split) {
                    let src = inbox[j];
                    let t = self.sm(ti);
                    if t.free > 0 {
                        t.free -= 1;
                        t.rr_last = Some(SegmentId(src));
                        let s = self.sm(src);
                        let h = s.queue[s.cursor as usize];
                        s.cursor += 1;
                        s.granted = true;
                        self.grants.push((src, h, ti));
                    } else {
                        self.sm(src).outcome = Outcome::Blocked(ti);
                    }
                }
                inbox.clear();
                self.sm(ti).inbox = inbox;
            }
            // Segments served in this round go on, in id order.
            self.next_live.clear();
            for k in 0..self.live.len() {
                let i = self.live[k];
                let s = self.sm(i);
                if s.granted {
                    s.granted = false;
                    self.next_live.push(i);
                }
            }
            std::mem::swap(&mut self.live, &mut self.next_live);
        }

        // Apply the moves in grant order.
        let moved = self.grants.len() as u32;
        self.work += u64::from(moved);
        for k in 0..self.grants.len() {
            let (src, h, dst) = self.grants[k];
            let popped = self.sm(src).queue.pop_front();
            debug_assert_eq!(popped, Some(h));
            self.sm(dst).queue.push_back(h);
            let rec = &mut self.items[h as usize];
            rec.entered = now;
            rec.seg = dst;
            moves.push(Move { item: rec.id, from: SegmentId(src), to: SegmentId(dst), step: now });
        }

        // Targets that were empty start counting their front item.
        for k in 0..self.touched.len() {
            let ti = self.touched[k];
            let t = self.sm(ti);
            t.touched = false;
            let wake = (t.start_len == 0 && !t.exits.is_empty())
                .then(|| now.saturating_add(u64::from(t.params.travel_steps)));
            if let Some(w) = wake {
                self.schedule(ti, w);
            }
        }

        // First pass: register blocked segments with their targets, so that
        // a target freeing a place in this same step wakes them.
        for k in 0..self.active.len() {
            let i = self.active[k];
            let seg = self.sm(i);
            match seg.outcome {
                Outcome::Blocked(ti) => {
                    let target = SegmentId(ti);
                    seg.blocked_since.get_or_insert(now);
                    seg.blocked_on = Some(target);
                    if seg.listed_on != Some(target) {
                        seg.listed_on = Some(target);
                        self.sm(ti).waiters.push(SegmentId(i));
                    }
                }
                _ => {
                    if let Some(since) = seg.blocked_since.take() {
                        seg.blocked_total += now - since;
                    }
                    seg.blocked_on = None;
                    seg.listed_on = None;
                }
            }
        }

        // Second pass: counters, waking feeders, next step of each segment.
        for k in 0..self.active.len() {
            let i = self.active[k];
            let seg = self.segs[i as usize].as_mut().expect("live segment");
            let n = seg.cursor;
            seg.cursor = 0;
            if n > 0 {
                seg.passed += u64::from(n);
                seg.last_move_step = now;
                seg.last_moved = n;
            }
            let next = match seg.outcome {
                Outcome::Blocked(_) => NEVER,
                Outcome::Error => now + 1,
                Outcome::Free => match seg.queue.front() {
                    Some(&front) if !seg.exits.is_empty() => {
                        let at = ripe(&self.items, front, seg.params.travel_steps).max(now + 1);
                        seg.next_allowed(at)
                    }
                    _ => NEVER,
                },
            };
            seg.outcome = Outcome::Free;
            if n > 0 {
                self.wake_waiters(i, now + 1);
            }
            if next != NEVER {
                self.schedule(i, next);
            }
        }
        (moved, error)
    }

    /// Figures of a segment.
    pub fn stats(&self, id: SegmentId) -> Result<SegmentStats, FlowError> {
        let seg = self.seg(id)?;
        let (inc, div) = seg.rate();
        let moved = if seg.last_move_step.wrapping_add(1) == self.now {
            u128::from(seg.last_moved)
        } else {
            0
        };
        let util = (moved * 1000 * div).checked_div(inc).unwrap_or(0).min(1000);
        Ok(SegmentStats {
            items: seg.queue.len() as u32,
            capacity: seg.params.capacity,
            passed: seg.passed,
            blocked_steps: seg.blocked_steps(self.now),
            utilization_permille: util as u32,
            staff: seg.staff,
            staff_required: seg.params.staff_required,
        })
    }

    /// Items of a segment, front first.
    pub fn items_in(&self, id: SegmentId) -> Result<impl Iterator<Item = ItemId> + '_, FlowError> {
        Ok(self.seg(id)?.queue.iter().map(|&h| self.items[h as usize].id))
    }

    /// Where an item is, or `None` when it is not in the network.
    pub fn locate(&self, item: ItemId) -> Option<Location> {
        let h = *self.index.get(&item)?;
        let rec = self.items[h as usize];
        let seg = self.seg(SegmentId(rec.seg)).ok()?;
        let place = seg.queue.iter().position(|&x| x == h)?;
        Some(Location { segment: SegmentId(rec.seg), entered: rec.entered, place: place as u32 })
    }

    /// The full segment this segment waits for, if it is backed up.
    pub fn blocked_by(&self, id: SegmentId) -> Result<Option<SegmentId>, FlowError> {
        Ok(self.seg(id)?.blocked_on)
    }

    /// Checks the invariants: the item count is kept, every item is in
    /// exactly one segment, no segment holds more than its capacity.
    pub fn check(&self) -> Result<(), FlowError> {
        let mut held = 0u64;
        for (i, seg) in self.segs.iter().enumerate() {
            let Some(seg) = seg else { continue };
            let id = SegmentId(i as u32);
            if seg.queue.len() > seg.params.capacity as usize {
                return Err(FlowError::Inconsistent(Breach::OverCapacity(id)));
            }
            for &h in &seg.queue {
                let rec = self.items.get(h as usize).ok_or(FlowError::Inconsistent(Breach::IndexMismatch))?;
                if rec.seg != id.0 || self.index.get(&rec.id) != Some(&h) {
                    return Err(FlowError::Inconsistent(Breach::ItemMisplaced(rec.id)));
                }
            }
            held += seg.queue.len() as u64;
        }
        if held != self.index.len() as u64 {
            return Err(FlowError::Inconsistent(Breach::IndexMismatch));
        }
        if self.accepted != held + self.taken + self.returned {
            return Err(FlowError::Inconsistent(Breach::CountMismatch));
        }
        Ok(())
    }

    /// Hash of the whole state: segments, queues in order, entry steps,
    /// credit, staff, merge pointers, counters and `now`. Equal states give
    /// equal hashes, however they were computed.
    pub fn hash(&self) -> u64 {
        let mut h = 0x0F10_u64;
        let mut feed = |v: u64| h = det::mix(h ^ v).wrapping_add(0x9E37_79B9_7F4A_7C15);
        feed(self.now);
        feed(self.accepted);
        feed(self.taken);
        feed(self.returned);
        for (i, seg) in self.segs.iter().enumerate() {
            let Some(seg) = seg else { continue };
            let p = &seg.params;
            feed(i as u64);
            for v in [p.capacity, p.travel_steps, p.rate_num, p.rate_den, p.staff_required, seg.staff] {
                feed(u64::from(v));
            }
            feed(seg.exits.len() as u64);
            for e in &seg.exits {
                feed(u64::from(e.0));
            }
            feed(seg.queue.len() as u64);
            for &h in &seg.queue {
                let rec = &self.items[h as usize];
                feed(rec.id.0);
                feed(rec.entered);
            }
            feed(seg.credit_before(self.now) as u64);
            feed(seg.rr_last.map_or(0, |r| u64::from(r.0) + 1));
            feed(seg.passed);
            feed(seg.blocked_steps(self.now));
            feed(seg.blocked_on.map_or(0, |r| u64::from(r.0) + 1));
        }
        h
    }

    /// Releases spare capacity of the segment table and item buffers, for
    /// example after building a large network.
    pub fn shrink_to_fit(&mut self) {
        self.segs.shrink_to_fit();
        self.due.shrink_to_fit();
        for seg in self.segs.iter_mut().flatten() {
            seg.exits.shrink_to_fit();
        }
    }

    /// Memory held by the network in bytes (estimate from the allocated
    /// capacities; the item index counts 24 bytes per item).
    pub fn memory_bytes(&self) -> u64 {
        use std::mem::size_of;
        let mut b = size_of::<Self>() + self.segs.capacity() * size_of::<Option<Segment>>();
        for seg in self.segs.iter().flatten() {
            b += seg.exits.capacity() * size_of::<SegmentId>()
                + seg.queue.capacity() * size_of::<u32>()
                + seg.waiters.capacity() * size_of::<SegmentId>()
                + seg.inbox.capacity() * size_of::<u32>();
        }
        b += self.index.len() * 24;
        b += self.items.capacity() * size_of::<ItemRec>() + self.free_handles.capacity() * size_of::<u32>();
        b += self.heap.capacity() * size_of::<Reverse<(u64, u32)>>();
        b += (self.active.capacity()
            + self.live.capacity()
            + self.next_live.capacity()
            + self.round_targets.capacity()
            + self.touched.capacity())
            * size_of::<u32>();
        b += self.grants.capacity() * size_of::<(u32, u32, u32)>();
        b += self.wake_buf.capacity() * size_of::<SegmentId>();
        b += self.due.capacity() * size_of::<u64>() + self.heap_due.capacity() * size_of::<u32>();
        b as u64
    }

    fn from_data(d: NetworkData) -> Self {
        let mut net = Network {
            segs: d.segments,
            items: d.items,
            free_handles: d.free_handles,
            now: d.now,
            accepted: d.accepted,
            taken: d.taken,
            returned: d.returned,
            work: d.work_units,
            ..Network::default()
        };
        let exits: Vec<SegmentId> = net.segs.iter().flatten().flat_map(|s| s.exits.iter().copied()).collect();
        for e in exits {
            if let Some(Some(t)) = net.segs.get_mut(e.0 as usize) {
                t.feeders += 1;
            }
        }
        net.due = vec![0; net.segs.len().div_ceil(64)];
        for (i, seg) in net.segs.iter().enumerate() {
            let Some(seg) = seg else { continue };
            net.count += 1;
            net.connections += seg.exits.len() as u64;
            for &h in &seg.queue {
                if let Some(rec) = net.items.get(h as usize) {
                    net.index.insert(rec.id, h);
                }
            }
            if seg.wake_at != NEVER {
                net.heap.push(Reverse((seg.wake_at, i as u32)));
            }
        }
        net
    }
}

#[derive(Serialize)]
#[serde(rename = "Network")]
struct NetworkRef<'a> {
    segments: &'a [Option<Segment>],
    items: &'a [ItemRec],
    free_handles: &'a [u32],
    now: u64,
    accepted: u64,
    taken: u64,
    returned: u64,
    work_units: u64,
}

#[derive(Deserialize)]
#[serde(rename = "Network")]
struct NetworkData {
    segments: Vec<Option<Segment>>,
    items: Vec<ItemRec>,
    free_handles: Vec<u32>,
    now: u64,
    accepted: u64,
    taken: u64,
    returned: u64,
    work_units: u64,
}

impl Serialize for Network {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        NetworkRef {
            segments: &self.segs,
            items: &self.items,
            free_handles: &self.free_handles,
            now: self.now,
            accepted: self.accepted,
            taken: self.taken,
            returned: self.returned,
            work_units: self.work,
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Network {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        NetworkData::deserialize(d).map(Network::from_data)
    }
}
