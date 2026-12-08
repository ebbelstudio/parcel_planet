//! Structured logging for every program of a game: JSON lines, ring buffer, error-code
//! catalog and crash reports. Engine crate without game knowledge.
//!
//! - JSON lines in `logs/<program>-<date>.jsonl`, rotated daily, with the mandatory fields
//!   time, tick, level, system, firm (if any), code and data.
//! - The newest entries stay in memory for `log.tail`; all errors since start for `errors.list`.
//! - Fixed error codes `E-<SYSTEM>-<NUMBER>` are explained in `error-codes.ron`.
//! - Crash reports in `crashes/<time>/` (see [`crash`]).
//!
//! Logging uses plain `tracing` macros. Special fields: `system` (defaults to the crate name),
//! `firm`, `code` and `tick` (defaults to the tick set with [`Telemetry::set_tick`]):
//!
//! ```ignore
//! tracing::error!(system = "sim", code = "E-SIM-0012", firm = 3, parcel = 17, "parcel without sender");
//! ```

pub mod catalog;
pub mod crash;
mod file;
mod layer;
pub mod store;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

pub use catalog::{Catalog, CatalogEntry, ENGINE_CODES, is_valid_code};
pub use crash::{CrashExtras, CrashReporter};
pub use layer::TelemetryLayer;
pub use store::{Level, LogEntry, LogStore, StoreStats, TailQuery, TailResult};

use file::RollingFile;

/// Settings for one program's telemetry.
#[derive(Debug, Clone)]
pub struct Config {
    /// Program name, used in file names, e.g. `pp-headless`.
    pub program: String,
    /// Folder for the JSON-lines files. `None` keeps logs only in memory (tests).
    pub logs_dir: Option<PathBuf>,
    /// Number of daily files kept per program.
    pub max_files: usize,
    /// Least severe level that is recorded at all.
    pub min_level: Level,
    /// Also print entries at or above this level to stderr (human readable). `None`: off.
    pub stderr_level: Option<Level>,
    pub ring_capacity: usize,
    pub error_capacity: usize,
}

impl Config {
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            logs_dir: Some(PathBuf::from("logs")),
            max_files: 14,
            min_level: Level::Debug,
            stderr_level: None,
            ring_capacity: store::DEFAULT_RING_CAPACITY,
            error_capacity: store::DEFAULT_ERROR_CAPACITY,
        }
    }

    /// In-memory only, everything recorded. For tests.
    pub fn memory(program: impl Into<String>) -> Self {
        Self {
            logs_dir: None,
            min_level: Level::Trace,
            ..Self::new(program)
        }
    }
}

pub(crate) struct Shared {
    pub(crate) program: String,
    pub(crate) store: LogStore,
    pub(crate) file: Option<Mutex<RollingFile>>,
    pub(crate) tick: AtomicU64,
    pub(crate) min_level: Level,
    pub(crate) stderr_level: Option<Level>,
}

/// Handle to one program's telemetry. Cheap to clone.
#[derive(Clone)]
pub struct Telemetry {
    pub(crate) shared: Arc<Shared>,
}

static GLOBAL: OnceLock<Telemetry> = OnceLock::new();

impl Telemetry {
    pub fn new(config: Config) -> Self {
        let file = config.logs_dir.map(|dir| {
            Mutex::new(RollingFile::new(
                dir,
                config.program.clone(),
                config.max_files,
            ))
        });
        Self {
            shared: Arc::new(Shared {
                program: config.program,
                store: LogStore::new(config.ring_capacity, config.error_capacity),
                file,
                tick: AtomicU64::new(0),
                min_level: config.min_level,
                stderr_level: config.stderr_level,
            }),
        }
    }

    /// A `tracing` layer that records into this telemetry.
    pub fn layer(&self) -> TelemetryLayer {
        TelemetryLayer::new(Arc::clone(&self.shared))
    }

    /// Makes this the process-wide subscriber. Call once at program start.
    pub fn install_global(&self) -> Result<(), String> {
        use tracing_subscriber::layer::SubscriberExt;
        let subscriber = tracing_subscriber::registry().with(self.layer());
        tracing::subscriber::set_global_default(subscriber).map_err(|err| err.to_string())?;
        GLOBAL
            .set(self.clone())
            .map_err(|_| "telemetry already installed".to_owned())
    }

    /// The telemetry installed with [`Telemetry::install_global`], if any.
    pub fn global() -> Option<&'static Telemetry> {
        GLOBAL.get()
    }

    /// Game tick stamped on every following entry. The game loop calls this once per tick.
    pub fn set_tick(&self, tick: u64) {
        self.shared.tick.store(tick, Ordering::Relaxed);
    }

    pub fn tick(&self) -> u64 {
        self.shared.tick.load(Ordering::Relaxed)
    }

    pub fn program(&self) -> &str {
        &self.shared.program
    }

    pub fn store(&self) -> &LogStore {
        &self.shared.store
    }

    /// `log.tail`.
    pub fn tail(&self, query: &TailQuery) -> TailResult {
        self.shared.store.tail(query)
    }

    /// `errors.list`.
    pub fn errors(&self, query: &TailQuery) -> TailResult {
        self.shared.store.errors(query)
    }

    /// Writes buffered lines to disk.
    pub fn flush(&self) {
        if let Some(file) = &self.shared.file {
            let mut file = file.lock().unwrap_or_else(|p| p.into_inner());
            if file.flush().is_err() {
                self.shared.store.note_file_failure();
            }
        }
    }
}
