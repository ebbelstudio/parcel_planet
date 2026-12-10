//! Periodic timetables and routing tables on a network of nodes and directed
//! links.
//!
//! A [`Network`] holds nodes (with a transfer time that applies after an
//! arrival), directed links (with a mode, a travel duration, a cutoff before
//! each departure, a cost and a list of departures inside one period) and the
//! caller's data on top: classes that may use certain modes, presets that
//! restrict a node pair to certain modes, and destination keys that point to
//! nodes.
//!
//! All times are whole units of the caller's choice in absolute time. The
//! period (one day, one week …) is a parameter; the crate has no clock, no
//! calendar and no time zone. A departure at offset `d` runs at `k * period +
//! d` for every `k >= 0`.
//!
//! Rules of a journey:
//!
//! - A link departing at `D` can be boarded by whoever is ready at or before
//!   `D - cutoff`.
//! - At the start node one is ready at the start time. After arriving at a
//!   node by link one is ready after that node's transfer time. At the
//!   destination the arrival counts, without transfer time.
//! - Ranking ([`Objective`]): earliest arrival, then fewer links, then the
//!   smaller id of the first link, then the earlier first departure; or for
//!   the cheapest route, the smaller total cost first and then the same order.
//!
//! The same ranking drives the direct search ([`Network::journey`]) and the
//! routing tables ([`Network::table`], [`Network::next_hop`]), so following
//! the tables hop by hop arrives exactly when the direct search says.
//!
//! Routing tables are computed per destination node as a profile over the
//! whole period and cached; every accepted change of the network drops the
//! cache, so an answer never mixes an old timetable with a new revision.

#![deny(clippy::float_arithmetic)]
#![warn(missing_docs)]

mod profile;
mod search;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, OnceLock};

pub use profile::Profile;

/// A point in time or a span of time in the caller's units.
pub type Time = u64;

/// Id of a node, chosen by the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct NodeId(pub u32);

/// Id of a link, chosen by the caller. Smaller ids win ties.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LinkId(pub u32);

/// A mode of transport, as a plain number of the caller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ModeId(pub u32);

/// A class of traffic that may use a set of modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ClassId(pub u32);

/// A destination key (for example a code of an area) that points to a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Key(pub u64);

/// What a route is ranked by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Objective {
    /// Earliest arrival first.
    Earliest,
    /// Smallest total cost first, then earliest arrival.
    Cheapest,
}

impl Objective {
    /// Both objectives in a fixed order.
    pub const ALL: [Objective; 2] = [Objective::Earliest, Objective::Cheapest];

    fn index(self) -> usize {
        match self {
            Objective::Earliest => 0,
            Objective::Cheapest => 1,
        }
    }
}

/// A rejected change or query. Every value carries ids and times, no text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    /// The period must be longer than zero.
    ZeroPeriod,
    /// No node with this id.
    UnknownNode(NodeId),
    /// No link with this id.
    UnknownLink(LinkId),
    /// No class with this id.
    UnknownClass(ClassId),
    /// No destination key with this value.
    UnknownKey(Key),
    /// A node with this id exists already.
    DuplicateNode(NodeId),
    /// A link with this id exists already.
    DuplicateLink(LinkId),
    /// A link must join two different nodes.
    SelfLoop(LinkId),
    /// A link must take time.
    ZeroDuration(LinkId),
    /// A link needs at least one departure.
    EmptySchedule(LinkId),
    /// A departure must lie inside the period.
    DepartureOutsidePeriod {
        /// The link.
        link: LinkId,
        /// The departure offset given.
        departure: Time,
    },
    /// A cutoff may not exceed the period.
    CutoffTooLong {
        /// The link.
        link: LinkId,
        /// The cutoff given.
        cutoff: Time,
    },
    /// The node still has links or destination keys.
    NodeInUse(NodeId),
    /// The result does not fit into [`Time`].
    TimeOverflow,
}

/// A node: a place where links start and end.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Node {
    /// The node's id.
    pub id: NodeId,
    /// Time from an arrival by link until one is ready for the next departure
    /// (planned handling time). Does not apply at the start of a journey.
    pub transfer: Time,
}

