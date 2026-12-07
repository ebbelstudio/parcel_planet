//! Game methods: game.*, cmd.send, time.advance, query.*, invariants.check, replay.run.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use content::{ContentSet, LoadOptions};
use control::{Router, RpcError};
use protocol::{Command, CommandOutcome, EventEnvelope, FirmId, GameSettings, Replay};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use server::{QueryError, ReplayReport, Session, SessionConfig};
use sim::InvariantViolation;
use telemetry::crash;

use crate::Host;

/// Most ticks one `time.advance` may run, so that a typo cannot hang the program for hours.
const MAX_ADVANCE_TICKS: u64 = 10_000_000;
/// Events returned inline by `time.advance` with `events: true`.
const MAX_INLINE_EVENTS: usize = 1_000;
const DEFAULT_SETUP: &str = "small_test";

pub(crate) fn mount(router: &mut Router<Host>) {
    router
        .raw(
            "game.new",
            "New game: optional seed (random if missing, see summary.seed), setup (default small_test), optional citizens, cities, firms.",
            game_new,
        )
        .typed(
            "game.save",
            "Save the game to a file (default saves/<tick>.ppsave).",
            game_save,
        )
        .typed("game.load", "Load a game from a file.", game_load)
        .typed(
            "game.replay",
            "The replay up to now; with path also written to that file.",
            game_replay,
        )
        .typed(
            "cmd.send",
            "Send a command for a firm; runs at the start of the next tick. With at_tick: queue it.",
            cmd_send,
        )
        .typed(
            "time.advance",
            "Advance by ticks, hours or days, or until an event (until, max_ticks).",
            time_advance,
        )
        .typed(
            "invariants.check",
            "Run all self-checks now; also lists all violations since start.",
            invariants_check,
        )
        .typed(
            "replay.run",
            "Play back a replay file or crash folder, compare checksums, reproduce the crash.",
            replay_run,
        )
        .prefix(
            "query.",
            "Named queries from docs/katalog.md, e.g. query.firm.finances {firm}.",
            |host, method, params| {
                let session = host.session()?;
                session.query(method, &params).map_err(query_error)
            },
        );
}

fn query_error(err: QueryError) -> RpcError {
    let code = match err {
        QueryError::Unknown(_) => "E-QUERY-0001",
        QueryError::InvalidArgument { .. } => "E-QUERY-0002",
        QueryError::NotVisible(_) => "E-QUERY-0003",
        QueryError::NotFound { .. } => "E-QUERY-0004",
    };
    RpcError::game(code, err.to_string())
}

fn io_error(path: &Path, err: impl std::fmt::Display) -> RpcError {
    RpcError::game("E-HEADLESS-0005", format!("{}: {err}", path.display()))
}

fn session_config(host: &Host) -> SessionConfig {
    if host.options.dev {
        SessionConfig::developer()
    } else {
        SessionConfig::default()
    }
}

impl Host {
    pub(crate) fn session(&self) -> Result<&Session, RpcError> {
        if let Some(reason) = &self.broken {
            return Err(RpcError::game(
                "E-HEADLESS-0006",
                format!("state unsafe after crash ({reason}); call game.new or game.load"),
            ));
        }
        self.session
            .as_ref()
            .ok_or_else(|| RpcError::game("E-HEADLESS-0002", "no game: call game.new or game.load"))
    }

    pub(crate) fn session_mut(&mut self) -> Result<&mut Session, RpcError> {
        self.session()?;
        self.dirty = true;
        Ok(self.session.as_mut().expect("checked above"))
    }

    /// Content data, loaded on first use.
    pub(crate) fn content(&mut self) -> Result<Arc<ContentSet>, RpcError> {
        if let Some(content) = &self.content {
            return Ok(Arc::clone(content));
        }
        let root = &self.options.content_root;
        let loaded = ContentSet::load(root, &LoadOptions::default()).map_err(|errors| {
            let first: Vec<String> = errors.iter().take(5).map(|e| e.to_string()).collect();
            RpcError::game(
                "E-HEADLESS-0003",
                format!(
                    "content in {} invalid: {}",
                    root.display(),
                    first.join("; ")
                ),
            )
        })?;
        for warning in &loaded.warnings {
            tracing::warn!(system = "content", "{warning}");
        }
        let content = Arc::new(loaded.content);
        self.content = Some(Arc::clone(&content));
        Ok(content)
    }

