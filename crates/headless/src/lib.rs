//! Host state and method table of pp-headless. The binary in `main.rs` only wires transports.

mod game;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use content::ContentSet;
use control::events::EventFeed;
use control::methods::{Empty, HasEvents, mount_events, mount_telemetry};
use control::{Router, RpcError};
use protocol::Replay;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use server::Session;
use telemetry::{CrashExtras, CrashReporter, Level, StoreStats, Telemetry};

pub use game::default_content_root;

/// Start options.
#[derive(Debug, Clone)]
pub struct Options {
    /// Developer mode: debug.* methods allowed, self-checks after every tick.
    pub dev: bool,
    /// Folder with `content/` and `balance/`.
    pub content_root: PathBuf,
}

/// What a crash report needs, kept outside the host so that the panic hook can read it
/// without touching the (possibly half-updated) game state.
#[derive(Default)]
struct CrashMirror {
    /// The replay as of the start of the current call.
    replay: Option<Replay>,
    /// The call that is running: `{method, params}`.
    call: Option<Value>,
}

/// Everything the methods work on. Lives on the game thread only.
pub struct Host {
    options: Options,
    telemetry: Telemetry,
    reporter: Arc<CrashReporter>,
    feed: EventFeed,
    started: Instant,
    shutdown: bool,
    content: Option<Arc<ContentSet>>,
    session: Option<Session>,
    /// The game changed since the crash mirror was last updated.
    dirty: bool,
    mirror: Arc<Mutex<CrashMirror>>,
    /// Set when a method panicked; the state may be inconsistent until a new game is loaded.
    broken: Option<String>,
}

impl Host {
    pub fn new(options: Options, telemetry: Telemetry, reporter: Arc<CrashReporter>) -> Self {
        let mirror = Arc::new(Mutex::new(CrashMirror::default()));
        let provided = Arc::clone(&mirror);
        reporter.set_provider(move || {
            // Never block in the panic hook.
            let Ok(mirror) = provided.try_lock() else {
                return CrashExtras::default();
            };
            let mut extra = Map::new();
            if let Some(call) = &mirror.call {
                extra.insert("call".into(), call.clone());
            }
            CrashExtras {
                seed: mirror.replay.as_ref().map(|r| r.settings.seed),
                content_checksum: mirror
                    .replay
                    .as_ref()
                    .map(|r| format!("{:016x}", r.content_checksum)),
                replay: mirror
                    .replay
                    .as_ref()
                    .and_then(|r| serde_json::to_value(r).ok()),
                extra,
            }
        });
        Self {
            options,
            telemetry,
            reporter,
            feed: EventFeed::default(),
            started: Instant::now(),
            shutdown: false,
            content: None,
            session: None,
            dirty: false,
            mirror,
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

    /// Before every call: bring the crash mirror up to date and remember the call.
    fn note_call(&mut self, method: &str, params: &Value) {
        let replay = if self.dirty {
            self.session.as_ref().map(Session::replay)
        } else {
            None
        };
        self.dirty = false;
        let mut mirror = self.mirror.lock().unwrap_or_else(|p| p.into_inner());
        if replay.is_some() {
            mirror.replay = replay;
        }
        if self.session.is_none() {
            mirror.replay = None;
        }
        mirror.call = Some(json!({"method": method, "params": params}));
    }
}

impl HasEvents for Host {
    fn events(&mut self) -> &mut EventFeed {
        &mut self.feed
    }
}

/// Re-runs a call from a crash report on the current (scratch) state.
pub(crate) fn rerun(host: &mut Host, method: &str, params: Value) -> Result<Value, RpcError> {
    if let Some(result) = game::rerun_game_method(host, method, params.clone()) {
        return result;
    }
    match method {
        "debug.crash" => {
            let p: CrashParams =
                serde_json::from_value(if params.is_null() { json!({}) } else { params })
                    .map_err(|err| RpcError::invalid_params(err.to_string()))?;
            debug_crash(host, p)
        }
        _ => Err(RpcError::invalid_params(format!(
            "{method} cannot be re-run from a crash report"
        ))),
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ProgramInfo {
    pub program: String,
    pub version: String,
    pub dev: bool,
    pub os: String,
    pub arch: String,
    pub content_root: PathBuf,
    pub game_loaded: bool,
    /// Reason why the state is considered broken after a crash, if any.
    pub broken: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PerfStats {
    pub uptime_ms: u64,
    pub tick: u64,
    /// Resident memory of the process in bytes, if the OS reports it.
    pub memory_rss_bytes: Option<u64>,
    pub memory_virtual_bytes: Option<u64>,
    pub log: StoreStats,
    /// Tick timing and object counts of the running game.
    pub game: Option<server::PerfStats>,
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

fn debug_crash(host: &mut Host, p: CrashParams) -> Result<Value, RpcError> {
    host.require_dev()?;
    panic!("{}", p.message);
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
    game::mount(&mut router);
    router.on_call(Host::note_call);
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
            "Program name, version, mode, platform, content folder.",
            |host: &mut Host, _: Empty| {
                Ok(ProgramInfo {
                    program: host.telemetry.program().to_owned(),
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                    dev: host.options.dev,
                    os: std::env::consts::OS.to_owned(),
                    arch: std::env::consts::ARCH.to_owned(),
                    content_root: host.options.content_root.clone(),
                    game_loaded: host.session.is_some(),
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
            "Uptime, tick timing, memory, object and log counters.",
            |host: &mut Host, _: Empty| {
                let memory = memory_stats::memory_stats();
                Ok(PerfStats {
                    uptime_ms: u64::try_from(host.started.elapsed().as_millis())
                        .unwrap_or(u64::MAX),
                    tick: host.telemetry.tick(),
                    memory_rss_bytes: memory.map(|m| m.physical_mem as u64),
                    memory_virtual_bytes: memory.map(|m| m.virtual_mem as u64),
                    log: host.telemetry.store().stats(),
                    game: host.session.as_ref().map(Session::perf_stats),
                })
            },
        )
        .typed(
            "debug.crash",
            "Dev only: panic on purpose to test crash reports.",
            debug_crash,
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