/// A directed link with a periodic timetable.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// The link's id.
    pub id: LinkId,
    /// Start node.
    pub from: NodeId,
    /// End node.
    pub to: NodeId,
    /// Mode of transport.
    pub mode: ModeId,
    /// Travel time from departure to arrival, may exceed the period.
    pub duration: Time,
    /// One must be ready this long before a departure to board it.
    pub cutoff: Time,
    /// Cost of one use, in the caller's units.
    pub cost: u64,
    /// Departure offsets inside the period. Order and repeats do not matter.
    pub departures: Vec<Time>,
}

/// An answer together with the network revision it was computed from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer<T> {
    /// [`Network::revision`] at the time of the answer.
    pub revision: u64,
    /// The answer.
    pub value: T,
}

/// One leg of a journey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leg {
    /// The link used.
    pub link: LinkId,
    /// Start node of the leg.
    pub from: NodeId,
    /// End node of the leg.
    pub to: NodeId,
    /// Absolute departure time.
    pub departure: Time,
    /// Absolute arrival time.
    pub arrival: Time,
}

/// A found journey.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Journey {
    /// The legs in order; empty when start and destination are the same node.
    pub legs: Vec<Leg>,
    /// Arrival at the destination (the start time when no leg is needed).
    pub arrival: Time,
    /// Sum of the costs of all legs.
    pub cost: u64,
}

/// Result of a direct search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A journey exists.
    Found(Journey),
    /// No journey exists, not even without presets.
    Unreachable,
    /// A journey would exist without presets; the preset on this node pair
    /// blocks the first leg that needs another mode.
    BlockedByPreset {
        /// Start of the blocked pair.
        from: NodeId,
        /// End of the blocked pair.
        to: NodeId,
    },
}

/// The next step towards a destination as a routing table gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hop {
    /// The next node.
    pub next_node: NodeId,
    /// The link to take.
    pub link: LinkId,
    /// Absolute departure time of that link.
    pub departure: Time,
    /// Latest time to be ready for that departure (`departure - cutoff`).
    pub cutoff: Time,
    /// Planned arrival at the destination.
    pub arrival: Time,
    /// Planned total cost to the destination.
    pub cost: u64,
    /// Number of links to the destination.
    pub links: u32,
}

/// One entry of a routing table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The destination is this node.
    Here,
    /// Take this hop.
    Next(Hop),
    /// The destination cannot be reached from this node.
    Unreachable,
}

/// One row of a routing table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    /// The destination key.
    pub key: Key,
    /// The node the key points to.
    pub target: NodeId,
    /// What to do next.
    pub step: Step,
}

/// A query for a direct search.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    /// Start node.
    pub from: NodeId,
    /// Destination node.
    pub to: NodeId,
    /// Time at which one is ready at the start node.
    pub start: Time,
    /// Class of the traffic.
    pub class: ClassId,
    /// Ranking.
    pub objective: Objective,
    /// Departures that cannot be used (for example full or cancelled), as
    /// link and absolute departure time. Does not change the network.
    pub blocked: Vec<(LinkId, Time)>,
}

/// Default limit of the profile cache.
pub const DEFAULT_CACHE_BYTES: usize = 64 << 20;

fn default_cache_limit() -> usize {
    DEFAULT_CACHE_BYTES
}

/// A network of nodes and links with periodic timetables. See the crate
/// documentation for the rules.
#[derive(Serialize, Deserialize)]
pub struct Network {
    period: Time,
    nodes: BTreeMap<NodeId, Node>,
    links: BTreeMap<LinkId, Link>,
    classes: BTreeMap<ClassId, BTreeSet<ModeId>>,
    presets: BTreeMap<(NodeId, NodeId), BTreeSet<ModeId>>,
    keys: BTreeMap<Key, NodeId>,
    revision: u64,
    #[serde(skip, default = "default_cache_limit")]
    cache_limit: usize,
    #[serde(skip)]
    compiled: OnceLock<Compiled>,
}

impl Clone for Network {
    fn clone(&self) -> Self {
        Network {
            period: self.period,
            nodes: self.nodes.clone(),
            links: self.links.clone(),
            classes: self.classes.clone(),
            presets: self.presets.clone(),
            keys: self.keys.clone(),
            revision: self.revision,
            cache_limit: self.cache_limit,
            compiled: OnceLock::new(),
        }
    }
}