    fn install_session(&mut self, session: Session, events: Vec<EventEnvelope>) {
        self.telemetry.set_tick(session.tick().0);
        self.session = Some(session);
        self.broken = None;
        self.dirty = true;
        self.publish(&events);
    }

    /// Hands events to the subscriptions. Payloads are built only for wanted events.
    pub(crate) fn publish(&mut self, events: &[EventEnvelope]) {
        if !self.feed.has_subscribers() {
            return;
        }
        for envelope in events {
            let name = envelope.event.name();
            if self.feed.wants(name) {
                self.feed
                    .publish(envelope.tick.0, name, event_data(envelope));
            }
        }
    }
}

/// Event as flat JSON: the event's own fields plus `id` and `cause`.
fn event_data(envelope: &EventEnvelope) -> Value {
    let mut data = Map::new();
    if let Ok(Value::Object(outer)) = serde_json::to_value(&envelope.event)
        && let Some((_, Value::Object(fields))) = outer.into_iter().next()
    {
        data = fields;
    }
    data.insert("id".into(), json!(envelope.id));
    data.insert("cause".into(), json!(envelope.cause));
    Value::Object(data)
}

fn count_events(events: &[EventEnvelope]) -> BTreeMap<&'static str, u64> {
    let mut counts = BTreeMap::new();
    for envelope in events {
        *counts.entry(envelope.event.name()).or_insert(0) += 1;
    }
    counts
}

// ---------------------------------------------------------------------------------------------
// game.*

#[derive(Serialize)]
struct GameStarted {
    tick: u64,
    summary: Value,
    events: BTreeMap<&'static str, u64>,
}

