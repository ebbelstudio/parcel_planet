//! The `tracing` layer that turns events into [`LogEntry`] values.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use serde_json::{Map, Value};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use tracing::field::{Field, Visit};
use tracing::{Event, Metadata, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

use crate::Shared;
use crate::catalog::Catalog;
use crate::store::{Level, LogEntry};

/// Records events into the telemetry it was created from.
pub struct TelemetryLayer {
    shared: Arc<Shared>,
}

impl TelemetryLayer {
    pub(crate) fn new(shared: Arc<Shared>) -> Self {
        Self { shared }
    }
}

impl<S: Subscriber> Layer<S> for TelemetryLayer {
    fn enabled(&self, metadata: &Metadata<'_>, _ctx: Context<'_, S>) -> bool {
        Level::from(metadata.level()) >= self.shared.min_level
    }

    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut fields = Fields::default();
        event.record(&mut fields);
        let metadata = event.metadata();
        let system = fields.system.take().unwrap_or_else(|| {
            metadata
                .target()
                .split("::")
                .next()
                .unwrap_or_default()
                .to_owned()
        });
        let parts = EntryParts {
            level: Level::from(metadata.level()),
            system,
            tick: fields.tick,
            firm: fields.firm,
            code: fields.code,
            message: fields.message,
            data: fields.data,
        };
        self.shared.emit(parts, false);
    }
}

/// Everything about an entry except the bookkeeping fields.
pub(crate) struct EntryParts {
    pub(crate) level: Level,
    pub(crate) system: String,
    pub(crate) tick: Option<u64>,
    pub(crate) firm: Option<u64>,
    pub(crate) code: Option<String>,
    pub(crate) message: String,
    pub(crate) data: Map<String, Value>,
}

impl Shared {
    /// Stamps, stores and writes one entry. `from_panic` avoids blocking on locks
    /// that the panicking thread might hold.
    pub(crate) fn emit(&self, parts: EntryParts, from_panic: bool) -> LogEntry {
        let now = OffsetDateTime::now_utc();
        let code_known = parts
            .code
            .as_deref()
            .is_none_or(|code| Catalog::builtin().contains(code));
        let entry = LogEntry {
            seq: self.store.next_seq(),
            time: now.format(&Rfc3339).unwrap_or_default(),
            tick: parts
                .tick
                .unwrap_or_else(|| self.tick.load(Ordering::Relaxed)),
            level: parts.level,
            system: parts.system,
            firm: parts.firm,
            code: parts.code,
            code_known,
            message: parts.message,
            data: parts.data,
        };
        if self.stderr_level.is_some_and(|level| entry.level >= level) {
            eprintln!(
                "[{:?} t{} {}] {}{}",
                entry.level,
                entry.tick,
                entry.system,
                entry
                    .code
                    .as_deref()
                    .map(|c| format!("{c} "))
                    .unwrap_or_default(),
                entry.message
            );
        }
        if let Some(file) = &self.file {
            self.write_file(file, now, &entry, from_panic);
        }
        self.store.push(entry.clone());
        entry
    }

    fn write_file(
        &self,
        file: &std::sync::Mutex<crate::file::RollingFile>,
        now: OffsetDateTime,
        entry: &LogEntry,
        from_panic: bool,
    ) {
        let Ok(line) = serde_json::to_vec(entry) else {
            return;
        };
        let guard = if from_panic {
            match file.try_lock() {
                Ok(guard) => Some(guard),
                Err(std::sync::TryLockError::Poisoned(p)) => Some(p.into_inner()),
                Err(std::sync::TryLockError::WouldBlock) => None,
            }
        } else {
            Some(file.lock().unwrap_or_else(|p| p.into_inner()))
        };
        let Some(mut guard) = guard else {
            return;
        };
        let urgent = entry.level >= Level::Warn;
        if guard.write_line(now.date(), &line, urgent).is_err() {
            let first_failure = self.store.stats().file_write_failures == 0;
            self.store.note_file_failure();
            if first_failure {
                // Reported once, in memory only, so a missing disk cannot flood the ring.
                let entry = LogEntry {
                    seq: self.store.next_seq(),
                    time: entry.time.clone(),
                    tick: entry.tick,
                    level: Level::Error,
                    system: "telemetry".into(),
                    firm: None,
                    code: Some("E-TEL-0001".into()),
                    code_known: true,
                    message: "log file not writable".into(),
                    data: Map::new(),
                };
                self.store.push(entry);
            }
        }
    }
}

#[derive(Default)]
struct Fields {
    message: String,
    system: Option<String>,
    code: Option<String>,
    firm: Option<u64>,
    tick: Option<u64>,
    data: Map<String, Value>,
}