impl std::fmt::Debug for Network {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Network")
            .field("period", &self.period)
            .field("nodes", &self.nodes.len())
            .field("links", &self.links.len())
            .field("revision", &self.revision)
            .finish()
    }
}

impl Network {
    /// An empty network whose timetables repeat every `period` units.
    pub fn new(period: Time) -> Result<Self, Error> {
        if period == 0 {
            return Err(Error::ZeroPeriod);
        }
        Ok(Network {
            period,
            nodes: BTreeMap::new(),
            links: BTreeMap::new(),
            classes: BTreeMap::new(),
            presets: BTreeMap::new(),
            keys: BTreeMap::new(),
            revision: 0,
            cache_limit: DEFAULT_CACHE_BYTES,
            compiled: OnceLock::new(),
        })
    }

    /// Length of the period.
    pub fn period(&self) -> Time {
        self.period
    }

    /// Number of accepted changes so far. Rejected changes leave it alone.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Sets the most memory the profile cache may hold before it is emptied.
    /// Changes speed only, never results.
    pub fn set_cache_limit(&mut self, bytes: usize) {
        self.cache_limit = bytes;
    }

    fn changed(&mut self) {
        self.revision += 1;
        self.compiled = OnceLock::new();
    }

    // ---- changes -------------------------------------------------------

    /// Adds a node.
    pub fn add_node(&mut self, id: NodeId, transfer: Time) -> Result<(), Error> {
        if self.nodes.contains_key(&id) {
            return Err(Error::DuplicateNode(id));
        }
        self.nodes.insert(id, Node { id, transfer });
        self.changed();
        Ok(())
    }

    /// Sets the transfer time of a node.
    pub fn set_transfer(&mut self, id: NodeId, transfer: Time) -> Result<(), Error> {
        let node = self.nodes.get_mut(&id).ok_or(Error::UnknownNode(id))?;
        node.transfer = transfer;
        self.changed();
        Ok(())
    }

    /// Removes a node that has no links and no destination keys.
    pub fn remove_node(&mut self, id: NodeId) -> Result<(), Error> {
        if !self.nodes.contains_key(&id) {
            return Err(Error::UnknownNode(id));
        }
        let used = self.links.values().any(|l| l.from == id || l.to == id)
            || self.keys.values().any(|&n| n == id);
        if used {
            return Err(Error::NodeInUse(id));
        }
        self.nodes.remove(&id);
        self.presets.retain(|&(a, b), _| a != id && b != id);
        self.changed();
        Ok(())
    }

    fn check_link(&self, link: &Link) -> Result<(), Error> {
        for n in [link.from, link.to] {
            if !self.nodes.contains_key(&n) {
                return Err(Error::UnknownNode(n));
            }
        }
        if link.from == link.to {
            return Err(Error::SelfLoop(link.id));
        }
        if link.duration == 0 {
            return Err(Error::ZeroDuration(link.id));
        }
        if link.departures.is_empty() {
            return Err(Error::EmptySchedule(link.id));
        }
        if let Some(&d) = link.departures.iter().find(|&&d| d >= self.period) {
            return Err(Error::DepartureOutsidePeriod {
                link: link.id,
                departure: d,
            });
        }
        if link.cutoff > self.period {
            return Err(Error::CutoffTooLong {
                link: link.id,
                cutoff: link.cutoff,
            });
        }
        Ok(())
    }

    fn normalized(mut link: Link) -> Link {
        link.departures.sort_unstable();
        link.departures.dedup();
        link
    }

    /// Adds a link.
    pub fn add_link(&mut self, link: Link) -> Result<(), Error> {
        if self.links.contains_key(&link.id) {
            return Err(Error::DuplicateLink(link.id));
        }
        self.check_link(&link)?;
        self.links.insert(link.id, Self::normalized(link));
        self.changed();
        Ok(())
    }