fn game_new(host: &mut Host, params: Value) -> Result<Value, RpcError> {
    let mut params = match params {
        Value::Null => Map::new(),
        Value::Object(map) => map,
        _ => return Err(RpcError::invalid_params("params must be an object")),
    };
    params
        .entry("setup")
        .or_insert_with(|| json!(DEFAULT_SETUP));
    // Without a seed the world is random; the chosen seed is logged, returned
    // in the summary and stored in the save game, so it can be rebuilt.
    params
        .entry("seed")
        .or_insert_with(|| json!(GameSettings::random_seed()));
    let settings: GameSettings = serde_json::from_value(Value::Object(params))
        .map_err(|err| RpcError::invalid_params(err.to_string()))?;
    let content = host.content()?;
    let (session, events) = Session::new(settings, content, session_config(host))
        .map_err(|err| RpcError::game("E-HEADLESS-0004", err.to_string()))?;
    let started = GameStarted {
        tick: session.tick().0,
        summary: session
            .query("world.summary", &Value::Null)
            .unwrap_or(Value::Null),
        events: count_events(&events),
    };
    tracing::info!(
        system = "headless",
        seed = session.replay().settings.seed,
        "game started"
    );
    host.install_session(session, events);
    serde_json::to_value(started).map_err(|err| RpcError::internal(err.to_string()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathParams {
    #[serde(default)]
    path: Option<PathBuf>,
}

fn game_save(host: &mut Host, p: PathParams) -> Result<Value, RpcError> {
    let session = host.session()?;
    let path = p
        .path
        .unwrap_or_else(|| PathBuf::from(format!("saves/tick-{}.ppsave", session.tick().0)));
    let bytes = session.save();
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|err| io_error(dir, err))?;
    }
    std::fs::write(&path, &bytes).map_err(|err| io_error(&path, err))?;
    Ok(json!({"path": path, "bytes": bytes.len(), "tick": session.tick()}))
}

fn game_load(host: &mut Host, p: PathParams) -> Result<Value, RpcError> {
    let path = p
        .path
        .ok_or_else(|| RpcError::invalid_params("path is required"))?;
    let bytes = std::fs::read(&path).map_err(|err| io_error(&path, err))?;
    let content = host.content()?;
    let session = Session::load(&bytes, content, session_config(host))
        .map_err(|err| RpcError::game("E-HEADLESS-0004", err.to_string()))?;
    let tick = session.tick();
    host.install_session(session, Vec::new());
    Ok(json!({"path": path, "tick": tick}))
}

fn game_replay(host: &mut Host, p: PathParams) -> Result<Value, RpcError> {
    let replay = host.session()?.replay();
    let value = serde_json::to_value(&replay).map_err(|err| RpcError::internal(err.to_string()))?;
    if let Some(path) = p.path {
        let text =
            serde_json::to_vec_pretty(&value).map_err(|err| RpcError::internal(err.to_string()))?;
        std::fs::write(&path, text).map_err(|err| io_error(&path, err))?;
        return Ok(
            json!({"path": path, "commands": replay.commands.len(), "end_tick": replay.end_tick}),
        );
    }
    Ok(value)
}

// ---------------------------------------------------------------------------------------------
// cmd.send

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SendParams {
    firm: FirmId,
    command: Command,
    #[serde(default)]
    at_tick: Option<u64>,
}

fn cmd_send(host: &mut Host, p: SendParams) -> Result<Value, RpcError> {
    let session = host.session_mut()?;
    if let Some(at) = p.at_tick {
        let seq = session.submit(p.firm, protocol::Tick(at), p.command);
        return Ok(json!({"queued": seq, "at_tick": at}));
    }
    let outcome = session.send(p.firm, p.command);
    if let CommandOutcome::Accepted { events } = &outcome {
        let events = events.clone();
        host.publish(&events);
    }
    serde_json::to_value(outcome).map_err(|err| RpcError::internal(err.to_string()))
}

// ---------------------------------------------------------------------------------------------
// time.advance

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AdvanceParams {
    ticks: Option<u64>,
    hours: Option<u64>,
    days: Option<u64>,
    /// Stop after the tick in which an event with this name (or `prefix.*`) happened.
    until: Option<String>,
    /// Limit for `until`, default one game day.
    max_ticks: Option<u64>,
    /// Return the events themselves (at most 1,000), not only their counts.
    events: bool,
}

#[derive(Serialize)]
struct Advanced {
    from: u64,
    to: u64,
    ticks: u64,
    event_counts: BTreeMap<&'static str, u64>,
    outcomes: Vec<(u64, CommandOutcome)>,
    violations: Vec<InvariantViolation>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stopped_by: Option<EventEnvelope>,
    #[serde(skip_serializing_if = "Option::is_none")]
    events: Option<Vec<EventEnvelope>>,
    events_truncated: bool,
}

fn time_advance(host: &mut Host, p: AdvanceParams) -> Result<Value, RpcError> {
    let clock = host.session()?.game().clock().clone();
    let given = [
        p.ticks.is_some(),
        p.hours.is_some(),
        p.days.is_some(),
        p.until.is_some(),
    ];
    if given.iter().filter(|g| **g).count() != 1 {
        return Err(RpcError::invalid_params(
            "give exactly one of ticks, hours, days, until",
        ));
    }
    let ticks_per_hour = (3_600 / clock.seconds_per_tick).max(1);
    let limit = match (p.ticks, p.hours, p.days, &p.until) {
        (Some(t), ..) => t,
        (_, Some(h), ..) => h.saturating_mul(ticks_per_hour),
        (_, _, Some(d), _) => d.saturating_mul(clock.ticks_per_day),
        _ => p.max_ticks.unwrap_or(clock.ticks_per_day),
    };
    if limit > MAX_ADVANCE_TICKS {
        return Err(RpcError::invalid_params(format!(
            "at most {MAX_ADVANCE_TICKS} ticks per call"
        )));
    }
    let stop = match &p.until {
        Some(name) => Some(EventPattern::parse(name)?),
        None => None,
    };

    let telemetry = host.telemetry.clone();
    let session = host.session_mut()?;
    let from = session.tick().0;
    let mut outcomes = Vec::new();
    let mut violations = Vec::new();
    let mut all_events = Vec::new();
    let mut stopped_by = None;
    // One tick at a time so that every log line carries the right tick.
    for _ in 0..limit {
        let mut step = session.advance(1);
        telemetry.set_tick(step.to.0);
        outcomes.append(&mut step.outcomes);
        violations.append(&mut step.violations);
        if let Some(stop) = &stop {
            stopped_by = step
                .events
                .iter()
                .find(|e| stop.matches(e.event.name()))
                .cloned();
        }
        all_events.append(&mut step.events);
        if stopped_by.is_some() {
            break;
        }
    }
    let to = session.tick().0;
    host.publish(&all_events);
    let truncated = p.events && all_events.len() > MAX_INLINE_EVENTS;
    let result = Advanced {
        from,
        to,
        ticks: to - from,
        event_counts: count_events(&all_events),
        outcomes,
        violations,
        stopped_by,
        events: p
            .events
            .then(|| all_events.into_iter().take(MAX_INLINE_EVENTS).collect()),
        events_truncated: truncated,
    };
    serde_json::to_value(result).map_err(|err| RpcError::internal(err.to_string()))
}

/// `name`, `prefix.*` or `*`.
struct EventPattern(String);

impl EventPattern {
    fn parse(text: &str) -> Result<Self, RpcError> {
        if text.is_empty() || (text.contains('*') && !(text == "*" || text.ends_with(".*"))) {
            return Err(RpcError::invalid_params(format!(
                "bad event pattern {text}"
            )));
        }
        Ok(Self(text.to_owned()))
    }

    fn matches(&self, name: &str) -> bool {
        match self.0.strip_suffix('*') {
            Some(prefix) => name.starts_with(prefix),
            None => name == self.0,
        }
    }
}

// ---------------------------------------------------------------------------------------------
// invariants.check

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct NoParams {}

fn invariants_check(host: &mut Host, _: NoParams) -> Result<Value, RpcError> {
    let session = host.session_mut()?;
    let found = session.check_invariants();
    Ok(json!({
        "ok": found.is_empty(),
        "violations": found,
        "since_start": session.violations(),
    }))
}

// ---------------------------------------------------------------------------------------------
// replay.run

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ReplayParams {
    /// A replay JSON file (from game.replay) or a crash folder (crashes/<time>/).
    path: PathBuf,
}

#[derive(Serialize)]
struct ReplayRun {
    replay: ReplayReport,
    /// Only for crash folders: was the crash reproduced?
    #[serde(skip_serializing_if = "Option::is_none")]
    crash: Option<CrashCheck>,
}

#[derive(Serialize)]
struct CrashCheck {
    /// The call that crashed, as recorded in the report.
    call: Option<Value>,
    expected_message: String,
    reproduced: bool,
    message: Option<String>,
}

fn replay_run(host: &mut Host, p: ReplayParams) -> Result<Value, RpcError> {
    let (replay, report) = if p.path.is_dir() {
        let (report, replay) = crash::read_report(&p.path).map_err(|err| io_error(&p.path, err))?;
        (replay, Some(report))
    } else {
        let bytes = std::fs::read(&p.path).map_err(|err| io_error(&p.path, err))?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|err| io_error(&p.path, err))?;
        (Some(value), None)
    };
    let content = host.content()?;
    let replay: Option<Replay> = replay
        .map(|value| serde_json::from_value(value).map_err(|err| io_error(&p.path, err)))
        .transpose()?;

    let mut replay_report = None;
    let mut crash_message = None;
    if let Some(replay) = &replay {
        match crash::catch_expected(|| server::replay_run(replay, Arc::clone(&content))) {
            Ok(result) => replay_report = Some(result),
            Err(message) => crash_message = Some(message),
        }
    }
    let crash_check = match report {
        None => None,
        Some(report) => {
            let call = report.extra.get("call").cloned();
            if crash_message.is_none() {
                crash_message = rerun_call(host, replay.as_ref(), call.as_ref(), &content);
            }
            Some(CrashCheck {
                reproduced: crash_message.as_deref() == Some(report.message.as_str()),
                expected_message: report.message,
                message: crash_message,
                call,
            })
        }
    };
    let replay_report = replay_report.unwrap_or(ReplayReport {
        ok: false,
        ticks: 0,
        checkpoints_checked: 0,
        content_checksum_matches: replay
            .as_ref()
            .is_some_and(|r| r.content_checksum == content.checksum()),
        first_divergence: None,
        error: Some(match &replay {
            Some(_) => "replay crashed".to_owned(),
            None => "no replay in crash report".to_owned(),
        }),
    });
    serde_json::to_value(ReplayRun {
        replay: replay_report,
        crash: crash_check,
    })
    .map_err(|err| RpcError::internal(err.to_string()))
}

