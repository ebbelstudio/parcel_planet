//! In-memory log ring (`log.tail`) and error registry (`errors.list`).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

use serde::{Deserialize, Serialize};

/// Severity of a log entry, ordered from least to most severe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
}

impl From<&tracing::Level> for Level {
    fn from(level: &tracing::Level) -> Self {
        match *level {
            tracing::Level::TRACE => Level::Trace,
            tracing::Level::DEBUG => Level::Debug,
            tracing::Level::INFO => Level::Info,
            tracing::Level::WARN => Level::Warn,
            tracing::Level::ERROR => Level::Error,
        }
    }
}

/// One structured log line. This is exactly what is written to `logs/*.jsonl`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Running number since program start, for paging with `after_seq`.
    pub seq: u64,
    /// Wall clock time, RFC 3339 in UTC.
    pub time: String,
    /// Game tick at the moment of logging.
    pub tick: u64,
    pub level: Level,
    /// Logging system, e.g. `sim`, `rpc`, `telemetry`.
    pub system: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firm: Option<u64>,
    /// Fixed code `E-<SYSTEM>-<NUMBER>` for errors, optional for everything else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// `false` if `code` is not in the catalog (also reported as `E-TEL-0003`).
    #[serde(default = "default_true", skip_serializing_if = "is_true")]
    pub code_known: bool,
    pub message: String,
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub data: serde_json::Map<String, serde_json::Value>,
}

fn default_true() -> bool {
    true
}

fn is_true(value: &bool) -> bool {
    *value
}

/// Filter for `log.tail`. All fields are optional; an empty filter returns the newest entries.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TailQuery {
    /// Maximum number of entries, newest last. Default 100, capped at the ring size.
    pub limit: Option<usize>,
    /// Only entries at this level or more severe.
    pub min_level: Option<Level>,
    /// Exact system name.
    pub system: Option<String>,
    /// Code prefix, e.g. `E-SIM` or `E-SIM-0012`.
    pub code: Option<String>,
    pub firm: Option<u64>,
    pub tick_from: Option<u64>,
    pub tick_to: Option<u64>,
    /// Only entries newer than this sequence number (for following the log).
    pub after_seq: Option<u64>,
    /// Case-sensitive substring of the message.
    pub contains: Option<String>,
}

impl TailQuery {
    fn matches(&self, entry: &LogEntry) -> bool {
        self.min_level.is_none_or(|level| entry.level >= level)
            && self.system.as_ref().is_none_or(|s| entry.system == *s)
            && self.code.as_ref().is_none_or(|prefix| {
                entry
                    .code
                    .as_ref()
                    .is_some_and(|code| code.starts_with(prefix.as_str()))
            })
            && self.firm.is_none_or(|firm| entry.firm == Some(firm))
            && self.tick_from.is_none_or(|tick| entry.tick >= tick)
            && self.tick_to.is_none_or(|tick| entry.tick <= tick)
            && self.after_seq.is_none_or(|seq| entry.seq > seq)
            && self
                .contains
                .as_ref()
                .is_none_or(|text| entry.message.contains(text.as_str()))
    }
}

/// Result of `log.tail` and `errors.list`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TailResult {
    pub entries: Vec<LogEntry>,
    /// Number of matching entries in the store, including those cut off by `limit`.
    pub matched: usize,
    /// Highest sequence number assigned so far; pass as `after_seq` to follow.
    pub last_seq: u64,
}

/// Counters about the store itself, for `perf.stats` and health checks.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct StoreStats {
    pub entries_total: u64,
    pub errors_total: u64,
    pub warnings_total: u64,
    pub unknown_codes_total: u64,
    pub file_write_failures: u64,
    pub ring_len: usize,
    pub ring_capacity: usize,
}

pub const DEFAULT_RING_CAPACITY: usize = 10_000;
/// Errors are kept for the whole run, but bounded so a runaway loop cannot eat the memory.
pub const DEFAULT_ERROR_CAPACITY: usize = 100_000;
const DEFAULT_TAIL_LIMIT: usize = 100;

#[derive(Debug)]
struct Inner {
    ring: VecDeque<Arc<LogEntry>>,
    errors: VecDeque<Arc<LogEntry>>,
    stats: StoreStats,
}

/// Shared store for the newest log entries and all errors since start.
#[derive(Debug)]
pub struct LogStore {
    inner: Mutex<Inner>,
    next_seq: AtomicU64,
    ring_capacity: usize,
    error_capacity: usize,
}

impl Default for LogStore {
    fn default() -> Self {
        Self::new(DEFAULT_RING_CAPACITY, DEFAULT_ERROR_CAPACITY)
    }
}

impl LogStore {
    pub fn new(ring_capacity: usize, error_capacity: usize) -> Self {
        let ring_capacity = ring_capacity.max(1);
        Self {
            inner: Mutex::new(Inner {
                ring: VecDeque::with_capacity(ring_capacity),
                errors: VecDeque::new(),
                stats: StoreStats {
                    ring_capacity,
                    ..StoreStats::default()
                },
            }),
            next_seq: AtomicU64::new(1),
            ring_capacity,
            error_capacity: error_capacity.max(1),
        }
    }