    /// Replaces an existing link with the same id (new timetable, cutoff,
    /// duration, cost, mode or ends).
    pub fn replace_link(&mut self, link: Link) -> Result<(), Error> {
        if !self.links.contains_key(&link.id) {
            return Err(Error::UnknownLink(link.id));
        }
        self.check_link(&link)?;
        self.links.insert(link.id, Self::normalized(link));
        self.changed();
        Ok(())
    }

    /// Removes a link.
    pub fn remove_link(&mut self, id: LinkId) -> Result<(), Error> {
        self.links.remove(&id).ok_or(Error::UnknownLink(id))?;
        self.changed();
        Ok(())
    }

    /// Defines a class or replaces the modes it may use.
    pub fn set_class(&mut self, id: ClassId, modes: impl IntoIterator<Item = ModeId>) {
        self.classes.insert(id, modes.into_iter().collect());
        self.changed();
    }

    /// Removes a class.
    pub fn remove_class(&mut self, id: ClassId) -> Result<(), Error> {
        self.classes.remove(&id).ok_or(Error::UnknownClass(id))?;
        self.changed();
        Ok(())
    }

    /// Restricts the links from `from` to `to` to the given modes, for every
    /// class and every journey that passes this pair.
    pub fn set_preset(
        &mut self,
        from: NodeId,
        to: NodeId,
        modes: impl IntoIterator<Item = ModeId>,
    ) -> Result<(), Error> {
        for n in [from, to] {
            if !self.nodes.contains_key(&n) {
                return Err(Error::UnknownNode(n));
            }
        }
        self.presets.insert((from, to), modes.into_iter().collect());
        self.changed();
        Ok(())
    }

    /// Removes the preset of a node pair. Returns whether there was one.
    pub fn clear_preset(&mut self, from: NodeId, to: NodeId) -> bool {
        let had = self.presets.remove(&(from, to)).is_some();
        if had {
            self.changed();
        }
        had
    }

    /// Points a destination key at a node (new key or moved key).
    pub fn set_key(&mut self, key: Key, node: NodeId) -> Result<(), Error> {
        if !self.nodes.contains_key(&node) {
            return Err(Error::UnknownNode(node));
        }
        self.keys.insert(key, node);
        self.changed();
        Ok(())
    }

    /// Removes a destination key.
    pub fn remove_key(&mut self, key: Key) -> Result<(), Error> {
        self.keys.remove(&key).ok_or(Error::UnknownKey(key))?;
        self.changed();
        Ok(())
    }

    // ---- reading -------------------------------------------------------