/// Rebuilds the state of the replay in a scratch session and runs the crashed call again.
/// Returns the panic message if it crashes again. The current game stays untouched.
fn rerun_call(
    host: &mut Host,
    replay: Option<&Replay>,
    call: Option<&Value>,
    content: &Arc<ContentSet>,
) -> Option<String> {
    let call = call?;
    let method = call.get("method")?.as_str()?.to_owned();
    let params = call.get("params").cloned().unwrap_or(Value::Null);
    let scratch = match replay {
        Some(replay) => Some(session_from_replay(replay, content, session_config(host)).ok()?),
        None => None,
    };
    let saved_session = std::mem::replace(&mut host.session, scratch);
    let saved_broken = host.broken.take();
    let saved_feed = std::mem::take(&mut host.feed);
    let saved_tick = host.telemetry.tick();
    let result = crash::catch_expected(|| crate::rerun(host, &method, params));
    host.session = saved_session;
    host.broken = saved_broken;
    host.feed = saved_feed;
    host.telemetry.set_tick(saved_tick);
    result.err()
}

/// Plays a replay into a new session: each command at its tick, then up to `end_tick`.
pub(crate) fn session_from_replay(
    replay: &Replay,
    content: &Arc<ContentSet>,
    config: SessionConfig,
) -> Result<Session, RpcError> {
    let (mut session, _) = Session::new(replay.settings.clone(), Arc::clone(content), config)
        .map_err(|err| RpcError::game("E-HEADLESS-0004", err.to_string()))?;
    for env in &replay.commands {
        let now = session.tick().0;
        if env.tick.0 > now {
            session.advance(env.tick.0 - now);
        }
        session.send(env.firm, env.command.clone());
    }
    let now = session.tick().0;
    if replay.end_tick.0 > now {
        session.advance(replay.end_tick.0 - now);
    }
    Ok(session)
}

fn typed_params<P: serde::de::DeserializeOwned>(params: Value) -> Result<P, RpcError> {
    let params = if params.is_null() { json!({}) } else { params };
    serde_json::from_value(params).map_err(|err| RpcError::invalid_params(err.to_string()))
}

/// Game methods that can be re-run from a crash report; `None` for any other method.
pub(crate) fn rerun_game_method(
    host: &mut Host,
    method: &str,
    params: Value,
) -> Option<Result<Value, RpcError>> {
    Some(match method {
        "cmd.send" => typed_params(params).and_then(|p| cmd_send(host, p)),
        "time.advance" => typed_params(params).and_then(|p| time_advance(host, p)),
        "game.new" => game_new(host, params),
        _ => return None,
    })
}

/// Default content root: the folder given, else the working folder if it has `content/`,
/// else the repository this binary was built from.
pub fn default_content_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_default();
    if cwd.join("content").is_dir() && cwd.join("balance").is_dir() {
        cwd
    } else {
        content::repo_root()
    }
}
