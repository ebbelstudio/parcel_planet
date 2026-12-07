//! Host state and method table of pp-headless. The binary in `main.rs` only wires transports.

use std::sync::Arc;
use std::time::Instant;

use control::events::EventFeed;
use control::methods::{Empty, HasEvents, mount_events, mount_telemetry};
use control::{Router, RpcError};
use serde::{Deserialize, Serialize};
use telemetry::{CrashReporter, Level, StoreStats, Telemetry};

/// Start options.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Developer mode: debug.* methods allowed, self-checks after every tick.
    pub dev: bool,
}

/// Everything the methods work on. Lives on the game thread only.
pub struct Host {
    options: Options,
    telemetry: Telemetry,
    reporter: Arc<CrashReporter>,
    feed: EventFeed,
    started: Instant,
    shutdown: bool,
    /// Set when a method panicked; the state may be inconsistent until a new game is loaded.
    broken: Option<String>,
}

impl Host {
    pub fn new(options: Options, telemetry: Telemetry, reporter: Arc<CrashReporter>) -> Self {
        Self {
            options,
            telemetry,
            reporter,
            feed: EventFeed::default(),
            started: Instant::now(),
            shutdown: false,
            broken: None,
        }
    }

    pub fn shutdown_requested(&self) -> bool {
        self.shutdown
    }

    fn require_dev(&self) -> Result<(), RpcError> {
        if self.options.dev {
            Ok(())
        } else {
            Err(RpcError::game(
                "E-HEADLESS-0001",
                "only available with --dev",
            ))
        }
    }
}

impl HasEvents for Host {
    fn events(&mut self) -> &mut EventFeed {
        &mut self.feed
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProgramInfo {
    pub program: String,
    pub version: String,
    pub dev: bool,
    pub os: String,
    pub arch: String,
    /// Reason why the state is considered broken after a crash, if any.
    pub broken: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct PerfStats {
    pub uptime_ms: u64,
    pub tick: u64,
    /// Resident memory of the process in bytes, if the OS reports it.
    pub memory_rss_bytes: Option<u64>,
    pub memory_virtual_bytes: Option<u64>,
    pub log: StoreStats,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CrashParams {
    #[serde(default = "default_crash_message")]
    message: String,
}

fn default_crash_message() -> String {
    "intentional crash (debug.crash)".to_owned()
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct LogParams {
    level: Level,
    message: String,
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    system: Option<String>,
}

/// Builds the method table of pp-headless.
pub fn router(telemetry: &Telemetry) -> Router<Host> {
    let mut router = Router::new();
    mount_telemetry(&mut router, telemetry);
    mount_events(&mut router);
    router.on_panic(|host: &mut Host, err| {
        host.broken = Some(err.message.clone());
        match host.reporter.last_report() {
            Some(dir) => err.with("report", dir.display().to_string()),
            None => err,
        }
    });
    router
        .typed(
            "program.info",
            "Program name, version, mode, platform.",
            |host: &mut Host, _: Empty| {
                Ok(ProgramInfo {
                    program: host.telemetry.program().to_owned(),
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                    dev: host.options.dev,
                    os: std::env::consts::OS.to_owned(),
                    arch: std::env::consts::ARCH.to_owned(),
                    broken: host.broken.clone(),
                })
            },
        )
        .typed(
            "program.shutdown",
            "Stop the program after answering.",
            |host: &mut Host, _: Empty| {
                host.shutdown = true;
                Ok(true)
            },
        )
        .typed(
            "perf.stats",
            "Uptime, tick, memory and log counters.",
            |host: &mut Host, _: Empty| {
                let memory = memory_stats::memory_stats();
                Ok(PerfStats {
                    uptime_ms: u64::try_from(host.started.elapsed().as_millis())
                        .unwrap_or(u64::MAX),
                    tick: host.telemetry.tick(),
                    memory_rss_bytes: memory.map(|m| m.physical_mem as u64),
                    memory_virtual_bytes: memory.map(|m| m.virtual_mem as u64),
                    log: host.telemetry.store().stats(),
                })
            },
        )
        .typed(
            "debug.crash",
            "Dev only: panic on purpose to test crash reports.",
            |host: &mut Host, p: CrashParams| -> Result<bool, RpcError> {
                host.require_dev()?;
                panic!("{}", p.message);
            },
        )
        .typed(
            "debug.log",
            "Dev only: write one log entry (to test log.tail and errors.list).",
            |host: &mut Host, p: LogParams| {
                host.require_dev()?;
                let system = p.system.as_deref().unwrap_or("debug");
                let code = p.code.as_deref().unwrap_or("");
                match p.level {
                    Level::Trace => tracing::trace!(system, code, "{}", p.message),
                    Level::Debug => tracing::debug!(system, code, "{}", p.message),
                    Level::Info => tracing::info!(system, code, "{}", p.message),
                    Level::Warn => tracing::warn!(system, code, "{}", p.message),
                    Level::Error => tracing::error!(system, code, "{}", p.message),
                }
                Ok(true)
            },
        );
    router
}