    /// All nodes, sorted by id.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.values()
    }

    /// All links, sorted by id. Departures are sorted and without repeats.
    pub fn links(&self) -> impl Iterator<Item = &Link> {
        self.links.values()
    }

    /// One link.
    pub fn link(&self, id: LinkId) -> Option<&Link> {
        self.links.get(&id)
    }

    /// All destination keys, sorted.
    pub fn keys(&self) -> impl Iterator<Item = (Key, NodeId)> + '_ {
        self.keys.iter().map(|(&k, &n)| (k, n))
    }

    /// All classes with their modes, sorted by id.
    pub fn classes(&self) -> impl Iterator<Item = (ClassId, &BTreeSet<ModeId>)> {
        self.classes.iter().map(|(&c, m)| (c, m))
    }

    /// The first departure of a link at or after `t`.
    pub fn next_departure(&self, link: LinkId, t: Time) -> Result<Time, Error> {
        let l = self.links.get(&link).ok_or(Error::UnknownLink(link))?;
        next_at_or_after(&l.departures, self.period, t).ok_or(Error::TimeOverflow)
    }

    /// The first departure of a link strictly after the departure `d` (for
    /// what a departure did not take along).
    pub fn next_departure_after(&self, link: LinkId, d: Time) -> Result<Time, Error> {
        let t = d.checked_add(1).ok_or(Error::TimeOverflow)?;
        self.next_departure(link, t)
    }

    // ---- queries -------------------------------------------------------

    fn compiled(&self) -> &Compiled {
        self.compiled.get_or_init(|| Compiled::build(self))
    }

    /// The best journey for a request (direct search).
    pub fn journey(&self, req: &Request) -> Result<Answer<Outcome>, Error> {
        let c = self.compiled();
        let from = c.node_index(req.from)?;
        let to = c.node_index(req.to)?;
        let class = c.class_index(req.class)?;
        let value = search::journey(self, c, from, to, class, req)?;
        Ok(Answer {
            revision: self.revision,
            value,
        })
    }

    /// The next step from `node` towards `key` for someone ready at `t`.
    pub fn next_hop(
        &self,
        node: NodeId,
        key: Key,
        t: Time,
        class: ClassId,
        objective: Objective,
    ) -> Result<Answer<Row>, Error> {
        let c = self.compiled();
        let u = c.node_index(node)?;
        let class = c.class_index(class)?;
        let target_id = *self.keys.get(&key).ok_or(Error::UnknownKey(key))?;
        let target = c.node_index(target_id)?;
        let step = self.step(c, u, target, t, class, objective)?;
        Ok(Answer {
            revision: self.revision,
            value: Row {
                key,
                target: target_id,
                step,
            },
        })
    }

    /// The routing table of `node` at time `t`: one row per destination key,
    /// sorted by key; unreachable keys stay in the table.
    pub fn table(
        &self,
        node: NodeId,
        t: Time,
        class: ClassId,
        objective: Objective,
    ) -> Result<Answer<Vec<Row>>, Error> {
        let c = self.compiled();
        let u = c.node_index(node)?;
        let class = c.class_index(class)?;
        let mut rows = Vec::with_capacity(self.keys.len());
        for (&key, &target_id) in &self.keys {
            let target = c.node_index(target_id)?;
            let step = self.step(c, u, target, t, class, objective)?;
            rows.push(Row {
                key,
                target: target_id,
                step,
            });
        }
        Ok(Answer {
            revision: self.revision,
            value: rows,
        })
    }

    fn step(
        &self,
        c: &Compiled,
        u: usize,
        target: usize,
        t: Time,
        class: usize,
        objective: Objective,
    ) -> Result<Step, Error> {
        if u == target {
            return Ok(Step::Here);
        }
        let p = c.profile(self, target, class, objective);
        match p.eval(u, t, self.period)? {
            None => Ok(Step::Unreachable),
            Some(e) => {
                let link = &c.links[e.link as usize];
                Ok(Step::Next(Hop {
                    next_node: c.node_ids[link.to as usize],
                    link: link.id,
                    departure: e.dep,
                    cutoff: e.dep - link.cutoff,
                    arrival: e.arr,
                    cost: e.cost,
                    links: e.hops,
                }))
            }
        }
    }

    /// Computes and caches the routing profiles of every key's node for one
    /// class and objective, spread over `threads` threads. Changes speed only.
    pub fn warm(&self, class: ClassId, objective: Objective, threads: usize) -> Result<(), Error> {
        let c = self.compiled();
        let class = c.class_index(class)?;
        let targets = c.key_targets(self)?;
        let threads = threads.max(1);
        std::thread::scope(|s| {
            for part in 0..threads {
                let targets = &targets;
                s.spawn(move || {
                    for &t in targets.iter().skip(part).step_by(threads) {
                        c.profile(self, t, class, objective);
                    }
                });
            }
        });
        Ok(())
    }

    /// A checksum over all routing tables (every class, both objectives,
    /// every key's node, every start node, the whole period). Equal networks
    /// give equal checksums, however they were built.
    pub fn tables_checksum(&self) -> u64 {
        let c = self.compiled();
        let mut h = det::hash::mix(self.period);
        for (&k, &n) in &self.keys {
            h = fold(h, k.0);
            h = fold(h, u64::from(n.0));
        }
        let Ok(targets) = c.key_targets(self) else {
            return h;
        };
        for class in 0..c.class_ids.len() {
            for obj in Objective::ALL {
                for &t in &targets {
                    let p = c.profile(self, t, class, obj);
                    h = fold(h, p.checksum());
                }
            }
        }
        h
    }

    /// Approximate memory held by the network, its compiled form and the
    /// profile cache, in bytes.
    pub fn memory_bytes(&self) -> usize {
        use std::mem::size_of;
        let mut b = size_of::<Self>();
        b += self.nodes.len() * (size_of::<Node>() + 16);
        for l in self.links.values() {
            b += size_of::<Link>() + 16 + l.departures.capacity() * size_of::<Time>();
        }
        b += self.keys.len() * 32 + self.presets.len() * 64 + self.classes.len() * 64;
        if let Some(c) = self.compiled.get() {
            b += c.memory_bytes();
        }
        b
    }

    /// Number of timetable entries evaluated while computing profiles since
    /// the last change. A measure of work that does not depend on the
    /// machine.
    pub fn work_done(&self) -> u64 {
        self.compiled
            .get()
            .map_or(0, |c| c.work.load(std::sync::atomic::Ordering::Relaxed))
    }
}

