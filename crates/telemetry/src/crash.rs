//! Crash reports in `crashes/<time>/`.
//!
//! On a panic the hook writes a folder with:
//! - `report.json`: message, location, thread, program, version, time, tick, seed,
//!   content checksum, OS and the command that reproduces the crash,
//! - `backtrace.txt`,
//! - `replay.json`: the replay up to the crash, as delivered by the host's provider,
//! - `log-tail.jsonl`: the last 1,000 log entries (including the crash entry itself).
//!
//! The host registers a provider with [`CrashReporter::set_provider`] that returns seed,
//! content checksum and replay. The provider runs inside the panic hook: it must never block
//! (use `try_lock`), because the panicking thread may hold any lock.

use std::backtrace::Backtrace;
use std::fs;
use std::io;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use time::OffsetDateTime;

use crate::Telemetry;
use crate::layer::EntryParts;
use crate::store::Level;

/// Number of log lines copied into a crash report.
pub const CRASH_LOG_LINES: usize = 1_000;

pub const REPORT_FILE: &str = "report.json";
pub const REPLAY_FILE: &str = "replay.json";
pub const BACKTRACE_FILE: &str = "backtrace.txt";
pub const LOG_FILE: &str = "log-tail.jsonl";

/// Game-specific data for a crash report, delivered by the host.
#[derive(Debug, Clone, Default)]
pub struct CrashExtras {
    pub seed: Option<u64>,
    pub content_checksum: Option<String>,
    /// The replay up to the crash, in the replay format of `server`.
    pub replay: Option<Value>,
    /// Anything else worth knowing (settings, open session, ...).
    pub extra: Map<String, Value>,
}

type Provider = dyn Fn() -> CrashExtras + Send + Sync;

/// Contents of `report.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrashReport {
    pub program: String,
    pub version: String,
    pub time: String,
    pub tick: u64,
    pub code: String,
    pub message: String,
    pub location: Option<String>,
    pub thread: Option<String>,
    pub os: String,
    pub arch: String,
    pub seed: Option<u64>,
    pub content_checksum: Option<String>,
    /// File name of the replay in the same folder, if one was available.
    pub replay: Option<String>,
    /// How to reproduce: the `replay.run` call for this folder.
    pub reproduce: Option<String>,
    #[serde(default)]
    pub extra: Map<String, Value>,
}

/// What went wrong, independent of where it came from (panic hook or caught panic).
#[derive(Debug, Clone)]
pub struct CrashCause {
    pub message: String,
    pub location: Option<String>,
    pub thread: Option<String>,
    pub backtrace: String,
}

impl CrashCause {
    pub fn from_panic(info: &PanicHookInfo<'_>) -> Self {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic with non-text payload".to_owned());
        Self {
            message,
            location: info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column())),
            thread: std::thread::current().name().map(str::to_owned),
            backtrace: Backtrace::force_capture().to_string(),
        }
    }
}

/// Writes crash reports for one program.
pub struct CrashReporter {
    dir: PathBuf,
    version: String,
    telemetry: Telemetry,
    provider: Mutex<Option<Arc<Provider>>>,
    last_report: Mutex<Option<PathBuf>>,
    counter: AtomicU32,
}

impl CrashReporter {
    pub fn new(
        dir: impl Into<PathBuf>,
        version: impl Into<String>,
        telemetry: Telemetry,
    ) -> Arc<Self> {
        Arc::new(Self {
            dir: dir.into(),
            version: version.into(),
            telemetry,
            provider: Mutex::new(None),
            last_report: Mutex::new(None),
            counter: AtomicU32::new(0),
        })
    }

