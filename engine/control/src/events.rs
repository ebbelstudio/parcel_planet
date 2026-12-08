//! Event subscriptions for `events.subscribe`, `events.poll` and `events.unsubscribe`.
//!
//! The host publishes the events of every tick. Each subscription has its own bounded queue,
//! so a slow reader never blocks the game; overflow is counted in `missed`. With no
//! subscribers [`EventFeed::wants`] is false and the host can skip serializing events.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::rpc::RpcError;

/// Events kept per subscription before the oldest are dropped.
pub const DEFAULT_QUEUE_CAPACITY: usize = 100_000;
const DEFAULT_POLL_LIMIT: usize = 1_000;

/// One event as delivered to subscribers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeedEvent {
    /// Running number across all events published since start.
    pub seq: u64,
    pub tick: u64,
    /// Event name in past tense, e.g. `parcel.delivered`.
    pub name: String,
    pub data: Arc<Value>,
}

/// Name filter: `*` (all), `parcel.*` (prefix up to a dot) or an exact name.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Pattern {
    All,
    Prefix(String),
    Exact(String),
}

impl Pattern {
    fn parse(text: &str) -> Result<Self, RpcError> {
        match text {
            "" => Err(RpcError::invalid_params("empty event pattern")),
            "*" => Ok(Pattern::All),
            _ => match text.strip_suffix(".*") {
                Some(prefix) if !prefix.is_empty() && !prefix.contains('*') => {
                    Ok(Pattern::Prefix(format!("{prefix}.")))
                }
                _ if text.contains('*') => Err(RpcError::invalid_params(format!(
                    "bad event pattern {text}"
                ))),
                _ => Ok(Pattern::Exact(text.to_owned())),
            },
        }
    }

    fn matches(&self, name: &str) -> bool {
        match self {
            Pattern::All => true,
            Pattern::Prefix(prefix) => name.starts_with(prefix.as_str()),
            Pattern::Exact(exact) => name == exact,
        }
    }
}