fn fold(h: u64, v: u64) -> u64 {
    det::hash::mix(h ^ det::hash::mix(v))
}

/// First departure at or after `t` for sorted offsets in a period.
fn next_at_or_after(deps: &[Time], period: Time, t: Time) -> Option<Time> {
    let q = t / period;
    let r = t % period;
    let i = deps.partition_point(|&d| d < r);
    if i < deps.len() {
        q.checked_mul(period)?.checked_add(deps[i])
    } else {
        q.checked_add(1)?
            .checked_mul(period)?
            .checked_add(*deps.first()?)
    }
}

/// A link in dense form.
pub(crate) struct CLink {
    pub id: LinkId,
    pub from: u32,
    pub to: u32,
    pub mode: ModeId,
    pub duration: Time,
    pub cutoff: Time,
    pub cost: u64,
    pub departures: Vec<Time>,
}

/// A boarding opportunity in the profile frame: ready by `deadline` (inside
/// `[0, period)`) to take `link` at `dep` (may be one period later than the
/// timetable offset when the cutoff reaches back over the period start).
#[derive(Clone, Copy)]
pub(crate) struct Slot {
    pub deadline: Time,
    pub dep: Time,
    pub link: u32,
}

/// Dense, sorted form of the network plus the profile cache.
pub(crate) struct Compiled {
    pub node_ids: Vec<NodeId>,
    pub transfer: Vec<Time>,
    pub links: Vec<CLink>,
    pub out: Vec<Vec<u32>>,
    pub inc: Vec<Vec<u32>>,
    pub class_ids: Vec<ClassId>,
    /// `[class][link]`: the class may use the link, presets included.
    pub allowed: Vec<Vec<bool>>,
    /// `[link]`: a preset forbids the link's mode on its node pair.
    pub preset_blocked: Vec<bool>,
    /// Boarding slots per class.
    pub slots: Vec<ClassSlots>,
    pub cache: Mutex<Cache>,
    pub work: std::sync::atomic::AtomicU64,
}

/// The boarding slots of one class, all nodes in one array.
pub(crate) struct ClassSlots {
    /// Slots of node `u` are `all[start[u]..start[u + 1]]`, sorted by
    /// deadline, link and departure.
    pub all: Vec<Slot>,
    pub start: Vec<u32>,
    /// `[link]`: positions of the link's slots in `all`.
    pub of_link: Vec<Vec<u32>>,
}

impl ClassSlots {
    pub fn range(&self, u: usize) -> std::ops::Range<usize> {
        self.start[u] as usize..self.start[u + 1] as usize
    }
}

#[derive(Default)]
pub(crate) struct Cache {
    pub map: BTreeMap<(u32, u32, u8), Arc<Profile>>,
    pub bytes: usize,
}