    pub(crate) fn next_seq(&self) -> u64 {
        self.next_seq.fetch_add(1, Ordering::Relaxed)
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // A panic while holding the lock leaves consistent data behind (only pushes and pops).
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Like `lock`, but never blocks. Used from the panic hook, where the panicking
    /// thread may already hold the lock.
    fn try_lock(&self) -> Option<MutexGuard<'_, Inner>> {
        match self.inner.try_lock() {
            Ok(guard) => Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    pub fn push(&self, entry: LogEntry) {
        let entry = Arc::new(entry);
        let mut inner = self.lock();
        inner.stats.entries_total += 1;
        if !entry.code_known {
            inner.stats.unknown_codes_total += 1;
        }
        match entry.level {
            Level::Error => {
                inner.stats.errors_total += 1;
                if inner.errors.len() == self.error_capacity {
                    inner.errors.pop_front();
                }
                inner.errors.push_back(Arc::clone(&entry));
            }
            Level::Warn => inner.stats.warnings_total += 1,
            _ => {}
        }
        if inner.ring.len() == self.ring_capacity {
            inner.ring.pop_front();
        }
        inner.ring.push_back(entry);
    }

    pub(crate) fn note_file_failure(&self) {
        self.lock().stats.file_write_failures += 1;
    }

    /// `log.tail`: newest matching entries from the ring, oldest first.
    pub fn tail(&self, query: &TailQuery) -> TailResult {
        let inner = self.lock();
        select(inner.ring.iter(), query, self.last_seq())
    }

    /// `errors.list`: all errors (and rule violations) since start, oldest first.
    pub fn errors(&self, query: &TailQuery) -> TailResult {
        let inner = self.lock();
        select(inner.errors.iter(), query, self.last_seq())
    }

    pub fn stats(&self) -> StoreStats {
        let inner = self.lock();
        StoreStats {
            ring_len: inner.ring.len(),
            ..inner.stats
        }
    }

    pub fn last_seq(&self) -> u64 {
        self.next_seq.load(Ordering::Relaxed).saturating_sub(1)
    }

    /// Newest `n` entries without blocking; empty if the store is busy. For crash reports.
    pub fn snapshot_newest(&self, n: usize) -> Vec<LogEntry> {
        let Some(inner) = self.try_lock() else {
            return Vec::new();
        };
        let skip = inner.ring.len().saturating_sub(n);
        inner
            .ring
            .iter()
            .skip(skip)
            .map(|entry| LogEntry::clone(entry))
            .collect()
    }
}

fn select<'a>(
    entries: impl DoubleEndedIterator<Item = &'a Arc<LogEntry>>,
    query: &TailQuery,
    last_seq: u64,
) -> TailResult {
    let limit = query.limit.unwrap_or(DEFAULT_TAIL_LIMIT);
    let mut matched = 0;
    let mut picked: Vec<LogEntry> = Vec::with_capacity(limit.min(1024));
    // Walk from the newest end so that the cut keeps the newest entries.
    for entry in entries.rev().filter(|entry| query.matches(entry)) {
        matched += 1;
        if picked.len() < limit {
            picked.push(LogEntry::clone(entry));
        }
    }
    picked.reverse();
    TailResult {
        entries: picked,
        matched,
        last_seq,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(store: &LogStore, level: Level, tick: u64, code: Option<&str>) -> LogEntry {
        LogEntry {
            seq: store.next_seq(),
            time: String::new(),
            tick,
            level,
            system: "sim".into(),
            firm: None,
            code: code.map(str::to_owned),
            code_known: true,
            message: format!("tick {tick}"),
            data: Default::default(),
        }
    }

    #[test]
    fn ring_keeps_newest_and_errors_survive() {
        let store = LogStore::new(3, 10);
        store.push(entry(&store, Level::Error, 1, Some("E-SIM-0001")));
        for tick in 2..=6 {
            store.push(entry(&store, Level::Info, tick, None));
        }
        let tail = store.tail(&TailQuery::default());
        assert_eq!(
            tail.entries.iter().map(|e| e.tick).collect::<Vec<_>>(),
            [4, 5, 6]
        );
        assert_eq!(store.errors(&TailQuery::default()).entries.len(), 1);
        assert_eq!(store.stats().errors_total, 1);
        assert_eq!(tail.last_seq, 6);
    }

    #[test]
    fn filters_and_limit_keep_newest() {
        let store = LogStore::default();
        for tick in 0..20 {
            let level = if tick % 2 == 0 {
                Level::Warn
            } else {
                Level::Debug
            };
            store.push(entry(&store, level, tick, Some("E-SIM-0002")));
        }
        let query = TailQuery {
            limit: Some(2),
            min_level: Some(Level::Warn),
            tick_from: Some(4),
            tick_to: Some(14),
            code: Some("E-SIM".into()),
            ..TailQuery::default()
        };
        let result = store.tail(&query);
        assert_eq!(result.matched, 6);
        assert_eq!(
            result.entries.iter().map(|e| e.tick).collect::<Vec<_>>(),
            [12, 14]
        );
        let after = store.tail(&TailQuery {
            after_seq: Some(18),
            ..TailQuery::default()
        });
        assert_eq!(after.entries.len(), 2);
    }

    #[test]
    fn entry_json_omits_empty_fields() {
        let store = LogStore::default();
        let json = serde_json::to_value(entry(&store, Level::Info, 7, None)).unwrap();
        assert_eq!(json["level"], "info");
        assert!(json.get("code").is_none() && json.get("code_known").is_none());
        let back: LogEntry = serde_json::from_value(json).unwrap();
        assert!(back.code_known);
    }
}