struct Subscription {
    patterns: Vec<Pattern>,
    firm: Option<u64>,
    queue: VecDeque<FeedEvent>,
    missed: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SubscribeParams {
    /// Patterns like `parcel.*`, `vehicle.arrived` or `*`. Empty means all.
    pub events: Vec<String>,
    /// Only events that concern this firm (events carrying `firm` in their data).
    pub firm: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Subscribed {
    pub subscription: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PollParams {
    pub subscription: u64,
    /// Maximum number of events, default 1,000.
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PollResult {
    pub events: Vec<FeedEvent>,
    /// Events dropped since the last poll because the queue was full.
    pub missed: u64,
    /// Events still waiting after this poll.
    pub pending: usize,
}

/// All subscriptions of one program.
pub struct EventFeed {
    subscriptions: BTreeMap<u64, Subscription>,
    next_id: u64,
    next_seq: u64,
    capacity: usize,
}

impl Default for EventFeed {
    fn default() -> Self {
        Self::new(DEFAULT_QUEUE_CAPACITY)
    }
}

impl EventFeed {
    pub fn new(capacity: usize) -> Self {
        Self {
            subscriptions: BTreeMap::new(),
            next_id: 1,
            next_seq: 1,
            capacity: capacity.max(1),
        }
    }

    pub fn subscribe(&mut self, params: SubscribeParams) -> Result<Subscribed, RpcError> {
        let patterns = if params.events.is_empty() {
            vec![Pattern::All]
        } else {
            params
                .events
                .iter()
                .map(|p| Pattern::parse(p))
                .collect::<Result<_, _>>()?
        };
        let id = self.next_id;
        self.next_id += 1;
        self.subscriptions.insert(
            id,
            Subscription {
                patterns,
                firm: params.firm,
                queue: VecDeque::new(),
                missed: 0,
            },
        );
        Ok(Subscribed { subscription: id })
    }

    pub fn unsubscribe(&mut self, id: u64) -> Result<(), RpcError> {
        self.subscriptions
            .remove(&id)
            .map(|_| ())
            .ok_or_else(|| unknown(id))
    }

    pub fn poll(&mut self, params: PollParams) -> Result<PollResult, RpcError> {
        let sub = self
            .subscriptions
            .get_mut(&params.subscription)
            .ok_or_else(|| unknown(params.subscription))?;
        let take = params
            .limit
            .unwrap_or(DEFAULT_POLL_LIMIT)
            .min(sub.queue.len());
        let events = sub.queue.drain(..take).collect();
        Ok(PollResult {
            events,
            missed: std::mem::take(&mut sub.missed),
            pending: sub.queue.len(),
        })
    }

    /// Cheap check before building an event payload.
    pub fn wants(&self, name: &str) -> bool {
        self.subscriptions
            .values()
            .any(|sub| sub.patterns.iter().any(|p| p.matches(name)))
    }

    pub fn has_subscribers(&self) -> bool {
        !self.subscriptions.is_empty()
    }

    /// Delivers one event to every matching subscription.
    pub fn publish(&mut self, tick: u64, name: &str, data: Value) {
        if self.subscriptions.is_empty() {
            return;
        }
        let firm = data.get("firm").and_then(Value::as_u64);
        let event = FeedEvent {
            seq: self.next_seq,
            tick,
            name: name.to_owned(),
            data: Arc::new(data),
        };
        self.next_seq += 1;
        for sub in self.subscriptions.values_mut() {
            let firm_ok = sub.firm.is_none_or(|wanted| firm == Some(wanted));
            if firm_ok && sub.patterns.iter().any(|p| p.matches(name)) {
                if sub.queue.len() == self.capacity {
                    sub.queue.pop_front();
                    sub.missed += 1;
                }
                sub.queue.push_back(event.clone());
            }
        }
    }
}

fn unknown(id: u64) -> RpcError {
    RpcError::game("E-RPC-0008", format!("unknown subscription {id}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn subscribe(feed: &mut EventFeed, events: &[&str], firm: Option<u64>) -> u64 {
        let params = SubscribeParams {
            events: events.iter().map(|s| (*s).to_owned()).collect(),
            firm,
        };
        feed.subscribe(params).unwrap().subscription
    }

    fn poll(feed: &mut EventFeed, id: u64, limit: Option<usize>) -> PollResult {
        feed.poll(PollParams {
            subscription: id,
            limit,
        })
        .unwrap()
    }

    #[test]
    fn filters_by_pattern_and_firm() {
        let mut feed = EventFeed::default();
        assert!(!feed.wants("parcel.created"));
        let parcels = subscribe(&mut feed, &["parcel.*"], None);
        let firm2 = subscribe(&mut feed, &["*"], Some(2));
        let exact = subscribe(&mut feed, &["vehicle.arrived"], None);
        assert!(feed.wants("parcel.created"));
        feed.publish(1, "parcel.created", json!({"parcel": 1, "firm": 1}));
        feed.publish(2, "parcel.delivered", json!({"parcel": 1, "firm": 2}));
        feed.publish(3, "parcelx.odd", json!({}));
        feed.publish(4, "vehicle.arrived", json!({"vehicle": 5}));

        let names = |r: PollResult| r.events.into_iter().map(|e| e.name).collect::<Vec<_>>();
        assert_eq!(
            names(poll(&mut feed, parcels, None)),
            ["parcel.created", "parcel.delivered"]
        );
        assert_eq!(names(poll(&mut feed, firm2, None)), ["parcel.delivered"]);
        assert_eq!(names(poll(&mut feed, exact, None)), ["vehicle.arrived"]);
        assert!(
            poll(&mut feed, parcels, None).events.is_empty(),
            "poll drains"
        );
    }

    #[test]
    fn overflow_counts_missed_and_limit_pages() {
        let mut feed = EventFeed::new(3);
        let id = subscribe(&mut feed, &[], None);
        for tick in 0..5 {
            feed.publish(tick, "money.transferred", json!({}));
        }
        let first = poll(&mut feed, id, Some(2));
        assert_eq!((first.missed, first.pending), (2, 1));
        assert_eq!(
            first.events.iter().map(|e| e.tick).collect::<Vec<_>>(),
            [2, 3]
        );
        let second = poll(&mut feed, id, None);
        assert_eq!((second.missed, second.events.len()), (0, 1));
    }

    #[test]
    fn unknown_subscription_and_bad_patterns() {
        let mut feed = EventFeed::default();
        let err = feed
            .poll(PollParams {
                subscription: 9,
                limit: None,
            })
            .unwrap_err();
        assert_eq!(err.error_code(), Some("E-RPC-0008"));
        assert!(feed.unsubscribe(9).is_err());
        for bad in ["", "par*cel", ".*", "*.x"] {
            let params = SubscribeParams {
                events: vec![bad.to_owned()],
                firm: None,
            };
            assert!(feed.subscribe(params).is_err(), "{bad}");
        }
        let id = subscribe(&mut feed, &["a"], None);
        feed.unsubscribe(id).unwrap();
        assert!(!feed.has_subscribers());
    }
}