    /// Registers the source of seed, content checksum and replay. Must not block.
    pub fn set_provider(&self, provider: impl Fn() -> CrashExtras + Send + Sync + 'static) {
        *self.provider.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(provider));
    }

    /// Folder of the newest report written by this reporter.
    pub fn last_report(&self) -> Option<PathBuf> {
        self.last_report
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    /// Installs the panic hook. The previous hook (normally the default message on stderr)
    /// still runs afterwards.
    pub fn install_panic_hook(self: &Arc<Self>) {
        let reporter = Arc::clone(self);
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if EXPECTING_PANIC.get() {
                return;
            }
            let cause = CrashCause::from_panic(info);
            match reporter.write(&cause, true) {
                Ok(dir) => eprintln!("crash report written to {}", dir.display()),
                Err(err) => eprintln!("E-TEL-0002 crash report failed: {err}"),
            }
            previous(info);
        }));
    }

    /// Writes one report and returns its folder. `from_panic` avoids blocking locks.
    pub fn write(&self, cause: &CrashCause, from_panic: bool) -> io::Result<PathBuf> {
        let extras = self.extras(from_panic);
        let tick = self.telemetry.tick();
        let now = OffsetDateTime::now_utc();
        let dir = self.unique_dir(now);

        // Log first so that the crash itself is part of the log tail and the error list.
        let mut data = Map::new();
        data.insert("report".into(), Value::String(dir.display().to_string()));
        if let Some(location) = &cause.location {
            data.insert("location".into(), Value::String(location.clone()));
        }
        self.telemetry.shared.emit(
            EntryParts {
                level: Level::Error,
                system: "crash".into(),
                tick: None,
                firm: None,
                code: Some("E-CRASH-0001".into()),
                message: cause.message.clone(),
                data,
            },
            from_panic,
        );

        let written = self.write_files(&dir, cause, extras, tick, now);
        if let Err(err) = &written {
            self.telemetry.shared.emit(
                EntryParts {
                    level: Level::Error,
                    system: "telemetry".into(),
                    tick: None,
                    firm: None,
                    code: Some("E-TEL-0002".into()),
                    message: format!("crash report failed: {err}"),
                    data: Map::new(),
                },
                from_panic,
            );
        }
        if !from_panic {
            self.telemetry.flush();
        } else if let Some(file) = &self.telemetry.shared.file
            && let Ok(mut file) = file.try_lock()
        {
            let _ = file.flush();
        }
        written?;
        if let Ok(mut last) = self.last_report.try_lock() {
            *last = Some(dir.clone());
        }
        Ok(dir)
    }

    fn extras(&self, from_panic: bool) -> CrashExtras {
        let provider = if from_panic {
            self.provider.try_lock().ok().and_then(|p| p.clone())
        } else {
            self.provider
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .clone()
        };
        provider.map(|provide| provide()).unwrap_or_default()
    }

    fn unique_dir(&self, now: OffsetDateTime) -> PathBuf {
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        let stamp = format!(
            "{:04}{:02}{:02}T{:02}{:02}{:02}Z-{}-{n}",
            now.year(),
            u8::from(now.month()),
            now.day(),
            now.hour(),
            now.minute(),
            now.second(),
            std::process::id()
        );
        self.dir.join(stamp)
    }

    fn write_files(
        &self,
        dir: &Path,
        cause: &CrashCause,
        extras: CrashExtras,
        tick: u64,
        now: OffsetDateTime,
    ) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let replay = match &extras.replay {
            Some(replay) => {
                fs::write(dir.join(REPLAY_FILE), serde_json::to_vec_pretty(replay)?)?;
                Some(REPLAY_FILE.to_owned())
            }
            None => None,
        };
        let report = CrashReport {
            program: self.telemetry.program().to_owned(),
            version: self.version.clone(),
            time: now
                .format(&time::format_description::well_known::Rfc3339)
                .unwrap_or_default(),
            tick,
            code: "E-CRASH-0001".into(),
            message: cause.message.clone(),
            location: cause.location.clone(),
            thread: cause.thread.clone(),
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            seed: extras.seed,
            content_checksum: extras.content_checksum,
            reproduce: replay
                .as_ref()
                .map(|_| format!("pp-cli call replay.run path={}", dir.display())),
            replay,
            extra: extras.extra,
        };
        fs::write(dir.join(REPORT_FILE), serde_json::to_vec_pretty(&report)?)?;
        fs::write(dir.join(BACKTRACE_FILE), &cause.backtrace)?;
        let mut log = Vec::new();
        for entry in self.telemetry.store().snapshot_newest(CRASH_LOG_LINES) {
            serde_json::to_writer(&mut log, &entry)?;
            log.push(b'\n');
        }
        fs::write(dir.join(LOG_FILE), log)
    }
}

thread_local! {
    static EXPECTING_PANIC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Runs `f` and turns a panic into `Err(message)` without writing a crash report.
/// Used to reproduce a known crash (`replay.run` on a crash folder).
pub fn catch_expected<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    let before = EXPECTING_PANIC.replace(true);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    EXPECTING_PANIC.set(before);
    result.map_err(|payload| {
        payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic with non-text payload".to_owned())
    })
}

/// Reads a crash folder back, e.g. for `replay.run`.
pub fn read_report(dir: &Path) -> io::Result<(CrashReport, Option<Value>)> {
    let report: CrashReport = serde_json::from_slice(&fs::read(dir.join(REPORT_FILE))?)?;
    let replay = match &report.replay {
        Some(name) => Some(serde_json::from_slice(&fs::read(dir.join(name))?)?),
        None => None,
    };
    Ok((report, replay))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, TailQuery};

    #[test]
    fn writes_complete_report() {
        let dir = tempfile::tempdir().unwrap();
        let telemetry = Telemetry::new(Config::memory("pp-test"));
        telemetry.set_tick(1234);
        for i in 0..1_500 {
            telemetry.shared.emit(
                EntryParts {
                    level: Level::Info,
                    system: "sim".into(),
                    tick: None,
                    firm: None,
                    code: None,
                    message: format!("line {i}"),
                    data: Map::new(),
                },
                false,
            );
        }
        let reporter = CrashReporter::new(dir.path(), "0.1.0", telemetry.clone());
        reporter.set_provider(|| CrashExtras {
            seed: Some(42),
            content_checksum: Some("abc".into()),
            replay: Some(serde_json::json!({"seed": 42, "commands": []})),
            extra: Map::new(),
        });
        let cause = CrashCause {
            message: "boom".into(),
            location: Some("sim/src/lib.rs:1:1".into()),
            thread: Some("main".into()),
            backtrace: "bt".into(),
        };
        let folder = reporter.write(&cause, false).unwrap();
        assert_eq!(reporter.last_report().as_deref(), Some(folder.as_path()));

        let (report, replay) = read_report(&folder).unwrap();
        assert_eq!((report.tick, report.seed), (1234, Some(42)));
        assert_eq!(report.message, "boom");
        assert!(report.reproduce.unwrap().contains("replay.run"));
        assert_eq!(replay.unwrap()["seed"], 42);
        let log = fs::read_to_string(folder.join(LOG_FILE)).unwrap();
        assert_eq!(log.lines().count(), CRASH_LOG_LINES);
        assert!(log.lines().last().unwrap().contains("E-CRASH-0001"));
        let errors = telemetry.errors(&TailQuery::default()).entries;
        assert_eq!(errors[0].code.as_deref(), Some("E-CRASH-0001"));

        // Two crashes in the same second get separate folders.
        let second = reporter.write(&cause, false).unwrap();
        assert_ne!(folder, second);
    }
}