impl Compiled {
    fn build(net: &Network) -> Compiled {
        let node_ids: Vec<NodeId> = net.nodes.keys().copied().collect();
        let transfer: Vec<Time> = net.nodes.values().map(|n| n.transfer).collect();
        let index = |id: NodeId| node_ids.binary_search(&id).unwrap_or(0) as u32;
        let links: Vec<CLink> = net
            .links
            .values()
            .map(|l| CLink {
                id: l.id,
                from: index(l.from),
                to: index(l.to),
                mode: l.mode,
                duration: l.duration,
                cutoff: l.cutoff,
                cost: l.cost,
                departures: l.departures.clone(),
            })
            .collect();
        let n = node_ids.len();
        let mut out = vec![Vec::new(); n];
        let mut inc = vec![Vec::new(); n];
        for (i, l) in links.iter().enumerate() {
            out[l.from as usize].push(i as u32);
            inc[l.to as usize].push(i as u32);
        }
        let preset_blocked: Vec<bool> = links
            .iter()
            .map(|l| {
                net.presets
                    .get(&(node_ids[l.from as usize], node_ids[l.to as usize]))
                    .is_some_and(|m| !m.contains(&l.mode))
            })
            .collect();
        let class_ids: Vec<ClassId> = net.classes.keys().copied().collect();
        let allowed: Vec<Vec<bool>> = net
            .classes
            .values()
            .map(|modes| {
                links
                    .iter()
                    .zip(&preset_blocked)
                    .map(|(l, &b)| !b && modes.contains(&l.mode))
                    .collect()
            })
            .collect();
        let period = net.period;
        let mut slots = Vec::with_capacity(class_ids.len());
        for ok in &allowed {
            let mut per_node: Vec<Vec<Slot>> = vec![Vec::new(); n];
            for (i, l) in links.iter().enumerate() {
                if !ok[i] {
                    continue;
                }
                for &d in &l.departures {
                    // Cutoff <= period, so one period back is enough.
                    let (deadline, dep) = if d >= l.cutoff {
                        (d - l.cutoff, d)
                    } else {
                        (d + period - l.cutoff, d + period)
                    };
                    per_node[l.from as usize].push(Slot {
                        deadline,
                        dep,
                        link: i as u32,
                    });
                }
            }
            let mut all = Vec::new();
            let mut start = Vec::with_capacity(n + 1);
            for list in &mut per_node {
                list.sort_unstable_by_key(|s| (s.deadline, s.link, s.dep));
                start.push(all.len() as u32);
                all.extend_from_slice(list);
            }
            start.push(all.len() as u32);
            let mut of_link = vec![Vec::new(); links.len()];
            for (p, s) in all.iter().enumerate() {
                of_link[s.link as usize].push(p as u32);
            }
            slots.push(ClassSlots {
                all,
                start,
                of_link,
            });
        }
        Compiled {
            node_ids,
            transfer,
            links,
            out,
            inc,
            class_ids,
            allowed,
            preset_blocked,
            slots,
            cache: Mutex::new(Cache::default()),
            work: std::sync::atomic::AtomicU64::new(0),
        }
    }

    fn node_index(&self, id: NodeId) -> Result<usize, Error> {
        self.node_ids
            .binary_search(&id)
            .map_err(|_| Error::UnknownNode(id))
    }

    fn class_index(&self, id: ClassId) -> Result<usize, Error> {
        self.class_ids
            .binary_search(&id)
            .map_err(|_| Error::UnknownClass(id))
    }

    /// Distinct nodes that destination keys point to, sorted.
    fn key_targets(&self, net: &Network) -> Result<Vec<usize>, Error> {
        let mut t = net
            .keys
            .values()
            .map(|&n| self.node_index(n))
            .collect::<Result<Vec<_>, _>>()?;
        t.sort_unstable();
        t.dedup();
        Ok(t)
    }

    fn profile(&self, net: &Network, target: usize, class: usize, obj: Objective) -> Arc<Profile> {
        let key = (target as u32, class as u32, obj.index() as u8);
        {
            let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(p) = cache.map.get(&key) {
                return Arc::clone(p);
            }
        }
        let p = Arc::new(profile::compute(self, net.period, target, class, obj));
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let size = p.memory_bytes();
        if cache.bytes + size > net.cache_limit {
            cache.map.clear();
            cache.bytes = 0;
        }
        if cache.map.insert(key, Arc::clone(&p)).is_none() {
            cache.bytes += size;
        }
        p
    }

    fn memory_bytes(&self) -> usize {
        use std::mem::size_of;
        let mut b = self.node_ids.len() * (size_of::<NodeId>() + size_of::<Time>() + 48);
        for l in &self.links {
            b += size_of::<CLink>() + l.departures.len() * size_of::<Time>() + 8;
        }
        for s in &self.slots {
            b += s.all.len() * (size_of::<Slot>() + 4) + s.start.len() * 4;
            b += s.of_link.len() * 24 + self.links.len();
        }
        let cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        b + cache.bytes
    }
}