impl Fields {
    fn put(&mut self, field: &Field, value: Value) {
        match (field.name(), value) {
            ("message", Value::String(text)) => self.message = text,
            ("system", Value::String(text)) => self.system = Some(text),
            ("code", Value::String(text)) => self.code = Some(text).filter(|c| !c.is_empty()),
            ("firm", Value::Number(n)) if n.as_u64().is_some() => self.firm = n.as_u64(),
            ("tick", Value::Number(n)) if n.as_u64().is_some() => self.tick = n.as_u64(),
            (name, value) => {
                self.data.insert(name.to_owned(), value);
            }
        }
    }
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.put(field, Value::String(format!("{value:?}")));
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        self.put(field, Value::String(value.to_owned()));
    }
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.put(field, Value::from(value));
    }
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.put(field, Value::from(value));
    }
    fn record_i128(&mut self, field: &Field, value: i128) {
        self.put(field, Value::String(value.to_string()));
    }
    fn record_u128(&mut self, field: &Field, value: u128) {
        self.put(field, Value::String(value.to_string()));
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        self.put(field, Value::from(value));
    }
    fn record_f64(&mut self, field: &Field, value: f64) {
        self.put(field, Value::from(value));
    }
    fn record_error(&mut self, field: &Field, value: &(dyn std::error::Error + 'static)) {
        self.put(field, Value::String(value.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use crate::{Config, Level, TailQuery, Telemetry};
    use tracing_subscriber::layer::SubscriberExt;

    fn with_telemetry(config: Config, body: impl FnOnce()) -> Telemetry {
        let telemetry = Telemetry::new(config);
        let subscriber = tracing_subscriber::registry().with(telemetry.layer());
        tracing::subscriber::with_default(subscriber, body);
        telemetry
    }

    #[test]
    fn records_mandatory_fields() {
        let t = Telemetry::new(Config::memory("test"));
        t.set_tick(41);
        let subscriber = tracing_subscriber::registry().with(t.layer());
        tracing::subscriber::with_default(subscriber, || {
            tracing::error!(
                system = "sim",
                code = "E-CRASH-0001",
                firm = 3_u64,
                parcel = 17,
                "boom"
            );
            tracing::info!(tick = 99_u64, "explicit tick");
            tracing::warn!(code = "E-NOPE-0001", "unknown code");
        });
        let entries = t.tail(&TailQuery::default()).entries;
        assert_eq!(entries.len(), 3);
        let first = &entries[0];
        assert_eq!(
            (first.tick, first.level, first.system.as_str()),
            (41, Level::Error, "sim")
        );
        assert_eq!(
            (first.firm, first.code.as_deref()),
            (Some(3), Some("E-CRASH-0001"))
        );
        assert_eq!(first.data["parcel"], 17);
        assert_eq!(first.message, "boom");
        assert!(first.time.ends_with('Z'));
        assert_eq!(entries[1].tick, 99);
        assert_eq!(
            entries[1].system, "telemetry",
            "system defaults to the crate name"
        );
        assert!(!entries[2].code_known);
        assert_eq!(t.store().stats().unknown_codes_total, 1);
        assert_eq!(t.errors(&TailQuery::default()).entries.len(), 1);
    }

    #[test]
    fn min_level_filters() {
        let config = Config {
            min_level: Level::Info,
            ..Config::memory("test")
        };
        let t = with_telemetry(config, || {
            tracing::debug!("dropped");
            tracing::info!("kept");
        });
        assert_eq!(t.tail(&TailQuery::default()).entries.len(), 1);
    }

    #[test]
    fn writes_json_lines_file() {
        let dir = tempfile::tempdir().unwrap();
        let config = Config {
            logs_dir: Some(dir.path().to_path_buf()),
            ..Config::memory("pp-test")
        };
        let t = with_telemetry(config, || {
            tracing::info!(system = "sim", "hello");
            tracing::error!(code = "E-TEL-0002", "bad");
        });
        t.flush();
        let file = std::fs::read_dir(dir.path())
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let name = file.file_name().into_string().unwrap();
        assert!(
            name.starts_with("pp-test-") && name.ends_with(".jsonl"),
            "{name}"
        );
        let text = std::fs::read_to_string(file.path()).unwrap();
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        assert_eq!(lines.len(), 2);
        for key in ["time", "tick", "level", "system", "message", "seq"] {
            assert!(lines[0].get(key).is_some(), "missing {key}");
        }
        assert_eq!(lines[1]["code"], "E-TEL-0002");
    }

    #[test]
    fn unwritable_log_dir_is_reported_once() {
        let dir = tempfile::tempdir().unwrap();
        let blocker = dir.path().join("file-not-dir");
        std::fs::write(&blocker, "").unwrap();
        let config = Config {
            logs_dir: Some(blocker),
            ..Config::memory("pp-test")
        };
        let t = with_telemetry(config, || {
            tracing::info!("one");
            tracing::info!("two");
        });
        let errors = t.errors(&TailQuery::default()).entries;
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code.as_deref(), Some("E-TEL-0001"));
        assert_eq!(t.store().stats().file_write_failures, 2);
        assert_eq!(t.tail(&TailQuery::default()).entries.len(), 3);
    }
}
